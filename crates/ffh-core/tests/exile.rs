//! The Exile trait (`capital_golden_age_civilizations`): conquering the capital of a named
//! civilization starts a golden age, once a game for each; on a situation built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

const DECIUS: PlayerId = PlayerId(0);

/// Decius of the Malakim and a player of each of `rivals`, at war with him, on one grassland
/// landmass without barbarians or units; everyone has a capital and a second city.
fn world(rivals: &[&str]) -> (Game, Vec<[CityId; 2]>) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, rivals.len() + 1, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let decius = d.t::<LeaderHeadType>("LEADER_DECIUS");
    setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_MALAKIM"));
    setup.players[0].leader = Some(decius);
    for (slot, name) in (1..).zip(rivals) {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = d.leader_heads.keys().find(|&l| l != decius && d.civilizations[civ].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 60, grid_h: 20, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    let mut cities = Vec::new();
    for i in 0..=rivals.len() {
        let p = PlayerId(i as _);
        let x = 5 + 10 * i as i32;
        let two = [g.player_init_city(p, x, 5, true, true), g.player_init_city(p, x, 14, true, true)];
        assert!(g.city_is_capital(two[0]) && !g.city_is_capital(two[1]));
        cities.push(two);
        if p != DECIUS {
            let (ours, theirs) = (g.players[DECIUS].team, g.players[p].team);
            g.team_meet(ours, theirs, false);
        }
    }
    (g, cities)
}

#[test]
fn each_named_capital_gives_one_golden_age() {
    let (mut g, cities) = world(&["CIVILIZATION_BANNOR", "CIVILIZATION_CALABIM", "CIVILIZATION_ELOHIM"]);
    let civ = |n: &str| g.d.t::<CivilizationType>(n);
    let (bannor, calabim) = (civ("CIVILIZATION_BANNOR"), civ("CIVILIZATION_CALABIM"));
    let length = g.player_get_golden_age_length(DECIUS);
    assert!(length > 0);
    let turns = |g: &Game| g.players[DECIUS].golden_age_turns;

    // A city that is no capital, then the capital, then the capital that replaced it.
    g.player_acquire_city(DECIUS, cities[1][1], true, false, true);
    assert_eq!(turns(&g), 0, "no capital");
    let third = g.player_init_city(PlayerId(1), 15, 9, true, true);
    assert_eq!(g.player_capital_golden_age(DECIUS, cities[1][0]), Some(bannor));
    g.player_acquire_city(DECIUS, cities[1][0], true, false, true);
    assert_eq!(turns(&g), length, "the Bannor capital");
    assert!(g.city_is_capital(third));
    g.player_acquire_city(DECIUS, third, true, false, true);
    assert_eq!(turns(&g), length, "once for the Bannor");

    // A second one adds to the first; another civilization's gives none.
    g.player_acquire_city(DECIUS, cities[2][0], true, false, true);
    assert_eq!(turns(&g), 2 * length, "the Calabim capital");
    g.player_acquire_city(DECIUS, cities[3][0], true, false, true);
    assert_eq!(turns(&g), 2 * length, "the Elohim capital");
    assert_eq!(g.players[DECIUS].capitals_claimed.0, [bannor, calabim]);

    let h = Game::load(g.d, &g.save()).expect("loads");
    assert_eq!(h.players[DECIUS].capitals_claimed, g.players[DECIUS].capitals_claimed);
}

#[test]
fn only_a_conquest_by_an_exile_counts() {
    // His own civilization counts under another leader; a trade is no conquest.
    let (mut g, cities) = world(&["CIVILIZATION_MALAKIM", "CIVILIZATION_BANNOR"]);
    g.player_acquire_city(DECIUS, cities[2][0], false, true, true);
    assert_eq!(g.players[DECIUS].golden_age_turns, 0, "traded");
    assert!(g.player_capital_golden_age(DECIUS, cities[1][0]).is_some());
    // Another leader gains nothing by taking his.
    assert_eq!(g.player_capital_golden_age(PlayerId(2), cities[0][0]), None);
    g.player_acquire_city(DECIUS, cities[1][0], true, false, true);
    assert_eq!(g.players[DECIUS].golden_age_turns, g.player_get_golden_age_length(DECIUS));
}
