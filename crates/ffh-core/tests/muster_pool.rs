//! The pool (docs/MUSTER.md, section 6; `army/muster.rs`): a commissioned army's picks are paid by
//! every city of its owner. The levy off every city's production, what the cities give, the
//! spending (oldest muster first, overflow, nothing kept), the lower percent, a paused muster,
//! the class count and the 20-place bound, a pick that can no longer be trained, the end, a turn
//! and a save. Every situation is built by hand.

mod military;

use ffh_core::army::Station;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;
use military::*;

/// A commissioned army of `n` warriors in city `c` (Military State adopted).
fn commissioned(w: &mut World, c: CityId, n: usize) -> ArmyId {
    if w.g.player_commission_civic(P0).is_none() {
        w.adopt();
    }
    let a = w.army_in(c, n);
    w.g.army_commission(P0, a).unwrap();
    a
}

fn cost(w: &World, c: CityId, name: &str) -> i32 {
    w.g.city_production_needed_unit(c, w.ty(name))
}

/// What the cities give at `percent` (each city's rounded down).
fn gives(w: &World, percent: i32) -> i32 {
    [w.home, w.port].iter().map(|&c| w.g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) * percent / 100).sum()
}

/// The percent the levy should be for `need` (docs/MUSTER.md, section 6): the lowest at which
/// the cities' gives cover it, at most the full one.
fn expected_percent(w: &World, need: i32) -> i32 {
    let full = w.g.d.defines.muster_pool_percent;
    if need <= 0 {
        return 0;
    }
    (1..full).find(|&percent| gives(w, percent) >= need).unwrap_or(full)
}

#[test]
fn the_levy_and_the_pool() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    assert!(w.g.army_muster_from_pool(a));
    assert_eq!(w.g.army_muster_paid_by(a), "Paid by: the pool. Every city gives 30% of its production.");
    assert_eq!(w.g.players[P0].muster_levy_percent, 0);
    let cities = [w.home, w.port];
    let before: Vec<i32> = cities.iter().map(|&c| w.g.city_current_production_difference(c, false, false)).collect();
    w.g.army_muster(P0, a, &[warrior; 4], None).unwrap();
    assert_eq!(w.g.armies[a].station, Station::Muster(w.home));
    assert_eq!(w.g.armies[a].muster_picks.len(), 4);
    assert!(w.g.cities[w.home].order_queue.is_empty());
    assert_eq!(w.making("UNIT_WARRIOR"), 4);
    let c = cost(&w, w.home, "UNIT_WARRIOR");
    let percent = w.g.players[P0].muster_levy_percent;
    assert!(percent > 0);
    assert_eq!(percent, expected_percent(&w, 4 * c));
    // Every city's production drops by its levy.
    for (i, &city) in cities.iter().enumerate() {
        let levy = w.g.city_muster_levy(city);
        assert_eq!(levy, w.g.city_yield_rate(city, YieldType::YIELD_PRODUCTION) * percent / 100);
        assert!(levy > 0);
        assert_eq!(before[i] - w.g.city_current_production_difference(city, false, false), levy);
    }
    // The pool's calculation.
    let calc = w.g.player_muster_pool_calc(P0);
    let home_rate = w.g.city_yield_rate(w.home, YieldType::YIELD_PRODUCTION);
    assert_eq!(calc[0], format!("{}: {percent}% × {home_rate} = {}.", w.city_name(w.home), home_rate * percent / 100));
    assert_eq!(calc.last().unwrap(), &format!("Pool: {} per turn.", w.g.city_muster_levy(w.home) + w.g.city_muster_levy(w.port)));
    // A city producing gives its levy to the pool.
    let levy = w.g.city_muster_levy(w.home);
    w.g.city_do_production(w.home, true);
    assert_eq!(w.g.players[P0].muster_pool, levy);
    // The pool spent: two picks paid, the overflow kept as the muster's progress, the pool empty.
    w.g.cities[w.home].free_experience = 1;
    let xp = w.g.city_production_experience(w.home, Some(warrior));
    assert!(xp >= 1);
    w.g.players[P0].muster_pool = 2 * c + 3;
    let before_units = w.g.army_units(a);
    w.g.player_muster_pool_turn(P0);
    let new: Vec<UnitId> = w.g.army_units(a).into_iter().filter(|u| !before_units.contains(u)).collect();
    assert_eq!(new.len(), 2);
    for &u in &new {
        assert_eq!(w.g.units[u].unit_type, warrior);
        assert_eq!(w.g.units[u].army, Some(a));
        assert_eq!(w.g.units[u].experience, xp);
    }
    assert_eq!(w.g.armies[a].muster_picks.len(), 2);
    assert_eq!(w.g.armies[a].muster_progress, 3);
    assert_eq!(w.g.players[P0].muster_pool, 0);
    assert_eq!(w.making("UNIT_WARRIOR"), 2);
    assert!(w.told("Warrior joined the 1st Army."));
    // The estimates: the picks' cost less the progress, over the full pool.
    let full = w.g.player_muster_pool_full(P0);
    let turns = |need: i32| ((need + full - 1) / full).max(1);
    let picks = w.g.army_muster_picks(a);
    assert_eq!(picks, vec![(0, warrior, turns(c - 3)), (1, warrior, turns(2 * c - 3))]);
    assert_eq!(w.g.army_muster_turns(a, warrior), turns(3 * c - 3));
    ffh_harness::check::check(&w.g);
}

