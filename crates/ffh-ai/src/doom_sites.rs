//! The sites of the Armageddon events (docs/ARMAGEDDON_EVENTS.md, section 8): which way a
//! civilization wants an event to end ([`wish`]), and the stack that sees to it ([`act`], a link of
//! `military::army`'s chain). Given with the rules, not measured (docs/AI.md, "How AI changes are
//! checked": a rules change gets something reasonable).
//!
//! - **Which way.** The Elohim restore every seal and the Sheaim and the Infernals break every one, for the golden age.
//!   A follower of the Order restores every one, for its Prophesied Heroes (`Game::doom_stake`).
//!   A follower of the Octopus Overlords that can corrupt a seal breaks every one, for its Great Bard and
//!   the Raising of Carcosa.
//!   Whoever would win an averted Armageddon today (the Elohim, and the best score
//!   beside them) cleanses while it can still be averted. The demonic side defiles. Everyone else
//!   cleanses an event that would hurt it more than most, and defiles the others for the reward.
//! - **One stack an event**, the first free one within reach that arrives in time and whose battle
//!   forecast against what stands there says go (`military::go_for`). A stack of a campaign and an
//!   army that musters go only for the final event.
//! - **The Elohim** know the sites, and have a stack beside one before its event starts.
//! - **The seal squad** ([`squad`]): one stack each of those with a reward of their own for the seals (the
//!   Elohim, the Sheaim, the Infernals, and the followers of the Order) serves only them, by land and in boats.
//! - **War** over a site only for the final event, on a civilization whose unit is on it and wants
//!   it to end the other way ([`fight_for_the_final`]).

use ffh_core::defs::*;
use ffh_core::deck::doom::FINAL;
use ffh_core::deck::doom_cards as cards;
use ffh_core::deck::doom::DoomState;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::military::go_for;
use crate::units::{hold, move_to};
use crate::view::{defense_power, attack_power, known_threat, View};

/// How a civilization wants an event to end.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    Cleanse,
    Defile,
}

/// The farthest a stack goes for a site, in turns.
const REACH_TURNS: i32 = 12;
/// The farthest site a stack asks its way to, in tiles.
const REACH_TILES: i32 = 30;
/// How much of its value a city site gains for the Elohim near an event's site (percent), and how
/// near that is.
const SITE_BONUS_PCT: i32 = 15;
const SITE_BONUS_RANGE: i32 = 3;

/// The living civilizations with a city.
fn civs(g: &Game) -> impl Iterator<Item = PlayerId> + '_ {
    g.civ_player_ids().filter(|&q| g.players[q].alive && !g.players[q].cities.is_empty() && !g.player_is_crusade_host(q))
}

/// How much event `i` failing would hurt `p`, against the others' (no unit): its cities that the
/// event has named; for one that hurts everyone, its cities; for a civilization that the seal's
/// failure founds or strengthens, whether `p` is the nearest to the site.
fn harm(g: &Game, p: PlayerId, i: usize) -> i64 {
    let Some((c, _)) = g.doom_slot_card(i) else { return 0 };
    let slot = &g.doom.slots[i];
    let near = |q: PlotIdx, r: i32| {
        let (x, y) = g.map.xy(q);
        g.players[p].cities.iter().any(|&c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y) <= r)
    };
    match c.key {
        cards::SKY_FALLS | cards::SUNDERING | cards::VOLCANIC_SPRING => {
            let r = if c.key == cards::VOLCANIC_SPRING { 3 } else { 0 };
            slot.targets.iter().filter(|&&t| near(PlotIdx(t as u32), r)).count() as i64
        }
        cards::SCALED_KINGDOM | cards::BROOD | cards::SCORCHED_HOST => {
            let Some(site) = slot.site else { return 0 };
            let (x, y) = g.map.xy(site);
            let dist = |q: PlayerId| g.players[q].cities.iter().map(|&c| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y)).min().unwrap_or(i32::MAX);
            i64::from(civs(g).min_by_key(|&q| (dist(q), q)) == Some(p))
        }
        cards::SEA_RECEDES | cards::BLADE_RETURNS => 0,
        _ => g.players[p].cities.len() as i64,
    }
}

/// How `p` wants event `i` to end (module comment).
pub fn wish(g: &Game, p: PlayerId, i: usize) -> Wish {
    // (The golden age: the Elohim restore every seal, the Sheaim and the Infernals break every one. The
    // followers of the Order restore them all, for Prophesied Heroes.)
    match g.doom_stake(p) {
        Some(DoomState::Cleansed) => return Wish::Cleanse,
        Some(DoomState::Failed) => return Wish::Defile,
        _ => {}
    }
    if g.player_can_corrupt(p) {
        return Wish::Defile;
    }
    let sides = g.player_sides(p);
    if sides.demonic && !sides.mortal {
        return Wish::Defile;
    }
    if !g.doom_locked() && g.averted_winners().contains(&g.players[p].team) {
        return Wish::Cleanse;
    }
    let (mut all, mut n) = (0, 0);
    for q in civs(g) {
        all += harm(g, q, i);
        n += 1;
    }
    if harm(g, p, i) * n > all { Wish::Cleanse } else { Wish::Defile }
}

