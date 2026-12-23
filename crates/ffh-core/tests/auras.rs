//! Spells without micromanagement (docs/PORTING.md): a sphere buff is an aura, never cast, given
//! at its owner's turn start to its units on the caster's tile until the next; a buff a battle
//! charm replaced is cast only by Wonder.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_core::unit::SpellRefusal;
use ffh_data::*;

fn game() -> (Game, PlayerId, PlotIdx, PlotIdx) {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
    g.game_init();
    for p in g.player_ids() {
        for u in g.players[p].units.clone() {
            g.unit_kill(u, false, None);
        }
    }
    let land = |g: &Game, p: PlotIdx| !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].units.is_empty();
    let (a, b) = g
        .map
        .plot_ids()
        .filter(|&p| land(&g, p))
        .find_map(|p| {
            let (x, y) = g.map.xy(p);
            let q = g.map.plot_xy(x + 1, y)?;
            land(&g, q).then_some((p, q))
        })
        .expect("two land plots side by side");
    (g, PlayerId(0), a, b)
}

fn unit(g: &mut Game, p: PlayerId, name: &str, at: PlotIdx) -> UnitId {
    let (x, y) = g.map.xy(at);
    g.player_init_unit(p, g.d.t::<UnitType>(name), x, y, None, None)
}

#[test]
fn an_aura_is_never_cast_and_holds_on_the_caster_s_tile_until_it_leaves() {
    let (mut g, p, here, there) = game();
    let d = g.d;
    let adept = unit(&mut g, p, "UNIT_ADEPT", here);
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_BODY1", "PROMOTION_SPIRIT1"] {
        g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
    }
    let haste = d.t::<SpellType>("SPELL_HASTE");
    assert_eq!(g.unit_cast_refusal(adept, haste, false), Some(SpellRefusal::Aura));
    assert!(g.unit_auras(adept).contains(&haste));
    let axe = unit(&mut g, p, "UNIT_AXEMAN", here);
    let away = unit(&mut g, p, "UNIT_AXEMAN", there);
    let hasted = d.t::<PromotionType>("PROMOTION_HASTED");
    let courage = d.t::<PromotionType>("PROMOTION_COURAGE");
    g.player_sync_auras(p);
    assert!(g.units[axe].has_promotion[hasted] && g.units[axe].has_promotion[courage], "the caster's tile");
    assert!(g.units[adept].has_promotion[hasted], "the caster itself");
    assert!(!g.units[away].has_promotion[hasted], "another tile");
    // A promotion that expires in the turn is given again; one gone with the caster is taken back.
    g.unit_set_has_promotion(axe, hasted, false);
    g.player_sync_auras(p);
    assert!(g.units[axe].has_promotion[hasted]);
    let (x, y) = g.map.xy(there);
    g.unit_set_xy(axe, x, y, false);
    g.player_sync_auras(p);
    assert!(!g.units[axe].has_promotion[hasted] && !g.units[axe].has_promotion[courage]);
    assert!(g.units[axe].aura_promotions.is_empty());
}

#[test]
fn an_aura_never_takes_back_what_another_source_gave() {
    let (mut g, p, here, there) = game();
    let d = g.d;
    let adept = unit(&mut g, p, "UNIT_ADEPT", here);
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_SPIRIT1"] {
        g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
    }
    let courage = d.t::<PromotionType>("PROMOTION_COURAGE");
    let axe = unit(&mut g, p, "UNIT_AXEMAN", here);
    // Courage from elsewhere (a building's free promotion) before the aura.
    g.unit_set_has_promotion(axe, courage, true);
    g.player_sync_auras(p);
    let (x, y) = g.map.xy(there);
    g.unit_set_xy(axe, x, y, false);
    g.player_sync_auras(p);
    assert!(g.units[axe].has_promotion[courage], "its own Courage stays");
}

/// The Courage of Hope is the unit's own, also where it had Courage from an aura when Hope gave it
/// (the entity audit, F1571).
#[test]
fn hope_s_courage_outlasts_the_aura() {
    let (mut g, p, here, there) = game();
    let d = g.d;
    let (x, y) = g.map.xy(here);
    let c = g.player_init_city(p, x, y, true, true);
    let adept = unit(&mut g, p, "UNIT_ADEPT", here);
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_SPIRIT1", "PROMOTION_SPIRIT2"] {
        g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
    }
    let axe = unit(&mut g, p, "UNIT_AXEMAN", here);
    let courage = d.t::<PromotionType>("PROMOTION_COURAGE");
    g.player_sync_auras(p);
    assert!(g.units[axe].aura_promotions.contains(&courage));
    let hope = d.t::<BuildingType>("BUILDING_HOPE");
    g.city_set_num_real_building(c, hope, 1);
    g.city_do_turn(c);
    assert_eq!(g.city_num_building(c, hope), 1, "its caster keeps it");
    let (x, y) = g.map.xy(there);
    g.unit_set_xy(axe, x, y, false);
    g.player_sync_auras(p);
    assert!(g.units[axe].has_promotion[courage], "Hope's Courage stays");
}

