//! The Muster order (docs/MUSTER.md, section 3; `army/muster.rs`): an army standing in a city of
//! its owner has units trained into it, paid by that city. The refusals; the picks lead the queue
//! (hand-run and governed cities); delivery joins the army and never follows the waypoint; the
//! last delivery ends the order; a move order, removal, the army gone or the city lost end it and
//! withdraw the picks; all or nothing; a save. Every situation is built by hand.

use ffh_core::army::{Station, Waypoint};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P0: PlayerId = PlayerId(0);

/// A duel game (no barbarians) on one flat block of grassland (x 1..=38, y 2..=9) inside coast,
/// revealed to both teams, the starting units gone, player 0 (the Bannor) human with its turn
/// active and Sailing and Bronze Working known. Player 0 has an inland city `home` on (3, 6) and a
/// port `port` on (5, 2).
struct World {
    g: Game,
    home: CityId,
    port: CityId,
}

fn world() -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_BANNOR"));
    setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_SABATHIEL"));
    setup.players[1].civ = Some(d.t::<CivilizationType>("CIVILIZATION_ELOHIM"));
    setup.players[1].leader = Some(d.t::<LeaderHeadType>("LEADER_EINION"));
    let mut g = Game::new(d, setup);
    g.game_init();
    g.log.enabled = true;
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 15, ..Default::default() }, np, nt);
    let (grass, coast) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<TerrainType>("TERRAIN_COAST"));
    for q in g.map.plot_ids() {
        let (x, y) = g.map.xy(q);
        let land = (2..=9).contains(&y) && (1..=38).contains(&x);
        g.plot_set_plot_type(q, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(q, if land { grass } else { coast }, false);
    }
    g.map_recalculate_areas();
    for t in g.team_ids() {
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, t, true, false, None, false);
        }
    }
    g.update_plot_groups();
    let t0 = g.players[P0].team;
    for tech in ["TECH_SAILING", "TECH_BRONZE_WORKING"] {
        let k = d.t::<TechType>(tech);
        g.team_set_has_tech(t0, k, true, Some(P0), false, false);
    }
    g.players[P0].human = true;
    g.players[P0].turn_active = true;
    let home = g.player_init_city(P0, 3, 6, true, true);
    let port = g.player_init_city(P0, 5, 2, true, true);
    // Some production, so that turns are finite.
    g.city_change_base_yield_rate(home, YieldType::YIELD_PRODUCTION, 4);
    World { g, home, port }
}

impl World {
    fn ty(&self, name: &str) -> UnitType {
        self.g.d.t::<UnitType>(name)
    }

    fn unit(&mut self, name: &str, x: i32, y: i32) -> UnitId {
        let ty = self.ty(name);
        self.g.player_init_unit(P0, ty, x, y, None, None)
    }

    /// An army of `n` warriors on (x, y).
    fn army(&mut self, n: usize, x: i32, y: i32) -> ArmyId {
        let units: Vec<UnitId> = (0..n).map(|_| self.unit("UNIT_WARRIOR", x, y)).collect();
        self.g.army_form(P0, &units).expect("formed")
    }

    /// An army of two warriors in `home`.
    fn home_army(&mut self) -> ArmyId {
        let (x, y) = (self.g.cities[self.home].x, self.g.cities[self.home].y);
        self.army(2, x, y)
    }

    fn city_name(&self, c: CityId) -> String {
        self.g.d.text.name(&self.g.cities[c].name).to_string()
    }

    /// City `c` finishes the order at `index` (a unit of `name`); returns the new unit.
    fn finish(&mut self, c: CityId, name: &str, index: i32) -> UnitId {
        let t = self.ty(name);
        self.g.cities[c].unit_production[t] = self.g.city_production_needed_unit(c, t);
        let before: Vec<UnitId> = self.g.players[P0].units.clone();
        self.g.city_pop_order(c, index, true, false);
        *self.g.players[P0].units.iter().find(|u| !before.contains(u)).expect("a new unit")
    }

