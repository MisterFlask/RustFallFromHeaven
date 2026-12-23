//! Effects the rules store and must keep in step with what gives them (the entity audit): a
//! wonder's modifier, a holy city's sight, an outlawed mana, the capital's resources; on
//! situations built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_core::structs::*;
use ffh_data::*;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

/// Two players on one grassland landmass, no barbarians, no units, no city; a road along y = 7.
fn world() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    for (slot, name) in ["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"].into_iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    }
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
    let road = d.t::<RouteType>("ROUTE_ROAD");
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, grass, false);
        if g.map.xy(q).1 == 7 {
            g.plot_set_route_type(q, Some(road), false);
        }
    }
    g.map_recalculate_areas();
    let (t0, t1) = (g.players[P0].team, g.players[P1].team);
    g.team_meet(t0, t1, false);
    g
}

fn city(g: &mut Game, p: PlayerId, x: i32, population: i32) -> CityId {
    let c = g.player_init_city(p, x, 7, true, true);
    g.city_set_population(c, population);
    c
}

#[test]
fn the_celestial_compass_speeds_every_ritual_in_every_city() {
    let mut g = world();
    let d = g.d;
    let cities = [city(&mut g, P0, 10, 5), city(&mut g, P0, 20, 5)];
    let modifiers = |g: &Game| -> Vec<i32> {
        cities.iter().flat_map(|&c| d.projects.keys().map(move |r| (c, r))).map(|(c, r)| g.city_production_modifier_project(c, r)).collect()
    };
    let before = modifiers(&g);
    let compass = d.t::<BuildingType>("BUILDING_CELESTIAL_COMPASS");
    g.city_set_num_real_building(cities[0], compass, 1);
    let bonus = d.buildings[compass].global_space_production_modifier;
    assert!(bonus > 0);
    assert_eq!(modifiers(&g), before.iter().map(|m| m + bonus).collect::<Vec<_>>());
}

/// The flag counts for the council the building names: without one it is an empty promise.
#[test]
fn no_building_promises_a_vote_without_a_council() {
    let d = ffh_data::global();
    for b in d.buildings.keys() {
        let info = &d.buildings[b];
        assert!(!info.force_team_vote_eligible || info.vote_source_type.is_some(), "{b:?}");
    }
}

#[test]
fn the_sight_of_esus_moves_with_its_holy_city() {
    let mut g = world();
    let esus = g.d.t::<ReligionType>("RELIGION_COUNCIL_OF_ESUS");
    let a = city(&mut g, P0, 5, 3);
    let b = city(&mut g, P1, 25, 3);
    let far = city(&mut g, P1, 42, 3);
    for p in [P0, P1] {
        if !g.player_is_state_religion(p) {
            g.player_change_state_religion_count(p, 1);
        }
        g.player_set_last_state_religion(p, Some(esus));
        assert_eq!(g.player_get_state_religion(p), Some(esus));
    }
    g.city_set_has_religion(far, esus, true, false, false);
    // (The first city of a religion is its holy city: none yet for this test.)
    g.set_holy_city(esus, None, false);
    let q = g.city_plot(far);
    let teams = [g.players[P0].team, g.players[P1].team];
    let seen = |g: &Game| teams.map(|t| g.map.plots[q].visibility_count[t]);

    let [own0, own1] = seen(&g);
    g.set_holy_city(esus, Some(a), false);
    assert_eq!(seen(&g), [own0 + 1, own1], "the holy city's owner sees around the religion's cities");
    g.set_holy_city(esus, Some(b), false);
    assert_eq!(seen(&g), [own0, own1 + 1], "the sight goes with the holy city");
    g.set_holy_city(esus, None, false);
    assert_eq!(seen(&g), [own0, own1], "no holy city, no sight");
}

fn resolution(g: &mut Game, vote: &str, passes: bool) {
    let vote = g.d.t::<VoteType>(vote);
    let data = VoteTriggeredData {
        id: VoteId(8192),
        vote_source: g.d.t::<VoteSourceType>("DIPLOVOTE_OVERCOUNCIL"),
        vote_option: VoteSelectionSubData { vote, player: None, city: None, other_player: None, text: String::new() },
    };
    g.set_vote_outcome(&data, if passes { PlayerVote::PLAYER_VOTE_YES } else { PlayerVote::PLAYER_VOTE_NO });
}

