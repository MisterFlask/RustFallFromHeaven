//! Raid wars (docs/RAIDS.md, section 13; docs/AI.md, "Raid wars"): a war with a flag in which no
//! city is attacked, entered or besieged, and at most `RAID_WAR_SQUADS` squads of each
//! side stand on the other's land at a turn's end (more makes it a war).
//!
//! What the AI does with one:
//! - **Nothing forbidden is ordered.** A raid enemy's cities are no campaign target, no hunt
//!   target, no opportune capture; its land holds no hunt target (`military::find_targets`).
//! - **No stack crosses the cap by accident.** The land of a team we are in a raid war with is
//!   closed to every group of ours that stands in squads but the raiding party ([`party`]): a move there is not made ([`off_limits`], read by `units::move_to` and the adjacent attacks),
//!   and a group found there at the start of its turn walks home ([`leave`]).
//! - **The raiding party** is the raider's one army allowed over the border (the raider's rule,
//!   `diplomacy::declare_raid`): it walks to an enemy city's countryside and raids it
//!   (`plunder::raid_walk`), and walks home when there is nothing it may raid.

use ffh_core::game::Game;
use ffh_core::army::ArmyDomain;
use ffh_core::ids::*;
use ffh_core::raid_war::RaidSide;

use crate::units::{alive, move_to_unchecked};
use crate::view::View;

/// Whether plot `q` is the land of a team in a raid war with team `team`.
pub(crate) fn raid_land(g: &Game, team: TeamId, q: PlotIdx) -> bool {
    g.map.plots[q].owner.is_some_and(|o| g.team_in_raid_war(team, g.players[o].team))
}

/// Whether group `grp` holds a unit the cap counts: one that stands in squads.
fn counts(g: &Game, grp: GroupId) -> bool {
    g.groups[grp].units.iter().any(|&u| g.units.contains(u) && g.unit_in_squads(u) && !g.unit_is_caravan(u))
}

/// The squads land army `a` forms where it stands. A commissioned army has no squads of its own
/// between battles: the rules count it as its units' places over a squad's, rounded up
/// (docs/MUSTER.md, section 7).
fn army_squads(g: &Game, a: ArmyId) -> i32 {
    let Some(plot) = g.army_plot(a) else { return 0 };
    let owner = g.armies[a].owner;
    if g.armies[a].commissioned {
        let places: i32 = g.army_units(a).iter().map(|&u| g.unit_squad_places(u)).sum();
        let squad = g.player_squad_places(owner).max(1);
        return (places + squad - 1) / squad;
    }
    g.squad_layouts_at(owner, plot).iter().filter(|l| l.body == ffh_core::army::SquadBody::Army(a) && !l.units().is_empty()).count() as i32
}

/// The land armies of player `p` with units, of at most as many squads as a raid war allows its
/// team ([`Game::team_raid_war_squads`]), in id order.
fn small_armies(g: &Game, p: PlayerId) -> Vec<ArmyId> {
    let cap = g.team_raid_war_squads(g.players[p].team);
    let mut out: Vec<ArmyId> = g.players[p]
        .armies
        .iter()
        .copied()
        .filter(|&a| g.armies.contains(a) && g.armies[a].domain == ArmyDomain::Land && g.armies[a].disband_to.is_none())
        .filter(|&a| g.armies[a].group.is_some_and(|grp| alive(g, grp)) && g.army_plot(a).is_some())
        // (A recon-only army is no raiding party: mages and recon units are army units now.)
        .filter(|&a| !g.army_is_recon_only(a))
        .filter(|&a| (1..=cap).contains(&army_squads(g, a)))
        .collect();
    out.sort();
    out
}

/// Whether army `a` of player `p` is at home (on its own land) and free to set out: its group is
/// led by one of its own units that plays as an army, and it is not held in an invested city of
/// ours. A group takes its orders from its head's role: one led by another unit (the settler an
/// army escorts, a hero of no army) or by a unit of another role (a city defender holds its
/// city) never reaches the raid walk; a held army leaves its city only to attack
/// (docs/SIEGES.md), and one that keeps a city beside it invested stays there. Counted 2026-12-05 (docs/AI_LOG.md, "The raiding party's walk"): such
/// parties never set out.
fn ready_at_home(g: &Game, p: PlayerId, a: ArmyId) -> bool {
    let Some(grp) = g.armies[a].group else { return false };
    g.army_plot(a).is_some_and(|q| g.map.plots[q].owner == Some(p))
        && crate::raids::stack_army(g, grp) == Some(a)
        && g.group_get_head_unit(grp).is_some_and(|u| crate::units::plays_as_army(g, u))
        && g.group_siege_hold(grp).is_none()
        && !crate::stranded::holds_investment(g, grp)
}

