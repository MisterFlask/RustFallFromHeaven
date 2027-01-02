//! Forming a vassal of the human's own cities through the protocol (docs/VASSALS.md, section 4):
//! the `form_vassal` query's lines as the cities are chosen, the command's refusals in the rule's
//! words, an invalid list, and the vassal formed; then a turn ends with the new civilization in
//! play. The game cannot end (`common::STEADY`); the cities are built by hand.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_play::command::{CmdErr, CmdOk, Command};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::query::Query;
use ffh_play::{Json, Session, SessionOptions, Stop};

/// A steady duel at the human's first control point, its settler founding the capital, and four
/// more cities of the human's built by hand on free land 3 plots or more from any city.
fn realm(seed: u32) -> (Session, Vec<CityId>) {
    let ng = common::steady_duel(seed);
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).unwrap();
    let (x, y) = (s.g.units[settler].x, s.g.units[settler].y);
    s.g.player_init_city(h, x, y, true, true);
    let plots: Vec<PlotIdx> = s.g.map.plot_ids().collect();
    for q in plots {
        if s.g.players[h].cities.len() >= 5 {
            break;
        }
        let (x, y) = s.g.map.xy(q);
        let clear = s.g.cities.iter().all(|(_, c)| s.g.plot_distance(c.x, c.y, x, y) >= 3);
        if clear && s.g.player_can_found(h, x, y, false) {
            s.g.player_init_city(h, x, y, true, true);
        }
    }
    let cities = s.g.players[h].cities.clone();
    assert_eq!(cities.len(), 5, "five cities");
    assert_eq!(s.g.player_get_capital_city(h), Some(cities[0]));
    (s, cities)
}

fn picker(s: &Session, cities: &[CityId]) -> Json {
    s.query(&Query::FormVassal { cities: cities.to_vec() }).unwrap()
}

fn text<'a>(j: &'a Json, k: &str) -> Option<&'a str> {
    j.get(k).and_then(Json::as_str)
}

#[test]
fn the_picker_tells_the_limit_the_ruler_and_the_effect() {
    let (s, cities) = realm(21);
    let j = picker(&s, &cities[1..3]);
    assert_eq!(text(&j, "title"), Some("Form a Dominion"));
    assert_eq!(text(&j, "chosen_line"), Some("Cities chosen: 2. Needs at least 3."));
    assert_eq!(text(&j, "refusal"), Some("Needs at least 3 cities."));
    assert_eq!(text(&j, "effect"), Some("Effect: these cities and the land units in them pass to a new civilization, except heroes and units that need a state religion or civic it does not have. It is your Dominion for the rest of the game: it shares your technologies, and its research is added to yours. Its gold is its own."));
    assert_eq!(text(&j, "button"), Some("Form Dominion"));
    let ruler = text(&j, "ruler").expect("a ruler is free");
    assert!(ruler.starts_with("Ruler: ") && ruler.ends_with('.') && ruler.contains(", "), "{ruler}");
    // Every city of the human's, the capital disabled with its reason, the chosen ones marked.
    let rows = j.get("cities").and_then(Json::as_arr).unwrap();
    assert_eq!(rows.len(), 5);
    let capital = rows.iter().find(|r| r.get("capital") == Some(&Json::Bool(true))).unwrap();
    assert_eq!(text(capital, "disabled"), Some("The capital cannot be given."));
    assert_eq!(rows.iter().filter(|r| r.get("chosen") == Some(&Json::Bool(true))).count(), 2);

    let j = picker(&s, &cities[1..4]);
    assert_eq!(text(&j, "chosen_line"), Some("Cities chosen: 3."));
    assert_eq!(j.get("refusal"), Some(&Json::Null));
    assert_eq!(text(&j, "confirm"), Some("Form a Dominion of 3 cities? This cannot be undone."));
    let j = picker(&s, &cities[0..3]);
    assert_eq!(text(&j, "refusal"), Some("The capital cannot be given."));
    // The picker previews; it draws nothing.
    assert_eq!(text(&picker(&s, &cities[1..4]), "ruler"), Some(ruler));
}

