//! Every unit that attacks has a unit combat, and a type without a career says so (`no_experience`,
//! `no_promotions`; docs/UNIT_STATS.md, "Combat classes").

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

fn game() -> (Game, PlayerId, i32, i32) {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
    g.game_init();
    for p in g.player_ids() {
        for u in g.players[p].units.clone() {
            g.unit_kill(u, false, None);
        }
    }
    let at = g.map.plot_ids().find(|&p| !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].units.is_empty()).expect("land");
    let (x, y) = g.map.xy(at);
    (g, PlayerId(0), x, y)
}

#[test]
fn every_attacker_has_a_unit_combat() {
    let d = ffh_data::global();
    let without: Vec<&str> = d.units.keys().filter(|&u| d.units[u].attack_rating() > 0 && d.units[u].unit_combat_type.is_none()).map(|u| d.type_name(u)).collect();
    assert!(without.is_empty(), "attackers without a unit combat: {without:?}");
    // Only what upgrades into a unit with a career earns XP it cannot spend itself.
    for u in d.units.keys().filter(|&u| d.units[u].no_promotions && !d.units[u].no_experience) {
        assert!(d.units[u].upgrade_unit_class.iter().any(|&up| up), "{}", d.type_name(u));
    }
}

#[test]
fn a_golem_is_a_melee_unit_and_a_soldier_without_a_career() {
    let (mut g, p, x, y) = game();
    let d = g.d;
    let melee = d.t::<UnitCombatType>("UNITCOMBAT_MELEE");
    let combat1 = d.t::<PromotionType>("PROMOTION_COMBAT1");
    g.player_set_free_promotion_unit_combat(p, melee, combat1, true);
    let golem = g.player_init_unit(p, d.t::<UnitType>("UNIT_WOOD_GOLEM"), x, y, None, None);
    let warrior = g.player_init_unit(p, d.t::<UnitType>("UNIT_WARRIOR"), x, y, None, None);
    assert_eq!(g.unit_get_unit_combat_type(golem), Some(melee));
    assert!(g.unit_is_army_unit(golem));
    assert!(g.units[golem].name.is_empty(), "no person's name");
    // What melee units are given for good passes it by.
    assert!(g.units[warrior].has_promotion[combat1] && !g.units[golem].has_promotion[combat1]);
    // No XP, no training, no promotion.
    g.unit_change_experience(golem, 50, -1, false, false, false);
    assert_eq!(g.units[golem].experience, 0);
    assert!(!g.unit_uses_training(golem) && !g.unit_can_acquire_promotion_any(golem) && !g.units[golem].promotion_ready);
}

/// The Adventurer keeps the XP it earns for the unit it becomes.
#[test]
fn an_adventurer_gains_xp_and_learns_nothing() {
    let (mut g, p, x, y) = game();
    let u = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_ADVENTURER"), x, y, None, None);
    g.unit_change_experience(u, 50, -1, false, false, false);
    assert_eq!(g.units[u].experience, 50);
    assert!(!g.unit_can_acquire_promotion_any(u) && !g.units[u].promotion_ready);
}
