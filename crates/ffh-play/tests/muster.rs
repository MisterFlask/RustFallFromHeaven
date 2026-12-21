//! The Muster order through the human's command layer and views (docs/MUSTER.md, sections 3 and
//! 10; the protocol in docs/HUMAN.md): `army_muster` taken and refused with the rules' words,
//! `army_muster_remove`, a pick taken off with the queue's `pop_order`, the end by `army_station`
//! null and by a move, each land army's `muster` and `station` before, during and after, the
//! `muster` query of the dialog, the city queue's labelled picks, and a pick delivered into its
//! army over a few turns of a game that cannot end (`common::STEADY`).

mod common;

use std::sync::Arc;

use ffh_core::army::Station;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::command::{self, CmdErr, CmdOk, Command, Ctx, Plan};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::json::Json;
use ffh_play::query::{Query, QueryErr};
use ffh_play::view::{self, Viewer};
use ffh_play::{Phase, Session, SessionOptions, Stop};

const H: PlayerId = PlayerId(0);

/// A duel after `game_init`: player 0's capital founded where its settler stood (the settler
/// gone), so its starting armies stand in the city. Returns the game, the capital and the first
/// land army there.
fn game() -> (Game, CityId, ArmyId) {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let settler = g.players[H].units.iter().copied().find(|&u| g.d.units[g.units[u].unit_type].found).expect("a settler");
    let (x, y) = (g.units[settler].x, g.units[settler].y);
    g.unit_kill(settler, false, None);
    let c = g.player_init_city(H, x, y, true, true);
    g.player_army_sync(H);
    let a = army_in(&g, c);
    (g, c, a)
}

/// The human's first land army standing in city `c`.
fn army_in(g: &Game, c: CityId) -> ArmyId {
    let plot = g.city_plot(c);
    g.players[H].armies.iter().copied().find(|&a| g.armies.contains(a) && !g.army_is_fleet(a) && g.army_plot(a) == Some(plot)).expect("a land army in the city")
}

/// Validates `cmd` for the human and applies it (then the army sync, as after every command).
fn run(g: &mut Game, cmd: &Command) -> Result<(), CmdErr> {
    match command::validate(g, H, cmd, &Ctx { events: &[] })? {
        Plan::Apply(a) => {
            command::apply(g, H, &a);
            g.player_army_sync(H);
            Ok(())
        }
        other => panic!("{cmd:?}: {other:?}"),
    }
}

