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

/// The Adventurer's callings are free and need nothing; the unit it becomes keeps its promotions and
/// XP, and is stronger than one trained.
#[test]
fn an_adventurer_chooses_a_calling_for_free() {
    let (mut g, p, x, y) = game();
    let d = g.d;
    g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_GRIGORI"));
    g.player_init_city(p, x, y, true, true);
    g.players[p].gold = 0;
    let mettle = d.t::<PromotionType>("PROMOTION_METTLE");
    for name in ["UNIT_HUNTER", "UNIT_ADEPT", "UNIT_AXEMAN", "UNIT_ARCHER", "UNIT_HORSEMAN"] {
        let t = d.t::<UnitType>(name);
        let u = g.player_init_unit(p, d.t::<UnitType>("UNIT_ADVENTURER"), x, y, None, None);
        g.unit_change_experience(u, 7, -1, false, false, false);
        assert_eq!(g.unit_upgrade_price(u, t), 0);
        assert!(!g.unit_can_upgrade(u, Some(d.t::<UnitType>("UNIT_RANGER")), true), "only a calling");
        assert!(g.unit_can_upgrade(u, Some(t), false), "{name}");
        g.unit_upgrade(u, Some(t));
        let new = *g.players[p].units.last().unwrap();
        assert_eq!((g.units[new].unit_type, g.units[new].experience), (t, 7));
        assert!(g.units[new].has_promotion[mettle] && g.units[new].has_promotion[d.t::<PromotionType>("PROMOTION_HERO")]);
    }
}

/// The Amurites' casters give their city research by rank, two of them at most, and only while they
/// stand there; another civilization's give none.
#[test]
fn the_amurites_casters_study_in_a_city() {
    for (civ, each) in [("CIVILIZATION_AMURITES", 3), ("CIVILIZATION_BANNOR", 0)] {
        let (mut g, p, x, y) = game();
        let d = g.d;
        g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>(civ));
        let c = g.player_init_city(p, x, y, true, true);
        g.city_update_commerce(c, CommerceType::COMMERCE_RESEARCH);
        let before = g.city_base_commerce_rate_times100(c, CommerceType::COMMERCE_RESEARCH);
        let cached = g.cities[c].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()];
        let study = |g: &Game| (g.city_base_commerce_rate_times100(c, CommerceType::COMMERCE_RESEARCH) - before) / 100;
        let adept = g.player_init_unit(p, d.t::<UnitType>("UNIT_ADEPT"), x, y, None, None);
        assert_eq!(study(&g), each);
        assert_eq!(g.cities[c].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] > cached, each > 0, "the city's rate follows at once");
        g.player_init_unit(p, d.t::<UnitType>("UNIT_ADEPT"), x, y, None, None);
        g.player_init_unit(p, d.t::<UnitType>("UNIT_ADEPT"), x, y, None, None);
        assert_eq!(study(&g), 2 * each, "two at most");
        g.unit_set_has_promotion(adept, d.t::<PromotionType>("PROMOTION_CHANNELING2"), true);
        assert_eq!(study(&g), 3 * each, "a Mage's rank counts two");
        let with = g.cities[c].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()];
        g.unit_kill(adept, false, None);
        assert_eq!(study(&g), 2 * each);
        assert_eq!(g.cities[c].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] < with, each > 0);
    }
}

/// The Illians' fighters are at their best on snow, and it gives them production.
#[test]
fn the_illians_fight_and_build_on_snow() {
    let (mut g, p, x, y) = game();
    let d = g.d;
    g.setup.players[p.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_ILLIANS"));
    let u = g.player_init_unit(p, d.t::<UnitType>("UNIT_AXEMAN"), x, y, None, None);
    let (snow, tundra) = (d.t::<TerrainType>("TERRAIN_SNOW"), d.t::<TerrainType>("TERRAIN_TUNDRA"));
    let unit = &g.units[u];
    assert_eq!((unit.extra_terrain_attack_percent[snow], unit.extra_terrain_defense_percent[snow]), (30, 30));
    assert_eq!((unit.extra_terrain_attack_percent[tundra], unit.extra_terrain_defense_percent[tundra]), (10, 10));
    assert_eq!(d.terrains[snow].civilization_yield_change[YieldType::YIELD_PRODUCTION.idx()], 1);
}
