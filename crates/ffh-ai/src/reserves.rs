//! Reserves: what a field stack does in a war when neither the war's operation nor anything near it
//! wants it (docs/AI.md, "Reserves"). Three jobs, the last links of `military::army`'s chain before
//! it gathers, joins the main army or idles:
//!
//! - **Far relief** ([`relieve_far`]): a besieged city of ours beyond the allocator's five turns
//!   (`military_alloc::RELIEF_TURNS`), by land or over water in boats, when the reserves around it
//!   together match the besiegers.
//! - **Reinforcement** ([`reinforce`]): the war's target stands on a landmass where we hold a city,
//!   and the stack has no way to it by land (it stands on another landmass, or a third team's closed
//!   borders shut it in): in boats to a city of ours from which the target is reached, until the
//!   operation there has about twice what it needs.
//! - **Scouting in force** ([`look`]): at war with a civilization none of whose cities we have
//!   found, one stack walks to the edge of the land we know to be theirs, until a city shows and the
//!   campaign takes over.
//!
//! A stack on its way keeps its goal in its group's saved mission (`MISSIONAI_GUARD_CITY` and our
//! city, `MISSIONAI_EXPLORE` and the plot), so a game resumed from a save plays on. At sea,
//! [`at_sea`] holds it to that goal (`naval::in_boats` would take it to the nearest city).

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::units::{alive, move_to, skip};
use crate::view::View;

/// Far relief: the city is at most this many turns away.
const FAR_RELIEF_TURNS: i32 = 12;
/// The reserves counted toward a far relief stand within this many plots of the city.
const FAR_RELIEF_PLOTS: i32 = 20;
/// Reinforcement in boats: at most this many turns to the city (a unit in boats enters one water
/// plot a turn).
const CROSSING_TURNS: i32 = 10;
/// No stack takes to boats with an enemy warship in sight within this many plots.
const WARSHIP_PLOTS: i32 = 3;
/// The cities nearest the stack that a path is searched to.
const GOALS_ASKED: usize = 4;
/// Fighters of the stack that goes to look for the enemy's cities (what an operation sends to a city
/// whose garrison is unseen, `campaign::build_op`).
const LOOK_FIGHTERS: usize = 4;
/// It looks for cities the campaign would go for: within this many plots of ours
/// (`campaign::candidates`).
const LOOK_PLOTS: i32 = 20;

/// The goal of the group's saved mission of kind `kind`.
fn goal(g: &Game, grp: GroupId, kind: MissionAIType) -> Option<PlotIdx> {
    if g.groups[grp].ai_mission_ai_type != Some(kind) {
        return None;
    }
    g.group_ai_get_mission_ai_plot(grp)
}

fn dist(g: &Game, a: PlotIdx, b: PlotIdx) -> i32 {
    let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
    g.plot_distance(ax, ay, bx, by)
}

/// The turns to `to` and the flags of the way: by land, else in boats (with the technology, and no enemy
/// warship in sight near). A search that finds none goes over all the ground the stack can reach, and
/// idle stacks stand together: each is made once a turn for the stacks of one plot and speed ([`Asked`]).
pub(crate) fn way(g: &Game, v: &View, grp: GroupId, here: PlotIdx, to: PlotIdx) -> Option<(i32, i32)> {
    let moves = g.groups[grp].units.iter().map(|&u| g.unit_moves_left(u)).min().unwrap_or(0);
    let key = (here, to, moves, g.groups[grp].units.iter().all(|&u| g.unit_can_use_boats(u)));
    if let Some(&known) = v.campaign.asked.0.borrow().get(&key) {
        return known;
    }
    let found = search(g, grp, here, to);
    v.campaign.asked.0.borrow_mut().insert(key, found);
    found
}

/// The answers of [`way`] this turn, by the stack's plot, the goal, the stack's moves left, and whether it can take to boats.
#[derive(Default)]
pub(crate) struct Asked(std::cell::RefCell<std::collections::BTreeMap<(PlotIdx, PlotIdx, i32, bool), Option<(i32, i32)>>>);