    /// The orders of city `c`'s queue: (unit type index, empire, muster).
    fn queue(&self, c: CityId) -> Vec<(i32, bool, Option<ArmyId>)> {
        self.g.cities[c].order_queue.iter().map(|o| (o.data1, o.empire, o.muster)).collect()
    }

    /// Whether any city of any player holds a muster pick.
    fn any_pick(&self) -> bool {
        self.g.cities.iter().any(|(_, city)| city.order_queue.iter().any(|o| o.muster.is_some()))
    }

    fn told(&self, text: &str) -> bool {
        self.g.log.entries.iter().any(|m| m.text.contains(text))
    }
}

#[test]
fn the_refusals() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    // Not in a city.
    let field = w.army(1, 10, 6);
    assert_eq!(w.g.army_muster_refusal(field), Some("The group is not in one of your cities."));
    assert!(w.g.army_muster(P0, field, &[warrior], None).is_err());
    assert_eq!(w.g.army_muster_turns(field, warrior), -1);
    // A fleet.
    let ship = w.unit("UNIT_TRIREME", 10, 1);
    w.g.player_army_sync(P0);
    let fleet = w.g.units[ship].army.expect("a lone warship at sea is a fleet");
    assert_eq!(w.g.army_muster_refusal(fleet), Some("A fleet does not muster."));
    // Besieged.
    let a = w.home_army();
    assert_eq!(w.g.army_muster_refusal(a), None);
    w.g.cities[w.home].besieged_by_bombard = true;
    assert_eq!(w.g.army_muster_refusal(a), Some("The city is besieged."));
    assert_eq!(w.g.army_muster(P0, a, &[warrior], None), Err("The city is besieged.".to_string()));
    w.g.cities[w.home].besieged_by_bombard = false;
    // In occupation.
    w.g.city_set_occupation_timer(w.home, 3);
    assert_eq!(w.g.army_muster_refusal(a), Some("The city is in occupation."));
    w.g.city_set_occupation_timer(w.home, 0);
    // Not a soldier; a unit the city cannot train.
    let worker = w.ty("UNIT_WORKER");
    assert_eq!(w.g.army_muster_pick_refusal(a, worker), Some("Worker does not serve in groups.".to_string()));
    let champion = w.ty("UNIT_CHAMPION");
    assert!(w.g.army_muster_pick_refusal(a, champion).is_some_and(|why| why.starts_with("The city cannot train")));
    assert_eq!(w.g.army_muster_pick_refusal(a, warrior), None);
    assert!(w.g.army_muster_turns(a, warrior) > 0);
    // Nothing picked; not the player's army.
    assert!(w.g.army_muster(P0, a, &[], None).is_err());
    assert!(w.g.army_muster(PlayerId(1), a, &[warrior], None).is_err());
    // The order is taken only by the muster command.
    assert_eq!(w.g.army_set_station(P0, a, Station::Muster(w.home)), Err("use the muster command"));
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(!w.any_pick());
}

