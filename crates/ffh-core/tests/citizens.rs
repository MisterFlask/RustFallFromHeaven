//! The citizens' governor (`governor.rs`) in a real city.
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_core::Idx;
use ffh_data::*;

const P: PlayerId = PlayerId(0);

/// A city on plain grassland, of a player that ignores food (as the Infernals do) or not.
fn city(ignores_food: bool) -> (Game, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    g.map = Map::new(d, &MapInitData { grid_w: 20, grid_h: 11, ..Default::default() }, g.num_players(), g.num_teams());
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, d.t("TERRAIN_GRASS"), false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    g.players[P].ignore_food = ignores_food;
    let c = g.player_init_city(P, 7, 5, true, true);
    g.city_change_extra_happiness(c, 20);
    g.city_set_population(c, 6);
    g.player_update_yield(P);
    g.city_assign_working_plots(c);
    (g, c)
}

/// No content citizen stands idle: with no tile to work and no slot to fill they are Citizens.
/// Bare grassland yields nothing to a player that ignores food, and a tile without a yield cannot
/// be worked.
#[test]
fn citizens_without_a_tile_or_a_slot_become_the_default_specialist() {
    let citizen = SpecialistType::from_usize(ffh_data::global().defines.default_specialist as usize);
    let (g, c) = city(true);
    assert_eq!((g.city_extra_specialists(c), g.cities[c].specialist_count[citizen]), (0, 6));
    let (g, c) = city(false);
    assert_eq!(g.city_extra_specialists(c), 0);
}
