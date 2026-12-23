//! The world the spells of this directory are cast in.

use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::{CityId, Game, GameSetup, PlayerId};
use ffh_data::*;

pub const US: PlayerId = PlayerId(0);

/// A 12x10 grassland with a city of player 0 (`civ`) at (5, 5) and no unit; the log on.
pub fn world(civ: &str) -> (Game, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let civ = d.t::<CivilizationType>(civ);
    setup.players[0].civ = Some(civ);
    setup.players[0].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    let mut g = Game::new(d, setup);
    g.map_script = std::sync::Arc::new(FractalMapScript::default());
    g.game_init();
    for u in g.units.iter().map(|(u, _)| u).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    g.map = Map::new(g.d, &MapInitData { grid_w: 12, grid_h: 10, ..Default::default() }, g.num_players(), g.num_teams());
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, g.d.t::<TerrainType>("TERRAIN_GRASS"), false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let c = g.player_init_city(US, 5, 5, true, true);
    g.log.enabled = true;
    g.log.entries.clear();
    (g, c)
}