#[test]
fn picks_lead_a_hand_run_city_and_go_behind_earlier_picks() {
    let mut w = world();
    let (warrior, worker, scout) = (w.ty("UNIT_WARRIOR"), w.ty("UNIT_WORKER"), w.ty("UNIT_SCOUT"));
    // The city's own order first.
    w.g.city_push_order(w.home, OrderType::ORDER_TRAIN, worker.i(), -1, false, false, true, false);
    let a = w.home_army();
    let grp = w.g.armies[a].group.unwrap();
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert_eq!(w.g.armies[a].station, Station::Muster(w.home));
    assert_eq!(w.g.army_muster_city(a), Some(w.home));
    assert!(w.told(&format!("1st Group musters in {}.", w.city_name(w.home))));
    assert_eq!(w.g.groups[grp].activity_type, ActivityType::ACTIVITY_SLEEP);
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert_eq!(w.queue(w.home), vec![(warrior.i(), true, Some(a)), (warrior.i(), true, Some(a)), (warrior.i(), true, Some(a)), (worker.i(), false, None)]);
    // An own order pushed to the front goes behind them.
    w.g.city_push_order(w.home, OrderType::ORDER_TRAIN, scout.i(), -1, false, false, false, false);
    assert_eq!(w.g.cities[w.home].order_queue[3].data1, scout.i());
    assert_eq!(w.g.city_lead_orders(w.home), 3);
    let picks = w.g.army_muster_picks(a);
    assert_eq!(picks.iter().map(|&(i, t, _)| (i, t)).collect::<Vec<_>>(), vec![(0, warrior), (1, warrior), (2, warrior)]);
    assert!(picks.iter().all(|&(_, _, turns)| turns > 0));
    // A sync keeps it.
    w.g.player_army_sync(P0);
    assert_eq!(w.g.army_muster_city(a), Some(w.home));
    ffh_harness::check::check(&w.g);
    // Taken back by hand, the picks stay picks; handed to a governor and back again too.
    w.g.player_set_city_governed(P0, w.home, true).unwrap();
    assert!(w.g.cities[w.home].order_queue.iter().take(3).all(|o| o.empire && o.muster == Some(a)));
    w.g.player_set_city_governed(P0, w.home, false).unwrap();
    assert!(w.g.cities[w.home].order_queue.iter().take(3).all(|o| o.empire && o.muster == Some(a)));
    assert!(w.g.cities[w.home].order_queue.iter().skip(3).all(|o| !o.empire && o.muster.is_none()));
    w.g.player_army_sync(P0);
    ffh_harness::check::check(&w.g);
}

#[test]
fn a_pick_in_a_governed_city_leads_the_governors_choice() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    w.g.player_set_city_governed(P0, w.home, true).unwrap();
    let a = w.home_army();
    w.g.army_muster(P0, a, &[warrior, warrior], None).unwrap();
    let q = &w.g.cities[w.home].order_queue;
    assert!(q[0].muster == Some(a) && q[0].empire && q[1].muster == Some(a));
    assert!(q[2..].iter().all(|o| o.muster.is_none()));
    // A governed city's empire-order removal takes a pick off too.
    w.g.city_remove_empire_order(P0, w.home, 1).unwrap();
    assert_eq!(w.g.army_muster_picks(a).len(), 1);
    w.g.city_remove_empire_order(P0, w.home, 0).unwrap();
    w.g.player_army_sync(P0);
    assert_eq!(w.g.armies[a].station, Station::None, "no picks left: the order ends");
    assert!(w.told("muster ended in") && w.told("(no orders left)."));
}

#[test]
fn delivery_joins_the_army_not_the_waypoint_and_the_last_ends_the_order() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    w.g.cities[w.home].free_experience = 4;
    w.g.city_set_waypoint(P0, w.home, Some(Waypoint::Plot(w.g.map.plot_xy(9, 6).unwrap()))).unwrap();
    let a = w.home_army();
    let grp = w.g.armies[a].group;
    w.g.army_muster(P0, a, &[warrior, warrior], None).unwrap();
    let u = w.finish(w.home, "UNIT_WARRIOR", 0);
    assert_eq!(w.g.units[u].army, Some(a));
    assert_eq!(w.g.units[u].group, grp);
    assert_eq!(w.g.units[u].waypoint, None, "a pick never follows the waypoint");
    assert_eq!(w.g.unit_garrison_city(u), None);
    assert!(w.g.units[u].experience >= 4, "trained as the city trains: its experience");
    assert!(w.told("Warrior joined the 1st Group."));
    assert_eq!(w.g.armies[a].station, Station::Muster(w.home), "a pick left");
    // An ordinary order of a soldier still follows the waypoint.
    w.g.city_push_order(w.home, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, true, false);
    let own = w.finish(w.home, "UNIT_WARRIOR", 1);
    assert!(w.g.units[own].waypoint.is_some());
    assert_eq!(w.g.units[own].experience, w.g.units[u].experience);
    // The last.
    let v = w.finish(w.home, "UNIT_WARRIOR", 0);
    assert_eq!(w.g.units[v].army, Some(a));
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(w.told(&format!("1st Group: muster complete in {}.", w.city_name(w.home))));
    assert_ne!(w.g.groups[grp.unwrap()].activity_type, ActivityType::ACTIVITY_SLEEP, "it waits for orders");
    assert_eq!(w.g.army_units(a).len(), 4);
    w.g.player_army_sync(P0);
    assert_eq!(w.g.army_units(a).len(), 4);
    ffh_harness::check::check(&w.g);
}