/// [`way`]'s searches.
fn search(g: &Game, grp: GroupId, here: PlotIdx, to: PlotIdx) -> Option<(i32, i32)> {
    let by = |flags: i32| g.group_find_path(grp, here, to, flags).map(|path| (path.turns, flags));
    let by_land = if g.map.plots[here].area == g.map.plots[to].area { by(MOVE_IGNORE_DANGER) } else { None };
    by_land.or_else(|| {
        let team = g.players[g.groups[grp].owner].team;
        if !g.groups[grp].units.iter().all(|&u| g.unit_can_use_boats(u)) || crate::naval::enemy_warship_near(g, team, here, WARSHIP_PLOTS) {
            return None;
        }
        by(MOVE_BOATS | MOVE_IGNORE_DANGER)
    })
}

/// The nearest of our city plots `goals` (by turns, of the [`GOALS_ASKED`] nearest by distance) within
/// `max_turns` of the group: its plot and the way's flags.
fn nearest(g: &Game, v: &View, grp: GroupId, here: PlotIdx, goals: &[PlotIdx], max_turns: i32) -> Option<(PlotIdx, i32, i32)> {
    let mut near: Vec<(i32, PlotIdx)> = goals.iter().map(|&q| (dist(g, here, q), q)).collect();
    near.sort();
    near.into_iter().take(GOALS_ASKED).filter_map(|(_, q)| way(g, v, grp, here, q).filter(|w| w.0 <= max_turns).map(|(turns, flags)| (turns, q, flags))).min().map(|(turns, q, flags)| (q, turns, flags))
}

/// Walk (or cross) to `to`, the goal saved with the group. False when the stack did not leave its
/// plot: it has its other work.
fn go(g: &mut Game, grp: GroupId, here: PlotIdx, to: PlotIdx, flags: i32, kind: MissionAIType) -> bool {
    move_to(g, grp, to, flags);
    if !alive(g, grp) {
        return true;
    }
    if g.group_plot(grp) == Some(here) {
        // (Not on its way: the goal is not saved, so nothing counts it as coming.)
        if !g.groups[grp].mission_queue.is_empty() {
            g.group_clear_mission_queue(grp);
        }
        return !g.group_ready_to_move(grp, false);
    }
    end_turn(g, grp, to, kind);
    true
}

/// Ends the stack's turn on its way to `to`: one turn of the move at a time, as the campaign's march (a
/// group on a move of many turns is asked nothing until it ends, whatever comes in sight), and the goal
/// saved last (an order clears it).
pub(crate) fn end_turn(g: &mut Game, grp: GroupId, to: PlotIdx, kind: MissionAIType) {
    if !g.groups[grp].mission_queue.is_empty() && !g.group_ready_to_move(grp, false) {
        g.group_clear_mission_queue(grp);
    }
    if g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
    g.group_ai_set_mission_ai(grp, Some(kind), Some(to), None);
}

/// The rules' force of the units of `grp`.
fn force(g: &Game, units: &[UnitId]) -> i32 {
    units.iter().map(|&u| g.crusade_unit_force(u)).sum()
}

/// A field stack of ours in no operation, sent to no city by the allocator, and not in a besieged one.
fn reserve(g: &Game, v: &View, grp: GroupId) -> bool {
    crate::campaign::army_group(g, grp) && v.campaign.op_of(grp).is_none() && v.alloc.job_of(g, grp).is_none() && !g.group_plot(grp).is_some_and(|q| besieged(g, q))
}

/// Does an enemy besiege the city on `q` (`military_alloc::besiegers`)? (The stack in it does not leave it for another.)
fn besieged(g: &Game, q: PlotIdx) -> bool {
    g.map.plots[q].plot_city.is_some_and(|c| !crate::military_alloc::besiegers(g, c).is_empty())
}