/// Is a stack of ours other than `grp` on its way to `q` or beside it, or at work on it? Beside it
/// counts only with `beside` (a stack that waits there; one that would not attack leaves the event to
/// others).
fn taken(g: &Game, p: PlayerId, grp: GroupId, q: PlotIdx, beside: bool) -> bool {
    let (x, y) = g.map.xy(q);
    let near = |at: PlotIdx| {
        let (ax, ay) = g.map.xy(at);
        g.plot_distance(x, y, ax, ay) <= 1
    };
    g.players[p].groups.iter().any(|&o| {
        if o == grp || !g.groups.contains(o) || !g.groups[o].units.iter().any(|&u| crate::campaign::fights(g, u)) {
            return false;
        }
        let going = !g.groups[o].mission_queue.is_empty() && g.group_last_mission_plot(o).is_some_and(near) || crate::military::walking_to(g, o).is_some_and(near);
        going || g.groups[o].units.iter().any(|&u| g.unit_doom_acting(u).is_some()) && g.group_plot(o) == Some(q) || beside && g.group_plot(o).is_some_and(near)
    })
}

/// Was a stack other than `grp` sent to `q` this turn, and is still on its way (a move cut to one turn
/// leaves no mission, `raid_wars::step`; one that stands beside `q` has fought for it)?
fn sent(g: &Game, v: &View, grp: GroupId, q: PlotIdx) -> bool {
    let (x, y) = g.map.xy(q);
    v.target_claims.iter().any(|&(at, o)| {
        at == q && o != grp && g.groups.contains(o) && g.group_plot(o).is_some_and(|p| {
            let (ox, oy) = g.map.xy(p);
            g.plot_distance(x, y, ox, oy) > 1
        })
    })
}

/// The combat units of other teams on `q` that `p` knows of: those it is at war with, and one it is
/// at peace with.
fn occupants(g: &Game, p: PlayerId, q: PlotIdx) -> (Vec<UnitId>, Option<UnitId>) {
    let team = g.players[p].team;
    let there = g.map.plots[q].units.iter().copied().filter(|&u| g.unit_get_team(u) != team && g.unit_can_fight(u) && known_threat(g, p, u));
    let (war, peace): (Vec<UnitId>, Vec<UnitId>) = there.partition(|&u| g.at_war(team, g.unit_get_team(u)));
    (war, peace.first().copied())
}

/// `u` starts to break or restore seal `i` where it stands, unless another of ours is at it already: it
/// would take over and start again (two stacks on a site did so by turns, and neither finished).
fn begin(g: &mut Game, i: usize, u: UnitId, defile: bool) -> bool {
    let team = g.unit_get_team(u);
    let at_it = g.doom.slots[i].acts.iter().any(|a| a.defile == defile && g.units.contains(a.unit) && g.unit_get_team(a.unit) == team);
    at_it || g.unit_doom_act(u, defile).is_ok()
}

/// Does stack `grp` have a unit of ours that can stand on a site for its turns?
fn holder(g: &Game, grp: GroupId) -> Option<UnitId> {
    g.groups[grp].units.iter().copied().filter(|&u| g.unit_can_hold_site(u)).max_by_key(|&u| (g.unit_rating(u), std::cmp::Reverse(u)))
}

/// Stack `grp`, led by `u`, sees to an event: at work on its site, on its way there, or against what
/// stands in the way. True when its turn went to it. `later`: the link after the campaign's and the
/// muster's, for a stack they left free; before them only the final event is asked for.
pub fn act(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, later: bool) -> bool {
    let p = v.p;
    let elohim = g.player_is_elohim(p);
    if !g.doom.slots.iter().any(|s| s.running()) && !elohim || holder(g, grp).is_none() {
        return false;
    }
    let here = g.unit_plot(u);
    let (x, y) = g.map.xy(here);
    let mut events: Vec<(bool, i32, usize)> = Vec::new();
    for (i, s) in g.doom.slots.iter().enumerate() {
        let Some(site) = s.site.filter(|_| s.card.is_some()) else { continue };
        let (sx, sy) = g.map.xy(site);
        let last = s.threshold == FINAL;
        // (The final event is asked for at the earlier link only, the others at the later one.)
        if (s.running() || later && elohim && starts_soon(g, i)) && last != later {
            events.push((!s.running(), g.plot_distance(x, y, sx, sy), i));
        }
    }
    events.sort();
    events.into_iter().filter(|&(_, d, _)| d <= REACH_TILES).any(|(waits, _, i)| if waits { wait_beside(g, v, grp, u, i) } else { see_to(g, v, grp, u, i) })
}

/// Does event `i` start within the turns a stack walks to it, as far as the counter's rise tells?
fn starts_soon(g: &Game, i: usize) -> bool {
    let s = &g.doom.slots[i];
    s.state == DoomState::Waiting && due_in(g, i) <= REACH_TURNS
}

/// The Elohim's stack goes next to the site of event `i` and waits there: whoever stands on the site
/// when the event starts is moved off it.
fn wait_beside(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, i: usize) -> bool {
    let Some(site) = g.doom.slots[i].site else { return false };
    if v.at_war() || taken(g, v.p, grp, site, true) {
        return false;
    }
    let here = g.unit_plot(u);
    let (sx, sy) = g.map.xy(site);
    let (x, y) = g.map.xy(here);
    if g.plot_distance(x, y, sx, sy) == 1 {
        hold(g, grp);
        return true;
    }
    let reach = v.flood.run(g, u, REACH_TURNS, false);
    let beside = reach.iter().filter(|r| {
        let (rx, ry) = g.map.xy(r.plot);
        g.plot_distance(rx, ry, sx, sy) == 1
    });
    let Some(q) = beside.min_by_key(|r| (r.turns, std::cmp::Reverse(g.plot_defense_modifier(r.plot, Some(v.team), true)), r.plot)).map(|r| r.plot) else { return false };
    crate::trace!(g, v.p, "stack {:?} goes to wait for {} at {:?}", grp, g.doom_slot_name(i), g.map.xy(q));
    move_to(g, grp, q, 0);
    true
}

