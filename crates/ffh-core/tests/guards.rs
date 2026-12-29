//! City guards (docs/SIEGES.md): every city's squad of guard units, on situations built by hand
//! on a flat map: founding, the type its buildings set, the type change, the muster (at low HP;
//! siege, open harbour, occupation), a change of owner (a flip: the full squad whole; a conquest:
//! the full squad weak; a hand-over: the squad as it stood; made without a move's effects) and
//! razing, what a guard cannot do or be, upkeep, the no-defender anger, Starvation and healing,
//! the barbarians' density counts, the guard squad and saves.

use ffh_core::army::{SquadBody, SquadDest};
use ffh_core::city::guards::MusterStop;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_core::unit::order_refusal::{LoadRefusal, ScrapRefusal, UpgradeRefusal};
use ffh_data::*;

/// A duel game (no barbarians) whose map is one flat block of grassland (x 1..=38, y 2..=9) in an
/// ocean, revealed to both teams, the teams met, the starting units gone, player 0's turn active;
/// player 0 has a city on (5, 5).
struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
    city: CityId,
}

fn world() -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 12, ..Default::default() }, np, nt);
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
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_meet(t0, t1, false);
    g.players[p0].turn_active = true;
    let city = g.player_init_city(p0, 5, 5, true, true);
    World { g, p0, p1, city }
}

impl World {
    fn unit(&mut self, owner: PlayerId, name: &str, x: i32, y: i32) -> UnitId {
        let ty = self.g.d.t::<UnitType>(name);
        self.g.player_init_unit(owner, ty, x, y, None, None)
    }

    fn war(&mut self) {
        let (t0, t1) = (self.g.players[self.p0].team, self.g.players[self.p1].team);
        self.g.team_declare_war(t0, t1, false, None);
    }

    /// Gives city `c` building `name`.
    fn build(&mut self, c: CityId, name: &str) -> BuildingType {
        let b = self.g.d.t::<BuildingType>(name);
        self.g.city_set_num_real_building(c, b, 1);
        b
    }

    fn guards(&self) -> Vec<UnitId> {
        self.g.city_guard_units(self.city)
    }

    fn types(&self) -> Vec<&'static str> {
        let d = self.g.d;
        self.guards().iter().map(|&u| d.units[self.g.units[u].unit_type].base.type_.as_str()).collect()
    }

    fn full(&self) -> usize {
        self.g.city_guard_cap(self.city) as usize
    }
}

#[test]
fn a_founded_city_has_its_guard_squad_in_one_sleeping_group() {
    let mut w = world();
    // Capital (first city founded): has a Palace, so Palace Guards (size 3 at base squad size).
    let guards = w.guards();
    assert_eq!(guards.len(), 3);
    assert_eq!(w.types(), vec!["UNIT_PALACE_GUARD"; 3]);
    let group = w.g.units[guards[0]].group.expect("a group");
    for &u in &guards {
        let unit = &w.g.units[u];
        assert_eq!(unit.damage, 0);
        assert_eq!(unit.group, Some(group), "one group");
        assert_eq!(unit.ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE));
        assert_eq!(unit.experience, 0);
        assert_eq!(w.g.unit_guard_city(u), Some(w.city));
    }
    assert_eq!(w.g.groups[group].units.len(), 3, "guards only");
    assert_eq!(w.g.groups[group].activity_type, ActivityType::ACTIVITY_SLEEP);
    assert_eq!(w.g.cities[w.city].guard_muster, 0);
    assert_eq!(w.g.player_num_city_guards(w.p0), 3);
    // A second (non-capital) city has no Palace, so Town Guards.
    let c2 = w.g.player_init_city(w.p0, 12, 5, true, true);
    let g2 = w.g.city_guard_units(c2);
    assert_eq!(g2.len(), 3);
    let town = w.g.d.t::<UnitType>("UNIT_TOWN_GUARD");
    assert!(g2.iter().all(|&u| w.g.units[u].unit_type == town));
    assert_eq!(w.g.player_num_city_guards(w.p0), 6);
}

#[test]
fn each_wall_building_sets_the_guard_type() {
    let mut w = world();
    // Use a non-capital city for the full Town -> Palisade -> Walls progression.
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    let types_of = |w: &World, city: CityId| -> Vec<&'static str> {
        let d = w.g.d;
        w.g.city_guard_units(city).iter().map(|&u| d.units[w.g.units[u].unit_type].base.type_.as_str()).collect()
    };
    assert_eq!(types_of(&w, c), vec!["UNIT_TOWN_GUARD"; 3]);
    w.build(c, "BUILDING_PALISADE");
    assert_eq!(types_of(&w, c), vec!["UNIT_PALISADE_GUARD"; 3]);
    let walls = w.build(c, "BUILDING_WALLS");
    assert_eq!(types_of(&w, c), vec!["UNIT_WALL_GUARD"; 3], "the highest rank wins");
    w.g.city_set_num_real_building(c, walls, 0);
    assert_eq!(types_of(&w, c), vec!["UNIT_PALISADE_GUARD"; 3], "a wall lost: back to the Palisade's");
    // Capital: Palace Guard (rank 3) beats Palisade Guard (rank 2), yields to Wall Guard (rank 4).
    let cap = w.city;
    assert_eq!(types_of(&w, cap), vec!["UNIT_PALACE_GUARD"; 3]);
    w.build(cap, "BUILDING_PALISADE");
    assert_eq!(types_of(&w, cap), vec!["UNIT_PALACE_GUARD"; 3], "Palace Guard outranks Palisade Guard");
    w.build(cap, "BUILDING_WALLS");
    assert_eq!(types_of(&w, cap), vec!["UNIT_WALL_GUARD"; 3], "Walls outrank Palace Guard");
    let c2 = w.g.player_init_city(w.p0, 16, 5, true, true);
    w.build(c2, "BUILDING_WALL_OF_STONE");
    assert_eq!(w.g.city_guard_type(c2), w.g.d.t::<UnitType>("UNIT_WALL_GUARD"));
    w.build(c2, "BUILDING_LIVING_WALLS");
    assert_eq!(w.g.city_guard_type(c2), w.g.d.t::<UnitType>("UNIT_TREANT_GUARD"));
    assert!(w.g.city_guard_units(c2).iter().all(|&u| w.g.units[u].unit_type == w.g.d.t::<UnitType>("UNIT_TREANT_GUARD")));
}

