//! Armies stranded overseas (docs/AI.md, "Armies stranded overseas"), and investing forces.
//!
//! - **Going home** ([`go_home`]): an army (not of recon units only; a lone city defender or caster
//!   overseas is one too, `units::garrison_unit`, `units::caster`) on a landmass without a city
//!   or settler of ours, with nothing to fight there, boards a ship of ours where it stands or
//!   beside it (a land unit steps onto water, docs/NAVAL.md, 3.2); else it goes home in boats when
//!   the way over water is in our range and no enemy warship we see is within 3 plots
//!   (`naval::walk_home_in_boats`, docs/NAVAL.md, section 8); else it walks to the port nearest
//!   our nearest city that it and our ships may enter (a coastal city of another team on a sea one
//!   of our ports is on: open borders or a vassal, no barbarian city), else to the nearest open coast of such
//!   a sea ([`open_coast`]), and waits there for a ship (the group's mission
//!   AI `MISSIONAI_PICKUP` on its plot: the request, as a settler waiting in port asks for one).
//!   The transport's side is `naval::pickup`; a port of ours builds one when none of
//!   ours can come (`production::decide`, `army_ship`; `naval::new_ship_for_army`).
//! - **Investment** ([`may_leave_investment`]): a force investing an enemy city stays while the
//!   city's siege counts (docs/SIEGES.md).

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::units::{alive, move_to, skip};
use crate::view::View;

/// Keep an investing force in place while the investment counts. Capturing the target city and
/// relieving an invested home city take priority.
pub fn may_leave_investment(g: &Game, grp: GroupId, to: PlotIdx) -> bool {
    let Some(head) = g.group_get_head_unit(grp) else { return true; };
    let p = g.units[head].owner;
    if g.map.plots[to].plot_city.is_some_and(|c| g.cities[c].owner == p && g.city_siege_counts(c)) { return true; }
    let units = &g.groups[grp].units;
    let here = g.unit_plot(head);
    let (x, y) = g.map.xy(here);
    for (c, _) in g.cities.iter() {
        if g.city_plot(c) == to || g.plot_distance(x, y, g.cities[c].x, g.cities[c].y) != 1 { continue; }
        if g.city_siege_counts(c) && !g.city_invested_after_move(c, units, to) { return false; }
    }
    true
}

/// Whether the investment of a city beside group `grp` ends when it goes away.
pub(crate) fn holds_investment(g: &Game, grp: GroupId) -> bool {
    let Some(here) = g.group_plot(grp) else { return false };
    let (x, y) = g.map.xy(here);
    g.cities.iter().any(|(c, city)| {
        g.plot_distance(x, y, city.x, city.y) == 1
            && g.city_siege_counts(c)
            && g.map.plot_ids().find(|&q| dist(g, q, g.city_plot(c)) > 1).is_some_and(|away| !g.city_invested_after_move(c, &g.groups[grp].units, away))
    })
}

/// The army the group's head belongs to (an AI army of a player that is no barbarian).
pub(crate) fn army_of(g: &Game, grp: GroupId) -> Option<ArmyId> {
    let head = g.group_get_head_unit(grp)?;
    let a = g.units[head].army.filter(|&a| g.armies.contains(a))?;
    if g.player_is_barbarian(g.armies[a].owner) {
        return None;
    }
    Some(a)
}

fn dist(g: &Game, a: PlotIdx, b: PlotIdx) -> i32 {
    let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
    g.plot_distance(ax, ay, bx, by)
}

/// Whether group `grp` is an army that may wait overseas for a ship: not of recon units only (an
/// explorer overseas is no army waiting to go home), on a landmass without a city or settler of
/// its owner.
pub(crate) fn may_wait_overseas(g: &Game, grp: GroupId) -> bool {
    let Some(a) = army_of(g, grp) else { return false };
    let Some(here) = g.group_plot(grp) else { return false };
    !g.army_is_recon_only(a) && !has_city_on(g, g.armies[a].owner, g.map.plots[here].area)
}