fn refused(r: Result<(), CmdErr>) -> String {
    match r {
        Err(CmdErr::Cannot(s)) | Err(CmdErr::Invalid(s)) => s,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn arr(j: &Json, key: &str) -> Vec<Json> {
    j.get(key).and_then(Json::as_arr).unwrap_or_else(|| panic!("`{key}` in {j}")).to_vec()
}

fn int(j: &Json, key: &str) -> i64 {
    j.get(key).and_then(Json::as_i64).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn text<'a>(j: &'a Json, key: &str) -> &'a str {
    j.get(key).and_then(Json::as_str).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn flag(j: &Json, key: &str) -> bool {
    j.get(key).and_then(Json::as_bool).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

/// The view's entry of army `a`.
fn army_view(g: &Game, a: ArmyId) -> Json {
    let all = view::armies::armies(&Viewer::new(g, H, false));
    all.as_arr().unwrap().iter().find(|j| int(j, "id") == a.0 as i64).cloned().expect("the army in the view")
}

/// The city screen's queue of city `c`.
fn queue(g: &Game, c: CityId) -> Vec<Json> {
    arr(&view::city::city(&Viewer::new(g, H, false), c).unwrap(), "queue")
}

/// The `muster` query of army `a`.
fn dialog(g: &Game, a: ArmyId) -> Json {
    view::armies::muster(&Viewer::new(g, H, false), a).unwrap()
}

fn warrior(g: &Game) -> UnitType {
    g.d.t::<UnitType>("UNIT_WARRIOR")
}

#[test]
fn the_view_shows_a_muster_before_during_and_after() {
    let (mut g, c, a) = game();
    let w = warrior(&g);
    let name = view::city_name(&g, c);
    // Before: it may muster here; no order, no picks.
    let m = army_view(&g, a).get("muster").cloned().unwrap();
    assert!(flag(&m, "can"), "{m}");
    assert_eq!(m.get("refusal"), Some(&Json::Null), "{m}");
    assert_eq!(int(&m, "city"), c.0 as i64);
    assert_eq!(text(&m, "city_name"), name);
    assert!(!flag(&m, "active"), "{m}");
    assert_eq!(text(&m, "paid_by"), format!("Paid by: {name}."));
    assert!(arr(&m, "picks").is_empty(), "{m}");
    assert_ne!(text(&army_view(&g, a).get("station").cloned().unwrap(), "kind"), "muster");
    // During: two warriors picked.
    run(&mut g, &Command::ArmyMuster { army: a, units: vec![w, w] }).unwrap();
    assert_eq!(g.armies[a].station, Station::Muster(c));
    let v = army_view(&g, a);
    let m = v.get("muster").cloned().unwrap();
    assert!(flag(&m, "active") && flag(&m, "can"), "{m}");
    let picks = arr(&m, "picks");
    assert_eq!(picks.len(), 2, "{m}");
    for p in &picks {
        assert_eq!(int(p, "type"), w.idx() as i64);
        assert!(int(p, "turns") > 0, "{p}");
    }
    let st = v.get("station").cloned().unwrap();
    assert_eq!(text(&st, "kind"), "muster");
    assert_eq!(text(&st, "text"), format!("Mustering in {name}: 2 units left."));
    // One taken off: one left.
    let first = int(&picks[0], "index") as i32;
    run(&mut g, &Command::ArmyMusterRemove { army: a, index: first }).unwrap();
    let st = army_view(&g, a).get("station").cloned().unwrap();
    assert_eq!(text(&st, "text"), format!("Mustering in {name}: 1 unit left."));
    // After (the last taken off): no order, nothing in the queue for it.
    let last = int(&arr(&army_view(&g, a).get("muster").cloned().unwrap(), "picks")[0], "index") as i32;
    run(&mut g, &Command::ArmyMusterRemove { army: a, index: last }).unwrap();
    assert_eq!(g.armies[a].station, Station::None);
    let m = army_view(&g, a).get("muster").cloned().unwrap();
    assert!(!flag(&m, "active") && arr(&m, "picks").is_empty(), "{m}");
    assert!(g.cities[c].order_queue.iter().all(|o| o.muster.is_none()));
}

#[test]
fn the_command_is_refused_in_the_rules_words() {
    let (mut g, c, a) = game();
    let w = warrior(&g);
    let worker = g.d.t::<UnitType>("UNIT_WORKER");
    assert_eq!(refused(run(&mut g, &Command::ArmyMuster { army: a, units: vec![] })), "No units picked.");
    assert_eq!(refused(run(&mut g, &Command::ArmyMuster { army: a, units: vec![w, worker] })), "Worker does not serve in groups.");
    // All or none: nothing was placed.
    assert!(g.cities[c].order_queue.iter().all(|o| o.muster.is_none()));
    assert_eq!(g.armies[a].station, Station::None);
    // The order is taken by `army_muster`, not `army_station`.
    assert_eq!(refused(run(&mut g, &Command::ArmyStation { army: a, station: Station::Muster(c) })), "use the muster command");
    // No pick to take off.
    assert_eq!(refused(run(&mut g, &Command::ArmyMusterRemove { army: a, index: 0 })), "The group does not muster.");
    // Another's army; an army that is gone.
    let theirs = g.armies.iter().map(|(id, _)| id).find(|&b| g.armies[b].owner != H);
    if let Some(b) = theirs {
        assert!(matches!(run(&mut g, &Command::ArmyMuster { army: b, units: vec![w] }), Err(CmdErr::NotOwner)));
        assert!(matches!(view::armies::muster(&Viewer::new(&g, H, false), b), Err(QueryErr::NotOwner)));
    }
    assert!(matches!(run(&mut g, &Command::ArmyMuster { army: ArmyId(99_999), units: vec![w] }), Err(CmdErr::Gone)));
    assert!(matches!(view::armies::muster(&Viewer::new(&g, H, false), ArmyId(99_999)), Err(QueryErr::Gone)));
    // Out of the city: the army may not muster, and says why.
    let plot = g.city_plot(c);
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let out = g
        .map
        .plot_ids()
        .find(|&q| q != plot && g.plot_distance(g.map.xy(q).0, g.map.xy(q).1, cx, cy) == 1 && !g.plot_is_water(q) && !g.plot_is_impassable(q))
        .expect("land next to the capital");
    let (ox, oy) = g.map.xy(out);
    for u in g.army_units(a) {
        g.unit_set_xy(u, ox, oy, false);
    }
    g.player_army_sync(H);
    let m = army_view(&g, a).get("muster").cloned().unwrap();
    assert!(!flag(&m, "can"), "{m}");
    assert_eq!(text(&m, "refusal"), "The group is not in one of your cities.");
    assert_eq!(m.get("paid_by"), Some(&Json::Null), "{m}");
    assert_eq!(refused(run(&mut g, &Command::ArmyMuster { army: a, units: vec![w] })), "The group is not in one of your cities.");
    assert!(arr(&dialog(&g, a), "options").is_empty());
}

#[test]
fn the_dialog_lists_units_options_and_picks() {
    let (mut g, c, a) = game();
    let w = warrior(&g);
    let j = dialog(&g, a);
    assert_eq!(int(&j, "army"), a.0 as i64);
    assert_eq!(text(&j, "name"), g.armies[a].name);
    assert_eq!(text(&j, "paid_by"), format!("Paid by: {}.", view::city_name(&g, c)));
    // Its units by type, in the order its units have.
    let by_type = arr(&j, "by_type");
    let units = g.army_units(a);
    assert_eq!(by_type.iter().map(|t| int(t, "count")).sum::<i64>(), units.len() as i64, "{j}");
    assert_eq!(int(&by_type[0], "type"), g.units[units[0]].unit_type.idx() as i64);
    // The options: soldiers the city lists, each with its turns; the warrior may be picked.
    let options = arr(&j, "options");
    assert!(!options.is_empty(), "{j}");
    for o in &options {
        let t = UnitType::from_usize(int(o, "type") as usize);
        assert!(g.unit_type_is_army_unit(t), "{o}");
        assert_eq!(int(o, "turns"), g.army_muster_turns(a, t) as i64, "{o}");
    }
    let wo = options.iter().find(|o| int(o, "type") == w.idx() as i64).expect("the warrior among the options");
    assert_eq!(wo.get("refusal"), Some(&Json::Null), "{wo}");
    assert!(int(wo, "turns") > 0);
    assert_eq!(j.get("station"), Some(&Json::Null));
    // A view is pure.
    let before = g.save();
    let _ = dialog(&g, a);
    assert!(before == g.save());
    // With picks: the station and the picks.
    run(&mut g, &Command::ArmyMuster { army: a, units: vec![w] }).unwrap();
    let j = dialog(&g, a);
    assert!(flag(&j, "active"));
    assert_eq!(arr(&j, "picks").len(), 1);
    assert_eq!(text(j.get("station").unwrap(), "kind"), "muster");
    // The protocol's form.
    let q = Query::from_json(&Json::parse(&format!(r#"{{"q":"muster","army":{}}}"#, a.0)).unwrap()).unwrap();
    assert_eq!(q, Query::Muster { army: a });
}

#[test]
fn picks_lead_the_city_queue_labelled_and_the_queue_takes_them_off() {
    let (mut g, c, a) = game();
    let w = warrior(&g);
    // The city's own order first, then the picks: they go ahead of it.
    g.city_push_order(c, OrderType::ORDER_TRAIN, w.idx() as i32, -1, false, false, false, false);
    run(&mut g, &Command::ArmyMuster { army: a, units: vec![w, w] }).unwrap();
    let name = g.armies[a].name.clone();
    let q = queue(&g, c);
    assert!(q.len() >= 3, "{q:?}");
    for e in &q[..2] {
        assert_eq!(text(e, "muster"), name, "{e}");
        assert!(flag(e, "empire"), "{e}");
    }
    assert!(q[2].get("muster").is_none(), "{:?}", q[2]);
    // A new own order goes behind them, even one put first.
    run(&mut g, &Command::PushOrder { city: c, order: OrderType::ORDER_TRAIN, data: w.idx() as i32, alt: false, shift: false, ctrl: true }).unwrap();
    let q = queue(&g, c);
    assert!(q[0].get("muster").is_some() && q[1].get("muster").is_some(), "{q:?}");
    // The queue's ✕ (pop_order) takes a pick off in a city run by hand.
    assert!(!g.city_is_governed(c));
    run(&mut g, &Command::PopOrder { city: c, index: 0 }).unwrap();
    assert_eq!(g.army_muster_picks(a).len(), 1);
    assert_eq!(g.armies[a].station, Station::Muster(c));
    let i = g.army_muster_picks(a)[0].0 as i32;
    run(&mut g, &Command::PopOrder { city: c, index: i }).unwrap();
    assert_eq!(g.armies[a].station, Station::None, "the last pick taken off ends the muster");
    assert!(queue(&g, c).iter().all(|e| e.get("muster").is_none()));
}

#[test]
fn the_muster_ends_by_station_null_and_by_a_move() {
    let (mut g, c, a) = game();
    let w = warrior(&g);
    run(&mut g, &Command::ArmyMuster { army: a, units: vec![w, w] }).unwrap();
    run(&mut g, &Command::ArmyStation { army: a, station: Station::None }).unwrap();
    assert_eq!(g.armies[a].station, Station::None);
    assert!(g.cities[c].order_queue.iter().all(|o| o.muster.is_none()), "its picks withdrawn");
    // A move order ends it.
    run(&mut g, &Command::ArmyMuster { army: a, units: vec![w] }).unwrap();
    assert_eq!(g.armies[a].station, Station::Muster(c));
    let units = g.army_units(a);
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let plot = g.city_plot(c);
    let to = g
        .map
        .plot_ids()
        .find(|&q| q != plot && g.plot_distance(g.map.xy(q).0, g.map.xy(q).1, cx, cy) == 1 && !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty())
        .expect("free land next to the capital");
    let (x, y) = g.map.xy(to);
    run(&mut g, &Command::Move { units, x, y, append: false, declare_war: None, confirm_end_siege: false }).unwrap();
    assert_eq!(g.armies[a].station, Station::None);
    assert!(g.cities[c].order_queue.iter().all(|o| o.muster.is_none()), "its picks withdrawn");
    assert_ne!(text(&army_view(&g, a).get("station").cloned().unwrap(), "kind"), "muster");
}

#[test]
fn the_protocol_round_trips_the_muster_commands() {
    let d = ffh_data::global();
    let w = d.t::<UnitType>("UNIT_WARRIOR");
    for (line, want) in [
        (r#"{"c":"army_muster","army":2,"units":["UNIT_WARRIOR","UNIT_WARRIOR"]}"#, Command::ArmyMuster { army: ArmyId(2), units: vec![w, w] }),
        (r#"{"c":"army_muster_remove","army":2,"index":1}"#, Command::ArmyMusterRemove { army: ArmyId(2), index: 1 }),
        (r#"{"c":"army_station","army":2,"station":{"muster":4}}"#, Command::ArmyStation { army: ArmyId(2), station: Station::Muster(CityId(4)) }),
    ] {
        assert_eq!(Command::from_json(d, &Json::parse(line).unwrap()).unwrap(), want, "{line}");
    }
    assert!(matches!(Command::from_json(d, &Json::parse(r#"{"c":"army_muster","army":2,"units":["UNIT_NOPE"]}"#).unwrap()), Err(CmdErr::Invalid(_))));
}

/// A duel that cannot end, at the human's first control point, its capital founded: the starting
/// armies stand in it.
fn session(seed: u32) -> Session {
    let ng = common::steady_duel(seed);
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let settler = s.g.players[s.human].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).expect("a settler");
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

#[test]
fn a_mustered_unit_joins_its_army_in_a_steady_game() {
    for seed in [3, 17] {
        let mut s = session(seed);
        let h = s.human;
        let c = s.g.players[h].cities[0];
        let plot = s.g.city_plot(c);
        let a = s.g.players[h].armies.iter().copied().find(|&a| s.g.armies.contains(a) && !s.g.army_is_fleet(a) && s.g.army_plot(a) == Some(plot)).expect("a starting army in the capital");
        let w = warrior(&s.g);
        let before = s.g.army_units(a);
        let turns = s.g.army_muster_turns(a, w);
        assert!(turns > 0);
        ok(&mut s, Command::ArmyMuster { army: a, units: vec![w] });
        assert_eq!(s.g.armies[a].station, Station::Muster(c));
        // Play until the muster ends (complete), within the turns it needs and a margin.
        for _ in 0..turns + 3 {
            if s.g.armies[a].station == Station::None {
                break;
            }
            if s.phase() != Phase::Human(h) {
                assert_eq!(s.advance(&mut |_| {}), Stop::Human);
            }
            ok(&mut s, Command::EndTurn { force: true, declare_war: false });
            assert_eq!(s.advance(&mut |_| {}), Stop::Human);
        }
        assert_eq!(s.g.armies[a].station, Station::None, "seed {seed}: the muster completed");
        let now = s.g.army_units(a);
        let new: Vec<UnitId> = now.iter().copied().filter(|u| !before.contains(u)).collect();
        assert_eq!(new.len(), 1, "seed {seed}: one unit joined: {before:?} -> {now:?}");
        assert_eq!(s.g.units[new[0]].unit_type, w);
        assert_eq!(s.g.units[new[0]].army, Some(a));
        assert!(s.g.cities[c].order_queue.iter().all(|o| o.muster.is_none()));
    }
}
