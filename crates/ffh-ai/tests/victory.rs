//! Victory pursuit (`victory.rs`): game states where one victory is near, built by hand (each
//! civilization's cities founded on a generated map, then the techs, buildings or culture set),
//! and the planner's choice and what production, research and the sliders do with it. No turn is
//! played, so nothing depends on how a game with the map's seed would go.

use std::sync::Arc;

use ffh_ai::victory;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::mapscript::FractalMapScript;
use ffh_core::setup::GameSetup;
use ffh_data::*;

fn attach_ai(g: &mut Game) {
    let ai = ffh_ai::ai_controller();
    for p in g.player_ids() {
        g.controllers[p] = ai.clone();
    }
}

/// A 3-civ small map with the AI attached and no turn played: the civilizations' cities founded
/// by hand (4, 3 and 2 of size 4, at least 5 plots apart, on free land), the game turn set to
/// `turn`.
fn founded(seed: u32, turn: i32) -> Game {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 3, "WORLDSIZE_SMALL", seed);
    let mut g = Game::new(d, setup);
    g.map_script = Arc::new(FractalMapScript::default());
    attach_ai(&mut g);
    g.autorun = true;
    g.game_init();
    // The start dens (docs/MAPGEN.md, "Start dens") and their packs go: the cities below are
    // placed by hand, and a den takes a plot the mana test counts on.
    for q in g.map.plot_ids() {
        if g.map.plots[q].improvement_type.is_some_and(|i| !g.d.improvements[i].den_guards.is_empty()) {
            for u in g.map.plots[q].units.clone() {
                g.unit_kill(u, false, None);
            }
            g.plot_set_improvement_type(q, None);
        }
    }
    let civs: Vec<PlayerId> = g.civ_player_ids().filter(|&p| g.players[p].alive && !g.player_is_barbarian(p)).collect();
    let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_type != PlotType::PLOT_PEAK).collect();
    for (i, &p) in civs.iter().enumerate() {
        let n = [4, 3, 2][i.min(2)];
        let mut made = 0;
        for &q in &land {
            if made == n {
                break;
            }
            let (x, y) = g.map.xy(q);
            let free = g.map.plots[q].owner.is_none() && g.map.plots[q].plot_city.is_none();
            if free && g.cities.iter().all(|(_, c)| g.plot_distance(x, y, c.x, c.y) >= 5) {
                let c = g.player_init_city(p, x, y, true, true);
                g.city_set_population(c, 4);
                made += 1;
            }
        }
        assert_eq!(made, n, "room for {n} cities of {p:?}");
    }
    late(&mut g, turn);
    g
}

/// Jump to `turn` (late enough for every civ to plan for a victory).
fn late(g: &mut Game, turn: i32) {
    let elapsed = turn - g.game_turn();
    g.set_game_turn(turn);
    g.elapsed_game_turns += elapsed;
    assert!(g.max_turns() > turn, "the game has a time limit after turn {turn}");
}

// The Tower of Mastery, the Altar of the Luonnotar and the cultural victory are no victories any
// more (the first two and the most cultured city are lifeboats of the Armageddon ending,
// docs/ARMAGEDDON_ENDING.md): the planner's tower, altar and culture estimates find no such
// victory and stay silent until the AI is taught to prepare for the ending.

#[test]
fn nothing_is_pursued_early_or_out_of_reach() {
    let g = founded(11, 80);
    for p in g.civ_player_ids() {
        assert_eq!(victory::plan(&g, p), victory::Plan::default(), "no plan at turn 80");
    }
}