#[test]
fn guard_cap_scales_with_squad_size_techs() {
    let mut w = world();
    let team = w.g.players[w.p0].team;
    let c = w.city;
    assert_eq!(w.g.player_squad_places(w.p0), 3);
    assert_eq!(w.g.city_guard_cap(c), 3);
    assert_eq!(w.guards().len(), 3);
    // Warfare: squad size 4 -> city guard cap 4 -> musters the 4th guard in 2 turns.
    let warfare = w.g.d.t::<TechType>("TECH_WARFARE");
    w.g.team_set_has_tech(team, warfare, true, Some(w.p0), false, false);
    assert_eq!(w.g.player_squad_places(w.p0), 4);
    assert_eq!(w.g.city_guard_cap(c), 4);
    w.g.city_do_guards(c);
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (3, 50));
    w.g.city_do_guards(c);
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (4, 0));
    // Military Strategy: squad size 5 -> city guard cap 5 -> newly founded city starts with 5.
    let mil_strat = w.g.d.t::<TechType>("TECH_MILITARY_STRATEGY");
    w.g.team_set_has_tech(team, mil_strat, true, Some(w.p0), false, false);
    assert_eq!(w.g.player_squad_places(w.p0), 5);
    assert_eq!(w.g.city_guard_cap(c), 5);
    let c2 = w.g.player_init_city(w.p0, 12, 5, true, true);
    assert_eq!(w.g.city_guard_units(c2).len(), 5);
}

#[test]
fn a_type_change_keeps_each_guards_damage_and_waits_out_a_siege() {
    let mut w = world();
    // Use a non-capital city so Palisade changes Town Guard -> Palisade Guard.
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    let guards_of = |w: &World| w.g.city_guard_units(c);
    let types_of = |w: &World| -> Vec<&'static str> {
        let d = w.g.d;
        guards_of(w).iter().map(|&u| d.units[w.g.units[u].unit_type].base.type_.as_str()).collect()
    };
    let hurt = guards_of(&w)[0];
    w.g.units[hurt].damage = 30;
    w.war();
    let enemy = w.unit(w.p1, "UNIT_WARRIOR", 13, 5);
    assert!(w.g.city_is_besieged(c));
    w.build(c, "BUILDING_PALISADE");
    assert_eq!(types_of(&w), vec!["UNIT_TOWN_GUARD"; 3], "besieged: the old guards stay");
    assert!(w.g.cities[c].guard_type_waits);
    w.g.city_do_guards(c);
    assert_eq!(types_of(&w), vec!["UNIT_TOWN_GUARD"; 3], "still besieged at its turn");
    w.g.unit_kill(enemy, false, None);
    assert!(!w.g.city_is_besieged(c));
    w.g.city_do_guards(c);
    assert_eq!(types_of(&w), vec!["UNIT_PALISADE_GUARD"; 3], "the first turn not besieged");
    assert!(!w.g.cities[c].guard_type_waits);
    let mut damages: Vec<i32> = guards_of(&w).iter().map(|&u| w.g.units[u].damage).collect();
    damages.sort();
    assert_eq!(damages, vec![0, 0, 30], "each keeps its damage");
    assert!(!w.g.units.contains(hurt), "the old unit is gone");
    // One group still, asleep.
    let group = w.g.units[guards_of(&w)[0]].group.unwrap();
    assert!(guards_of(&w).iter().all(|&u| w.g.units[u].group == Some(group)));
    assert_eq!(w.g.groups[group].units.len(), 3);
    assert_eq!(w.g.groups[group].activity_type, ActivityType::ACTIVITY_SLEEP);
}

#[test]
fn the_muster_makes_a_guard_every_two_turns_and_stops_under_siege() {
    let mut w = world();
    let c = w.city;
    for u in w.guards().into_iter().take(2) {
        w.g.unit_remove_quietly(u);
    }
    assert_eq!(w.guards().len(), 1);
    let mut counts = Vec::new();
    for _ in 0..5 {
        w.g.city_do_guards(c);
        counts.push((w.guards().len(), w.g.cities[c].guard_muster));
    }
    assert_eq!(counts, vec![(1, 50), (2, 0), (2, 50), (3, 0), (3, 0)]);
    // Each mustered guard comes at GUARD_MUSTER_HP_PERCENT of its HP; the one that stayed is whole.
    let mut hps: Vec<i32> = w.guards().iter().map(|&u| w.g.unit_curr_hit_points(u)).collect();
    hps.sort();
    assert_eq!(hps, vec![muster_hp(&w.g), muster_hp(&w.g), w.g.d.defines.max_hit_points]);
    // Besieged (no harbour): nothing.
    w.g.unit_remove_quietly(w.guards()[0]);
    w.war();
    let enemy = w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    for _ in 0..3 {
        w.g.city_do_guards(c);
    }
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (2, 0));
    w.g.unit_kill(enemy, false, None);
}

#[test]
fn a_besieged_port_with_its_harbour_open_musters_at_half_rate() {
    let mut w = world();
    let north: Vec<PlotIdx> = (0..=39).flat_map(|x| (0..=1).map(move |y| (x, y))).map(|(x, y)| w.g.map.plot_xy(x, y).unwrap()).collect();
    w.g.map_cut_sea("North", &north);
    let port = w.g.player_init_city(w.p0, 10, 2, true, true);
    assert_eq!(w.g.city_harbour(port), ffh_core::seas::Harbour::Open);
    for u in w.g.city_guard_units(port).into_iter().take(1) {
        w.g.unit_remove_quietly(u);
    }
    w.war();
    w.unit(w.p1, "UNIT_WARRIOR", 11, 2);
    assert!(w.g.city_is_besieged(port));
    w.g.city_do_guards(port);
    let half = w.g.d.defines.guard_muster_percent * w.g.d.defines.port_siege_heal_percent / 100;
    assert_eq!(w.g.cities[port].guard_muster, half);
}