/// [`crate::military::JobKind::RelieveFar`]: the nearest besieged city of ours that still lacks twice
/// the besiegers' force (the allocator's bar), where our units there, those on their way, and the
/// reserves around it (on its landmass or this stack's) together have at least the besiegers' (below that nothing is sent, as in the
/// allocator).
pub(crate) fn relieve_far(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx) -> bool {
    let p = v.p;
    if besieged(g, here) {
        return false;
    }
    let area = |q: PlotIdx| g.map.plots[q].area;
    let mut goals: Vec<PlotIdx> = Vec::new();
    for &c in &g.players[p].cities {
        let cp = g.city_plot(c);
        if cp == here {
            continue;
        }
        let enemy = force(g, &crate::military_alloc::besiegers(g, c));
        if enemy <= 0 {
            continue;
        }
        let inside: Vec<UnitId> = g.map.plots[cp].units.iter().copied().filter(|&u| g.units[u].owner == p).collect();
        let (mut have, mut around) = (force(g, &inside), 0);
        for &o in &g.players[p].groups {
            let Some(at) = g.group_plot(o).filter(|&at| at != cp) else { continue };
            // (Not a ship with orders to guard the port.)
            if !g.group_get_head_unit(o).is_some_and(|h| g.unit_get_domain_type(h) == DomainType::DOMAIN_LAND) {
                continue;
            }
            let sent = goal(g, o, MissionAIType::MISSIONAI_GUARD_CITY) == Some(cp);
            if o != grp && sent {
                have += force(g, &g.groups[o].units);
            } else if o == grp || reserve(g, v, o) && dist(g, at, cp) <= FAR_RELIEF_PLOTS && (area(at) == area(cp) || area(at) == area(here)) {
                around += force(g, &g.groups[o].units);
            }
        }
        if have * 100 < enemy * crate::military_alloc::RELIEF_FORCE_PCT && (have + around) * 100 >= enemy * crate::military_alloc::RELIEF_MIN_PCT {
            goals.push(cp);
        }
    }
    if goals.is_empty() {
        return false;
    }
    let Some((to, turns, flags)) = nearest(g, v, grp, here, &goals, FAR_RELIEF_TURNS) else { return false };
    let n = g.groups[grp].units.len() as i64;
    if !go(g, grp, here, to, flags, MissionAIType::MISSIONAI_GUARD_CITY) {
        return false;
    }
    let boats = flags & MOVE_BOATS != 0;
    crate::trace!(g, p, "reserves: {:?} ({} units) at {:?} goes to relieve the city at {:?}, {} turns{}", grp, n, g.map.xy(here), g.map.xy(to), turns, if boats { ", in boats" } else { "" });
    g.tel_decision(p, "reserves", "relieve_far", if boats { "boats" } else { "land" }, n, String::new);
    true
}

/// [`crate::military::JobKind::Reinforce`]: to a city of ours from which the war's target is reached
/// ([`crate::campaign::Wanted`]), while the operation there and the stacks on their way hold less than
/// about twice what it needs.
pub(crate) fn reinforce(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx) -> bool {
    let p = v.p;
    let Some(w) = v.campaign.wanted.as_ref() else { return false };
    if v.campaign.op_of(grp).is_some() || w.landings.contains(&here) || w.with_a_way.contains(&grp) || besieged(g, here) {
        return false;
    }
    let sent: i32 = g.players[p]
        .groups
        .iter()
        .filter(|&&o| o != grp && crate::campaign::army_group(g, o) && !w.with_a_way.contains(&o) && goal(g, o, MissionAIType::MISSIONAI_GUARD_CITY).is_some_and(|q| w.landings.contains(&q)))
        .map(|&o| g.groups[o].units.len() as i32)
        .sum();
    if w.have + sent >= w.need * 2 + 2 {
        return false;
    }
    let Some((to, turns, flags)) = nearest(g, v, grp, here, &w.landings, CROSSING_TURNS) else {
        crate::trace!(g, p, "reserves: {:?} ({} units) at {:?} has no way to the war's {} landings within {} turns", grp, g.groups[grp].units.len(), g.map.xy(here), w.landings.len(), CROSSING_TURNS);
        return false;
    };
    let n = g.groups[grp].units.len() as i64;
    if !go(g, grp, here, to, flags, MissionAIType::MISSIONAI_GUARD_CITY) {
        return false;
    }
    let boats = flags & MOVE_BOATS != 0;
    crate::trace!(g, p, "reserves: {:?} ({} units) at {:?} reinforces the war at {:?} ({} + {} of {}), {} turns{}", grp, n, g.map.xy(here), g.map.xy(to), w.have, sent, w.need, turns, if boats { ", in boats" } else { "" });
    g.tel_decision(p, "reserves", "reinforce", if boats { "boats" } else { "land" }, n, String::new);
    true
}

