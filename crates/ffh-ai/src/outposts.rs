//! Outposts (docs/NAVAL.md, sections 8 and 9; a rules change's AI, kept small: docs/AI.md).
//!
//! - **Raising** ([`turn`]): an outpost at its full population whose lane is open is raised to a
//!   city while we are at peace with every civilization and hold three times the cost in gold;
//!   one a turn.
//! - Its garrison and its lane's patrols: the defense and patrol logic count outposts as any city
//!   (`naval::patrol_target`'s third need is our outposts' lanes).

use ffh_core::game::Game;
use ffh_core::ids::*;

/// Once a turn (module comment): an outpost raised to a city when rich and at peace.
pub fn turn(g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) || g.player_get_num_outposts(p) == 0 {
        return;
    }
    let team = g.players[p].team;
    let at_war = g.civ_player_ids().any(|q| g.players[q].alive && g.at_war(team, g.players[q].team));
    if at_war || g.players[p].gold < 3 * g.outpost_raise_cost() {
        return;
    }
    let mut ready: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| g.cities.contains(c) && g.city_outpost_full(c) && !g.cities[c].lane.is_empty()).collect();
    ready.sort();
    if let Some(&c) = ready.first() {
        crate::trace!(g, p, "raises outpost {}", g.cities[c].name);
        g.tel_decision(p, "outpost", "raise", "rich", 0, String::new);
        g.player_raise_outpost(p, c);
    }
}