#[test]
fn an_occupied_city_musters_none() {
    let mut w = world();
    let c = w.city;
    w.g.unit_remove_quietly(w.guards()[0]);
    w.g.city_set_occupation_timer(c, 3);
    assert!(w.g.city_is_occupation(c));
    for _ in 0..4 {
        w.g.city_do_guards(c);
    }
    assert_eq!((w.guards().len(), w.g.cities[c].guard_muster), (2, 0));
}

/// The HP of a guard created at `percent` of its HP.
fn hp_at(g: &Game, percent: i32) -> i32 {
    let max = g.d.defines.max_hit_points;
    (max * percent / 100).max(1)
}

/// The HP of a guard the muster creates (`GUARD_MUSTER_HP_PERCENT`).
fn muster_hp(g: &Game) -> i32 {
    hp_at(g, g.d.defines.guard_muster_hp_percent)
}

/// The HP of each guard of a conquered city's new squad (`GUARD_CONQUEST_HP_PERCENT`).
fn conquest_hp(g: &Game) -> i32 {
    hp_at(g, g.d.defines.guard_conquest_hp_percent)
}

/// The old owner's guards are gone without any kill effect; the new owner's city has its full
/// squad of its type, each guard with `hp` HP, and its muster at 0. Returns the city and the new
/// owner's other units on its plot (a culture revolt's free defenders, FFH2's rule).
fn check_changed_hands(w: &World, plot: PlotIdx, old: PlayerId, new: PlayerId, units_new_before: usize, fallen_before: usize, hp: i32) -> (CityId, usize) {
    let c = w.g.map.plots[plot].plot_city.expect("the city stands");
    assert_eq!(w.g.cities[c].owner, new);
    let guards = w.g.city_guard_units(c);
    assert_eq!(guards.len() as i32, w.g.city_guard_cap(c), "the new owner's full squad");
    let t = w.g.city_guard_type(c);
    for &u in &guards {
        assert_eq!((w.g.units[u].owner, w.g.units[u].unit_type, w.g.unit_curr_hit_points(u)), (new, t, hp));
    }
    let group = w.g.units[guards[0]].group;
    assert!(guards.iter().all(|&u| w.g.units[u].group == group), "one group");
    assert_eq!(w.g.cities[c].guard_muster, 0);
    // The old owner keeps only the guards of the cities it still has.
    let kept: usize = w.g.players[old].cities.iter().map(|&o| w.g.city_guard_units(o).len()).sum();
    assert_eq!(w.g.player_num_city_guards(old) as usize, kept);
    assert!(w.g.map.plots[plot].units.iter().filter(|&&u| w.g.unit_is_city_guard(u)).all(|&u| w.g.units[u].owner == new));
    let others = w.g.map.plots[plot].units.iter().filter(|&&u| w.g.units[u].owner == new && !w.g.unit_is_city_guard(u)).count();
    assert_eq!(w.g.players[new].units.len(), units_new_before + guards.len() + others, "nothing captured: the new squad only");
    assert_eq!(w.g.players[old].fallen.len(), fallen_before, "no fallen record");
    (c, others)
}

/// A flip (a change of owner with neither conquest nor hand-over: a spell's or event's, a vote's
/// or card's with the trade flag, a culture revolt's) gives the new owner's city its full squad of
/// its type, whole, at once, however hurt or few the old owner's guards were.
#[test]
fn a_flip_gives_the_full_squad_whole() {
    for how in ["flip", "trade flag", "revolt"] {
        let mut w = world();
        let c = w.g.player_init_city(w.p0, 12, 5, true, true);
        w.build(c, "BUILDING_WALLS");
        w.g.city_set_population(c, 5);
        for u in w.g.city_guard_units(c) {
            w.g.units[u].damage = 60;
        }
        w.g.unit_remove_quietly(w.g.city_guard_units(c)[0]);
        let plot = w.g.city_plot(c);
        let (units_before, fallen_before) = (w.g.players[w.p1].units.len(), w.g.players[w.p0].fallen.len());
        match how {
            "flip" => w.g.player_acquire_city(w.p1, c, false, false, true),
            "trade flag" => w.g.player_acquire_city(w.p1, c, false, true, true),
            _ => w.g.plot_set_owner(plot, Some(w.p1), true, true),
        }
        let (new, others) = check_changed_hands(&w, plot, w.p0, w.p1, units_before, fallen_before, w.g.d.defines.max_hit_points);
        // (Only a culture revolt adds units: its free defenders, beside the squad.)
        assert_eq!(others > 0, how == "revolt", "{how}: {others} other units");
        assert_eq!(w.g.city_guard_type(new), w.g.d.t::<UnitType>("UNIT_WALL_GUARD"), "{how}: the walls' type");
        assert_eq!(w.g.city_guard_muster(new).stopped, Some(MusterStop::Full), "{how}");
    }
}

/// The damage of each of city `c`'s guards, least first.
fn damages(g: &Game, c: CityId) -> Vec<i32> {
    let mut d: Vec<i32> = g.city_guard_units(c).iter().map(|&u| g.units[u].damage).collect();
    d.sort_unstable();
    d
}

