//! Grigori: their Medics heal the army at war (the owner's rule: civilizations use their unique
//! units, CLAUDE.md "AI changes").
//!
//! **Grigori Medic** (Medicine, needs an Infirmary; strength 4, Medic I-III: heals its plot and
//! the plots around it; upgrades to the Luonnotar): the generic unit choice rates it by strength
//! per hammer and never trains it, so the siege stacks heal at the normal rate. At war with a
//! civ, with an army of 4 attackers or more, one medic per 4 attackers (at most 3) is trained as
//! an army unit (it joins the stacks). If no city has an Infirmary, the most productive that can
//! finish one within [`INFIRMARY_TURNS`] builds it ([`infirmary`]). Under governors the governor does
//! (`civs::unit_facility`), first in a city outside the four that place empire orders: at war those
//! four train attackers ahead of what their governors choose. `governor::place_empire_orders`
//! orders the Medic there.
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
pub(super) fn wanted_medic(g: &Game, p: PlayerId) -> Option<UnitType> {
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

/// The Infirmary city `c` builds for a wanted Medic: none if a city of ours has it or is to build it;
/// else (only cities that train the Medic count, not a Tolerant leader's captured ones, which train
/// their founder's units) the most productive with no ritual under way that can finish it within [`INFIRMARY_TURNS`] (ties:
/// the older city). In an AI's governed empire a city outside `governor::empire_cities` comes first:
/// in those the war's attackers go ahead of the governor's building, turn after turn, and it would
/// never be finished.
pub(super) fn infirmary(g: &Game, c: CityId) -> Option<BuildingType> {
    let d = g.d;
    let p = g.cities[c].owner;
    let unit = wanted_medic(g, p)?;
    let inf = d.units[unit].prereq_building?;
    let class = d.buildings[inf].building_class_type?;
    let pl = &g.players[p];
    if pl.building_class_making[class] > 0 || pl.cities.iter().any(|&o| g.city_offers_unit(o, unit) && g.city_is_has_building_class(o, class)) {
        return None;
    }
    let site = |cities: Vec<CityId>| {
        cities
            .into_iter()
            .filter(|&o| g.city_offers_unit(o, unit) && g.city_ritual_in_progress(o).is_none() && g.cities[o].population >= 2 && g.city_can_construct(o, inf, false, false, false) && g.city_production_turns_left_building(o, inf, 0) <= INFIRMARY_TURNS)
            .max_by_key(|&o| (g.city_yield_rate(o, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(o)))
    };
    let best = if !pl.human && pl.cities.iter().any(|&o| g.city_is_governed(o)) {
        let asked = crate::governor::empire_cities(g, p);
        let others: Vec<CityId> = pl.cities.iter().copied().filter(|&o| g.city_is_governed(o) && !asked.contains(&o)).collect();
        site(others).or_else(|| site(asked))
    } else {
        site(pl.cities.clone())
    };
    (best == Some(c)).then_some(inf)
}
