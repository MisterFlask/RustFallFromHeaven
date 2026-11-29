//! The `reach {units}` query (the map's shading of a selected group): the plots the selection
//! reaches this turn through the interface finder, and the attacks among them. Every test builds
//! its situation by hand on a fresh game's first turn: a warrior placed on the human's starting
//! plot, a barbarian placed beside it.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::human::AdvisorAnswerer;
use ffh_play::query::{Query, QueryErr};
use ffh_play::{Json, Session, SessionOptions, Stop};

/// A fresh steady duel at its first control point, with a new warrior of the human's on the
/// starting plot (a group of its own, its full moves).
fn game_with_warrior(seed: u32) -> (Session, UnitId) {
    let ng = common::steady_duel(seed);
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions { journal: false, ..Default::default() }).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let first = s.g.players[h].units[0];
    let (x, y) = (s.g.units[first].x, s.g.units[first].y);
    let t = s.g.d.t::<UnitType>("UNIT_WARRIOR");
    let u = s.g.player_init_unit(h, t, x, y, None, None);
    assert!(s.g.unit_can_move(u));
    (s, u)
}

fn xy_list(j: &Json, key: &str) -> Vec<(i32, i32)> {
    j.get(key)
        .and_then(Json::as_arr)
        .unwrap_or_else(|| panic!("no `{key}` in {j}"))
        .iter()
        .map(|p| {
            let a = p.as_arr().unwrap();
            (a[0].as_i64().unwrap() as i32, a[1].as_i64().unwrap() as i32)
        })
        .collect()
}

/// `path`'s answer for one plot: `(ok, turns, attack)`.
fn path(s: &Session, u: UnitId, x: i32, y: i32) -> (bool, Option<i64>, bool) {
    let j = s.query(&Query::Path { units: vec![u], x, y, flags: 0 }).unwrap();
    (j.get("ok").and_then(Json::as_bool).unwrap(), j.get("turns").and_then(Json::as_i64), j.get("attack").and_then(Json::as_bool).unwrap())
}

/// A warrior with its moves reaches exactly the revealed neighbours `path` reaches this turn (it
/// may enter any of them with one move), and no plot `path` puts two turns away; every plot it
/// lists is one `path` reaches this turn, and the reply is in ring, `y`, `x` order.
#[test]
fn a_unit_with_moves_reaches_its_neighbours_and_no_further() {
    let (s, u) = game_with_warrior(3);
    let g = &s.g;
    let h = s.human;
    let (ux, uy) = (g.units[u].x, g.units[u].y);
    let r = s.query(&Query::Reach { units: vec![u] }).unwrap();
    let plots = xy_list(&r, "plots");
    let attacks = xy_list(&r, "attacks");
    assert!(attacks.is_empty(), "no enemy near a fresh start: {r}");
    assert!(!plots.contains(&(ux, uy)), "the selection's own plot is left out: {r}");
    let revealed = |p: PlotIdx| g.map.plots[p].revealed[g.players[h].team];
    // The neighbours: every one it can enter and `path` reaches this turn is listed.
    let mut enterable = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) == (0, 0) {
                continue;
            }
            let Some(p) = g.map.plot_xy(ux + dx, uy + dy) else { continue };
            let (x, y) = g.map.xy(p);
            let listed = plots.contains(&(x, y));
            let this_turn = revealed(p) && path(&s, u, x, y) == (true, Some(1), false);
            assert_eq!(listed, this_turn, "neighbour ({x}, {y}): {r}");
            if g.unit_can_move_into(u, p, false, false, false) {
                enterable += 1;
                assert!(listed, "an enterable neighbour ({x}, {y}) is missing: {r}");
            }
        }
    }
    assert!(enterable > 0, "a start has a neighbour a warrior can enter");
    // Every plot listed is a one-turn path; with one move, none is two steps away.
    for &(x, y) in &plots {
        assert_eq!(path(&s, u, x, y), (true, Some(1), false), "({x}, {y}) listed: {r}");
    }
    if g.unit_max_moves(u) == g.d.defines.move_denominator {
        assert!(plots.iter().all(|&(x, y)| g.step_distance(ux, uy, x, y) == 1), "one move reaches only neighbours: {r}");
    }
    // A plot `path` puts two turns away is not listed.
    let two_turns = (-2i32..=2)
        .flat_map(|dy| (-2..=2).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy): &(i32, i32)| i32::max(dx.abs(), dy.abs()) == 2)
        .filter_map(|(dx, dy)| g.map.plot_xy(ux + dx, uy + dy))
        .filter(|&p| revealed(p))
        .map(|p| g.map.xy(p))
        .find(|&(x, y)| matches!(path(&s, u, x, y), (true, Some(2), _)))
        .expect("a start has a plot two turns away for a warrior");
    assert!(!plots.contains(&two_turns), "{two_turns:?} is two turns away: {r}");
    // Ring by ring, then y, then x.
    let key = |&(x, y): &(i32, i32)| (g.step_distance(ux, uy, x, y), y, x);
    let mut sorted = plots.clone();
    sorted.sort_by_key(key);
    assert_eq!(plots, sorted, "the order: {r}");
}

