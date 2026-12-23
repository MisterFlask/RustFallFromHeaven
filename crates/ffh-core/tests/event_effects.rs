//! What events and event-like results give and what they tell the player, each in a world built by
//! hand (the entity audit).

use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::structs::EventTriggeredData;
use ffh_core::{CityId, Game, GameSetup, PlayerId, TriggeredId, UnitId};
use ffh_data::*;

const US: PlayerId = PlayerId(0);

/// A 12x10 grassland with a city of player 0 (`civ`) at (5, 5) and no unit; the log on.
fn world(civ: &str) -> (Game, CityId) {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    let civ = d.t::<CivilizationType>(civ);
    setup.players[0].civ = Some(civ);
    setup.players[0].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    let mut g = Game::new(d, setup);
    g.map_script = std::sync::Arc::new(FractalMapScript::default());
    g.game_init();
    for u in g.units.iter().map(|(u, _)| u).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    g.map = Map::new(g.d, &MapInitData { grid_w: 12, grid_h: 10, ..Default::default() }, g.num_players(), g.num_teams());
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, g.d.t::<TerrainType>("TERRAIN_GRASS"), false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    let c = g.player_init_city(US, 5, 5, true, true);
    g.log.enabled = true;
    g.log.entries.clear();
    (g, c)
}

/// The messages player 0 got.
fn told(g: &Game) -> Vec<&str> {
    g.log.entries.iter().filter(|e| e.player == Some(US.0)).map(|e| e.text.as_str()).collect()
}

/// Applies `event` of `trigger` to player 0, with its city and unit.
fn apply(g: &mut Game, trigger: &str, event: &str, city: Option<CityId>, unit: Option<UnitId>) {
    let d = g.d;
    let data = EventTriggeredData {
        id: TriggeredId(0),
        trigger: d.t::<EventTriggerType>(trigger),
        turn: g.game_turn(),
        player: US,
        city,
        plot_x: 5,
        plot_y: 5,
        unit,
        other_player: Some(US),
        other_player_city: None,
        religion: None,
        corporation: None,
        building: None,
        text: String::new(),
        global_text: String::new(),
    };
    let id = g.player_add_event_triggered(US, data);
    let event = d.t::<EventType>(event);
    let refusal = g.player_get_event_triggered(US, id).and_then(|data| g.player_event_refusal(US, event, data));
    assert!(refusal.is_none(), "{refusal:?}");
    g.player_apply_event(US, event, id, true);
}

/// The Cauldron names the unit that rises (F588).
#[test]
fn mokkas_cauldron_names_the_risen_unit() {
    let (mut g, c) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_MOKKAS_CAULDRON"), 1);
    let u = g.player_init_unit(US, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, None, None);
    let risen = g.cf_get_unholy_version(u).expect("a warrior has an unholy version");
    g.log.entries.clear();
    g.ev_unit_killed(u, None);
    let name = d.text.name(&d.units[risen].base.description);
    let lines = told(&g);
    assert!(lines.iter().any(|t| t.contains("Cauldron") && t.contains(name)), "{lines:?}");
    assert!(lines.iter().all(|t| !t.contains("%s1")), "{lines:?}");
}

/// Only a lair's treasure map was found in a lair (F612).
#[test]
fn an_events_treasure_map_was_not_found_in_a_lair() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let trigger = d.t::<EventTriggerType>("EVENTTRIGGER_GODSLAYER");
    g.player_init_triggered_data(US, trigger, true, None, 5, 5, Some(US), None, None, None, None, None);
    let godslayer = d.t::<UnitType>("EQUIPMENT_GODSLAYER");
    assert!(g.players[US].units.iter().any(|&u| g.units[u].unit_type == godslayer), "the Godslayer is placed");
    let lines = told(&g);
    // The map names what it leads to (F1286).
    let map = d.text.get("TXT_KEY_MESSAGE_GODSLAYER_MAP");
    assert!(map.contains("Godslayer") && lines.contains(&map), "{lines:?}");
    assert!(!lines.contains(&d.text.get("TXT_KEY_MESSAGE_EXPLORE_LAIR_TREASURE")), "{lines:?}");
}

