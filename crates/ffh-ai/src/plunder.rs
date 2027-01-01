//! Plunder: what a land army at war takes on its way, whoever leads it. A raid on a city's countryside
//! ([`near`], [`raid_walk`]; docs/RAIDS.md) is weighed by the gold the rules forecast for this player, against the turns the trip takes
//! and what the stack is worth. A leader or civilization that takes more (the Raiders trait, the Doviello)
//! goes further and for less because the forecast is larger, not because it is asked for by name.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::units::{alive, move_to, push};
use crate::view::{defense_power, View};

/// Whether a unit of `grp` may pillage plot `q` (the rules': an enemy's Trading Post) for a civilization we
/// are at war with.
fn pillage_target(g: &Game, v: &View, grp: GroupId, q: PlotIdx) -> bool {
    g.map.plots[q].owner.is_some_and(|o| v.civ_enemies.contains(&g.players[o].team)) && g.groups[grp].units.iter().any(|&u| g.unit_can_pillage(u, q))
}

/// A stack on an enemy's Trading Post pillages it, before its orders and after them, with the unit that has
/// the most moves left: taken out of the group and back in it after, so the rest keep their moves.
pub fn pillage_here(g: &mut Game, v: &View, grp: GroupId) {
    if !alive(g, grp) || v.barbarian {
        return;
    }
    let Some(q) = g.group_get_head_unit(grp).map(|u| g.unit_plot(u)) else { return };
    if !pillage_target(g, v, grp, q) {
        return;
    }
    let ready = |&u: &UnitId| g.unit_moves_left(u) > 0 && g.unit_can_pillage(u, q);
    let Some(u) = g.groups[grp].units.iter().copied().filter(ready).max_by_key(|&u| (g.unit_moves_left(u), std::cmp::Reverse(u))) else { return };
    let alone = g.groups[grp].units.len() == 1;
    if !alone {
        g.unit_join_group(u, None, true);
    }
    let Some(ng) = g.units.contains(u).then(|| g.units[u].group).flatten() else { return };
    crate::trace!(g, v.p, "plunder: stack {:?} pillages the post at {:?}", grp, g.map.xy(q));
    push(g, ng, MissionType::MISSION_PILLAGE, -1, -1, 0, false);
    if !alone && g.units.contains(u) && alive(g, grp) && g.units[u].group != Some(grp) {
        g.unit_join_group(u, Some(grp), false);
    }
}

/// How far a stack walks to an enemy's Trading Post, in turns. Ad hoc.
const POST_TURNS: i32 = 2;

/// The stack walks to the nearest enemy Trading Post within [`POST_TURNS`] on a plot whose danger is well
/// under its defense, and pillages it if it gets there this turn. True if it acted. (Not weighed by its
/// gold: what the pillage takes is the enemy's claim on the land around.)
fn post_walk(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let posts = &g.d.claim_improvements;
    if !v.civ_enemies.iter().any(|&t| g.player_ids().any(|p| g.players[p].team == t && posts.iter().any(|&i| g.players[p].improvement_count[i] > 0))) {
        return false;
    }
    let defense: i32 = g.groups[grp].units.iter().map(|&o| defense_power(g, o)).sum::<i32>().max(1);
    let reach = v.flood.run(g, u, POST_TURNS, false);
    let mut posts: Vec<(i32, PlotIdx)> =
        reach.iter().filter(|r| pillage_target(g, v, grp, r.plot) && v.danger_at(r.plot) * 3 < defense * 2).map(|r| (r.turns, r.plot)).collect();
    posts.sort();
    let Some(q) = posts.into_iter().map(|(_, q)| q).find(|&q| crate::naval::has_way(g, grp, q)) else { return false };
    crate::trace!(g, v.p, "plunder: stack {:?} goes to the post at {:?}", grp, g.map.xy(q));
    move_to(g, grp, q, 0);
    pillage_here(g, v, grp);
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        crate::units::skip(g, grp);
    }
    true
}