/// Stack `grp` cleanses or defiles running event `i` ([`wish`]), or goes there for it.
fn see_to(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, i: usize) -> bool {
    let p = v.p;
    let Some(site) = g.doom.slots[i].site else { return false };
    let want = wish(g, p, i);
    let left = g.doom_turns_left(i).unwrap_or(0);
    // Cleansed by a kill: the unit, wherever we know it to be.
    if want == Wish::Cleanse && g.doom_slot_card(i).is_some_and(|(c, _)| c.kill) {
        let Some(&prey) = g.doom.slots[i].units.first() else { return false };
        let Some(q) = g.unit_plot_opt(prey) else { return false };
        let known = crate::view::sees_units(g, v.team, q) && known_threat(g, p, prey) && g.at_war(v.team, g.unit_get_team(prey));
        return known && !crate::raid_wars::off_limits(g, p, grp, q) && !taken(g, p, grp, q, false) && !sent(g, v, grp, q) && fight(g, v, grp, u, i, q, left);
    }
    let here = g.unit_plot(u);
    if here == site {
        let Some(best) = holder(g, grp).filter(|&b| g.unit_doom_act_refusal(b, want == Wish::Defile).is_none()) else { return false };
        if left < g.doom_act_turns(i) || !begin(g, i, best, want == Wish::Defile) {
            return false;
        }
        g.tel_decision(p, "doom_site", if want == Wish::Cleanse { "cleanse" } else { "defile" }, "stand", i as i64, String::new);
        return true;
    }
    let act = g.doom_act_turns(i);
    // (A raid enemy's land is closed: the stack stays free for its other jobs.)
    if left <= act || crate::raid_wars::off_limits(g, p, grp, site) || taken(g, p, grp, site, false) || sent(g, v, grp, site) {
        return false;
    }
    let (enemies, neutral) = occupants(g, p, site);
    if let Some(n) = neutral {
        return g.doom.slots[i].threshold == FINAL && fight_for_the_final(g, v, grp, u, i, n);
    }
    if !enemies.is_empty() {
        return fight(g, v, grp, u, i, site, left - act);
    }
    let Some(turns) = v.flood.arrival(g, u, REACH_TURNS.min(left - act), site) else { return false };
    if crate::raid_wars::closed(g, p, grp, site, 0) {
        return false;
    }
    v.target_claims.push((site, grp));
    crate::trace!(g, p, "stack {:?} goes to {:?} {}: {turns} turns", grp, want, g.doom_slot_name(i));
    g.tel_decision(p, "doom_site", if want == Wish::Cleanse { "cleanse" } else { "defile" }, "go", i as i64, String::new);
    move_to(g, grp, site, 0);
    // (There with its moves unspent: it starts at once.)
    if crate::units::alive(g, grp) && g.group_plot(grp) == Some(site) {
        if let Some(best) = holder(g, grp) {
            begin(g, i, best, want == Wish::Defile);
        }
    }
    true
}

/// Attack what stands on `q`, for event `i`, within `turns`.
fn fight(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, i: usize, q: PlotIdx, turns: i32) -> bool {
    if !go_for(g, v, grp, u, q, REACH_TURNS.min(turns), turns > 1) {
        return false;
    }
    g.tel_decision(v.p, "doom_site", "fight", "go", i as i64, String::new);
    true
}

// ----------------------------------------------------------------------------
// The seal squad
// ----------------------------------------------------------------------------

/// The saved mission of the squad's group (with the seal's site): no other AI order uses it.
const SQUAD_TAG: MissionAIType = MissionAIType::MISSIONAI_GUARD_TRADE_NET;
/// The fighters a squad sets out with, at least; below [`SQUAD_FULL`] it takes in the stacks it meets.
const SQUAD_MIN: usize = 4;
const SQUAD_FULL: usize = 6;
/// The turns before a seal is due that the squad means to be there: the counter jumps.
const LEAD_TURNS: i32 = 8;
/// The plots beside a site a way is asked to.
const PLOTS_ASKED: usize = 3;

/// Is `grp` a seal squad?
pub fn is_squad(g: &Game, grp: GroupId) -> bool {
    g.groups.contains(grp) && g.groups[grp].ai_mission_ai_type == Some(SQUAD_TAG)
}

fn fighters(g: &Game, grp: GroupId) -> usize {
    g.groups[grp].units.iter().filter(|&&u| g.unit_can_hold_site(u)).count()
}

/// Ends the squad's turn, its tag saved last (an order clears it).
pub(crate) fn keep_squad(g: &mut Game, grp: GroupId, site: PlotIdx) {
    if !crate::units::alive(g, grp) {
        return;
    }
    // (One turn of a move at a time, as `reserves::end_turn`.)
    if !g.groups[grp].mission_queue.is_empty() && !g.group_ready_to_move(grp, false) {
        g.group_clear_mission_queue(grp);
    }
    if g.group_ready_to_move(grp, true) {
        crate::units::skip(g, grp);
    }
    tag_squad(g, grp, site);
}