/// [`crate::military::JobKind::Look`]: at war with civilizations, no city of theirs known in the
/// campaign's reach (`campaign::Plan::blind`): one stack of at least [`LOOK_FIGHTERS`] goes to the
/// nearest plot known to be theirs beside land we have not seen. Standing there it sees the land beside
/// it, so the edge moves on until a city shows.
pub(crate) fn look(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx) -> bool {
    let p = v.p;
    if v.campaign.blind.is_empty() || besieged(g, here) {
        return false;
    }
    let fighters = |g: &Game, o: GroupId| g.groups[o].units.iter().filter(|&&u| crate::campaign::fights(g, u)).count();
    if fighters(g, grp) < LOOK_FIGHTERS {
        return false;
    }
    // (One stack looks: the one already on its way.)
    let looks = |o: GroupId| goal(g, o, MissionAIType::MISSIONAI_EXPLORE).is_some() && crate::campaign::army_group(g, o) && fighters(g, o) >= LOOK_FIGHTERS;
    if !looks(grp) && g.players[p].groups.iter().any(|&o| o != grp && looks(o)) {
        return false;
    }
    // The plot it is on its way to first, while it is still on the edge (else two as near, on either side
    // of a mountain, draw it to and fro); of the others, only those over open ground are searched a path to.
    let edge = edge(g, p, &v.campaign.blind, g.map.plots[here].area);
    if edge.is_empty() {
        return false;
    }
    let ground = crate::campaign::open_ground(g, p, here);
    let to_now = goal(g, grp, MissionAIType::MISSIONAI_EXPLORE);
    let mut ranked: Vec<(bool, i32, PlotIdx)> = edge.into_iter().filter(|&q| q != here && ground[q.idx()]).map(|q| (Some(q) != to_now, dist(g, here, q), q)).collect();
    ranked.sort();
    let Some((_, _, to)) = ranked.into_iter().take(8).find(|&(_, _, q)| crate::naval::has_way(g, grp, q)) else { return false };
    let n = g.groups[grp].units.len() as i64;
    if !go(g, grp, here, to, 0, MissionAIType::MISSIONAI_EXPLORE) {
        return false;
    }
    crate::trace!(g, p, "reserves: {:?} ({} units) at {:?} looks for the enemy's cities at {:?}", grp, n, g.map.xy(here), g.map.xy(to));
    g.tel_decision(p, "reserves", "look", "no_known_city", n, String::new);
    true
}

/// The plots of landmass `area` that `p` knows as the land of a team in `foes`, with a neighbour it has
/// not seen, no enemy in sight on them, and near enough a city of ours for the campaign.
fn edge(g: &Game, p: PlayerId, foes: &[TeamId], area: Option<AreaId>) -> Vec<PlotIdx> {
    let team = g.players[p].team;
    let ours: Vec<PlotIdx> = g.players[p].cities.iter().map(|&c| g.city_plot(c)).filter(|&q| g.map.plots[q].area == area).collect();
    g.map
        .plot_ids()
        .filter(|&q| {
            let plot = &g.map.plots[q];
            plot.area == area && plot.revealed[team] && !g.plot_is_impassable(q) && plot.revealed_owner[team].is_some_and(|o| foes.contains(&g.players[o].team))
        })
        .filter(|&q| {
            let (x, y) = g.map.xy(q);
            (0..DirectionType::NUM).filter_map(|d| g.plot_direction(x, y, DirectionType::from_usize(d))).any(|r| !g.map.plots[r].revealed[team])
        })
        .filter(|&q| ours.iter().any(|&o| dist(g, o, q) <= LOOK_PLOTS))
        .filter(|&q| !g.plot_is_visible(q, team) || !g.map.plots[q].units.iter().any(|&u| g.unit_is_enemy(u, Some(team), Some(q)) && !g.unit_is_invisible(u, team, false)))
        .collect()
}

/// A field stack in boats on its way to a city of ours ([`reinforce`], [`relieve_far`]) keeps to it,
/// until an enemy warship is in sight near it or the city is lost: then the nearest city of ours
/// (`naval::in_boats`). So does one that walks on water. True: its turn is over.
pub(crate) fn at_sea(g: &mut Game, v: &View, grp: GroupId, u: UnitId) -> bool {
    !v.barbarian && g.plot_is_water(g.unit_plot(u)) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND && !g.unit_is_cargo(u) && keep_on(g, v, grp, u)
}

