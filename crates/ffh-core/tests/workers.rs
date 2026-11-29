//! Workers (docs/EMPIRE.md, sections 5 and 6): worker units improve the land again, soldiers build
//! nothing, and under a governed civic every worker is automated. Every situation is built by hand
//! on a duel map; the players' controllers choose nothing.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::unit::AutomateRefusal;
use ffh_data::*;

/// Players 0 (human) and 1 on a duel map; `row`: seven flat grassland plots in a line, west to
/// east, with land above and below, no unit, feature, improvement, resource or river crossing,
/// three plots or more from any city. Player 0 has a city on `row[1]` and owns `row[0..=2]`; the
/// plots further east and the plots around them are nobody's.
struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
    row: [PlotIdx; 7],
    city: CityId,
}

fn world() -> World {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
    g.game_init();
    g.log.enabled = true;
    let flat = |g: &Game, p: PlotIdx| {
        let plot = &g.map.plots[p];
        let (x, y) = g.map.xy(p);
        let near_city = (-2..=2).any(|dx| (-2..=2).any(|dy| g.plot_xy(x, y, dx, dy).is_some_and(|q| g.map.plots[q].plot_city.is_some())));
        !g.plot_is_water(p)
            && !g.plot_is_peak(p)
            && !g.plot_is_hills(p)
            && plot.units.is_empty()
            && plot.owner.is_none()
            && plot.feature_type.is_none()
            && plot.improvement_type.is_none()
            && plot.bonus_type.is_none()
            && !near_city
    };
    let row = g
        .map
        .plot_ids()
        .find_map(|p| {
            let (x, y) = g.map.xy(p);
            let mut row = [p; 7];
            for (i, slot) in row.iter_mut().enumerate() {
                let q = g.map.plot_xy(x + i as i32, y)?;
                if !flat(&g, q) || (i > 0 && g.plot_is_river_crossing(q, Some(DirectionType::DIRECTION_WEST))) {
                    return None;
                }
                for dy in [-1, 1] {
                    if g.map.plot_xy(x + i as i32, y + dy).is_none_or(|r| g.plot_is_water(r)) {
                        return None;
                    }
                }
                *slot = q;
            }
            Some(row)
        })
        .expect("seven flat plots in a row");
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for &p in &row {
        g.map.plots[p].terrain_type = Some(grass);
    }
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    g.players[p0].human = true;
    let (x, y) = g.map.xy(row[1]);
    let city = g.player_init_city(p0, x, y, true, true);
    for &q in &row[0..=2] {
        g.plot_set_owner(q, Some(p0), false, false);
        g.plot_update_working_city(q);
    }
    for &q in &row[3..] {
        let (qx, qy) = g.map.xy(q);
        for dy in -1..=1 {
            if let Some(r) = g.map.plot_xy(qx, qy + dy) {
                g.plot_set_owner(r, None, false, false);
                g.plot_set_route_type(r, None, false);
            }
        }
    }
    World { g, p0, p1, row, city }
}

impl World {
    fn tech(&mut self, p: PlayerId, name: &str) {
        let t = self.g.d.t::<TechType>(name);
        let team = self.g.players[p].team;
        self.g.team_set_has_tech(team, t, true, Some(p), false, false);
    }

    fn unit(&mut self, owner: PlayerId, name: &str, at: PlotIdx) -> UnitId {
        let (x, y) = self.g.map.xy(at);
        let ty = self.g.d.t::<UnitType>(name);
        self.g.player_init_unit(owner, ty, x, y, None, None)
    }

    fn war(&mut self) {
        let (t0, t1) = (self.g.players[self.p0].team, self.g.players[self.p1].team);
        self.g.team_declare_war(t0, t1, false, None);
    }

    /// Player `p` adopts civic `name` (in its option, at once).
    fn adopt(&mut self, p: PlayerId, name: &str) -> CivicType {
        let c = self.g.d.t::<CivicType>(name);
        let option = self.g.d.civics[c].civic_option_type.expect("a civic option");
        self.g.player_set_civics(p, option, Some(c));
        c
    }

    /// Unit `u` builds `b` where it stands, a turn's work at a time, until it is done (its moves
    /// restored each turn); the number of turns.
    fn build_out(&mut self, u: UnitId, b: BuildType) -> i32 {
        let mut turns = 0;
        loop {
            turns += 1;
            assert!(turns < 50, "the build never ends");
            let plot = self.g.unit_plot(u);
            assert!(self.g.unit_can_build(u, plot, b, false), "turn {turns}: the unit can build it");
            self.g.units[u].moves = 0;
            if self.g.unit_build(u, b) {
                return turns;
            }
        }
    }
}

