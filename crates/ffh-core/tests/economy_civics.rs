//! The Economy civics (docs/PORTING.md, "The Economy civics each have one use"): one Bannor city.
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P: PlayerId = PlayerId(0);

fn adopt(g: &mut Game, name: &str) {
    let civic = g.d.t::<CivicType>(name);
    g.player_set_civics(P, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
}

fn city() -> (Game, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.players[0].civ = Some(d.t("CIVILIZATION_BANNOR"));
    setup.players[0].leader = Some(d.t("LEADER_SABATHIEL"));
    let mut g = Game::new(d, setup);
    g.game_init();
    let u = g.players[P].units[0];
    let (x, y) = (g.units[u].x, g.units[u].y);
    let c = g.player_init_city(P, x, y, true, true);
    g.city_set_population(c, 4);
    (g, c)
}

#[test]
fn agrarianism_halves_the_food_to_grow_and_the_store_with_it() {
    let (mut g, c) = city();
    let (full, food) = (g.city_growth_threshold(c), g.city_yield_rate(c, YieldType::YIELD_FOOD));
    g.cities[c].food = full * 3 / 4;
    adopt(&mut g, "CIVIC_AGRARIANISM");
    assert_eq!(g.city_growth_threshold(c), full / 2);
    assert!(g.cities[c].food < g.city_growth_threshold(c), "the change of civics grows no city");
    assert!((g.cities[c].food - full * 3 / 8).abs() <= 1);
    assert_eq!(g.city_yield_rate(c, YieldType::YIELD_FOOD), food, "farms are as they were");
    adopt(&mut g, "CIVIC_DECENTRALIZATION");
    assert_eq!(g.city_growth_threshold(c), full);
    assert!((g.cities[c].food - full * 3 / 4).abs() <= 2);
}

#[test]
fn mercantilism_feeds_cheers_and_opens_a_slot_of_each_type() {
    let (mut g, c) = city();
    let d = g.d;
    let slots = |g: &Game| d.specialists.keys().map(|s| g.city_specialist_slots(c, s)).collect::<Vec<_>>();
    let (food, happy, before) = (g.city_yield_rate(c, YieldType::YIELD_FOOD), g.city_happy_level(c), slots(&g));
    adopt(&mut g, "CIVIC_MERCANTILISM");
    assert_eq!(g.city_yield_rate(c, YieldType::YIELD_FOOD), food + 4);
    assert_eq!(g.city_happy_level(c), happy + 2);
    let sage = d.t::<SpecialistType>("SPECIALIST_SCIENTIST");
    for (s, (was, now)) in d.specialists.keys().zip(before.iter().zip(slots(&g))) {
        let earns = d.specialists[s].great_people_unit_class.is_some();
        assert_eq!(now - was, i32::from(earns), "{}", d.specialists[s].base.type_);
    }
    // A specialist in the civic's slot leaves it with the civic.
    g.city_change_specialist_count(c, sage, 1);
    assert!(g.city_is_specialist_valid(c, sage, 0) && !g.city_is_specialist_valid(c, sage, 1));
    adopt(&mut g, "CIVIC_DECENTRALIZATION");
    assert_eq!(slots(&g), before);
    g.city_assign_working_plots(c);
    assert_eq!(g.cities[c].specialist_count[sage], 0);
}

#[test]
fn conquest_speeds_soldiers_and_leaves_the_food() {
    let (mut g, c) = city();
    let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
    let was = g.players[P].military_production_modifier;
    adopt(&mut g, "CIVIC_CONQUEST");
    assert_eq!(g.players[P].military_production_modifier, was + 25);
    assert!(!g.city_is_food_production_unit(c, warrior));
}
