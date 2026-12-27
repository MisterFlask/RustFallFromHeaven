//! The Horde (`ffh_core::horde`; docs/CRUSADE.md, "The Horde"): how its host plays the squads For
//! the Horde called out, and when the Clan of Embers calls them.
//!
//! Each squad acts by itself, as a barbarian band does: it strikes the enemies next to it when the
//! forecast says so (a crusade Host's bar, `crusade::host_attack_ok`), pillages the enemy's land it
//! crosses, marches on the nearest city of the civilization it drew, walks into one left open, and
//! pillages round one it cannot take. It rests only when badly hurt with no enemy beside it.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::crusade::{best_adjacent, health_percent, host_assault, pillage_near, staging, REFUSED_GOALS};
use crate::naval::has_way;
use crate::units::{alive, hold, move_to, push, skip};
use crate::view::View;

/// A squad below this average health rests, when nothing threatens it. Ad hoc.
const REST_HEALTH: i32 = 45;
/// It pillages beside its way from this distance to its goal. Ad hoc.
const PILLAGE_FROM: i32 = 3;
/// The Clan starts the ritual with this many squads to come (a city each). Ad hoc: with fewer the
/// ritual costs about as much as the squads.
const SQUADS_WORTH_A_RITUAL: usize = 4;

/// Whether `p` would get enough squads for the ritual For the Horde.
pub(crate) fn worth_calling(g: &Game, p: PlayerId) -> bool {
    g.horde_can_muster(p) && g.horde_muster_cities(p).len() >= SQUADS_WORTH_A_RITUAL
}

/// The whole turn of the horde's host `p`.
pub(crate) fn host_turn(g: &mut Game, p: PlayerId) {
    let Some(idx) = g.horde_of_host(p) else { return };
    let squads = g.hordes[idx].squads.clone();
    let mine = |g: &Game, u: UnitId| g.units.contains(u) && g.units[u].owner == p && !g.units[u].death_delay && g.unit_plot_opt(u).is_some();
    let first_call = !g.players[p].units.iter().any(|&u| g.units.contains(u) && g.unit_has_moved(u));
    let v = View::new(g, p);
    for squad in &squads {
        // (A battle may have parted it.)
        let mut lead: Option<UnitId> = None;
        for &u in &squad.units {
            if !mine(g, u) {
                continue;
            }
            match lead.and_then(|l| g.units[l].group.map(|grp| (l, grp))) {
                Some((l, grp)) if g.units[u].group != Some(grp) => {
                    let plot = g.unit_plot(u);
                    if g.unit_plot(l) == plot && g.unit_get_immobile_timer(u) == 0 && g.unit_can_join_group(u, plot, grp) {
                        g.unit_join_group(u, Some(grp), true);
                    }
                }
                Some(_) => {}
                None => lead = Some(u),
            }
        }
        let mut groups: Vec<GroupId> = Vec::new();
        for &u in squad.units.iter().filter(|&&u| mine(g, u)) {
            if let Some(grp) = g.units[u].group.filter(|x| !groups.contains(x)) {
                groups.push(grp);
            }
        }
        for grp in groups {
            if !alive(g, grp) {
                continue;
            }
            if first_call {
                // It decides afresh every turn (a resting squad is not "ready").
                g.group_clear_mission_queue(grp);
                g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
            }
            if g.group_ready_to_move(grp, false) {
                act(g, &v, p, grp, squad.target);
                if alive(g, grp) && g.group_ready_to_move(grp, true) {
                    skip(g, grp);
                }
            }
        }
    }
    crate::units::finalize(g, p);
}

/// The city of `target` nearest group `grp` on its landmass that it has a way to.
fn goal(g: &Game, grp: GroupId, here: PlotIdx, target: PlayerId) -> Option<PlotIdx> {
    let (x, y) = g.map.xy(here);
    let area = g.map.plots[here].area;
    let mut near: Vec<(i32, PlotIdx)> = g.players[target]
        .cities
        .iter()
        .filter(|&&c| g.cities.contains(c))
        .map(|&c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), g.city_plot(c)))
        .filter(|&(_, q)| g.map.plots[q].area == area)
        .collect();
    near.sort();
    near.into_iter().take(REFUSED_GOALS).map(|(_, q)| q).find(|&q| has_way(g, grp, q))
}

/// One squad's move (module comment).
fn act(g: &mut Game, v: &View, host: PlayerId, grp: GroupId, target: PlayerId) {
    let Some(head) = g.group_get_head_unit(grp) else { return };
    let here = g.unit_plot(head);
    let goal = goal(g, grp, here, target);
    if let Some(q) = best_adjacent(g, host, grp, here, goal) {
        if host_assault(g, v, grp, q) {
            return;
        }
    }
    let Some(head) = g.group_get_head_unit(grp).filter(|_| alive(g, grp)) else { return };
    let units = &g.groups[grp].units;
    let health = units.iter().map(|&u| health_percent(g, u)).sum::<i32>() / units.len().max(1) as i32;
    if health < REST_HEALTH && v.danger_at(here) == 0 && g.group_can_start_mission(grp, MissionType::MISSION_HEAL, -1, -1, None, false) {
        push(g, grp, MissionType::MISSION_HEAL, -1, -1, 0, false);
        return;
    }
    let Some(goal) = goal else {
        if !pillage_near(g, host, grp, head) {
            hold(g, grp);
        }
        return;
    };
    let ((hx, hy), (qx, qy)) = (g.map.xy(here), g.map.xy(goal));
    let far = g.plot_distance(hx, hy, qx, qy);
    if far == 1 && !g.plot_is_visible_enemy_unit_for_unit(goal, head) && g.group_can_move_into(grp, goal, false) {
        move_to(g, grp, goal, 0);
        return;
    }
    if far <= PILLAGE_FROM && pillage_near(g, host, grp, head) {
        return;
    }
    match staging(g, head, goal, here).filter(|&q| far > 1 && q != here) {
        Some(q) => move_to(g, grp, q, 0),
        None => hold(g, grp),
    }
}