/// The rule for an army stranded overseas (module doc). True if its turn is over.
pub(crate) fn go_home(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let Some(a) = army_of(g, grp) else { return false };
    let p = v.p;
    let here = g.unit_plot(u);
    // (One that walks on water is at sea, not on a landmass without a city of ours.)
    if g.plot_is_water(here) {
        return false;
    }
    let area = g.map.plots[here].area;
    if g.army_is_recon_only(a) || has_city_on(g, p, area) || war_target_on(g, v, area) {
        return false;
    }
    // (On an island on its way to a city of ours: it goes on to that city, not to the nearest one.)
    if crate::reserves::keep_on(g, v, grp, u) {
        return true;
    }
    if board(g, grp, u, here, "idle") {
        return true;
    }
    if crate::naval::walk_home_in_boats(g, grp, here) {
        return true;
    }
    let (x, y) = g.map.xy(here);
    let Some(home) = g.players[p].cities.iter().copied().min_by_key(|&c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c)).map(|c| g.city_plot(c)) else { return false };
    // The seas our ports are on.
    let mut seas: Vec<AreaId> = Vec::new();
    for &c in &g.players[p].cities {
        if !crate::naval::is_coastal_city(g, c) {
            continue;
        }
        let (cx, cy) = (g.cities[c].x, g.cities[c].y);
        for d in 0..DirectionType::NUM {
            if let Some(w) = g.plot_direction(cx, cy, DirectionType::from_usize(d)).filter(|&w| g.plot_is_water(w)) {
                if let Some(ar) = g.map.plots[w].area.filter(|ar| !seas.contains(ar)) {
                    seas.push(ar);
                }
            }
        }
    }
    // (With no such port on the landmass, as where only barbarians live, there is nothing to look for.)
    let ports: Vec<PlotIdx> = g.cities.iter().map(|(c, _)| g.city_plot(c)).filter(|&q| g.map.plots[q].area == area && pickup_point(g, u, q, &seas)).collect();
    let reach = if ports.is_empty() { Vec::new() } else { v.flood.run(g, u, 10, false) };
    let mut ranked: Vec<(i32, i32, PlotIdx)> = reach.iter().filter(|r| ports.contains(&r.plot)).map(|r| (dist(g, r.plot, home), r.turns, r.plot)).collect();
    ranked.sort();
    // (The flood crosses unknown land the rules may refuse: a port without a way is none.)
    let port = ranked.into_iter().map(|(_, _, q)| q).find(|&q| crate::naval::has_way(g, grp, q));
    let Some(dest) = port.or_else(|| open_coast(g, v, grp, u, &seas)) else {
        crate::trace!(g, p, "army {:?} stranded overseas at {:?}: no port it may enter in reach", grp, g.map.xy(here));
        g.tel_decision(p, "stranded", "no_port", "", 1, String::new);
        return false;
    };
    if dest == here {
        let asked = g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_PICKUP) && g.group_ai_get_mission_ai_plot(grp) == Some(here);
        if !asked {
            crate::trace!(g, p, "army {:?} ({} units) waits for a ship at {:?}", grp, g.groups[grp].units.len(), g.map.xy(here));
            g.tel_decision(p, "stranded", "pickup_request", "overseas", 1, String::new);
        }
        // The request: the turn skipped as an army waiting for a ship on this plot.
        g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_PICKUP), Some(here), None);
        return true;
    }
    crate::trace!(g, p, "army {:?} ({} units) stranded overseas at {:?}: to the port at {:?}", grp, g.groups[grp].units.len(), g.map.xy(here), g.map.xy(dest));
    g.tel_decision(p, "stranded", "to_port", "overseas", 1, String::new);
    move_to(g, grp, dest, 0);
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
    true
}

/// Where an army with no port to wait in waits for a ship: the land plot it comes to soonest (within 10
/// turns; its own first) beside water of one of the seas our ports are on (`seas`), in our ships' range
/// and not closed to them, away from danger; a ship stops beside it and it steps aboard ([`board`]).
fn open_coast(g: &Game, v: &mut View, grp: GroupId, u: UnitId, seas: &[AreaId]) -> Option<PlotIdx> {
    if seas.is_empty() {
        return None;
    }
    let here = g.unit_plot(u);
    let team = v.team;
    let coast = |q: PlotIdx| {
        let (x, y) = g.map.xy(q);
        !g.plot_is_water(q)
            && g.map.plots[q].plot_city.is_none()
            && (0..DirectionType::NUM).filter_map(|d| g.plot_direction(x, y, DirectionType::from_usize(d))).any(|w| {
                g.map.plots[w].area.is_some_and(|ar| seas.contains(&ar)) && crate::naval::open_water(g, team, w)
            })
    };
    if coast(here) {
        return Some(here);
    }
    let mut goals: Vec<(i32, PlotIdx)> = v.flood.run(g, u, 10, false).iter().filter(|r| coast(r.plot)).map(|r| (r.turns, r.plot)).collect();
    goals.retain(|&(_, q)| v.danger_at(q) == 0);
    goals.sort();
    goals.into_iter().take(8).map(|(_, q)| q).find(|&q| crate::naval::has_way(g, grp, q))
}