/// A hand-over (a gift, a liberation, a master's transfer to its vassal) passes the old squad on
/// as it stood: one guard of the city's type for each of the old owner's, each with its damage, and
/// the muster's progress. It makes no guard and heals none; nothing is captured.
#[test]
fn a_hand_over_passes_the_squad_on_as_it_stood() {
    for how in ["gift", "liberation", "vassal"] {
        let mut w = world();
        let c = w.g.player_init_city(w.p0, 12, 5, true, true);
        w.g.city_set_population(c, 5);
        let guards = w.g.city_guard_units(c);
        w.g.units[guards[0]].damage = 60;
        w.g.units[guards[1]].damage = 30;
        w.g.unit_remove_quietly(guards[2]);
        w.build(c, "BUILDING_WALLS");
        w.g.cities[c].guard_muster = 30;
        let plot = w.g.city_plot(c);
        let (t0, t1) = (w.g.players[w.p0].team, w.g.players[w.p1].team);
        let (mut units_before, fallen_before) = (w.g.players[w.p1].units.len(), w.g.players[w.p0].fallen.len());
        match how {
            "gift" => w.g.city_do_task(c, TaskType::TASK_GIFT, w.p1.0 as i32, -1, false, false, false, false),
            "liberation" => {
                // Player 1, with a capital and most of the city's culture, is its liberation player.
                w.g.player_init_city(w.p1, 22, 5, true, true);
                w.g.city_set_culture_times100(c, w.p1, 1_000_000, false, false);
                assert_eq!(w.g.city_liberation_player(c, false), Some(w.p1));
                units_before = w.g.players[w.p1].units.len();
                w.g.city_do_task(c, TaskType::TASK_LIBERATE, 0, -1, false, false, false, false);
            }
            _ => {
                w.g.team_assign_vassal(t0, t1, false);
                w.g.player_transfer_city_to_vassal(w.p0, w.p1, c).expect("a vassal transfer");
            }
        }
        let new = w.g.map.plots[plot].plot_city.expect("the city stands");
        assert_eq!(w.g.cities[new].owner, w.p1, "{how}");
        assert_eq!(damages(&w.g, new), vec![30, 60], "{how}: each guard with its damage");
        let wall = w.g.d.t::<UnitType>("UNIT_WALL_GUARD");
        assert!(w.g.city_guard_units(new).iter().all(|&u| w.g.units[u].owner == w.p1 && w.g.units[u].unit_type == wall), "{how}");
        assert_eq!(w.g.cities[new].guard_muster, 30, "{how}: the muster goes on");
        assert_eq!(w.g.player_num_city_guards(w.p0) as usize, w.guards().len(), "{how}: the old owner's are gone");
        assert_eq!(w.g.players[w.p1].units.len(), units_before + 2, "{how}: nothing captured");
        assert_eq!(w.g.players[w.p0].fallen.len(), fallen_before, "{how}: no fallen record");
    }
}

/// A hand-over neither restocks nor heals a squad: a besieged city with no guard left passes with
/// none (its muster stopped by the siege), and a city just conquered passes its weak squad on, also
/// to a vassal it is handed to at once.
#[test]
fn a_hand_over_neither_restocks_nor_heals_the_squad() {
    let mut w = world();
    let (t0, t1) = (w.g.players[w.p0].team, w.g.players[w.p1].team);
    w.g.team_assign_vassal(t0, t1, false);
    let barbarian = w.g.barbarian_player();
    // Besieged by a barbarian, every guard dead.
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    let plot = w.g.city_plot(c);
    w.unit(barbarian, "UNIT_WARRIOR", 13, 5);
    for u in w.g.city_guard_units(c) {
        w.g.unit_kill(u, false, None);
    }
    assert!(w.g.city_is_besieged(c));
    w.g.player_transfer_city_to_vassal(w.p0, w.p1, c).expect("a vassal transfer");
    let new = w.g.map.plots[plot].plot_city.unwrap();
    assert_eq!(w.g.cities[new].owner, w.p1);
    assert!(w.g.city_is_besieged(new), "still besieged");
    assert!(w.g.city_guard_units(new).is_empty(), "no guard made");
    assert_eq!(w.g.city_guard_muster(new).stopped, Some(MusterStop::Besieged));
    // Just conquered (a barbarian city), then handed to the vassal at once.
    let bc = w.g.player_init_city(barbarian, 24, 5, true, true);
    w.g.city_set_population(bc, 5);
    let bplot = w.g.city_plot(bc);
    w.g.player_acquire_city(w.p0, bc, true, false, true);
    let taken = w.g.map.plots[bplot].plot_city.expect("kept");
    assert_eq!(w.g.cities[taken].owner, w.p0);
    let weak = damages(&w.g, taken);
    assert_eq!(weak.len() as i32, w.g.city_guard_cap(taken));
    w.g.player_transfer_city_to_vassal(w.p0, w.p1, taken).expect("a vassal transfer");
    let passed = w.g.map.plots[bplot].plot_city.unwrap();
    assert_eq!(w.g.cities[passed].owner, w.p1);
    assert_eq!(damages(&w.g, passed), weak, "the conquest's weak squad passes on");
    assert!(w.g.city_guard_units(passed).iter().all(|&u| w.g.unit_curr_hit_points(u) == conquest_hp(&w.g)));
}