/// [`at_sea`], for a stack on any plot of its way: an island it crosses too (`stranded::go_home`).
pub(crate) fn keep_on(g: &mut Game, v: &View, grp: GroupId, u: UnitId) -> bool {
    let Some(to) = goal(g, grp, MissionAIType::MISSIONAI_GUARD_CITY) else { return false };
    let here = g.unit_plot(u);
    if !g.map.plots[to].plot_city.is_some_and(|c| g.cities[c].owner == v.p) || crate::naval::enemy_warship_near(g, v.team, here, WARSHIP_PLOTS) {
        return false;
    }
    let flags = MOVE_BOATS | MOVE_IGNORE_DANGER;
    if g.group_find_path(grp, here, to, flags).is_none() {
        return false;
    }
    crate::trace!(g, v.p, "reserves: {:?} crossing at {:?} goes on to {:?}", grp, g.map.xy(here), g.map.xy(to));
    move_to(g, grp, to, flags);
    if alive(g, grp) {
        end_turn(g, grp, to, MissionAIType::MISSIONAI_GUARD_CITY);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{one_landmass_game_of, remove_guards, two_landmass_game};

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// `n` axemen of `p` in one army at (x, y).
    fn stack(g: &mut Game, p: PlayerId, n: usize, x: i32, y: i32) -> (GroupId, Vec<UnitId>) {
        let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(p, g.d.t::<UnitType>("UNIT_AXEMAN"), x, y, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let a = g.army_form(p, &units).unwrap();
        (g.armies[a].group.unwrap(), units)
    }

    fn war(g: &mut Game) {
        let (a, b) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(a, b, false);
        g.team_declare_war(a, b, false, None);
        g.players[US].turn_active = true;
    }

    fn planned(g: &Game) -> View {
        let mut v = View::new(g, US);
        crate::campaign::plan(g, &mut v);
        v
    }

    /// Our army on the western landmass, the war on the eastern one, where we hold a city: it crosses in
    /// boats to that city, not to the nearer one of ours behind it once at sea; without Sailing it stays.
    /// So does a stack led by, or made of, units that walk on water.
    #[test]
    fn an_army_crosses_to_our_city_on_the_landmass_of_the_war() {
        for (sailing, walkers) in [(true, 0), (false, 0), (true, 1), (true, 4)] {
            let mut g = two_landmass_game(5);
            let home = g.player_init_city(US, 9, 5, true, true);
            let bridgehead = g.player_init_city(US, 12, 3, true, true);
            g.player_init_city(THEM, 16, 7, true, true);
            let units: Vec<UnitId> = (0..4)
                .map(|i| g.player_init_unit(US, g.d.t::<UnitType>(if i < walkers { "UNIT_STYGIAN_GUARD" } else { "UNIT_AXEMAN" }), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None))
                .collect();
            let a = g.army_form(US, &units).unwrap();
            let grp = g.armies[a].group.unwrap();
            war(&mut g);
            g.team_set_has_tech(g.players[US].team, g.d.t::<TechType>("TECH_SAILING"), sailing, Some(US), false, false);
            let goal_plot = g.city_plot(bridgehead);
            let here = g.city_plot(home);
            let v = planned(&g);
            assert!(v.campaign.ops.is_empty() && v.campaign.wanted.as_ref().is_some_and(|w| w.landings == [goal_plot]), "no stack there yet");
            assert_eq!(reinforce(&mut g, &v, grp, here), sailing);
            if !sailing {
                assert_eq!(g.group_plot(grp), Some(here));
                continue;
            }
            assert_eq!(units.iter().filter(|&&u| g.unit_is_in_boats(u)).count(), 4 - walkers);
            let lead = g.group_get_head_unit(grp).unwrap();
            assert_eq!(g.unit_is_in_boats(lead), walkers == 0, "the walkers lead");
            assert_eq!(goal(&g, grp, MissionAIType::MISSIONAI_GUARD_CITY), Some(goal_plot));
            for _ in 0..6 {
                if !g.plot_is_water(g.unit_plot(lead)) {
                    break;
                }
                assert!(g.groups[grp].mission_queue.is_empty(), "one turn of the way at a time");
                for &u in &units {
                    g.units[u].moves = 0;
                }
                let v = View::new(&g, US);
                let head = g.group_get_head_unit(grp).unwrap();
                assert!(at_sea(&mut g, &v, grp, head));
            }
            assert!(g.map.xy(g.group_plot(grp).unwrap()).0 >= 11, "ashore on the far side");
            let v = planned(&g);
            assert!(v.campaign.op_of(grp).is_some(), "the campaign takes it over");
        }
    }

    /// At war with a civilization whose land we know and whose city we have not found: a stack of four
    /// goes to the edge of that land, one of three does not, and a second stack stays while the first looks.
    #[test]
    fn a_stack_looks_for_an_unseen_enemy_city() {
        let mut g = one_landmass_game_of(41, 2);
        g.player_init_city(US, 4, 5, true, true);
        let theirs = g.player_init_city(THEM, 15, 5, true, true);
        let (small, _) = stack(&mut g, US, 3, 6, 3);
        let (grp, units) = stack(&mut g, US, 4, 8, 5);
        // (One of them has moves left after the step: the stack's turn is ended for it, its goal kept.)
        g.units[units[0]].extra_moves = 2;
        let (second, _) = stack(&mut g, US, 4, 8, 7);
        war(&mut g);
        let team = g.players[US].team;
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            let x = g.map.xy(q).0;
            if x >= 12 && !g.plot_is_water(q) {
                g.map.plots[q].owner = Some(THEM);
                g.plot_set_revealed(q, team, x == 12, false, None, true);
                g.map.plots[q].revealed_owner[team] = (x == 12).then_some(THEM);
            }
        }
        assert!(!g.map.plots[g.city_plot(theirs)].revealed[team]);
        let v = planned(&g);
        assert_eq!(v.campaign.blind, [g.players[THEM].team]);
        let at = |g: &Game, grp: GroupId| g.group_plot(grp).unwrap();
        let h = at(&g, small);
        assert!(!look(&mut g, &v, small, h), "three are too few");
        let h = at(&g, grp);
        assert!(look(&mut g, &v, grp, h));
        assert!(g.map.xy(at(&g, grp)).0 > 8, "on its way");
        assert_eq!(goal(&g, grp, MissionAIType::MISSIONAI_EXPLORE).map(|q| g.map.xy(q).0), Some(12), "to the edge of their known land");
        let h = at(&g, second);
        assert!(!look(&mut g, &v, second, h), "one stack looks");
        // Once a city is known, the campaign has its target.
        g.plot_set_revealed(g.city_plot(theirs), team, true, false, None, false);
        let v = planned(&g);
        assert!(v.campaign.blind.is_empty() && !v.campaign.ops.is_empty());
    }

    /// A besieged city beyond the allocator's reach draws an idle stack that matches the besiegers with
    /// it, not one they outmatch.
    #[test]
    fn a_far_city_under_siege_draws_an_idle_stack() {
        for (n, goes) in [(4, true), (1, false)] {
            let mut g = one_landmass_game_of(41, 2);
            g.player_init_city(US, 3, 3, true, true);
            let far = g.player_init_city(US, 13, 5, true, true);
            g.player_init_city(THEM, 17, 8, true, true);
            remove_guards(&mut g);
            let (grp, _) = stack(&mut g, US, n, 3, 3);
            stack(&mut g, THEM, 3, 14, 5);
            war(&mut g);
            let here = g.group_plot(grp).unwrap();
            assert!(!g.city_besiegers(far).is_empty());
            let v = View::new(&g, US);
            assert_eq!(relieve_far(&mut g, &v, grp, here), goes, "{n} units");
            assert_eq!(g.group_plot(grp) != Some(here), goes);
        }
    }

    /// With two cities under siege, the stack in one of them does not leave it for the other. An enemy
    /// stack at both, and ours a match for either.
    #[test]
    fn a_stack_in_a_besieged_city_stays() {
        let mut g = one_landmass_game_of(41, 2);
        let near = g.player_init_city(US, 3, 3, true, true);
        let far = g.player_init_city(US, 13, 5, true, true);
        g.player_init_city(THEM, 17, 8, true, true);
        remove_guards(&mut g);
        let (grp, _) = stack(&mut g, US, 4, 3, 3);
        stack(&mut g, THEM, 2, 4, 3);
        stack(&mut g, THEM, 2, 14, 5);
        war(&mut g);
        let here = g.group_plot(grp).unwrap();
        assert!(!g.city_besiegers(near).is_empty() && !g.city_besiegers(far).is_empty());
        let v = View::new(&g, US);
        assert!(!relieve_far(&mut g, &v, grp, here));
        assert_eq!(g.group_plot(grp), Some(here));
    }
}
