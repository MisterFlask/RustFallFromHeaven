//! The first soldiers' price (docs/START.md, "The first soldiers"): the first `FIRST_SOLDIERS`
//! soldiers a player trains cost `FIRST_SOLDIER_DISCOUNT` hammers less, once a game.
mod military;

use ffh_core::ids::*;
use ffh_data::*;
use military::*;

/// Trains one `unit` in the home city through its queue.
fn train(w: &mut World, unit: UnitType) -> UnitId {
    let had = w.g.players[P0].units.clone();
    w.g.city_push_order(w.home, OrderType::ORDER_TRAIN, unit.i(), -1, false, false, false, false);
    w.g.cities[w.home].unit_production[unit] = w.g.city_production_needed_unit(w.home, unit);
    w.g.city_pop_order(w.home, 0, true, false);
    let new: Vec<UnitId> = w.g.players[P0].units.iter().copied().filter(|u| !had.contains(u)).collect();
    assert_eq!(new.len(), 1);
    new[0]
}

#[test]
fn the_first_soldiers_cost_less_once_a_game() {
    let mut w = world();
    let d = w.g.d;
    let (warrior, worker) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<UnitType>("UNIT_WORKER"));
    let n = d.defines.first_soldiers;
    w.g.players[P0].soldiers_trained.0 = n;
    let full = w.g.city_production_needed_unit(w.home, warrior);
    assert_eq!(w.g.city_first_soldier_saving(w.home, warrior), None);
    w.g.players[P0].soldiers_trained.0 = 0;
    let first = w.g.city_production_needed_unit(w.home, warrior);
    assert!(first < full);
    assert_eq!(w.g.city_first_soldier_saving(w.home, warrior), Some((full - first, n)));

    // A Worker is no soldier: its price has nothing off, and it uses up nothing.
    assert_eq!(w.g.city_first_soldier_saving(w.home, worker), None);
    train(&mut w, worker);
    assert_eq!(w.g.player_first_soldiers_left(P0), n);
    // Nor does a soldier that was not trained.
    w.unit("UNIT_WARRIOR", 10, 6);
    assert_eq!(w.g.player_first_soldiers_left(P0), n);

    for i in 0..n {
        assert_eq!(w.g.player_first_soldiers_left(P0), n - i);
        assert_eq!(w.g.city_production_needed_unit(w.home, warrior), first);
        // Its loss gives nothing back.
        let u = train(&mut w, warrior);
        w.g.unit_kill(u, false, None);
    }
    assert_eq!(w.g.player_first_soldiers_left(P0), 0);
    assert_eq!(w.g.city_production_needed_unit(w.home, warrior), full);
}
