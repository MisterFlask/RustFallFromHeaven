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

fn tower_building(g: &Game, p: PlayerId, class: &str) -> BuildingType {
    let civ = g.player_get_civilization_type(p).unwrap();
    g.d.civ_building(civ, g.d.t::<BuildingClassType>(class)).unwrap()
}

const LESSER: [&str; 4] = ["BUILDINGCLASS_TOWER_OF_ALTERATION", "BUILDINGCLASS_TOWER_OF_DIVINATION", "BUILDINGCLASS_TOWER_OF_NECROMANCY", "BUILDINGCLASS_TOWER_OF_THE_ELEMENTS"];

/// The four lesser towers in `p`'s capital, the techs up to Strength of Will (all but
/// `except`) and most of the Tower of Mastery's hammers in `p`'s best city: the Tower of
/// Mastery is a few turns away.
fn near_tower(g: &mut Game, p: PlayerId, except: Option<&str>) {
    let d = g.d;
    let mut techs: Vec<TechType> = LESSER.iter().map(|&bc| d.buildings[tower_building(g, p, bc)].prereq_and_tech.unwrap()).collect();
    techs.push(d.t::<TechType>("TECH_STRENGTH_OF_WILL"));
    give_techs(g, p, &techs);
    if let Some(t) = except {
        let team = g.players[p].team;
        g.team_set_has_tech(team, d.t::<TechType>(t), false, Some(p), false, false);
    }
    let capital = g.players[p].capital_city.unwrap();
    for bc in LESSER {
        let b = tower_building(g, p, bc);
        g.city_set_num_real_building(capital, b, 1);
    }
    let mastery = tower_building(g, p, "BUILDINGCLASS_TOWER_OF_MASTERY");
    let best = best_city(g, p);
    let cost = g.city_production_needed_building(best, mastery);
    g.cities[best].building_production[mastery] = cost - g.city_yield_rate(best, YieldType::YIELD_PRODUCTION) * 3;
}

/// `p`'s city with the most hammers (ties to the older city), as the planner ranks them.
fn best_city(g: &Game, p: PlayerId) -> CityId {
    g.players[p].cities.iter().copied().max_by_key(|&c| (g.city_yield_rate(c, YieldType::YIELD_PRODUCTION), std::cmp::Reverse(c))).unwrap()
}

/// The Tower of Mastery is never our goal (the owner's decision, 2026-10-21: a solitaire
/// victory), even one turn away: its estimate stays (rivals are watched), the plan ignores it.
#[test]
fn tower_of_mastery_near_is_not_pursued() {
    let mut g = founded(11, 80);
    let p = biggest(&g);
    late(&mut g, 400);
    near_tower(&mut g, p, None);
    let team = g.players[p].team;
    let st = victory::tower_state(&g, p).expect("the Tower of Mastery victory is on");
    let mastery = tower_building(&g, p, "BUILDINGCLASS_TOWER_OF_MASTERY");
    assert_eq!(st.missing, vec![mastery], "only the Tower of Mastery is missing");
    assert!(st.techs.is_empty(), "no tech is missing: {:?}", st.techs);
    assert!(victory::tower_eta(&g, p).unwrap() <= 5, "the estimate is still computed");
    let plan = victory::plan(&g, p);
    assert_ne!(plan.goal(), Some(Goal::Tower), "{}", victory::describe(&g, p, &plan));
    for &c in &g.players[p].cities {
        assert_ne!(victory::production(&g, c, false), Some(Choice::Construct(mastery)));
    }
    // Owning all five is still the rules' victory.
    let best = best_city(&g, p);
    g.city_set_num_real_building(best, mastery, 1);
    let v = g.d.t::<VictoryType>("VICTORY_TOWER_OF_MASTERY");
    assert_eq!(g.test_victory_team(v, team), (true, false));
}

/// Nor is the last Tower tech a goal tech when the Tower is otherwise within reach.
#[test]
fn the_last_tower_tech_is_not_a_goal() {
    let mut g = founded(11, 80);
    let p = biggest(&g);
    late(&mut g, 400);
    near_tower(&mut g, p, Some("TECH_STRENGTH_OF_WILL"));
    let sow = g.d.t::<TechType>("TECH_STRENGTH_OF_WILL");
    let team = g.players[p].team;
    let rate = g.player_calculate_research_rate(p, None).max(1);
    let cost = g.team_get_research_cost(team, sow);
    g.teams[team].research_progress[sow] = (cost - rate * 60).max(0);
    let plan = victory::plan(&g, p);
    assert_ne!(plan.goal(), Some(Goal::Tower), "{}", victory::describe(&g, p, &plan));
    assert!(!victory::goal_techs(&g, p, &plan).contains(&sow));
    assert!(g.controller(p).choose_research(&g, p).is_some());
}

/// A land plot of `p`'s, not a peak, with no resource or improvement (a feature may be cleared).
fn usable(g: &Game, p: PlayerId, q: PlotIdx) -> bool {
    let plot = &g.map.plots[q];
    plot.owner == Some(p) && plot.bonus_type.is_none() && plot.improvement_type.is_none() && !g.plot_is_water(q) && plot.plot_type != PlotType::PLOT_PEAK
}