#[test]
fn the_oldest_muster_first_and_the_overflow() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    let b = { let c = w.port; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    w.g.army_muster(P0, b, &[warrior, warrior], None).unwrap();
    // b's order is the older.
    w.g.armies[b].muster_since -= 1;
    assert_eq!(w.g.player_pool_musters(P0), vec![b, a]);
    let (ch, cp) = (cost(&w, w.home, "UNIT_WARRIOR"), cost(&w, w.port, "UNIT_WARRIOR"));
    w.g.players[P0].muster_pool = cp + 1;
    w.g.player_muster_pool_turn(P0);
    assert_eq!((w.g.armies[b].muster_picks.len(), w.g.armies[b].muster_progress), (1, 1));
    assert_eq!((w.g.armies[a].muster_picks.len(), w.g.armies[a].muster_progress), (1, 0));
    // The rest of b's need, then a's, and 5 left over: lost.
    w.g.players[P0].muster_pool = (cp - 1) + ch + 5;
    w.g.player_muster_pool_turn(P0);
    assert_eq!(w.g.army_units(b).len(), 4);
    assert_eq!(w.g.army_units(a).len(), 3);
    assert_eq!(w.g.armies[a].station, Station::None);
    assert_eq!(w.g.armies[b].station, Station::None);
    assert!(w.g.armies[a].muster_picks.is_empty() && w.g.armies[a].muster_progress == 0 && w.g.armies[b].muster_progress == 0);
    assert_eq!(w.g.players[P0].muster_pool, 0);
    assert_eq!(w.g.players[P0].muster_levy_percent, 0);
    assert!(w.told(&format!("1st Army: muster complete in {}.", w.city_name(w.home))));
    assert_eq!(w.making("UNIT_WARRIOR"), 0);
    ffh_harness::check::check(&w.g);
}

#[test]
fn the_lower_percent_when_little_is_needed() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    w.g.city_change_base_yield_rate(w.home, YieldType::YIELD_PRODUCTION, 300);
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    let c = cost(&w, w.home, "UNIT_WARRIOR");
    let percent = w.g.players[P0].muster_levy_percent;
    assert_eq!(percent, expected_percent(&w, c));
    assert!(percent < w.g.d.defines.muster_pool_percent, "{percent}");
    // The lowest percent that pays the pick in one turn: the gives cover it, one percent less
    // would not.
    assert!(gives(&w, percent) >= c, "{percent}% gives {} of {c}", gives(&w, percent));
    assert!(gives(&w, percent - 1) < c, "{}% gives {} of {c}", percent - 1, gives(&w, percent - 1));
    assert_eq!(w.g.army_muster_picks(a)[0].2, 1);
    let calc = w.g.player_muster_pool_calc(P0);
    assert!(calc[0].contains(&format!("{percent}% ×")), "{calc:?}");
    // The turn pays it: both cities produce, the pool is spent, the unit joins.
    let n = w.g.army_units(a).len();
    for city in [w.home, w.port] {
        w.g.city_do_production(city, false);
    }
    w.g.player_muster_pool_turn(P0);
    assert_eq!(w.g.army_units(a).len(), n + 1);
}

