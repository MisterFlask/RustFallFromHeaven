//! Plunder: what a land army at war takes on its way, whoever leads it. A raid on a city's countryside
//! ([`near`], [`raid_walk`]; docs/RAIDS.md) and an improvement pillaged ([`before_army`], [`after_army`],
//! [`near`]) are weighed by the gold the rules forecast for this player, against the turns the trip takes
//! and what the stack is worth. A leader or civilization that takes more (the Raiders trait, the Doviello)
//! goes further and for less because the forecast is larger, not because it is asked for by name.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::units::{alive, move_to, push};
use crate::view::{defense_power, View};

/// Can the units of `grp` pillage plot `q` for gold: an improvement (not a permanent one, not a
/// city, not fields: those are raided through their city, docs/RAIDS.md, section 7) that the
/// rules let one of them pillage (`unit_can_pillage`), on land owned by a civilization we are at
/// war with -- but not the land of the city our war operation is taking (within two plots of
/// it), which is ours to work once it falls.
pub(crate) fn pillage_target(g: &Game, v: &View, grp: GroupId, q: PlotIdx) -> bool {
    let pl = &g.map.plots[q];
    let Some(imp) = pl.improvement_type else { return false };
    if g.d.improvements[imp].permanent || pl.plot_city.is_some() || g.plot_is_fields(q) {
        return false;
    }
    if !g.groups[grp].units.iter().any(|&o| g.unit_can_pillage(o, q)) {
        return false;
    }
    if !pl.owner.is_some_and(|o| v.civ_enemies.contains(&g.players[o].team)) {
        return false;
    }
    let (x, y) = g.map.xy(q);
    !v.campaign.ops.iter().any(|op| op.civ && {
        let (tx, ty) = g.map.xy(op.plot);
        g.plot_distance(x, y, tx, ty) <= 2
    })
}

/// The gold group `grp` would get for the improvement on plot `q`: the mean of the rules' roll
/// (`py_do_pillage_gold`), with its owner's modifier.
fn pillage_gold(g: &Game, grp: GroupId, q: PlotIdx) -> i32 {
    let Some(u) = g.group_get_head_unit(grp) else { return 0 };
    let base = g.map.plots[q].improvement_type.map_or(0, |i| (g.d.improvements[i].pillage_gold - 1).max(0));
    base * (100 + g.players[g.units[u].owner].pillaging_gold) / 100
}

/// The unit of `grp` that pillages its plot: one that can, with the most moves left.
fn pillager(g: &Game, grp: GroupId) -> Option<UnitId> {
    let units = &g.groups[grp].units;
    let q = g.unit_plot(*units.first()?);
    units.iter().copied().filter(|&u| g.unit_moves_left(u) > 0 && g.unit_can_pillage(u, q)).max_by_key(|&u| (g.unit_moves_left(u), std::cmp::Reverse(u)))
}

/// One unit of the group pillages the plot (taken out of the group, as a human selects a single
/// unit, and back in it after), so the rest of the stack keeps its moves. True if it pillaged.
fn pillage_with(g: &mut Game, grp: GroupId, u: UnitId) -> bool {
    let p = g.units[u].owner;
    let q = g.unit_plot(u);
    let imp = g.map.plots[q].improvement_type;
    let gold = g.players[p].gold;
    let alone = g.groups[grp].units.len() == 1;
    if !alone {
        g.unit_join_group(u, None, true);
    }
    let Some(ng) = g.units.contains(u).then(|| g.units[u].group).flatten() else { return false };
    push(g, ng, MissionType::MISSION_PILLAGE, -1, -1, 0, false);
    let done = g.map.plots[q].improvement_type != imp;
    if !alone && g.units.contains(u) && alive(g, grp) && g.units[u].group != Some(grp) {
        g.unit_join_group(u, Some(grp), false);
    }
    if done {
        crate::trace!(g, p, "plunder: pillaged {} at {:?} (+{} gold)", imp.map_or("?", |i| g.d.improvements[i].base.type_.as_str()), g.map.xy(q), g.players[p].gold - gold);
    }
    done
}

/// Before a stack's orders: on an enemy improvement, pillage it when that costs the
/// stack no march -- it belongs to no operation (and no city of ours is in peril), or every unit
/// has a move to spare.
pub fn before_army(g: &mut Game, v: &mut View, grp: GroupId) {
    if v.barbarian || v.civ_enemies.is_empty() {
        return;
    }
    crate::campaign::plan(g, v);
    let Some(head) = g.group_get_head_unit(grp) else { return };
    if !pillage_target(g, v, grp, g.unit_plot(head)) {
        return;
    }
    // (A stack that may have to march home to a city in peril keeps its moves too.)
    let free = v.campaign.op_of(grp).is_none() && v.peril.is_empty();
    let spare = g.groups[grp].units.iter().all(|&u| g.unit_moves_left(u) > g.d.defines.move_denominator);
    if !free && !spare {
        return;
    }
    if let Some(u) = pillager(g, grp) {
        pillage_with(g, grp, u);
    }
}

/// After a stack's orders: a stack that stays on an enemy improvement this turn (it
/// holds, or arrived with moves left) pillages it with a unit that still has moves.
pub fn after_army(g: &mut Game, v: &View, grp: GroupId) {
    if !alive(g, grp) || v.barbarian || v.civ_enemies.is_empty() {
        return;
    }
    let Some(head) = g.group_get_head_unit(grp) else { return };
    if !pillage_target(g, v, grp, g.unit_plot(head)) {
        return;
    }
    if let Some(u) = pillager(g, grp) {
        pillage_with(g, grp, u);
    }
}

