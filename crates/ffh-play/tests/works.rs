//! The cities' work crews as the client sees them (docs/WORKS.md): the `city` query's `crews`, the
//! view's `work_sites`, the `works` stage; and places named for people instead of coordinates
//! (`view::place`; the owner's rule, 2026-11-12).

mod common;

use std::sync::Arc;

use ffh_play::query::Query;
use ffh_play::{Json, Session};

fn load(save: &std::path::Path) -> Session {
    let (bytes, sidecar) = ffh_play::save::read_bundle(save).unwrap();
    let opts = ffh_play::SessionOptions { journal: false, ..ffh_play::SessionOptions::default() };
    Session::load(&bytes, sidecar.as_ref(), Arc::new(ffh_play::human::AdvisorAnswerer), opts).unwrap()
}

fn str_of<'a>(j: &'a Json, k: &str) -> &'a str {
    j.get(k).and_then(Json::as_str).unwrap_or_else(|| panic!("{k} in {j}"))
}

fn int_of(j: &Json, k: &str) -> i64 {
    j.get(k).and_then(Json::as_i64).unwrap_or_else(|| panic!("{k} in {j}"))
}

/// A string with a coordinate pair in it: "(12, 7)".
fn has_coordinates(s: &str) -> bool {
    let b = s.as_bytes();
    (0..b.len()).any(|i| {
        if b[i] != b'(' {
            return false;
        }
        let mut j = i + 1;
        let digits = |j: &mut usize| {
            let start = *j;
            while *j < b.len() && b[*j].is_ascii_digit() {
                *j += 1;
            }
            *j > start
        };
        if !digits(&mut j) || b.get(j) != Some(&b',') {
            return false;
        }
        j += 1;
        while b.get(j) == Some(&b' ') {
            j += 1;
        }
        digits(&mut j) && b.get(j) == Some(&b')')
    })
}

#[test]
fn coordinates_are_recognised() {
    assert!(has_coordinates("a volcano erupts at (12, 7)."));
    assert!(has_coordinates("(3,4)"));
    assert!(!has_coordinates("Battle near Prespur (report #3)"));
}

#[test]
fn the_staged_works_save_shows_the_crews_by_name() {
    let dir = common::TempDir::new("stage-works");
    let st = ffh_play::stage::works(&dir.0).expect("staged");
    let j = st.to_json();
    assert_eq!(j.get("stage").and_then(Json::as_str), Some("works"));
    let mut s = load(&st.save);
    let capital_name = ffh_play::view::city_name(&s.g, st.capital);

    // The capital: an improvement on a resource, part-way.
    let city = s.query(&Query::City { city: st.capital }).unwrap();
    let crews = city.get("crews").unwrap();
    assert_eq!(str_of(crews, "state"), "building");
    let b = crews.get("build").unwrap();
    assert_eq!((int_of(b, "x") as i32, int_of(b, "y") as i32), (st.capital_site.0, st.capital_site.1));
    let name = str_of(b, "name");
    let label = str_of(b, "label");
    assert!(label.starts_with(&format!("{name} on ")), "{label}");
    let q = s.g.map.plot_xy(st.capital_site.0, st.capital_site.1).unwrap();
    let team = s.g.players[s.human].team;
    let bonus = s.g.plot_get_bonus_type(q, Some(team)).expect("a resource the team sees");
    assert!(label.ends_with(s.g.d.text.name(&s.g.d.bonuses[bonus].base.description)), "{label}");
    assert!((1..100).contains(&int_of(b, "percent")), "{b}");
    assert!(int_of(b, "turns") >= 1);
    assert!(!has_coordinates(label));

    // The second city: a road to the capital.
    let other = s.query(&Query::City { city: st.city }).unwrap();
    let rb = other.get("crews").unwrap().get("build").unwrap();
    assert_eq!(str_of(rb, "name"), "Road");
    assert_eq!(str_of(rb, "label"), format!("Road to {capital_name}"));

    // The view's work sites: both cities.
    let view = s.query(&Query::View).unwrap();
    let sites = view.get("work_sites").and_then(Json::as_arr).unwrap().to_vec();
    assert_eq!(sites.len(), 2, "{sites:?}");
    for (c, (x, y, bt)) in [(st.capital, st.capital_site), (st.city, st.road_site)] {
        let site = sites.iter().find(|w| w.get("city") == Some(&Json::from(c))).expect("its site");
        assert_eq!((int_of(site, "x") as i32, int_of(site, "y") as i32), (x, y));
        assert_eq!(site.get("build"), Some(&Json::idx(bt)));
        assert_eq!(str_of(site, "city_name"), ffh_play::view::city_name(&s.g, c));
        for k in ["name", "label"] {
            assert!(!str_of(site, k).is_empty());
        }
        assert!((0..=100).contains(&int_of(site, "percent")));
        assert!(site.get("turns").is_some());
    }

    // Places: the plot query names the plot by a city.
    let (cx, cy) = (s.g.cities[st.capital].x, s.g.cities[st.capital].y);
    let p = s.query(&Query::Plot { x: cx, y: cy, units: vec![] }).unwrap();
    assert_eq!(str_of(&p, "place"), format!("in {capital_name}"));
    let p = s.query(&Query::Plot { x: st.road_site.0, y: st.road_site.1, units: vec![] }).unwrap();
    assert!(str_of(&p, "place").starts_with("near "), "{p}");

    // The crews' other states.
    let g = &mut s.g;
    g.cities[st.city].crew_build = None;
    let want = if g.city_choose_crew_build_default(st.city).is_some() { "choosing" } else { "idle" };
    let crews = ffh_play::view::works::crews_json(g, st.city);
    assert_eq!(str_of(&crews, "state"), want);
    assert_eq!(crews.get("build"), Some(&Json::Null));
    g.cities[st.city].occupation_timer = 2;
    assert_eq!(str_of(&ffh_play::view::works::crews_json(g, st.city), "state"), "stopped");
}

