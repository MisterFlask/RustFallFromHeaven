//! Test fixtures shared by the modules' unit tests.

use std::sync::Arc;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// Removes every city's guards (docs/SIEGES.md), for tests about a city's other defenders.
pub(crate) fn remove_guards(g: &mut Game) {
    for c in g.cities.ids() {
        g.city_remove_guards(c);
    }
}

/// One block of grassland (x 2..=17, y 3..=8) in an ocean, revealed to every player: a fresh
/// two-player AI game whose starting units are gone (as `tests/magic.rs`).
pub(crate) fn one_landmass_game(seed: u32) -> Game {
    one_landmass_game_with(seed, &[])
}

/// [`one_landmass_game`] with the first players' civilizations given (each with its first
/// leader).
pub(crate) fn one_landmass_game_with(seed: u32, civs: &[&str]) -> Game {
    landmass_game(seed, 2, civs)
}

/// [`one_landmass_game`] with `players` players.
pub(crate) fn one_landmass_game_of(seed: u32, players: usize) -> Game {
    landmass_game(seed, players, &[])
}

fn landmass_game(seed: u32, players: usize, civs: &[&str]) -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, players, "WORLDSIZE_DUEL", seed);
    for (slot, name) in civs.iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    g.map_script = Arc::new(FractalMapScript::default());
    let ai = crate::ai_controller();
    for p in g.player_ids() {
        g.controllers[p] = ai.clone();
    }
    g.autorun = true;
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    // The starting squads' armies and squads go with them (docs/START.md).
    for p in g.player_ids() {
        g.player_army_sync(p);
        g.player_squad_sync(p);
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 20, grid_h: 12, ..Default::default() }, np, nt);
    let (grass, coast) = (d.t::<TerrainType>("TERRAIN_GRASS"), d.t::<TerrainType>("TERRAIN_COAST"));
    for p in g.map.plot_ids() {
        let (x, y) = g.map.xy(p);
        let land = (3..=8).contains(&y) && (2..=17).contains(&x);
        g.plot_set_plot_type(p, if land { PlotType::PLOT_LAND } else { PlotType::PLOT_OCEAN }, false);
        g.plot_set_terrain_type(p, if land { grass } else { coast }, false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    for t in g.team_ids() {
        for p in g.map.plot_ids() {
            g.plot_set_revealed(p, t, true, false, None, false);
        }
    }
    g.update_plot_groups();
    g
}

/// All land plains, and player `p` in no need of food: every land plot a city may stand on is a site
/// (`player_ai_found_value` calls bare grassland or plains bad for a player that eats). Its income
/// keeps the lowest value it settles for (`player_ai_min_found_value`) at the standard one.
pub(crate) fn plains_are_sites(g: &mut Game, p: PlayerId) {
    for q in g.map.plot_ids().collect::<Vec<_>>() {
        if !g.plot_is_water(q) {
            g.plot_set_terrain_type(q, g.d.t("TERRAIN_PLAINS"), false);
        }
    }
    g.players[p].ignore_food = true;
    g.players[p].gold_per_turn = 100;
}

/// Lets a city stand only on the land where `free` (x, y) holds: a permanent improvement on the
/// rest, which stops no unit.
pub(crate) fn cities_only_where(g: &mut Game, free: impl Fn(i32, i32) -> bool) {
    let bones = g.d.t::<ImprovementType>("IMPROVEMENT_MONSTER_SKELETON");
    for q in g.map.plot_ids().collect::<Vec<_>>() {
        if !g.plot_is_water(q) {
            let (x, y) = g.map.xy(q);
            g.map.plots[q].improvement_type = if free(x, y) { None } else { Some(bones) };
        }
    }
}

/// [`one_landmass_game`] with player 0 a Tolerant leader (the Elohim) of two cities: its capital
/// and one founded by `founder`, as if captured, in this order.
pub(crate) fn tolerant_game(seed: u32, founder: &str) -> (Game, CityId, CityId) {
    let mut g = one_landmass_game_with(seed, &["CIVILIZATION_ELOHIM"]);
    let p = PlayerId(0);
    let home = g.player_init_city(p, 4, 5, true, true);
    let captured = g.player_init_city(p, 12, 5, true, true);
    g.players[p].assimilation = true;
    g.cities[captured].civ = Some(g.d.t::<CivilizationType>(founder));
    (g, home, captured)
}

/// Makes the land of column `x` `them`'s, from coast to coast, between `us` and the land behind it:
/// under open borders (`open`), or behind closed ones and unrevealed, where a flood still offers what
/// lies beyond though the rules find no way there.
pub(crate) fn foreign_strip(g: &mut Game, us: PlayerId, them: PlayerId, x: i32, open: bool) {
    let (a, b) = (g.players[us].team, g.players[them].team);
    g.teams[a].open_borders[b] = open;
    g.teams[b].open_borders[a] = open;
    for q in g.map.plot_ids().collect::<Vec<_>>() {
        if g.map.xy(q).0 == x && !g.plot_is_water(q) {
            g.map.plots[q].owner = Some(them);
            g.plot_set_revealed(q, a, open, false, None, false);
        }
    }
}

/// [`one_landmass_game_of`] three players, all seen: `us` (0) with a city at x = 3 and every technology,
/// `enemy` (1) with a weak city at x = 15, and between them the land of column x = 8, the third player's
/// ([`foreign_strip`], under open borders or not). Returns the game, `us`, `enemy`, and the third.
pub(crate) fn neighbour_behind_a_strip(open: bool) -> (Game, PlayerId, PlayerId, PlayerId) {
    let mut g = one_landmass_game_of(19, 3);
    let (us, enemy, third) = (PlayerId(0), PlayerId(1), PlayerId(2));
    g.player_init_city(us, 3, 5, true, true);
    g.player_init_city(enemy, 15, 5, true, true);
    remove_guards(&mut g);
    g.player_init_unit(enemy, g.d.t("UNIT_SCOUT"), 15, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
    let team = g.players[us].team;
    let d = g.d;
    for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
        g.team_set_has_tech(team, tech, true, Some(us), false, false);
    }
    for o in [enemy, third] {
        let ot = g.players[o].team;
        g.team_meet(team, ot, false);
    }
    foreign_strip(&mut g, us, third, 8, open);
    for q in g.map.plot_ids() {
        g.plot_set_revealed(q, team, true, false, None, false);
    }
    (g, us, enemy, third)
}

/// Turns the land of column `x` to peaks that `us` has not seen, from coast to coast: a flood still
/// offers what lies beyond, and no land unit has a way there.
pub(crate) fn hidden_peaks(g: &mut Game, us: PlayerId, x: i32) {
    let team = g.players[us].team;
    let column: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| g.map.xy(q).0 == x && !g.plot_is_water(q)).collect();
    for &q in &column {
        g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
    }
    // (After the last of them: a change of the ground shows what stands near it anew.)
    for &q in &column {
        g.plot_set_revealed(q, team, false, false, None, false);
    }
}