/// A city with nothing to build gives the pool as well.
#[test]
fn an_idle_city_gives() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior; 4], None).unwrap();
    assert!(w.g.cities[w.port].order_queue.is_empty());
    let levy = w.g.city_muster_levy(w.port);
    assert!(levy > 0);
    w.g.city_do_production(w.port, false);
    assert_eq!(w.g.players[P0].muster_pool, levy);
}

#[test]
fn a_paused_muster() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert!(w.g.players[P0].muster_levy_percent > 0);
    let before = w.g.city_current_production_difference(w.port, false, false);
    // Besieged after the order: the muster holds, but is passed over and the cities give nothing.
    w.g.cities[w.home].besieged_by_bombard = true;
    w.g.player_muster_update_levy(P0);
    assert_eq!(w.g.armies[a].station, Station::Muster(w.home));
    assert!(w.g.player_pool_musters(P0).is_empty());
    assert_eq!(w.g.players[P0].muster_levy_percent, 0);
    assert_eq!(w.g.city_muster_levy(w.port), 0);
    assert!(w.g.city_current_production_difference(w.port, false, false) > before);
    w.g.players[P0].muster_pool = 1000;
    w.g.player_muster_pool_turn(P0);
    assert_eq!(w.g.army_units(a).len(), 2);
    assert_eq!(w.g.armies[a].muster_picks.len(), 1);
    assert_eq!(w.g.players[P0].muster_pool, 0);
}

#[test]
fn the_class_count_the_bound_and_the_end() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 17) };
    // All or nothing: a fourth pick would make 21 places.
    let over = Some("An army covers 20 places. This army and its orders hold 17.".to_string());
    assert_eq!(w.g.army_muster_command_refusal(a, &[warrior; 4]), over);
    assert_eq!(w.g.army_muster_command_refusal(a, &[warrior; 3]), None);
    assert_eq!(w.g.army_muster_command_refusal(a, &[]), Some("No units picked.".to_string()));
    assert_eq!(w.g.army_muster(P0, a, &[warrior; 4], None), Err(over.unwrap()));
    assert!(w.g.armies[a].muster_picks.is_empty());
    assert_eq!(w.g.armies[a].station, Station::None);
    assert_eq!(w.making("UNIT_WARRIOR"), 0);
    w.g.army_muster(P0, a, &[warrior; 2], None).unwrap();
    assert_eq!(w.making("UNIT_WARRIOR"), 2);
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert_eq!(w.g.army_muster_pick_refusal(a, warrior), Some("An army covers 20 places. This army and its orders hold 20.".to_string()));
    assert_eq!(w.making("UNIT_WARRIOR"), 3);
    // Removing a pick keeps the progress; removing the last ends the muster.
    w.g.armies[a].muster_progress = 5;
    w.g.army_muster_remove(P0, a, 2).unwrap();
    assert_eq!((w.g.armies[a].muster_picks.len(), w.g.armies[a].muster_progress, w.making("UNIT_WARRIOR")), (2, 5, 2));
    assert!(w.g.army_muster_remove(P0, a, 5).is_err());
    // Ended by its owner: the picks and the progress dropped.
    w.g.army_set_station(P0, a, Station::None).unwrap();
    assert!(w.g.armies[a].muster_picks.is_empty());
    assert_eq!((w.g.armies[a].muster_progress, w.making("UNIT_WARRIOR"), w.g.players[P0].muster_levy_percent), (0, 0, 0));
    assert!(w.told("(its order). 2 orders dropped."));
    // Taking the commission back ends a pool muster too.
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    w.g.army_decommission(P0, a).unwrap();
    assert!(w.g.armies[a].muster_picks.is_empty() && w.g.armies[a].station == Station::None);
    assert!(w.told("(army dissolved). 1 order dropped."));
    assert_eq!(w.making("UNIT_WARRIOR"), 0);
    // A city-paid muster's picks are queued; the same army commissioned again musters from the
    // pool.
    w.g.army_muster(P0, a, &[warrior], None).unwrap();
    assert_eq!(w.g.army_muster_paid_by(a), format!("Paid by: {}.", w.city_name(w.home)));
    assert!(w.g.armies[a].muster_picks.is_empty());
    assert_eq!(w.g.cities[w.home].order_queue.len(), 1);
    ffh_harness::check::check(&w.g);
}