fn build(name: &str) -> BuildType {
    ffh_data::global().t::<BuildType>(name)
}

/// Whether unit `u`'s group is automated (any automation).
fn automated(g: &Game, u: UnitId) -> bool {
    g.units[u].group.is_some_and(|grp| g.groups.contains(grp) && g.groups[grp].automate_type.is_some())
}

#[test]
fn the_worker_units_are_back() {
    let d = ffh_data::global();
    for name in ["UNIT_WORKER", "UNIT_MUD_GOLEM", "UNIT_WORKBOAT", "UNIT_PIONEER"] {
        let u = d.t::<UnitType>(name);
        assert!(d.units[u].worker, "{name} is a worker");
        assert!(d.units[u].work_rate > 0, "{name} works");
    }
    assert_eq!(d.units[d.t::<UnitType>("UNIT_PIONEER")].work_rate, 3 * d.units[d.t::<UnitType>("UNIT_WORKER")].work_rate);
    let pioneers = d.t::<UnitClassType>("UNITCLASS_PIONEER");
    assert_eq!(d.unit_classes[pioneers].max_player_instances, 4);
    assert_eq!(d.units[d.t::<UnitType>("UNIT_PIONEER")].unit_capture_class_type, d.ty::<UnitClassType>("UNITCLASS_WORKER"));
    // The Luchuirp's Worker is the Mud Golem.
    let luchuirp = d.t::<CivilizationType>("CIVILIZATION_LUCHUIRP");
    assert_eq!(d.civ_unit(luchuirp, d.t::<UnitClassType>("UNITCLASS_WORKER")), d.ty::<UnitType>("UNIT_MUD_GOLEM"));
    // Neither a Slave nor a caster is a worker.
    for name in ["UNIT_SLAVE", "UNIT_ADEPT", "UNIT_SETTLER"] {
        assert!(!d.units[d.t::<UnitType>(name)].worker, "{name}");
    }
}

#[test]
fn a_worker_builds_an_improvement_and_a_road() {
    let mut w = world();
    for t in ["TECH_AGRICULTURE", "TECH_EXPLORATION"] {
        w.tech(w.p0, t);
    }
    let (row, p0) = (w.row, w.p0);
    let worker = w.unit(p0, "UNIT_WORKER", row[2]);
    let farm = build("BUILD_FARM");
    let turns = w.build_out(worker, farm);
    assert!(turns > 1, "a farm takes a few turns");
    assert_eq!(w.g.map.plots[row[2]].improvement_type, w.g.d.builds[farm].improvement);
    assert!(w.g.units.contains(worker), "a worker is not used up");
    // A road, outside the borders too.
    let (x, y) = w.g.map.xy(row[4]);
    w.g.unit_set_xy(worker, x, y, false);
    let road = build("BUILD_ROAD");
    w.build_out(worker, road);
    assert_eq!(w.g.map.plots[row[4]].route_type, w.g.d.builds[road].route);
}

#[test]
fn a_work_boat_is_used_up_by_fishing_boats() {
    let mut w = world();
    w.tech(w.p0, "TECH_FISHING");
    let p0 = w.p0;
    let d = w.g.d;
    let fish = d.t::<BonusType>("BONUS_FISH");
    let boats = build("BUILD_FISHING_BOATS");
    assert!(d.builds[boats].kill, "the boat is used up");
    let imp = d.builds[boats].improvement.unwrap();
    // A water plot next to land, with fish, in player 0's borders.
    let q = w
        .g
        .map
        .plot_ids()
        .find(|&q| w.g.plot_is_water(q) && w.g.map.plots[q].units.is_empty() && w.g.map.plots[q].improvement_type.is_none() && w.g.plot_is_adjacent_to_land(q) && !w.g.d.terrains[w.g.map.plots[q].terrain_type.unwrap()].base.type_.contains("OCEAN"))
        .expect("a coast plot");
    w.g.map.plots[q].bonus_type = Some(fish);
    w.g.plot_set_owner(q, Some(p0), false, false);
    assert!(w.g.player_can_build(p0, q, boats, false), "fishing boats on the fish");
    let boat = w.unit(p0, "UNIT_WORKBOAT", q);
    w.g.units[boat].moves = 0;
    assert!(w.g.unit_can_build(boat, q, boats, false));
    assert!(w.g.unit_build(boat, boats), "done at once");
    assert_eq!(w.g.map.plots[q].improvement_type, Some(imp));
    assert!(w.g.units[boat].death_delay, "the Work Boat is used up");
    let grp = w.g.units[boat].group.unwrap();
    w.g.group_do_delayed_death(grp);
    assert!(!w.g.units.contains(boat));
}