/// How far a stack no operation needs looks for a city to raid before its other jobs, in turns of walking
/// (what the search costs; what the raid must pay decides, [`NEAR_RATE`]).
const NEAR_TURNS: i32 = 6;
/// What such a raid must pay, a turn of the whole trip: this percent of the stack's production cost.
const NEAR_RATE: i32 = 5;

/// A stack no operation needs, at war, plunders what is near and worth it (docs/RAIDS.md, section 9): an
/// army on the countryside of a city it may raid takes the Raid order there (`raids::at_hold`); else it
/// walks to the raid that pays best for the whole trip ([`raid_spot`]) within [`NEAR_TURNS`], if that is
/// [`NEAR_RATE`] or more; else to an enemy's Trading Post ([`post_walk`]). True if the stack acted. (The Raiders trait and the Doviello's research are in the gold: no leader is asked for.)
pub fn near(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    if v.barbarian || v.civ_enemies.is_empty() || !crate::campaign::may_attack(g, v.team) {
        return false;
    }
    crate::campaign::plan(g, v);
    if v.campaign.op_of(grp).is_some() || !crate::raids::may_set_out(g, v, grp, u) {
        return false;
    }
    let least = asks(g, grp, NEAR_RATE);
    raid_walk(g, v, grp, u, NEAR_TURNS, least, &|g: &Game, v: &View, c: CityId| crate::raids::raidable(g, v, c)) || post_walk(g, v, grp, u)
}

/// The gold a turn, in hundredths, that `percent` of the production cost of group `grp` makes: what the
/// callers ask of a trip, so that a bigger or dearer stack is not sent for small change.
pub(crate) fn asks(g: &Game, grp: GroupId, percent: i32) -> i32 {
    g.groups[grp].units.iter().map(|&u| g.player_get_production_needed_unit(g.units[u].owner, g.units[u].unit_type).max(0)).sum::<i32>() * percent
}

/// The turns a raid on city `c` still pays before its countryside is stripped.
fn turns_left(g: &Game, c: CityId) -> i32 {
    (g.d.defines.raid_strip_turns - g.cities[c].raid_turns).max(1)
}

/// Whether plot `q` is next to a city of a civilization we are at war with.
fn near_enemy_city(g: &Game, v: &View, q: PlotIdx) -> bool {
    let (x, y) = g.map.xy(q);
    (0..DirectionType::NUM).any(|dir| g.plot_direction(x, y, DirectionType::from_usize(dir)).is_some_and(|n| g.map.plots[n].plot_city.is_some_and(|c| v.civ_enemies.contains(&g.players[g.cities[c].owner].team))))
}

/// Where the raid walk goes ([`raid_spot`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct RaidSpot {
    pub city: CityId,
    pub plot: PlotIdx,
    /// The army's forecast share a turn, gold and research.
    pub gold: i32,
    pub turns: i32,
}

impl RaidSpot {
    /// The gold of the whole raid, until the countryside is stripped.
    pub fn take(&self, g: &Game) -> i32 {
        self.gold * turns_left(g, self.city)
    }
}

/// The gold a turn, in hundredths, of a trip of `walk` turns to a raid on city `c` that takes `gold` a turn.
fn trip_rate(g: &Game, c: CityId, gold: i32, walk: i32) -> i32 {
    let left = turns_left(g, c);
    gold * left * 100 / (walk.max(0) + left)
}