/// A stack that landed to attack and cannot: aboard a ship of ours on its plot or beside it, else home in
/// boats (`naval::walk_home_in_boats`). True if its turn is over.
pub(crate) fn withdraw(g: &mut Game, grp: GroupId, u: UnitId, here: PlotIdx) -> bool {
    board(g, grp, u, here, "withdraw") || crate::naval::walk_home_in_boats(g, grp, here)
}

/// Does `p` have a city on `area`, or a settler there (which will found one)?
pub(crate) fn has_city_on(g: &Game, p: PlayerId, area: Option<AreaId>) -> bool {
    g.players[p].cities.iter().any(|&c| g.map.plots[g.city_plot(c)].area == area)
        || g.players[p].units.iter().any(|&o| g.d.units[g.units[o].unit_type].found && !g.unit_is_cargo(o) && g.map.plots[g.unit_plot(o)].area == area)
}

/// Is there something for us to fight on `area`: a city of a team at war with us (barbarians
/// included; not in a raid war, which takes no city), or our amphibious assault's target?
pub(crate) fn war_target_on(g: &Game, v: &View, area: Option<AreaId>) -> bool {
    if v.amphibious.as_ref().is_some_and(|amph| g.map.plots[amph.plot].area == area) {
        return true;
    }
    g.cities.iter().any(|(c, city)| {
        let t = g.players[city.owner].team;
        t != v.team && g.team_at_full_war(v.team, t) && g.map.plots[g.city_plot(c)].area == area
    })
}

/// An army of `v.p` stands on land plot `q` (no city), on a landmass without a city or settler of
/// ours, with nothing to fight there: a ship next to it should take it home.
pub(crate) fn stranded_at(g: &Game, v: &View, q: PlotIdx) -> bool {
    if g.plot_is_water(q) || g.map.plots[q].plot_city.is_some() {
        return false;
    }
    let p = v.p;
    // (Not recon units only: an explorer overseas is no army waiting to go home.)
    let army = g.map.plots[q].units.iter().any(|&o| g.units[o].owner == p && !g.unit_is_cargo(o) && g.units[o].army.is_some_and(|a| g.armies.contains(a) && !g.army_is_recon_only(a)));
    if !army {
        return false;
    }
    let area = g.map.plots[q].area;
    !has_city_on(g, p, area) && !war_target_on(g, v, area)
}

/// Board a transport of ours (`naval::takes_army`): one on the group's own plot (a city) takes every unit it has room
/// for (as an army boards in port, `naval::board`); else the stack steps onto one on a water plot
/// next to it (in our range: units the ship has no room for are left in boats there, and go home
/// in boats, `naval::in_boats`). True if it did.
fn board(g: &mut Game, grp: GroupId, u: UnitId, here: PlotIdx, why: &'static str) -> bool {
    let p = g.units[u].owner;
    if let Some(t) = g.map.plots[here].units.iter().copied().find(|&t| crate::naval::takes_army(g, p, t) && g.unit_can_load_unit(u, t, here)) {
        crate::trace!(g, p, "army {:?} ({} units) boards a ship at {:?} ({})", grp, g.groups[grp].units.len(), g.map.xy(here), why);
        g.tel_decision(p, "stranded", "pickup_board", why, 1, String::new);
        for o in g.groups[grp].units.clone() {
            if g.units.contains(o) && g.unit_can_load_unit(o, t, here) {
                g.unit_load_unit(o, t);
            }
        }
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return true;
    }
    let (x, y) = g.map.xy(here);
    let next = (0..DirectionType::NUM)
        .filter_map(|d| g.plot_direction(x, y, DirectionType::from_usize(d)))
        .find(|&q| g.plot_is_water(q) && g.map.plots[q].units.iter().any(|&t| crate::naval::takes_army(g, p, t)) && g.unit_can_move_into(u, q, false, false, false));
    let Some(q) = next else { return false };
    crate::trace!(g, p, "army {:?} ({} units) boards a ship at {:?} from {:?} ({})", grp, g.groups[grp].units.len(), g.map.xy(q), g.map.xy(here), why);
    g.tel_decision(p, "stranded", "pickup_board", why, 1, String::new);
    // (Onto the ship's plot at sea: `MOVE_BOATS` lets the AI's path finder take it there.)
    move_to(g, grp, q, MOVE_IGNORE_DANGER | MOVE_BOATS);
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
    true
}