#[test]
fn a_soldier_builds_neither_a_road_nor_a_fort() {
    let mut w = world();
    for t in ["TECH_EXPLORATION", "TECH_CONSTRUCTION"] {
        w.tech(w.p0, t);
    }
    let (row, p0) = (w.row, w.p0);
    let soldier = w.unit(p0, "UNIT_WARRIOR", row[4]);
    let worker = w.unit(p0, "UNIT_WORKER", row[4]);
    let g = &w.g;
    let (road, fort) = (build("BUILD_ROAD"), build("BUILD_FORT"));
    assert!(!g.unit_can_build(soldier, row[4], road, false), "a soldier lays no road");
    assert!(!g.unit_can_build(soldier, row[4], fort, false), "a soldier builds no fort");
    assert!(!g.unit_can_build_route(soldier));
    assert!(g.unit_can_build(worker, row[4], road, false) && g.unit_can_build(worker, row[4], fort, false), "a worker does both");
    assert!(g.unit_can_build_route(worker));
}

#[test]
fn a_cards_build_is_a_workers() {
    let d = ffh_data::global();
    let by = |f: &dyn Fn(&ImprovementInfo) -> bool| d.builds.keys().find(|&b| d.builds[b].improvement.is_some_and(|i| f(&d.improvements[i]))).expect("the card's build");
    let worker = &d.units[d.t::<UnitType>("UNIT_WORKER")];
    let boat = &d.units[d.t::<UnitType>("UNIT_WORKBOAT")];
    let warrior = &d.units[d.t::<UnitType>("UNIT_WARRIOR")];
    let adept = &d.units[d.t::<UnitType>("UNIT_ADEPT")];
    // The Road's builders: Siege Lines (and Canal Locks, Wayside Shrines, the Trench).
    let siege_lines = by(&|i| i.enemy_city_adjacent);
    assert_eq!(d.builds[siege_lines].same_builders_as, d.ty::<BuildType>("BUILD_ROAD"));
    assert!(worker.builds[siege_lines] && !warrior.builds[siege_lines] && !adept.builds[siege_lines]);
    // The Fort's builders: the Trading Post.
    let post = by(&|i| i.claim_range > 0);
    assert_eq!(d.builds[post].same_builders_as, d.ty::<BuildType>("BUILD_FORT"));
    assert!(worker.builds[post] && !warrior.builds[post]);
    // The Fishing Boats' builders: the Causeway, by Work Boats.
    let causeway = by(&|i| i.land_bridge);
    assert_eq!(d.builds[causeway].same_builders_as, d.ty::<BuildType>("BUILD_FISHING_BOATS"));
    assert!(boat.builds[causeway] && !worker.builds[causeway]);
    // Every card build takes its model's builders, and no soldier is one.
    for b in d.builds.keys() {
        let Some(like) = d.builds[b].same_builders_as else { continue };
        for u in d.units.iter() {
            assert_eq!(u.builds[b], u.builds[like], "{} / {}", d.builds[b].base.type_, u.base.type_);
        }
        assert!(!warrior.builds[b]);
    }
}

#[test]
fn a_slave_builds_at_half_a_workers_rate() {
    let mut w = world();
    w.tech(w.p0, "TECH_AGRICULTURE");
    let (row, p0) = (w.row, w.p0);
    let slave = w.unit(p0, "UNIT_SLAVE", row[2]);
    let worker = w.unit(p0, "UNIT_WORKER", row[2]);
    let d = w.g.d;
    assert_eq!(2 * d.units[w.g.units[slave].unit_type].work_rate, d.units[w.g.units[worker].unit_type].work_rate);
    if w.g.units[slave].work_rate_modify == 0 && w.g.units[worker].work_rate_modify == 0 {
        assert_eq!(2 * w.g.unit_work_rate(slave, true), w.g.unit_work_rate(worker, true));
    }
    assert!(w.g.unit_can_build(slave, row[2], build("BUILD_FARM"), false), "a Slave builds a farm");
    assert!(!w.g.unit_is_worker(slave), "but it is no worker: no automation under the governed civics");
}