/// Ice on all the water of the columns x = 0 and x = 10 of a [`two_landmass_game`] (`ice`), or off it
/// again: the water round the western landmass and that round the eastern one are cut off from each
/// other.
pub(crate) fn cut_sea(g: &mut Game, ice: bool) {
    let feature = ice.then(|| g.d.t::<FeatureType>("FEATURE_ICE"));
    for q in g.map.plot_ids().collect::<Vec<_>>() {
        if g.plot_is_water(q) && matches!(g.map.xy(q).0, 0 | 10) {
            g.plot_set_feature_type(q, feature);
        }
    }
}

/// [`one_landmass_game`] with the column x = 10 turned to coast: two landmasses, x 2..=9 and
/// x 11..=17 (y 3..=8), in one sea.
pub(crate) fn two_landmass_game(seed: u32) -> Game {
    two_landmass_game_with(seed, &[])
}

/// A [`two_landmass_game`] whose strait is three plots wide (x 9..=11), ice between its shores but for
/// an island at (10, 5) (open water north and south of the landmasses), all of it seen by player 0, who has Sailing and has its turn.
pub(crate) fn island_in_the_strait(seed: u32) -> Game {
    let mut g = two_landmass_game(seed);
    let (coast, ice, sailing) = (g.d.t::<TerrainType>("TERRAIN_COAST"), g.d.t::<FeatureType>("FEATURE_ICE"), g.d.t::<TechType>("TECH_SAILING"));
    for y in 3..=8 {
        for x in [9, 11] {
            let q = g.map.plot_xy(x, y).unwrap();
            g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
            g.plot_set_terrain_type(q, coast, false);
        }
    }
    let island = g.map.plot_xy(10, 5).unwrap();
    g.plot_set_plot_type(island, PlotType::PLOT_LAND, false);
    g.plot_set_terrain_type(island, g.d.t("TERRAIN_GRASS"), false);
    for q in g.map.plot_ids().collect::<Vec<_>>() {
        if g.map.xy(q).0 == 10 && (3..=8).contains(&g.map.xy(q).1) && q != island {
            g.plot_set_feature_type(q, Some(ice));
        }
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let us = PlayerId(0);
    let team = g.players[us].team;
    g.team_set_has_tech(team, sailing, true, Some(us), false, false);
    for q in g.map.plot_ids().collect::<Vec<_>>() {
        g.plot_set_revealed(q, team, true, false, None, false);
    }
    g.players[us].turn_active = true;
    g
}

/// [`two_landmass_game`] with the first players' civilizations given.
pub(crate) fn two_landmass_game_with(seed: u32, civs: &[&str]) -> Game {
    let mut g = one_landmass_game_with(seed, civs);
    let coast = g.d.t::<TerrainType>("TERRAIN_COAST");
    for y in 3..=8 {
        let p = g.map.plot_xy(10, y).unwrap();
        g.plot_set_plot_type(p, PlotType::PLOT_OCEAN, false);
        g.plot_set_terrain_type(p, coast, false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    g
}

/// The same game again (saved and loaded, with its controllers), to try two things from one position.
pub fn copy_of(g: &Game) -> Game {
    let mut c = Game::load(g.d, &g.save()).expect("a saved game loads");
    c.controllers = g.controllers.clone();
    c
}
