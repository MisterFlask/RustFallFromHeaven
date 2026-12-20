//! Aristocracy (docs/EMPIRE.md). Two Bannor cities on flat land, with a road that can be cut.
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

fn adopt(g: &mut Game, name: &str) {
    let civic = g.d.t::<CivicType>(name);
    g.player_set_civics(P, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
}

fn tech(g: &mut Game, name: &str) {
    g.team_set_has_tech(g.players[P].team, g.d.t(name), true, Some(P), false, false);
}

fn world() -> (Game, CityId, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    setup.players[0].civ = Some(d.t("CIVILIZATION_BANNOR"));
    setup.players[0].leader = Some(d.t("LEADER_SABATHIEL"));
    setup.players[1].civ = Some(d.t("CIVILIZATION_ELOHIM"));
    setup.players[1].leader = Some(d.t("LEADER_EINION"));
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    g.map = Map::new(d, &MapInitData { grid_w: 20, grid_h: 11, ..Default::default() }, g.num_players(), g.num_teams());
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, d.t("TERRAIN_GRASS"), false);
        g.plot_set_revealed(q, g.players[P].team, true, false, None, false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    g.players[P].human = true;
    g.players[P].turn_active = true;
    let home = g.player_init_city(P, 3, 5, true, true);
    let front = g.player_init_city(P, 7, 5, true, true);
    for x in 3..=7 {
        g.plot_set_route_type(g.map.plot_idx(x, 5).unwrap(), Some(d.t("ROUTE_ROAD")), true);
    }
    assert!(g.city_is_connected_to_capital(front, Some(P)));
    adopt(&mut g, "CIVIC_ARISTOCRACY");
    (g, home, front)
}

fn trains(g: &Game, c: CityId, u: UnitType) -> bool {
    g.city_can_train(c, u, false, false, false, false)
}

#[test]
fn only_the_four_regular_training_buildings_are_shared_and_only_the_building_check() {
    let (mut g, home, front) = world();
    let d = g.d;
    let horse = d.t("BONUS_HORSE");
    for (building, research, name) in [
        ("BUILDING_TRAINING_YARD", "TECH_BRONZE_WORKING", "UNIT_AXEMAN"),
        ("BUILDING_ARCHERY_RANGE", "TECH_ARCHERY", "UNIT_ARCHER"),
        ("BUILDING_HUNTING_LODGE", "TECH_HUNTING", "UNIT_HUNTER"),
        ("BUILDING_STABLE", "TECH_HORSEBACK_RIDING", "UNIT_HORSEMAN"),
    ] {
        let u = d.t(name);
        assert!(!trains(&g, front, u));
        g.city_set_num_real_building(home, d.t(building), 1);
        assert!(!trains(&g, front, u), "still needs {research}");
        tech(&mut g, research);
        if name == "UNIT_HORSEMAN" {
            g.city_change_num_bonuses(front, horse, 1);
            assert_eq!(g.city_training_source(front, u), None, "source needs horses too");
            g.city_change_num_bonuses(home, horse, 1);
            g.city_change_num_bonuses(front, horse, -1);
            assert!(!trains(&g, front, u), "no borrowing the source's horses");
            g.city_change_num_bonuses(front, horse, 1);
        }
        assert_eq!(g.city_training_source(home, u), Some(home));
        assert!(trains(&g, home, u), "{name} at home");
        assert_eq!(g.city_training_source(front, u), Some(home), "{name}");
        assert!(trains(&g, front, u), "{name} at the front");
        assert!(!g.city_can_upgrade(front, u, false, false, false, false), "upgrades stay local");
        assert!(g.city_can_upgrade(home, u, false, false, false, false));
    }
    // A different civilization's replacement, a national unit, and the Siege Workshop.
    assert!(!trains(&g, front, d.t("UNIT_SWORDSMAN")));
    tech(&mut g, "TECH_MITHRIL_WEAPONS");
    tech(&mut g, "TECH_CONSTRUCTION");
    g.city_set_num_real_building(home, d.t("BUILDING_SIEGE_WORKSHOP"), 1);
    for name in ["UNIT_PHALANX", "UNIT_CATAPULT"] {
        let u = d.t(name);
        assert!(trains(&g, home, u), "{name} at home");
        assert!(!trains(&g, front, u), "{name} at the front");
    }
}

#[test]
fn training_depends_on_the_current_road_owner_and_condition_of_both_cities() {
    let (mut g, home, front) = world();
    let d = g.d;
    tech(&mut g, "TECH_BRONZE_WORKING");
    let axe = d.t("UNIT_AXEMAN");
    let yard = d.t("BUILDING_TRAINING_YARD");
    g.city_set_num_real_building(home, yard, 1);
    let road = g.map.plot_idx(5, 5).unwrap();
    assert!(trains(&g, front, axe));
    g.plot_set_route_type(road, None, true);
    assert!(!trains(&g, front, axe));
    g.plot_set_route_type(road, Some(d.t("ROUTE_ROAD")), true);
    for c in [front, home] {
        assert!(trains(&g, front, axe));
        g.cities[c].besieged_by_bombard = true;
        assert!(!trains(&g, front, axe));
        assert!(trains(&g, home, axe), "local recruitment still follows its own rules");
        g.cities[c].besieged_by_bombard = false;
        g.city_set_occupation_timer(c, 2);
        assert!(!trains(&g, front, axe));
        g.city_set_occupation_timer(c, 0);
        g.cities[c].outpost = true;
        assert!(!trains(&g, front, axe));
        g.cities[c].outpost = false;
    }
    assert!(trains(&g, front, axe));
    adopt(&mut g, "CIVIC_CITY_STATES");
    assert!(!trains(&g, front, axe));
    adopt(&mut g, "CIVIC_ARISTOCRACY");
    g.city_set_num_real_building(home, yard, 0);
    let foreign = g.player_init_city(OTHER, 11, 5, true, true);
    g.city_set_num_real_building(foreign, yard, 1);
    g.team_set_vassal(g.players[OTHER].team, g.players[P].team, true, false);
    assert!(!trains(&g, front, axe));
    assert_eq!(g.player_calculate_unit_cost_breakdown(P).soldier_support_limit, 4);
    g.city_set_num_real_building(front, yard, 1);
    assert_eq!(g.city_training_source(front, axe), Some(front));
    assert_eq!(g.city_training_source(home, axe), Some(front));
}

#[test]
fn empire_and_muster_orders_train_locally_and_recheck_access() {
    let (mut g, home, front) = world();
    let d = g.d;
    tech(&mut g, "TECH_BRONZE_WORKING");
    let axe: UnitType = d.t("UNIT_AXEMAN");
    let yard = d.t("BUILDING_TRAINING_YARD");
    let units: Vec<_> = (0..2).map(|_| g.player_init_unit(P, d.t("UNIT_WARRIOR"), 7, 5, None, None)).collect();
    let a = g.army_form(P, &units).unwrap();
    let order = OrderType::ORDER_TRAIN;
    let index = axe.idx() as i32;
    assert!(g.army_muster_pick_refusal(a, axe).is_some());
    assert!(g.city_check_empire_order(P, front, order, index).is_err());
    let xp = g.city_production_experience(front, Some(axe));
    let modifier = g.city_production_modifier_unit(front, axe);
    g.cities[home].free_experience += 10;
    g.city_set_num_real_building(home, yard, 1);
    assert_eq!(g.city_production_experience(front, Some(axe)), xp);
    assert_eq!(g.city_production_modifier_unit(front, axe), modifier);
    g.army_muster(P, a, &[axe], None).unwrap();
    g.city_push_empire_order(P, front, order, index, -1).unwrap();
    let q = &g.cities[front].order_queue;
    assert_eq!(q[0].muster, Some(a));
    assert!(q[1].empire && q[1].muster.is_none());
    assert!(g.city_can_continue_production(front, &q[0]));
    g.cities[front].unit_production[axe] = g.city_production_needed_unit(front, axe);
    g.city_pop_order(front, 0, true, false);
    assert!(g.army_units(a).iter().any(|&u| g.units[u].unit_type == axe && g.units[u].experience == xp));
    g.city_set_num_real_building(home, yard, 0);
    assert!(!g.city_can_continue_production(front, &g.cities[front].order_queue[0]));
}

fn paid_units(g: &mut Game) {
    let free = g.d.handicaps[g.player_get_handicap_type(P).unwrap()].free_units;
    let pl = &mut g.players[P];
    pl.base_free_units = -free;
    pl.free_units_population_percent = 0;
    pl.gold_per_unit = 1;
}

#[test]
fn support_is_limited_by_cities_soldiers_and_ordinary_charges() {
    let (mut g, _, front) = world();
    let d = g.d;
    paid_units(&mut g);
    // Guards and temporary units are already free. Even with many workers there is no payout.
    for _ in 0..6 {
        g.player_init_unit(P, d.t("UNIT_WORKER"), 4, 5, None, None);
    }
    let summon = g.player_init_unit(P, d.t("UNIT_WARRIOR"), 4, 5, None, None);
    g.units[summon].duration = 3;
    let b = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!((b.soldier_support_limit, b.supported_soldiers, b.paid_units, b.soldier_support_saved), (4, 0, 6, 0));
    // A garrison and a soldier in the field draw from the same ordinary support.
    for x in [3, 4] {
        g.player_init_unit(P, d.t("UNIT_WARRIOR"), x, 5, None, None);
    }
    let b = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!((b.supported_soldiers, b.paid_units, b.soldier_support_saved), (2, 6, 2));
    assert_eq!(g.player_soldier_tally(P).garrison_free, 1);
    for _ in 0..4 {
        g.player_init_unit(P, d.t("UNIT_WARRIOR"), 4, 5, None, None);
    }
    assert_eq!(g.player_calculate_unit_cost_breakdown(P).supported_soldiers, 4);
    g.cities[front].outpost = true;
    let b = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!((b.soldier_support_limit, b.supported_soldiers, b.paid_units), (2, 2, 10));
    g.players[P].base_free_units += 11;
    let b = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!((b.supported_soldiers, b.paid_units, b.soldier_support_saved), (1, 0, 1));
    g.players[P].base_free_units += 1;
    let b = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!((b.supported_soldiers, b.paid_units, b.soldier_support_saved), (0, 0, 0));
}

#[test]
fn support_does_not_move_the_curve_or_reduce_other_charges() {
    let (mut g, _, _) = world();
    let d = g.d;
    paid_units(&mut g);
    adopt(&mut g, "CIVIC_CITY_STATES");
    g.players[P].gold_per_military_unit = 1;
    g.players[P].extra_unit_cost = 7;
    for _ in 0..d.defines.soldier_allowance + 5 {
        g.player_init_unit(P, d.t("UNIT_WARRIOR"), 4, 5, None, None);
    }
    // Quote the civic before adopting it, then compare with the actual bill.
    let before = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!(before.soldier_cost, 15);
    let quote = g.player_unit_cost_with_soldier_support(P, 2);
    adopt(&mut g, "CIVIC_ARISTOCRACY");
    let after = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!(after, quote);
    assert_eq!(before.base_unit_cost - after.base_unit_cost, 4);
    assert_eq!(before.cost - after.cost, after.soldier_support_saved);
    assert_eq!((after.soldier_cost, after.military_cost, after.extra_cost), (15, before.military_cost, 7));
    adopt(&mut g, "CIVIC_CITY_STATES");
    assert_eq!(g.player_calculate_unit_cost_breakdown(P), before);
}

#[test]
fn a_commission_can_use_shared_training_but_does_not_keep_a_lost_facility() {
    let (mut g, home, front) = world();
    let d = g.d;
    tech(&mut g, "TECH_ARCHERY");
    let archer = d.t("UNIT_ARCHER");
    let range = d.t("BUILDING_ARCHERY_RANGE");
    g.city_set_num_real_building(home, range, 1);
    adopt(&mut g, "CIVIC_MILITARY_STATE");
    let units: Vec<_> = (0..2).map(|_| g.player_init_unit(P, d.t("UNIT_WARRIOR"), 7, 5, None, None)).collect();
    let army = g.army_form(P, &units).unwrap();
    g.army_commission(P, army).unwrap();
    assert!(g.army_muster_from_pool(army));
    let cost = g.city_production_needed_unit(front, archer);
    g.army_muster(P, army, &[archer, archer], None).unwrap();
    assert!(g.cities[front].order_queue.iter().all(|o| o.muster.is_none()));
    g.players[P].muster_pool = cost;
    g.player_muster_pool_turn(P);
    assert_eq!(g.army_units(army).len(), 3);
    assert_eq!(g.armies[army].muster_picks.len(), 1);
    assert_eq!(g.player_soldier_tally(P).commissioned_free, 3);
    g.city_set_num_real_building(home, range, 0);
    g.players[P].muster_pool = cost;
    g.player_muster_pool_turn(P);
    assert_eq!(g.army_units(army).len(), 3);
    assert!(g.armies[army].muster_picks.is_empty());
    assert!(g.armies[army].commissioned);
}

#[test]
fn support_saves_the_difference_between_scaled_bills() {
    let (mut g, _, _) = world();
    let d = g.d;
    g.setup.players[P.idx()].handicap = Some(d.t("HANDICAP_SETTLER"));
    paid_units(&mut g);
    for _ in 0..5 {
        g.player_init_unit(P, d.t("UNIT_WARRIOR"), 4, 5, None, None);
    }
    // At 70%, 5 gold costs 3 and 1 costs 0. Scaling the discount alone would give 2.
    let b = g.player_calculate_unit_cost_breakdown(P);
    assert_eq!((b.supported_soldiers, b.cost, b.soldier_support_saved), (4, 0, 3));
    assert_eq!(g.player_unit_cost_with_soldier_support(P, 0).cost, 3);
}

#[test]
fn old_saves_lose_only_the_old_farm_delta_once() {
    let (mut g, _, _) = world();
    let d = g.d;
    let farm = d.t("IMPROVEMENT_FARM");
    adopt(&mut g, "CIVIC_AGRARIANISM");
    assert_eq!(g.players[P].improvement_yield_change[farm], [1, -1, 0]);
    // Old Aristocracy contributed [-1, 0, 2] on top of Agrarianism.
    g.players[P].improvement_yield_change[farm] = [0, -1, 2];
    let mut loaded = Game::load(d, &g.save()).unwrap();
    assert_eq!(loaded.players[P].improvement_yield_change[farm], [1, -1, 0]);
    assert_eq!(loaded.player_calculate_unit_cost_breakdown(P).soldier_support_limit, 4);
    let saved = loaded.save();
    assert_eq!(Game::load(d, &saved).unwrap().save(), saved);
    adopt(&mut loaded, "CIVIC_CITY_STATES");
    assert_eq!(loaded.players[P].improvement_yield_change[farm], [1, -1, 0]);
}
