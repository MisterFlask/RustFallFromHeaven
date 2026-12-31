//! Forced capitulation (`ffh_core::capitulation`; docs/VASSALS.md, section 7): the war's capital, the
//! hold and what pauses or resets it, what bars the demand, the demand itself, saving; on situations
//! built by hand on a flat map (no test here relies on how a seeded game goes).

use ffh_core::capitulation::CapitulationBar;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_core::utils::set_trade_item;
use ffh_data::*;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

struct World {
    g: Game,
    t: [TeamId; 3],
    /// The plot of player 1's capital.
    plot: PlotIdx,
}

/// Three players on one flat landmass, met: player 0 (a city, Code of Laws), player 1 (its capital and
/// two cities more), player 2 (a city, Code of Laws); player 0 at war with player 1.
fn world() -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 3, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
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
    let t = [P0, P1, P2].map(|p| g.players[p].team);
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        g.team_meet(t[a], t[b], false);
    }
    g.player_init_city(P0, 3, 7, true, true);
    let capital = g.player_init_city(P1, 18, 7, true, true);
    g.player_init_city(P1, 24, 7, true, true);
    g.player_init_city(P1, 30, 7, true, true);
    g.player_init_city(P2, 46, 7, true, true);
    for c in g.players[P1].cities.clone() {
        g.city_set_population(c, 5);
    }
    let law = d.t::<TechType>("TECH_CODE_OF_LAWS");
    for (p, team) in [(P0, t[0]), (P2, t[2])] {
        g.team_set_has_tech(team, law, true, Some(p), false, false);
    }
    // The palace stands in its first city.
    if g.player_get_capital_city(P1) != Some(capital) {
        let palace = d.civ_building(g.player_get_civilization_type(P1).unwrap(), d.t::<BuildingClassType>("BUILDINGCLASS_PALACE")).unwrap();
        g.city_set_num_real_building(capital, palace, 1);
    }
    assert_eq!(g.player_get_capital_city(P1), Some(capital));
    let plot = g.city_plot(capital);
    g.team_declare_war(t[0], t[1], false, None);
    g.log.enabled = true;
    World { g, t, plot }
}

impl World {
    /// Player `p` takes the city on the plot of player 1's first capital.
    fn take(&mut self, p: PlayerId) {
        let c = self.g.map.plots[self.plot].plot_city.unwrap();
        self.g.player_acquire_city(p, c, true, false, true);
    }

    /// `n` turns of player 1's team.
    fn turns(&mut self, n: i32) {
        for _ in 0..n {
            self.g.team_do_turn(self.t[1]);
        }
    }

    fn held(&self) -> i32 {
        self.g.team_capital_hold(self.t[1], self.t[0]).unwrap().turns
    }

    fn due(&self) -> bool {
        self.g.team_capitulation_due(self.t[1], self.t[0])
    }

    fn surrender_offered(&self) -> bool {
        self.g.player_can_trade_item(P1, P0, &set_trade_item(TradeableItem::TRADE_SURRENDER, 0), false)
    }
}

#[test]
fn a_capital_held_five_turns_and_one_a_city_is_a_capitulation() {
    let mut w = world();
    let d = &w.g.d.defines;
    assert_eq!((d.capitulation_hold_turns, d.capitulation_hold_turns_per_city), (5, 1));
    assert_eq!((w.g.team_capital_hold(w.t[1], w.t[0]).unwrap().city, w.held()), (None, 0));
    w.turns(3);
    assert_eq!(w.held(), 0, "not held");
    w.take(P0);
    // The Palace has moved; the war's capital has not.
    assert!(w.g.player_get_capital_city(P1).is_some());
    let h = w.g.team_capital_hold(w.t[1], w.t[0]).unwrap();
    assert_eq!((h.plot, h.turns, h.need, h.paused), (w.plot, 0, 7, false));
    w.turns(6);
    assert_eq!(w.held(), 6);
    assert!(!w.due() && !w.surrender_offered() && !w.g.player_demand_capitulation(P0, P1));
    assert!(w.g.at_war(w.t[0], w.t[1]));
    w.turns(1);
    assert!(w.due() && w.surrender_offered());
    let name = w.g.raid_war_team_name(w.t[1]);
    let told = |g: &Game| g.log.entries.iter().filter(|e| e.player == Some(P0.0) && e.text == format!("You can now demand the capitulation of the {name}.")).count();
    assert_eq!(told(&w.g), 1);
    w.turns(1);
    assert_eq!(told(&w.g), 1, "told once");
    assert!(w.g.player_demand_capitulation(P0, P1));
    let them = &w.g.teams[w.t[1]];
    assert!(them.vassal[w.t[0]] && them.capitulated && !them.at_war[w.t[0]]);
    assert!(them.war_capitals.0.is_empty() && w.g.teams[w.t[0]].war_capitals.0.is_empty());
}

#[test]
fn fewer_cities_left_shorten_the_hold() {
    let mut w = world();
    w.take(P0);
    w.turns(6);
    assert!(!w.due());
    let last = w.g.players[P1].cities[0];
    w.g.player_acquire_city(P0, last, true, false, true);
    assert_eq!(w.g.team_capital_hold(w.t[1], w.t[0]).unwrap().need, 6);
    assert!(w.due());
}

