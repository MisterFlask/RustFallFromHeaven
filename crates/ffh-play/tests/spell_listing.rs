//! Which spells the unit panel lists (the owner's request of 2026-12-17: a spell the place makes
//! irrelevant is not shown; docs/HUMAN.md, "Units"): a spell is listed where a selected unit could
//! cast it if it were fresh, enabled when one can cast it now, and hidden where the place, its
//! surroundings or the unit refuse it. Each situation is built by hand in a game that cannot end
//! (`common::STEADY`); nothing here depends on how a seed's game goes.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_core::unit::fallen::FallenUnit;
use ffh_data::*;
use ffh_play::command::{CmdOk, Command};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::view::{self, Viewer};
use ffh_play::{Json, Session, SessionOptions, Stop};

/// A steady duel as `civ` at the human's first control point, its capital founded.
fn duel_as(seed: u32, civ: &str) -> Session {
    let d = ffh_data::global();
    let mut ng = common::steady_duel(seed);
    ng.civ = Some(d.t::<CivilizationType>(civ));
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).unwrap();
    let r = s.execute(&Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    s
}

/// A free land plot next to the human's capital, without a city, unit or improvement.
fn free_land_by_capital(s: &Session) -> PlotIdx {
    let g = &s.g;
    let c = g.players[s.human].cities[0];
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)]
        .into_iter()
        .filter_map(|(dx, dy)| g.plot_xy(cx, cy, dx, dy))
        .find(|&p| {
            let q = &g.map.plots[p];
            !g.plot_is_water(p) && !g.plot_is_impassable(p) && q.units.is_empty() && q.plot_city.is_none() && q.improvement_type.is_none()
        })
        .expect("a free land plot next to the capital")
}

/// A new unit of type `t` of the human's at plot `p`.
fn unit_at(s: &mut Session, t: &str, p: PlotIdx) -> UnitId {
    let t = s.g.d.t::<UnitType>(t);
    let (x, y) = s.g.map.xy(p);
    let h = s.human;
    s.g.player_init_unit(h, t, x, y, None, None)
}

fn actions(s: &Session, units: &[UnitId]) -> Vec<Json> {
    let j = view::units::group(&Viewer::new(&s.g, s.human, false), units).unwrap();
    j.get("actions").and_then(Json::as_arr).expect("actions").to_vec()
}

/// The unit panel's entry for `spell`, if listed.
fn spell_entry(s: &Session, units: &[UnitId], spell: SpellType) -> Option<Json> {
    actions(s, units).into_iter().find(|a| a.get("kind").and_then(Json::as_str) == Some("spell") && a.get("spell").and_then(Json::as_i64) == Some(spell.idx() as i64))
}

fn enabled(a: &Json) -> bool {
    a.get("enabled").and_then(Json::as_bool).expect("enabled")
}

fn why(a: &Json) -> &str {
    a.get("why").and_then(Json::as_str).unwrap_or("")
}

/// Create Battering Ram (a Khazad melee unit with Engineering, on a forest): hidden off the
/// forest, listed and enabled on it, listed disabled with the reason while held or once cast.
#[test]
fn a_spell_bound_to_a_place_is_listed_only_there() {
    let mut s = duel_as(61, "CIVILIZATION_KHAZAD");
    let d = s.g.d;
    let team = s.g.players[s.human].team;
    let h = s.human;
    s.g.team_set_has_tech(team, d.t::<TechType>("TECH_ENGINEERING"), true, Some(h), false, false);
    let ram = d.t::<SpellType>("SPELL_CREATE_BATTERING_RAM");
    let forest = d.t::<FeatureType>("FEATURE_FOREST");
    let p = free_land_by_capital(&s);
    s.g.plot_set_feature_type(p, None);
    let axe = unit_at(&mut s, "UNIT_AXEMAN", p);

    // Off the forest: not listed, held in place or not.
    assert!(spell_entry(&s, &[axe], ram).is_none(), "listed off a forest");
    s.g.units[axe].immobile_timer = 2;
    assert!(spell_entry(&s, &[axe], ram).is_none(), "listed off a forest while held");
    s.g.units[axe].immobile_timer = 0;

    // On the forest: listed and enabled.
    s.g.plot_set_feature_type(p, Some(forest));
    let a = spell_entry(&s, &[axe], ram).expect("listed on a forest");
    assert!(enabled(&a), "{a}");

    // Held in place: listed, disabled, with the reason.
    s.g.units[axe].immobile_timer = 2;
    let a = spell_entry(&s, &[axe], ram).expect("listed while held");
    assert!(!enabled(&a), "{a}");
    assert!(why(&a).contains("is held in place"), "{a}");
    s.g.units[axe].immobile_timer = 0;

    // Cast this turn: listed, disabled, with the reason; in a selection with a unit that never
    // casts it, the reason is the caster's.
    s.g.units[axe].has_casted = true;
    let a = spell_entry(&s, &[axe], ram).expect("listed once cast");
    assert!(!enabled(&a), "{a}");
    assert!(why(&a).ends_with("has cast this turn."), "{a}");
    let worker = unit_at(&mut s, "UNIT_WORKER", p);
    let a = spell_entry(&s, &[worker, axe], ram).expect("listed for the selection");
    assert!(!enabled(&a), "{a}");
    assert!(why(&a).ends_with("has cast this turn."), "{a}");
    // The worker alone never casts it.
    assert!(spell_entry(&s, &[worker], ram).is_none());
}

