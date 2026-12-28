//! Doviello. They keep casters, their Shamans (the Doviello Adept, no Mage Guild needed):
//! [`super::unique_casters`], the owner's rule that civilizations use their unique units (CLAUDE.md
//! "AI changes"). Their War Machine and Bison Riders come from the generic building-gated units
//! (`production::unit_building`); the War Machine (Hero promotion) is trained as a hero.
//!
//! Worker -> Beastman (`SPELL_UPGRADE_DOVIELLO_WARRIOR`; the rules' AI gate: at war, with as many
//! workers as cities) turns only the workers our land does not need into Beastmen
//! ([`Doviello::spell_value`], `production::worker_target`), and they fight as Beastmen
//! (`units::fighters_off_worker_ai`). The cast kept the worker AI, so its Beastmen built nothing
//! and were counted as workers: production trained none, and they sat in our cities. Once they
//! fought, production trained workers at war and the cast took them again (docs/AI_LOG.md,
//! "Unique units"). Gated, against the same build without the two (seeds 9201-9240): share at
//! the end -17 (t -0.20), alive flat; from turn 300, 1.3 more workers (t 2.9), improvements
//! +4-10%, research +8-13%.
//!
//! The Cull (their world spell, docs/CARDS.md): with its cast pending, cast on the plot with the most of
//! our units where the weaker half that dies are all of the lowest tier we can build or older,
//! leaving 2 or more units in a city; it waits for such a plot of 6 or more units ([`cull`]).
//!
//! Tried and not kept (docs/AI_LOG.md): holding Wild Hunt (FFH2's world spell, a wolf for every
//! unit of ours) for the strike, a city in peril or 20 turns of war, with the wolves made army
//! units in the stacks; no
//! Worker -> Beastman conversion unless the worker is about to be captured; a gold reserve for the
//! upgrade spells; a Siege Workshop and Stables for the War Machine and the Bison Rider (never
//! reached in the measured games; generic now).

use ffh_core::ffh::world_ritual_spells::small::cull_units;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::SpellTarget;
use ffh_data::*;

use super::CivPlay;
use crate::production::{count_workers, worker_target, Choice, Land};
use crate::view::View;
use crate::Ai;

pub struct Doviello;

impl CivPlay for Doviello {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { beelines: vec!["TECH_IRON_WORKING"], ..Default::default() }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, threat: i32) -> Option<Choice> {
        super::unique_casters(g, c, threat)
    }

    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        cull(g, v.p);
    }

    /// Workers made Beastmen only beyond what the land they are on needs (see the module doc).
    fn spell_value(&self, g: &Game, u: UnitId, spell: SpellType, value: i32) -> i32 {
        if matches!(g.d.spells[spell].base.type_.as_str(), "SPELL_UPGRADE_DOVIELLO_WARRIOR" | "SPELL_UPGRADE_DOVIELLO_WARRIOR_SLAVE") {
            let p = g.units[u].owner;
            let land = Land::at(g, p, g.unit_plot(u));
            if count_workers(g, p, &land) <= worker_target(g, p, &land) {
                return 0;
            }
        }
        value
    }
}

/// The fewest units on a plot for The Cull: three die for the experience of the other three. With three or
/// four the ritual cost more than the squad.
const CULL_MIN_UNITS: usize = 6;

/// The lowest tier among the land combat units player `p` can train now (`None`: none).
fn lowest_buildable_tier(g: &Game, p: PlayerId) -> Option<i32> {
    let d = g.d;
    d.units
        .keys()
        .filter(|&ut| {
            let i = &d.units[ut];
            i.attack_rating() > 0 && i.domain_type == Some(DomainType::DOMAIN_LAND) && i.production_cost > 0 && g.player_offers_unit(p, ut) && g.player_can_train(p, ut, false, false, false)
        })
        .map(|ut| d.units[ut].tier)
        .min()
}