/// The portal in a lair says that the unit came out elsewhere (F981's sibling).
#[test]
fn the_lair_portal_says_where_the_unit_went() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let u = g.player_init_unit(US, g.d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, None, None);
    let from = g.unit_plot(u);
    apply(&mut g, "EVENTTRIGGER_EXPLORE_LAIR_PORTAL", "EVENT_EXPLORE_LAIR_PORTAL_1", None, Some(u));
    assert_ne!(g.unit_plot(u), from);
    assert!(told(&g).contains(&g.d.text.get("TXT_KEY_MESSAGE_EXPLORE_LAIR_PORTAL")));
}

/// A Champion hired with iron weapons in a city that arms it already holds the better weapons
/// alone (F1177).
#[test]
fn a_hired_unit_has_one_kind_of_weapons() {
    for (bonus, best) in [
        (None, "PROMOTION_IRON_WEAPONS"),
        (Some("BONUS_COPPER"), "PROMOTION_IRON_WEAPONS"),
        (Some("BONUS_MITHRIL"), "PROMOTION_MITHRIL_WEAPONS"),
    ] {
        let (mut g, c) = world("CIVILIZATION_HIPPUS");
        let d = g.d;
        let team = g.players[US].team;
        g.team_set_has_tech(team, d.t::<TechType>("TECH_IRON_WORKING"), true, Some(US), false, false);
        g.players[US].gold = 1000;
        if let Some(bonus) = bonus {
            let bonus = d.t::<BonusType>(bonus);
            g.city_change_num_bonuses(c, bonus, 1);
            assert!(g.city_has_bonus(c, bonus));
        }
        apply(&mut g, "EVENTTRIGGER_MAGNADINE_HIRE_UNITS", "EVENT_MAGNADINE_HIRE_UNITS_CHAMPION", Some(c), None);
        let class = d.t::<UnitClassType>("UNITCLASS_CHAMPION");
        let hired = g.players[US].units.iter().copied().find(|&u| d.units[g.units[u].unit_type].unit_class_type == Some(class)).expect("hired");
        let held: Vec<&str> = ["PROMOTION_BRONZE_WEAPONS", "PROMOTION_IRON_WEAPONS", "PROMOTION_MITHRIL_WEAPONS"]
            .into_iter()
            .filter(|&w| g.units[hired].has_promotion[d.t::<PromotionType>(w)])
            .collect();
        assert_eq!(held, [best], "{bonus:?}");
    }
}

/// An event that sends a mustering unit to another capital ends its muster at once (F1297's
/// sibling).
#[test]
fn a_pilgrimage_ends_the_units_muster() {
    use ffh_core::army::Station;
    let (mut g, c) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let them = PlayerId(1);
    g.setup.players[1].civ = Some(d.t::<CivilizationType>("CIVILIZATION_MALAKIM"));
    let capital = g.player_init_city(them, 9, 5, true, true);
    g.player_set_capital_city(them, Some(capital));
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let u = g.player_init_unit(US, warrior, 5, 5, None, None);
    let a = g.army_form(US, &[u]).unwrap();
    g.army_muster(US, a, &[warrior], None).unwrap();
    assert_eq!(g.armies[a].station, Station::Muster(c));
    apply(&mut g, "EVENTTRIGGER_MALAKIM_PILGRIMAGE", "EVENT_MALAKIM_PILGRIMAGE_1", None, Some(u));
    assert_eq!(g.unit_plot(u), g.city_plot(capital));
    assert_eq!(g.armies[a].station, Station::None);
    assert!(g.cities[c].order_queue.iter().all(|o| o.muster.is_none()));
}

/// The disciple of a founded religion's tech goes to the player that learns it, not to another of
/// the same civilization.
#[test]
fn a_later_learner_s_disciple_is_the_learner_s_alone() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let them = PlayerId(1);
    g.setup.players[1].civ = g.setup.players[0].civ;
    g.player_init_city(them, 9, 5, true, true);
    let disciple = d.t::<UnitType>("UNIT_DISCIPLE_THE_ORDER");
    let count = |g: &Game, p: PlayerId| g.players[p].units.iter().filter(|&&u| g.units[u].unit_type == disciple).count();
    g.religion_game_turn_founded[d.t::<ReligionType>("RELIGION_THE_ORDER")] = 1;
    let team = g.players[US].team;
    g.ev_tech_acquired(d.t::<TechType>("TECH_ORDERS_FROM_HEAVEN"), team, Some(US), false);
    assert_eq!((count(&g, US), count(&g, them)), (1, 0));
}