#[test]
fn haste_s_aura_removes_slow_on_the_caster_s_tile() {
    let (mut g, p, here, there) = game();
    let d = g.d;
    let adept = unit(&mut g, p, "UNIT_ADEPT", here);
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_BODY1"] {
        g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
    }
    let axe = unit(&mut g, p, "UNIT_AXEMAN", here);
    let away = unit(&mut g, p, "UNIT_AXEMAN", there);
    let slow = d.t::<PromotionType>("PROMOTION_SLOW");
    for u in [axe, away] {
        g.unit_set_has_promotion(u, slow, true);
    }
    g.player_sync_auras(p);
    assert!(g.units[axe].has_promotion[d.t::<PromotionType>("PROMOTION_HASTED")]);
    assert!(!g.units[axe].has_promotion[slow], "Slow is gone");
    assert!(g.units[away].has_promotion[slow], "another tile");
}

#[test]
fn a_buff_a_battle_charm_replaced_is_wonder_s_only() {
    let (mut g, p, here, _) = game();
    let d = g.d;
    let adept = unit(&mut g, p, "UNIT_ADEPT", here);
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_ENCHANTMENT1"] {
        g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
    }
    let blade = d.t::<SpellType>("SPELL_ENCHANTED_BLADE");
    assert_eq!(g.unit_cast_refusal(adept, blade, false), Some(SpellRefusal::WonderOnly));
    // Its battle charm is the caster's.
    let keen = d.t::<SpellType>("SPELL_KEEN_EDGE");
    assert!(g.unit_battle_spells(adept).charms.contains(&keen));
    for name in ["SPELL_RUST", "SPELL_DANCE_OF_BLADES", "SPELL_BLUR", "SPELL_STONESKIN", "SPELL_SLOW", "SPELL_VALOR", "SPELL_CHARM_PERSON", "SPELL_BLINDING_LIGHT", "SPELL_MUTATION"] {
        assert!(d.spells[d.t::<SpellType>(name)].wonder_outcome, "{name}");
    }
}

/// A unit upgraded or converted under an aura loses the aura's promotion as it would have, and
/// keeps one of its own.
#[test]
fn a_converted_unit_keeps_no_aura_promotion() {
    let (mut g, p, here, there) = game();
    let d = g.d;
    let adept = unit(&mut g, p, "UNIT_ADEPT", here);
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_SPIRIT1"] {
        g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
    }
    let courage = d.t::<PromotionType>("PROMOTION_COURAGE");
    for own in [false, true] {
        let axe = unit(&mut g, p, "UNIT_AXEMAN", here);
        g.player_sync_auras(p);
        assert!(g.units[axe].aura_promotions.contains(&courage));
        let champion = unit(&mut g, p, "UNIT_CHAMPION", there);
        assert!(!g.units[champion].has_promotion[courage]);
        if own {
            g.unit_set_has_promotion(champion, courage, true);
        }
        g.unit_convert(champion, axe);
        g.unit_do_delayed_death(axe);
        assert!(g.units[champion].has_promotion[courage], "until the next turn");
        g.player_sync_auras(p);
        assert_eq!(g.units[champion].has_promotion[courage], own);
    }
}

/// A unit fed to a Flesh Golem under an aura gives it the aura's promotion until the next turn only,
/// and its own for good.
#[test]
fn a_flesh_golem_keeps_no_aura_promotion_of_the_unit_it_takes() {
    let (mut g, p, here, there) = game();
    let d = g.d;
    let adept = unit(&mut g, p, "UNIT_ADEPT", here);
    for name in ["PROMOTION_CHANNELING1", "PROMOTION_SPIRIT1"] {
        g.unit_set_has_promotion(adept, d.t::<PromotionType>(name), true);
    }
    let (courage, combat) = (d.t::<PromotionType>("PROMOTION_COURAGE"), d.t::<PromotionType>("PROMOTION_COMBAT1"));
    let axe = unit(&mut g, p, "UNIT_AXEMAN", here);
    g.unit_set_has_promotion(axe, combat, true);
    g.player_sync_auras(p);
    assert!(g.units[axe].aura_promotions.contains(&courage));
    let golem = unit(&mut g, p, "UNIT_FLESH_GOLEM", here);
    assert!(!g.units[golem].has_promotion[courage] && !g.units[golem].has_promotion[combat]);
    let feed = d.t::<SpellType>("SPELL_ADD_TO_FLESH_GOLEM");
    assert_eq!(g.unit_cast_refusal(axe, feed, false), None);
    g.unit_cast(axe, feed);
    assert!(g.units[golem].has_promotion[courage] && g.units[golem].has_promotion[combat]);
    let (x, y) = g.map.xy(there);
    g.unit_set_xy(golem, x, y, false);
    g.player_sync_auras(p);
    assert!(!g.units[golem].has_promotion[courage], "the aura's");
    assert!(g.units[golem].has_promotion[combat], "the unit's own");
    // Courage of a unit's own stays, also where the golem has just taken it from a unit under an aura.
    g.unit_set_xy(adept, x, y, false);
    let axe = unit(&mut g, p, "UNIT_AXEMAN", there);
    g.player_sync_auras(p);
    g.unit_cast(axe, feed);
    assert!(g.units[golem].aura_promotions.contains(&courage));
    let brave = unit(&mut g, p, "UNIT_AXEMAN", there);
    g.unit_set_has_promotion(brave, courage, true);
    g.unit_cast(brave, feed);
    let (x, y) = g.map.xy(here);
    g.unit_set_xy(golem, x, y, false);
    g.player_sync_auras(p);
    assert!(g.units[golem].has_promotion[courage], "the unit's own");
}