#[test]
fn a_pick_that_can_no_longer_be_trained_is_dropped() {
    let mut w = world();
    let (axeman, warrior) = (w.ty("UNIT_AXEMAN"), w.ty("UNIT_WARRIOR"));
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    // The Axeman needs a Training Yard: built, picked, then gone.
    let class = w.g.d.t::<BuildingClassType>("BUILDINGCLASS_TRAINING_YARD");
    let yard = w.g.d.buildings.keys().find(|&b| w.g.d.buildings[b].building_class_type == Some(class)).expect("a training yard");
    w.g.city_set_num_real_building(w.home, yard, 1);
    assert!(w.g.city_can_train(w.home, axeman, false, false, false, false));
    w.g.army_muster(P0, a, &[axeman, warrior], None).unwrap();
    w.g.city_set_num_real_building(w.home, yard, 0);
    assert!(!w.g.city_can_train(w.home, axeman, true, false, false, false));
    let (ca, cw) = (cost(&w, w.home, "UNIT_AXEMAN"), cost(&w, w.home, "UNIT_WARRIOR"));
    w.g.players[P0].muster_pool = ca + cw;
    w.g.player_muster_pool_turn(P0);
    assert!(w.told(&format!("1st Army: {} cannot train Axeman. The order is dropped.", w.city_name(w.home))));
    // Its production went on to the warrior.
    let units = w.g.army_units(a);
    assert_eq!(units.len(), 3);
    assert!(units.iter().all(|&u| w.g.units[u].unit_type == warrior));
    assert_eq!(w.g.armies[a].station, Station::None);
    assert_eq!((w.making("UNIT_AXEMAN"), w.making("UNIT_WARRIOR")), (0, 0));
    ffh_harness::check::check(&w.g);
}

#[test]
fn a_turn_with_a_pool_muster() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior; 3], None).unwrap();
    let c = cost(&w, w.home, "UNIT_WARRIOR");
    // (The cities build something: a city with nothing to build gives nothing.)
    let worker = w.ty("UNIT_WORKER");
    for city in [w.home, w.port] {
        w.g.city_push_order(city, OrderType::ORDER_TRAIN, worker.i(), -1, false, false, false, false);
    }
    w.g.player_do_turn(P0);
    // (What the cities give depends on their yields, which the turn recalculates: the pool's
    // accounting is checked, not an amount.)
    let delivered = w.g.army_units(a).len() as i32 - 2;
    assert!(delivered >= 0 && w.g.armies[a].muster_progress < c);
    assert_eq!(w.g.armies[a].muster_picks.len() as i32, 3 - delivered);
    assert_eq!(w.making("UNIT_WARRIOR"), 3 - delivered);
    assert_eq!(w.g.players[P0].muster_pool, 0);
    ffh_harness::check::check(&w.g);
}

/// A besieging bombard pauses its city's muster through the owner's turn, as a besieging army does,
/// and ends with it (the entity audit, F1437).
#[test]
fn a_besieging_bombard_holds_through_the_pool() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    let b = { let c = w.port; commissioned(&mut w, c, 2) };
    // (Picks enough that the port's muster takes all the pool gives.)
    w.g.army_muster(P0, a, &[warrior; 3], None).unwrap();
    w.g.army_muster(P0, b, &[warrior; 3], None).unwrap();
    let worker = w.ty("UNIT_WORKER");
    for city in [w.home, w.port] {
        w.g.city_push_order(city, OrderType::ORDER_TRAIN, worker.i(), -1, false, false, false, false);
    }
    // (Some production in the pool already, so that there is something to spend whatever the turn's
    // yields; the bombarded city's muster is the older, first in line.)
    w.g.players[P0].muster_pool = 10;
    w.g.cities[w.home].besieged_by_bombard = true;
    assert_eq!(w.g.army_muster_paused(a), Some("besieged"));
    w.g.player_do_turn(P0);
    assert_eq!((w.g.armies[a].muster_progress, w.g.armies[a].muster_picks.len()), (0, 3), "nothing for the bombarded city");
    assert!(w.g.armies[b].muster_progress > 0 || w.g.armies[b].muster_picks.len() < 3, "the other muster is paid");
    // Then the siege is over, and the levy counts the muster again.
    assert!(!w.g.cities[w.home].besieged_by_bombard);
    assert_eq!(w.g.army_muster_paused(a), None);
    assert!(w.g.player_pool_musters(P0).contains(&a));
    assert!(w.g.players[P0].muster_levy_percent > 0);
}

