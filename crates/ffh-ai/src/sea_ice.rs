//! The AI's Break ice order (the rules: `ffh_core::ffh::world_ritual_spells::illians`,
//! `Game::unit_break_ice`): once its units have moved, a ship of ours that ends its turn idle
//! (moves left, no orders) next to Sea Ice (or on it) within [`BREAK_ICE_RANGE`] plots of one of
//! our cities breaks it, so no enemy walks over it to our coast. Only while at war with another
//! civilization: the Marches' north edge is ice in every game (docs/MAPGEN.md, "The Shelf"), a road
//! that peacetime ships would wear away for nothing. A player whose own world ritual is Frozen
//! Passage (the Illians) breaks none: the ice is theirs, cast where it is a passage or an enemy's
//! loss (`civs::illians`). Ad hoc (a rules change, CLAUDE.md "AI changes").

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

/// How far from one of our cities Sea Ice is broken.
pub const BREAK_ICE_RANGE: i32 = 4;

/// The turn's Break ice orders of player `p`.
pub fn end_turn(g: &mut Game, p: PlayerId) {
    if g.player_world_ritual(p).is_some_and(|pr| g.d.projects[pr].base.type_ == "PROJECT_RITUAL_FROZEN_PASSAGE") {
        return;
    }
    if g.team_get_at_war_count(g.players[p].team, true) == 0 {
        return;
    }
    // Nothing to break while the map has no Sea Ice (the usual case: one pass over the plots).
    if !g.map.plot_ids().any(|q| g.map.plots[q].sea_ice) {
        return;
    }
    let cities: Vec<(i32, i32)> = g.players[p].cities.iter().filter(|&&c| g.cities.contains(c)).map(|&c| (g.cities[c].x, g.cities[c].y)).collect();
    if cities.is_empty() {
        return;
    }
    for u in g.players[p].units.clone() {
        if !g.units.contains(u) || g.unit_get_domain_type(u) != DomainType::DOMAIN_SEA || !g.unit_can_move(u) || g.unit_is_cargo(u) {
            continue;
        }
        let busy = g.units[u].group.and_then(|grp| g.groups.get(grp)).is_some_and(|grp| !grp.mission_queue.is_empty());
        // Held in place (breaking ice already, or held otherwise): no order.
        if busy || g.unit_get_immobile_timer(u) > 0 {
            continue;
        }
        let near = |t: PlotIdx| {
            let (x, y) = g.map.xy(t);
            cities.iter().map(|&(cx, cy)| g.plot_distance(x, y, cx, cy)).min().is_some_and(|d| d <= BREAK_ICE_RANGE)
        };
        let target = g.unit_break_ice_targets(u).into_iter().find(|&q| near(q));
        if let Some(t) = target {
            crate::trace!(g, p, "Break ice at {:?}", g.map.xy(t));
            let _ = g.unit_break_ice(u, t);
        }
    }
}