#[test]
fn losing_the_capital_starts_the_hold_over_and_a_vassal_keeps_it() {
    let mut w = world();
    w.take(P0);
    w.turns(4);
    // A vassal of player 0 holds it for it.
    let (master, vassal) = (w.t[0], w.t[2]);
    w.g.team_assign_vassal(master, vassal, false);
    assert!(w.g.teams[vassal].vassal[master]);
    w.take(P2);
    w.turns(1);
    assert_eq!(w.held(), 5);
    w.take(P1);
    assert_eq!((w.g.team_capital_hold(w.t[1], w.t[0]).unwrap().city, w.held()), (None, 0));
    w.turns(1);
    w.take(P0);
    assert_eq!(w.held(), 0);
    w.turns(2);
    assert_eq!(w.held(), 2);
}

#[test]
fn an_invested_capital_pauses_the_hold() {
    let mut w = world();
    w.take(P0);
    w.turns(3);
    let warrior = w.g.d.t::<UnitType>("UNIT_WARRIOR");
    let (x, y) = w.g.map.xy(w.plot);
    let besiegers: Vec<UnitId> = (0..6).map(|_| w.g.player_init_unit(P1, warrior, x + 1, y, None, None)).collect();
    let c = w.g.map.plots[w.plot].plot_city.unwrap();
    assert!(w.g.city_is_invested(c), "the staged siege");
    assert!(w.g.team_capital_hold(w.t[1], w.t[0]).unwrap().paused);
    w.turns(3);
    assert_eq!(w.held(), 3);
    for u in besiegers {
        w.g.unit_kill(u, false, None);
    }
    w.turns(1);
    assert_eq!(w.held(), 4);
}

#[test]
fn what_bars_a_capitulation() {
    let mut w = world();
    let (us, them) = (w.t[0], w.t[1]);
    w.take(P0);
    w.turns(7);
    assert_eq!(w.g.team_capitulation_bar(them, us), None);
    assert_eq!(w.g.team_capitulation_bar(w.t[2], us), Some(CapitulationBar::NoWar));
    // A human never becomes an AI's vassal.
    w.g.players[P1].human = true;
    assert_eq!(w.g.team_capitulation_bar(them, us), Some(CapitulationBar::Human));
    assert!(!w.surrender_offered() && !w.g.player_demand_capitulation(P0, P1));
    w.g.players[P0].human = true;
    assert_eq!(w.g.team_capitulation_bar(them, us), None);
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = true;
    assert_eq!(w.g.team_capitulation_bar(them, us), Some(CapitulationBar::Off));
    w.g.setup.options[GameOptionType::GAMEOPTION_NO_VASSAL_STATES] = false;
    // From the counter's 100 on, before Armageddon itself begins; a hold already long enough ends too.
    assert!(w.due());
    w.g.armageddon.reached = true;
    assert_eq!(w.g.team_capitulation_bar(them, us), Some(CapitulationBar::Armageddon));
    assert!(!w.due() && !w.g.player_demand_capitulation(P0, P1));
    w.g.armageddon.reached = false;
    w.g.armageddon.began = Some(w.g.game_turn());
    assert_eq!(w.g.team_capitulation_bar(them, us), Some(CapitulationBar::Armageddon));
    w.g.armageddon.began = None;
    let law = w.g.d.t::<TechType>("TECH_CODE_OF_LAWS");
    w.g.team_set_has_tech(us, law, false, Some(P0), false, false);
    assert_eq!(w.g.team_capitulation_bar(them, us), Some(CapitulationBar::Tech));
    assert!(!w.due());
}

/// No way out to a third civilization while an enemy holds the capital.
#[test]
fn a_civilization_whose_capital_is_held_becomes_nobody_elses_vassal() {
    let mut w = world();
    let vassalage = set_trade_item(TradeableItem::TRADE_VASSAL, 0);
    assert!(w.g.player_can_trade_item(P1, P2, &vassalage, false));
    w.take(P0);
    assert!(!w.g.player_can_trade_item(P1, P2, &vassalage, false));
    w.take(P1);
    assert!(w.g.player_can_trade_item(P1, P2, &vassalage, false));
}

#[test]
fn a_raid_war_has_no_war_capital_and_peace_forgets_it() {
    let mut w = world();
    assert!(w.g.team_capital_hold(w.t[1], w.t[0]).is_some());
    w.g.team_make_peace(w.t[0], w.t[1], false);
    assert!(w.g.team_capital_hold(w.t[1], w.t[0]).is_none());
    w.g.team_declare_raid(w.t[2], w.t[1], false);
    w.turns(1);
    assert!(w.g.team_in_raid_war(w.t[2], w.t[1]) && w.g.team_capital_hold(w.t[1], w.t[2]).is_none());
}

#[test]
fn a_save_keeps_the_hold() {
    let mut w = world();
    w.take(P0);
    w.turns(3);
    let bytes = w.g.save();
    let h = Game::load(w.g.d, &bytes).expect("loads");
    assert_eq!(h.teams[w.t[1]].war_capitals, w.g.teams[w.t[1]].war_capitals);
    assert_eq!(h.save(), bytes);
}