#[test]
fn a_pick_finished_after_the_muster_ended_stays_in_the_garrison() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = w.home_army();
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    // (The station cleared behind the rules' back: the pick is not yet withdrawn.)
    w.g.armies[a].station = Station::None;
    let u = w.finish(w.home, "UNIT_WARRIOR", 0);
    assert_eq!(w.g.units[u].army, None);
    assert_eq!(w.g.unit_garrison_city(u), Some(w.home));
}

#[test]
fn a_move_order_ends_it_and_withdraws_the_picks_keeping_the_production() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = w.home_army();
    w.g.army_muster(P0, a, &[warrior, warrior], None).unwrap();
    w.g.cities[w.home].unit_production[warrior] = 5;
    let grp = w.g.armies[a].group.unwrap();
    w.g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, 8, 6, 0, false, false, None, None, None);
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(!w.any_pick());
    assert_eq!(w.g.cities[w.home].unit_production[warrior], 5, "the production stays with the unit type");
    assert!(w.told(&format!("1st Group: muster ended in {} (a move order). 2 orders withdrawn.", w.city_name(w.home))));
}

#[test]
fn its_owner_ends_it_or_removes_picks() {
    let mut w = world();
    let (warrior, scout) = (w.ty("UNIT_WARRIOR"), w.ty("UNIT_SCOUT"));
    let a = w.home_army();
    w.g.army_muster(P0, a, &[warrior, scout], None).unwrap();
    assert!(w.g.army_muster_remove(P0, a, 5).is_err());
    w.g.army_muster_remove(P0, a, 0).unwrap();
    assert_eq!(w.g.army_muster_picks(a).iter().map(|&(i, t, _)| (i, t)).collect::<Vec<_>>(), vec![(0, scout)]);
    w.g.army_muster_remove(P0, a, 0).unwrap();
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(w.told(&format!("1st Group: muster ended in {} (no orders left).", w.city_name(w.home))));
    // Ended by its owner: one order withdrawn.
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    w.g.army_set_station(P0, a, Station::None).unwrap();
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(!w.any_pick());
    assert!(w.told("(its order). 1 order withdrawn."));
}

#[test]
fn a_command_places_all_its_picks_or_none() {
    let mut w = world();
    let (warrior, worker) = (w.ty("UNIT_WARRIOR"), w.ty("UNIT_WORKER"));
    let a = w.home_army();
    assert!(w.g.army_muster(P0, a, &[warrior, worker], None).is_err());
    assert!(!w.any_pick());
    assert_eq!(w.g.armies[a].station, Station::None);
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert!(w.g.army_muster(P0, a, &[warrior, worker], None).is_err());
    assert_eq!(w.g.army_muster_picks(a).len(), 1);
    assert_eq!(w.g.armies[a].station, Station::Muster(w.home));
}

#[test]
fn a_siege_that_begins_after_does_not_end_it() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = w.home_army();
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    w.g.cities[w.home].besieged_by_bombard = true;
    w.g.player_army_sync(P0);
    assert_eq!(w.g.army_muster_city(a), Some(w.home));
    assert_eq!(w.g.army_muster_refusal(a), None, "picks may be added");
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert_eq!(w.g.army_muster_picks(a).len(), 2);
}

