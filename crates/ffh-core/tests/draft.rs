//! Paid drafts use the owner's rules and the city's trainable units.
use ffh_core::city::{draft::DraftRefusal, specialties::DRAFT};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P: PlayerId = PlayerId(0);

fn city(bannor: bool, size: i32) -> (Game, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_STANDARD", 5);
    setup.game_speed = d.t("GAMESPEED_NORMAL");
    for (i, civ) in (if bannor { ["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"] } else { ["CIVILIZATION_ELOHIM", "CIVILIZATION_BANNOR"] }).iter().enumerate() {
        let civ = d.t::<CivilizationType>(civ);
        setup.players[i].civ = Some(civ);
        setup.players[i].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    let u = &g.units[g.players[P].units[0]];
    let c = g.player_init_city(P, u.x, u.y, true, true);
    g.city_set_population(c, size);
    (g, c)
}

fn adopt(g: &mut Game, name: &str) {
    let civic = g.d.t::<CivicType>(name);
    g.player_set_civics(P, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
}

fn arm(g: &mut Game, c: CityId) {
    for tech in ["TECH_ARCHERY", "TECH_IRON_WORKING"] {
        g.team_set_has_tech(g.players[P].team, g.d.t(tech), true, Some(P), false, false);
    }
    for building in ["BUILDING_TRAINING_YARD", "BUILDING_ARCHERY_RANGE"] {
        g.city_set_num_real_building(c, g.d.t(building), 1);
    }
}

#[test]
fn first_draft_and_crusade_keep_the_previous_anger() {
    let (mut g, c) = city(true, 3);
    assert_eq!(g.player_draft_limit(P), 1);
    assert_eq!(g.city_draft(c).select(None).unwrap_err(), DraftRefusal::Population(4));
    g.city_set_population(c, 4);
    let u = g.city_draft_unit(c, None).unwrap();
    assert_eq!(g.units[u].unit_type, g.d.t("UNIT_WARRIOR"));
    assert_eq!(g.cities[c].population, 3);
    assert_eq!(g.cities[c].conscript_anger_timer, 10);
    let anger = |g: &Game| g.city_conscript_percent_anger(c, 0) * g.cities[c].population / g.d.defines.percent_anger_divisor;
    assert_eq!(anger(&g), 2);
    assert_eq!(g.city_draft(c).select(None).unwrap_err(), DraftRefusal::AlreadyDrafted);
    g.cities[c].drafted = false;
    assert_eq!(g.city_draft(c).select(None).unwrap_err(), DraftRefusal::Limit);
    adopt(&mut g, "CIVIC_CRUSADE");
    assert_eq!(g.player_draft_limit(P), 3);
    assert_eq!(g.city_draft(c).turns, 0);
    assert_eq!(anger(&g), 2);
    g.city_conscript(c);
    assert_eq!(g.cities[c].population, 2);
    assert_eq!(g.cities[c].conscript_anger_timer, 10);
    assert_eq!(g.players[P].conscript_count, 2);
    adopt(&mut g, "CIVIC_MILITARY_STATE");
    assert_eq!(g.player_draft_limit(P), 6);
    adopt(&mut g, "CIVIC_RELIGION");
    assert_eq!(g.player_draft_limit(P), 4);
    assert_eq!(anger(&g), 2);
}

#[test]
fn draft_uses_the_selected_units_cost_and_falls_back_only_for_bannor() {
    let (mut g, c) = city(true, 4);
    arm(&mut g, c);
    let champion = g.d.t::<UnitType>("UNIT_CHAMPION");
    let archer = g.d.t::<UnitType>("UNIT_ARCHER");
    assert_eq!(g.city_conscript_unit(c), Some(champion));
    assert_eq!(g.city_draft(c).select(Some(champion)).unwrap_err(), DraftRefusal::Population(5));
    assert_eq!(g.city_draft(c).select(None).unwrap().population, 1);
    assert_eq!(g.city_conscript_population(c), 1);
    assert_eq!(g.city_conscript_min_city_population(c), 4);
    assert!(g.city_draft_unit(c, Some(champion)).is_none());
    assert!(g.city_draft_unit(c, Some(g.d.t("UNIT_DEMAGOG"))).is_none());
    assert_eq!(g.cities[c].population, 4);
    assert_eq!(g.players[P].conscript_count, 0);
    g.city_set_population(c, 5);
    assert_eq!(g.city_draft(c).select(None).unwrap().unit, champion);
    let mut expensive = Game::load(g.d, &g.save()).unwrap();
    let u = expensive.city_draft_unit(c, Some(champion)).unwrap();
    assert_eq!(expensive.units[u].unit_type, champion);
    assert_eq!(expensive.cities[c].population, 3);
    let u = g.city_draft_unit(c, Some(archer)).unwrap();
    assert_eq!(g.units[u].unit_type, archer);
    assert_eq!(g.cities[c].population, 4);

    let (mut g, c) = city(false, 6);
    arm(&mut g, c);
    assert_eq!(g.player_draft_limit(P), 0);
    assert!(!g.city_can_conscript(c));
    adopt(&mut g, "CIVIC_MILITARY_STATE");
    assert_eq!(g.player_draft_limit(P), 3);
    assert_eq!(g.city_draft(c).select(None).unwrap_err(), DraftRefusal::Population(7));
    g.city_set_population(c, 7);
    assert!(g.city_draft_unit(c, Some(archer)).is_none());
    let u = g.city_draft_unit(c, None).unwrap();
    assert_eq!(g.units[u].unit_type, champion);
    assert_eq!(g.cities[c].population, 5);
    assert_eq!(g.city_conscript_percent_anger(c, 0) * 5 / g.d.defines.percent_anger_divisor, 3);
}

#[test]
fn citizen_militia_is_extra_and_anger_free_even_when_the_limit_is_used() {
    let (mut g, c) = city(true, 5);
    g.cities[c].specialty_options = vec![(DRAFT, None, None)];
    assert!(g.city_choose_specialty(c, 0));
    g.players[P].conscript_count = g.player_draft_limit(P);
    assert!(g.city_specialty_draft_ready(c));
    g.city_conscript(c);
    assert_eq!(g.cities[c].population, 4);
    assert_eq!(g.cities[c].conscript_anger_timer, 0);
    assert_eq!(g.players[P].conscript_count, 1);
    assert!(!g.city_specialty_draft_ready(c));
    assert!(!g.city_can_conscript(c));
}

#[test]
fn innate_quota_scales_separately_and_never_rounds_to_zero() {
    let (mut g, _) = city(true, 4);
    for (world, base) in [("WORLDSIZE_DUEL", 1), ("WORLDSIZE_TINY", 2), ("WORLDSIZE_STANDARD", 3), ("WORLDSIZE_HUGE", 5)] {
        g.setup.world_size = g.d.t(world);
        assert_eq!(g.player_draft_limit(P), 1);
        let mut war = Game::load(g.d, &g.save()).unwrap();
        adopt(&mut war, "CIVIC_CRUSADE");
        assert_eq!(war.player_draft_limit(P), base);
        adopt(&mut war, "CIVIC_MILITARY_STATE");
        assert_eq!(war.player_draft_limit(P), 2 * base);
    }
}

#[test]
fn stacked_anger_and_draft_usage_survive_a_save() {
    let (mut g, c) = city(true, 6);
    g.city_conscript(c);
    g.city_change_conscript_anger_timer(c, -1);
    g.cities[c].drafted = false;
    g.players[P].conscript_count = 0;
    g.city_conscript(c);
    let g = Game::load(g.d, &g.save()).unwrap();
    assert_eq!(g.cities[c].conscript_anger_timer, 19);
    assert_eq!(g.city_conscript_percent_anger(c, 0) * 4 / g.d.defines.percent_anger_divisor, 4);
    assert_eq!(g.players[P].conscript_count, 1);
    assert_eq!(g.city_draft(c).select(None).unwrap_err(), DraftRefusal::AlreadyDrafted);
}

#[test]
fn a_host_copying_the_bannor_cannot_draft_and_outposts_are_excluded() {
    let (mut g, c) = city(true, 4);
    g.setup.players[P.idx()].host = true;
    assert_eq!(g.player_draft_limit(P), 0);
    g.setup.players[P.idx()].host = false;
    g.cities[c].outpost = true;
    assert_eq!(g.city_draft(c).select(None).unwrap_err(), DraftRefusal::Outpost);
}

/// The perk's own draft leaves 3 population, and comes back in 10 turns scaled as training is.
#[test]
fn citizen_militia_drafts_from_small_cities_at_the_games_speed() {
    let (mut g, c) = city(false, 4);
    g.cities[c].specialty_options = vec![(DRAFT, None, None)];
    assert!(!g.city_can_conscript(c));
    assert!(g.city_choose_specialty(c, 0));
    for (speed, turns) in [("GAMESPEED_QUICK", 7), ("GAMESPEED_NORMAL", 10), ("GAMESPEED_MARATHON", 20)] {
        g.setup.game_speed = g.d.t(speed);
        assert_eq!(g.specialty_draft_turns(), turns);
    }
    g.setup.game_speed = g.d.t("GAMESPEED_NORMAL");
    assert!(g.city_draft_unit(c, None).is_some());
    assert_eq!(g.cities[c].population, 3);
    g.cities[c].drafted = false;
    g.cities[c].specialty_draft_turn -= 10;
    assert_eq!(g.city_draft(c).select(None).unwrap_err(), DraftRefusal::Population(4));
}
