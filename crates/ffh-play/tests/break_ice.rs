//! The Break ice order in the unit panel (docs/HUMAN.md, "Sea Ice"; the owner's decision,
//! 2026-12-17: an order of ships with the unit's orders, not a spell, listed only where Sea Ice
//! is adjacent). The situation is built by hand in a game that cannot end (`common::STEADY`);
//! nothing here depends on how a seed's game goes.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdOk, Command};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::view::{self, Viewer};
use ffh_play::{Json, Phase, Session, SessionOptions, Stop};

/// A steady duel as the Lanun at the human's first control point, its capital founded.
fn duel() -> Session {
    let d = ffh_data::global();
    let mut ng = common::steady_duel(63);
    ng.civ = Some(d.t::<CivilizationType>("CIVILIZATION_LANUN"));
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).unwrap();
    ok(&mut s, Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    s
}

fn ok(s: &mut Session, c: Command) {
    match s.execute(&c) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{c:?} -> {other:?}"),
    }
    if s.auto_moves_due() {
        assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    }
}

/// Ends the turn (forced) and runs to the human's next control point.
fn next_turn(s: &mut Session) {
    if s.phase() != Phase::Human(s.human) {
        assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    }
    while let Some(city) = s.pending().specialties.first().map(|p| p.city) {
        ok(s, Command::ChooseSpecialty { city, option: 0 });
    }
    ok(s, Command::EndTurn { force: true, declare_war: false });
    assert_eq!(s.advance(&mut |_| {}), Stop::Human, "turn {}", s.g.game_turn());
}

fn unit_at(s: &mut Session, t: &str, p: PlotIdx) -> UnitId {
    let t = s.g.d.t::<UnitType>(t);
    let (x, y) = s.g.map.xy(p);
    let h = s.human;
    s.g.player_init_unit(h, t, x, y, None, None)
}

/// The unit panel's Break ice action for `units`, if listed.
fn break_ice(s: &Session, units: &[UnitId]) -> Option<Json> {
    let j = view::units::group(&Viewer::new(&s.g, s.human, false), units).unwrap();
    j.get("actions").and_then(Json::as_arr).expect("actions").iter().find(|a| a.get("mode").and_then(Json::as_str) == Some("BREAK_ICE")).cloned()
}

fn enabled(a: &Json) -> bool {
    a.get("enabled").and_then(Json::as_bool).expect("enabled")
}

fn why(a: &Json) -> &str {
    a.get("why").and_then(Json::as_str).unwrap_or("")
}

/// Open water: a free sea plot (not a lake) whose east neighbour is free sea with only water
/// around it (so no land unit walks onto it once frozen).
fn open_water(s: &Session) -> (PlotIdx, PlotIdx) {
    let g = &s.g;
    let free_sea = |q: PlotIdx| g.plot_is_water(q) && !g.plot_is_lake(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].plot_city.is_none();
    g.map
        .plot_ids()
        .filter(|&q| free_sea(q))
        .find_map(|q| {
            let (x, y) = g.map.xy(q);
            let next = g.plot_xy(x, y, 1, 0).filter(|&n| free_sea(n))?;
            let (nx, ny) = g.map.xy(next);
            let around = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).all(|(dx, dy)| g.plot_xy(nx, ny, dx, dy).is_some_and(|r| g.plot_is_water(r)));
            around.then_some((q, next))
        })
        .expect("open water")
}

#[test]
fn break_ice_is_an_order_listed_only_next_to_sea_ice() {
    let mut s = duel();
    let h = s.human;
    // A land unit: not listed.
    let capital = s.g.players[h].cities[0];
    let at = s.g.city_plot(capital);
    let warrior = unit_at(&mut s, "UNIT_WARRIOR", at);
    assert!(break_ice(&s, &[warrior]).is_none(), "listed on a land unit");

    // A ship on open water, no Sea Ice anywhere: not listed.
    assert!(s.g.map.plot_ids().all(|q| !s.g.map.plots[q].sea_ice));
    let (sea, next) = open_water(&s);
    let ship = unit_at(&mut s, "UNIT_TRIREME", sea);
    assert!(break_ice(&s, &[ship]).is_none(), "listed away from Sea Ice");

    // Sea Ice next to it: listed with the orders, enabled, its one target carried.
    s.g.plot_freeze_sea_ice(&[next]);
    let (nx, ny) = s.g.map.xy(next);
    let a = break_ice(&s, &[ship]).expect("listed next to Sea Ice");
    assert_eq!(a.get("kind").and_then(Json::as_str), Some("target"), "{a}");
    assert!(enabled(&a), "{a}");
    assert_eq!(a.get("label").and_then(Json::as_str), Some("Break ice"));
    assert_eq!(
        a.get("help").and_then(Json::as_str),
        Some("Target: an adjacent Sea Ice tile, or the ship's own, with no other unit on it. After 2 turns the tile becomes water. The ship cannot move meanwhile.")
    );
    assert_eq!(a.get("targets"), Some(&Json::Arr(vec![ffh_play::jarr![nx, ny]])), "{a}");
    let cmd = Command::BreakIce { unit: ship, x: nx, y: ny };
    assert_eq!(a.get("cmd"), Some(&cmd.to_json()), "{a}");
    // Not a spell any more.
    let j = view::units::group(&Viewer::new(&s.g, h, false), &[ship]).unwrap();
    assert!(j.get("actions").and_then(Json::as_arr).unwrap().iter().all(|x| x.get("kind").and_then(Json::as_str) != Some("spell") || x.get("spell").and_then(Json::as_i64).is_some_and(|sp| !s.g.d.spells[SpellType::from_usize(sp as usize)].base.type_.contains("ICE"))));

    // With no moves left it still starts: the command holds the ship two turns.
    s.g.units[ship].moves = 0;
    ok(&mut s, cmd.clone());
    assert_eq!(s.g.units[ship].breaking_ice, Some(next));
    assert_eq!(s.g.unit_get_immobile_timer(ship), 2);
    let line = view::unit_json(&Viewer::new(&s.g, h, false), ship);
    assert_eq!(line.get("breaking_ice").and_then(Json::as_str), Some("Breaking ice: 2 turns."), "{line}");
    // Held: listed, disabled, with the reason; the command is refused the same way.
    let a = break_ice(&s, &[ship]).expect("listed while held");
    assert!(!enabled(&a), "{a}");
    assert_eq!(why(&a), "Trireme is breaking ice: 2 turns.", "{a}");
    assert!(s.execute(&cmd).is_err(), "a held ship starts no second break");

    // Two turns later the plot is water and the order is gone.
    next_turn(&mut s);
    assert!(s.g.map.plots[next].sea_ice, "after one turn: still ice");
    next_turn(&mut s);
    assert!(s.g.plot_is_water(next) && !s.g.map.plots[next].sea_ice, "after two turns: water");
    assert_eq!(s.g.units[ship].breaking_ice, None);
    assert!(break_ice(&s, &[ship]).is_none(), "listed with no Sea Ice left");
}
