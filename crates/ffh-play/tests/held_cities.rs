//! Held cities' screens (docs/VASSALS.md, 5.9) on the staged saves (`ffh-play stage held-city*`,
//! hand-built): the capture's question (title, labels, effects, order, Hold refused), the held
//! city in the view's cities (the banner's label, the hover's and panel's line), in the city query
//! (its line, its keyword, why each order is refused), in the Cities list's fields and in Foreign
//! affairs' lines; the commands a held city refuses, with the rules' reason.

mod common;
use std::sync::{Arc, Mutex};

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdErr, CmdOk, Command};
use ffh_play::decision::{Decision, DecisionKind};
use ffh_play::human::{Answer, FnAnswerer};
use ffh_play::query::Query;
use ffh_play::{Json, Session, SessionOptions};

type Asked = Arc<Mutex<Vec<Decision>>>;

/// The staged save of `kind`, loaded with an answerer that records each decision and answers
/// `key` (option 0 when it is not offered).
fn load(kind: &str, key: &'static str) -> (Session, Json, Asked, common::TempDir) {
    let dir = common::TempDir::new(kind);
    let st = ffh_play::stage::held_city(&dir.0, kind).expect("staged");
    let save = st.get("save").and_then(Json::as_str).unwrap().to_string();
    let (bytes, sidecar) = ffh_play::save::read_bundle(std::path::Path::new(&save)).unwrap();
    let asked: Asked = Arc::default();
    let a = asked.clone();
    let answerer = Arc::new(FnAnswerer(move |_g: &Game, d: &Decision| {
        a.lock().unwrap().push(d.clone());
        Answer::Option(d.options.iter().position(|o| o.key == key && o.enabled).unwrap_or(0))
    }));
    let opts = SessionOptions { journal: false, ..SessionOptions::default() };
    let s = Session::load(&bytes, sidecar.as_ref(), answerer, opts).unwrap();
    (s, st, asked, dir)
}

fn int(j: &Json, k: &str) -> i64 {
    j.get(k).and_then(Json::as_i64).unwrap_or_else(|| panic!("{k} in {j}"))
}

fn text(j: &Json, k: &str) -> String {
    j.get(k).and_then(Json::as_str).unwrap_or_else(|| panic!("{k} in {j}")).to_string()
}

/// Walks the staged warrior into the target; the decision asked.
fn capture(s: &mut Session, st: &Json, asked: &Asked) -> Decision {
    let u = UnitId(int(st, "unit") as u32);
    let (x, y) = (int(st, "x") as i32, int(st, "y") as i32);
    match s.execute(&Command::Move { units: vec![u], x, y, append: false, declare_war: None, confirm_end_siege: false }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 1, "one question");
    asked[0].clone()
}

/// The AI's civilization's adjective and short name.
fn civ_names(g: &Game, p: PlayerId) -> (String, String) {
    let d = g.d;
    let civ = g.player_get_civilization_type(p).unwrap();
    (d.text.name(&d.civilizations[civ].adjective_key).to_string(), d.text.name(&d.civilizations[civ].short_description_key).to_string())
}

#[test]
fn the_question_names_each_option_and_its_effect() {
    let (mut s, st, asked, _dir) = load("held-city", "hold");
    let enemy = PlayerId(int(&st, "enemy") as u8);
    let (adj, short) = civ_names(&s.g, enemy);
    let d = capture(&mut s, &st, &asked);
    assert!(matches!(d.kind, DecisionKind::KeepCity { .. }));
    assert_eq!(d.title, "Captured city");
    let keys: Vec<&str> = d.options.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(keys, ["keep", "raze", "hold"]);
    let labels: Vec<&str> = d.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Keep".to_string(), "Raze".to_string(), format!("Hold for a {adj} vassal")]);
    assert!(d.options[0].help.starts_with("Lost: 1 population. May be lost: "), "{}", d.options[0].help);
    assert!(d.options[0].help.contains("(kept 25%)") && d.options[0].help.contains("Occupation: "), "{}", d.options[0].help);
    assert_eq!(d.options[1].help, "The city is destroyed.");
    assert_eq!(d.options[2].help, format!("Nothing is lost. Makes nothing while held. Passes to a new {adj} vassal when the war with the {short} ends."));
    assert!(d.options.iter().all(|o| o.enabled && o.reason.is_empty()));
    let reminders = d.to_json();
    assert!(reminders.get("reminders").unwrap().to_string().contains("KEYWORD_HELD"), "the keyword's reminder");
    // Answered Hold: the city is held, intact, never idle.
    let c = s.g.map.plots[s.g.map.plot_xy(int(&st, "x") as i32, int(&st, "y") as i32).unwrap()].plot_city.unwrap();
    assert!(s.g.city_is_held(c));
    assert_eq!(s.g.cities[c].population, 5);
}

