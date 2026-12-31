//! The city query's specialists (docs/HUMAN.md, `city {city}`): what one of each type gives in
//! that city, and the city's commerce by its sources, with the owner's extras and the city perks.

use ffh_core::city::specialties::{CULTURE, RELIGIONS, SAGES};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::json::Json;
use ffh_play::view::{self, Viewer};

const H: PlayerId = PlayerId(0);

/// A duel map after `game_init` with player 0's first city, the starting units gone.
fn game() -> (Game, CityId) {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
    g.game_init();
    let u = g.players[H].units[0];
    let (x, y) = (g.units[u].x, g.units[u].y);
    for u in g.players[H].units.clone() {
        g.unit_kill(u, false, None);
    }
    let c = g.player_init_city(H, x, y, true, true);
    g.cities[c].specialty = None;
    (g, c)
}

fn int(j: &Json, key: &str) -> i64 {
    j.get(key).and_then(Json::as_i64).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

/// The entry of `list` in the city query whose `key` is `id`.
fn entry(g: &Game, c: CityId, list: &str, key: &str, id: usize) -> Json {
    let q = view::city::city(&Viewer::new(g, H, false), c).unwrap();
    let all = q.get(list).and_then(Json::as_arr).unwrap_or_else(|| panic!("`{list}` in {q}"));
    all.iter().find(|j| int(j, key) == id as i64).cloned().expect("an entry")
}

#[test]
fn a_specialists_row_gives_its_output_in_the_city() {
    let (mut g, c) = game();
    let citizen = g.d.t::<SpecialistType>("SPECIALIST_CITIZEN");
    let commerce = |g: &Game, k: CommerceType| entry(g, c, "specialists", "specialist", citizen.idx()).get("commerces").and_then(Json::as_arr).expect("commerces")[k.idx()].as_i64().unwrap();
    let (research, culture) = (CommerceType::COMMERCE_RESEARCH, CommerceType::COMMERCE_CULTURE);
    let (r, k) = (commerce(&g, research), commerce(&g, culture));
    g.players[H].specialist_extra_commerce[research.idx()] += 1;
    g.players[H].specialist_extra_commerce[culture.idx()] += 2;
    assert_eq!((commerce(&g, research), commerce(&g, culture)), (r + 1, k + 2), "a civic's extras");
    g.cities[c].specialty = Some(SAGES);
    assert_eq!((commerce(&g, research), commerce(&g, culture)), (r + 3, k + 2), "the Sages perk");
}

#[test]
fn the_commerce_parts_count_the_city_perks() {
    let (mut g, c) = game();
    let d = g.d;
    let sage = d.t::<SpecialistType>("SPECIALIST_SCIENTIST");
    g.city_change_free_specialist_count(c, sage, 6);
    let order = d.t::<ReligionType>("RELIGION_THE_ORDER");
    g.city_set_has_religion(c, order, true, false, false);
    let part = |g: &Game, k: CommerceType, key: &str| int(&entry(g, c, "commerces", "commerce", k.idx()), key);
    let (gold, research, culture) = (CommerceType::COMMERCE_GOLD, CommerceType::COMMERCE_RESEARCH, CommerceType::COMMERCE_CULTURE);
    let n: i64 = d.specialists.keys().map(|s| (g.cities[c].specialist_count[s] + g.cities[c].free_specialist_count[s]) as i64).sum();
    let religions = g.city_religion_count(c) as i64;
    assert!(n >= 6 && religions >= 1);
    let (r, k, m) = (part(&g, research, "specialists"), part(&g, culture, "religions"), part(&g, gold, "religions"));
    g.cities[c].specialty = Some(SAGES);
    assert_eq!(part(&g, research, "specialists"), r + 2 * n);
    g.cities[c].specialty = Some(RELIGIONS);
    assert_eq!((part(&g, culture, "religions"), part(&g, gold, "religions")), (k + 3 * religions, m + 3 * religions));
    assert_eq!(part(&g, culture, "perk_percent"), 100);
    g.cities[c].specialty = Some(CULTURE);
    assert_eq!((part(&g, culture, "perk_percent"), part(&g, research, "perk_percent")), (150, 100));
}

/// The Amurites' studying casters are a part of the city's research of their own.
#[test]
fn the_research_parts_count_the_casters() {
    let (mut g, c) = game();
    let d = g.d;
    g.setup.players[H.idx()].civ = Some(d.t::<CivilizationType>("CIVILIZATION_AMURITES"));
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    let part = |g: &Game, key: &str| int(&entry(g, c, "commerces", "commerce", CommerceType::COMMERCE_RESEARCH.idx()), key);
    let (casters, rate) = (part(&g, "casters"), part(&g, "rate"));
    g.player_init_unit(H, d.t::<UnitType>("UNIT_ADEPT"), x, y, None, None);
    assert_eq!(part(&g, "casters"), casters + 3);
    assert!(part(&g, "rate") >= rate + 3);
}