/// A unit without moves left reaches nothing (and the search does not run).
#[test]
fn a_unit_without_moves_reaches_nothing() {
    let (mut s, u) = game_with_warrior(3);
    s.g.units[u].moves = s.g.unit_max_moves(u);
    assert!(!s.g.unit_can_move(u));
    let r = s.query(&Query::Reach { units: vec![u] }).unwrap();
    assert_eq!(r, ffh_play::jobj! { "plots" => Json::Arr(vec![]), "attacks" => Json::Arr(vec![]) });
}

/// The query is a read: asked twice it answers the same, and the save and the sync checksum are
/// as they were.
#[test]
fn reach_is_a_read() {
    let (s, u) = game_with_warrior(5);
    let before = s.g.save();
    let sum = s.g.calculate_sync_checksum();
    let a = s.query(&Query::Reach { units: vec![u] }).unwrap();
    let b = s.query(&Query::Reach { units: vec![u] }).unwrap();
    assert_eq!(a.to_string(), b.to_string());
    assert!(!xy_list(&a, "plots").is_empty(), "{a}");
    assert_eq!(s.g.calculate_sync_checksum(), sum);
    assert!(before == s.g.save(), "reach changed the save");
}

/// Someone else's unit is refused as `path` refuses it; so are a gone unit and an empty selection.
#[test]
fn reach_refuses_what_path_refuses() {
    let (s, u) = game_with_warrior(3);
    let h = s.human;
    let theirs = s.g.player_ids().filter(|&p| p != h).find_map(|p| s.g.players[p].units.first().copied()).expect("the rival has a unit");
    let code = |q: Query| s.query(&q).map(|_| ()).map_err(|e| e.code());
    assert_eq!(code(Query::Reach { units: vec![theirs] }), Err("not_owner"));
    assert_eq!(code(Query::Reach { units: vec![theirs] }), code(Query::Path { units: vec![theirs], x: 0, y: 0, flags: 0 }));
    assert_eq!(code(Query::Reach { units: vec![u, theirs] }), Err("not_owner"));
    assert!(matches!(s.query(&Query::Reach { units: vec![] }), Err(QueryErr::Invalid(_))));
    assert_eq!(code(Query::Reach { units: vec![UnitId(u32::MAX - 1)] }), Err("gone"));
}

/// A visible barbarian beside the warrior: the move onto it is listed in `attacks` (and in
/// `plots`), as `path` calls it an attack.
#[test]
fn an_enemy_beside_is_an_attack() {
    let (mut s, u) = game_with_warrior(3);
    let (ux, uy) = (s.g.units[u].x, s.g.units[u].y);
    let r = s.query(&Query::Reach { units: vec![u] }).unwrap();
    // A neighbour it reaches, of the same land area and empty.
    let area = s.g.map.plots[s.g.unit_plot(u)].area;
    let (bx, by) = xy_list(&r, "plots")
        .into_iter()
        .find(|&(x, y)| {
            let p = s.g.map.plot_xy(x, y).unwrap();
            s.g.step_distance(ux, uy, x, y) == 1 && s.g.map.plots[p].units.is_empty() && s.g.map.plots[p].area == area && s.g.map.plots[p].plot_city.is_none()
        })
        .expect("a start has an empty land neighbour");
    let barb = s.g.barbarian_player();
    let warrior = s.g.d.t::<UnitType>("UNIT_WARRIOR");
    s.g.player_init_unit(barb, warrior, bx, by, None, None);
    let r = s.query(&Query::Reach { units: vec![u] }).unwrap();
    let (_, _, attack) = path(&s, u, bx, by);
    assert!(attack, "path calls the move onto the barbarian an attack");
    assert!(xy_list(&r, "attacks").contains(&(bx, by)), "{r}");
    assert!(xy_list(&r, "plots").contains(&(bx, by)), "{r}");
    for a in xy_list(&r, "attacks") {
        assert!(xy_list(&r, "plots").contains(&a), "an attack outside the plots: {r}");
    }
}