#[test]
fn an_outlawed_mana_gives_a_member_nothing() {
    let mut g = world();
    let d = g.d;
    let c = city(&mut g, P0, 10, 5);
    let (shadow, entropy) = (d.t::<BonusType>("BONUS_MANA_SHADOW"), d.t::<BonusType>("BONUS_MANA_ENTROPY"));
    g.city_change_free_bonus(c, shadow, 2);
    g.city_change_free_bonus(c, entropy, 2);
    let mistform = g.player_init_unit(P0, d.t::<UnitType>("UNIT_MISTFORM"), 10, 7, None, None);
    let overcouncil = d.t::<VoteSourceType>("DIPLOVOTE_OVERCOUNCIL");
    let civic = d.vote_sources[overcouncil].civic.expect("the council's civic");
    let option = d.civics[civic].civic_option_type.expect("its option");
    let outside = g.players[P0].civics[option];
    g.player_set_civics(P0, option, Some(civic));
    assert!(g.player_is_full_member(P0, overcouncil));

    let affinity = |g: &Game| g.units[mistform].bonus_affinity_amount[shadow];
    let full = affinity(&g);
    assert!(full >= 20, "10 for each of two sources: {full}");
    resolution(&mut g, "VOTE_NO_SHADOW_MANA", true);
    assert_eq!(affinity(&g), 0, "outlawed");
    g.player_set_loyal_member(P0, overcouncil, false);
    assert_eq!(affinity(&g), full, "not a full member any more");
    g.player_set_loyal_member(P0, overcouncil, true);
    assert_eq!(affinity(&g), 0, "a full member again");
    g.player_set_civics(P0, option, outside);
    assert_eq!(affinity(&g), full, "out of the council");
    g.player_set_civics(P0, option, Some(civic));
    assert_eq!(affinity(&g), 0, "back in the council");
    resolution(&mut g, "VOTE_NO_SHADOW_MANA", false);
    assert_eq!(affinity(&g), full, "repealed");

    let slowed = g.player_enemy_heal_change(P0);
    assert!(slowed <= -10, "-5 for each of two sources: {slowed}");
    resolution(&mut g, "VOTE_NO_ENTROPY_MANA", true);
    assert_eq!(g.player_enemy_heal_change(P0), 0, "outlawed");
    resolution(&mut g, "VOTE_NO_ENTROPY_MANA", false);
    assert_eq!(g.player_enemy_heal_change(P0), slowed, "repealed");
}

/// The discovery and healing effects of `p`'s resources: as stored, and as its capital's resources
/// give them.
fn capital_effects(g: &Game, p: PlayerId) -> ([i32; 3], [i32; 3]) {
    let pl = &g.players[p];
    let capital = g.player_get_capital_city(p).expect("a capital");
    let mut due = [0; 3];
    for b in g.d.bonuses.keys() {
        let info = &g.d.bonuses[b];
        let n = if info.modifier_per_bonus { g.city_num_bonuses(capital, b) } else { g.city_has_bonus(capital, b) as i32 };
        due[0] += info.discover_rand_modifier * n;
        due[1] += info.heal_change * n;
        due[2] += info.heal_change_enemy * n;
    }
    ([pl.discover_rand_modifier, pl.heal_change, pl.heal_change_enemy], due)
}

#[test]
fn a_new_capital_brings_the_effects_of_its_networks_resources() {
    let mut g = world();
    let d = g.d;
    let earth = d.t::<BonusType>("BONUS_MANA_EARTH");
    let tablets = d.t::<BuildingType>("BUILDING_TABLETS_OF_BAMBUR");
    // The old capital, the city that follows it (much the largest), and a third with the Tablets.
    let old = city(&mut g, P0, 10, 5);
    let next = city(&mut g, P0, 13, 12);
    let third = city(&mut g, P0, 16, 1);
    g.update_plot_groups();
    g.city_set_num_real_building(third, tablets, 1);
    assert_eq!(g.player_get_capital_city(P0), Some(old));
    assert!(g.city_num_bonuses(old, earth) >= 1 && g.city_num_bonuses(next, earth) >= 1, "one network");
    let (stored, due) = capital_effects(&g, P0);
    assert_eq!(stored, due);
    assert!(stored[0] >= d.bonuses[earth].discover_rand_modifier);

    // The capital is lost.
    g.player_acquire_city(P1, old, false, true, true);
    assert_eq!(g.player_get_capital_city(P0), Some(next));
    assert!(g.city_num_bonuses(next, earth) >= 1, "the Tablets' mana still reaches it");
    let (stored, due) = capital_effects(&g, P0);
    assert_eq!(stored, due, "the new capital brings the effects");

    // The source is lost.
    g.city_set_num_real_building(third, tablets, 0);
    let (stored, due) = capital_effects(&g, P0);
    assert_eq!(stored, due, "and nothing goes below what is due");

    // The palace moves while both cities stand.
    g.city_set_num_real_building(third, tablets, 1);
    g.player_set_capital_city(P0, Some(third));
    let (stored, due) = capital_effects(&g, P0);
    assert_eq!(stored, due, "the old capital's effects went");
}