/// The army of player `p` at home that would be the raiding party: the first small land army
/// (`RAID_WAR_SQUADS` squads or fewer) free to set out ([`ready_at_home`]).
pub(crate) fn party_candidate(g: &Game, p: PlayerId) -> Option<ArmyId> {
    small_armies(g, p).into_iter().find(|&a| ready_at_home(g, p, a))
}

/// The same beside a war of conquest: only an army that war can spare. It belongs to no operation, is no
/// commissioned army or main army (the one with a target size), and may leave where it stands
/// (`raids::may_set_out`).
pub(crate) fn spare_party(g: &Game, v: &mut View) -> Option<ArmyId> {
    crate::campaign::plan(g, v);
    small_armies(g, v.p).into_iter().filter(|&a| ready_at_home(g, v.p, a) && !g.armies[a].commissioned && g.armies[a].target_size == 0).find(|&a| {
        let Some(grp) = g.armies[a].group else { return false };
        v.campaign.op_of(grp).is_none() && g.group_get_head_unit(grp).is_some_and(|u| crate::raids::may_set_out(g, v, grp, u))
    })
}

/// How far the raiding party looks for its plot, in turns of walking (`reach::Flood`'s count): the
/// raid war's quiet window, `RAID_WAR_QUIET_TURNS` (docs/RAIDS.md, 13.8). A raid war declared on
/// turn T with no squad of either side on the other's land ends at the end of turn T + quiet - 1;
/// the plot lies inside the enemy's land, which the party enters before it. Counted on 2026-12-06
/// (docs/AI_LOG.md, "The raiding party's walk, continued"): 7 of 13 parties sent to plots 9 turns
/// away stood on the land within the window, so a shorter reach would drop arrivals.
pub(crate) fn walk_turns(g: &Game) -> i32 {
    g.d.defines.raid_war_quiet_turns
}

/// Whether army `a` of team `team` stands on a raid enemy's land or is on its way there (its
/// group's first mission a move to such a plot).
fn out_raiding(g: &Game, team: TeamId, a: ArmyId) -> bool {
    if g.army_plot(a).is_some_and(|q| raid_land(g, team, q)) {
        return true;
    }
    let Some(grp) = g.armies[a].group else { return false };
    // Set out for a raid on an earlier turn (the raid walk's tag: moving a turn at a time, its
    // mission's plot is short of the land).
    if crate::plunder::raid_spot_tag(g, grp).is_some_and(|q| raid_land(g, team, q)) {
        return true;
    }
    g.groups[grp].mission_queue.first().is_some_and(|m| {
        m.mission_type == ffh_data::MissionType::MISSION_MOVE_TO && g.map.plot_xy(m.data1, m.data2).is_some_and(|q| raid_land(g, team, q))
    })
}

/// Player `p`'s raiding party: only for the leader of a team that declared a raid war (the
/// raider), its first small army on a raid enemy's land or on its way there, else its first
/// small army at home free to set out ([`ready_at_home`]). A Raiders leader sends more
/// ([`parties`]). Recomputed each time from the state (deterministic, nothing stored): the army on
/// its way stays the party until it is home again.
#[cfg(test)]
pub(crate) fn party(g: &Game, p: PlayerId) -> Option<ArmyId> {
    parties(g, p).first().copied()
}

/// Player `p`'s raiding parties, chosen as [`party`] says: one, and where its team may have more
/// squads abroad than `RAID_WAR_SQUADS` (the Raiders trait) the next small armies too, those abroad
/// first, while all their squads together stay in the limit.
pub(crate) fn parties(g: &Game, p: PlayerId) -> Vec<ArmyId> {
    let team = g.players[p].team;
    if !crate::diplomacy::is_team_leader(g, p) || !g.team_ids().any(|o| g.team_raid_side(team, o) == RaidSide::Raider) {
        return Vec::new();
    }
    // Beside a war of conquest only the parties already out: the armies at home are that war's
    // (`diplomacy::declare_raid` sends the one). (A vassal's master decides for it, below.)
    let conquest = !g.team_is_a_vassal(team) && g.team_ids().any(|o| o != team && g.team_is_alive(o) && !g.team_is_barbarian(o) && g.team_at_full_war(team, o));
    let mut left = g.team_raid_war_squads(team);
    let several = left > g.d.defines.raid_war_squads;
    let mut small = small_armies(g, p);
    if g.team_is_a_vassal(team) {
        if !g.teams[team].vassal_raid_offense {
            return Vec::new();
        }
        // Respect the diplomatic bloc's combined raid squad cap so a vassal never escalates its
        // master's raid war into a war of conquest.
        let cap = left;
        let mut room = cap;
        for o in g.team_ids() {
            if g.team_raid_side(team, o) == RaidSide::Raider && g.team_is_alive(o) && !g.team_is_a_vassal(o) {
                let others = g.team_bloc_raid_squads_abroad(team, o) - g.team_raid_squads_abroad(team, o);
                room = room.min((cap - others).max(0));
            }
        }
        if room <= 0 {
            return Vec::new();
        }
        small.retain(|&a| army_squads(g, a) <= room);
        left = room;
    }
    let (mut out, home): (Vec<ArmyId>, Vec<ArmyId>) = small.into_iter().partition(|&a| out_raiding(g, team, a));
    if !conquest {
        out.extend(home.into_iter().filter(|&a| ready_at_home(g, p, a)));
    }
    if !several {
        out.truncate(1);
    }
    out.retain(|&a| {
        let n = army_squads(g, a);
        let goes = n <= left;
        if goes {
            left -= n;
        }
        goes
    });
    out
}