/// How far a stack no operation needs looks for a city to raid before its other jobs, in turns of walking
/// (what the search costs; what the raid must pay decides, [`NEAR_RATE`]).
const NEAR_TURNS: i32 = 6;
/// What such a raid must pay, a turn of the whole trip: this percent of the stack's production cost.
const NEAR_RATE: i32 = 5;

/// A stack no operation needs, at war, plunders what is near and worth it (docs/RAIDS.md, section 9): an
/// army on the countryside of a city it may raid takes the Raid order there (`raids::at_hold`); else it
/// walks to the raid that pays best for the whole trip ([`raid_spot`]) within [`NEAR_TURNS`], if that is
/// [`NEAR_RATE`] or more; else to an improvement the rules let it pillage, by the same measure. True if the
/// stack acted. (The Raiders trait and the Doviello's research are in the gold: no leader is asked for.)
pub fn near(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    if v.barbarian || v.civ_enemies.is_empty() || !crate::campaign::may_attack(g, v.team) {
        return false;
    }
    crate::campaign::plan(g, v);
    if v.campaign.op_of(grp).is_some() || !crate::raids::may_set_out(g, v, grp, u) {
        return false;
    }
    let least = asks(g, grp, NEAR_RATE);
    if raid_walk(g, v, grp, u, NEAR_TURNS, least, &|g: &Game, v: &View, c: CityId| crate::raids::raidable(g, v, c)) {
        return true;
    }
    let here = g.unit_plot(u);
    let defense: i32 = g.groups[grp].units.iter().map(|&o| defense_power(g, o)).sum::<i32>().max(1);
    pillage_walk(g, v, grp, u, here, defense, least)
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
/// land closed to the group), the city of the plot it stands on left out. In the land of a team we
/// are at war with, only a plot the rules find the group a way to. (The land of a team we do not yet
/// raid is closed until the declaration, `diplomacy.rs`: no way can be asked for there.)
pub(crate) fn raid_spot(g: &Game, v: &mut View, grp: GroupId, u: UnitId, a: ArmyId, turns: i32, least: i32, city_ok: &dyn Fn(&Game, &View, CityId) -> bool) -> Option<RaidSpot> {
    let here = g.unit_plot(u);
    let defense: i32 = g.groups[grp].units.iter().map(|&o| defense_power(g, o)).sum::<i32>().max(1);
    let here_city = g.map.plots[here].working_city.filter(|&c| g.plot_in_countryside(here, c) && city_ok(g, v, c));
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
        plots.push((c, near_enemy_city(g, v, q), r.turns, q));
    }
    plots.sort_by_key(|&(c, near, turns, q)| (c, near, turns, q));
    let comes = |c: CityId, q: PlotIdx| !g.at_war(v.team, g.players[g.cities[c].owner].team) || crate::naval::has_way(g, grp, q);
    // The plot the stack set out for on an earlier turn, while it still passes: kept (the danger
    // map changes a little each turn, and a stack choosing again walked back and forth).
    if let Some(q) = raid_spot_tag(g, grp) {
        if let Some(&(c, _, t, _)) = plots.iter().find(|x| x.3 == q && comes(x.0, q)) {
            let gold = crate::raids::forecast_take(g, a, c);
            if gold >= 1 {
                return Some(RaidSpot { city: c, plot: q, gold, turns: t });
            }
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
    after_army(g, v, grp);
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        crate::units::skip(g, grp);
        // Every mission pushed clears the group's mission AI, the skip's too: a party with moves
        // left after its step lost its tag, the next army at home became the party, and the one
        // on its way went back to hunt (docs/AI_LOG.md, "The raiding party's tag").
        raid_tag(g, grp, spot.plot);
    }
}

/// Tags group `grp` as walking to raid from `plot` ([`RAID_TAG`]).
fn raid_tag(g: &mut Game, grp: GroupId, plot: PlotIdx) {
    if alive(g, grp) {
        let (x, y) = g.map.xy(plot);
        let gr = &mut g.groups[grp];
        gr.ai_mission_ai_type = Some(RAID_TAG);
        gr.ai_mission_ai_x = x;
        gr.ai_mission_ai_y = y;
    }
}

/// The pillage walk of [`near`]: the enemy improvement within two turns whose gold is most a turn of the
/// trip, `least` hundredths or more, that the
/// rules let it pillage (no fields), on a plot whose danger is well under the stack's defense,
/// no enemy city next door, that it has a way to. True if the stack acted.
fn pillage_walk(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, here: PlotIdx, defense: i32, least: i32) -> bool {
    let near_city = near_enemy_city;
    if !g.groups[grp].units.iter().any(|&o| g.d.units[g.units[o].unit_type].pillage) {
        return false;
    }
    let reach = v.flood.run(g, u, 2, false);
    let mut worth: Vec<(i32, std::cmp::Reverse<PlotIdx>)> = reach
        .iter()
        .filter(|r| r.plot != here && pillage_target(g, v, grp, r.plot) && v.danger_at(r.plot) * 3 < defense * 2 && !near_city(g, v, r.plot))
        .map(|r| (pillage_gold(g, grp, r.plot) * 100 / (r.turns.max(0) + 1), std::cmp::Reverse(r.plot)))
        .filter(|w| w.0 >= least.max(1))
        .collect();
    worth.sort_by_key(|&w| std::cmp::Reverse(w));
    let Some(q) = worth.into_iter().map(|(_, std::cmp::Reverse(q))| q).find(|&q| crate::naval::has_way(g, grp, q)) else { return false };
    crate::trace!(g, v.p, "plunder: stack {:?} pillages toward {:?}", grp, g.map.xy(q));
    move_to(g, grp, q, 0);
    after_army(g, v, grp);
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        crate::units::skip(g, grp);
    }
    true
}