#[test]
fn the_army_gone_merged_or_disbanded_and_the_city_lost_leave_no_pick() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    // Destroyed. Until its owner's next army sync the army is still listed, with its order and
    // no unit (units killed outside a battle and outside their owner's turn): the harness accepts
    // that.
    let a = w.home_army();
    w.g.army_muster(P0, a, &[warrior, warrior], None).unwrap();
    for u in w.g.army_units(a) {
        w.g.unit_kill(u, false, None);
    }
    assert_eq!(w.g.armies[a].station, Station::Muster(w.home));
    assert_eq!(w.g.army_muster_city(a), None, "it musters no more");
    ffh_harness::check::check(&w.g);
    w.g.player_army_sync(P0);
    assert!(!w.g.armies.contains(a));
    assert!(!w.any_pick());
    // Merged away: its muster ends; the army it joined keeps its own.
    let from = w.home_army();
    let into = w.home_army();
    w.g.army_muster(P0, from, &[warrior], None).unwrap();
    w.g.army_muster(P0, into, &[warrior], None).unwrap();
    w.g.army_merge(P0, from, into).unwrap();
    assert!(!w.g.armies.contains(from));
    assert_eq!(w.g.armies[into].station, Station::Muster(w.home));
    assert_eq!(w.g.cities[w.home].order_queue.iter().filter(|o| o.muster.is_some()).count(), 1);
    ffh_harness::check::check(&w.g);
    // Disbanded.
    w.g.army_disband(P0, into).unwrap();
    assert!(!w.any_pick());
    assert!(w.told("(the group disbanded). 1 order withdrawn."));
    // The army walks out without a move order: the sync ends it.
    let b = w.home_army();
    w.g.army_muster(P0, b, &[warrior], None).unwrap();
    for u in w.g.army_units(b) {
        w.g.unit_set_xy(u, 4, 6, true);
    }
    w.g.player_army_sync(P0);
    assert!(w.g.armies[b].station == Station::None && !w.any_pick());
    assert!(w.told("(the group left the city)"));
    // The city lost.
    let c = w.home_army();
    w.g.army_muster(P0, c, &[warrior], None).unwrap();
    let plot = w.g.city_plot(w.home);
    w.g.player_acquire_city(PlayerId(1), w.home, false, true, true);
    assert!(w.g.map.plots[plot].plot_city.is_some_and(|nc| w.g.cities[nc].owner == PlayerId(1)));
    assert!(!w.any_pick());
    assert!(w.g.armies.get(c).is_none_or(|ar| ar.station == Station::None));
    assert!(w.told("(the city is lost)"));
    w.g.player_army_sync(P0);
    ffh_harness::check::check(&w.g);
}

/// A game with a muster under way in `home` and another in `port`.
fn scenario() -> World {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = w.home_army();
    w.g.army_muster(P0, a, &[warrior, warrior], None).unwrap();
    let (x, y) = (w.g.cities[w.port].x, w.g.cities[w.port].y);
    let b = w.army(1, x, y);
    w.g.army_muster(P0, b, &[warrior], None).unwrap();
    w.g.player_army_sync(P0);
    w
}

#[test]
fn a_muster_survives_a_save() {
    let w = scenario();
    ffh_harness::check::check(&w.g);
    let bytes = w.g.save();
    let h = Game::load(w.g.d, &bytes).unwrap();
    for &a in &w.g.players[P0].armies {
        assert_eq!(h.armies[a].station, w.g.armies[a].station);
    }
    assert_eq!(h.cities[w.home].order_queue, w.g.cities[w.home].order_queue);
    assert_eq!(h.cities[w.port].order_queue, w.g.cities[w.port].order_queue);
    assert_eq!(h.save(), bytes);
}