#[test]
fn a_pool_muster_survives_a_save() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior; 2], None).unwrap();
    w.g.armies[a].muster_progress = 4;
    ffh_harness::check::check(&w.g);
    let bytes = w.g.save();
    let h = Game::load(w.g.d, &bytes).unwrap();
    assert_eq!(h.armies[a], w.g.armies[a]);
    assert_eq!(h.players[P0].muster_levy_percent, w.g.players[P0].muster_levy_percent);
    assert_eq!(h.players[P0].unit_class_making, w.g.players[P0].unit_class_making);
    assert_eq!(h.save(), bytes);
}

#[test]
fn pool_queue_paused_and_unit_turns_queries() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.home; commissioned(&mut w, c, 2) };
    let b = { let c = w.port; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior; 3], None).unwrap();
    w.g.army_muster(P0, b, &[warrior; 2], None).unwrap();
    // Standalone unit turns do not grow as picks accumulate.
    let full = w.g.player_muster_pool_full(P0);
    let c = cost(&w, w.home, "UNIT_WARRIOR");
    assert_eq!(w.g.army_muster_unit_turns(a, warrior), ((c + full - 1) / full).max(1));
    assert_eq!(w.g.army_muster_unit_cost(a, warrior), c);
    assert_eq!(w.g.army_muster_unit_class_room(a, warrior), None);
    // Queue order: a is #1 of 2, b is #2 of 2 with a's remaining need ahead of it.
    assert_eq!(w.g.army_muster_pool_position(a), Some((1, 2)));
    assert_eq!(w.g.army_muster_pool_position(b), Some((2, 2)));
    assert_eq!(w.g.army_muster_pool_ahead_cost(a), 0);
    assert_eq!(w.g.army_muster_pool_ahead_cost(b), w.g.army_muster_need(a));
    // Paused reason: siege on b's city.
    assert_eq!(w.g.army_muster_paused(b), None);
    w.g.cities[w.port].besieged_by_bombard = true;
    assert_eq!(w.g.army_muster_paused(b), Some("besieged"));
    assert_eq!(w.g.army_muster_pool_position(a), Some((1, 1)));
    assert_eq!(w.g.army_muster_pool_position(b), None);
}

/// The harness's disagreements about armies (the rest of a turn's end is not reached here).
fn army_violations(g: &Game) -> Vec<String> {
    ffh_harness::check::violations(g).into_iter().filter(|v| v.kind == "armies").map(|v| v.detail).collect()
}

/// The Mercurian Gate sends the city's units outside: a muster there ends at once, with its picks
/// and its levy (F1297).
#[test]
fn the_mercurian_gate_ends_a_muster_in_its_city() {
    let mut w = world();
    let warrior = w.ty("UNIT_WARRIOR");
    let a = { let c = w.port; commissioned(&mut w, c, 2) };
    w.g.army_muster(P0, a, &[warrior; 4], None).unwrap();
    assert_eq!(w.g.armies[a].station, Station::Muster(w.port));
    assert!(w.g.players[P0].muster_levy_percent > 0);
    let gate = w.g.d.t::<BuildingType>("BUILDING_MERCURIAN_GATE");
    w.g.city_set_num_real_building(w.port, gate, 1);
    w.g.ev_building_built(w.port, gate);
    assert_eq!(w.g.army_units(a).len(), 2);
    assert_ne!(w.g.army_plot(a), Some(w.g.city_plot(w.port)), "the army stepped aside");
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(w.g.armies[a].muster_picks.is_empty());
    assert_eq!(w.g.players[P0].muster_levy_percent, 0);
    assert_eq!(w.making("UNIT_WARRIOR"), 0);
    assert_eq!(army_violations(&w.g), Vec::<String>::new());
}

