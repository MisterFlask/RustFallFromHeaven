//! The Doviello are few and hardy (docs/PORTING.md): smaller squads, and every fighter of theirs
//! tougher and dearer; of the heroes only their own.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// Players 0 (the Doviello) and 1 (the Bannor) on a duel map.
fn game() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    for (slot, civ) in setup.players.iter_mut().zip(["CIVILIZATION_DOVIELLO", "CIVILIZATION_BANNOR"]) {
        let c = d.t::<CivilizationType>(civ);
        slot.civ = Some(c);
        slot.leader = d.leader_heads.keys().find(|&l| d.civilizations[c].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    g
}

const DOVIELLO: PlayerId = PlayerId(0);
const BANNOR: PlayerId = PlayerId(1);

fn add(g: &mut Game, p: PlayerId, unit: &str) -> UnitId {
    let (x, y) = (g.units[g.players[p].units[0]].x, g.units[g.players[p].units[0]].y);
    g.player_init_unit(p, g.d.t::<UnitType>(unit), x, y, None, None)
}

#[test]
fn their_squads_hold_one_fewer() {
    let mut g = game();
    let techs = ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"].map(|t| g.d.t::<TechType>(t));
    for p in [DOVIELLO, BANNOR] {
        for t in techs {
            g.team_set_has_tech(g.players[p].team, t, false, None, false, false);
        }
    }
    let sizes = |g: &Game| (g.player_squad_places(DOVIELLO), g.player_squad_places(BANNOR));
    assert_eq!(sizes(&g), (2, 3));
    for (t, want) in techs.into_iter().zip([(3, 4), (4, 5)]) {
        for p in [DOVIELLO, BANNOR] {
            g.team_set_has_tech(g.players[p].team, t, true, None, false, false);
        }
        assert_eq!(sizes(&g), want);
    }
}

#[test]
fn every_fighter_is_hardened_and_dearer_but_no_foreign_hero() {
    let mut g = game();
    let d = g.d;
    let hardened = d.t::<PromotionType>("PROMOTION_PACK_HARDENED");
    let percent = d.civilizations[d.t::<CivilizationType>("CIVILIZATION_DOVIELLO")].fighter_cost_percent;
    let fighters = ["UNIT_BEASTMAN", "UNIT_SHAMAN", "UNIT_CATAPULT", "UNIT_MILITIA", "UNIT_TOWN_GUARD", "UNIT_WAR_MACHINE", "UNIT_LUCIAN"];
    let others = ["UNIT_WORKER", "UNIT_SETTLER", "UNIT_RANTINE", "UNIT_GALLEY"];
    for (names, is) in [(&fighters[..], true), (&others[..], false)] {
        for name in names {
            let ut = d.t::<UnitType>(name);
            let (ours, theirs) = (add(&mut g, DOVIELLO, name), add(&mut g, BANNOR, name));
            assert_eq!(g.units[ours].has_promotion[hardened], is, "{name}");
            assert!(!g.units[theirs].has_promotion[hardened], "{name}: the Bannor's");
            let hp = |u| g.unit_stat(u, StatType::Hp);
            assert_eq!(hp(ours) > hp(theirs), is, "{name}: HP");
            let list = d.units[ut].production_cost;
            if list > 0 {
                assert_eq!(g.player_unit_base_cost(BANNOR, ut), list, "{name}");
                assert_eq!(g.player_unit_base_cost(DOVIELLO, ut), if is { list * (100 + percent) / 100 } else { list }, "{name}");
            }
        }
    }
}

/// A unit takes from its owner's power what it added.
#[test]
fn a_units_power_comes_and_goes_whole() {
    let mut g = game();
    let before = g.players[DOVIELLO].power;
    let ut = g.d.t::<UnitType>("UNIT_BATTLEMASTER");
    let u = add(&mut g, DOVIELLO, "UNIT_BATTLEMASTER");
    assert_eq!(g.players[DOVIELLO].power - before, g.player_unit_power(DOVIELLO, ut));
    assert!(g.player_unit_power(DOVIELLO, ut) > g.player_unit_power(BANNOR, ut));
    // A promotion raises it, in the area's too; losing the unit takes all of it off.
    let area = g.map.plots[g.unit_plot(u)].area.expect("an area");
    let (power, land) = (g.players[DOVIELLO].power, g.map.areas[area].power[DOVIELLO]);
    g.unit_set_has_promotion(u, g.d.t("PROMOTION_COMBAT2"), true);
    let more = g.players[DOVIELLO].power - power;
    assert!(more > 0);
    assert_eq!(g.map.areas[area].power[DOVIELLO] - land, more);
    g.unit_kill(u, false, None);
    assert_eq!(g.players[DOVIELLO].power, before);
    assert_eq!(g.map.areas[area].power[DOVIELLO], land + more - (power + more - before));
}

/// An Aggressive leader's new fighter counts its free Combat I.
#[test]
fn a_leaders_free_promotions_count_in_power() {
    let mut g = game();
    let ut = g.d.t::<UnitType>("UNIT_AXEMAN");
    let aggressive = g.d.t("TRAIT_AGGRESSIVE");
    g.players[BANNOR].traits[aggressive] = false;
    let plain = g.player_unit_power(BANNOR, ut);
    g.players[BANNOR].traits[aggressive] = true;
    assert_eq!(g.player_unit_power(BANNOR, ut), plain * 120 / 100);
    let before = g.players[BANNOR].power;
    add(&mut g, BANNOR, "UNIT_AXEMAN");
    assert_eq!(g.players[BANNOR].power - before, plain * 120 / 100);
}

/// The first city a Philosophical leader founds has a free specialist that gives Great People points; the
/// next one, and another leader's first, have none.
#[test]
fn a_philosophical_leaders_first_city_has_a_specialist() {
    let mut g = game();
    let d = g.d;
    let philosophical = d.t::<TraitType>("TRAIT_PHILOSOPHICAL");
    for (p, has) in [(DOVIELLO, true), (BANNOR, false)] {
        g.players[p].traits[philosophical] = has;
        let mut free = vec![];
        for _ in 0..2 {
            let sites = (0..g.map.grid_width).flat_map(|x| (0..g.map.grid_height).map(move |y| (x, y)));
            let (x, y) = sites.into_iter().find(|&(x, y)| g.player_can_found(p, x, y, false)).expect("a site");
            g.player_found(p, x, y);
            let c = *g.players[p].cities.last().expect("a city");
            free.push(d.specialists.keys().map(|s| g.cities[c].free_specialist_count[s] * i32::from(d.specialists[s].great_people_rate_change > 0)).sum::<i32>());
        }
        assert_eq!(free, [i32::from(has), 0]);
    }
}
