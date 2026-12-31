//! Sheaim: both leaders are Summoner (Tebryn also Arcane), the palace gives Death, Chaos and Fire
//! mana, and the Training Yard is blocked (no tier-3 melee). FfH's research beelines
//! (`tech_goals`), and the Elegy of the Sheaim (the Armageddon counter rises by 5) once a
//! game (`own::first_ritual`). Worldbreak and the wild gates: `wild_gates.rs`.
//!
//! Tried, not kept (round 5, commit 4f00cf1; docs/AI_LOG.md): adepts need a Mage Guild in the
//! training city, which no AI builds (value about 0), so no Sheaim ever had a caster. Once
//! Knowledge of the Ether was known the most productive safe city built a Mage Guild (one per four
//! cities); at war, or preparing one, guild cities trained adepts up to one per two cities, taking
//! Death first (Raise Skeleton), then Fire. Development seeds 1-40: win 2.5% -> 2.5% (1/1 seeds won
//! by one side only), share at the end +95 (t 0.79); fresh seeds 5001-5064 (the civ with and
//! without its logic): win 0.0% -> 1.6% (1/0), share at turn 400 -144 (t -2.17), at the end -88
//! (t -0.97). The guilds (2.0 a game) and adepts come around turn 250 and cost more than they
//! bring.
//! Also tried: the Planar Gate valued by the creatures its city can call (0.1 a game, no effect; the
//! gate of the time rolled for them and cost twice as much).
//!
//! Each gate is set every turn to the creature worth the most now (`code_effects::gate_creature`).
//!
//! The generic spellcasting (`magic.rs`) casts with the casters there are and trains none
//! (docs/AI_LOG.md, "Spellcasting"); adepts for Raise Skeleton, an army unit a turn while at war,
//! are untried (docs/AI.md, "Known gaps").

use ffh_core::game::Game;
use ffh_core::ids::*;

use super::CivPlay;
use crate::production::Choice;
use crate::view::View;
use crate::Ai;

pub struct Sheaim;

impl CivPlay for Sheaim {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`).
    fn tech_goals(&self, _g: &Game, _p: PlayerId) -> super::TechGoals {
        super::TechGoals { beelines: vec!["TECH_CORRUPTION_OF_SPIRIT", "TECH_NECROMANCY", "TECH_SORCERY"], ..Default::default() }
    }

    fn turn(&self, _ai: &Ai, g: &mut Game, v: &mut View) {
        for c in g.players[v.p].cities.clone() {
            if g.city_has_planar_gate(c) {
                if let Some(u) = crate::code_effects::gate_creature(g, c) {
                    // It picks among those the gate can call.
                    let _ = g.player_set_gate_creature(v.p, c, u);
                }
            }
        }
    }

    fn production(&self, _ai: &Ai, g: &Game, c: CityId, _threat: i32) -> Option<Choice> {
        super::own::first_ritual(g, c, "PROJECT_ELEGY_OF_THE_SHEAIM")
    }
}
