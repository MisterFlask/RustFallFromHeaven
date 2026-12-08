//! Victory pursuit (`victory.rs`): game states where one victory is near, built by hand (each
//! civilization's cities founded on a generated map, then the techs, buildings or culture set),
//! and the planner's choice and what production, research and the sliders do with it. No turn is
//! played, so nothing depends on how a game with the map's seed would go.

use std::sync::Arc;

use ffh_ai::production::Choice;
use ffh_ai::victory::{self, Goal};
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

fn give_techs(g: &mut Game, p: PlayerId, targets: &[TechType]) {
    let team = g.players[p].team;
    // Prerequisites first (each target's path, cheapest first).
    let mut path = victory::tech_path(g, team, targets);
    path.sort_by_key(|&t| (g.d.techs[t].research_cost, t));
    for t in path {
        g.team_set_has_tech(team, t, true, Some(p), false, false);
    }
}

/// The civ with the most cities (ties to the lower id).
fn biggest(g: &Game) -> PlayerId {
    g.civ_player_ids().filter(|&p| g.players[p].alive && !g.player_is_barbarian(p)).max_by_key(|&p| (g.players[p].cities.len(), std::cmp::Reverse(p))).unwrap()
}

// The Tower of Mastery and the Altar of the Luonnotar are no victories any more (lifeboats of the
// Armageddon ending, docs/ARMAGEDDON_ENDING.md): the planner's tower and altar estimates find no
// such victory and stay silent until the AI is taught the ending.

#[test]
fn culture_near_legendary_is_pursued() {
    let mut g = founded(12, 120);
    let p = biggest(&g);
    assert!(g.players[p].cities.len() >= 3, "a civ with three cities (founded by hand)");
    late(&mut g, 240);
    // Drama: the culture slider can move.
    let drama = g.d.t::<TechType>("TECH_DRAMA");
    give_techs(&mut g, p, &[drama]);
    assert!(g.player_is_commerce_flexible(p, CommerceType::COMMERCE_CULTURE));
    let legendary = g.culture_threshold(g.d.t::<CultureLevelType>("CULTURELEVEL_LEGENDARY"));
    let cities: Vec<CityId> = g.players[p].cities.iter().copied().take(3).collect();
    for &c in &cities {
        g.city_set_culture(c, p, legendary * 999 / 1000, false, false);
    }
    let plan = victory::plan(&g, p);
    assert_eq!(plan.goal(), Some(Goal::Culture), "{}", victory::describe(&g, p, &plan));
    // The cities nearest legendary make culture (a culture building, a wonder or the process).
    for &c in &cities {
        let choice = victory::production(&g, c, false).expect("culture production");
        match choice {
            Choice::Maintain(pr) => assert_eq!(g.d.processes[pr].base.type_, "PROCESS_CULTURE"),
            Choice::Construct(b) => {
                let info = &g.d.buildings[b];
                let i = CommerceType::COMMERCE_CULTURE.idx();
                assert!(info.commerce_change[i] + info.obsolete_safe_commerce_change[i] > 0 || info.commerce_modifier[i] > 0, "{}", info.base.type_);
            }
            other => panic!("{other:?}"),
        }
    }
    // They keep two more defenders: the other civs will come for them.
    for &c in &cities {
        assert_eq!(victory::guard(&g, c), 2, "{}", g.cities[c].name);
    }
    for &c in &g.players[p].cities {
        if !cities.contains(&c) {
            assert_eq!(victory::guard(&g, c), 0);
        }
    }
    // The empire puts commerce into culture, and the culture slider is not taken for a
    // shortfall (research and culture count together: nothing is disbanded for it).
    // (A treasury that pays for the slider: the empire the played turns leave may run a deficit
    // that no slider pays, and then the culture slider rightly goes to the deficit.)
    g.players[p].gold = 1000;
    assert!(victory::culture_slider(&g, p) > 0);
    ffh_ai::empire::manage(&mut g, p);
    let culture = g.players[p].commerce_percent[CommerceType::COMMERCE_CULTURE.idx()];
    assert!(culture > 0);
    assert_eq!(ffh_ai::economy::spend_pct(&g, p), g.players[p].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] + culture);
    // Three legendary cities are the rules' victory.
    for &c in &cities {
        g.city_set_culture(c, p, legendary, false, false);
    }
    let v = g.d.t::<VictoryType>("VICTORY_CULTURAL");
    assert_eq!(g.test_victory_team(v, g.players[p].team), (true, false));
}

#[test]
fn nothing_is_pursued_early_or_out_of_reach() {
    let g = founded(11, 80);
    for p in g.civ_player_ids() {
        assert_eq!(victory::plan(&g, p), victory::Plan::default(), "no plan at turn 80");
    }
}