#[test]
fn a_vassal_of_that_civilization_is_offered_the_city() {
    let (mut s, st, asked, _dir) = load("held-city-give", "keep");
    let v = PlayerId(int(&st, "vassal") as u8);
    let (_, short) = civ_names(&s.g, v);
    let name = s.g.player_get_name(v);
    let d = capture(&mut s, &st, &asked);
    let give = d.options.last().unwrap();
    assert_eq!(give.key, format!("give:{}", v.0));
    assert_eq!(give.label, format!("Give to {name} of the {short}"));
    assert_eq!(give.help, "Nothing is lost. Passes to this vassal now.");
}

#[test]
fn hold_refused_is_disabled_with_its_reason() {
    let (mut s, st, asked, _dir) = load("held-city-noleader", "hold");
    let enemy = PlayerId(int(&st, "enemy") as u8);
    let (_, short) = civ_names(&s.g, enemy);
    let d = capture(&mut s, &st, &asked);
    let hold = d.options.iter().find(|o| o.key == "hold").expect("shown");
    assert!(!hold.enabled);
    assert_eq!(hold.reason, format!("No leader of the {short} is free to rule it."));
    let j = d.to_json().to_string();
    assert!(j.contains("\"reason\":\"No leader of the"), "{j}");
    // Hold not taken: option 0, kept.
    let c = s.g.map.plots[s.g.map.plot_xy(int(&st, "x") as i32, int(&st, "y") as i32).unwrap()].plot_city.unwrap();
    assert!(!s.g.city_is_held(c));
}

#[test]
fn a_held_city_shows_its_state_and_refuses_its_orders() {
    let (mut s, st, _asked, _dir) = load("held-city-held", "keep");
    let c = CityId(int(&st, "city") as u32);
    let enemy = PlayerId(int(&st, "enemy") as u8);
    let (adj, short) = civ_names(&s.g, enemy);
    let held_for = format!("Held for a {adj} vassal");
    let passes = format!("Passes when the war with the {short} ends.");
    // The view's cities: the banner's label and the lines; never idle.
    let view = s.query(&Query::View).unwrap();
    let Some(Json::Arr(cities)) = view.get("cities") else { panic!("cities") };
    let row = cities.iter().find(|j| int(j, "id") == c.0 as i64).expect("the city");
    let held = row.get("held").expect("held");
    assert_eq!(text(held, "label"), "Held");
    assert_eq!(text(held, "text"), held_for);
    assert_eq!(text(held, "passes"), passes);
    assert_eq!(row.get("idle").and_then(Json::as_bool), Some(false));
    // The city query: its line, keyword, and why each order is refused.
    let cj = s.query(&Query::City { city: c }).unwrap();
    assert_eq!(text(cj.get("held").unwrap(), "text"), held_for);
    assert!(cj.get("held").unwrap().get("reminders").unwrap().to_string().contains("Makes nothing. Cannot be traded, given or razed."));
    assert_eq!(text(&cj, "held_refusal"), "A held city makes nothing.");
    assert_eq!(text(&cj, "conscript_why"), "A held city makes nothing.");
    assert_eq!(text(cj.get("governance").unwrap(), "toggle_why"), "A held city has no governor.");
    if let Some(Json::Arr(hurries)) = cj.get("hurries") {
        for x in hurries {
            assert_eq!(x.get("enabled").and_then(Json::as_bool), Some(false));
            assert_eq!(x.get("why").and_then(Json::as_str), Some("A held city makes nothing."));
        }
    }
    // Foreign affairs: one line per old owner.
    let players = s.query(&Query::Players).unwrap();
    let name = ffh_play::view::city_name(&s.g, c);
    assert_eq!(players.get("held").unwrap().to_string(), Json::Arr(vec![Json::from(format!("{held_for}: {name}. {passes}"))]).to_string());
    // The commands it refuses, with the rules' reason.
    let warrior = s.g.d.t::<UnitType>("UNIT_WARRIOR");
    let push = Command::PushOrder { city: c, order: OrderType::ORDER_TRAIN, data: warrior.idx() as i32, alt: false, shift: false, ctrl: false };
    match s.execute(&push) {
        Err(CmdErr::Cannot(why)) => assert_eq!(why, "A held city makes nothing."),
        other => panic!("{other:?}"),
    }
    assert!(s.g.cities[c].order_queue.is_empty());
}

#[test]
fn peace_hands_the_city_over_at_the_end_of_the_turn() {
    let (mut s, st, _asked, _dir) = load("held-city-peace", "keep");
    let c = CityId(int(&st, "city") as u32);
    let cj = s.query(&Query::City { city: c }).unwrap();
    assert_eq!(text(cj.get("held").unwrap(), "passes"), "Passes at the end of your turn.");
    let before = s.g.num_players();
    match s.execute(&Command::EndTurn { force: true }) {
        Ok(CmdOk::Applied { .. }) => {}
        other => panic!("{other:?}"),
    }
    s.advance(&mut |_| {});
    assert_eq!(s.g.num_players(), before + 1, "a new vassal");
    let h = s.human;
    assert!(s.messages().iter().any(|m| m.text.starts_with("The war with the ") && m.text.ends_with(", your vassal.")), "{:?}", s.messages().iter().map(|m| &m.text).collect::<Vec<_>>());
    let v = PlayerId(before as u8);
    assert!(s.g.teams[s.g.players[v].team].vassal[s.g.players[h].team]);
}
