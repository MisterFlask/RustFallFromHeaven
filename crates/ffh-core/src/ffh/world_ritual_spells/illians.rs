//! The Illians' world spell, Frozen Passage, and the Sea Ice it leaves (the owner's decision,
//! 2026-11-11: it replaces FFH2's Stasis; docs/PORTING.md, "Changes from FFH2").
//!
//! - **Frozen Passage** (`SPELL_FROZEN_PASSAGE`, a world spell spending a charge of
//!   `PROJECT_RITUAL_FROZEN_PASSAGE`): cast at a water plot the caster's team has revealed, within
//!   [`FROZEN_PASSAGE_RANGE`] plots of a plot its owner owns or of Sea Ice. Every water plot
//!   within [`FROZEN_PASSAGE_RADIUS`] plots of it becomes Sea Ice, for good.
//! - **Sea Ice** (`Plot::sea_ice`): a flat land plot of `TERRAIN_SNOW`. It loses its feature,
//!   improvement and route and keeps its resource. It yields nothing and no city works it
//!   (`plot_calculate_yield`, `plot_is_unworkable`); no city is founded on it
//!   (`player_can_found`), nothing is built on it (`plot_can_build`, `plot_is_unimprovable`), it
//!   takes no feature and its terrain does not change (the plot setters). Land units cross it at
//!   a cost of 1 (`plot_movement_cost`); ships do not enter it (it is land), but a ship the water
//!   froze under stays (`plot_is_valid_domain_for_location`) and leaves to the water next to it.
//! - **Break ice** (an order of ships, not a spell: the owner's decision, 2026-12-17): any ship,
//!   at an adjacent Sea Ice plot with no unit on it (or the Sea Ice it stands on, alone;
//!   [`Game::unit_break_ice_targets`]). It needs no movement points; a ship held in place cannot
//!   start it ([`BreakIceRefusal`]). The ship is held [`BREAK_ICE_TURNS`] turns
//!   (`Unit::breaking_ice` keeps the plot, [`Game::unit_break_ice`]); when the hold ends, if the
//!   plot is still Sea Ice and no unit but the ship stands on it, it is water again: Coast next
//!   to land that is not Sea Ice, else Ocean ([`Game::unit_finish_break_ice`]).
//!
//! The water and land change goes through `plot_set_plot_type_with` without erasing the plot
//! (its units and resource stay) and without the per-plot area update; the areas are recalculated
//! once per cast ([`Game::plot_freeze_sea_ice`], [`Game::plot_thaw_sea_ice`]).

use crate::log::{LogMark};
use crate::ffh::dispatch::*;
use crate::ffh::pycall::PyCall;
use crate::game::Game;
use crate::ids::*;
use crate::structs::SpellTarget;
use ffh_data::*;

/// How far from its caster's owner's plots, or from Sea Ice, Frozen Passage's target may be.
pub const FROZEN_PASSAGE_RANGE: i32 = 5;
/// The radius around its target that Frozen Passage freezes.
pub const FROZEN_PASSAGE_RADIUS: i32 = 2;

/// `PyResult` functions.
pub fn find_spell(name: &str) -> Option<SpellFn> {
    let f: SpellFn = match name {
        "spellFrozenPassage" => spell_frozen_passage,
        _ => return None,
    };
    Some(f)
}

/// `PyRequirement` functions (none: the targets gate the spell).
pub fn find_req(_name: &str) -> Option<ReqFn> {
    None
}

/// `py_targets` functions.
pub fn find_targets(name: &str) -> Option<TargetsFn> {
    let f: TargetsFn = match name {
        "targetsFrozenPassage" => targets_frozen_passage,
        _ => return None,
    };
    Some(f)
}

/// `py_target_label` functions (none).
pub fn find_target_label(_name: &str) -> Option<TargetLabelFn> {
    None
}

