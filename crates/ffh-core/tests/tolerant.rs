//! The Tolerant trait (`assimilation`): a captured city builds and trains as its founder's
//! civilization does, keeps its founder's version of its buildings, gets that version of the free
//! ones, and widens what its owner can field; on situations built by hand.

use ffh_core::city::refusal::CreateRefusal;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

fn building(name: &str) -> BuildingType {
    ffh_data::global().t::<BuildingType>(name)
}

/// Two players on one grassland landmass, no barbarians, no units: player 0, of `civ0`, without a
/// city, and player 1, of `civ1`, with two. Their leaders are their civilizations' first.
fn world(civ0: &str, civ1: &str) -> (Game, [CityId; 2]) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    for (slot, name) in [civ0, civ1].into_iter().enumerate() {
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
    let (t0, t1) = (g.players[P0].team, g.players[P1].team);
    g.team_meet(t0, t1, false);
    let cities = [g.player_init_city(P1, 18, 7, true, true), g.player_init_city(P1, 30, 7, true, true)];
    for c in cities {
        g.city_set_population(c, 5);
    }
    (g, cities)
}

/// Player 0 gets city `c` by trade (no building is lost to chance); the new city.
fn hand_over(g: &mut Game, c: CityId) -> CityId {
    let plot = g.city_plot(c);
    g.player_acquire_city(P0, c, false, true, true);
    let new = g.map.plots[plot].plot_city.expect("a city stands");
    assert_eq!(g.cities[new].owner, P0);
    new
}

#[test]
fn a_tolerant_leaders_captured_city_keeps_its_founders_buildings() {
    let (arena, yard) = (building("BUILDING_ARENA"), building("BUILDING_TRAINING_YARD"));
    for (civ, tolerant) in [("CIVILIZATION_ELOHIM", true), ("CIVILIZATION_BANNOR", false)] {
        let (mut g, cities) = world(civ, "CIVILIZATION_BALSERAPHS");
        assert_eq!(g.players[P0].assimilation, tolerant, "{civ}");
        g.city_set_num_real_building(cities[1], arena, 1);
        let c = hand_over(&mut g, cities[1]);
        let stands = |b: BuildingType| g.cities[c].num_real_building[b];
        // One building of the class, the version the city could build.
        assert_eq!((stands(arena), stands(yard)), if tolerant { (1, 0) } else { (0, 1) }, "{civ}");
    }
}

/// The palace is the exception: `player_find_new_capital` looks for the owner's.
#[test]
fn a_captured_palace_becomes_the_owners() {
    let (mut g, cities) = world("CIVILIZATION_ELOHIM", "CIVILIZATION_BALSERAPHS");
    let (theirs, ours) = (building("BUILDING_PALACE_BALSERAPHS"), building("BUILDING_PALACE_ELOHIM"));
    g.city_set_num_real_building(cities[0], theirs, 1);
    let c = hand_over(&mut g, cities[0]);
    assert_eq!((g.cities[c].num_real_building[theirs], g.cities[c].num_real_building[ours]), (0, 1));
}

#[test]
fn free_buildings_are_the_citys_version_and_all_go() {
    let (forge, smithy) = (building("BUILDING_FORGE"), building("BUILDING_DWARVEN_SMITHY"));
    let (mut g, cities) = world("CIVILIZATION_ELOHIM", "CIVILIZATION_KHAZAD");
    let home = g.player_init_city(P0, 3, 7, true, true);
    let first = hand_over(&mut g, cities[0]);
    g.player_change_free_building_count(P0, forge, 1);
    // The second city comes while the forge is already free.
    let second = hand_over(&mut g, cities[1]);
    let free = |g: &Game, c: CityId| (g.cities[c].num_free_building[forge], g.cities[c].num_free_building[smithy]);
    assert_eq!(free(&g, home), (1, 0));
    assert_eq!(free(&g, first), (0, 1), "the founder's version");
    assert_eq!(free(&g, second), (0, 1), "the founder's version, in a city taken later");
    g.player_change_free_building_count(P0, forge, -1);
    for c in [home, first, second] {
        assert_eq!(free(&g, c), (0, 0));
    }
}

/// The Clan has no Mage Guild: its city still gets the free one, and loses it with the wonder.
#[test]
fn a_free_building_the_founder_lacks_is_taken_back() {
    let guild = building("BUILDING_MAGE_GUILD");
    let (mut g, cities) = world("CIVILIZATION_ELOHIM", "CIVILIZATION_CLAN_OF_EMBERS");
    let c = hand_over(&mut g, cities[1]);
    g.player_change_free_building_count(P0, guild, 1);
    assert_eq!(g.cities[c].num_free_building[guild], 1);
    g.player_change_free_building_count(P0, guild, -1);
    assert_eq!(g.cities[c].num_free_building[guild], 0);
}

#[test]
fn a_player_offers_its_captured_cities_units_but_not_their_heroes() {
    let (mut g, cities) = world("CIVILIZATION_ELOHIM", "CIVILIZATION_CALABIM");
    let d = g.d;
    let unit = |name: &str| d.t::<UnitType>(name);
    g.player_init_city(P0, 3, 7, true, true);
    assert!(g.player_offers_unit(P0, unit("UNIT_CHAMPION")) && !g.player_offers_unit(P0, unit("UNIT_VAMPIRE")));
    assert!(g.player_offers_unit(P1, unit("UNIT_LOSHA")), "the Calabim's hero");
    let c = hand_over(&mut g, cities[1]);
    assert!(g.player_offers_unit(P0, unit("UNIT_CHAMPION")) && g.player_offers_unit(P0, unit("UNIT_VAMPIRE")));
    assert!(!g.player_offers_unit(P0, unit("UNIT_LOSHA")), "heroes stay their civilization's");
    g.cities[c].outpost = true;
    assert!(!g.player_offers_unit(P0, unit("UNIT_VAMPIRE")), "an outpost trains nothing");
    g.cities[c].outpost = false;
    g.players[P0].assimilation = false;
    assert!(!g.player_offers_unit(P0, unit("UNIT_VAMPIRE")), "only a Tolerant leader");
}

/// A world ritual is its player's, who casts the spell it brings: a captured city builds its
/// owner's, never its founder's. Every other project of a civilization follows the city.
#[test]
fn a_captured_city_builds_its_owners_world_ritual() {
    let (mut g, cities) = world("CIVILIZATION_ELOHIM", "CIVILIZATION_KHAZAD");
    let d = g.d;
    let c = hand_over(&mut g, cities[1]);
    let khazad = d.t::<CivilizationType>("CIVILIZATION_KHAZAD");
    assert_eq!(g.city_civilization_type(c), khazad);
    let (delve, sanctuary) = (d.t::<ProjectType>("PROJECT_RITUAL_THE_DELVE"), d.t::<ProjectType>("PROJECT_RITUAL_SANCTUARY"));
    let team = g.players[P0].team;
    g.team_set_has_tech(team, d.projects[delve].tech_prereq.expect("a tech"), true, Some(P0), false, false);
    assert_eq!(g.city_create_refusal(c, delve, false, false), Some(CreateRefusal::PrereqCiv(khazad)));
    assert_eq!(g.city_create_refusal(c, sanctuary, false, false), None);
    let other = d.projects.keys().find(|&pr| d.projects[pr].prereq_civilization.is_some() && !d.projects[pr].world_ritual).expect("a civilization's own project");
    assert_eq!(g.city_project_civilization(c, other), khazad);
}