#[test]
fn a_place_is_named_by_a_known_city() {
    let dir = common::TempDir::new("stage-works-place");
    let st = ffh_play::stage::works(&dir.0).expect("staged");
    let s = load(&st.save);
    let g = &s.g;
    let v = ffh_play::view::Viewer::new(g, s.human, false);
    let (cx, cy) = (g.cities[st.capital].x, g.cities[st.capital].y);
    let name = ffh_play::view::city_name(g, st.capital);
    assert_eq!(ffh_play::view::place(&v, cx, cy), Some(format!("in {name}")));
    let near = ffh_play::view::place(&v, st.capital_site.0, st.capital_site.1).expect("a place");
    assert!(near.starts_with("near "), "{near}");
    // A player that knows no city has no place to name.
    let mut s2 = load(&st.save);
    let g2 = &mut s2.g;
    let team = g2.players[s.human].team;
    for c in g2.cities.ids() {
        let q = g2.city_plot(c);
        g2.map.plots[q].revealed[team] = false;
    }
    let v2 = ffh_play::view::Viewer::new(&s2.g, s.human, false);
    assert_eq!(ffh_play::view::place(&v2, cx, cy), None);
}

/// No message the human receives in a short steady game names a plot by its coordinates (the
/// entries carry their plot for the client's "show on the map" instead).
#[test]
fn messages_carry_no_coordinates() {
    let ng = common::peaceful_game(3);
    let (mut s, mut bot) = common::bot_session(&ng, None);
    ffh_play::bot::run(&mut s, &mut bot, 40, |_, _| {});
    let texts: Vec<String> = s.messages().iter().map(|e| e.text.clone()).collect();
    assert!(!texts.is_empty(), "the game sent messages");
    for t in &texts {
        assert!(!has_coordinates(t), "{t}");
    }
    if let Ok(r) = s.query(&Query::Report) {
        for l in r.get("lines").and_then(Json::as_arr).map(|a| a.to_vec()).unwrap_or_default() {
            let l = l.as_str().unwrap_or_default().to_string();
            assert!(!has_coordinates(&l), "{l}");
        }
    }
}
