//! The soldiers' upkeep curve (docs/MUSTER.md, section 4; `army/upkeep.rs`): the tally leaves out
//! one squad per city garrison and a commissioned army's 20 places (the units that fill the
//! fewest places first), the curve costs 1 + 2 + .. past the allowance, it is part of the unit
//! cost, and its calculation. Every situation is built by hand.

mod military;

use ffh_core::ids::*;
use ffh_data::*;
use military::*;

/// A large army unit type (2 places in a squad).
fn large_type(w: &World) -> UnitType {
    w.g.d.units.keys().find(|&t| w.g.d.units[t].large && w.g.unit_type_is_army_unit(t)).expect("a large army unit type")
}

#[test]
fn military_state_gives_commissions_not_free_units() {
    let w = world();
    let ms = &w.g.d.civics[w.military_state()];
    assert!(ms.commissions);
    assert_eq!(ms.free_units_population_percent, 0);
    assert_eq!(w.g.d.civics.keys().filter(|&c| w.g.d.civics[c].commissions).count(), 1);
}

#[test]
fn the_tally_and_the_curve() {
    let mut w = world();
    let (hx, hy) = (w.g.cities[w.home].x, w.g.cities[w.home].y);
    let (px, py) = (w.g.cities[w.port].x, w.g.cities[w.port].y);
    // Home's garrison: 7 warriors, 5 left out.
    for _ in 0..7 {
        w.unit("UNIT_WARRIOR", hx, hy);
    }
    // The port's: a large unit and 4 warriors: the warriors fill the squad, the large unit is
    // counted.
    let large = large_type(&w);
    w.g.player_init_unit(P0, large, px, py, None, None);
    for _ in 0..4 {
        w.unit("UNIT_WARRIOR", px, py);
    }
    // A field army of 32.
    w.army(32, 10, 6);
    w.g.player_army_sync(P0);
    let t = w.g.player_soldier_tally(P0);
    assert_eq!((t.soldiers, t.garrison_free, t.commissioned_free, t.counted), (44, 9, 0, 35));
    assert_eq!((t.allowance, t.over, t.cost), (35, 0, 0));
    assert_eq!(w.g.player_soldier_curve_cost(P0), 0);
    assert_eq!(w.g.player_calculate_unit_cost_breakdown(P0).soldier_cost, 0);
    // Past the allowance: 1, then 1 + 2, then 1 + 2 + 3.
    for want in [1, 3, 6] {
        w.unit("UNIT_WARRIOR", 10, 6);
        w.g.player_army_sync(P0);
        assert_eq!(w.g.player_soldier_curve_cost(P0), want);
    }
    // In the unit cost, with the rest, before the handicap's percent (player 0 is human).
    let b = w.g.player_calculate_unit_cost_breakdown(P0);
    assert_eq!(b.soldier_cost, 6);
    let h = &w.g.d.handicaps[w.g.setup.players[0].handicap.unwrap()];
    assert_eq!(b.cost, (b.military_cost + b.base_unit_cost + b.extra_cost + 6) * h.unit_cost_percent / 100);
    assert_eq!(
        w.g.player_soldier_upkeep_calc(P0),
        ["Soldiers: 47.", "In garrisons (5 places per city): 9.", "Counted: 47 − 9 = 38.", "Allowance: 35.", "Past it: 3. Upkeep: 1 + 2 + 3 = 6 gold per turn."]
    );
    // More past it: the sum is shortened.
    for _ in 0..3 {
        w.unit("UNIT_WARRIOR", 10, 6);
    }
    w.g.player_army_sync(P0);
    assert_eq!(w.g.player_soldier_upkeep_calc(P0).last().unwrap(), "Past it: 6. Upkeep: 1 + 2 + … + 6 = 21 gold per turn.");
    // The barbarians pay none.
    assert_eq!(w.g.player_soldier_curve_cost(w.g.barbarian_player()), 0);
}

#[test]
fn a_commissioned_army_is_left_out_up_to_its_places() {
    let mut w = world();
    let large = large_type(&w);
    w.army(22, 10, 6);
    let mut units: Vec<UnitId> = (0..19).map(|_| w.unit("UNIT_WARRIOR", 12, 6)).collect();
    units.push(w.g.player_init_unit(P0, large, 12, 6, None, None));
    w.g.army_form(P0, &units).unwrap();
    // Before the civic: all counted, nothing past the allowance.
    let t = w.g.player_soldier_tally(P0);
    assert_eq!((t.soldiers, t.counted), (42, 42));
    assert_eq!(w.g.player_soldier_upkeep_calc(P0), ["Soldiers: 42.", "Allowance: 35.", "Past it: 7. Upkeep: 1 + 2 + … + 7 = 28 gold per turn."]);
    // Adopted: both commissioned (2 cities: a cap of 2). 20 of the 22 left out; of the other, the
    // 19 warriors (the large unit would make 21 places).
    w.adopt();
    assert_eq!(w.g.player_commissions(P0), 2);
    let t = w.g.player_soldier_tally(P0);
    assert_eq!((t.soldiers, t.commissioned_free, t.counted, t.cost), (42, 39, 3, 0));
    assert_eq!(
        w.g.player_soldier_upkeep_calc(P0),
        ["Soldiers: 42.", "In armies (20 places each): 39.", "Counted: 42 − 39 = 3.", "Allowance: 35.", "Past it: 0."]
    );
}

/// The creatures a Planar Gate calls cost nothing: no ordinary upkeep, no soldier's place on the
/// curve, no other unit's free place, and no supply outside the borders (the owner, 2027-01-01).
#[test]
fn gate_creatures_cost_no_upkeep() {
    let mut w = world();
    let d = w.g.d;
    w.army(36, 10, 6);
    w.g.player_army_sync(P0);
    let (tally, cost) = (w.g.player_soldier_tally(P0), w.g.player_calculate_unit_cost(P0));
    assert_eq!(tally.cost, 1);
    let creatures: Vec<UnitType> = d.units.keys().filter(|&u| d.units[u].gate_charge > 0).collect();
    assert_eq!(creatures.len(), 7);
    for &u in &creatures {
        assert!(d.units[u].no_upkeep, "{}", d.units[u].base.type_);
        for _ in 0..10 {
            w.g.player_init_unit(P0, u, 10, 6, None, None);
        }
    }
    w.g.player_army_sync(P0);
    let now = w.g.player_soldier_tally(P0);
    assert_eq!((now.soldiers, now.no_upkeep, now.counted, now.cost), (tally.soldiers, 70, tally.counted, tally.cost));
    assert_eq!(w.g.player_calculate_unit_cost(P0), cost);
    let calc = w.g.player_soldier_upkeep_calc(P0);
    assert!(calc.starts_with(&["Soldiers: 106.".to_string(), "No upkeep: 70.".to_string(), "Counted: 106 − 70 = 36.".to_string()]), "{calc:?}");

    // Outside the borders: only the others cost supply.
    let out = w.g.map.plot_ids().find(|&q| w.g.map.plots[q].owner.is_none() && !w.g.plot_is_water(q) && w.g.map.plots[q].units.is_empty()).unwrap();
    let (x, y) = w.g.map.xy(out);
    let paid = |g: &ffh_core::game::Game| g.player_calculate_unit_supply_breakdown(P0).paid_units;
    for _ in 0..10 {
        w.g.player_init_unit(P0, d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None);
    }
    let before = paid(&w.g);
    assert!(before > 0);
    for _ in 0..10 {
        w.g.player_init_unit(P0, creatures[0], x, y, None, None);
    }
    assert_eq!(paid(&w.g), before);
}