#[test]
fn the_command_refuses_in_the_rules_words_and_forms_the_vassal() {
    let (mut s, cities) = realm(21);
    let h = s.human;
    let refused = |s: &mut Session, list: &[CityId]| match s.execute(&Command::FormVassal { cities: list.to_vec() }) {
        Err(CmdErr::Cannot(e)) => e,
        other => panic!("{other:?}"),
    };
    assert_eq!(refused(&mut s, &cities[1..3]), "Needs at least 3 cities.");
    assert_eq!(refused(&mut s, &cities[0..3]), "The capital cannot be given.");
    // A city listed twice, or not the human's: invalid, not a refusal.
    let twice = [cities[1], cities[2], cities[2]];
    assert!(matches!(s.execute(&Command::FormVassal { cities: twice.to_vec() }), Err(CmdErr::Invalid(_))));
    let ai = s.g.civ_player_ids().find(|&p| p != h).unwrap();
    let theirs = s.g.players[ai].cities.first().copied();
    if let Some(theirs) = theirs {
        assert!(matches!(s.execute(&Command::FormVassal { cities: vec![cities[1], cities[2], theirs] }), Err(CmdErr::Invalid(_))));
    }
    assert!(matches!(s.query(&Query::FormVassal { cities: twice.to_vec() }), Err(_)));

    let ruler = text(&picker(&s, &cities[1..4]), "ruler").unwrap().to_string();
    let before = s.g.num_players();
    assert!(matches!(s.execute(&Command::FormVassal { cities: cities[1..4].to_vec() }), Ok(CmdOk::Applied { .. })));
    assert_eq!(s.g.num_players(), before + 1);
    let v = s.g.player_ids().find(|&p| s.g.players[p].parent == Some(h)).expect("the vassal");
    assert!(!s.g.players[v].human);
    assert!(s.g.teams[s.g.players[v].team].vassal[s.g.players[h].team]);
    assert_eq!(s.g.players[h].cities.len(), 2);
    assert_eq!(s.g.players[v].cities.len(), 3);
    let d = s.g.d;
    let (civ, leader) = (s.g.player_get_civilization_type(v).unwrap(), s.g.player_get_leader_type(v).unwrap());
    assert_eq!(ruler, format!("Ruler: {}, {}.", d.text.name(&d.leader_heads[leader].base.description), d.text.name(&d.civilizations[civ].short_description_key)));
    // Foreign affairs lists it as the human's vassal, its deal permanent.
    let players = s.query(&Query::Players).unwrap();
    let row = players.get("players").unwrap().as_arr().unwrap().iter().find(|p| p.get("id") == Some(&Json::from(v))).expect("the vassal is listed").clone();
    assert_eq!(row.get("vassal_of_us"), Some(&Json::Bool(true)));
    let deals = row.get("deals").unwrap().as_arr().unwrap();
    assert!(deals.iter().any(|dl| text(dl, "permanent") == Some("A vassal agreement is permanent.")), "{row}");
    // Two cities left: the next vassal is short of cities.
    let left = s.g.players[h].cities.clone();
    assert_eq!(text(&picker(&s, &left[1..]), "chosen_line"), Some("Cities chosen: 1. Needs at least 3."));

    // A turn ends with the new civilization in play (played by the AI).
    while let Some(city) = s.pending().specialties.first().map(|p| p.city) {
        let _ = s.execute(&Command::ChooseSpecialty { city, option: 0 });
    }
    assert!(matches!(s.execute(&Command::EndTurn { force: true, declare_war: false }), Ok(_)));
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    assert!(s.g.players[v].alive && s.g.teams[s.g.players[v].team].vassal[s.g.players[h].team]);
}
