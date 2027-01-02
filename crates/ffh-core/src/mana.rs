//! Mana (docs/PORTING.md, "Mana needs no node").
//!
//! A mana sphere belongs to the resource: map generation fixes it, and nothing changes it.
//!
//! **Land mana.** A sphere's resource on a plot counts for the plot's owner with no improvement
//! and no route ([`Game::plot_land_mana`]):
//! - from the sphere's technology (`BonusInfo::tech_free`); or
//! - whatever that technology, where an improvement that connects it stands on the plot: a node
//!   (the Wellspring places one) or a unique site (the Pyre of the Seraphic).
//!
//! No unit builds a node, and a plot with mana takes no other improvement
//! (`ImprovementRefusal::Mana`).
//!
//! Such a plot is usually on no trade network, so its mana cannot count through the plot's own
//! plot group as other resources do. It is tallied per player ([`Player::land_mana`]) and the
//! tally is part of what the capital's plot gives its plot group, as imports are
//! (`plot_update_plot_group_bonus`). A resource with `tech_free` never counts through its plot,
//! so a node on a road is not counted twice.
//!
//! [`Player::land_mana`]: crate::player::Player::land_mana

use crate::game::Game;
use crate::ids::*;
use ffh_data::*;

/// The 17 mana spheres and the node improvement of each, in the improvements' data order.
/// Ice is not one of them (it is Letum Frigus's alone), nor is raw mana (a map-generation
/// template).
pub fn mana_nodes(d: &GameData) -> Vec<(BonusType, ImprovementType)> {
    let mut out = Vec::new();
    for (imp, info) in d.improvements.iter_enumerated() {
        if info.unique {
            continue;
        }
        for bonus in d.bonuses.keys() {
            let harvest = &info.improvement_bonus[bonus];
            if d.bonuses[bonus].tech_free.is_some() && harvest.bonus_makes_valid && harvest.bonus_trade && !out.iter().any(|&(b, _)| b == bonus) {
                out.push((bonus, imp));
            }
        }
    }
    out
}

/// A luxury (Consumption): a resource, mana apart, that gives happiness.
pub fn is_luxury(d: &GameData, bonus: BonusType) -> bool {
    d.bonuses[bonus].happiness > 0 && !is_mana(d, bonus)
}

pub fn is_mana(d: &GameData, bonus: BonusType) -> bool {
    d.bonuses[bonus].bonus_class_type.is_some_and(|c| c.i() == d.defines.bonusclass_mana)
}

impl Game {
    /// Commerce each tile with mana gives player `p` on top of its own, once worked: the traits'
    /// (Arcane: 4). It needs neither the sphere's technology nor a node.
    pub fn player_mana_tile_commerce(&self, p: PlayerId) -> i32 {
        self.d.traits.keys().filter(|&t| self.players[p].traits[t]).map(|t| self.d.traits[t].mana_tile_commerce).sum()
    }

    /// Random standard sphere for a node discovered during play (lairs, Rites of Oghma).
    pub fn random_mana_bonus(&mut self) -> BonusType {
        let nodes = mana_nodes(self.d);
        nodes[self.soren_rand_num(nodes.len() as i32, "Mana sphere") as usize].0
    }

    /// Assign spheres after resource placement and start normalization, including far shores.
    /// Raw mana is only a placement template: keeping it until this pass preserves the total
    /// number and spacing of nodes. Only the map RNG is used, in plot order.
    pub fn mapgen_type_mana_nodes(&mut self) {
        let raw = self.d.t::<BonusType>("BONUS_MANA");
        let nodes = mana_nodes(self.d);
        for q in self.map.plot_ids() {
            if self.map.plots[q].bonus_type == Some(raw) {
                let bonus = nodes[self.map_rand_num(nodes.len() as i32, "Mana sphere") as usize].0;
                self.plot_set_bonus_type(q, Some(bonus));
            }
        }
    }

    /// The mana of plot `p` that counts for the plot's owner now, with no route (the module's
    /// "Land mana"): a sphere's resource the owner's team may trade (`tech_city_trade`: Fire and
    /// Death need Knowledge of the Ether), with the sphere's technology known or an improvement
    /// on the plot that connects it.
    pub fn plot_land_mana(&self, p: PlotIdx) -> Option<BonusType> {
        let d = self.d;
        let owner = self.map.plots[p].owner?;
        let team = self.players[owner].team;
        let bonus = self.plot_get_non_obsolete_bonus_type(p, team)?;
        let info = &d.bonuses[bonus];
        if info.tech_free.is_none() || !self.team_is_has_tech(team, info.tech_city_trade) {
            return None;
        }
        let connected = self.map.plots[p].improvement_type.is_some_and(|i| d.improvements[i].improvement_bonus[bonus].bonus_trade);
        (connected || self.team_is_has_tech(team, info.tech_free)).then_some(bonus)
    }

    /// Adds `change` to player `p`'s tally of land mana `bonus`, and to the capital's plot group
    /// while the tally is in it. Called by `plot_update_plot_group_bonus` only: every change of
    /// what [`Game::plot_land_mana`] reads (owner, resource, improvement, technologies) is
    /// already wrapped in a pair of its calls.
    pub fn player_change_land_mana(&mut self, p: PlayerId, bonus: BonusType, change: i32) {
        if change == 0 {
            return;
        }
        self.players[p].land_mana[bonus] += change;
        debug_assert!(self.players[p].land_mana[bonus] >= 0, "land mana below zero");
        if self.players[p].land_mana_attached {
            let group = self.player_get_capital_city(p).and_then(|c| self.plot_get_plot_group(self.city_plot(c), p));
            debug_assert!(group.is_some(), "land mana attached with no capital plot group");
            if let Some(group) = group {
                self.plot_group_change_num_bonuses(group, bonus, change);
            }
        }
    }
}
