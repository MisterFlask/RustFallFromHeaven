//! A player added to an existing team mid-game (the Mercurians of the Mercurian Gate): it has what
//! every member has of the team's techs and shared wonders, and loses only that; on situations
//! built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P0: PlayerId = PlayerId(0);

fn building(name: &str) -> BuildingType {
    ffh_data::global().t::<BuildingType>(name)
}

/// Two players on one grassland landmass, no barbarians, no units: player 0, the Bannor, has two
/// cities.
fn world() -> (Game, [CityId; 2]) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    for (slot, name) in ["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"].into_iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 60, grid_h: 16, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    let cities = [g.player_init_city(P0, 18, 7, true, true), g.player_init_city(P0, 30, 7, true, true)];
    for c in cities {
        g.city_set_population(c, 5);
    }
    (g, cities)
}

/// The Mercurians join player 0's team.
fn join(g: &mut Game) -> PlayerId {
    let team = g.players[P0].team;
    let (basium, mercurians) = (g.d.t::<LeaderHeadType>("LEADER_BASIUM"), g.d.t::<CivilizationType>("CIVILIZATION_MERCURIANS"));
    let m = g.add_player_advanced(Some(team), basium, mercurians);
    assert_eq!(g.players[m].team, team);
    m
}

/// The class counts of `b` agree with the cities, for `m` and for its team.
fn assert_class_counts(g: &Game, m: PlayerId, b: BuildingType) {
    let class = g.d.buildings[b].building_class_type.expect("a class");
    let count = |p: PlayerId| g.players[p].cities.iter().map(|&c| g.city_num_building(c, b)).sum::<i32>();
    let team = g.players[m].team;
    assert_eq!(g.players[m].building_class_count[class], count(m), "the player's count");
    let all: i32 = g.player_ids().filter(|&p| g.players[p].team == team).map(count).sum();
    assert_eq!(g.teams[team].building_class_count[class], all, "the team's count");
}

/// The wonder's city passes to the new member and dies there: nobody's count drops below zero, and
/// no free building is set in the dying city.
#[test]
fn a_shared_wonder_follows_its_city_to_a_new_member() {
    let (stones, monument) = (building("BUILDING_STANDING_STONES"), building("BUILDING_MONUMENT"));
    let (mut g, [_, gate]) = world();
    g.city_set_num_real_building(gate, stones, 1);
    let m = join(&mut g);
    assert_eq!(g.players[m].free_building_count[monument], 1);

    let plot = g.city_plot(gate);
    g.player_acquire_city(m, gate, false, true, true);
    let new = g.map.plots[plot].plot_city.expect("a city stands");
    assert_eq!((g.cities[new].owner, g.cities[new].num_real_building[stones]), (m, 1));
    assert_eq!(g.players[m].free_building_count[monument], 1);
    assert_class_counts(&g, m, monument);

    g.city_kill(new, true);
    assert_eq!(g.players[m].free_building_count[monument], 0);
    assert_class_counts(&g, m, monument);
}

/// The wonder stays the teammate's: the new member's city has the free building while it stands.
#[test]
fn a_new_member_has_the_free_building_of_a_shared_wonder_until_it_is_lost() {
    let (stones, monument) = (building("BUILDING_STANDING_STONES"), building("BUILDING_MONUMENT"));
    let (mut g, [home, _]) = world();
    g.city_set_num_real_building(home, stones, 1);
    let m = join(&mut g);
    let c = g.player_init_city(m, 42, 7, true, true);
    assert_eq!(g.cities[c].num_free_building[monument], 1);
    g.city_set_num_real_building(home, stones, 0);
    assert_eq!(g.players[m].free_building_count[monument], 0);
    assert_eq!(g.cities[c].num_free_building[monument], 0);
    assert_class_counts(&g, m, monument);
}

/// Two players of one civilization and leader, one on the team before its techs and wonders and
/// one after, have the same.
#[test]
fn a_late_member_has_what_an_early_one_has() {
    let (mut g, [home, _]) = world();
    let d = g.d;
    let team = g.players[P0].team;
    let early = join(&mut g);
    let trade_routes = g.players[early].trade_routes;

    for name in ["TECH_ARCHERY", "TECH_TRADE", "TECH_CURRENCY", "TECH_MEDICINE", "TECH_FUTURE_TECH", "TECH_FUTURE_TECH"] {
        g.team_set_has_tech(team, d.t::<TechType>(name), true, Some(P0), false, false);
    }
    let wonders = [
        "BUILDING_STANDING_STONES",
        "BUILDING_GUILD_OF_HAMMERS",
        "BUILDING_CATACOMB_LIBRALUS",
        "BUILDING_FORM_OF_THE_TITAN",
        "BUILDING_GREAT_LIGHTHOUSE",
        "BUILDING_HALL_OF_KINGS",
        "BUILDING_PILLAR_OF_CHAINS",
        "BUILDING_TEMPLE_OF_TEMPORENCE",
        "BUILDING_FIRST_HEARTH",
    ]
    .map(building);
    for b in wonders {
        g.city_set_num_real_building(home, b, 1);
    }
    let late = join(&mut g);

    let area = g.city_area(home);
    let techs = |g: &Game, p: PlayerId| {
        let pl = &g.players[p];
        [
            ("feature production", pl.feature_production_modifier),
            ("worker speed", pl.worker_speed_modifier),
            ("trade routes", pl.trade_routes),
            ("health", pl.extra_health),
            ("happiness", pl.extra_happiness),
            ("assets", pl.assets),
            ("power", pl.power),
            ("tech score", pl.tech_score),
        ]
    };
    let shared = |g: &Game, p: PlayerId| {
        let pl = &g.players[p];
        (
            pl.free_building_count.iter().copied().collect::<Vec<i32>>(),
            pl.specialist_extra_commerce,
            [
                ("experience", pl.free_experience),
                ("coastal trade routes", pl.coastal_trade_routes),
                ("war weariness", pl.war_weariness_modifier),
                ("building health", pl.building_good_health),
                ("area happiness", g.map.areas[area].building_happiness[p]),
            ],
        )
    };
    assert_eq!(g.players[early].trade_routes, trade_routes + 2, "Trade and Currency");
    assert_eq!(techs(&g, late), techs(&g, early));
    assert_eq!(shared(&g, late), shared(&g, early));
    assert_eq!(shared(&g, late).2.map(|(_, n)| n != 0), [true; 5], "each wonder is felt");

    for b in wonders {
        g.city_set_num_real_building(home, b, 0);
    }
    assert_eq!(shared(&g, late), shared(&g, early));
    assert!(g.players[late].free_building_count.iter().all(|&n| n == 0));
    assert_eq!(g.players[late].coastal_trade_routes, 0);
}