/// Saves with `grp` that it is the squad, bound for `site`.
pub(crate) fn tag_squad(g: &mut Game, grp: GroupId, site: PlotIdx) {
    if crate::units::alive(g, grp) {
        g.group_ai_set_mission_ai(grp, Some(SQUAD_TAG), Some(site), None);
    }
}

/// Group `grp`'s turn if it is the seal squad of a civilization with a stake in the seals (the Elohim,
/// the Sheaim, the Infernals, the followers of the Order: `Game::doom_stake`), or becomes it: one group that serves no
/// war. It goes to the next seal it knows and can reach, by land or in boats, waits beside it, clears
/// what guards it and restores or breaks it ([`wish`]), then goes on to the next. It is formed in a city of ours in no danger when
/// it is time to set out for a seal, and serves as any stack while it waits at home. True when its turn
/// is over.
pub(crate) fn squad(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    if v.barbarian || g.groups[grp].ai_group_attack || !g.doom.dealt {
        return false;
    }
    let Some(end) = g.doom_stake(p) else { return false };
    let defile = end == DoomState::Failed;
    let here = g.unit_plot(u);
    let member = is_squad(g, grp);
    if !member && (g.players[p].groups.iter().any(|&o| is_squad(g, o)) || !may_form(g, v, grp, here)) {
        return false;
    }
    let home = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
    if member && fighters(g, grp) < SQUAD_FULL || !member {
        crate::military::merge_here(g, v, grp, here);
    }
    // At home: under attack, or too few, or nothing to set out for, it is a stack like any other.
    let stands_down = home && (v.peril.iter().any(|&(q, _)| q == here) || fighters(g, grp) < SQUAD_MIN);
    let next = if stands_down || fighters(g, grp) == 0 { None } else { next_seal(g, v, grp, here, home) };
    let Some((i, goal, way)) = next else {
        if member {
            crate::trace!(g, p, "seal squad {:?} ({} fighters) at {:?} stands down{}", grp, fighters(g, grp), g.map.xy(here), if stands_down { " at home" } else { ": no seal to go to" });
            g.group_ai_set_mission_ai(grp, None, None, None);
        }
        return false;
    };
    let site = g.doom.slots[i].site.expect("a seal's site");
    let u = g.group_get_head_unit(grp).unwrap_or(u);
    if !member {
        crate::trace!(g, p, "seal squad {:?} ({} units) sets out from {:?} for {} at {:?}", grp, g.groups[grp].units.len(), g.map.xy(here), g.doom_slot_name(i), g.map.xy(site));
        g.tel_decision(p, "doom_site", "squad", "forms", g.groups[grp].units.len() as i64, String::new);
    }
    let turns = g.doom_turns_left(i).unwrap_or(0);
    if g.doom.slots[i].running() {
        if here == site && !g.plot_is_water(here) {
            if let Some(best) = holder(g, grp) {
                if begin(g, i, best, defile) {
                    g.tel_decision(p, "doom_site", "squad", if defile { "breaks" } else { "restores" }, i as i64, String::new);
                }
            }
            keep_squad(g, grp, site);
            return true;
        }
        let (gx, gy) = g.map.xy(goal);
        let (x, y) = g.map.xy(here);
        let fights = !occupants(g, p, goal).0.is_empty();
        if fights && g.plot_distance(x, y, gx, gy) <= 1 && !g.plot_is_water(here) {
            if go_for(g, v, grp, u, goal, 1, turns > 1) {
                g.tel_decision(p, "doom_site", "squad", "fights", i as i64, String::new);
            } else {
                crate::trace!(g, p, "seal squad {:?} ({} fighters) waits beside {}: {} guards too strong", grp, fighters(g, grp), g.doom_slot_name(i), occupants(g, p, goal).0.len());
                g.tel_decision(p, "doom_site", "squad", "guards_too_strong", i as i64, String::new);
                hold(g, grp);
            }
            keep_squad(g, grp, site);
            return true;
        }
    }
    match way {
        Some((to, flags)) if to != here => {
            crate::trace!(g, p, "seal squad {:?} at {:?} goes to {:?} for {}", grp, g.map.xy(here), g.map.xy(to), g.doom_slot_name(i));
            g.tel_decision(p, "doom_site", "squad", if flags & MOVE_BOATS != 0 { "boats" } else { "walks" }, i as i64, String::new);
            move_to(g, grp, to, flags);
            // (There with its moves unspent: it starts at once.)
            if crate::units::alive(g, grp) && g.group_plot(grp) == Some(site) {
                if let Some(best) = holder(g, grp) {
                    begin(g, i, best, defile);
                }
            }
        }
        _ => {
            let why = if g.doom.slots[i].running() { "site_held" } else { "not_yet" };
            crate::trace!(g, p, "seal squad {:?} waits beside {}: {why}", grp, g.doom_slot_name(i));
            g.tel_decision(p, "doom_site", "squad", why, i as i64, String::new);
            hold(g, grp);
        }
    }
    keep_squad(g, grp, site);
    true
}

