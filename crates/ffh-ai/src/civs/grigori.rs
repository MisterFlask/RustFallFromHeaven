//! Grigori: their Medics heal the army at war (the owner's rule: civilizations use their unique
//! units, CLAUDE.md "AI changes").
//!
//! **Grigori Medic** (Medicine, needs an Infirmary; strength 4, Medic I-III: heals its plot and
//! the plots around it; upgrades to the Luonnotar): the generic unit choice rates it by strength
//! per hammer and never trains it, so the siege stacks heal at the normal rate. At war with a
//! civ, with an army of 4 attackers or more, one medic per 4 attackers (at most 3) is trained as
//! an army unit (it joins the stacks). If no city that places empire orders has an Infirmary, the
//! most productive of them that can finish one within [`INFIRMARY_TURNS`] builds it ([`infirmary`];
//! in a governed city the governor does, `civs::unit_facility`).
//!
//! First tried in round 5 (development seeds 1-40: 0.9 medics a game, share at the end +31, t 0.3;
//! docs/AI_LOG.md); back since 2026-10-20 under the owner's rule. Ardor (the great-person
//! threshold back to its base) is cast by the generic end-of-turn choice when its AI gate opens at
//! 5 great people, close to the best moment for a civ that makes about ten great people a game.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;
use crate::production::{count_ai, Choice};
use crate::Ai;

pub struct Grigori;

impl CivPlay for Grigori {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { beelines: vec!["TECH_IRON_WORKING", "TECH_MEDICINE"], ..Default::default() }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        if threat > 0 {
            return None;
        }
        medic(g, c)
    }
}

/// The most turns a city spends on the Medics' Infirmary, as the governor's on any building.
const INFIRMARY_TURNS: i32 = 50;

/// The Medic, if player `p` wants one more: its tech known, at war with a civilization, one for
/// every 4 attackers (at most 3), and affordable.
fn wanted_medic(g: &Game, p: PlayerId) -> Option<UnitType> {
    let d = g.d;
    let team = g.players[p].team;
    let unit = d.ty::<UnitType>("UNIT_GRIGORI_MEDIC")?;
    if !g.team_is_has_tech(team, d.units[unit].prereq_and_tech) || g.team_get_at_war_count(team, true) == 0 {
        return None;
    }
    let attackers = count_ai(g, p, UnitAIType::UNITAI_ATTACK) + count_ai(g, p, UnitAIType::UNITAI_ATTACK_CITY) + count_ai(g, p, UnitAIType::UNITAI_COLLATERAL);
    let medics = g.player_get_unit_class_count_plus_making(p, d.units[unit].unit_class_type?);
    (attackers >= 4 && medics < (attackers / 4).min(3) && crate::economy::can_afford_unit(g, p, true, true)).then_some(unit)
}

fn medic(g: &Game, c: CityId) -> Option<Choice> {
    let unit = wanted_medic(g, g.cities[c].owner)?;
    if g.city_can_train(c, unit, false, false, false, false) {
        return Some(Choice::Train(unit, UnitAIType::UNITAI_ATTACK));
    }
    infirmary(g, c).map(Choice::Construct)
}

/// The Infirmary city `c` builds for a wanted Medic. Only the cities whose production is asked for
/// units count (an AI's under governors: `governor::empire_cities`): an Infirmary elsewhere trains
/// none. A human trains in any city, so all of a human's count. None if one of them has it or any
/// city is building it; else the most productive that can finish it within [`INFIRMARY_TURNS`]
/// (ties: the older city).
pub(super) fn infirmary(g: &Game, c: CityId) -> Option<BuildingType> {
    let d = g.d;
    let p = g.cities[c].owner;
    let inf = d.units[wanted_medic(g, p)?].prereq_building?;
    let class = d.buildings[inf].building_class_type?;
    let pl = &g.players[p];
    let governed = !pl.human && pl.cities.iter().any(|&o| g.city_is_governed(o));
    let sites = if governed { crate::governor::empire_cities(g, p) } else { pl.cities.clone() };
    if pl.building_class_making[class] > 0 || sites.iter().any(|&o| g.city_is_has_building_class(o, class)) {
        return None;
    }
    let best = sites
        .into_iter()
        .filter(|&o| g.cities[o].population >= 2 && g.city_can_construct(o, inf, false, false, false) && g.city_production_turns_left_building(o, inf, 0) <= INFIRMARY_TURNS)
        .max_by_key(|&o| (g.city_yield_rate(o, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(o)));
    (best == Some(c)).then_some(inf)
}