/// A new squad is made without a move's effects on the city's plot: a culture revolt to an enemy
/// kills the old owner's units in the city (FFH2's rule), a barbarian garrison too, with nothing
/// captured and no war weariness or war success; a flip at war leaves them standing as they were.
#[test]
fn a_new_squad_arrives_without_a_moves_effects() {
    for how in ["revolt", "flip"] {
        let mut w = world();
        let c = w.g.player_init_city(w.p0, 12, 5, true, true);
        w.g.city_set_population(c, 5);
        let plot = w.g.city_plot(c);
        w.war();
        let warrior = w.unit(w.p0, "UNIT_WARRIOR", 12, 5);
        let worker = w.unit(w.p0, "UNIT_WORKER", 12, 5);
        let (t0, t1) = (w.g.players[w.p0].team, w.g.players[w.p1].team);
        let war = |g: &Game| (g.teams[t0].war_weariness[t1], g.teams[t1].war_weariness[t0], g.teams[t0].ai_war_success[t1], g.teams[t1].ai_war_success[t0]);
        let before = war(&w.g);
        let p1_before = w.g.players[w.p1].units.clone();
        if how == "revolt" {
            w.g.plot_set_owner(plot, Some(w.p1), true, true);
        } else {
            w.g.player_acquire_city(w.p1, c, false, false, true);
        }
        let new = w.g.map.plots[plot].plot_city.expect("the city stands");
        assert_eq!(w.g.city_guard_units(new).len() as i32, w.g.city_guard_cap(new), "{how}");
        let gone = |u: UnitId| !w.g.units.contains(u) || w.g.units[u].death_delay;
        if how == "revolt" {
            assert!(gone(warrior) && gone(worker), "revolt: the old owner's units are killed");
        } else {
            for u in [warrior, worker] {
                assert!(!gone(u) && w.g.units[u].owner == w.p0 && w.g.unit_plot(u) == plot, "flip: they stand");
            }
        }
        let worker_type = w.g.d.t::<UnitType>("UNIT_WORKER");
        let new_units: Vec<UnitId> = w.g.players[w.p1].units.iter().copied().filter(|u| !p1_before.contains(u)).collect();
        assert!(new_units.iter().all(|&u| w.g.units[u].unit_type != worker_type), "{how}: nothing captured");
        assert_eq!(war(&w.g), before, "{how}: no war weariness or war success");
    }
    // A barbarian city's garrison, at its revolt to a civilization.
    let mut w = world();
    let barbarian = w.g.barbarian_player();
    let bc = w.g.player_init_city(barbarian, 20, 5, true, true);
    w.g.city_set_population(bc, 3);
    let plot = w.g.city_plot(bc);
    let garrison = [w.unit(barbarian, "UNIT_WARRIOR", 20, 5), w.unit(barbarian, "UNIT_WARRIOR", 20, 5)];
    w.g.plot_set_owner(plot, Some(w.p0), true, true);
    assert!(garrison.iter().all(|&u| !w.g.units.contains(u) || w.g.units[u].death_delay), "the barbarians are killed");
    let new = w.g.map.plots[plot].plot_city.unwrap();
    assert!(!w.g.city_is_besieged(new));
}

/// A conquest gives the new owner's city its full squad at `GUARD_CONQUEST_HP_PERCENT`; the
/// occupation stops the muster, so a guard killed during it returns only after it ends (at the
/// muster's HP).
#[test]
fn a_conquest_gives_the_full_squad_weak_and_the_occupation_holds_the_muster() {
    let mut w = world();
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    w.g.city_set_population(c, 5);
    let plot = w.g.city_plot(c);
    let (units_before, fallen_before) = (w.g.players[w.p1].units.len(), w.g.players[w.p0].fallen.len());
    w.war();
    w.g.player_acquire_city(w.p1, c, true, false, true);
    let (new, others) = check_changed_hands(&w, plot, w.p0, w.p1, units_before, fallen_before, conquest_hp(&w.g));
    assert_eq!(others, 0);
    assert!(conquest_hp(&w.g) * 10 <= w.g.d.defines.max_hit_points, "extremely weak");
    assert!(w.g.city_is_occupation(new));
    let full = w.g.city_guard_cap(new) as usize;
    let dead = w.g.city_guard_units(new)[0];
    w.g.unit_kill(dead, false, None);
    for _ in 0..3 {
        w.g.city_do_guards(new);
    }
    assert_eq!((w.g.city_guard_units(new).len(), w.g.cities[new].guard_muster), (full - 1, 0));
    assert_eq!(w.g.city_guard_muster(new).stopped, Some(MusterStop::Occupation));
    w.g.city_set_occupation_timer(new, 0);
    w.g.city_do_guards(new);
    w.g.city_do_guards(new);
    let mut hps: Vec<i32> = w.g.city_guard_units(new).iter().map(|&u| w.g.unit_curr_hit_points(u)).collect();
    hps.sort();
    let mut want = vec![conquest_hp(&w.g); full - 1];
    want.push(muster_hp(&w.g));
    assert_eq!(hps, want, "the occupation over, the fallen guard returns at the muster's HP");
}

/// Weak guards (a conquest's, the muster's) do not heal while their city is besieged, and heal
/// as any unit in its own city once it is not.
#[test]
fn weak_guards_heal_only_once_the_siege_ends() {
    let mut w = world();
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    w.g.city_set_population(c, 5);
    let plot = w.g.city_plot(c);
    w.war();
    w.g.player_acquire_city(w.p1, c, true, false, true);
    let new = w.g.map.plots[plot].plot_city.unwrap();
    let weak = w.g.city_guard_units(new);
    let enemy = w.unit(w.p0, "UNIT_WARRIOR", 13, 5);
    assert!(w.g.city_is_besieged(new));
    for &u in &weak {
        assert_eq!(w.g.unit_heal_rate(u, plot), 0);
        w.g.unit_do_heal(u);
        assert_eq!(w.g.unit_curr_hit_points(u), conquest_hp(&w.g), "no healing while besieged");
    }
    w.g.unit_kill(enemy, false, None);
    assert!(!w.g.city_is_besieged(new));
    for &u in &weak {
        let rate = w.g.unit_heal_rate(u, plot);
        assert!(rate > 0);
        w.g.unit_do_heal(u);
        assert_eq!(w.g.unit_curr_hit_points(u), conquest_hp(&w.g) + rate, "heals once the siege ends");
    }
}