/// May the stack `grp` in our city `here` become the squad: free, fresh, in no danger, and with those
/// beside it enough?
fn may_form(g: &Game, v: &View, grp: GroupId, here: PlotIdx) -> bool {
    let free = |o: GroupId| crate::campaign::army_group(g, o) && v.alloc.job_of(g, o).is_none() && g.groups[o].units.iter().all(|&u| !crate::units::spent_moves(g, u));
    if !g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == v.p && crate::military_alloc::besiegers(g, c).is_empty()) || !free(grp) || !v.peril.is_empty() {
        return false;
    }
    let mut there: Vec<GroupId> = g.map.plots[here].units.iter().filter(|&&u| g.units[u].owner == v.p).filter_map(|&u| g.units[u].group).collect();
    there.sort();
    there.dedup();
    there.into_iter().filter(|&o| free(o)).map(|o| fighters(g, o)).sum::<usize>() >= SQUAD_MIN
}

/// The seal the squad on `here` goes for, where it is heading there (the site, the plot beside it, or
/// what must be killed), and the way: the plot and the flags of the move (`None`: it is there). A seal
/// that is failing first, the one that breaks soonest of those it can still save; else the next one due.
/// A squad at home sets out for that only when it is time.
fn next_seal(g: &Game, v: &View, grp: GroupId, here: PlotIdx, home: bool) -> Option<(usize, PlotIdx, Option<(PlotIdx, i32)>)> {
    let mut seals: Vec<(bool, bool, i32, usize)> = Vec::new();
    // (The seal it is on its way to, before another as pressing: a way that closes for a turn does not
    // send it to and fro.)
    let going = if is_squad(g, grp) { g.group_ai_get_mission_ai_plot(grp) } else { None };
    for (i, s) in g.doom.slots.iter().enumerate() {
        if s.card.is_none() || s.site.is_none() || s.ended() || !g.doom_slot_known(v.p, i) {
            continue;
        }
        if s.running() {
            seals.push((false, s.site != going, g.doom_turns_left(i).unwrap_or(0), i));
        } else if s.threshold != FINAL {
            seals.push((true, s.site != going, due_in(g, i), i));
        }
    }
    seals.sort();
    for (waits, _, turns, i) in seals {
        let site = g.doom.slots[i].site?;
        // (Whoever breaks a seal does it at the site, also where it is restored by a kill.)
        let hunts = g.doom_stake(v.p) == Some(DoomState::Cleansed) && g.doom_slot_card(i).is_some_and(|(c, _)| c.kill);
        let goal = if !waits && hunts {
            let prey = g.doom.slots[i].units.first().copied().filter(|&u| known_threat(g, v.p, u) && g.at_war(v.team, g.unit_get_team(u)));
            let Some(q) = prey.and_then(|u| g.unit_plot_opt(u)) else { continue };
            q
        } else {
            site
        };
        // (A raid enemy's land is closed.)
        if crate::raid_wars::off_limits(g, v.p, grp, goal) {
            continue;
        }
        let (enemies, neutral) = occupants(g, v.p, goal);
        let beside = waits || !enemies.is_empty() || neutral.is_some();
        let Some((to, flags, walk)) = way(g, v, grp, here, goal, beside) else { continue };
        if to != here && crate::raid_wars::closed(g, v.p, grp, to, flags) {
            continue;
        }
        let in_time = if waits { !home || turns <= walk + LEAD_TURNS } else { walk + if goal == site { g.doom_act_turns(i) } else { 0 } <= turns };
        if in_time {
            return Some((i, goal, (to != here).then_some((to, flags))));
        }
    }
    None
}

/// About how many turns until seal `i` starts to fail, as far as the counter's rise tells.
fn due_in(g: &Game, i: usize) -> i32 {
    // (A third of the clock's turns, as `victory::turns_to_100_likely`.)
    (g.doom.slots[i].threshold - g.get_global_counter()).max(0) * g.doom_clock_turns() / 300
}

/// The way of `grp` from `here` to `goal`, or to the best plot `beside` it: the plot, the move's flags,
/// and its turns (0: there). By land, else in boats; once at sea it sails on past a warship in sight
/// (turned back each time one showed, it never arrived).
fn way(g: &Game, v: &View, grp: GroupId, here: PlotIdx, goal: PlotIdx, beside: bool) -> Option<(PlotIdx, i32, i32)> {
    let (gx, gy) = g.map.xy(goal);
    let (x, y) = g.map.xy(here);
    let far = |q: PlotIdx| {
        let (qx, qy) = g.map.xy(q);
        g.plot_distance(x, y, qx, qy)
    };
    let mut plots = vec![goal];
    if beside {
        if g.plot_distance(x, y, gx, gy) == 1 && !g.plot_is_water(here) {
            return Some((here, 0, 0));
        }
        plots = (0..DirectionType::NUM)
            .filter_map(|d| g.plot_direction(gx, gy, DirectionType::from_usize(d)))
            .filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].area == g.map.plots[goal].area && occupants(g, v.p, q).0.is_empty())
            .collect();
        plots.sort_by_key(|&q| (far(q), q));
        plots.truncate(PLOTS_ASKED);
    }
    if g.plot_is_water(here) {
        let flags = MOVE_BOATS | MOVE_IGNORE_DANGER;
        return plots.into_iter().find_map(|q| g.group_find_path(grp, here, q, flags).map(|path| (q, flags, path.turns)));
    }
    plots.into_iter().find_map(|q| if q == here { Some((q, 0, 0)) } else { crate::reserves::way(g, v, grp, here, q).map(|(turns, flags)| (q, flags, turns)) })
}