/// Resurrection (a Life III caster, a targeted spell that stays): hidden with no one to bring
/// back, listed and enabled with one, listed disabled once the caster has cast.
#[test]
fn a_targeted_spell_without_a_target_is_not_listed() {
    let mut s = duel_as(62, "CIVILIZATION_BANNOR");
    let d = s.g.d;
    let res = d.t::<SpellType>("SPELL_RESSURECTION");
    let p = free_land_by_capital(&s);
    let adept = unit_at(&mut s, "UNIT_ADEPT", p);
    s.g.units[adept].has_promotion[d.t::<PromotionType>("PROMOTION_LIFE3")] = true;
    assert!(s.g.unit_spell_targets(adept, res).is_empty());
    assert!(spell_entry(&s, &[adept], res).is_none(), "listed with no one to bring back");

    let h = s.human;
    let turn = s.g.game_turn();
    s.g.players[h].fallen.push(FallenUnit {
        id: UnitId(1_000_000),
        unit_type: d.t::<UnitType>("UNIT_WARRIOR"),
        name: String::new(),
        ai_type: None,
        experience: 0,
        level: 1,
        promotions: Vec::new(),
        religion: None,
        wounds: 0,
        died: turn,
        returns: -1,
    });
    let a = spell_entry(&s, &[adept], res).expect("listed with a fallen unit");
    assert!(enabled(&a), "{a}");
    assert_eq!(a.get("targets").and_then(Json::as_arr).map(|t| t.len()), Some(1), "{a}");

    s.g.units[adept].has_casted = true;
    let a = spell_entry(&s, &[adept], res).expect("listed once cast");
    assert!(!enabled(&a), "{a}");
    assert!(why(&a).ends_with("has cast this turn."), "{a}");
}

/// Icebreak (no prerequisite: its targets are Sea Ice next to a ship): hidden on a land unit and
/// on a ship away from Sea Ice, listed next to it. (Icebreak is to be replaced; this test goes
/// with it.)
#[test]
fn icebreak_is_listed_only_next_to_sea_ice() {
    let mut s = duel_as(63, "CIVILIZATION_LANUN");
    let d = s.g.d;
    let ice = d.t::<SpellType>("SPELL_ICEBREAK");
    let land = free_land_by_capital(&s);
    let warrior = unit_at(&mut s, "UNIT_WARRIOR", land);
    assert!(spell_entry(&s, &[warrior], ice).is_none(), "listed on a land unit");

    // A ship on open water, with no Sea Ice anywhere.
    for q in s.g.map.plot_ids() {
        s.g.map.plots[q].sea_ice = false;
    }
    let sea = s
        .g
        .map
        .plot_ids()
        .find(|&q| s.g.plot_is_water(q) && !s.g.plot_is_lake(q) && s.g.map.plots[q].units.is_empty() && s.g.map.plots[q].plot_city.is_none() && s.g.plot_xy(s.g.map.xy(q).0, s.g.map.xy(q).1, 1, 0).is_some_and(|n| s.g.plot_is_water(n) && s.g.map.plots[n].units.is_empty()))
        .expect("open water");
    let ship = unit_at(&mut s, "UNIT_TRIREME", sea);
    assert!(spell_entry(&s, &[ship], ice).is_none(), "listed away from Sea Ice");

    // Sea Ice next to it: listed and enabled.
    let (x, y) = s.g.map.xy(sea);
    let next = s.g.plot_xy(x, y, 1, 0).unwrap();
    s.g.map.plots[next].sea_ice = true;
    let a = spell_entry(&s, &[ship], ice).expect("listed next to Sea Ice");
    assert!(enabled(&a), "{a}");
}

/// Nothing castable is hidden: for every unit of the human's and every spell, a spell the full
/// gate lets it cast passes the fresh gate, and the unit panel lists it enabled.
#[test]
fn every_castable_spell_is_listed() {
    let s = duel_as(64, "CIVILIZATION_KHAZAD");
    let g = &s.g;
    let d = g.d;
    for &u in &g.players[s.human].units {
        if g.unit_plot_opt(u).is_none() {
            continue;
        }
        for sp in d.spells.keys() {
            if g.unit_cast_refusal(u, sp, false).is_some() {
                continue;
            }
            assert_eq!(g.unit_cast_refusal_fresh(u, sp), None, "{}", d.spells[sp].base.type_);
            let info = &d.spells[sp];
            if (info.global && !info.cast_from_selection) || info.world_action || (info.once && !info.cast_from_selection) {
                continue;
            }
            let a = spell_entry(&s, &[u], sp).unwrap_or_else(|| panic!("{} not listed", info.base.type_));
            assert!(enabled(&a), "{a}");
        }
    }
}