#[test]
fn a_field_a_worker_builds_cannot_be_pillaged() {
    let mut w = world();
    w.tech(w.p0, "TECH_AGRICULTURE");
    let (row, p0, p1) = (w.row, w.p0, w.p1);
    let worker = w.unit(p0, "UNIT_WORKER", row[2]);
    w.build_out(worker, build("BUILD_FARM"));
    let d = w.g.d;
    let farm = d.t::<ImprovementType>("IMPROVEMENT_FARM");
    assert!(d.improvements[farm].field);
    assert!(w.g.plot_is_fields(row[2]));
    w.war();
    let raider = w.unit(p1, "UNIT_AXEMAN", row[2]);
    assert!(!w.g.unit_can_pillage(raider, row[2]));
    assert_eq!(w.g.unit_pillage_refusal(raider, row[2]), Some("Fields are raided, not pillaged."));
    // The fields: the land improvements of the workers' builds and what they grow into.
    for name in ["FARM", "MINE", "WORKSHOP", "LUMBERMILL", "WINDMILL", "PLANTATION", "QUARRY", "PASTURE", "CAMP", "WINERY", "COTTAGE", "HAMLET", "VILLAGE", "TOWN"] {
        assert!(w.g.improvement_is_fields(d.t::<ImprovementType>(&format!("IMPROVEMENT_{name}"))), "{name}");
    }
    for name in ["FORT", "FISHING_BOATS", "PIRATE_COVE"] {
        assert!(!w.g.improvement_is_fields(d.t::<ImprovementType>(&format!("IMPROVEMENT_{name}"))), "{name}");
    }
}

#[test]
fn adopting_city_states_automates_every_worker_and_refuses_an_order() {
    let mut w = world();
    let (row, p0) = (w.row, w.p0);
    let lone = w.unit(p0, "UNIT_WORKER", row[2]);
    let escorted = w.unit(p0, "UNIT_WORKER", row[0]);
    let guard = w.unit(p0, "UNIT_WARRIOR", row[0]);
    let guard_group = w.g.units[guard].group;
    w.g.unit_join_group(escorted, guard_group, false);
    let slave = w.unit(p0, "UNIT_SLAVE", row[2]);
    assert!(!automated(&w.g, lone) && !automated(&w.g, escorted));
    assert_eq!(w.g.player_workers_automated(p0), None);
    assert_eq!(w.g.unit_worker_order_refusal(lone), None);

    let before = w.g.log.entries.len();
    let civic = w.adopt(p0, "CIVIC_CITY_STATES");
    let g = &mut w.g;
    assert_eq!(g.player_workers_automated(p0), Some(civic));
    assert!(automated(g, lone) && automated(g, escorted), "every worker at once");
    assert_ne!(g.units[escorted].group, g.units[guard].group, "out of its escort's group");
    assert!(!automated(g, guard), "the escort is not automated");
    assert!(!automated(g, slave), "a Slave is no worker");
    let news: Vec<&str> = g.log.entries[before..].iter().map(|m| m.text.as_str()).filter(|t| t.contains("workers")).collect();
    assert_eq!(news, ["City States: workers are automated."], "one message");

    // Orders are refused, with the rule's text.
    let text = Some("City States: workers are automated.".to_string());
    assert_eq!(g.unit_worker_order_refusal(lone), text);
    assert_eq!(g.unit_worker_order_refusal(slave), None);
    assert!(!g.unit_can_do_command(lone, CommandType::COMMAND_STOP_AUTOMATION, -1, -1, false, false));
    assert_eq!(g.unit_automate_refusal(lone, Some(AutomateType::AUTOMATE_NETWORK)), Some(AutomateRefusal::WorkersAutomated(civic)));
    let grp = g.units[lone].group.unwrap();
    let (x, y) = g.map.xy(row[0]);
    g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, x, y, 0, false, true, None, None, None);
    assert!(g.groups[grp].mission_queue.is_empty() && automated(g, lone), "the owner's move order is refused");
    // The automation's own orders go ahead.
    g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, x, y, 0, false, false, None, None, None);
    assert_eq!(g.groups[grp].mission_queue.len(), 1);
    assert!(automated(g, lone));
    // A promotion ready does not take it off.
    g.unit_set_promotion_ready(lone, true);
    assert!(automated(g, lone));
    // Not orders about its work: disbanding it is its owner's (casting too, by the same gate).
    assert!(g.unit_can_do_command(lone, CommandType::COMMAND_DELETE, -1, -1, false, false));
    // A worker that lost its automation (the rules regroup it, say) is automated again in its
    // owner's turn, silently: the message is the civic's adoption's.
    let lone_group = g.units[lone].group.unwrap();
    g.group_set_automate_type(lone_group, None);
    let before = g.log.entries.len();
    g.player_governance_turn(p0);
    assert!(automated(g, lone));
    assert!(g.log.entries[before..].iter().all(|m| !m.text.contains("workers")), "no message from the turn's sync");
    // Put in a group of its own by the rules (a promotion, a plot it is bumped from): still
    // automated.
    g.unit_join_group(lone, None, true);
    assert!(automated(g, lone));
}

