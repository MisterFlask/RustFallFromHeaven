//! Calabim: their vampires fight and feed (the owner's rule: civilizations use their unique
//! mechanics, CLAUDE.md "AI changes").
//!
//! - **Vampires** (`UNIT_VAMPIRE`, the Calabim Champion, and the Vampire Lord): the rules put
//!   every Vampire on `UNITAI_FEASTING` when it is created (`ev_unit_created`, also on a Moroi's
//!   upgrade), a unit AI type this AI has no logic for: such units were left out of stacks, siege
//!   forces and the attacker count. [`Calabim::turn`] puts them back on `UNITAI_ATTACK` (AI
//!   bookkeeping, as production does for garrisons).
//! - **Feast** (a unit with the Vampire promotion in our city of size 3+): the city loses a
//!   citizen and gets 3 turns of hurry anger, the unit gains experience equal to its size before the
//!   Feast less 3 (the citizen is gone when the rules count). FfH's
//!   estimate is negative (-50 for the population), so it was never cast. Cast in a city with an
//!   unhappy citizen to spare (above its happy cap), by units below 30 experience (FfH's own
//!   rule in `AI_feastingmove`).
//! - **Gift Vampirism** (Vampires): the Vampire promotion (+10% strength, +5% healing, Feast) for
//!   every level 6+ unit (level 4+ Moroi) on the plot; its effect is Python only (value 0), so it
//!   was never cast. Valued as a promotion for each such unit.
//! - **The Tithe** (their world ritual, docs/CARDS.md): at war with a civilization and no rival
//!   named, they name the enemy whose cities hold the most population above 2 ([`tithe`]); the
//!   generic ritual building (`world_rituals.rs`) then builds it. They never name a rival they are
//!   not already at war with.
//!
//! First tried in round 5 (commit efb8d23, with River of Blood, FFH2's world spell now replaced
//! by The Tithe, held for a war): development seeds 1-40 win 7.7% -> 7.7%, share at the end +109 (t 0.59); fresh seeds
//! 5001-5064 win 10.9% -> 4.7% (2/6 seeds won by one side only), share at the end -77 (t -0.61);
//! vampires were rare (0.1 a game; docs/AI_LOG.md). Back since 2026-10-20 under the owner's rule.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;
use crate::production::Choice;
use crate::view::View;
use crate::Ai;

pub struct Calabim;

impl CivPlay for Calabim {
    /// Bronze Working opens the Moroi line. Code of Laws opens the Manor for Vampires.
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals {
            early_military: Some("TECH_BRONZE_WORKING"),
            beelines: vec!["TECH_BRONZE_WORKING", "TECH_CODE_OF_LAWS"],
            ..Default::default()
        }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        let p = g.cities[c].owner;
        let unit = first_vampire(g, p)?;
        if threat > 0 || !g.city_offers_unit(c, unit) || !g.city_can_train(c, unit, false, false, false, false) {
            return None;
        }
        let at_war = g.team_get_at_war_count(g.players[p].team, true) > 0;
        if !crate::economy::can_afford_unit(g, p, true, at_war) {
            return None;
        }
        Some(Choice::Train(unit, UnitAIType::UNITAI_ATTACK))
    }

    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        let feasting = UnitAIType::UNITAI_FEASTING;
        for u in g.players[v.p].units.clone() {
            if g.units[u].ai_type == Some(feasting) {
                g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_ATTACK);
            }
        }
        tithe(g, v.p);
    }

    fn spell_value(&self, g: &Game, u: UnitId, spell: SpellType, value: i32) -> i32 {
        match g.d.spells[spell].base.type_.as_str() {
            "SPELL_FEAST" => feast_value(g, u),
            "SPELL_GIFT_VAMPIRISM" => gift_value(g, u),
            _ => value,
        }
    }
}

/// A Moroi upgrade satisfies the same need as training a Vampire from scratch.
fn first_vampire(g: &Game, p: PlayerId) -> Option<UnitType> {
    let unit = g.d.t::<UnitType>("UNIT_VAMPIRE");
    let pl = &g.players[p];
    if pl.unit_class_making[g.d.units[unit].unit_class_type?] > 0
        || pl.units.iter().any(|&id| g.units[id].unit_type == unit && !g.units[id].death_delay)
    {
        return None;
    }
    Some(unit)
}

/// Ordinary cities and governors both ask for unit facilities. Pick a single
/// legal site, even if the empire already owns a foreign Courthouse.
pub(super) fn first_manor(g: &Game, c: CityId) -> Option<BuildingType> {
    let p = g.cities[c].owner;
    let pl = &g.players[p];
    let unit = first_vampire(g, p)?;
    let manor = g.d.units[unit].prereq_building?;
    if pl.building_class_making[g.d.buildings[manor].building_class_type?] > 0
        || pl.cities.iter().any(|&city| g.city_num_building(city, manor) > 0)
        || !g.player_can_train(p, unit, false, false, false)
    {
        return None;
    }
    let site = pl.cities.iter().copied()
        .filter(|&city| g.cities[city].population >= 2 && g.city_can_field_after_research(city, unit, &[], Some(manor)))
        .map(|city| (g.city_production_turns_left_building(city, manor, 0), city))
        .min()?;
    (site.1 == c && site.0 <= 50 && g.city_can_construct(c, manor, false, false, false)).then_some(manor)
}