/// Barbarian cities follow the same rules: founded whole, mustered at low HP, conquered weak,
/// revolted to whole (at the barbarians' squad size).
#[test]
fn barbarian_cities_follow_the_same_rules() {
    let mut w = world();
    let barbarian = w.g.barbarian_player();
    let max = w.g.d.defines.max_hit_points;
    let bc = w.g.player_init_city(barbarian, 20, 5, true, true);
    w.g.city_set_population(bc, 5);
    assert!(w.g.city_guard_units(bc).iter().all(|&u| w.g.unit_curr_hit_points(u) == max), "founded whole");
    w.g.unit_remove_quietly(w.g.city_guard_units(bc)[0]);
    w.g.city_do_guards(bc);
    w.g.city_do_guards(bc);
    let hps: Vec<i32> = w.g.city_guard_units(bc).iter().map(|&u| w.g.unit_curr_hit_points(u)).collect();
    assert_eq!(hps.iter().filter(|&&h| h == muster_hp(&w.g)).count(), 1, "mustered at low HP: {hps:?}");
    let plot = w.g.city_plot(bc);
    w.g.player_acquire_city(w.p0, bc, true, false, true);
    let taken = w.g.map.plots[plot].plot_city.expect("kept");
    assert_eq!(w.g.cities[taken].owner, w.p0);
    let guards = w.g.city_guard_units(taken);
    assert_eq!(guards.len() as i32, w.g.city_guard_cap(taken));
    assert!(guards.iter().all(|&u| w.g.unit_curr_hit_points(u) == conquest_hp(&w.g)), "conquered weak");
    assert_eq!(w.g.player_num_city_guards(barbarian), 0);
    let c2 = w.g.player_init_city(w.p0, 30, 5, true, true);
    let plot2 = w.g.city_plot(c2);
    w.g.plot_set_owner(plot2, Some(barbarian), true, true);
    let revolted = w.g.map.plots[plot2].plot_city.expect("stands");
    assert_eq!(w.g.cities[revolted].owner, barbarian);
    let guards = w.g.city_guard_units(revolted);
    assert_eq!(guards.len() as i32, w.g.city_guard_cap(revolted));
    assert_eq!(w.g.city_guard_cap(revolted), w.g.barbarian_band_size().min(w.g.d.defines.city_guards).max(1));
    assert!(guards.iter().all(|&u| w.g.unit_curr_hit_points(u) == max), "revolted whole");
}

/// A barbarian city's cap is the band's size, which falls when the game's difficulty does
/// (flexible difficulty: the barbarians appear later on an easier one). Nobody is dismissed: the
/// squad stands over its cap and musters nobody, and a muster under way stops at the city's next
/// turn. The harness accepts both.
#[test]
fn a_barbarian_citys_guards_stay_when_its_cap_falls() {
    let mut w = world();
    let d = w.g.d;
    let barbarian = w.g.barbarian_player();
    // The difficulties with the earliest and the latest barbarians, and the first turn their
    // bands differ in size.
    let first = |h: HandicapType| d.handicaps[h].barbarian_creation_turns_elapsed;
    let hard = d.handicaps.keys().min_by_key(|&h| first(h)).expect("a difficulty");
    let easy = d.handicaps.keys().max_by_key(|&h| first(h)).expect("a difficulty");
    let size = |g: &mut Game, h: HandicapType, turn: i32| {
        (g.handicap, g.elapsed_game_turns) = (h, turn);
        g.barbarian_band_size()
    };
    let turn = (0..2000).find(|&t| size(&mut w.g, hard, t) > size(&mut w.g, easy, t)).expect("a turn the bands differ");
    let (high, low) = (size(&mut w.g, hard, turn), size(&mut w.g, easy, turn));
    assert!(low < high && high <= d.defines.city_guards, "{low} < {high}");
    // Founded whole on the hard difficulty.
    w.g.handicap = hard;
    let bc = w.g.player_init_city(barbarian, 20, 5, true, true);
    assert_eq!((w.g.city_guard_cap(bc), w.g.city_guard_units(bc).len() as i32), (high, high));
    // The difficulty falls: the cap with it, the guards stay and nobody musters.
    w.g.handicap = easy;
    assert_eq!((w.g.city_guard_cap(bc), w.g.city_guard_units(bc).len() as i32), (low, high));
    ffh_harness::check::check(&w.g);
    w.g.city_do_guards(bc);
    assert_eq!((w.g.city_guard_units(bc).len() as i32, w.g.cities[bc].guard_muster), (high, 0));
    assert_eq!(w.g.city_guard_muster(bc).stopped, Some(MusterStop::Full));
    ffh_harness::check::check(&w.g);
    // A muster under way when the cap falls to the guards the city has: it stops at the city's
    // next turn.
    w.g.handicap = hard;
    while w.g.city_guard_units(bc).len() as i32 > low {
        w.g.unit_remove_quietly(w.g.city_guard_units(bc)[0]);
    }
    w.g.city_do_guards(bc);
    let under_way = w.g.cities[bc].guard_muster;
    assert!(under_way > 0 && (w.g.city_guard_units(bc).len() as i32) == low, "a muster under way: {under_way}");
    w.g.handicap = easy;
    ffh_harness::check::check(&w.g);
    w.g.city_do_guards(bc);
    assert_eq!((w.g.city_guard_units(bc).len() as i32, w.g.cities[bc].guard_muster), (low, 0));
    ffh_harness::check::check(&w.g);
}

#[test]
fn a_razed_city_leaves_no_guards() {
    let mut w = world();
    let plot = w.g.city_plot(w.city);
    let fallen = w.g.players[w.p0].fallen.len();
    w.g.city_kill(w.city, true);
    assert_eq!(w.g.player_num_city_guards(w.p0), 0);
    assert!(w.g.map.plots[plot].units.is_empty());
    assert_eq!(w.g.players[w.p0].fallen.len(), fallen);
}