/// The final event decides the game: a civilization at peace with us that holds its site and wants it
/// to end the other way is attacked, if stack `grp` is the stronger by half; next to it, war is
/// declared.
fn fight_for_the_final(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, i: usize, theirs: UnitId) -> bool {
    let p = v.p;
    let (owner, team) = (g.units[theirs].owner, g.unit_get_team(theirs));
    if wish(g, owner, i) == wish(g, p, i) || !g.team_can_declare_war(v.team, team) || !crate::diplomacy::is_team_leader(g, p) {
        return false;
    }
    let q = g.unit_plot(theirs);
    let ours: i32 = g.groups[grp].units.iter().map(|&o| attack_power(g, o)).sum();
    let held: i32 = g.map.plots[q].units.iter().filter(|&&o| g.unit_get_team(o) == team).map(|&o| defense_power(g, o)).sum();
    if ours * 2 < held * 3 {
        return false;
    }
    let (qx, qy) = g.map.xy(q);
    let (x, y) = g.map.xy(g.unit_plot(u));
    if g.plot_distance(x, y, qx, qy) == 1 {
        crate::trace!(g, p, "war on team {:?} for the final event", team);
        g.tel_decision(p, "doom_site", "war", "final", i as i64, String::new);
        g.team_declare_war(v.team, team, true, Some(WarPlanType::WARPLAN_LIMITED));
        return go_for(g, v, grp, u, q, REACH_TURNS, false);
    }
    let Some(beside) = crate::military::staging_beside(g, v, grp, u, q, REACH_TURNS) else { return false };
    move_to(g, grp, beside, 0);
    true
}

