//! Vassals cost their master nothing (docs/PORTING.md, "Changes from FFH2"): a vassal's cities do
//! not count in the master's number-of-cities maintenance; vassals open at Code of Laws and are
//! permanent (docs/VASSALS.md); on situations built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// Two players on one grassland map, met, at peace; player 0 with two cities, player 1 with three.
fn two_civs() -> (Game, [CityId; 2]) {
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
    g.map = Map::new(d, &MapInitData { grid_w: 40, grid_h: 16, ..Default::default() }, np, nt);
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
    }
    g.map_recalculate_areas();
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    g.team_meet(t0, t1, false);
    let capital = g.player_init_city(p0, 4, 7, true, true);
    let other = g.player_init_city(p0, 10, 7, true, true);
    for x in [22, 28, 34] {
        g.player_init_city(p1, x, 7, true, true);
    }
    for c in [capital, other] {
        g.city_update_maintenance(c);
    }
    (g, [capital, other])
}

#[test]
fn a_vassal_adds_nothing_to_its_masters_maintenance() {
    let (mut g, [capital, other]) = two_civs();
    let p0 = PlayerId(0);
    let (t0, t1) = (g.players[p0].team, g.players[PlayerId(1)].team);

    let read = |g: &Game| {
        ([capital, other].map(|c| g.city_calculate_num_cities_maintenance_times100(c)), [capital, other].map(|c| g.cities[c].maintenance), g.player_get_total_maintenance(p0))
    };
    let before = read(&g);
    assert!(before.0.iter().all(|&n| n > 0), "the master's cities pay a city-count part ({:?})", before.0);

    g.team_set_vassal(t1, t0, true, false);
    assert!(g.teams[t1].vassal[t0], "player 1 is player 0's vassal");
    for c in [capital, other] {
        g.city_update_maintenance(c);
    }
    assert_eq!(read(&g), before, "three vassal cities change nothing in the master's maintenance");
}

#[test]
fn code_of_laws_opens_vassal_trading() {
    let (mut g, _) = two_civs();
    let d = g.d;
    let t0 = g.players[PlayerId(0)].team;
    assert!(!g.team_is_vassal_state_trading(t0));
    g.team_set_has_tech(t0, d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(PlayerId(0)), false, false);
    assert!(g.team_is_vassal_state_trading(t0), "Code of Laws opens vassal agreements");
}

/// The deal that holds team 1's vassalage to team 0.
fn vassal_deal(g: &Game) -> DealId {
    g.deals.ids().into_iter().find(|&d| g.deal_is_vassal_deal(d)).expect("a vassal deal")
}

#[test]
fn a_vassal_agreement_and_a_surrender_are_cancelled_by_neither_party() {
    for surrender in [false, true] {
        let (mut g, _) = two_civs();
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_assign_vassal(t0, t1, surrender);
        assert!(g.teams[t1].vassal[t0]);
        let deal = vassal_deal(&g);
        // Long after the treaty length: still not cancelable, by either side or by the rules.
        g.deals[deal].initial_game_turn -= 10 * g.d.defines.peace_treaty_length;
        for by in [Some(p0), Some(p1), None] {
            assert!(g.deal_is_uncancelable_vassal_deal(deal, by));
            assert!(!g.deal_is_cancelable(deal, by), "surrender {surrender}: cancelable by {by:?}");
        }
        g.verify_deals();
        assert!(g.deals.contains(deal) && g.teams[t1].vassal[t0], "the rules' review keeps it");
        assert!(!g.player_can_stop_trading_with_team(p0, t1, false));
    }
}

#[test]
fn no_war_starts_between_a_vassal_and_its_master() {
    let (mut g, _) = two_civs();
    let (t0, t1) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
    g.team_assign_vassal(t0, t1, false);
    assert!(!g.team_can_declare_war(t0, t1) && !g.team_can_declare_war(t1, t0));
    // A forced declaration (an event's, a card's) does nothing either.
    g.team_declare_war(t0, t1, false, None);
    g.team_declare_war(t1, t0, false, None);
    assert!(!g.teams[t0].at_war[t1] && !g.teams[t1].at_war[t0]);
    assert!(g.teams[t1].vassal[t0] && g.deals.contains(vassal_deal(&g)), "the bond holds");
}