/// With no clear tile beside the Gate's city, its units stay and the Mercurians come all the same
/// (F1959).
#[test]
fn the_mercurians_come_through_a_gate_with_no_clear_tile_beside_it() {
    let mut w = world();
    let u = w.unit("UNIT_WARRIOR", 5, 2);
    let city = w.g.city_plot(w.port);
    for (x, y) in [(4, 2), (6, 2), (4, 3), (5, 3), (6, 3)] {
        let q = w.g.map.plot_xy(x, y).unwrap();
        w.g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
    }
    assert_eq!(w.g.cf_find_clear_plot(None, city), None);
    let gate = w.g.d.t::<BuildingType>("BUILDING_MERCURIAN_GATE");
    w.g.city_set_num_real_building(w.port, gate, 1);
    w.g.ev_building_built(w.port, gate);
    let mercurians = w.g.d.t::<CivilizationType>("CIVILIZATION_MERCURIANS");
    let np = w.g.player_ids().find(|&p| w.g.player_get_civilization_type(p) == Some(mercurians)).expect("the Mercurians");
    assert_eq!(w.g.players[np].team, w.g.players[P0].team);
    let basium = w.ty("UNIT_BASIUM");
    assert!(w.g.map.plots[city].units.iter().any(|&v| w.g.units[v].owner == np && w.g.units[v].unit_type == basium));
    assert_eq!(w.g.unit_plot(u), city, "the city's unit stays");
}

/// An army that flees a dragon's Roar out of its city musters there no more (F1297).
#[test]
fn roar_ends_the_muster_of_an_army_that_flees() {
    let mut w = world();
    let d = w.g.d;
    let (warrior, p1) = (w.ty("UNIT_WARRIOR"), PlayerId(1));
    let (t0, t1) = (w.g.players[P0].team, w.g.players[p1].team);
    w.g.team_declare_war(t1, t0, false, None);
    let a = { let c = w.home; w.army_in(c, 1) };
    w.g.army_muster(P0, a, &[warrior; 2], None).unwrap();
    assert_eq!(w.g.armies[a].station, Station::Muster(w.home));
    let u = w.g.army_units(a)[0];
    let dragon = w.g.player_init_unit(p1, warrior, 2, 6, None, None);
    w.g.unit_set_has_promotion(dragon, d.t::<PromotionType>("PROMOTION_DRAGON"), true);
    let (roar, city) = (d.t::<SpellType>("SPELL_ROAR"), w.g.city_plot(w.home));
    // (The least chance to resist is 5%: it roars until the soldier runs.)
    w.g.units[u].resist = -1000;
    for _ in 0..50 {
        if w.g.unit_plot(u) == city {
            w.g.unit_cast(dragon, roar);
        }
    }
    assert_ne!(w.g.unit_plot(u), city, "the soldier fled");
    assert_eq!(w.g.armies[a].station, Station::None);
    assert!(w.g.cities[w.home].order_queue.iter().all(|o| o.muster.is_none()));
    assert_eq!(army_violations(&w.g), Vec::<String>::new());
}

/// An immortal that dies outside a battle returns to the capital, and its muster elsewhere ends
/// with the delayed deaths, on another player's turn as at the start of its owner's.
#[test]
fn the_rebirth_of_an_immortal_ends_its_muster() {
    for own_turn in [false, true] {
        let mut w = world();
        let warrior = w.ty("UNIT_WARRIOR");
        w.g.player_set_capital_city(P0, Some(w.home));
        let a = { let c = w.port; w.army_in(c, 1) };
        w.g.army_muster(P0, a, &[warrior; 2], None).unwrap();
        assert_eq!(w.g.armies[a].station, Station::Muster(w.port));
        let u = w.g.army_units(a)[0];
        w.g.unit_change_immortal(u, 1);
        w.g.unit_set_damage(u, 10_000, Some(PlayerId(1)));
        assert_eq!(w.g.unit_plot(u), w.g.city_plot(w.port), "its death is delayed");
        if own_turn {
            w.g.player_do_turn_units(P0);
        } else {
            w.g.update_timers();
        }
        assert_eq!(w.g.unit_plot(u), w.g.city_plot(w.home), "reborn");
        assert_eq!(w.g.armies[a].station, Station::None);
        assert!(w.g.cities[w.port].order_queue.iter().all(|o| o.muster.is_none()));
        assert_eq!(army_violations(&w.g), Vec::<String>::new());
    }
}