/// City sites near an event's site are worth more to the Elohim, who know them (`ext::site_value`).
pub fn site_value(g: &Game, p: PlayerId, q: PlotIdx, value: i32) -> i32 {
    if value <= 0 || !g.player_is_elohim(p) {
        return value;
    }
    let (x, y) = g.map.xy(q);
    let near = g.doom.slots.iter().filter(|s| s.card.is_some() && !s.ended()).filter_map(|s| s.site).any(|s| {
        let (sx, sy) = g.map.xy(s);
        g.plot_distance(x, y, sx, sy) <= SITE_BONUS_RANGE
    });
    if near { value + value * SITE_BONUS_PCT / 100 } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game_with;

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// Two civilizations with a city each, the first `civ`; event `key` runs at (9, 5), its guards
    /// gone.
    fn game(civ: &str, key: &str) -> (Game, usize) {
        let mut g = one_landmass_game_with(23, &[civ, "CIVILIZATION_BANNOR"]);
        for i in 0..g.doom.slots.len() {
            g.doom.slots[i] = Default::default();
        }
        g.doom.slots.clear();
        g.player_init_city(US, 4, 5, true, true);
        g.player_init_city(THEM, 15, 5, true, true);
        let site = g.map.plot_xy(9, 5).unwrap();
        g.doom_put("DOOM_APOCALYPSE", 0, g.map.plot_xy(9, 8).unwrap());
        let i = g.doom_put(key, 0, site);
        g.doom_start(i);
        for u in g.doom.slots[i].guards.clone() {
            g.unit_kill(u, false, None);
        }
        (g, i)
    }

    fn stack(g: &mut Game, x: i32, y: i32) -> (GroupId, UnitId) {
        let u = g.player_init_unit(US, g.d.t::<UnitType>("UNIT_CHAMPION"), x, y, Some(UnitAIType::UNITAI_ATTACK), None);
        (g.units[u].group.unwrap(), u)
    }

    #[test]
    fn the_elohim_cleanse_and_the_demonic_side_defiles() {
        for (civ, want) in [("CIVILIZATION_ELOHIM", Wish::Cleanse), ("CIVILIZATION_SHEAIM", Wish::Defile)] {
            let (mut g, i) = game(civ, "DOOM_BLIGHT");
            assert_eq!(wish(&g, US, i), want);
            // (The Bannor are the best score beside the Elohim, or alone.)
            assert_eq!(wish(&g, THEM, i), Wish::Cleanse);
            let (grp, u) = stack(&mut g, 8, 5);
            let mut v = View::new(&g, US);
            assert!(act(&mut g, &mut v, grp, u, true));
            assert_eq!(g.unit_doom_acting(u).map(|(j, a)| (j, a.defile)), Some((i, want == Wish::Defile)));
            // One stack is enough.
            let (other, o) = stack(&mut g, 7, 5);
            assert!(!act(&mut g, &mut v, other, o, true));
        }
    }

    #[test]
    fn once_armageddon_cannot_be_averted_the_harm_decides() {
        let (mut g, i) = game("CIVILIZATION_LUCHUIRP", "DOOM_SKY_FALLS");
        let last = g.doom_final().unwrap();
        g.doom.slots[last].state = DoomState::Failed;
        assert!(g.doom_locked());
        let ours = g.city_plot(g.players[US].cities[0]).0 as i32;
        g.doom.slots[i].targets = vec![ours];
        assert_eq!((wish(&g, US, i), wish(&g, THEM, i)), (Wish::Cleanse, Wish::Defile));
    }

    #[test]
    fn the_elohim_restore_and_the_sheaim_break_whatever_harm_it_does() {
        for (civ, want) in [("CIVILIZATION_ELOHIM", Wish::Cleanse), ("CIVILIZATION_SHEAIM", Wish::Defile)] {
            let (mut g, i) = game(civ, "DOOM_SKY_FALLS");
            // It would strike them alone, or the others alone; averted or not.
            for whose in [US, THEM] {
                g.doom.slots[i].targets = vec![g.city_plot(g.players[whose].cities[0]).0 as i32];
                assert_eq!(wish(&g, US, i), want);
            }
            let last = g.doom_final().unwrap();
            g.doom.slots[last].state = DoomState::Failed;
            assert!(g.doom_locked());
            assert_eq!(wish(&g, US, i), want);
        }
    }

    #[test]
    fn a_follower_of_the_order_restores_every_seal_with_a_squad_of_its_own() {
        let (mut g, i) = game("CIVILIZATION_LUCHUIRP", "DOOM_BLIGHT");
        let last = g.doom_final().unwrap();
        g.doom.slots[last].state = DoomState::Failed;
        g.doom.slots[i].targets = vec![g.city_plot(g.players[THEM].cities[0]).0 as i32];
        g.players[US].state_religion_count = 1;
        g.player_set_last_state_religion(US, Some(g.d.t::<ReligionType>(ffh_core::deck::doom::PROPHECY_RELIGION)));
        assert_eq!(wish(&g, US, i), Wish::Cleanse);
        let (grp, u) = squad_at_home(&mut g);
        assert!(walks_to_work(&mut g, i, grp, u, false));
    }

    /// Four Champions of ours in our city, one group, fresh.
    fn squad_at_home(g: &mut Game) -> (GroupId, UnitId) {
        let units: Vec<UnitId> = (0..SQUAD_MIN).map(|_| stack(g, 4, 5).1).collect();
        let grp = g.units[units[0]].group.unwrap();
        for &u in &units[1..] {
            g.unit_join_group(u, Some(grp), false);
        }
        g.player_squad_sync(US);
        (grp, units[0])
    }

    #[test]
    fn the_seal_squad_walks_to_a_failing_seal_and_restores_or_breaks_it() {
        // (A Horseman's seal is broken at the site, wherever he is.)
        for (civ, key, defile) in [
            ("CIVILIZATION_ELOHIM", "DOOM_BLIGHT", false),
            ("CIVILIZATION_SHEAIM", "DOOM_BLIGHT", true),
            ("CIVILIZATION_INFERNAL", "DOOM_BLIGHT", true),
            ("CIVILIZATION_SHEAIM", "DOOM_FOUR_HORSEMEN", true),
        ] {
            let (mut g, i) = game(civ, key);
            for u in g.doom.slots[i].units.clone() {
                g.unit_set_xy(u, 20, 9, false);
            }
            let (grp, u) = squad_at_home(&mut g);
            assert!(walks_to_work(&mut g, i, grp, u, defile), "{civ} {key}: it came to the site and set to work");
        }
    }

    /// The squad's turns until a unit of it is at work on slot `i`'s seal, for 8 turns at most.
    fn walks_to_work(g: &mut Game, i: usize, grp: GroupId, u: UnitId, defile: bool) -> bool {
        for _ in 0..8 {
            let mut v = View::new(g, US);
            assert!(squad(g, &mut v, grp, u), "it serves the seal");
            assert!(is_squad(g, grp) && !crate::campaign::army_group(g, grp), "tagged, and in no war");
            // (The sweep at the turn's end keeps the tag.)
            crate::units::finalize(g, US);
            assert!(is_squad(g, grp));
            if let Some((j, a)) = g.groups[grp].units.iter().find_map(|&o| g.unit_doom_acting(o)) {
                assert_eq!((j, a.defile, g.group_plot(grp)), (i, defile, g.doom.slots[i].site));
                return true;
            }
            for o in g.groups[grp].units.clone() {
                g.units[o].moves = 0;
            }
            g.group_clear_mission_queue(grp);
            g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        }
        false
    }

    #[test]
    fn a_second_stack_on_the_site_does_not_start_the_work_again() {
        let (mut g, i) = game("CIVILIZATION_SHEAIM", "DOOM_BLIGHT");
        let ((a, u), (b, o)) = (stack(&mut g, 9, 5), stack(&mut g, 9, 5));
        let mut v = View::new(&g, US);
        assert!(act(&mut g, &mut v, a, u, true));
        g.doom.slots[i].acts[0].left = 1;
        assert!(act(&mut g, &mut v, b, o, true));
        assert_eq!(g.doom.slots[i].acts.iter().map(|a| (a.unit, a.left)).collect::<Vec<_>>(), [(u, 1)]);
    }

    #[test]
    fn a_breakers_squad_does_not_know_a_seal_before_it_fails() {
        for (civ, knows) in [("CIVILIZATION_ELOHIM", true), ("CIVILIZATION_SHEAIM", false)] {
            let (mut g, i) = game(civ, "DOOM_BLIGHT");
            g.doom.slots[i].state = DoomState::Waiting;
            g.global_counter = g.global_counter_limit * 29 / 100;
            let (grp, u) = squad_at_home(&mut g);
            let mut v = View::new(&g, US);
            assert_eq!(squad(&mut g, &mut v, grp, u), knows, "{civ}");
        }
    }

    #[test]
    fn no_squad_for_others_nor_for_too_few_nor_before_its_time() {
        let (mut g, _) = game("CIVILIZATION_LUCHUIRP", "DOOM_BLIGHT");
        let (grp, u) = squad_at_home(&mut g);
        let mut v = View::new(&g, US);
        assert!(!squad(&mut g, &mut v, grp, u), "those with a stake alone");
        let (mut g, _) = game("CIVILIZATION_ELOHIM", "DOOM_BLIGHT");
        let (grp, u) = stack(&mut g, 4, 5);
        let mut v = View::new(&g, US);
        assert!(!squad(&mut g, &mut v, grp, u), "one unit is no squad");
        let (mut g, i) = game("CIVILIZATION_ELOHIM", "DOOM_BLIGHT");
        g.doom.slots[i].state = DoomState::Waiting;
        g.global_counter = 0;
        let (grp, u) = squad_at_home(&mut g);
        let mut v = View::new(&g, US);
        assert!(!squad(&mut g, &mut v, grp, u) && !is_squad(&g, grp), "at home until it is time");
    }

    #[test]
    fn a_stack_fights_what_holds_the_site_and_kills_what_came_out_of_it() {
        let (mut g, i) = game("CIVILIZATION_ELOHIM", "DOOM_FOUR_HORSEMEN");
        let prey = g.doom.slots[i].units[0];
        g.units[prey].damage = 98;
        g.unit_set_xy(prey, 9, 5, false);
        let t = g.d.t::<UnitType>("UNIT_CHAMPION");
        let units: Vec<UnitId> = (0..12).map(|_| g.player_init_unit(US, t, 8, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[units[0]].group.unwrap();
        for &u in &units[1..] {
            g.unit_join_group(u, Some(grp), false);
        }
        g.player_squad_sync(US);
        let mut v = View::new(&g, US);
        let before = g.battle_report_next;
        assert!(act(&mut g, &mut v, grp, units[0], true));
        assert!(g.battle_report_next > before, "it attacked");
    }

    #[test]
    fn the_elohim_wait_beside_a_site_before_its_event() {
        let (mut g, i) = game("CIVILIZATION_ELOHIM", "DOOM_BLIGHT");
        g.doom.slots[i].state = DoomState::Waiting;
        g.global_counter = g.global_counter_limit * 29 / 100;
        let (grp, u) = stack(&mut g, 8, 5);
        let mut v = View::new(&g, US);
        assert!(act(&mut g, &mut v, grp, u, true));
        assert_eq!((g.units[u].x, g.units[u].y), (8, 5), "it holds");
        let site = g.map.plot_xy(9, 6).unwrap();
        assert!(site_value(&g, US, site, 1000) > 1000 && site_value(&g, THEM, site, 1000) == 1000);
    }

    /// The guards of a running event stay on its site: they threaten no city and no plot but their
    /// own. Once it is over they are raiders like any other.
    #[test]
    fn a_seals_guards_threaten_only_their_site() {
        use crate::production::{barbarians_near, local_threat};
        let mut g = one_landmass_game_with(23, &["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"]);
        for i in 0..g.doom.slots.len() {
            g.doom.slots[i] = Default::default();
        }
        g.doom.slots.clear();
        let city = g.player_init_city(US, 7, 5, true, true);
        g.player_init_city(THEM, 15, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        g.player_init_unit(US, g.d.t::<UnitType>("UNIT_WARRIOR"), 7, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let (site, beside) = (g.map.plot_xy(9, 5).unwrap(), g.map.plot_xy(9, 4).unwrap());
        g.doom_put("DOOM_APOCALYPSE", 0, g.map.plot_xy(9, 8).unwrap());
        let i = g.doom_put("DOOM_HELLFIRE", 0, site);
        g.doom_start(i);
        let guards = g.doom.slots[i].guards.clone();
        assert!(!guards.is_empty());
        let cp = g.city_plot(city);
        for running in [true, false] {
            if !running {
                g.doom.slots[i].state = DoomState::Cleansed;
            }
            assert!(guards.iter().all(|&u| g.doom_unit_guards(u) == running));
            let v = View::new(&g, US);
            assert!(guards.iter().all(|&u| crate::forecast::raider(&g, US, u) != running));
            assert_eq!(local_threat(&g, US, cp, 3) == 0, running);
            assert_eq!(barbarians_near(&g, US, cp, 3), !running);
            assert_eq!(v.peril.is_empty(), running);
            assert_eq!(v.danger_at(beside) == 0, running);
            assert!(v.danger_at(site) > 0);
        }
    }

    /// We and player 1 at raid war, his land at the site's plot.
    fn raid(g: &mut Game, i: usize) {
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(t0, t1, false);
        g.team_declare_raid(t0, t1, false);
        g.plot_set_owner(g.doom.slots[i].site.unwrap(), Some(THEM), false, false);
    }

    /// A site on a raid enemy's land is closed: the stack is left for its other jobs, not held, and so is
    /// the seal squad. One on open land draws one stack of two.
    #[test]
    fn a_site_on_a_raid_enemys_land_holds_no_stack() {
        let (mut g, i) = game("CIVILIZATION_ELOHIM", "DOOM_BLIGHT");
        raid(&mut g, i);
        let (grp, u) = stack(&mut g, 6, 5);
        let mut v = View::new(&g, US);
        assert!(!act(&mut g, &mut v, grp, u, true));
        assert!(g.groups[grp].mission_queue.is_empty() && g.groups[grp].activity_type == ActivityType::ACTIVITY_AWAKE && g.units[u].x == 6);
        let (squad_grp, head) = squad_at_home(&mut g);
        assert!(!squad(&mut g, &mut v, squad_grp, head));

        g.plot_set_owner(g.doom.slots[i].site.unwrap(), None, false, false);
        let (other, o) = stack(&mut g, 6, 5);
        let mut v = View::new(&g, US);
        assert!(act(&mut g, &mut v, grp, u, true));
        assert!(!act(&mut g, &mut v, other, o, true), "one stack is enough");
    }
}
