//! Bannor: draft for threatened cities and put idle citizens into a Crusade.
//! Donal recruits. His Recruit (once: population / 3 + 1 units in his city) is valued by
//! `magic::recruit_value` (FfH's terms never cast it), and [`Bannor::turn`] casts it before our
//! units move: a unit trained at the end of our turn first moves on the next, and the army had
//! taken 3 of 9 Donals out of their city before the end-of-turn cast.
//!
//! Crusade (civic, needs a war with a civ; +25% unit production, Demagogs, Rally; but no
//! settlers, workers or diplomacy with enemies, and lost at peace) is adopted by the generic AI
//! in any war, through its `iAIWeight` of 1000 a city. Holding it back to wars we are clearly
//! winning on power ([`super::CivPlay::civic_value`]: ours at least 1.2x the enemies' sum, kept
//! once adopted) halved how often it was taken (15 -> 7 of 40 full games) and changed nothing
//! measurable (share@end +10, t 0.16; see docs/AI_LOG.md), so it was not kept.

use ffh_core::game::Game;
use ffh_core::ids::PlayerId;
use ffh_data::*;

use super::CivPlay;
use crate::view::View;
use crate::Ai;

pub struct Bannor;

impl CivPlay for Bannor {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { beelines: vec!["TECH_FANATICISM"], ..Default::default() }
    }

    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        // Recruit first, before a draft reduces what Donal can raise.
        let Some(recruit) = g.d.ty::<SpellType>("SPELL_RECRUIT") else { return };
        for u in g.players[v.p].units.clone() {
            if g.units.contains(u) && g.unit_can_cast(u, recruit, false) {
                let value = crate::magic::recruit_value(g, u);
                if value > 0 {
                    crate::magic::cast(g, u, recruit, "civ", value);
                }
            }
        }
        draft(g, v);
    }
}

/// Use the regular threat assessment. Don't empty healthy cities for an offensive:
/// only draft from angry citizens, and only if we can support more soldiers.
fn draft(g: &mut Game, v: &View) {
    let p = v.p;
    if !g.player_has_bannor_draft(p) {
        return;
    }
    let mut threats = v.peril.clone();
    threats.sort_by_key(|&(_, deficit)| std::cmp::Reverse(deficit));
    for (plot, _) in threats {
        let Some(c) = g.map.plots[plot].plot_city else { continue };
        if g.cities[c].owner != p {
            continue;
        }
        let offer = g.city_draft(c);
        // Sustained pressure can leave every citizen angry if we draft each turn.
        // Citizen Militia and Crusade can still help while the old anger wears off.
        if offer.anger > 0 && g.cities[c].conscript_anger_timer > 0 {
            continue;
        }
        let best = offer.choices.iter().filter(|x| x.minimum <= g.cities[c].population)
            .max_by_key(|x| (crate::view::type_defense_power(g.d, x.unit), -x.population));
        if let Some(u) = best.and_then(|x| g.city_draft_unit(c, Some(x.unit))) {
            g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_CITY_DEFENSE);
        }
    }
    if !g.player_crusade_draft(p) || !v.at_war() {
        return;
    }
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || g.cities[c].drafted {
            continue;
        }
        let idle = g.city_angry_population(c, 0);
        if idle == 0 || crate::finance::state(g, p).support_heavy() {
            continue;
        }
        let offer = g.city_draft(c);
        let best = offer.choices.iter().filter(|x| x.minimum <= g.cities[c].population && x.population <= idle)
            .max_by_key(|x| (crate::view::type_attack_power(g.d, x.unit), -x.population));
        if let Some(x) = best {
            g.city_draft_unit(c, Some(x.unit));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    #[test]
    fn draft_prioritizes_the_most_threatened_city() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let p = PlayerId(0);
        let a = g.player_init_city(p, 4, 5, true, true);
        let b = g.player_init_city(p, 10, 5, true, true);
        for c in [a, b] {
            g.city_set_population(c, 4);
        }
        let mut v = View::header(&g, p);
        draft(&mut g, &v);
        assert_eq!(g.players[p].conscript_count, 0);
        v.peril = vec![(g.city_plot(a), 1), (g.city_plot(b), 10)];
        draft(&mut g, &v);
        assert_eq!(g.cities[a].population, 4);
        assert_eq!(g.cities[b].population, 3);
        assert_eq!(g.players[p].conscript_count, 1);
        let u = *g.players[p].units.last().unwrap();
        assert_eq!(g.units[u].ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE));
    }

    #[test]
    fn sustained_pressure_does_not_stack_draft_anger() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        g.city_set_population(c, 5);
        let mut v = View::header(&g, p);
        v.peril = vec![(g.city_plot(c), 10)];
        g.city_change_conscript_anger_timer(c, 2);
        assert!(g.city_can_conscript(c));
        draft(&mut g, &v);
        assert_eq!(g.cities[c].population, 5);
        g.city_change_conscript_anger_timer(c, -2);
        draft(&mut g, &v);
        assert_eq!(g.cities[c].population, 4);
    }

    #[test]
    fn crusade_uses_idle_citizens_for_offense() {
        let mut g = crate::testkit::one_landmass_game_with(17, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let p = PlayerId(0);
        let c = g.player_init_city(p, 4, 5, true, true);
        g.city_set_population(c, 4);
        let crusade = g.d.t::<CivicType>("CIVIC_CRUSADE");
        g.player_set_civics(p, g.d.civics[crusade].civic_option_type.unwrap(), Some(crusade));
        let mut v = View::header(&g, p);
        v.civ_enemies = vec![g.players[PlayerId(1)].team];
        g.city_change_extra_happiness(c, 20);
        draft(&mut g, &v);
        assert_eq!(g.cities[c].population, 4);
        g.city_change_extra_happiness(c, -40);
        draft(&mut g, &v);
        assert_eq!(g.cities[c].population, 3);
        assert_eq!(g.cities[c].conscript_anger_timer, 0);
    }

    #[test]
    fn donal_recruits_before_he_moves() {
        let d = ffh_data::global();
        let mut g = one_landmass_game(17);
        let us = PlayerId(0);
        g.player_found(us, 4, 5);
        let city = g.players[us].cities[0];
        g.city_set_population(city, 6);
        let donal = g.player_init_unit(us, d.t::<UnitType>("UNIT_DONAL"), 4, 5, Some(UnitAIType::UNITAI_HERO), None);
        let before = g.players[us].units.len();
        let mut v = View::new(&g, us);
        Bannor.turn(&Ai::default(), &mut g, &mut v);
        assert_eq!(g.players[us].units.len(), before + 3, "population 6: 6 / 3 + 1 recruits");
        assert!(g.units[donal].has_casted && g.unit_moves_left(donal) > 0, "recruited, free to march");
    }
}
