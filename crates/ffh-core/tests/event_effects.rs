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

/// The portal leads to no Volcano and into no city, even one without a unit (F1748).
#[test]
fn the_lair_portal_leads_to_open_land() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let theirs = g.player_init_city(PlayerId(1), 9, 5, true, true);
    let theirs = g.city_plot(theirs);
    for u in g.map.plots[theirs].units.clone() {
        g.unit_kill(u, false, None);
    }
    let u = g.player_init_unit(US, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, None, None);
    let from = g.unit_plot(u);
    let open = g.map.plot_xy(2, 2).unwrap();
    let volcano = d.t::<FeatureType>("FEATURE_VOLCANO");
    for q in g.map.plot_ids() {
        if q != open && g.map.plots[q].plot_city.is_none() {
            g.plot_set_feature_type(q, Some(volcano));
        }
    }
    apply(&mut g, "EVENTTRIGGER_EXPLORE_LAIR_PORTAL", "EVENT_EXPLORE_LAIR_PORTAL_1", None, Some(u));
    assert_eq!(g.unit_plot(u), open);
    // Without open land, the only empty land is their city's: the unit stays.
    g.unit_set_xy(u, 5, 5, false);
    for q in g.map.plot_ids() {
        if g.map.plots[q].plot_city.is_none() {
            g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
        }
    }
    apply(&mut g, "EVENTTRIGGER_EXPLORE_LAIR_PORTAL", "EVENT_EXPLORE_LAIR_PORTAL_1", None, Some(u));
    assert_eq!(g.unit_plot(u), from);
}