/// Where an army of ours on that landmass can board a ship: a coastal city of another team, on one
/// of the seas our ports are on (`seas`), that the army may enter and so may our ships: the rules let
/// a ship into a friendly city only (`plot_is_friendly_city`: open borders or a vassal), while a land
/// unit at peace with the barbarians walks into their cities.
/// (Without one it waits on an open coast, [`open_coast`].)
fn pickup_point(g: &Game, u: UnitId, q: PlotIdx, seas: &[AreaId]) -> bool {
    let Some(c) = g.map.plots[q].plot_city.filter(|&c| g.cities.contains(c)) else { return false };
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    g.players[g.cities[c].owner].team != g.unit_get_team(u)
        && g.plot_is_friendly_city(q, u, true)
        && (0..DirectionType::NUM).any(|d| g.plot_direction(cx, cy, DirectionType::from_usize(d)).is_some_and(|w| g.plot_is_water(w) && g.map.plots[w].area.is_some_and(|ar| seas.contains(&ar))))
        && (q == g.unit_plot(u) || g.unit_can_move_into(u, q, false, false, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stack on an island on its way to a city of ours goes on to that city, and one without such a goal to
    /// the nearest, which it then keeps.
    #[test]
    fn an_army_on_an_island_keeps_its_goal() {
        let us = PlayerId(0);
        for sent in [true, false] {
            let mut g = crate::testkit::island_in_the_strait(5);
            let near = g.player_init_city(us, 8, 5, true, true);
            let far = g.player_init_city(us, 13, 5, true, true);
            let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 10, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.army_form(us, &[u]).unwrap();
            let grp = g.units[u].group.unwrap();
            if sent {
                g.group_ai_set_mission_ai(grp, Some(MissionAIType::MISSIONAI_GUARD_CITY), Some(g.city_plot(far)), None);
            }
            let to = g.city_plot(if sent { far } else { near });
            for x in if sent { [11, 12] } else { [9, 8] } {
                let mut v = View::new(&g, us);
                g.units[u].moves = 0;
                g.group_clear_mission_queue(grp);
                // (As `units::play` asks: the goal first.)
                assert!(crate::reserves::at_sea(&mut g, &v, grp, u) || go_home(&mut g, &mut v, grp, u), "sent: {sent}");
                assert_eq!(g.map.xy(g.unit_plot(u)).0, x, "sent: {sent}");
                assert!(g.unit_plot(u) == to || g.group_ai_get_mission_ai_plot(grp) == Some(to), "sent: {sent}");
            }
        }
    }

    /// A stranded army goes to a port it has a way to, not to the one nearest home behind mountains it
    /// has not seen.
    #[test]
    fn a_stranded_army_goes_to_a_port_it_has_a_way_to() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        for wall in [false, true] {
            let mut g = crate::testkit::two_landmass_game(5);
            let (a, b) = (g.players[us].team, g.players[them].team);
            g.player_init_city(us, 9, 3, true, true);
            for (x, y) in [(11, 3), (17, 8)] {
                g.player_init_city(them, x, y, true, true);
            }
            g.teams[a].open_borders[b] = true;
            g.teams[b].open_borders[a] = true;
            g.players[us].turn_active = true;
            // (A barbarian ship off the coast: no way home in boats.)
            let wild = g.barbarian_player();
            g.player_init_unit(wild, g.d.t::<UnitType>("UNIT_GALLEY"), 14, 2, None, None);
            let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 14, 3, Some(UnitAIType::UNITAI_ATTACK), None);
            if wall {
                crate::testkit::hidden_peaks(&mut g, us, 12);
            }
            g.army_form(us, &[u]).unwrap();
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, us);
            assert!(go_home(&mut g, &mut v, grp, u), "mountains: {wall}");
            let to = if wall { (17, 8) } else { (11, 3) };
            assert!(g.groups[grp].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_MOVE_TO && (m.data1, m.data2) == to), "mountains: {wall}");
        }
    }
}