#[test]
fn a_worker_gained_under_a_governed_civic_is_automated() {
    let mut w = world();
    let (row, p0, p1) = (w.row, w.p0, w.p1);
    w.adopt(p0, "CIVIC_ARISTOCRACY");
    let before = w.g.log.entries.len();
    let trained = w.unit(p0, "UNIT_WORKER", row[2]);
    assert!(automated(&w.g, trained), "a new worker");
    let boat = w.g.d.t::<UnitType>("UNIT_WORKBOAT");
    let q = w.g.map.plot_ids().find(|&q| w.g.plot_is_water(q) && w.g.map.plots[q].units.is_empty()).unwrap();
    let (x, y) = w.g.map.xy(q);
    let b = w.g.player_init_unit(p0, boat, x, y, None, None);
    assert!(automated(&w.g, b), "a work boat");
    assert!(w.g.log.entries[before..].iter().all(|m| !m.text.contains("workers")), "no message for a worker gained");
    // A captured Settler: a Worker, automated.
    w.g.players[p0].human = true;
    w.war();
    let settler = w.unit(p1, "UNIT_SETTLER", row[4]);
    w.g.units[settler].capturing_player = Some(p0);
    let had: Vec<UnitId> = w.g.players[p0].units.clone();
    w.g.unit_kill(settler, false, None);
    let new: Vec<UnitId> = w.g.players[p0].units.iter().copied().filter(|u| !had.contains(u)).collect();
    assert_eq!(new.len(), 1);
    assert!(w.g.unit_is_worker(new[0]) && automated(&w.g, new[0]));
}

#[test]
fn a_captured_settler_becomes_a_worker() {
    let mut w = world();
    let (row, p0, p1) = (w.row, w.p0, w.p1);
    w.war();
    let settler = w.unit(p1, "UNIT_SETTLER", row[4]);
    w.g.units[settler].capturing_player = Some(p0);
    let had: Vec<UnitId> = w.g.players[p0].units.clone();
    w.g.unit_kill(settler, false, None);
    let new: Vec<UnitId> = w.g.players[p0].units.iter().copied().filter(|u| !had.contains(u)).collect();
    assert_eq!(new.len(), 1, "the human captor keeps it");
    let d = w.g.d;
    let civ = w.g.player_get_civilization_type(p1).unwrap();
    assert_eq!(Some(w.g.units[new[0]].unit_type), d.civ_unit(civ, d.t::<UnitClassType>("UNITCLASS_WORKER")), "its civilization's Worker");
    assert!(!automated(&w.g, new[0]), "not automated under Despotism");
}

#[test]
fn leaving_the_civic_keeps_the_workers_automated_until_ordered() {
    let mut w = world();
    let (row, p0) = (w.row, w.p0);
    let worker = w.unit(p0, "UNIT_WORKER", row[2]);
    w.adopt(p0, "CIVIC_CITY_STATES");
    assert!(automated(&w.g, worker));
    w.adopt(p0, "CIVIC_DESPOTISM");
    assert_eq!(w.g.player_workers_automated(p0), None);
    assert!(automated(&w.g, worker), "leaving the civic changes no worker");
    assert_eq!(w.g.unit_worker_order_refusal(worker), None);
    assert!(w.g.unit_can_do_command(worker, CommandType::COMMAND_STOP_AUTOMATION, -1, -1, false, false));
    w.g.unit_do_command(worker, CommandType::COMMAND_STOP_AUTOMATION, -1, -1);
    assert!(!automated(&w.g, worker), "until its owner gives it an order");
    // A new worker is not automated either; the player may automate it.
    let other = w.unit(p0, "UNIT_WORKER", row[2]);
    assert!(!automated(&w.g, other));
    assert!(w.g.unit_can_automate(other, Some(AutomateType::AUTOMATE_BUILD)));
}