/// The groups of player `p`'s raiding parties that are out: they play their raid before any other job
/// ([`party_turn`]), so no operation or defence counts on them.
pub(crate) fn groups_out(g: &Game, p: PlayerId) -> Vec<GroupId> {
    let team = g.players[p].team;
    parties(g, p).into_iter().filter(|&a| out_raiding(g, team, a)).filter_map(|a| g.armies[a].group).collect()
}

/// Whether group `grp` is one of player `p`'s raiding parties.
pub(crate) fn is_party(g: &Game, p: PlayerId, grp: GroupId) -> bool {
    parties(g, p).into_iter().any(|a| g.armies[a].group == Some(grp))
}

/// Whether plot `q` is closed to group `grp` of player `p`: a raid enemy's land, and the group
/// stands in squads and is not the raiding party.
pub(crate) fn off_limits(g: &Game, p: PlayerId, grp: GroupId, q: PlotIdx) -> bool {
    raid_land(g, g.players[p].team, q) && kept_off(g, p, grp)
}

/// Whether a raid war closes land to group `grp` of player `p` ([`off_limits`], before the plot is
/// known: for a search over many).
pub(crate) fn kept_off(g: &Game, p: PlayerId, grp: GroupId) -> bool {
    let team = g.players[p].team;
    g.team_ids().any(|o| g.team_in_raid_war(team, o)) && alive(g, grp) && counts(g, grp) && !is_party(g, p, grp)
}

/// Where a move of group `grp` of player `p` to `dest` goes while its team is in a raid war
/// ([`step`]).
pub(crate) enum Step {
    /// The whole move.
    Go,
    /// This turn's part of it: the plot its path reaches this turn.
    Part(PlotIdx),
    /// No move: the destination, or the plot this turn's part ends on, is a raid enemy's land
    /// closed to it.
    Closed,
}

/// A move of group `grp` of player `p` to `dest`. While its team is in a raid war, a group the
/// cap counts moves one turn at a time (the rules carry a move of many
/// turns on at the start of each turn, before the AI sees it: a march home may cross a raid
/// enemy's land), and, but for the raiding party, not at all when the destination or the end of
/// this turn's part is on such land (the cap counts where the turn ends).
pub(crate) fn step(g: &Game, p: PlayerId, grp: GroupId, dest: PlotIdx, flags: i32) -> Step {
    let team = g.players[p].team;
    if !g.team_ids().any(|o| g.team_in_raid_war(team, o)) || !alive(g, grp) || !counts(g, grp) {
        return Step::Go;
    }
    // The raiding party may go there, a turn at a time too: a move carried on at the start of a
    // turn into a plot an enemy has entered since splits the stack unit by unit (the rules'
    // group move). The cheap tests first: a step to a neighbouring plot ends there; the path is
    // searched only for a longer move, and the party is looked for only when it matters.
    let dest_raid = raid_land(g, team, dest);
    let Some(here) = g.group_get_head_unit(grp).and_then(|u| g.unit_plot_opt(u)) else { return Step::Go };
    let ((hx, hy), (dx, dy)) = (g.map.xy(here), g.map.xy(dest));
    if !dest_raid && g.plot_distance(hx, hy, dx, dy) <= 1 {
        return Step::Go;
    }
    let path = if dest_raid && !is_party(g, p, grp) { return Step::Closed } else { g.group_find_path(grp, here, dest, flags) };
    let Some(path) = path else { return Step::Go };
    let end_raid = path.end_turn_plot.is_some_and(|q| raid_land(g, team, q));
    if !end_raid && path.turns <= 1 {
        return Step::Go;
    }
    let party = (dest_raid || end_raid) && is_party(g, p, grp);
    match path.end_turn_plot {
        Some(_) if end_raid && !party => Step::Closed,
        Some(q) if path.turns > 1 && q != here => Step::Part(q),
        Some(q) if path.turns > 1 && q == here => Step::Closed,
        _ => Step::Go,
    }
}

