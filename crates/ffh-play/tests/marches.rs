//! Marches is a real new-game choice: the selection is validated, persisted in the setup and
//! used by human and observed games; its maps have the planned size, wrap east-west (not
//! north-south) and have valid starts;
//! a saved game keeps the map type and plays on. Nothing here depends on how a seed's map
//! comes out (CLAUDE.md, Workflow).

mod common;

use std::sync::Arc;

use ffh_core::mapscript::marches::layout;
use ffh_core::Game;
use ffh_data::*;
use ffh_play::human::AdvisorAnswerer;
use ffh_play::setup::{build_game, build_observed_game};
use ffh_play::{CmdOk, Command, Json, NewGame, Session, SessionOptions, Stop};

fn marches(seed: u32, world: &str, players: usize) -> NewGame {
    let d = ffh_data::global();
    let mut ng = NewGame::new(d, seed);
    ng.map_script = "Marches".into();
    ng.world = d.t::<WorldSizeType>(world);
    ng.opponents = players - 1;
    ng
}

#[test]
fn marches_selection_round_trips_and_reaches_both_game_builders() {
    let d = ffh_data::global();
    let ng = NewGame::from_json(d, &Json::parse(r#"{"map_script":"Marches","seed":4}"#).unwrap()).unwrap();
    assert_eq!(ng.map_script, "Marches");
    assert_eq!(NewGame::from_json(d, &ng.to_json()).unwrap(), ng);
    assert_eq!(NewGame::from_json(d, &ng.to_json_names(d)).unwrap(), ng);
    assert_eq!(build_game(d, &ng).unwrap().map_script.name(), "Marches");
    assert_eq!(build_observed_game(d, &ng).unwrap().map_script.name(), "Marches");
}

#[test]
fn marches_maps_have_the_planned_size_wrap_east_west_and_distinct_land_starts() {
    let d = ffh_data::global();
    // (world size, its index in `layout::dims`, players, seed)
    for (world, size, players, seed) in [("WORLDSIZE_DUEL", 0, 2, 1), ("WORLDSIZE_SMALL", 2, 4, 7), ("WORLDSIZE_STANDARD", 3, 6, 19)] {
        let ng = marches(seed, world, players);
        let mut g = build_game(d, &ng).unwrap();
        g.game_init();
        assert!(g.map.wrap_x && !g.map.wrap_y, "{world}: the map wraps east-west only");
        assert_eq!((g.map.grid_width, g.map.grid_height), layout::dims(size), "{world}: the planned size");
        let mut starts = Vec::new();
        for p in g.player_ids().filter(|&p| !g.player_is_barbarian(p) && g.players[p].alive) {
            let start = g.player_get_starting_plot(p).expect("every player has a start");
            assert!(!g.plot_is_water(start) && !g.plot_is_impassable(start), "{world}: a start on land");
            assert!(!starts.contains(&start), "{world}: distinct starting plots");
            starts.push(start);
        }
        assert_eq!(starts.len(), players, "{world}");
    }
}

#[test]
fn a_saved_marches_game_keeps_its_map_type_and_plays_a_turn() {
    let ng = common::steady(marches(5, "WORLDSIZE_DUEL", 2));
    let (mut s, mut bot) = common::bot_session(&ng, None);
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let (bytes, sidecar) = s.save_bytes().unwrap();
    let mut s = Session::load(&bytes, Some(&sidecar), Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.g.setup.map_script, "Marches");
    assert_eq!(s.g.map_script.name(), "Marches");
    assert!(Game::load(s.g.d, &bytes).unwrap().save() == bytes, "loading keeps game state unchanged");
    let t = s.g.game_turn();
    bot.play(&mut s);
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    assert_eq!(s.g.game_turn(), t + 1, "the loaded game plays a turn");
}

#[test]
fn an_observed_marches_game_plays_ten_turns() {
    let mut ng = common::steady(marches(9, "WORLDSIZE_SMALL", 4));
    ng.observe = true;
    let opts = SessionOptions { saves_dir: None, ..SessionOptions::default() };
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), opts).expect("new game");
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    assert_eq!(s.g.map_script.name(), "Marches");
    // The first end_turn ends at the first boundary (docs/HUMAN.md, "Watching the AI").
    assert!(s.execute(&Command::EndTurn { force: false, declare_war: false }).is_ok());
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let t0 = s.g.game_turn();
    assert!(matches!(s.execute(&Command::AutoPlay { turns: 10 }), Ok(CmdOk::Applied { .. })));
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    assert_eq!(s.g.game_turn(), t0 + 10);
}
