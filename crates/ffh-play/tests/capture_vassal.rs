//! Captured cities and puppets on screen (docs/VASSALS.md, 5.9), on the staged saves (`ffh-play
//! stage capture-vassal*|capitulate-puppet`, hand-built): the capture's question (title, labels,
//! effects, order, Form refused, Give), Form taken, and the capitulation item's text and its
//! effect.

mod common;
use std::sync::{Arc, Mutex};

use ffh_core::controller::KeepLosses;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdOk, Command};
use ffh_play::decision::{keep_losses_text, Decision, DecisionKind};
use ffh_play::human::{Answer, FnAnswerer};
use ffh_play::query::Query;
use ffh_play::{Json, Session, SessionOptions};

type Asked = Arc<Mutex<Vec<Decision>>>;

/// The staged save of `kind`, loaded with an answerer that records each decision and answers
/// `key` (option 0 when it is not offered).
fn load(kind: &str, key: &'static str) -> (Session, Json, Asked, common::TempDir) {
    let dir = common::TempDir::new(kind);
    let st = ffh_play::stage::capture_vassal(&dir.0, kind).expect("staged");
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

/// A civilization's adjective and short name.
fn civ_names(g: &Game, p: PlayerId) -> (String, String) {
    let d = g.d;
    let civ = g.player_get_civilization_type(p).unwrap();
    (d.text.name(&d.civilizations[civ].adjective_key).to_string(), d.text.name(&d.civilizations[civ].short_description_key).to_string())
}

#[test]
fn the_question_offers_to_form_a_vassal_and_forms_it() {
    let (mut s, st, asked, _dir) = load("capture-vassal", "form");
    let enemy = PlayerId(int(&st, "enemy") as u8);
    let (adj, short) = civ_names(&s.g, enemy);
    let before = s.g.num_players();
    let d = capture(&mut s, &st, &asked);
    assert!(matches!(d.kind, DecisionKind::KeepCity { .. }));
    assert_eq!(d.title, "Captured city");
    let keys: Vec<&str> = d.options.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(keys, ["keep", "raze", "form"]);
    let labels: Vec<&str> = d.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["Keep".to_string(), "Raze".to_string(), format!("Form {} {adj} vassal", if adj.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" })]);
    assert!(d.options[0].help.starts_with("Lost: 1 population") && d.options[0].help.contains(". May be lost: "), "{}", d.options[0].help);
    assert_eq!(d.options[1].help, "The city is destroyed.");
    assert_eq!(d.options[2].help, format!("Nothing is lost. Passes now to a new {adj} vassal of yours."));
    assert!(d.options.iter().all(|o| o.enabled && o.reason.is_empty()));
    // Formed: the city is the new vassal's, intact; the message names it.
    let plot = s.g.map.plot_xy(int(&st, "x") as i32, int(&st, "y") as i32).unwrap();
    let c = s.g.map.plots[plot].plot_city.unwrap();
    let v = s.g.cities[c].owner;
    assert_eq!(s.g.num_players(), before + 1);
    assert_eq!(s.g.cities[c].population, 5);
    assert!(s.g.teams[s.g.players[v].team].vassal[s.g.players[s.human].team]);
    let name = ffh_play::view::city_name(&s.g, c);
    let leader = s.g.player_get_name(v);
    assert!(s.messages().iter().any(|m| m.text == format!("{name} passes to {leader} of the {short}, your new vassal.")), "{:?}", s.messages().iter().map(|m| &m.text).collect::<Vec<_>>());
}

/// A building the captor's civilization has no version of is said to be lost, not at risk (the
/// entity audit, F1762).
#[test]
fn a_building_without_a_version_is_said_to_be_lost() {
    let (s, _st, _asked, _dir) = load("capture-vassal", "keep");
    let lab = s.g.d.t::<BuildingType>("BUILDING_ALCHEMY_LAB");
    let mut losses = KeepLosses { population: 1, no_version: vec![lab], ..KeepLosses::default() };
    assert_eq!(keep_losses_text(&s.g, &losses), "Lost: 1 population, Alchemy Lab.");
    losses.population = 0;
    assert_eq!(keep_losses_text(&s.g, &losses), "Lost: Alchemy Lab.");
}

#[test]
fn with_a_vassal_of_that_civilization_give_replaces_form() {
    let (mut s, st, asked, _dir) = load("capture-vassal-give", "keep");
    let v = PlayerId(int(&st, "vassal") as u8);
    let (_, short) = civ_names(&s.g, v);
    let name = s.g.player_get_name(v);
    let d = capture(&mut s, &st, &asked);
    let keys: Vec<&str> = d.options.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(keys, ["keep".to_string(), "raze".to_string(), format!("give:{}", v.0)]);
    let give = d.options.last().unwrap();
    assert_eq!(give.label, format!("Give to {name} of the {short}"));
    assert_eq!(give.help, "Nothing is lost. Passes to this vassal now.");
}

#[test]
fn form_refused_is_disabled_with_its_reason() {
    let (mut s, st, asked, _dir) = load("capture-vassal-noleader", "form");
    let enemy = PlayerId(int(&st, "enemy") as u8);
    let (_, short) = civ_names(&s.g, enemy);
    let d = capture(&mut s, &st, &asked);
    let form = d.options.iter().find(|o| o.key == "form").expect("shown");
    assert!(!form.enabled);
    assert_eq!(form.reason, format!("No leader of the {short} is free to rule it."));
    assert!(d.to_json().to_string().contains("\"reason\":\"No leader of the"));
    let plot = s.g.map.plot_xy(int(&st, "x") as i32, int(&st, "y") as i32).unwrap();
    let c = s.g.map.plots[plot].plot_city.unwrap();
    assert_eq!(s.g.cities[c].owner, s.human, "not taken: option 0, kept");
}

/// Carcosa is kept: it is not razed, not given to the vassal of its old owner's civilization, and no
/// vassal is formed of it, for the reason shown.
#[test]
fn carcosa_is_kept_and_form_says_why() {
    let (mut s, st, asked, _dir) = load("capture-vassal-carcosa", "form");
    let d = capture(&mut s, &st, &asked);
    let keys: Vec<&str> = d.options.iter().map(|o| o.key.as_str()).collect();
    assert_eq!(keys, ["keep", "form"]);
    let form = &d.options[1];
    assert!(!form.enabled);
    assert_eq!(form.reason, "Carcosa cannot be given away.");
    let plot = s.g.map.plot_xy(int(&st, "x") as i32, int(&st, "y") as i32).unwrap();
    let c = s.g.map.plots[plot].plot_city.unwrap();
    assert_eq!(s.g.cities[c].owner, s.human);
}

/// The capitulation item says where the cities go before the deal; the deal passes the
/// capitulator whole to the puppet and the human hears it.
#[test]
fn a_capitulation_into_the_puppet_says_so_and_does_it() {
    let (mut s, st, _asked, _dir) = load("capitulate-puppet", "keep");
    let enemy = PlayerId(int(&st, "enemy") as u8);
    let v = PlayerId(int(&st, "vassal") as u8);
    let h = s.human;
    let (_, short) = civ_names(&s.g, v);
    let name = s.g.player_get_name(v);
    let trade = s.query(&Query::Trade { with: enemy }).unwrap();
    let text = trade.to_string();
    assert!(text.contains(&format!("Capitulation: their cities pass to {name} of the {short}, your vassal.")), "{text}");
    // What the capitulator would read.
    assert_eq!(
        ffh_play::view::vassals::capitulation_text(&s.g, enemy, h, enemy),
        Some(format!("Capitulation: your cities pass to {name} of the {short}. Your game ends."))
    );
    let item = ffh_core::utils::set_trade_item(TradeableItem::TRADE_SURRENDER, 0);
    // The AI's offer dialog says the same.
    let offer = ffh_play::decision::offer(&s.g, h, enemy, &[item.clone()], &[], true);
    assert_eq!(offer.text, format!("They give: Capitulation: their cities pass to {name} of the {short}, your vassal. You give: nothing."));
    match s.execute(&Command::ProposeDeal { to: enemy, give: vec![], get: vec![item] }) {
        Ok(_) => {}
        Err(e) => panic!("{e:?}"),
    }
    assert!(!s.g.players[enemy].alive, "absorbed");
    assert_eq!(s.g.players[enemy].absorbed_by, Some(v));
    assert!(s.messages().iter().any(|m| m.text == format!("The {short} capitulate: their cities pass to {name} of the {short}, your vassal.")), "{:?}", s.messages().iter().map(|m| &m.text).collect::<Vec<_>>());
    let players = s.query(&Query::Players).unwrap().to_string();
    assert!(!players.contains(&format!("\"id\":{},", enemy.0)) || players.contains("\"alive\":false"));
}

/// Another civilization's capital says what holding it does, in a war and before one; nobody else's city does.
#[test]
fn a_capital_not_held_says_what_holding_it_does() {
    let (mut s, st, _asked, _dir) = load("capital-target", "keep");
    let enemy = PlayerId(int(&st, "enemy") as u8);
    let (h, them) = (s.human, s.g.players[enemy].team);
    let us = s.g.players[h].team;
    let capital = s.g.player_get_capital_city(enemy).unwrap();
    let need = s.g.team_capitulation_need(them);
    for war in [true, false] {
        if !war {
            s.g.team_make_peace(us, them, false);
        }
        let mark = ffh_play::view::capitulation::city(&s.g, h, capital);
        assert_eq!(mark.get("state").and_then(Json::as_str), Some("target"));
        let text = if war { format!("Hold it {need} turns to force their capitulation.") } else { format!("In a war of conquest, hold it {need} turns to force their capitulation.") };
        assert_eq!(mark.get("lines").unwrap().to_string(), format!("[\"{text}\",\"Only before the Armageddon Counter reaches 100.\"]"));
        for c in s.g.cities.iter().map(|(c, _)| c).filter(|&c| c != capital).collect::<Vec<_>>() {
            assert!(matches!(ffh_play::view::capitulation::city(&s.g, h, c), Json::Null));
        }
    }
}

/// Foreign affairs' line on the enemy's capital, the demand refused until it is due, and done.
#[test]
fn a_capital_held_long_enough_lets_you_demand_capitulation() {
    let row = |s: &mut Session, enemy: PlayerId| -> Json {
        let r = s.query(&Query::Players).unwrap();
        r.get("players").and_then(Json::as_arr).unwrap().iter().find(|p| p.get("id").and_then(Json::as_i64) == Some(enemy.0 as i64)).unwrap().get("capitulation").unwrap().clone()
    };
    for (kind, due) in [("capital-held", false), ("capital-due", true)] {
        let (mut s, st, _asked, _dir) = load(kind, "keep");
        let enemy = PlayerId(int(&st, "enemy") as u8);
        let (h, them) = (s.human, s.g.players[enemy].team);
        let hold = s.g.team_capital_hold(them, s.g.players[h].team).unwrap();
        let name = ffh_play::view::city_name(&s.g, hold.city.unwrap());
        let held = if due { hold.need } else { 3 };
        let j = row(&mut s, enemy);
        let text = format!("Their capital: {name}. Held: {held} of {} turns.", hold.need);
        assert_eq!(j.get("text").and_then(Json::as_str), Some(text.as_str()));
        let n = s.g.teams[them].num_cities;
        assert_eq!(j.get("calc").unwrap().to_string(), format!("[\"Turns to hold: 5 + {n} {} × 1 = {}.\"]", if n == 1 { "city" } else { "cities" }, hold.need));
        // The map's mark on that city, and the prompt, which the end of the turn does not wait for.
        let cities = ffh_play::view::cities(&ffh_play::view::Viewer::new(&s.g, h, false));
        let mark = cities.as_arr().unwrap().iter().find(|c| c.get("name").and_then(Json::as_str) == Some(name.as_str())).unwrap().get("hold").unwrap().clone();
        assert_eq!(mark.get("state").and_then(Json::as_str), Some(if due { "due" } else { "held" }));
        assert_eq!((int(&mark, "turns") as i32, int(&mark, "need") as i32, int(&mark, "team") as u8), (held, hold.need, them.0 as u8));
        let p = s.pending();
        assert_eq!(p.capitulations.iter().map(|d| (d.team, d.city)).collect::<Vec<_>>(), if due { vec![(them, hold.city.unwrap())] } else { vec![] });
        assert_eq!(p.popups(), 0);
        let demand = j.get("demand").unwrap();
        assert_eq!(demand.get("enabled").and_then(Json::as_bool), Some(due));
        let r = s.execute(&Command::DemandCapitulation { team: them });
        if due {
            assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
            assert!(s.g.teams[them].vassal[s.g.players[h].team] && s.g.teams[them].capitulated);
        } else {
            assert!(format!("{r:?}").contains(&format!("Held: 3 of {} turns.", hold.need)), "{r:?}");
            assert!(s.g.at_war(them, s.g.players[h].team));
        }
    }
}