#[test]
fn a_guard_does_nothing_but_stand() {
    let mut w = world();
    let d = w.g.d;
    let g0 = w.guards()[0];
    w.g.units[g0].moves = 0;
    assert!(!w.g.unit_can_move(g0), "never moves");
    w.g.units[g0].extra_moves = 2;
    assert!(!w.g.unit_can_move(g0), "not even with moves");
    assert_eq!(w.g.unit_scrap_refusal(g0), Some(ScrapRefusal::CityGuard));
    assert!(!w.g.unit_can_scrap(g0));
    w.g.players[w.p0].gold = 10_000;
    for t in d.units.keys() {
        assert!(!w.g.unit_can_upgrade(g0, Some(t), false));
    }
    assert_eq!(w.g.unit_upgrade_refusal(g0, Some(d.t::<UnitType>("UNIT_WARRIOR")), false), Some(UpgradeRefusal::CityGuard));
    let other = w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    assert_eq!(w.g.unit_load_unit_refusal(g0, other, w.g.unit_plot(g0)), Some(LoadRefusal::CityGuard));
    // Army and garrison.
    assert!(!w.g.unit_is_army_unit(g0));
    assert_eq!(w.g.unit_garrison_city(g0), None);
    assert!(w.g.army_form(w.p0, &[g0, other]).is_err());
    assert!(!w.g.city_garrison_units(w.city).contains(&g0));
    // Groups: no other unit joins the guards' group, no guard another group.
    let gg = w.g.units[g0].group.unwrap();
    let og = w.g.units[other].group.unwrap();
    assert!(!w.g.unit_can_join_group(other, w.g.unit_plot(other), gg));
    assert!(!w.g.unit_can_join_group(g0, w.g.unit_plot(g0), og));
    // Missions and commands.
    assert!(!w.g.group_can_start_mission(gg, MissionType::MISSION_FORTIFY, -1, -1, None, false));
    assert!(!w.g.unit_can_do_command(g0, CommandType::COMMAND_DELETE, -1, -1, false, false));
    // Capture.
    assert!(w.g.unit_is_immune_to_capture(g0));
    // No crusade loan.
    assert!(!w.g.crusade_unit_lendable(g0));
}

#[test]
fn domination_never_takes_a_guard() {
    let mut w = world();
    let d = w.g.d;
    w.war();
    w.g.players[w.p1].human = true; // the human's resist limit (95)
    let caster = w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    w.g.unit_set_has_promotion(caster, d.t::<PromotionType>("PROMOTION_MIND3"), true);
    let spell = d.t::<SpellType>("SPELL_DOMINATION");
    assert!(!w.g.unit_can_cast(caster, spell, false), "guards only: no target");
    w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    assert!(w.g.unit_can_cast(caster, spell, false), "a soldier is a target");
}

#[test]
fn upkeep_is_the_same_with_and_without_guards() {
    let mut w = world();
    for _ in 0..60 {
        w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    }
    let with = w.g.player_calculate_unit_cost_breakdown(w.p0);
    for u in w.guards() {
        w.g.unit_remove_quietly(u);
    }
    let without = w.g.player_calculate_unit_cost_breakdown(w.p0);
    assert_eq!(with.cost, without.cost);
    assert_eq!(with.paid_units, without.paid_units);
    assert!(with.paid_units > 0, "the test pays for some units");
}

#[test]
fn a_city_with_a_guard_has_no_no_defender_anger() {
    let mut w = world();
    assert_eq!(w.g.cities[w.city].military_happiness_units, 0);
    assert_eq!(w.g.city_no_military_percent_anger(w.city), 0);
    for u in w.guards() {
        w.g.unit_remove_quietly(u);
    }
    assert_eq!(w.g.city_no_military_percent_anger(w.city), w.g.d.defines.no_military_percent_anger);
}

#[test]
fn guards_do_not_starve_and_heal_nothing_under_siege() {
    let mut w = world();
    let c = w.city;
    let g0 = w.guards()[0];
    let soldier = w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    w.g.cities[c].siege_turns = w.g.d.defines.siege_hunger_turns + 1;
    assert!(!w.g.unit_is_starving(g0));
    assert!(w.g.unit_is_starving(soldier));
    w.g.player_siege_starve_units(w.p0);
    assert_eq!(w.g.units[g0].damage, 0, "no Starvation damage");
    assert!(w.g.units[soldier].damage > 0);
    // Healing: the siege test, not the counter.
    w.g.units[g0].damage = 50;
    let plot = w.g.city_plot(c);
    assert!(w.g.unit_heal_rate(g0, plot) > 0, "not besieged: heals in its city whatever the counter");
    w.war();
    w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    assert!(w.g.city_is_besieged(c));
    assert_eq!(w.g.unit_heal_rate(g0, plot), 0);
}

#[test]
fn the_barbarians_density_counts_leave_their_cities_guards_out() {
    let mut w = world();
    let barbarian = w.g.barbarian_player();
    let plot = w.g.map.plot_xy(20, 5).unwrap();
    let area = w.g.map.plots[plot].area.unwrap();
    let before = w.g.map.areas[area].units_per_player[barbarian];
    let c = w.g.player_init_city(barbarian, 20, 5, true, true);
    assert_eq!(w.g.city_guard_units(c).len(), w.full());
    assert_eq!(w.g.map.areas[area].units_per_player[barbarian], before + w.full() as i32);
    assert_eq!(w.g.map.areas[area].units_per_player[barbarian] - w.g.area_city_guards(area, barbarian), before);
}

#[test]
fn the_guard_squad_holds_the_guards_only() {
    let mut w = world();
    let p0 = w.p0;
    let plot = w.g.city_plot(w.city);
    let hero = w.unit(p0, "UNIT_DONAL", 5, 5);
    w.g.player_army_sync(p0);
    let layouts = w.g.squad_layouts_at(p0, plot);
    let guard_squads: Vec<_> = layouts.iter().filter(|l| l.body == SquadBody::Guard(w.city)).collect();
    assert_eq!(guard_squads.len(), 1, "one guard squad");
    assert!(!guard_squads[0].hand_set, "Auto");
    assert_eq!(guard_squads[0].units().len(), w.full());
    let s = guard_squads[0].squad.expect("synced");
    assert!(w.g.squad_move(p0, hero, SquadDest::Squad(s), None).is_err(), "a hero cannot enter it");
    let g0 = w.guards()[0];
    assert!(w.g.squad_move(p0, g0, SquadDest::New, None).is_err(), "a guard stays in it");
    assert!(w.g.squad_rehome(p0, g0, SquadBody::Garrison(w.city)).is_err());
    assert!(w.g.squad_auto_sort(p0, &[s]).is_ok());
    assert!(w.g.squad_bodies_to_sort(p0).iter().all(|&(_, b)| !matches!(b, SquadBody::Guard(_))));
    assert_eq!(w.g.unit_squad_body(g0), SquadBody::Guard(w.city));
    assert_eq!(w.g.units[g0].squad, Some(s));
    // Never in the sally force.
    assert!(w.g.city_sally_squads(w.city).iter().all(|f| f.body != SquadBody::Guard(w.city)));
}

