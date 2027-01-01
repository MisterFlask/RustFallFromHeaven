//! The AI and the Sheaim's wild gates (the rules: `ffh_core::ffh::wild_gate`). Given with the rules,
//! so the numbers are ad hoc (CLAUDE.md, "AI changes"):
//!
//! - **Worldbreak** ([`turn`]): its ritual starts once a city of another civilization with the Ashen
//!   Veil is worth a gate ([`gate_target`]; from the counter of [`LATE_COUNTER`] on, or at war with
//!   its owner), and the cast goes to the best: a lifeboat we want gone, then a city near one, then
//!   the cities of our enemies and of the best score. A second gate, at twice the price, is only for
//!   a city at or near a lifeboat.
//! - **The gate's creatures** ([`act`], a link of `military::army`'s chain): they gather on the gate
//!   until it supports no more (a squad of Armageddon's does not wait), guarding it meanwhile, and strike
//!   from there: a lifeboat first, then the nearest city of an enemy that the forecast says they take, or
//!   wear down from beside it: the gate replaces them for nothing. With none, a gate on the campaign's
//!   landmass lends them to the campaign.
//! - **Rivals** ([`close`]): a stack with nothing better to do closes a gate at a seal's site near
//!   its cities.

use ffh_core::ffh::wild_gate::WildGateKind;
use ffh_core::ffh::world_ritual_spells::sheaim::worldbreak_targets;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::SpellTarget;
use ffh_data::*;

use crate::units::{hold, move_to};
use crate::view::{known_threat, View};

/// The counter from which Worldbreak's ritual starts in peace too: the first lifeboats are near.
const LATE_COUNTER: i32 = 60;
/// How near a lifeboat a city must be for its gate to threaten it, in tiles.
const NEAR_LIFEBOAT: i32 = 8;
/// How far a gate's creatures strike, in turns, and how many cities they ask about.
const STRIKE_TURNS: i32 = 10;
const STRIKES_ASKED: usize = 4;
/// How far creatures come back to their gate to gather, in tiles.
const GATHER_TILES: i32 = 3;
/// How near one of our cities a rival's gate must be for a stack to close it, in tiles, and how far
/// the stack walks for it, in turns.
const CLOSE_TILES: i32 = 12;
const CLOSE_TURNS: i32 = 8;

fn distance(g: &Game, a: PlotIdx, b: PlotIdx) -> i32 {
    let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
    g.plot_distance(ax, ay, bx, by)
}

/// The best city of another civilization for `p`'s wild gate, and whether it threatens a lifeboat.
pub(crate) fn gate_target(g: &Game, p: PlayerId) -> Option<(PlotIdx, bool)> {
    let team = g.players[p].team;
    let boats: Vec<PlotIdx> = crate::ending::targets(g, p).into_iter().map(|c| g.city_plot(c)).collect();
    let best_score = g.civ_player_ids().filter(|&q| g.players[q].alive && g.players[q].team != team).max_by_key(|&q| (g.player_score[q], std::cmp::Reverse(q)));
    worldbreak_targets(g, p)
        .into_iter()
        .filter_map(|t| {
            let owner = g.cities[g.map.plots[t].plot_city?].owner;
            let other = g.players[owner].team;
            if other == team || g.player_is_barbarian(owner) || g.team_is_friendly_territory(team, Some(other)) {
                return None;
            }
            let boat = boats.iter().filter(|&&b| g.map.plots[b].area == g.map.plots[t].area).map(|&b| distance(g, t, b)).min().filter(|&d| d <= NEAR_LIFEBOAT);
            let war = g.at_war(team, other);
            let value = boat.map_or(0, |d| 100 - d) + if war { 30 } else { 0 } + if best_score == Some(owner) { 20 } else { 0 };
            Some((value, std::cmp::Reverse(t), boat.is_some()))
        })
        .max()
        .map(|(_, std::cmp::Reverse(t), boat)| (t, boat))
}

/// Is Worldbreak's ritual worth starting now?
pub(crate) fn worth_a_ritual(g: &Game, p: PlayerId) -> bool {
    let Some((t, boat)) = gate_target(g, p) else { return false };
    if boat {
        return true;
    }
    let owner = g.map.plots[t].plot_city.map(|c| g.players[g.cities[c].owner].team);
    let now = g.get_global_counter() >= LATE_COUNTER || owner.is_some_and(|o| g.at_war(g.players[p].team, o));
    now && g.player_world_ritual_net_completions(p) == 0
}

