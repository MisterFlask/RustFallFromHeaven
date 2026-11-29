//! The raid war (docs/RAIDS.md, section 13) and a vassal formed of a player's own cities
//! (docs/VASSALS.md, section 4): the vassal joins its master's raid war as a raid war, and the
//! harness's invariants hold; on a situation built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::raid_war::WarKind;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// Two players on one grassland landmass, met: player 0 with five cities in a row (the first its
/// capital), player 1 with one far east; player 0 has declared a raid war on player 1.
fn world() -> (Game, Vec<CityId>) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let (np, nt) = (g.num_players(), g.num_teams());
    g.map = Map::new(d, &MapInitData { grid_w: 48, grid_h: 16, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_meet(t0, t1, false);
    let cities: Vec<CityId> = [3, 8, 13, 18, 23].iter().map(|&x| g.player_init_city(p0, x, 7, true, true)).collect();
    g.player_init_city(p1, 40, 7, true, true);
    g.team_declare_raid(t0, t1, false);
    (g, cities)
}

#[test]
fn a_vassal_formed_in_a_raid_war_is_in_it_as_a_raid_war() {
    let (mut g, cities) = world();
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let t1 = g.players[p1].team;
    ffh_harness::check::check(&g);
    let v = g.player_form_vassal(p0, &cities[1..4]).expect("formed");
    let vt = g.players[v].team;
    assert!(g.teams[vt].vassal[g.players[p0].team]);
    assert_eq!(g.team_war_kind(vt, t1), WarKind::Raid, "the vassal's war is its master's kind");
    ffh_harness::check::check(&g);
    // The raid war's peace ends the vassal's too.
    g.team_make_peace(g.players[p0].team, t1, false);
    assert_eq!(g.team_war_kind(vt, t1), WarKind::Peace);
    ffh_harness::check::check(&g);
}