/// The raid walk's choice for land army `a` (the group `grp`, led by `u`), changing nothing: the
/// countryside plot within `turns` turns of the city `city_ok` accepts whose raid pays
/// most a turn of the whole trip ([`trip_rate`]), `least` or more (not stripped; a plot where the danger is well under the stack's defense and that holds
/// no enemy unit it sees, two plots or more from the city where there is one; not a raid enemy's
/// land closed to the group; not one that ends an investment the stack holds), the city of the plot it stands on left out. In the land of a team we
/// are at war with, only a plot the rules find the group a way to. (The land of a team we do not yet
/// raid is closed until the declaration, `diplomacy.rs`: no way can be asked for there.) A raid war's
/// party away from our land whose target fails takes another only within a turn or so, and else goes home
/// (`raid_wars::party_turn`): each of two cities on either side of it failed from close by, and it walked
/// back and forth between them.
pub(crate) fn raid_spot(g: &Game, v: &mut View, grp: GroupId, u: UnitId, a: ArmyId, turns: i32, least: i32, city_ok: &dyn Fn(&Game, &View, CityId) -> bool) -> Option<RaidSpot> {
    let here = g.unit_plot(u);
    let defense: i32 = g.groups[grp].units.iter().map(|&o| defense_power(g, o)).sum::<i32>().max(1);
    let here_city = g.map.plots[here].working_city.filter(|&c| g.plot_in_countryside(here, c) && city_ok(g, v, c));
    let tag = raid_spot_tag(g, grp);
    let away = g.map.plots[here].owner != Some(v.p);
    // On its way home, its target given up.
    if away && crate::raid_wars::raid_land(g, v.team, here) && tag.is_some_and(|q| g.map.plots[q].owner == Some(v.p)) {
        return None;
    }
    let holds = crate::stranded::holds_investment(g, grp);
    let reach = v.flood.run(g, u, turns, false);
    let mut plots: Vec<(CityId, bool, i32, PlotIdx)> = Vec::new();
    for r in &reach {
        let q = r.plot;
        let Some(c) = g.map.plots[q].working_city else { continue };
        if q == here || Some(c) == here_city || !g.plot_in_countryside(q, c) || !city_ok(g, v, c) || matches!(g.city_raid_state(c), ffh_core::raid::RaidState::Stripped(_)) {
            continue;
        }
        if v.danger_at(q) * 3 >= defense * 2 || g.plot_is_visible_enemy_unit_for_unit(q, u) {
            continue;
        }
        // (A raid war's enemy's land is closed to all but the raiding party: raid_wars.rs.)
        if crate::raid_wars::off_limits(g, v.p, grp, q) {
            continue;
        }
        // (`units::move_to` would hold the stack where it is, and its turn would be lost.)
        if holds && !crate::stranded::may_leave_investment(g, grp, q) {
            continue;
        }
        plots.push((c, near_enemy_city(g, v, q), r.turns, q));
    }
    plots.sort_by_key(|&(c, near, turns, q)| (c, near, turns, q));
    let comes = |c: CityId, q: PlotIdx| !g.at_war(v.team, g.players[g.cities[c].owner].team) || crate::naval::has_way(g, grp, q);
    // The plot the stack set out for on an earlier turn, while it still passes: kept (the danger
    // map changes a little each turn, and a stack choosing again walked back and forth).
    if let Some(q) = tag {
        if let Some(&(c, _, t, _)) = plots.iter().find(|x| x.3 == q && comes(x.0, q)) {
            let gold = crate::raids::forecast_take(g, a, c);
            if gold >= 1 {
                return Some(RaidSpot { city: c, plot: q, gold, turns: t });
            }
        }
        // (A target that is stripped or not raidable any more did not fail: the next city is free.)
        let stands = g.map.plots[q].working_city.is_some_and(|c| city_ok(g, v, c) && !matches!(g.city_raid_state(c), ffh_core::raid::RaidState::Stripped(_)));
        if away && stands && crate::raid_wars::raid_land(g, v.team, q) {
            crate::trace!(g, v.p, "plunder: party {:?} at {:?} gives up its target at {:?} (danger {}, defense {})", grp, g.map.xy(here), g.map.xy(q), v.danger_at(q), defense);
            plots.retain(|&(_, _, t, _)| t <= 1);
        }
    }
    let mut best: Option<RaidSpot> = None;
    // For each city its first plot with a way: (the city, its take, plots still to ask; 0 when done).
    let mut asked: Option<(CityId, i32, i32)> = None;
    for &(c, _, t, q) in &plots {
        let (gold, left) = match asked {
            Some((last, gold, left)) if last == c => (gold, left),
            _ => (crate::raids::forecast_take(g, a, c), 4),
        };
        asked = Some((c, gold, 0));
        let rate = trip_rate(g, c, gold, t);
        if left == 0 || gold < 1 || rate < least || best.is_some_and(|b| (rate, -t, std::cmp::Reverse(c)) <= (trip_rate(g, b.city, b.gold, b.turns), -b.turns, std::cmp::Reverse(b.city))) {
            continue;
        }
        if comes(c, q) {
            best = Some(RaidSpot { city: c, plot: q, gold, turns: t });
        } else {
            asked = Some((c, gold, left - 1));
        }
    }
    best
}