/// Where we would cast The Cull now: the plot with the most of our units (ties: the lower plot)
/// where the weaker half are all of the lowest tier we can build or older, 6 or more units, and 2
/// or more left in a city. Its ritual waits for one too (`world_rituals::civ_gate`).
pub(crate) fn cull_plot(g: &Game, p: PlayerId) -> Option<PlotIdx> {
    let d = g.d;
    let mut plots: Vec<PlotIdx> = g.players[p].units.iter().filter(|&&u| g.units.contains(u)).filter_map(|&u| g.unit_plot_opt(u)).collect();
    plots.sort();
    plots.dedup();
    let crowds: Vec<(PlotIdx, Vec<UnitId>)> = plots.into_iter().map(|q| (q, cull_units(g, p, q))).filter(|(_, units)| units.len() >= CULL_MIN_UNITS).collect();
    if crowds.is_empty() {
        return None;
    }
    let tier = lowest_buildable_tier(g, p)?;
    let mut best: Option<(usize, PlotIdx)> = None;
    for (q, units) in crowds {
        let n = units.len();
        let killed = &units[..n / 2];
        if killed.iter().any(|&u| d.units[g.units[u].unit_type].tier > tier) {
            continue;
        }
        if g.map.plots[q].plot_city.is_some() && n - n / 2 < 2 {
            continue;
        }
        if best.map_or(true, |(bn, bq)| n > bn || (n == bn && q < bq)) {
            best = Some((n, q));
        }
    }
    best.map(|(_, q)| q)
}

/// The Cull, with its cast pending, at [`cull_plot`].
fn cull(g: &mut Game, p: PlayerId) {
    const SPELL: &str = "SPELL_THE_CULL";
    if super::world_spell::caster(g, p, SPELL).is_none() {
        return;
    }
    if let Some(q) = cull_plot(g, p) {
        super::world_spell::cast_at(g, p, SPELL, SpellTarget::Plot(q));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The only worker overseas is not to spare, however many there are at home.
    #[test]
    fn the_only_worker_overseas_stays_a_worker() {
        let mut g = crate::testkit::two_landmass_game_with(34, &["CIVILIZATION_DOVIELLO", "CIVILIZATION_BANNOR"]);
        let d = g.d;
        let us = PlayerId(0);
        g.player_init_city(us, 5, 5, true, true);
        g.player_init_city(us, 14, 5, true, true);
        let mut put = |x: i32| g.player_init_unit(us, d.t::<UnitType>("UNIT_WORKER"), x, 5, Some(UnitAIType::UNITAI_WORKER), None);
        let at_home: Vec<UnitId> = (0..5).map(|_| put(5)).collect();
        let overseas = put(14);
        let spell = d.t::<SpellType>("SPELL_UPGRADE_DOVIELLO_WARRIOR");
        assert_eq!(Doviello.spell_value(&g, at_home[0], spell, 100), 100);
        assert_eq!(Doviello.spell_value(&g, overseas, spell, 100), 0);
    }

    /// The Cull's ritual waits for a plot its spell would be cast on: six Beastmen together, not
    /// five, nor six units of a higher tier.
    #[test]
    fn the_culls_ritual_waits_for_a_crowd_to_cull() {
        let mut g = crate::testkit::one_landmass_game_with(34, &["CIVILIZATION_DOVIELLO", "CIVILIZATION_BANNOR"]);
        let d = g.d;
        let us = PlayerId(0);
        g.player_found(us, 4, 5);
        crate::testkit::remove_guards(&mut g);
        let ritual = d.t::<ProjectType>("PROJECT_RITUAL_THE_CULL");
        let gate = |g: &Game| crate::world_rituals::civ_gate(g, us, ritual);
        let put = |g: &mut Game, name: &str, x: i32| g.player_init_unit(us, d.t::<UnitType>(name), x, 5, None, None);
        for _ in 0..6 {
            put(&mut g, "UNIT_BATTLEMASTER", 8);
        }
        assert!(!gate(&g), "none to spare");
        for _ in 0..5 {
            put(&mut g, "UNIT_BEASTMAN", 12);
        }
        assert!(!gate(&g), "five");
        put(&mut g, "UNIT_BEASTMAN", 12);
        assert!(gate(&g));
        assert_eq!(cull_plot(&g, us), g.map.plot_xy(12, 5));
    }
}
