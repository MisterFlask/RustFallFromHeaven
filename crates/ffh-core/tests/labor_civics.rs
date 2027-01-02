//! The Labor civics and Conquest's price (docs/PORTING.md, "The Labor civics each have one use"): one
//! Bannor city.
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
    (g, c)
}

/// What a building and a ritual gain over the city's own modifiers: [a Library, a world wonder, the
/// Tower of Mastery (a national wonder), a ritual].
fn modifiers(g: &Game, c: CityId) -> [i32; 4] {
    let b = |name: &str| g.city_production_modifier_building(c, g.d.t(name));
    [b("BUILDING_LIBRARY"), b("BUILDING_GREAT_LIBRARY"), b("BUILDING_TOWER_OF_MASTERY"), g.city_production_modifier_project(c, g.d.t("PROJECT_GENESIS"))]
}

#[test]
fn arete_speeds_wonders_and_rituals_and_conquest_slows_what_is_no_soldier() {
    let (mut g, c) = city();
    let was = modifiers(&g, c);
    let more = |g: &Game| {
        let now = modifiers(g, c);
        [0, 1, 2, 3].map(|i| now[i] - was[i])
    };
    adopt(&mut g, "CIVIC_ARETE");
    assert_eq!(more(&g), [0, 40, 40, 40]);
    adopt(&mut g, "CIVIC_CONQUEST");
    assert_eq!(more(&g), [-25, 15, 15, 15]);
    adopt(&mut g, "CIVIC_TRIBALISM");
    assert_eq!(more(&g), [-25; 4]);
    // The city makes a building at 75% of its production.
    g.city_set_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 40);
    let library = g.d.t::<BuildingType>("BUILDING_LIBRARY");
    let m = g.city_production_modifier_building(c, library);
    assert_eq!(g.city_production_difference(c, 100, 0, m, false, false), 40 * g.city_base_yield_rate_modifier(c, YieldType::YIELD_PRODUCTION, -25) / 100);
}

#[test]
fn guilds_pays_for_each_of_its_buildings() {
    let (mut g, c) = city();
    let d = g.d;
    let output = |g: &Game| (g.cities[c].base_yield_rate, g.cities[c].building_commerce[0]);
    let more = |a: ([i32; 3], i32), b: ([i32; 3], i32)| (b.0[1] - a.0[1], b.1 - a.1);
    g.city_set_num_real_building(c, d.t("BUILDING_MARKET"), 1);
    g.city_set_num_real_building(c, d.t("BUILDING_LIBRARY"), 1);
    let was = output(&g);
    adopt(&mut g, "CIVIC_GUILDS");
    assert_eq!(more(was, output(&g)), (2, 2), "the Market");
    g.city_set_num_real_building(c, d.t("BUILDING_INN"), 1);
    assert_eq!(more(was, output(&g)), (4, 4), "an Inn built under it");
    g.city_set_num_real_building(c, d.t("BUILDING_MARKET"), 0);
    g.city_set_num_real_building(c, d.t("BUILDING_MARKET"), 1);
    assert_eq!(more(was, output(&g)), (4, 4));
    adopt(&mut g, "CIVIC_TRIBALISM");
    assert_eq!(more(was, output(&g)), (0, 0));
}

#[test]
fn caste_system_works_the_farms() {
    let (mut g, c) = city();
    let (farm, mine) = (g.d.t::<ImprovementType>("IMPROVEMENT_FARM"), g.d.t::<ImprovementType>("IMPROVEMENT_MINE"));
    let was = g.city_total_great_people_rate_modifier(c);
    adopt(&mut g, "CIVIC_CASTE_SYSTEM");
    assert_eq!(g.players[P].improvement_yield_change[farm], [0, 1, 0]);
    assert_eq!(g.city_total_great_people_rate_modifier(c), (was - 50).max(0));
    adopt(&mut g, "CIVIC_ARETE");
    assert_eq!((g.players[P].improvement_yield_change[farm], g.players[P].improvement_yield_change[mine]), ([0, 0, 0], [0, 2, 0]));
}

/// Rushes with population leave the city one unhappiness between them, from the latest; what a spell
/// adds still stacks.
#[test]
fn the_unhappiness_of_rushes_does_not_stack() {
    let (mut g, c) = city();
    let d = g.d;
    let pop = d.t::<HurryType>("HURRY_POPULATION");
    adopt(&mut g, "CIVIC_SLAVERY");
    let length = g.city_hurry_anger_length(c, pop);
    let mut rush = |g: &mut Game| {
        g.city_set_population(c, 12);
        let warrior = d.t::<UnitType>("UNIT_WARRIOR");
        g.cities[c].unit_production[warrior] = 0;
        g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), -1, false, false, false, true);
        let (spent, made) = (g.city_hurry_population(c, pop), g.city_hurry_production(c, pop));
        assert!(g.city_can_hurry(c, pop, false), "{spent} of {} for {made}", g.cities[c].population);
        // (A third less: nothing was made of it yet.)
        assert_eq!(made, spent * g.at_hurry_speed(45) * 100 / (100 + d.defines.new_hurry_modifier), "{made} for {spent}");
        g.city_hurry(c, pop);
        assert_eq!(g.cities[c].population, 12 - spent);
        g.city_pop_order(c, 0, false, false);
    };
    for left in [0, length - 3, length] {
        g.cities[c].hurry_anger_timer = left;
        rush(&mut g);
        assert_eq!(g.cities[c].hurry_anger_timer, length, "{left}");
        assert_eq!(g.city_hurry_percent_anger(c, 0) * g.cities[c].population / d.defines.percent_anger_divisor, 1);
    }
    g.city_change_hurry_anger_timer(c, 2 * length);
    rush(&mut g);
    assert_eq!(g.cities[c].hurry_anger_timer, 3 * length);
}