/// Once a turn, after the empire decisions: Worldbreak, when its cast is pending.
pub fn turn(g: &mut Game, v: &View) {
    let p = v.p;
    if v.barbarian || !g.players[p].alive {
        return;
    }
    let Some(spell) = g.d.ty::<SpellType>("SPELL_WORLDBREAK") else { return };
    if !g.d.spells[spell].ritual_charge.is_some_and(|r| g.player_world_ritual_pending(p, r)) {
        return;
    }
    let Some((t, _)) = gate_target(g, p) else { return };
    let mut units = g.players[p].units.clone();
    units.sort();
    let Some(u) = units.into_iter().find(|&u| g.units.contains(u) && g.unit_can_cast_untargeted(u, spell, false)) else { return };
    crate::trace!(g, p, "world spell SPELL_WORLDBREAK at {:?}", g.map.xy(t));
    g.tel_cast_reason(u, "world_spell", 0);
    g.unit_cast_at(u, spell, SpellTarget::Plot(t));
}

/// The wild gate of ours that stack `grp`'s creatures came through (the first unit's that has one).
fn gate_of(g: &Game, grp: GroupId) -> Option<usize> {
    g.groups[grp].units.iter().find_map(|u| g.wild_gates.iter().position(|w| w.units.contains(u)))
}

/// Does a wild gate of `team` stand within a quarter of [`crate::ending::REACH`] by land of a city of `other`?
pub(crate) fn reaches(g: &Game, team: TeamId, other: TeamId) -> Option<i32> {
    let gates = g.wild_gates.iter().filter(|w| g.players[w.owner].team == team).map(|w| w.plot);
    let cities: Vec<PlotIdx> = g.cities.ids().into_iter().filter(|&c| g.city_team(c) == other).map(|c| g.city_plot(c)).collect();
    gates
        .flat_map(|q| cities.iter().filter(move |&&c| g.map.plots[c].area == g.map.plots[q].area).map(move |&c| distance(g, q, c)))
        .min()
        .filter(|&d| d <= crate::ending::REACH / 4)
}

/// Stack `grp`, led by `u`, gathers at its wild gate or strikes from it (module doc). True when its
/// turn went to it.
pub(crate) fn act(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    if g.wild_gates.is_empty() {
        return false;
    }
    let p = v.p;
    let Some(i) = gate_of(g, grp) else { return false };
    let (gate, here) = (g.wild_gates[i].plot, g.unit_plot(u));
    let squad = g.wild_gate_squad();
    let full = g.groups[grp].units.len() as i32 >= if squad > 1 { squad } else { g.wild_gate_limit() };
    // The cities within its reach: a lifeboat we want gone first, then the nearest.
    let boats = crate::ending::targets(g, p);
    let mut cities: Vec<(bool, i32, PlotIdx)> = g
        .cities
        .ids()
        .into_iter()
        .filter(|&c| g.at_war(v.team, g.city_team(c)) && !crate::raid_wars::off_limits(g, p, grp, g.city_plot(c)))
        .map(|c| (!boats.contains(&c), g.city_plot(c)))
        .filter(|&(_, q)| g.map.plots[q].revealed[v.team] && g.map.plots[q].area == g.map.plots[here].area)
        .map(|(other, q)| (other, distance(g, here, q), q))
        .filter(|&(_, d, _)| d <= STRIKE_TURNS * 2)
        .collect();
    cities.sort();
    for (_, d, q) in cities.into_iter().take(STRIKES_ASKED) {
        // (Until the gate is full, only what stands beside it.)
        let strikes = (full || d <= 2) && crate::military::go_for(g, v, grp, u, q, STRIKE_TURNS, false);
        if strikes || full && d <= 1 && crate::military::go_for(g, v, grp, u, q, 1, true) {
            g.tel_decision(p, "wild_gate", "strike", "go", d as i64, String::new);
            return true;
        }
    }
    let campaign = v.campaign.op_of(grp).is_some();
    if full && campaign {
        return false;
    }
    // On the gate, or beside it in a city of others: wait there.
    let post = if g.map.plots[gate].plot_city.is_some_and(|c| g.city_team(c) != v.team) { None } else { Some(gate) };
    let away = distance(g, here, gate);
    if post.map_or(away <= 1, |_| away == 0) {
        g.tel_decision(p, "wild_gate", "gather", "hold", g.groups[grp].units.len() as i64, String::new);
        hold(g, grp);
        return true;
    }
    if away > GATHER_TILES {
        return false;
    }
    match post {
        Some(q) if v.flood.arrival(g, u, GATHER_TILES, q).is_some() => {
            move_to(g, grp, q, 0);
            true
        }
        _ => false,
    }
}

