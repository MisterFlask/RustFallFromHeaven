//! The great-person cards of the batch "battle more" on `Game` (docs/CARDS.md): what a unit's
//! battle kit (`ffh_data::BattleKit`, its type's and its promotions') makes of its fighter, the
//! defence a battle's defenders have from their plot (the Bastion's, the Cairn's), the drums at
//! the morale check, the arrows against city guards and the harpoons at sea. The resolver's side
//! is `formation/more_cards.rs`.
//!
//! | Card | Key | Here |
//! |---|---|---|
//! | Shieldbearer | `battle_shield` | the fighter's `kit.shield` |
//! | Fire Arrows | `damage_vs_guards` (promotion) | [`Game::unit_damage_vs_guards`] |
//! | War Drums | `battle_drums` | the fighter's `kit.drums`; [`Game::engage_drummed`] at the morale check |
//! | Gryphon Riders | `charge_anywhere`, `no_rest_on_water` | the fighter's `kit.charge_anywhere`; `ffh::cards::battle_more` for the water |
//! | Runeguard, Witch-Hunter, Automatons | `battle_immune` | the fighter's `kit.immune_*` |
//! | Lantern of Lugus | `attack_damage_type` (unit type) | [`Game::unit_attack_damage_type`] (`arms.rs`) |
//! | Bastion | `battle_defender_defense` (unit type) | [`Game::engage_defender_defense`] |
//! | Cairn Golem, Causeway | `engagement_defense` (improvement) | [`Game::engage_defender_defense`] |
//! | Leviathan Harpoons | `naval_damage_vs` | [`Game::unit_naval_damage_pct`] (the naval duel) |
//!
//! **The plot's defence.** In a battle on a plot, the defender's units have the larger of the
//! plot's improvement's `engagement_defense` (the Cairn's 75, the Causeway's 50) and the most
//! `battle_defender_defense` of a unit of their team on the plot (the Bastion's 50) as more defence
//! (Dv): one term, not the sum.

use ffh_data::*;

use super::formation::more_cards::Kit;
use super::formation::Fighter;
use super::report::TermSource;
use crate::game::Game;
use crate::ids::*;

impl Game {
    /// Unit `u`'s battle kit: its type's and its promotions' (`GameData::unit_battle_kit`).
    pub fn unit_battle_kit(&self, u: UnitId) -> BattleKit {
        let unit = &self.units[u];
        self.d.unit_battle_kit(unit.unit_type, |p| unit.has_promotion[p])
    }

    /// Unit `u`'s battle kit on its fighter `f` (module comment).
    pub(crate) fn engage_fighter_kit(&self, u: UnitId, f: &mut Fighter) {
        let k = self.unit_battle_kit(u);
        f.kit = Kit {
            shield: k.shield.clamp(0, 100),
            // (No unit here has the resolver's arrows against fixed fighters.)
            shots_at_walls: false,
            drums: k.drums.max(0),
            charge_anywhere: k.charge_anywhere,
            immune_spells: k.immune_spells,
            immune_charms: k.immune_charms,
            immune_hexes: k.immune_hexes,
        };
    }

    /// Unit `u`'s damage against city guards, percent more (`damage_vs_guards`: its type's and its
    /// promotions').
    pub fn unit_damage_vs_guards(&self, u: UnitId) -> i32 {
        let d = self.d;
        let unit = &self.units[u];
        d.units[unit.unit_type].damage_vs_guards + d.battle_promotions.iter().copied().filter(|&p| unit.has_promotion[p]).map(|p| d.promotions[p].damage_vs_guards).sum::<i32>()
    }

    /// Whether the committed units `units[range]` that do not sit out beat drums (War Drums): the
    /// side is immune to fear at the morale check.
    pub(crate) fn engage_drummed(&self, units: &[UnitId], range: std::ops::Range<usize>, sat_out: &[bool]) -> bool {
        range.into_iter().any(|i| !sat_out[i] && self.unit_battle_kit(units[i]).drums > 0)
    }

    /// The defended plot's improvement's `engagement_defense` (the Cairn, the Causeway), if any.
    pub fn plot_engagement_defense(&self, p: PlotIdx) -> Option<(ImprovementType, i32)> {
        let i = self.map.plots[p].improvement_type?;
        let pct = self.d.improvements[i].engagement_defense;
        (pct != 0).then_some((i, pct))
    }

    /// The defence (Dv) percent the defender's units of team `team` have in a battle on plot `to`
    /// (module comment): the larger of the plot's improvement's `engagement_defense` and the most
    /// `battle_defender_defense` of a living unit of the team there, with its source; none when
    /// both are 0.
    pub fn engage_defender_defense(&self, to: PlotIdx, team: TeamId) -> Option<(TermSource, i32)> {
        // (Read for every Dv of a battle's pair table: a promotion's kit is read only when some
        // promotion has the key.)
        static PROMOTIONS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let d = self.d;
        let promotions = *PROMOTIONS.get_or_init(|| d.promotions.keys().any(|p| d.promotions[p].kit.defender_defense != 0));
        let mut best = self.plot_engagement_defense(to).map(|(i, pct)| (TermSource::Improvement(i), pct));
        for &u in &self.map.plots[to].units {
            if !self.units.contains(u) || self.unit_is_dead(u) || self.unit_get_team(u) != team {
                continue;
            }
            let pct = if promotions { self.unit_battle_kit(u).defender_defense } else { d.units[self.units[u].unit_type].kit.defender_defense };
            if pct > 0 && best.as_ref().map_or(true, |(_, b)| pct > *b) {
                best = Some((TermSource::DefenderUnit(self.units[u].unit_type), pct));
            }
        }
        best
    }

    /// Whether unit `u` heals on `plot` (its type's `heal_building_class`, the Automatons: only in a
    /// city of its team with a building of that class; any other unit: yes).
    pub fn unit_heals_at(&self, u: UnitId, plot: PlotIdx) -> bool {
        let Some(class) = self.d.units[self.units[u].unit_type].heal_building_class else { return true };
        let team = self.unit_get_team(u);
        self.map.plots[plot].plot_city.filter(|&c| self.cities.contains(c) && self.city_team(c) == team).is_some_and(|c| self.city_is_has_building_class(c, class))
    }

    /// The percentage of the damage ship `u` deals to `other` in the rounds it wins of a naval
    /// battle (`naval_damage_vs`, its promotions' against `other`'s class: the Leviathan Harpoons).
    pub fn unit_naval_damage_pct(&self, u: UnitId, other: UnitId) -> i32 {
        let d = self.d;
        if self.unit_get_domain_type(u) != DomainType::DOMAIN_SEA {
            return 100;
        }
        let Some(class) = d.units[self.units[other].unit_type].unit_class_type else { return 100 };
        let unit = &self.units[u];
        let more: i32 = d.battle_promotions.iter().copied().filter(|&p| unit.has_promotion[p]).map(|p| d.promotions[p].naval_damage_vs[class]).sum();
        (100 + more).max(0)
    }
}

#[cfg(test)]
#[path = "more_cards_tests.rs"]
mod tests;
