//! Amurites: the arcane civilization (both leaders Arcane; the palace gives Fire, Body and
//! Metamagic mana; Wizards are Mages with a free Spellstaff; the research plan beelines Sorcery).
//! They keep casters so their Wizards come (a Wizard is an Adept upgraded at level 4):
//! `civs::casters_up_to`, a city mage's research in every city (docs/PORTING.md) and the owner's rule that civilizations use their unique units
//! (CLAUDE.md "AI changes").
//!
//! First tried in round 5 (commit 5c6fdbe; docs/AI_LOG.md), before casters cast in fights:
//! development seeds 1-40 win 5.0% -> 7.5% (2/1), share at the end +108 (t 1.06); fresh seeds
//! 5001-5064 win 4.7% -> 1.6% (0/2), share at the end -25 (t -0.31). Back since 2026-10-20 under
//! the owner's rule.
//!
//! Wellspring (their world spell, docs/CARDS.md): with its cast pending, placed on the valid plot nearest
//! the capital, for the mana worth most to them, `mana::node_value` ([`wellspring`]).

use ffh_core::game::Game;
use ffh_core::ids::*;

use ffh_core::ffh::world_ritual_spells::small::{wellspring_choice, wellspring_decode, wellspring_manas, wellspring_plot_ok};
use ffh_core::structs::SpellTarget;
use ffh_data::SpellType;

use super::CivPlay;
use crate::production::Choice;
use crate::view::View;
use crate::Ai;

pub struct Amurites;

impl CivPlay for Amurites {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`), after the Adepts who study.
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { beelines: vec!["TECH_KNOWLEDGE_OF_THE_ETHER", "TECH_BOWYERS", "TECH_SORCERY"], ..Default::default() }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        // One to study in every city (`casters::mage_quota`), and one for every three for the armies.
        let n = g.players[g.cities[c].owner].cities.len() as i32;
        super::casters_up_to(g, c, threat, n + (n + 2) / 3)
    }

    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        wellspring(g, v.p);
    }
}

/// Has `p` a plot a Wellspring could be raised on? Its ritual waits for one
/// (`world_rituals::civ_gate`).
pub(crate) fn wellspring_has_plot(g: &Game, p: PlayerId) -> bool {
    g.map.plot_ids().any(|q| wellspring_plot_ok(g, p, q))
}

/// Wellspring, with its cast pending: the valid plot nearest the capital (ties: the lower plot), with
/// the mana one more node of which is worth most to us (`mana::node_value`, as Agares's Well chooses;
/// ties in data order).
/// Placed by the player (`Game::player_place`): no unit casts it.
fn wellspring(g: &mut Game, p: PlayerId) {
    let Some(spell) = g.d.ty::<SpellType>("SPELL_WELLSPRING") else { return };
    let targets = g.player_place_targets(p, spell);
    let Some(cap) = g.players[p].capital_city.filter(|&c| g.cities.contains(c)) else { return };
    let (cx, cy) = (g.cities[cap].x, g.cities[cap].y);
    let plot = targets
        .iter()
        .filter_map(|&t| if let SpellTarget::Choice(ch) = t { wellspring_decode(g, ch).map(|(q, _)| q) } else { None })
        .min_by_key(|&q| {
            let (x, y) = g.map.xy(q);
            (g.plot_distance(cx, cy, x, y), q)
        });
    let Some(q) = plot else { return };
    let d = g.d;
    let Some(mana) = wellspring_manas(d).into_iter().map(|(b, _)| b).max_by_key(|&b| (crate::mana::node_value(g, p, b), std::cmp::Reverse(b))) else { return };
    let choice = SpellTarget::Choice(wellspring_choice(d, q, mana));
    if targets.contains(&choice) {
        crate::trace!(g, p, "world spell SPELL_WELLSPRING placed at {:?}", choice);
        g.player_place(p, spell, choice);
    }
}

#[cfg(test)]
mod tests {
    use ffh_data::*;

    use super::*;
    use crate::testkit::one_landmass_game_with;

    /// The Wellspring's ritual waits for a plot of ours that can take one.
    #[test]
    fn the_wellsprings_ritual_waits_for_a_bare_plot() {
        let mut g = one_landmass_game_with(18, &["CIVILIZATION_AMURITES", "CIVILIZATION_BANNOR"]);
        let us = PlayerId(0);
        let ritual = g.d.t::<ProjectType>("PROJECT_RITUAL_WELLSPRING");
        g.player_found(us, 6, 5);
        assert!(crate::world_rituals::civ_gate(&g, us, ritual));
        let farm = g.d.t::<ImprovementType>("IMPROVEMENT_FARM");
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.map.plots[q].owner == Some(us) && g.map.plots[q].plot_city.is_none() {
                g.map.plots[q].improvement_type = Some(farm);
            }
        }
        assert!(!crate::world_rituals::civ_gate(&g, us, ritual), "every plot is improved");
    }

    /// Wellspring raises the mana worth most to us, not the first type we lack in the data's order.
    #[test]
    fn wellspring_raises_the_mana_worth_most() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(17, &["CIVILIZATION_AMURITES", "CIVILIZATION_BANNOR"]);
        let us = PlayerId(0);
        g.player_found(us, 6, 5);
        let (nature, death) = (d.t::<BonusType>("BONUS_MANA_NATURE"), d.t::<BonusType>("BONUS_MANA_DEATH"));
        for b in [nature, death] {
            assert_eq!(g.player_get_num_available_bonuses(us, b), 0, "the fixture: neither is ours");
        }
        assert!(death < nature, "the fixture: Death comes first in the data");
        // A unit that grows with Nature mana makes it the one worth most.
        let u = g.player_init_unit(us, d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, None, None);
        g.unit_change_bonus_affinity(u, nature, 500);
        assert!(crate::mana::node_value(&g, us, nature) > crate::mana::node_value(&g, us, death));
        g.player_grant_world_ritual_pending(us).expect("a charge");
        wellspring(&mut g, us);
        assert_eq!(g.players[us].world_ritual_pending, None, "placed");
        let raised: Vec<BonusType> = g.map.plot_ids().filter(|&q| g.map.plots[q].owner == Some(us)).filter_map(|q| g.map.plots[q].bonus_type).filter(|&b| crate::mana::is_mana(d, b)).collect();
        assert_eq!(raised, vec![nature]);
    }
}