#[test]
fn a_reverting_snake_pillar_leaves_the_armageddon_counter_alone() {
    let mut g = world();
    let d = g.d;
    let (pillar, farm) = (d.t::<ImprovementType>("IMPROVEMENT_SNAKE_PILLAR"), d.t::<ImprovementType>("IMPROVEMENT_FARM"));
    let first = g.map.plot_ids().next().expect("a plot");
    let hell = g.map.plot_xy(30, 9).expect("a plot");
    let beside = g.map.plot_xy(31, 9).expect("a plot");
    assert!(g.get_global_counter() <= 25, "hell does not spread to unowned land yet");
    for _ in 0..20 {
        g.plot_set_bonus_type(first, None);
        g.plot_set_improvement_type(first, Some(pillar));
        let missing = 50 - g.map.plots[hell].plot_counter;
        g.plot_change_plot_counter(hell, missing);
        g.cf_do_hell_terrain();
        assert_eq!(g.map.plots[first].improvement_type, Some(farm), "the pillar reverted");
        assert_eq!(g.map.plots[beside].plot_counter, 0, "no spread at this counter, whatever crop was rolled");
    }
}

#[test]
fn a_celebration_is_announced_once_by_its_name() {
    let mut g = world();
    let c = city(&mut g, P0, 10, 8);
    g.log.enabled = true;
    let said = |g: &Game| g.log.entries.iter().filter(|e| e.text.contains("celebrates")).map(|e| e.text.clone()).collect::<Vec<_>>();
    g.city_set_we_love_the_king_day(c, true);
    let start = said(&g);
    assert_eq!(start.len(), 1);
    assert_eq!(start[0].matches("We Love").count(), 1, "{}", start[0]);
    assert!(start[0].ends_with("Day\"!"), "{}", start[0]);
    g.city_set_we_love_the_king_day(c, false);
    assert_eq!(said(&g).len(), 1, "its end is not a celebration");
}

/// A city's plot never holds an improvement: hell leaves the grain under it, and a pillar an older
/// save has there goes when the land cools (F1715).
#[test]
fn hell_puts_no_improvement_under_a_city() {
    let mut g = world();
    let d = g.d;
    let (pillar, corn) = (d.t::<ImprovementType>("IMPROVEMENT_SNAKE_PILLAR"), d.t::<BonusType>("BONUS_CORN"));
    let c = city(&mut g, P0, 10, 3);
    let (under, open) = (g.city_plot(c), g.map.plot_xy(30, 9).expect("a plot"));
    for q in [under, open] {
        g.plot_set_bonus_type(q, Some(corn));
        g.plot_change_plot_counter(q, 50);
    }
    g.cf_do_hell_terrain();
    assert_eq!((g.map.plots[open].improvement_type, g.map.plots[open].bonus_type), (Some(pillar), None));
    assert_eq!((g.map.plots[under].improvement_type, g.map.plots[under].bonus_type), (None, Some(corn)));

    g.plot_set_bonus_type(under, None);
    g.plot_set_improvement_type(under, Some(pillar));
    g.plot_change_plot_counter(under, -100);
    g.cf_do_hell_terrain();
    assert_eq!(g.map.plots[under].improvement_type, None, "no farm under the city");
    assert!(g.map.plots[under].bonus_type.is_some(), "its grain is back");
}

/// An improvement that lets units see farther moves the sight of a unit already on it: what the
/// unit takes off when it goes is what it put on (F1687).
#[test]
fn an_improvement_built_under_a_unit_moves_its_sight() {
    let mut g = world();
    let d = g.d;
    let team = g.players[P0].team;
    let sight = |g: &Game| g.map.plot_ids().map(|q| g.map.plots[q].visibility_count[team]).collect::<Vec<i32>>();
    let plot = g.map.plot_xy(30, 9).expect("a plot");
    for name in ["IMPROVEMENT_CAIRN", "IMPROVEMENT_TOWER"] {
        let improvement = d.t::<ImprovementType>(name);
        let alone = sight(&g);
        let u = g.player_init_unit(P0, d.t::<UnitType>("UNIT_WARRIOR"), 30, 9, None, None);
        let near = sight(&g);
        g.plot_set_improvement_type(plot, Some(improvement));
        let far = sight(&g);
        assert!(far.iter().sum::<i32>() > near.iter().sum::<i32>(), "{name}: it sees farther at once");
        g.plot_set_improvement_type(plot, None);
        assert_eq!(sight(&g), near, "{name}: and no farther without it");
        g.plot_set_improvement_type(plot, Some(improvement));
        g.unit_kill(u, false, None);
        assert_eq!(sight(&g), alone, "{name}: nothing is left of its sight, nor missing");
        g.plot_set_improvement_type(plot, None);
    }
}
