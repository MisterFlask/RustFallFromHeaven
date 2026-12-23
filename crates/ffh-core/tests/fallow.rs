//! A player that ignores food (the Fallow trait: the Infernals, the Necropolis): its plots give no
//! food, its cities eat none, and nothing is worth its food or its health to it.
use ffh_core::city::specialties::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::map::{Map, MapInitData};
use ffh_core::setup::GameSetup;
use ffh_data::*;

const P: PlayerId = PlayerId(0);

/// Two civilizations on a map of `terrain`, flat, without water, resources or units; player 0 holds
/// one city of 6 content citizens at (8, 5).
fn game(terrain: &str) -> (Game, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    for (i, (civ, leader)) in [("CIVILIZATION_BANNOR", "LEADER_SABATHIEL"), ("CIVILIZATION_ELOHIM", "LEADER_EINION")].into_iter().enumerate() {
        setup.players[i].civ = Some(d.t::<CivilizationType>(civ));
        setup.players[i].leader = Some(d.t::<LeaderHeadType>(leader));
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    g.map = Map::new(d, &MapInitData { grid_w: 20, grid_h: 11, ..Default::default() }, g.num_players(), g.num_teams());
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, d.t(terrain), false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let c = g.player_init_city(P, 8, 5, true, true);
    g.city_change_extra_happiness(c, 20);
    g.city_set_population(c, 6);
    (g, c)
}

fn ignore_food(g: &mut Game) {
    g.players[P].ignore_food = true;
    g.player_update_yield(P);
}

/// The food a city makes less what its citizens would eat is no shortage where they eat nothing.
#[test]
fn a_city_that_ignores_food_does_not_starve() {
    let (mut g, c) = game("TERRAIN_GRASS");
    ignore_food(&mut g);
    assert!(g.city_yield_rate(c, YieldType::YIELD_FOOD) < g.city_food_consumption(c, false, 0));
    assert_eq!(g.city_food_difference(c, true), 0);
    assert_eq!(g.city_food_difference(c, false), 0);
}

/// Food and growth are no perks for a city that never grows by food; an offer made before a player
/// that ignores food took the city is drawn anew, any other stays.
#[test]
fn a_city_that_ignores_food_is_offered_no_food_perk() {
    let (mut g, c) = game("TERRAIN_GRASS");
    g.players[P].human = true;
    g.city_set_culture_level(c, Some(CultureLevelType::from_usize(3)), true);
    let dead = [FOOD, DOUBLE_GROWTH];
    assert!(dead.iter().all(|&s| g.city_specialty_eligible(c, s)));
    g.cities[c].specialty_options = vec![(CULTURE, None, None), (WONDERS, None, None), (DRAFT, None, None)];
    ignore_food(&mut g);
    assert!(dead.iter().all(|&s| !g.city_specialty_eligible(c, s)));
    g.city_offer_specialty(c);
    assert_eq!(g.cities[c].specialty_options.iter().map(|o| o.0).collect::<Vec<_>>(), [CULTURE, WONDERS, DRAFT], "a live offer stays");
    g.cities[c].specialty_options = vec![(FOOD, None, None), (DOUBLE_GROWTH, None, None), (CULTURE, None, None)];
    g.city_offer_specialty(c);
    let options = &g.cities[c].specialty_options;
    assert_eq!(options.len(), 3);
    assert!(options.iter().all(|o| !dead.contains(&o.0)), "{options:?}");
}

/// Corn's health is worth nothing to a player that ignores food, wine's happiness nothing to one
/// whose cities know no unhappiness; copper is needed by units whoever the player is.
#[test]
fn a_resource_is_worth_what_the_player_can_use_of_it() {
    let (mut g, c) = game("TERRAIN_GRASS");
    let d = g.d;
    let (corn, wine, copper) = (d.t::<BonusType>("BONUS_CORN"), d.t::<BonusType>("BONUS_WINE"), d.t::<BonusType>("BONUS_COPPER"));
    let val = |g: &Game, b| g.player_ai_base_bonus_val(P, b);
    let useless = |g: &Game| [corn, wine, copper].map(|b| g.player_bonus_is_useless(P, b));
    let (corn_val, wine_val) = (val(&g, corn), val(&g, wine));
    assert_eq!(useless(&g), [false, false, false]);
    ignore_food(&mut g);
    assert_eq!(val(&g, corn), corn_val - 10 * d.bonuses[corn].health);
    assert_eq!(val(&g, wine), wine_val);
    assert_eq!(useless(&g), [true, false, false]);
    g.city_change_no_unhappiness_count(c, 1);
    assert_eq!(val(&g, wine), wine_val - 10 * d.bonuses[wine].happiness);
    assert_eq!(useless(&g), [true, true, false]);
}

/// A site is judged by what its plots give the player: grassland and corn feed a city that eats and
/// give nothing to one that ignores food, which settles on the hammers of plains.
#[test]
fn a_site_without_hammers_or_commerce_is_none_for_a_player_that_ignores_food() {
    let site = |g: &Game| g.player_ai_found_value(P, 13, 5, -1, false, &[]);
    let (mut g, _) = game("TERRAIN_GRASS");
    for (x, y) in [(12, 4), (14, 4), (12, 6), (14, 6)] {
        let q = g.map.plot_xy(x, y).unwrap();
        g.plot_set_bonus_type(q, Some(g.d.t("BONUS_CORN")));
    }
    assert!(site(&g) > 0, "corn makes the site for a player that eats");
    ignore_food(&mut g);
    assert_eq!(site(&g), 0, "no plot of it gives anything but food");
    let (mut g, _) = game("TERRAIN_PLAINS");
    ignore_food(&mut g);
    assert!(site(&g) > 0, "every plot gives a hammer");
}