/// What appears beside a unit or a city does not appear on a Volcano (F1748's sibling).
#[test]
fn a_clear_plot_is_no_volcano() {
    let (mut g, _) = world("CIVILIZATION_BANNOR");
    let volcano = g.d.t::<FeatureType>("FEATURE_VOLCANO");
    let at = g.map.plot_xy(2, 2).unwrap();
    for x in 1..=3 {
        for y in 1..=3 {
            let q = g.map.plot_xy(x, y).unwrap();
            g.plot_set_feature_type(q, Some(volcano));
        }
    }
    assert_eq!(g.cf_find_clear_plot(None, at), None);
    let open = g.map.plot_xy(3, 1).unwrap();
    g.plot_set_feature_type(open, None);
    assert_eq!(g.cf_find_clear_plot(None, at), Some(open));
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

/// Players 0 and 1 at war, with nothing of a declaration.
fn at_war(g: &mut Game) {
    let (us, them) = (g.players[US].team, g.players[PlayerId(1)].team);
    g.teams[us].at_war[them] = true;
    g.teams[them].at_war[us] = true;
}

/// The illusions player 0 owns.
fn illusions(g: &Game) -> Vec<UnitId> {
    let illusion = g.d.t::<PromotionType>("PROMOTION_ILLUSION");
    g.players[US].units.iter().copied().filter(|&u| g.units[u].has_promotion[illusion]).collect()
}

/// The Hall of Mirrors copies the enemy it sees, not one it does not see nor an item, and the copy
/// has no item of its own to leave behind (F1370, F1484).
#[test]
fn the_hall_of_mirrors_copies_a_visible_enemy_without_its_items() {
    let (mut g, c) = world("CIVILIZATION_BALSERAPHS");
    let d = g.d;
    let them = PlayerId(1);
    at_war(&mut g);
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_HALL_OF_MIRRORS"), 1);
    let (orthus, axe) = (d.t::<UnitType>("UNIT_ORTHUS"), d.t::<UnitType>("EQUIPMENT_ORTHUSS_AXE"));
    let held = d.t::<PromotionType>("PROMOTION_ORTHUSS_AXE");
    let hero = g.player_init_unit(them, orthus, 6, 5, None, None);
    assert!(g.units[hero].has_promotion[held]);
    // On the last tile the Hall looks at: an item and a unit nobody sees.
    g.player_init_unit(them, axe, 6, 6, None, None);
    let spy = g.player_init_unit(them, d.t::<UnitType>("UNIT_WARRIOR"), 6, 6, None, None);
    g.unit_set_has_promotion(spy, d.t::<PromotionType>("PROMOTION_INVISIBLE"), true);
    let team = g.players[US].team;
    assert!(g.unit_is_visible_to(hero, team) && !g.unit_is_visible_to(spy, team));

    g.ev_city_do_turn(c, US);
    let copies = illusions(&g);
    assert_eq!(copies.iter().map(|&u| g.units[u].unit_type).collect::<Vec<_>>(), [orthus]);
    let copy = copies[0];
    assert_eq!(g.units[copy].duration, 3);
    assert!(d.promotions.keys().all(|p| !d.promotions[p].equipment || !g.units[copy].has_promotion[p]), "an illusion carries no item");
    g.unit_kill(copy, false, None);
    assert!(g.players[US].units.iter().all(|&u| g.units[u].unit_type != axe), "no second axe");
    assert!(g.units[hero].has_promotion[held], "the hero keeps his own");
}

/// The Hall's copy of a unit that deserts an owner of another faith serves none: it stays its 3 turns,
/// and does not count among the units ever made (F1876).
#[test]
fn the_hall_of_mirrors_copy_of_a_high_priest_stays_three_turns() {
    let (mut g, c) = world("CIVILIZATION_BALSERAPHS");
    let d = g.d;
    at_war(&mut g);
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_HALL_OF_MIRRORS"), 1);
    let priest = d.t::<UnitType>("UNIT_HIGH_PRIEST_OF_THE_ORDER");
    let class = d.units[priest].unit_class_type.expect("a class");
    g.player_init_unit(PlayerId(1), priest, 6, 5, None, None);
    let made = (g.unit_created_count[priest], g.unit_class_created_count[class]);
    g.ev_city_do_turn(c, US);
    let copies = illusions(&g);
    assert_eq!(copies.iter().map(|&u| g.units[u].unit_type).collect::<Vec<_>>(), [priest]);
    assert_eq!((g.unit_created_count[priest], g.unit_class_created_count[class]), made);
    assert!(!g.unit_type_stays_with(priest, US), "a real one would leave");
    for left in [2, 1, 0] {
        assert!(!g.units[copies[0]].death_delay);
        g.unit_do_turn(copies[0]);
        assert_eq!(g.units[copies[0]].duration, left);
    }
    assert!(g.units[copies[0]].death_delay, "its time is up");
}

/// The Hall's copy of an immortal unit is gone when it falls: it is not reborn in the capital (F1894).
#[test]
fn the_hall_of_mirrors_copy_of_an_immortal_unit_is_not_reborn() {
    let (mut g, c) = world("CIVILIZATION_BALSERAPHS");
    let d = g.d;
    at_war(&mut g);
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_HALL_OF_MIRRORS"), 1);
    let foe = g.player_init_unit(PlayerId(1), d.t::<UnitType>("UNIT_SKULD"), 6, 5, None, None);
    assert!(g.unit_is_immortal(foe));
    g.ev_city_do_turn(c, US);
    let copy = illusions(&g)[0];
    g.unit_kill(copy, false, None);
    assert!(!g.units.contains(copy));
}

/// An event that disbands a unit does so for good, also an immortal one (F1872).
#[test]
fn an_immortal_unit_an_event_disbands_is_not_reborn() {
    let (mut g, c) = world("CIVILIZATION_BANNOR");
    let d = g.d;
    let u = g.player_init_unit(US, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, None, None);
    g.unit_set_has_promotion(u, d.t::<PromotionType>("PROMOTION_IMMORTAL"), true);
    assert!(g.unit_is_immortal(u) && g.player_get_capital_city(US) == Some(c));
    apply(&mut g, "EVENTTRIGGER_WAR_GAMES", "EVENT_WAR_GAMES_1", None, Some(u));
    assert!(!g.units.contains(u));
}

/// A golem given Perfect Sight in its city sees hidden units from there at once, and takes that sight
/// away with it (F1842).
#[test]
fn perfect_sight_gained_on_the_map_sees_from_there() {
    let (mut g, c) = world("CIVILIZATION_LUCHUIRP");
    let d = g.d;
    let sight = d.t::<PromotionType>("PROMOTION_PERFECT_SIGHT");
    at_war(&mut g);
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_PALLENS_ENGINE"), 1);
    let foe = g.player_init_unit(PlayerId(1), d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, None, None);
    g.unit_set_has_promotion(foe, d.t::<PromotionType>("PROMOTION_HIDDEN"), true);
    let team = g.players[US].team;
    let (at, kind) = (g.unit_plot(foe), g.unit_get_invisible_type(foe).expect("hidden"));
    // How often the foe's tile is seen for hidden units, and whether we see the foe.
    let seen = |g: &Game| (g.map.plots[at].invisible_visibility_count[team][kind], !g.unit_is_invisible(foe, team, true));
    assert_eq!(seen(&g), (0, false));
    let golem = g.player_init_unit(US, d.t::<UnitType>("UNIT_WOOD_GOLEM"), 5, 5, None, None);
    g.ev_unit_built(c, golem);
    assert!(g.units[golem].has_promotion[sight]);
    assert_eq!(seen(&g), (1, true), "from its city");
    g.unit_set_xy(golem, 0, 0, false);
    assert_eq!(seen(&g), (0, false), "gone");
    g.unit_set_xy(golem, 5, 5, false);
    assert_eq!(seen(&g), (1, true), "back");
    g.unit_set_has_promotion(golem, sight, false);
    assert_eq!(seen(&g), (0, false), "without the promotion");
}

/// A visible hidden-nationality raider is an enemy unit whoever sent it (F1484).
#[test]
fn the_hall_of_mirrors_copies_a_raider_of_a_civilization_at_peace() {
    let (mut g, c) = world("CIVILIZATION_BALSERAPHS");
    let d = g.d;
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_HALL_OF_MIRRORS"), 1);
    let warrior = d.t::<UnitType>("UNIT_WARRIOR");
    let raider = g.player_init_unit(PlayerId(1), warrior, 6, 5, None, None);
    g.ev_city_do_turn(c, US);
    assert!(illusions(&g).is_empty(), "no enemy");
    g.unit_set_has_promotion(raider, d.t::<PromotionType>("PROMOTION_HIDDEN_NATIONALITY"), true);
    g.ev_city_do_turn(c, US);
    assert_eq!(illusions(&g).iter().map(|&u| g.units[u].unit_type).collect::<Vec<_>>(), [warrior]);
}

/// The fall of a hero's illusion costs its owner no trait; the hero's own does (F1418).
#[test]
fn a_heros_illusion_falls_without_costing_a_trait() {
    for name in ["UNIT_HYBOREM", "UNIT_BASIUM", "UNIT_AURIC_ASCENDED"] {
        let (mut g, _) = world("CIVILIZATION_BALSERAPHS");
        let d = g.d;
        let traits = |g: &Game| d.traits.keys().filter(|&t| g.players[US].traits[t]).collect::<Vec<_>>();
        let before = traits(&g);
        assert!(!before.is_empty());
        let foe = g.player_init_unit(PlayerId(1), d.t::<UnitType>("UNIT_WARRIOR"), 8, 5, None, None);
        let copy = g.player_init_unit(US, d.t::<UnitType>(name), 5, 5, None, None);
        g.unit_set_has_promotion(copy, d.t::<PromotionType>("PROMOTION_ILLUSION"), true);
        g.units[copy].duration = 3;
        g.py_post_combat_lost(copy, foe);
        assert_eq!(traits(&g), before, "{name}'s illusion");
        let hero = g.player_init_unit(US, d.t::<UnitType>(name), 5, 5, None, None);
        g.py_post_combat_lost(hero, foe);
        assert_ne!(traits(&g), before, "{name}");
    }
}

/// The Citadel of Light's fire spares a permanent improvement on the tile it burns (F1489).
#[test]
fn the_citadels_fire_spares_a_permanent_improvement() {
    let (mut g, c) = world("CIVILIZATION_MALAKIM");
    let d = g.d;
    at_war(&mut g);
    g.city_set_num_real_building(c, d.t::<BuildingType>("BUILDING_CITADEL_OF_LIGHT"), 1);
    let smoke = d.t::<ImprovementType>("IMPROVEMENT_SMOKE");
    let foe = g.player_init_unit(PlayerId(1), d.t::<UnitType>("UNIT_WARRIOR"), 7, 5, None, None);
    let plot = g.unit_plot(foe);
    g.plot_set_feature_type(plot, Some(d.t::<FeatureType>("FEATURE_FOREST")));
    for (name, burns) in [("IMPROVEMENT_SEVEN_PINES", false), ("IMPROVEMENT_LUMBERMILL", true)] {
        let improvement = d.t::<ImprovementType>(name);
        assert_eq!(d.improvements[improvement].permanent, !burns);
        g.plot_set_improvement_type(plot, Some(improvement));
        // (21% a turn.)
        for _ in 0..200 {
            g.ev_city_do_turn(c, US);
            if g.map.plots[plot].improvement_type == Some(smoke) {
                break;
            }
        }
        assert_eq!(g.map.plots[plot].improvement_type, Some(if burns { smoke } else { improvement }));
    }
    assert!(g.units[foe].damage > 0, "it was the target");
}

/// A Vampire keeps the role it is made for, whoever owns it, and is an attacker without one (F1438).
#[test]
fn a_vampire_keeps_the_role_it_is_made_for() {
    let (mut g, _) = world("CIVILIZATION_KURIOTATES");
    let d = g.d;
    let guard = Some(UnitAIType::UNITAI_CITY_DEFENSE);
    for name in ["UNIT_VAMPIRE", "UNIT_VAMPIRE_LORD"] {
        let vampire = d.t::<UnitType>(name);
        let u = g.player_init_unit(US, vampire, 5, 5, guard, None);
        assert_eq!(g.units[u].ai_type, guard, "{name}");
        let u = g.player_init_unit(US, vampire, 5, 5, None, None);
        assert_eq!(g.units[u].ai_type, Some(UnitAIType::UNITAI_ATTACK), "{name}");
    }
}

/// Blood of the Phoenix gives Immortal to the living units, not to a city guard, which is never
/// reborn, nor to a unit that is not alive (F1694).
#[test]
fn blood_of_the_phoenix_skips_the_city_guards() {
    let (mut g, c) = world("CIVILIZATION_KURIOTATES");
    let d = g.d;
    let immortal = d.t::<PromotionType>("PROMOTION_IMMORTAL");
    let units = ["UNIT_WARRIOR", "UNIT_TOWN_GUARD", "UNIT_SKELETON"].map(|name| g.player_init_unit(US, d.t::<UnitType>(name), 5, 5, None, None));
    assert!(g.unit_is_city_guard(units[1]) && g.unit_is_alive(units[1]) && !g.unit_is_alive(units[2]));
    g.ev_project_built(c, d.t::<ProjectType>("PROJECT_BLOOD_OF_THE_PHOENIX"));
    assert_eq!(units.map(|u| g.units[u].has_promotion[immortal]), [true, false, false]);
}