/// Stack `grp`, led by `u`, goes to close a rival's gate at a seal's site (module doc). True when its
/// turn went to it.
pub(crate) fn close(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    if g.wild_gates.is_empty() || !g.player_sides(p).mortal || !g.unit_can_hold_site(u) {
        return false;
    }
    let here = g.unit_plot(u);
    let ours: Vec<PlotIdx> = g.players[p].cities.iter().map(|&c| g.city_plot(c)).collect();
    let mut gates: Vec<(i32, PlotIdx)> = g
        .wild_gates
        .iter()
        .filter(|w| w.kind == WildGateKind::Seal && !g.team_is_friendly_territory(v.team, Some(g.players[w.owner].team)))
        .map(|w| w.plot)
        // (A raid enemy's land is closed.)
        .filter(|&q| !crate::raid_wars::off_limits(g, p, grp, q))
        .filter(|&q| g.map.plots[q].revealed[v.team] && ours.iter().any(|&c| distance(g, c, q) <= CLOSE_TILES))
        .map(|q| (distance(g, here, q), q))
        .collect();
    gates.sort();
    for (d, q) in gates {
        if d == 0 {
            hold(g, grp);
            return true;
        }
        // One stack a gate.
        let sent = g.players[p].groups.iter().any(|&o| o != grp && g.groups.contains(o) && !g.groups[o].mission_queue.is_empty() && g.group_last_mission_plot(o) == Some(q));
        if sent {
            continue;
        }
        let there: Vec<UnitId> = g.map.plots[q].units.iter().copied().filter(|&o| g.unit_get_team(o) != v.team && g.unit_can_fight(o) && known_threat(g, p, o)).collect();
        if there.iter().any(|&o| !g.at_war(v.team, g.unit_get_team(o))) {
            continue;
        }
        if !there.is_empty() {
            if crate::military::go_for(g, v, grp, u, q, CLOSE_TURNS, true) {
                g.tel_decision(p, "wild_gate", "close", "fight", d as i64, String::new);
                return true;
            }
            continue;
        }
        // (A move cut to one turn leaves no mission, `raid_wars::step`: the claim tells of it.)
        if v.target_claims.iter().any(|&(at, o)| at == q && o != grp && g.groups.contains(o)) {
            continue;
        }
        if v.flood.arrival(g, u, CLOSE_TURNS, q).is_some() && !crate::raid_wars::closed(g, p, grp, q, 0) {
            v.target_claims.push((q, grp));
            g.tel_decision(p, "wild_gate", "close", "go", d as i64, String::new);
            move_to(g, grp, q, 0);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game_with;

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// Worldbreak goes to a rival's city with the Ashen Veil, not to ours, and its ritual waits for a
    /// war or the end of the game.
    #[test]
    fn worldbreak_is_for_a_rivals_ashen_veil_city() {
        let mut g = one_landmass_game_with(31, &["CIVILIZATION_SHEAIM", "CIVILIZATION_BANNOR"]);
        let veil = g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
        let ours = g.player_init_city(US, 3, 5, true, true);
        let theirs = g.player_init_city(THEM, 11, 5, true, true);
        let team = g.players[US].team;
        let at = g.city_plot(theirs);
        g.plot_set_revealed(at, team, true, false, None, false);
        g.city_set_has_religion(ours, veil, true, false, false);
        assert_eq!(gate_target(&g, US), None);
        g.city_set_has_religion(theirs, veil, true, false, false);
        assert_eq!(gate_target(&g, US), Some((at, false)));
        assert!(!worth_a_ritual(&g, US));
        g.team_declare_war(team, g.players[THEM].team, false, None);
        assert!(worth_a_ritual(&g, US));
    }

    /// A seal's gate on a raid enemy's land draws no stack; on open land it does.
    #[test]
    fn a_gate_on_a_raid_enemys_land_holds_no_stack() {
        for theirs in [true, false] {
            let mut g = one_landmass_game_with(31, &["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"]);
            g.player_init_city(US, 4, 5, true, true);
            g.player_init_city(THEM, 15, 5, true, true);
            let (t0, t1) = (g.players[US].team, g.players[THEM].team);
            g.team_meet(t0, t1, false);
            g.team_declare_raid(t0, t1, false);
            let gate = g.map.plot_xy(7, 5).unwrap();
            g.plot_set_owner(gate, theirs.then_some(THEM), false, false);
            g.wild_gates.push(ffh_core::ffh::wild_gate::WildGate { kind: WildGateKind::Seal, plot: gate, owner: g.barbarian_player(), charge: 0, units: Vec::new() });
            let u = g.player_init_unit(US, g.d.t::<UnitType>("UNIT_CHAMPION"), 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, US);
            assert_eq!(close(&mut g, &mut v, grp, u), !theirs);
            assert_eq!(g.units[u].x > 5, !theirs);
        }
    }
}