/// The plots within `range` plots (plot distance) of plot `t`, each once, in plot order.
pub fn plots_within(g: &Game, t: PlotIdx, range: i32) -> Vec<PlotIdx> {
    let (x, y) = g.map.xy(t);
    let mut out = Vec::new();
    for dy in -range..=range {
        for dx in -range..=range {
            if let Some(q) = g.plot_xy(x, y, dx, dy) {
                let (qx, qy) = g.map.xy(q);
                if g.plot_distance(x, y, qx, qy) <= range {
                    out.push(q);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Does plot `q` anchor Frozen Passage for player `p`: owned by it, or Sea Ice?
fn anchors(g: &Game, p: PlayerId, q: PlotIdx) -> bool {
    let plot = &g.map.plots[q];
    plot.sea_ice || plot.owner == Some(p)
}

/// May `caster` cast Frozen Passage at `t` ([`frozen_passage_plot_ok`] for its owner)? (The
/// charge and the civilization are the spell's own checks.)
pub fn frozen_passage_ok(g: &Game, caster: UnitId, t: PlotIdx) -> bool {
    frozen_passage_plot_ok(g, g.units[caster].owner, t)
}

/// Is `t` a Frozen Passage target for player `p`'s casters: water its team has revealed, within
/// [`FROZEN_PASSAGE_RANGE`] plots of a plot `p` owns or of Sea Ice?
pub fn frozen_passage_plot_ok(g: &Game, p: PlayerId, t: PlotIdx) -> bool {
    g.plot_is_water(t) && g.map.plots[t].revealed[g.players[p].team] && plots_within(g, t, FROZEN_PASSAGE_RANGE).into_iter().any(|q| anchors(g, p, q))
}

/// Every Frozen Passage target for player `p`'s casters ([`frozen_passage_plot_ok`]), in plot
/// order: one pass over the plots, and each anchor marks the plots in range of it once.
pub fn frozen_passage_plots_ok(g: &Game, p: PlayerId) -> Vec<PlotIdx> {
    let team = g.players[p].team;
    let mut near = vec![false; g.map.num_plots()];
    for q in g.map.plot_ids() {
        if anchors(g, p, q) {
            for t in plots_within(g, q, FROZEN_PASSAGE_RANGE) {
                near[t.idx()] = true;
            }
        }
    }
    g.map.plot_ids().filter(|&t| near[t.idx()] && g.plot_is_water(t) && g.map.plots[t].revealed[team]).collect()
}

/// `targetsFrozenPassage(pCaster)`: every valid target, in plot order
/// ([`frozen_passage_plots_ok`] for the caster's owner).
fn targets_frozen_passage(g: &Game, caster: UnitId, _call: &PyCall) -> Vec<SpellTarget> {
    frozen_passage_plots_ok(g, g.units[caster].owner).into_iter().map(SpellTarget::Plot).collect()
}

/// The water plots Frozen Passage at `t` freezes: within [`FROZEN_PASSAGE_RADIUS`] plots.
pub fn frozen_passage_plots(g: &Game, t: PlotIdx) -> Vec<PlotIdx> {
    plots_within(g, t, FROZEN_PASSAGE_RADIUS).into_iter().filter(|&q| g.plot_is_water(q)).collect()
}

/// `spellFrozenPassage(pCaster)`.
fn spell_frozen_passage(g: &mut Game, caster: UnitId, _call: &PyCall) {
    let Some(SpellTarget::Plot(t)) = g.spell_target else { return };
    if !frozen_passage_ok(g, caster, t) {
        return;
    }
    let plots = frozen_passage_plots(g, t);
    g.plot_freeze_sea_ice(&plots);
    let turn = g.game_turn();
    let (x, y) = g.map.xy(t);
    let n = plots.len();
    // The players who have revealed the plot are told.
    let to = g.audience_revealed_plot(t);
    g.log.msg_to_at(turn, to, (x, y), LogMark::Event, || format!("Frozen Passage: {n} water plots within {FROZEN_PASSAGE_RADIUS} plots of ({x}, {y}) become Sea Ice"));
}

/// How many turns the Break ice order holds its ship before the plot thaws.
pub const BREAK_ICE_TURNS: i32 = 2;

/// Why a unit cannot break the ice of a plot ([`Game::unit_break_ice_refusal`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakIceRefusal {
    /// Only ships break ice.
    NotShip,
    /// The unit is held in place for this many turns (breaking ice already, or held otherwise).
    Held(i32),
    /// The plot is not one of the unit's targets ([`Game::unit_break_ice_targets`]).
    NotTarget,
}

impl Game {
    /// The plots ship `u` may break the ice of where it stands: the adjacent Sea Ice plots with no
    /// unit on them, and its own plot when it is Sea Ice with no other unit on it (in plot order;
    /// none for a unit that is not a ship). Whether it is held in place now is not asked
    /// ([`Game::unit_break_ice_refusal`]).
    pub fn unit_break_ice_targets(&self, u: UnitId) -> Vec<PlotIdx> {
        if self.unit_get_domain_type(u) != DomainType::DOMAIN_SEA {
            return Vec::new();
        }
        let Some(at) = self.unit_plot_opt(u) else { return Vec::new() };
        plots_within(self, at, 1)
            .into_iter()
            .filter(|&q| {
                let plot = &self.map.plots[q];
                plot.sea_ice && if q == at { plot.units.iter().all(|&o| o == u) } else { plot.units.is_empty() }
            })
            .collect()
    }

    /// Why unit `u` cannot start breaking the ice of plot `t` now, if it cannot: not a ship, held
    /// in place, or `t` not among [`Game::unit_break_ice_targets`].
    pub fn unit_break_ice_refusal(&self, u: UnitId, t: PlotIdx) -> Option<BreakIceRefusal> {
        if self.unit_get_domain_type(u) != DomainType::DOMAIN_SEA {
            return Some(BreakIceRefusal::NotShip);
        }
        let held = self.unit_get_immobile_timer(u);
        if held > 0 {
            return Some(BreakIceRefusal::Held(held));
        }
        if !self.unit_break_ice_targets(u).contains(&t) {
            return Some(BreakIceRefusal::NotTarget);
        }
        None
    }

    /// Ship `u` starts breaking the ice of plot `t` (the Break ice order): it is held
    /// [`BREAK_ICE_TURNS`] turns, then the plot thaws ([`Game::unit_finish_break_ice`]). Refused,
    /// nothing changes.
    pub fn unit_break_ice(&mut self, u: UnitId, t: PlotIdx) -> Result<(), BreakIceRefusal> {
        if let Some(r) = self.unit_break_ice_refusal(u, t) {
            return Err(r);
        }
        self.units[u].breaking_ice = Some(t);
        self.unit_change_immobile_timer(u, BREAK_ICE_TURNS);
        Ok(())
    }

    /// The hold of ship `u` breaking the ice of plot `t` has ended (`unit_set_immobile_timer`, which
    /// has cleared `Unit::breaking_ice`): the plot thaws if it is still Sea Ice and no unit but the
    /// ship stands on it.
    pub(crate) fn unit_finish_break_ice(&mut self, u: UnitId, t: PlotIdx) {
        if !self.map.plots[t].sea_ice || self.map.plots[t].units.iter().any(|&o| o != u) {
            return;
        }
        self.plot_thaw_sea_ice(t);
        let p = self.units.get(u).map(|unit| unit.owner);
        let turn = self.game_turn();
        let (x, y) = self.map.xy(t);
        self.log.msg_at(turn, p, (x, y), || format!("Break ice: ({x}, {y}) is water again"));
    }

    /// Is plot `t` Sea Ice?
    #[inline]
    pub fn plot_is_sea_ice(&self, t: PlotIdx) -> bool {
        self.map.plots[t].sea_ice
    }

    /// The water plots among `plots` become Sea Ice (module doc): flat land of snow, without its
    /// feature, improvement or route, keeping its units and resource. The areas are recalculated
    /// once, and the cities that worked them place their citizens elsewhere.
    pub fn plot_freeze_sea_ice(&mut self, plots: &[PlotIdx]) {
        let snow = self.d.t::<TerrainType>("TERRAIN_SNOW");
        let mut cities: Vec<CityId> = Vec::new();
        let mut changed = false;
        for &t in plots {
            if !self.plot_is_water(t) {
                continue;
            }
            changed = true;
            self.plot_set_feature_type(t, None);
            self.plot_set_improvement_type(t, None);
            self.plot_set_route_type(t, None, true);
            // A temporary terrain would come back when its timer ends.
            self.map.plots[t].real_terrain_type = None;
            self.map.plots[t].temp_terrain_timer = 0;
            self.plot_set_plot_type_with(t, PlotType::PLOT_LAND, false, false);
            self.plot_set_terrain_type(t, snow, false);
            self.map.plots[t].sea_ice = true;
            self.plot_update_yield(t);
            if let Some(c) = self.map.plots[t].working_city.filter(|&c| self.cities.contains(c)) {
                if !cities.contains(&c) {
                    cities.push(c);
                }
            }
        }
        if !changed {
            return;
        }
        self.map_recalculate_areas();
        for c in cities {
            if self.cities.contains(c) {
                self.city_verify_working_plots(c);
            }
        }
    }

    /// Sea Ice plot `t` is water again: Coast when a plot next to it is land that is not Sea Ice,
    /// else Ocean. Its units stay (the caller checks that only a ship is there); the areas are
    /// recalculated.
    pub fn plot_thaw_sea_ice(&mut self, t: PlotIdx) {
        if !self.map.plots[t].sea_ice {
            return;
        }
        let d = self.d;
        let by_land = plots_within(self, t, 1).into_iter().any(|q| q != t && !self.plot_is_water(q) && !self.map.plots[q].sea_ice);
        let terrain = d.t::<TerrainType>(if by_land { "TERRAIN_COAST" } else { "TERRAIN_OCEAN" });
        self.map.plots[t].sea_ice = false;
        self.plot_set_plot_type_with(t, PlotType::PLOT_OCEAN, false, false);
        self.plot_set_terrain_type(t, terrain, false);
        self.plot_update_yield(t);
        self.map_recalculate_areas();
    }
}

#[cfg(test)]
mod tests;