/// Does [`crate::units::move_to`] refuse group `grp` of player `p` the move to `dest` with `flags` now
/// ([`Step::Closed`])? It would hold the group there for the turn: asked before a job gives the order, so
/// that the group stays free for another.
pub(crate) fn closed(g: &Game, p: PlayerId, grp: GroupId, dest: PlotIdx, flags: i32) -> bool {
    matches!(step(g, p, grp, dest, flags), Step::Closed)
}

/// A group of ours that stands in squads, found on a raid enemy's land at the start of its turn
/// (it was there when the raid was declared, or was pushed over): it walks to our nearest city it has
/// a way to. True if it was ordered.
pub(crate) fn leave(g: &mut Game, v: &View, grp: GroupId, head: UnitId) -> bool {
    if v.barbarian || !alive(g, grp) || !g.units.contains(head) {
        return false;
    }
    let here = g.unit_plot(head);
    if !off_limits(g, v.p, grp, here) {
        return false;
    }
    let Some((to, _)) = crate::units::city_with_a_way(g, grp, here) else { return false };
    crate::trace!(g, v.p, "raid war: group {:?} leaves the raid enemy's land at {:?} for {:?}", grp, g.map.xy(here), g.map.xy(to));
    g.tel_decision(v.p, "raid_war", "leave", "off_limits", 1, String::new);
    move_to_unchecked(g, grp, to, 0);
    finish(g, grp);
    true
}

/// The raiding party's turn, in place of the Raiders' walk (`military::army`): it walks to the
/// countryside of a raid enemy's city whose take is largest within its reach and takes the Raid
/// order where the guard's forecast is under the bar (`plunder::raid_walk`); with nothing it may
/// raid, on the enemy's land it walks home. True if it acted.
pub(crate) fn party_turn(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    if v.barbarian || !is_party(g, v.p, grp) {
        return false;
    }
    let team = v.team;
    let here = g.unit_plot(u);
    let abroad = raid_land(g, team, here);
    if abroad {
        g.tel_decision(v.p, "raid_war", "party", "abroad", 1, String::new);
    }
    // Units of no army in the party's group (a hero, a scout) would each be a squad more over
    // the border: at home they leave it.
    if !abroad {
        let a = crate::raids::stack_army(g, grp);
        for o in g.groups[grp].units.clone() {
            if g.units.contains(o) && g.units[o].army != a && g.unit_in_squads(o) {
                g.unit_join_group(o, None, true);
            }
        }
        if !alive(g, grp) || !g.units.contains(u) || g.units[u].group != Some(grp) {
            return false;
        }
    }
    let enemy_city = move |g: &Game, _: &View, c: CityId| g.cities.contains(c) && g.team_in_raid_war(team, g.players[g.cities[c].owner].team);
    let raid_wp = if g.team_is_a_vassal(team) {
        match g.teams[team].vassal_waypoint {
            ffh_core::vassals::VassalWaypoint::Raid(wc) if g.cities.contains(wc) && g.team_in_raid_war(team, g.players[g.cities[wc].owner].team) => Some(wc),
            _ => None,
        }
    } else {
        None
    };
    let acted = if let Some(wc) = raid_wp {
        let wp_only = move |g: &Game, _: &View, c: CityId| c == wc && g.cities.contains(c) && g.team_in_raid_war(team, g.players[g.cities[c].owner].team);
        crate::plunder::raid_walk(g, v, grp, u, walk_turns(g) + 2, 0, &wp_only) || crate::plunder::raid_walk(g, v, grp, u, walk_turns(g), 0, &enemy_city)
    } else {
        crate::plunder::raid_walk(g, v, grp, u, walk_turns(g), 0, &enemy_city)
    };
    if acted {
        if !abroad {
            g.tel_decision(v.p, "raid_war", "party", "walks_out", 1, String::new);
        }
        return true;
    }
    if abroad {
        let Some((to, _)) = crate::units::city_with_a_way(g, grp, here) else { return false };
        crate::trace!(g, v.p, "raid war: the party {:?} goes home to {:?} (nothing it may raid)", grp, g.map.xy(to));
        g.tel_decision(v.p, "raid_war", "party", "goes_home", 1, String::new);
        let gave_up = crate::plunder::raid_spot_tag(g, grp).is_some();
        move_to_unchecked(g, grp, to, 0);
        finish(g, grp);
        // (A party whose target failed stays on its way home: chosen anew at every step, the target
        // changed from one city to another and back, `plunder::raid_spot`.)
        if gave_up {
            crate::plunder::raid_tag(g, grp, to);
        }
        return true;
    }
    false
}

