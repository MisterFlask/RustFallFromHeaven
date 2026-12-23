//! Luchuirp. Their world ritual, Upgrade (a stack of Reinforced on each golem, docs/CARDS.md), is
//! started only with 4 or more golems that fight, not Mud Golems (`world_rituals::civ_gate`).
//!
//! FFH2's Gifts of Nantosuelta (replaced by Upgrade) left a Golden Hammer in each city, which can
//! become a free Engineer there (`SPELL_GIVE_HAMMER_TO_CRAFTSMAN`) or +1 strength on a unit that
//! takes it (`SPELL_TAKE_GOLDEN_HAMMER_UNIT`). No rule makes a Golden Hammer now; the valuation
//! below stays for one that exists: FfH's end-of-turn spell choice valued the take higher, so
//! the garrison warriors took nearly every hammer; units in our own cities now leave it, and the
//! hammer gives itself.
//!
//! Barnaxus, their hero, drops his Pieces where he dies, and a unit that carries them in a Luchuirp
//! city can rebuild him there (`SPELL_REBUILD_BARNAXUS`), the only way back for him. The hero is
//! made by the rules' code, which the generic value of a cast does not see (it counted only the lost
//! Pieces): in our own city the cast is worth [`REBUILD_PER_HAMMER`] a hammer of his cost.
//!
//! Tried, not kept (docs/AI_LOG.md): building the Sculptor's Studio (a specific building,
//! `PrereqBuilding`, that the generic production never builds) where it opens the Wood Golem or
//! the Gargoyle. With both golems, Wood Golems replaced the Dwarven Slingers and the Luchuirp
//! fell behind (world share at turn 300 -91); for the Gargoyle only, no gain (full games: win
//! 25% -> 20%, world share at the end -86).

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use super::CivPlay;

pub struct Luchuirp;

/// What a hammer of a rebuilt Barnaxus is worth on `casting::ffh_value`'s scale: above any flat
/// `ai_weight` a unit in a city has besides. Ad hoc.
const REBUILD_PER_HAMMER: i32 = 5;

impl CivPlay for Luchuirp {
    /// FfH's `AI_chooseTech` research plan (`tech_plan::goals`): Construction early (it counts
    /// as the military tier 2), then Elementalism and Sorcery once Trade is known.
    fn tech_goals(&self, g: &Game, p: PlayerId) -> super::TechGoals {
        let mut beelines = vec!["TECH_CONSTRUCTION"];
        if g.d.ty::<TechType>("TECH_TRADE").is_some_and(|t| g.team_is_has_tech(g.players[p].team, Some(t))) {
            beelines.extend(["TECH_ELEMENTALISM", "TECH_SORCERY"]);
        }
        super::TechGoals { early_military: Some("TECH_CONSTRUCTION"), beelines, ..Default::default() }
    }

    fn spell_value(&self, g: &Game, u: UnitId, spell: SpellType, value: i32) -> i32 {
        let here = g.unit_plot(u);
        let in_own_city = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == g.units[u].owner);
        if in_own_city && g.d.ty::<SpellType>("SPELL_TAKE_GOLDEN_HAMMER_UNIT") == Some(spell) {
            return 0;
        }
        // (The rules have checked the Pieces and that `u` is not Barnaxus himself.)
        if in_own_city && g.d.ty::<SpellType>("SPELL_REBUILD_BARNAXUS") == Some(spell) {
            return g.d.units[g.d.t::<UnitType>("UNIT_BARNAXUS")].production_cost.max(1) * REBUILD_PER_HAMMER;
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use crate::testkit::one_landmass_game_with;
    use crate::view::View;

    use super::*;

    /// A unit that carries the Pieces of Barnaxus in our city rebuilds him at the end of the turn;
    /// outside a city it cannot.
    #[test]
    fn the_pieces_carried_home_rebuild_barnaxus() {
        let d = ffh_data::global();
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_LUCHUIRP", "CIVILIZATION_BANNOR"]);
        let us = PlayerId(0);
        g.player_found(us, 5, 5);
        let rebuild = d.t::<SpellType>("SPELL_REBUILD_BARNAXUS");
        let barnaxus = d.t::<UnitType>("UNIT_BARNAXUS");
        let (warrior, pieces) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<PromotionType>("PROMOTION_PIECES_OF_BARNAXUS"));
        let away = g.player_init_unit(us, warrior, 8, 5, None, None);
        g.unit_set_has_promotion(away, pieces, true);
        assert_ne!(crate::casting::choose_spell(&g, away), Some(rebuild), "no city");
        g.unit_kill(away, false, None);
        let carrier = g.player_init_unit(us, warrior, 5, 5, None, None);
        g.unit_set_has_promotion(carrier, pieces, true);
        assert_eq!(crate::casting::choose_spell(&g, carrier), Some(rebuild));
        let heroes = |g: &Game| g.players[us].units.iter().filter(|&&u| g.units[u].unit_type == barnaxus && !g.units[u].death_delay).count();
        assert_eq!(heroes(&g), 0);
        let v = View::new(&g, us);
        crate::casting::end_turn(&mut g, &v);
        assert_eq!(heroes(&g), 1, "Barnaxus is back");
        assert!(!g.units[carrier].has_promotion[pieces], "the Pieces are spent");
    }
}