#[test]
fn a_save_keeps_the_guards_their_squad_and_the_muster() {
    let mut w = world();
    w.g.unit_remove_quietly(w.guards()[0]);
    w.g.city_do_guards(w.city);
    w.g.player_army_sync(w.p0);
    let g2 = Game::load(w.g.d, &w.g.save()).expect("a save of this build");
    assert_eq!(g2.cities[w.city].guard_muster, 50);
    assert_eq!(g2.city_guard_units(w.city), w.guards());
    for u in w.guards() {
        assert_eq!(g2.units[u].squad, w.g.units[u].squad);
        assert_eq!(g2.units[u].group, w.g.units[u].group);
    }
    let s = w.g.units[w.guards()[0]].squad.unwrap();
    assert_eq!(g2.squads[s].body, SquadBody::Guard(w.city));
}

/// A save in the middle of a conquered city's occupation keeps its weak guards' damage and its
/// stopped muster; the resumed game plays on as the original (the muster after the occupation,
/// the healing out of siege).
#[test]
fn a_save_keeps_a_conquered_citys_weak_guards() {
    let mut w = world();
    let c = w.g.player_init_city(w.p0, 12, 5, true, true);
    w.g.city_set_population(c, 5);
    let plot = w.g.city_plot(c);
    w.war();
    w.g.player_acquire_city(w.p1, c, true, false, true);
    let new = w.g.map.plots[plot].plot_city.unwrap();
    w.g.unit_kill(w.g.city_guard_units(new)[0], false, None);
    w.g.city_do_guards(new);
    w.g.player_army_sync(w.p1);
    let mut g2 = Game::load(w.g.d, &w.g.save()).expect("a save of this build");
    let guards = w.g.city_guard_units(new);
    assert_eq!(g2.city_guard_units(new), guards);
    for &u in &guards {
        assert_eq!(g2.units[u].damage, w.g.units[u].damage);
        assert_eq!(g2.unit_curr_hit_points(u), conquest_hp(&w.g));
        assert_eq!((g2.units[u].group, g2.units[u].squad), (w.g.units[u].group, w.g.units[u].squad));
    }
    assert_eq!(g2.city_guard_muster(new), w.g.city_guard_muster(new));
    for g in [&mut w.g, &mut g2] {
        g.city_set_occupation_timer(new, 0);
        g.city_do_guards(new);
        g.city_do_guards(new);
        for u in g.city_guard_units(new) {
            g.unit_do_heal(u);
        }
    }
    let hp = |g: &Game| g.city_guard_units(new).iter().map(|&u| (u, g.units[u].damage)).collect::<Vec<_>>();
    assert_eq!(hp(&g2), hp(&w.g), "the resumed game plays on as the original");
    assert_eq!(g2.city_guard_units(new).len() as i32, g2.city_guard_cap(new));
}

#[test]
fn a_dying_player_leaves_no_guard_to_the_barbarians() {
    let mut w = world();
    let barbarian = w.g.barbarian_player();
    let before = w.g.players[barbarian].units.len();
    w.g.player_kill_units(w.p0);
    assert_eq!(w.g.player_num_city_guards(w.p0), 0);
    assert_eq!(w.g.players[barbarian].units.len(), before, "none betrayed");
}

/// A guard's Force counts its city's defence, which grows it in a battle (the map's stack tag and
/// the Threat line read it), and its calculation says so.
#[test]
fn a_guards_force_counts_its_citys_defence() {
    let mut w = world();
    let c = w.city;
    let town = w.guards()[0];
    assert_eq!(w.g.city_guard_defense(c), 0);
    assert_eq!(w.g.unit_force(town), w.g.unit_rating(town) * 10);
    assert!(w.g.unit_force_calc(town).is_empty());
    w.build(c, "BUILDING_WALLS");
    let guard = w.guards()[0];
    let (def, rating) = (w.g.city_guard_defense(c), w.g.unit_rating(guard));
    assert!(def > 0);
    assert_eq!(w.g.unit_force(guard), rating * 10 * (100 + def) / 100);
    assert_eq!(w.g.unit_force_calc(guard), vec![format!("Base {rating} × {}% city defence = {}.", 100 + def, (w.g.unit_force(guard) + 5) / 10)]);
    // A soldier in the same city: no such factor.
    let axe = w.unit(w.p0, "UNIT_AXEMAN", 5, 5);
    assert_eq!(w.g.unit_force(axe), w.g.unit_rating(axe) * 10);
}

/// The Sanctuary perk heals a besieged city's garrison, never its guards.
#[test]
fn a_sanctuary_heals_no_guard_under_siege() {
    let mut w = world();
    w.g.cities[w.city].specialty = Some(ffh_core::city::specialties::HEALING);
    let g0 = w.guards()[0];
    let soldier = w.unit(w.p0, "UNIT_WARRIOR", 5, 5);
    w.war();
    let besieger = w.unit(w.p1, "UNIT_WARRIOR", 6, 5);
    for (besieged, left) in [(true, 50), (false, 0)] {
        if !besieged {
            w.g.unit_kill(besieger, false, None);
        }
        assert_eq!(w.g.city_is_besieged(w.city), besieged);
        for u in [g0, soldier] {
            w.g.units[u].damage = 50;
            w.g.unit_do_turn(u);
        }
        assert_eq!((w.g.units[g0].damage, w.g.units[soldier].damage), (left, 0));
    }
}