/// The towers' mana comes from deposits of ours: one of each sphere they lack, counting once we
/// know its sphere's technology (whose research the estimate then includes), or at once with a
/// node on it. No deposit of a lacking sphere: the towers are out of reach.
#[test]
fn tower_mana_comes_from_our_deposits() {
    let mut g = founded(11, 80);
    // The civ with the most land plots of its own to put typed mana on (a forest or jungle on one
    // is cleared).
    let free = |g: &Game, p: PlayerId| {
        let mut n = 0;
        for &c in &g.players[p].cities {
            for i in 1..ffh_core::defs::NUM_CITY_PLOTS {
                let Some(q) = g.city_index_plot(c, i) else { continue };
                if usable(g, p, q) {
                    n += 1;
                }
            }
        }
        n
    };
    let p = g.civ_player_ids().filter(|&p| g.players[p].alive && !g.player_is_barbarian(p)).max_by_key(|&p| (free(&g, p), std::cmp::Reverse(p))).unwrap();
    late(&mut g, 400);
    let d = g.d;
    let team = g.players[p].team;
    // The techs for all five towers but Elementalism (a sphere technology), no tower built, no
    // mana of any kind.
    let elementalism = d.t::<TechType>("TECH_ELEMENTALISM");
    let mut techs: Vec<TechType> = LESSER.iter().map(|&bc| d.buildings[tower_building(&g, p, bc)].prereq_and_tech.unwrap()).collect();
    techs.push(d.t::<TechType>("TECH_STRENGTH_OF_WILL"));
    give_techs(&mut g, p, &techs);
    g.team_set_has_tech(team, elementalism, false, Some(p), false, false);
    let st = victory::tower_state(&g, p).unwrap();
    let lacking = st.mana.clone();
    assert!(!lacking.is_empty(), "a tower lacks its mana");
    assert!(st.deposits.is_empty());
    assert!(victory::tower_eta(&g, p).is_none(), "missing mana spheres: the towers are out of reach");
    // One deposit of each lacking sphere on our land. Extra copies of one sphere do not stand in
    // for another: there is no conversion.
    let mut placed: Vec<(PlotIdx, BonusType)> = Vec::new();
    for c in g.players[p].cities.clone() {
        for i in 1..ffh_core::defs::NUM_CITY_PLOTS {
            if placed.len() >= lacking.len() {
                break;
            }
            let Some(q) = g.city_index_plot(c, i) else { continue };
            if !usable(&g, p, q) {
                continue;
            }
            g.plot_set_feature_type(q, None);
            let b = lacking[placed.len()];
            g.plot_set_bonus_type(q, Some(b));
            placed.push((q, b));
        }
    }
    assert_eq!(placed.len(), lacking.len(), "free plots for {} manas", lacking.len());
    // The spheres whose technology we know count at once; the four of Elementalism wait for it.
    let st = victory::tower_state(&g, p).unwrap();
    let waiting: Vec<BonusType> = lacking.iter().copied().filter(|&b| d.bonuses[b].tech_free == Some(elementalism)).collect();
    assert_eq!(waiting.len(), 4, "Air, Earth, Fire and Water");
    assert_eq!(st.mana, waiting);
    assert!(waiting.iter().all(|&b| st.deposits.iter().any(|&(_, o)| o == b)));
    assert!(st.techs.contains(&elementalism), "the estimate researches Elementalism: {:?}", st.techs);
    assert!(victory::tower_eta(&g, p).is_some(), "all required deposits are ours");
    // A node on a waiting deposit counts at once.
    let &(q, b) = placed.iter().find(|&&(_, b)| b == waiting[0]).unwrap();
    let node = ffh_core::mana::mana_nodes(d).into_iter().find(|&(o, _)| o == b).unwrap().1;
    g.plot_set_improvement_type(q, Some(node));
    let st = victory::tower_state(&g, p).unwrap();
    assert!(!st.mana.contains(&b), "the node's mana counts");
    assert_eq!(st.mana.len(), 3);
    g.plot_set_improvement_type(q, None);
    // The deposit of a waiting sphere becomes another sphere's: out of reach again.
    g.plot_set_bonus_type(q, Some(waiting[1]));
    assert!(victory::tower_eta(&g, p).is_none(), "a duplicate sphere cannot replace the missing one");
}

#[test]
fn a_rival_near_the_tower_is_named() {
    let mut g = founded(11, 80);
    let p = biggest(&g);
    let q = g.civ_player_ids().find(|&o| o != p && g.players[o].alive && !g.player_is_barbarian(o) && !g.players[o].cities.is_empty()).unwrap();
    late(&mut g, 400);
    near_tower(&mut g, q, None);
    let plan = victory::plan(&g, p);
    let (rival, race) = plan.rival.expect("a rival one building away from the Tower of Mastery");
    assert_eq!(rival, q);
    assert_eq!(race.goal, Goal::Tower);
    assert!(race.eta <= victory::threat_horizon(&g));
}

#[test]
fn culture_near_legendary_is_pursued() {
    let mut g = founded(12, 120);
    let p = biggest(&g);
    assert!(g.players[p].cities.len() >= 3, "a civ with three cities (founded by hand)");
    late(&mut g, 300);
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
