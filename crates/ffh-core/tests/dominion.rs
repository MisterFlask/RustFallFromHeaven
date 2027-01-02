//! Dominions and Tributaries (docs/VASSALS.md, section 1): one tech tree and one research with a
//! Dominion, none with a Tributary; on situations built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

/// Player 0 with two cities and a Dominion formed of three more, player 1 with one city, all met.
fn world() -> (Game, PlayerId) {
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
    g.team_meet(g.players[P0].team, g.players[P1].team, false);
    let cities: Vec<CityId> = [3, 8, 13, 18, 23].iter().map(|&x| g.player_init_city(P0, x, 7, true, true)).collect();
    g.player_init_city(P1, 40, 7, true, true);
    let v = g.player_form_vassal(P0, &cities[1..4]).expect("formed");
    (g, v)
}

fn team(g: &Game, p: PlayerId) -> TeamId {
    g.players[p].team
}

/// A tech neither team 0 nor team 1 knows, not a Wonder, that player 0 can research now.
fn unknown(g: &Game) -> TechType {
    g.d.techs.keys().find(|&x| g.d.techs[x].card.is_none() && !g.teams[team(g, P1)].has_tech[x] && g.player_can_research(P0, x)).expect("a tech")
}

#[test]
fn a_dominion_and_its_master_have_one_tech_tree() {
    let (mut g, v) = world();
    let (t0, vt) = (team(&g, P0), team(&g, v));
    assert!(g.player_is_dominion(v) && !g.player_is_dominion(P0));
    let tech = unknown(&g);
    for (learner, p) in [(t0, P0), (vt, v)] {
        g.team_set_has_tech(learner, tech, true, Some(p), false, false);
        assert!(g.teams[t0].has_tech[tech] && g.teams[vt].has_tech[tech], "both know it");
        ffh_harness::check::check(&g);
        g.team_set_has_tech(learner, tech, false, Some(p), false, false);
        assert!(!g.teams[t0].has_tech[tech] && !g.teams[vt].has_tech[tech], "both lose it");
    }
    // Progress and cost are the master's too.
    g.team_change_research_progress(vt, tech, 7, v);
    assert_eq!(g.team_get_research_progress(t0, Some(tech)), 7);
    assert_eq!(g.team_get_research_progress(vt, Some(tech)), 7);
    assert_eq!(g.team_get_research_cost(vt, tech), g.team_get_research_cost(t0, tech));
    // A stronghold's Wonder is its holder's alone.
    let wonder = g.d.techs.keys().find(|&x| g.d.techs[x].card.is_some()).unwrap();
    g.team_set_has_tech(t0, wonder, true, Some(P0), false, false);
    assert!(g.teams[t0].has_tech[wonder] && !g.teams[vt].has_tech[wonder]);
}

#[test]
fn a_dominions_research_goes_to_its_masters_technology() {
    let (mut g, v) = world();
    let tech = unknown(&g);
    g.player_clear_research_queue(P0);
    assert!(!g.player_push_research(v, tech, true), "it chooses none");
    assert!(g.player_push_research(P0, tech, true));
    assert_eq!(g.player_get_current_research(v), Some(tech));
    for p in [P0, v] {
        for c in [CommerceType::COMMERCE_GOLD, CommerceType::COMMERCE_RESEARCH] {
            g.players[p].commerce_rate[c.idx()] = 0;
        }
    }
    let alone = g.player_calculate_research_rate(P0, None);
    g.players[v].commerce_rate[CommerceType::COMMERCE_RESEARCH.idx()] = 5000;
    g.players[v].commerce_rate[CommerceType::COMMERCE_GOLD.idx()] = 4000;
    let adds = g.player_dominion_research(v, None);
    assert!(adds >= 50, "{adds}");
    assert_eq!(g.player_calculate_research_rate(P0, None), alone + adds);
    assert!(g.player_dominion_research_calc(v).last().unwrap().contains(&format!("+{adds} per turn")));
    // Its gold is its own, whatever the mandate: no tribute.
    assert_eq!(g.player_vassal_tribute_percent(v), 0);
    assert_eq!(g.player_vassal_tribute_total_received_x100(P0), 0);
    assert_eq!(g.player_get_commerce_rate(v, CommerceType::COMMERCE_GOLD), 40);
    // The master's turn adds it once; the Dominion's own turn adds nothing.
    let progress = |g: &Game| g.team_get_research_progress(team(g, P0), Some(tech));
    g.player_do_research(v);
    assert_eq!(progress(&g), 0);
    let rate = g.player_calculate_research_rate(P0, None);
    g.player_do_research(P0);
    assert!(g.teams[team(&g, P0)].has_tech[tech] || progress(&g) >= rate, "{} of {rate}", progress(&g));
}

#[test]
fn a_tributary_keeps_its_own_techs_and_pays() {
    let (mut g, _) = world();
    let (t0, t1) = (team(&g, P0), team(&g, P1));
    g.team_assign_vassal(t0, t1, false);
    assert!(g.teams[t1].vassal[t0] && !g.player_is_dominion(P1));
    let tech = unknown(&g);
    g.team_set_has_tech(t1, tech, true, Some(P1), false, false);
    assert!(!g.teams[t0].has_tech[tech]);
    assert_eq!(g.player_dominion_research(P1, None), 0);
    assert_eq!(g.player_vassal_tribute_percent(P1), 10);
}

/// A master that becomes a vassal loses its own: the Dominion goes free with the techs it has and
/// researches for itself.
#[test]
fn a_dominion_set_free_keeps_its_techs_and_researches() {
    let (mut g, v) = world();
    let (t0, t1, vt) = (team(&g, P0), team(&g, P1), team(&g, v));
    let tech = unknown(&g);
    g.team_set_has_tech(t0, tech, true, Some(P0), false, false);
    g.team_assign_vassal(t1, t0, false);
    assert!(!g.teams[vt].vassal[t0] && !g.teams[vt].dominion.0);
    assert!(g.teams[vt].has_tech[tech]);
    let next = g.d.techs.keys().find(|&x| g.d.techs[x].card.is_none() && g.player_can_research(v, x)).unwrap();
    assert!(g.player_push_research(v, next, true));
    g.team_set_has_tech(t0, next, true, Some(P0), false, false);
    assert!(!g.teams[vt].has_tech[next], "two trees");
    ffh_harness::check::check(&g);
}

#[test]
fn a_dominion_survives_saving() {
    let (g, v) = world();
    let h = Game::load(g.d, &g.save()).expect("loads");
    assert!(h.player_is_dominion(v));
    assert_eq!(h.save(), g.save());
}