/// Feast in a city with a citizen above its happy cap (it does not work, so losing it costs
/// nothing but the hurry anger, which falls on a citizen that is unhappy anyway).
fn feast_value(g: &Game, u: UnitId) -> i32 {
    let Some(c) = g.map.plots[g.unit_plot(u)].plot_city else { return 0 };
    let xp = g.cities[c].population - 3; // (the cast takes the citizen before it counts)
    if g.units[u].experience >= 30 || xp < 3 || g.city_happy_level(c) - g.city_unhappy_level(c, 0) >= 0 {
        return 0;
    }
    xp * 50
}

/// The Vampire promotion for each level 6+ unit (level 4+ Moroi) on the caster's plot.
fn gift_value(g: &Game, u: UnitId) -> i32 {
    let d = g.d;
    let vampire = d.t::<PromotionType>("PROMOTION_VAMPIRE");
    let moroi = d.t::<UnitType>("UNIT_MOROI");
    let p = g.units[u].owner;
    let n = g.map.plots[g.unit_plot(u)]
        .units
        .iter()
        .filter(|&&o| {
            let unit = &g.units[o];
            unit.owner == p && g.unit_is_alive(o) && !unit.has_promotion[vampire] && (unit.level >= 6 || unit.level >= 4 && unit.unit_type == moroi)
        })
        .count() as i32;
    n * crate::units::promotion_value(g, u, vampire).max(50)
}

/// Name the Tithe: with no rival named, the civilization we are at war with whose cities hold the
/// most population above 2 (ties: the lower player id).
fn tithe(g: &mut Game, p: PlayerId) {
    if g.players[p].tithe_target.is_some() {
        return;
    }
    let team = g.players[p].team;
    let best = g
        .player_ids()
        .filter(|&o| g.teams[team].at_war[g.players[o].team] && ffh_core::ffh::world_ritual_spells::small::tithe_target_ok(g, p, o))
        .map(|o| (g.players[o].cities.iter().map(|&c| (g.cities[c].population - 2).max(0)).sum::<i32>(), o))
        .filter(|&(v, _)| v > 0)
        .max_by_key(|&(v, o)| (v, std::cmp::Reverse(o)));
    if let Some((_, o)) = best {
        super::world_spell::cast_at(g, p, "SPELL_NAME_THE_TITHE", ffh_core::structs::SpellTarget::Player(o));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Feast is valued at the experience it gives, and not cast for less than 3.
    #[test]
    fn a_feast_is_worth_the_experience_it_gives() {
        let mut g = crate::testkit::one_landmass_game_with(47, &["CIVILIZATION_CALABIM"]);
        let d = g.d;
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        let u = g.player_init_unit(p, d.t::<UnitType>("UNIT_VAMPIRE"), 4, 5, None, None);
        g.city_change_extra_happiness(c, -50);
        g.city_set_population(c, 5);
        assert_eq!(feast_value(&g, u), 0, "2 experience");
        g.city_set_population(c, 6);
        assert_eq!(feast_value(&g, u), 3 * 50);
        let feast = d.t::<SpellType>("SPELL_FEAST");
        assert!(g.unit_can_cast(u, feast, false));
        let before = g.units[u].experience;
        g.unit_cast(u, feast);
        assert_eq!(g.units[u].experience - before, 3);
    }

    #[test]
    fn first_manor_and_vampire_use_one_safe_site() {
        let mut g = crate::testkit::one_landmass_game_with(41, &["CIVILIZATION_CALABIM"]);
        let d = g.d;
        let p = PlayerId(0);
        let team = g.players[p].team;
        let a = g.player_init_city(p, 4, 5, true, true);
        let b = g.player_init_city(p, 12, 5, true, true);
        for (city, hammers) in [(a, 5), (b, 20)] {
            g.city_set_population(city, 3);
            g.city_change_base_yield_rate(city, YieldType::YIELD_PRODUCTION, hammers);
            g.city_change_base_yield_rate(city, YieldType::YIELD_COMMERCE, 30);
        }
        let manor = d.t::<BuildingType>("BUILDING_GOVERNORS_MANOR");
        let unit = d.t::<UnitType>("UNIT_VAMPIRE");
        let bronze = d.t::<TechType>("TECH_BRONZE_WORKING");
        let law = d.t::<TechType>("TECH_CODE_OF_LAWS");
        g.teams[team].has_tech[bronze] = true;
        g.teams[team].has_tech[law] = false;
        assert_eq!(first_manor(&g, b), None);
        g.teams[team].has_tech[law] = true;
        assert_eq!(first_manor(&g, a), None);
        assert_eq!(crate::production::enabler_building(&g, b, 0), Some(manor));
        let class = d.buildings[manor].building_class_type.unwrap();
        g.players[p].building_class_making[class] = 1;
        assert_eq!(first_manor(&g, b), None);
        g.players[p].building_class_making[class] = 0;
        assert!(!g.city_can_train(b, unit, false, false, false, false));
        g.city_set_num_real_building(b, manor, 1);
        assert_eq!(first_manor(&g, a), None);
        let ai = Ai::new();
        let order = |g: &Game| Calabim.production(&ai, g, b, 0);
        assert_eq!(Calabim.production(&ai, &g, b, 1), None);
        assert_eq!(order(&g), Some(Choice::Train(unit, UnitAIType::UNITAI_ATTACK)));
        let class = d.units[unit].unit_class_type.unwrap();
        g.players[p].unit_class_making[class] = 1;
        assert_eq!(order(&g), None);
        g.players[p].unit_class_making[class] = 0;
        g.player_init_unit(p, unit, 12, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        assert_eq!(order(&g), None);
    }
}