/// The raid walk of [`near`] (and of a raid war's raiding party, `raid_wars::party_turn`): a land
/// army on the countryside of a city `city_ok` accepts takes the Raid order there
/// (`raids::at_hold`); else it walks to [`raid_spot`]'s plot, and takes the order on arrival. True
/// if the stack acted.
pub(crate) fn raid_walk(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, turns: i32, least: i32, city_ok: &dyn Fn(&Game, &View, CityId) -> bool) -> bool {
    let here = g.unit_plot(u);
    let Some(a) = crate::raids::stack_army(g, grp) else { return false };
    // On a raidable countryside already: the order here, if the stack may take it.
    let here_city = g.map.plots[here].working_city.filter(|&c| g.plot_in_countryside(here, c) && city_ok(g, v, c) && !matches!(g.city_raid_state(c), ffh_core::raid::RaidState::Stripped(_)));
    if here_city.is_some() && crate::raids::at_hold(g, v, grp, u) {
        return true;
    }
    let Some(spot) = raid_spot(g, v, grp, u, a, turns, least, city_ok) else { return false };
    raid_set_out(g, v, grp, u, spot);
    true
}

/// The mission AI that tags a stack walking to a raid (its plot in the group's mission AI plot:
/// saved with the game, so the next turn's walk keeps the destination). No other AI code uses it.
const RAID_TAG: MissionAIType = MissionAIType::MISSIONAI_GUARD_BONUS;

/// The plot group `grp` set out to raid from, if it is tagged.
pub(crate) fn raid_spot_tag(g: &Game, grp: GroupId) -> Option<PlotIdx> {
    let gr = &g.groups[grp];
    (gr.ai_mission_ai_type == Some(RAID_TAG)).then(|| g.map.plot_xy(gr.ai_mission_ai_x, gr.ai_mission_ai_y)).flatten()
}

/// The stack walks to `spot`, and takes the Raid order there if it arrives this turn.
pub(crate) fn raid_set_out(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, spot: RaidSpot) {
    crate::trace!(g, v.p, "plunder: stack {:?} at {:?} goes to raid {} from {:?} ({} turns, +{} gold a turn)", grp, g.map.xy(g.unit_plot(u)), g.d.text.name(&g.cities[spot.city].name), g.map.xy(spot.plot), spot.turns, spot.gold);
    // (The tag first: in a raid war beside another war it is what makes the stack a party, which the
    // enemy's closed land lets in, `raid_wars::parties`.)
    raid_tag(g, grp, spot.plot);
    move_to(g, grp, spot.plot, 0);
    raid_tag(g, grp, spot.plot);
    // There this turn: the order now (the guard's forecast needs it standing there).
    if alive(g, grp) && g.units.contains(u) && g.unit_plot(u) == spot.plot && crate::raids::at_hold(g, v, grp, u) {
        return;
    }
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        crate::units::skip(g, grp);
        // Every mission pushed clears the group's mission AI, the skip's too: a party with moves
        // left after its step lost its tag, the next army at home became the party, and the one
        // on its way went back to hunt (docs/AI_LOG.md, "The raiding party's tag").
        raid_tag(g, grp, spot.plot);
    }
}

/// Tags group `grp` as walking to raid from `plot` ([`RAID_TAG`]).
pub(crate) fn raid_tag(g: &mut Game, grp: GroupId, plot: PlotIdx) {
    if alive(g, grp) {
        let (x, y) = g.map.xy(plot);
        let gr = &mut g.groups[grp];
        gr.ai_mission_ai_type = Some(RAID_TAG);
        gr.ai_mission_ai_x = x;
        gr.ai_mission_ai_y = y;
    }
}