fn finish(g: &mut Game, grp: GroupId) {
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        crate::units::skip(g, grp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffh_data::*;

    /// Player 0's city on (3, 5) and player 1's on (12, 5) of the testkit's landmass, in a raid
    /// war declared by player 0; player 1 owns every plot within 2 of its city.
    fn raid_war_game() -> Game {
        raid_war_game_of(2)
    }

    /// [`raid_war_game`] with `players` players.
    fn raid_war_game_of(players: usize) -> Game {
        let mut g = crate::testkit::one_landmass_game_of(7, players);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        g.player_init_city(p0, 3, 5, true, true);
        g.player_init_city(p1, 12, 5, true, true);
        for q in g.map.plot_ids() {
            if g.map.plots[q].plot_city.is_none() {
                let (x, y) = g.map.xy(q);
                let near = (x - 12).abs() <= 2 && (y - 5).abs() <= 2;
                g.plot_set_owner(q, if near { Some(p1) } else { None }, false, false);
            }
        }
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_raid(t0, t1, false);
        g.players[p0].turn_active = true;
        g
    }

    fn stack(g: &mut Game, x: i32, y: i32) -> (GroupId, UnitId) {
        let t = g.d.t::<UnitType>("UNIT_AXEMAN");
        let u = g.player_init_unit(PlayerId(0), t, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
        (g.units[u].group.unwrap(), u)
    }

    #[test]
    fn a_raid_enemys_land_is_closed_and_a_stack_on_it_leaves() {
        let mut g = raid_war_game();
        let (grp, u) = stack(&mut g, 7, 5);
        let theirs = g.map.plot_xy(10, 5).unwrap();
        assert!(off_limits(&g, PlayerId(0), grp, theirs));
        assert!(!off_limits(&g, PlayerId(0), grp, g.map.plot_xy(7, 6).unwrap()));
        crate::units::move_to(&mut g, grp, theirs, 0);
        assert_eq!(g.map.xy(g.unit_plot(u)), (7, 5), "no move onto the raid enemy's land");
        // A stack found there walks home.
        let (grp2, u2) = stack(&mut g, 10, 6);
        let v = View::header(&g, PlayerId(0));
        assert!(leave(&mut g, &v, grp2, u2));
        assert!(!raid_land(&g, g.players[PlayerId(0)].team, g.unit_plot(u2)) || g.groups[g.units[u2].group.unwrap()].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_MOVE_TO));
        // A civilian may go.
        let w = g.player_init_unit(PlayerId(0), g.d.t::<UnitType>("UNIT_WORKER"), 7, 4, None, None);
        assert!(!off_limits(&g, PlayerId(0), g.units[w].group.unwrap(), theirs));
    }

    #[test]
    fn a_raid_enemys_cities_are_no_campaign_target() {
        let g = raid_war_game();
        // A raid war is no war the campaign plans for, on either side.
        assert!(!crate::campaign::candidates_war(&g, PlayerId(0)));
        assert!(!crate::campaign::candidates_war(&g, PlayerId(1)));
        let v = View::header(&g, PlayerId(0));
        assert_eq!(crate::military::war_target(&g, &v), None);
    }

    #[test]
    fn the_raiders_party_alone_crosses_and_walks_to_raid() {
        let mut g = raid_war_game();
        let theirs = g.map.plot_xy(12, 5).and_then(|q| g.map.plots[q].plot_city).unwrap();
        g.city_change_base_yield_rate(theirs, YieldType::YIELD_PRODUCTION, 10);
        g.city_change_base_yield_rate(theirs, YieldType::YIELD_COMMERCE, 10);
        let t = g.d.t::<UnitType>("UNIT_AXEMAN");
        let units: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(PlayerId(0), t, 3, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[units[0]].group.unwrap();
        for &o in &units[1..] {
            g.unit_join_group(o, Some(grp), false);
        }
        let a = g.army_form(PlayerId(0), &units).unwrap();
        g.player_army_sync(PlayerId(0));
        let grp = g.armies[a].group.unwrap();
        assert_eq!(party(&g, PlayerId(0)), Some(a), "the small army at home");
        assert!(party(&g, PlayerId(1)).is_none(), "the raided side has none");
        let theirs_land = g.map.plot_xy(10, 5).unwrap();
        assert!(!off_limits(&g, PlayerId(0), grp, theirs_land));
        let mut v = View::new(&g, PlayerId(0));
        v.campaign.built = true;
        let u = g.group_get_head_unit(grp).unwrap();
        assert!(party_turn(&mut g, &mut v, grp, u));
        let (x, _) = g.map.xy(g.unit_plot(u));
        assert!(x > 3, "on its way to the raid enemy's countryside");
    }

    /// Beside a war of conquest no army at home becomes the party: only one sent out is, and it crosses.
    #[test]
    fn beside_a_war_of_conquest_only_an_army_sent_out_is_the_party() {
        let mut g = raid_war_game_of(3);
        let theirs = g.map.plot_xy(12, 5).and_then(|q| g.map.plots[q].plot_city).unwrap();
        g.city_change_base_yield_rate(theirs, YieldType::YIELD_PRODUCTION, 10);
        g.city_change_base_yield_rate(theirs, YieldType::YIELD_COMMERCE, 10);
        let t = g.d.t::<UnitType>("UNIT_AXEMAN");
        let u = g.player_init_unit(PlayerId(0), t, 3, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let a = g.army_form(PlayerId(0), &[u]).unwrap();
        g.player_army_sync(PlayerId(0));
        let grp = g.armies[a].group.unwrap();
        assert_eq!(party(&g, PlayerId(0)), Some(a));
        // (The party's plot is chosen before the declaration closes the land to all others.)
        let them = g.players[PlayerId(1)].team;
        let mut v = View::new(&g, PlayerId(0));
        let spot = crate::plunder::raid_spot(&g, &mut v, grp, u, a, 20, 0, &|g: &Game, _: &View, c: CityId| g.players[g.cities[c].owner].team == them).unwrap();
        let us = g.players[PlayerId(0)].team;
        let third = g.team_ids().find(|&o| o != us && o != g.players[PlayerId(1)].team && !g.team_is_barbarian(o) && g.team_is_alive(o)).unwrap();
        g.team_meet(us, third, false);
        g.team_declare_war(us, third, false, None);
        assert!(party(&g, PlayerId(0)).is_none() && groups_out(&g, PlayerId(0)).is_empty(), "the army at home is the other war's");
        let mut v = View::new(&g, PlayerId(0));
        v.campaign.built = true;
        assert_eq!(spare_party(&g, &mut v), Some(a), "no operation wants it");
        crate::plunder::raid_set_out(&mut g, &mut v, grp, u, spot);
        assert_eq!(groups_out(&g, PlayerId(0)), vec![grp], "sent out, it is the party");
        assert!(g.map.xy(g.unit_plot(u)).0 > 3, "and on its way");
    }

    /// Beside a war, a raid war is declared with an army to spare when the raid pays for it: for anyone when
    /// it costs little; when it costs more, only for the leader whose raids take double.
    #[test]
    fn a_raid_that_pays_opens_a_raid_war_beside_another_war() {
        // (The raid's cost in percent of what it takes without the trait.)
        for (cost, with_trait, declares) in [(50, false, true), (150, false, false), (150, true, true)] {
            let mut g = raid_war_game_of(3);
            let (p0, p1) = (PlayerId(0), PlayerId(1));
            let raiders = g.d.t::<TraitType>("TRAIT_RAIDERS");
            if g.players[p0].traits[raiders] != with_trait {
                g.player_set_has_trait(p0, raiders, with_trait);
            }
            let theirs = g.map.plot_xy(12, 5).and_then(|q| g.map.plots[q].plot_city).unwrap();
            g.city_change_base_yield_rate(theirs, YieldType::YIELD_PRODUCTION, 10);
            g.city_change_base_yield_rate(theirs, YieldType::YIELD_COMMERCE, 10);
            let (us, them) = (g.players[p0].team, g.players[p1].team);
            g.team_make_peace(us, them, false);
            g.teams[us].ai_at_peace_counter[them] = 50;
            let third = g.team_ids().find(|&o| o != us && o != them && !g.team_is_barbarian(o) && g.team_is_alive(o)).unwrap();
            g.team_meet(us, third, false);
            g.team_declare_war(us, third, false, None);
            // (Open borders: the search for a plot to raid from crosses no closed land.)
            g.teams[us].open_borders[them] = true;
            g.teams[them].open_borders[us] = true;
            assert!(!crate::diplomacy::declare_raid(&mut g, p0), "no army to send");
            // (Our land, near enough to theirs for the raid war's quiet window.)
            let home = g.map.plot_xy(7, 5).unwrap();
            g.plot_set_owner(home, Some(p0), false, false);
            let t = g.d.t::<UnitType>("UNIT_AXEMAN");
            let units: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p0, t, 7, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
            let a = g.army_form(p0, &units).unwrap();
            g.player_army_sync(p0);
            let grp = g.armies[a].group.unwrap();
            // (Beside a war, on a target with no army: twice our commerce, `diplomacy::raid_war_cost`.)
            let take = crate::raids::forecast_take(&g, a, theirs) * g.d.defines.raid_strip_turns / if with_trait { 2 } else { 1 };
            let ours = g.players[p0].cities[0];
            g.city_change_base_yield_rate(ours, YieldType::YIELD_COMMERCE, take * cost / 200 - g.city_yield_rate(ours, YieldType::YIELD_COMMERCE));
            assert_eq!(crate::diplomacy::declare_raid(&mut g, p0), declares, "{cost} {with_trait}");
            assert_eq!(g.team_in_raid_war(us, them), declares);
            assert_eq!(groups_out(&g, p0), if declares { vec![grp] } else { Vec::new() });
            assert!(g.team_at_full_war(us, third));
        }
    }

    /// The party sets out only for a countryside it has a way to: behind mountains it has not seen, it
    /// has other work.
    #[test]
    fn the_party_does_not_set_out_without_a_way() {
        let mut g = raid_war_game();
        let theirs = g.map.plot_xy(12, 5).and_then(|q| g.map.plots[q].plot_city).unwrap();
        g.city_change_base_yield_rate(theirs, YieldType::YIELD_PRODUCTION, 10);
        g.city_change_base_yield_rate(theirs, YieldType::YIELD_COMMERCE, 10);
        let t = g.d.t::<UnitType>("UNIT_AXEMAN");
        let units: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(PlayerId(0), t, 3, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[units[0]].group.unwrap();
        for &o in &units[1..] {
            g.unit_join_group(o, Some(grp), false);
        }
        let a = g.army_form(PlayerId(0), &units).unwrap();
        g.player_army_sync(PlayerId(0));
        let grp = g.armies[a].group.unwrap();
        crate::testkit::hidden_peaks(&mut g, PlayerId(0), 8);
        assert_eq!(party(&g, PlayerId(0)), Some(a), "the small army at home");
        let mut v = View::new(&g, PlayerId(0));
        v.campaign.built = true;
        let u = g.group_get_head_unit(grp).unwrap();
        assert!(!party_turn(&mut g, &mut v, grp, u));
        assert_eq!(crate::plunder::raid_spot_tag(&g, grp), None);
    }

    #[test]
    fn a_party_with_moves_left_after_its_step_keeps_its_tag() {
        let mut g = raid_war_game();
        let theirs = g.map.plot_xy(12, 5).and_then(|q| g.map.plots[q].plot_city).unwrap();
        let t = g.d.t::<UnitType>("UNIT_AXEMAN");
        let units: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(PlayerId(0), t, 3, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[units[0]].group.unwrap();
        g.unit_join_group(units[1], Some(grp), false);
        let a = g.army_form(PlayerId(0), &units).unwrap();
        g.player_army_sync(PlayerId(0));
        let grp = g.armies[a].group.unwrap();
        let u = g.group_get_head_unit(grp).unwrap();
        let mut v = View::new(&g, PlayerId(0));
        v.campaign.built = true;
        // A step that spends no move (the spot is where it stands, no raid to take here): the
        // walk skips the rest of the turn, and the skip's mission clears the group's mission AI.
        let here = g.unit_plot(u);
        let spot = crate::plunder::RaidSpot { city: theirs, plot: here, gold: 1, turns: 0 };
        crate::plunder::raid_set_out(&mut g, &mut v, grp, u, spot);
        assert!(alive(&g, grp));
        assert_eq!(crate::plunder::raid_spot_tag(&g, grp), Some(here), "the tag outlives the skip");
    }

    #[test]
    fn an_army_escorting_a_settler_is_no_party_until_it_leads_its_own_group() {
        let mut g = raid_war_game();
        let p0 = PlayerId(0);
        let t = g.d.t::<UnitType>("UNIT_AXEMAN");
        let u = g.player_init_unit(p0, t, 3, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let a = g.army_form(p0, &[u]).unwrap();
        assert_eq!(party_candidate(&g, p0), Some(a), "a small army at home leading its own group");
        // The escort joins its settler's group, the settler at its head: the group takes the
        // settler's orders, so the army cannot set out.
        let s = g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_SETTLER"), 3, 5, None, None);
        let sg = g.units[s].group.unwrap();
        g.unit_join_group(u, Some(sg), false);
        g.player_army_sync(p0);
        assert_eq!(g.group_get_head_unit(sg), Some(s));
        assert_eq!(party_candidate(&g, p0), None);
        assert_eq!(party(&g, p0), None);
        // On its own again, it is the party.
        g.unit_join_group(u, None, true);
        g.player_army_sync(p0);
        assert_eq!(party(&g, p0), Some(a));
    }

    #[test]
    fn an_army_led_by_a_city_defender_is_no_party() {
        let mut g = raid_war_game();
        let p0 = PlayerId(0);
        let t = g.d.t::<UnitType>("UNIT_ARCHER");
        let u = g.player_init_unit(p0, t, 3, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let a = g.army_form(p0, &[u]).unwrap();
        // The group takes a city defender's orders (it holds its city): it never sets out.
        assert_eq!(party_candidate(&g, p0), None);
        assert_eq!(party(&g, p0), None);
        // (A new AI type puts the unit in a group of its own.)
        g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_ATTACK);
        g.player_army_sync(p0);
        assert_eq!(party(&g, p0), Some(a));
    }

    /// A scout beside a raid enemy's land, which is closed to it, goes to the unknown land elsewhere; with
    /// none elsewhere it waits and stays an explorer.
    #[test]
    fn a_scout_explores_past_a_raid_enemys_land() {
        let p0 = PlayerId(0);
        for elsewhere in [true, false] {
            let mut g = raid_war_game();
            let team = g.players[p0].team;
            // (Dark land out of sight from outside their borders.)
            let u = g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_SCOUT"), 9, 5, Some(UnitAIType::UNITAI_EXPLORE), None);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                let (x, y) = g.map.xy(q);
                let dark = (x, y) == (12, 5) || elsewhere && (6..=7).contains(&x) && y == 8;
                g.plot_set_revealed(q, team, !dark, false, None, false);
            }
            let grp = g.units[u].group.unwrap();
            assert!(kept_off(&g, p0, grp));
            let mut v = View::new(&g, p0);
            v.campaign.built = true;
            let goal = crate::units::explore_step(&g, &mut v, grp, u);
            assert_eq!(goal.is_some(), elsewhere, "{goal:?}");
            if let Some((goal, step)) = goal {
                assert!(!raid_land(&g, team, goal) && !raid_land(&g, team, step) && g.map.xy(step) != (9, 5));
            }
            crate::units::play(&crate::Ai::new(), &mut g, &mut v);
            assert_eq!(g.units[u].ai_type, Some(UnitAIType::UNITAI_EXPLORE));
            assert_ne!((g.units[u].x, g.units[u].y), (9, 5), "it goes, or waits in a city");
            assert!(!raid_land(&g, team, g.unit_plot(u)));
        }
    }

    /// A party whose target fails, with only a poor city behind it some turns away, goes home and keeps
    /// to that.
    #[test]
    fn a_party_that_gives_up_its_target_goes_home() {
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let mut g = crate::testkit::one_landmass_game(7);
        g.player_init_city(p0, 3, 5, true, true);
        for (x, take) in [(15, 20), (7, 10)] {
            let c = g.player_init_city(p1, x, 5, true, true);
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, take);
            g.city_change_base_yield_rate(c, YieldType::YIELD_COMMERCE, take);
        }
        crate::testkit::remove_guards(&mut g);
        for q in g.map.plot_ids() {
            if g.map.plots[q].plot_city.is_none() {
                let (x, _) = g.map.xy(q);
                g.plot_set_owner(q, if x >= 5 { Some(p1) } else { Some(p0) }, false, false);
            }
        }
        for q in g.map.plot_ids() {
            g.plot_update_working_city(q);
        }
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_raid(t0, t1, false);
        g.players[p0].turn_active = true;
        let (_, u) = stack(&mut g, 12, 5);
        g.army_form(p0, &[u]).unwrap();
        g.player_army_sync(p0);
        let grp = g.units[u].group.unwrap();
        let target = g.map.plot_xy(13, 5).unwrap();
        for danger in [0, 1_000_000] {
            crate::plunder::raid_tag(&mut g, grp, target);
            let mut v = View::new(&g, p0);
            for q in g.map.plot_ids() {
                if g.map.xy(q).0 >= 13 {
                    v.danger[q.idx()] = danger;
                }
            }
            let a = g.units[u].army.unwrap();
            let team = g.players[p0].team;
            let any = move |g: &Game, _: &View, c: CityId| g.team_in_raid_war(team, g.players[g.cities[c].owner].team);
            let spot = crate::plunder::raid_spot(&g, &mut v, grp, u, a, 8, 0, &any);
            assert_eq!(spot.map(|s| s.plot), (danger == 0).then_some(target), "danger {danger}");
        }
        let mut last = 12;
        for turn in 0..2 {
            g.group_clear_mission_queue(grp);
            g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
            g.units[u].moves = 0;
            let mut v = View::new(&g, p0);
            v.campaign.built = true;
            if turn == 0 {
                v.danger.fill(1_000_000);
            }
            assert!(party_turn(&mut g, &mut v, grp, u));
            let tag = crate::plunder::raid_spot_tag(&g, grp).expect("still marked");
            assert_eq!(g.map.plots[tag].owner, Some(p0), "turn {turn}: home");
            assert!(g.units[u].x < last, "turn {turn}");
            last = g.units[u].x;
        }
    }
}