#[test]
fn the_worker_automations_are_any_players_choice() {
    let mut w = world();
    w.tech(w.p0, "TECH_EXPLORATION");
    let (row, p0) = (w.row, w.p0);
    let worker = w.unit(p0, "UNIT_WORKER", row[2]);
    let soldier = w.unit(p0, "UNIT_WARRIOR", row[0]);
    let adept = w.unit(p0, "UNIT_ADEPT", row[0]);
    let g = &mut w.g;
    for a in [AutomateType::AUTOMATE_BUILD, AutomateType::AUTOMATE_NETWORK, AutomateType::AUTOMATE_CITY] {
        assert!(g.unit_can_automate(worker, Some(a)), "{a:?}");
        assert_eq!(g.unit_automate_refusal(soldier, Some(a)), Some(AutomateRefusal::NotWorker));
        assert_eq!(g.unit_automate_refusal(adept, Some(a)), Some(AutomateRefusal::NotWorker));
    }
    g.unit_do_command(worker, CommandType::COMMAND_AUTOMATE, AutomateType::AUTOMATE_BUILD.i(), -1);
    assert!(automated(g, worker));
}

#[test]
fn in_a_governed_city_a_worker_is_an_empire_order() {
    let mut w = world();
    let (p0, city) = (w.p0, w.city);
    w.adopt(p0, "CIVIC_CITY_STATES");
    assert!(w.g.city_is_governed(city));
    let d = w.g.d;
    let civ = w.g.player_get_civilization_type(p0).unwrap();
    let worker = d.civ_unit(civ, d.t::<UnitClassType>("UNITCLASS_WORKER")).unwrap();
    let boat = d.t::<UnitType>("UNIT_WORKBOAT");
    assert!(w.g.order_may_be_empire(OrderType::ORDER_TRAIN, worker.i()));
    assert!(w.g.order_may_be_empire(OrderType::ORDER_TRAIN, boat.i()));
    assert!(w.g.city_check_empire_order(p0, city, OrderType::ORDER_TRAIN, worker.i()).is_ok());
    w.g.city_push_empire_order(p0, city, OrderType::ORDER_TRAIN, worker.i(), -1).unwrap();
    let q = &w.g.cities[city].order_queue;
    assert!(q[0].empire && q[0].order_type == OrderType::ORDER_TRAIN && q[0].data1 == worker.i());
    // A worker queued by hand stays in the queue when the city is handed to a governor, as an
    // empire order (the governor's own choice never includes one: ffh-ai `governor`).
    w.adopt(p0, "CIVIC_DESPOTISM");
    w.g.player_set_city_governed(p0, city, false).unwrap();
    w.g.city_clear_order_queue(city);
    w.g.city_push_order(city, OrderType::ORDER_TRAIN, worker.i(), -1, false, false, false, false);
    w.g.player_set_city_governed(p0, city, true).unwrap();
    let q = &w.g.cities[city].order_queue;
    assert!(q.iter().any(|o| o.empire && o.data1 == worker.i()), "kept as an empire order");
}

#[test]
fn saving_and_loading_keeps_a_workers_automation() {
    let mut w = world();
    w.tech(w.p0, "TECH_EXPLORATION");
    let (row, p0) = (w.row, w.p0);
    let worker = w.unit(p0, "UNIT_WORKER", row[2]);
    w.g.unit_do_command(worker, CommandType::COMMAND_AUTOMATE, AutomateType::AUTOMATE_NETWORK.i(), -1);
    let grp = w.g.units[worker].group.unwrap();
    assert_eq!(w.g.groups[grp].automate_type, Some(AutomateType::AUTOMATE_NETWORK));
    let bytes = w.g.save();
    let h = Game::load(w.g.d, &bytes).unwrap();
    assert_eq!(h.groups[grp].automate_type, Some(AutomateType::AUTOMATE_NETWORK));
    assert_eq!(h.save(), bytes);
}
