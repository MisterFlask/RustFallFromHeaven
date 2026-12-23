//! What an event's options say they do (`decision::event_effects`), against what the rules do, each
//! in a world built by hand (the entity audit).

use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::structs::EventTriggeredData;
use ffh_core::{Game, GameSetup, PlayerId, TriggeredId};
use ffh_data::*;
use ffh_play::decision::event_effects;
use ffh_play::view::city_name;

const US: PlayerId = PlayerId(0);
const THEM: PlayerId = PlayerId(1);

/// A 20x12 grassland with no unit and no city: player 0 plays the Hippus, player 1 the Bannor.
fn world() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 7);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    for (slot, name) in ["CIVILIZATION_HIPPUS", "CIVILIZATION_BANNOR"].iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = d.leader_heads.keys().find(|&l| d.civilizations[civ].leaders[l]);
    }
    let mut g = Game::new(d, setup);
    g.map_script = std::sync::Arc::new(FractalMapScript::default());
    g.game_init();
    for u in g.units.iter().map(|(u, _)| u).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    g.map = Map::new(g.d, &MapInitData { grid_w: 20, grid_h: 12, ..Default::default() }, g.num_players(), g.num_teams());
    for q in g.map.plot_ids() {
        g.plot_set_plot_type(q, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(q, g.d.t::<TerrainType>("TERRAIN_GRASS"), false);
    }
    g.map_recalculate_areas();
    g.update_plot_groups();
    g
}

fn data(g: &Game) -> EventTriggeredData {
    EventTriggeredData {
        id: TriggeredId(0),
        trigger: g.d.t::<EventTriggerType>("EVENTTRIGGER_TRAIT_ADAPTIVE"),
        turn: g.game_turn(),
        player: US,
        city: None,
        plot_x: -1,
        plot_y: -1,
        unit: None,
        other_player: Some(US),
        other_player_city: None,
        religion: None,
        corporation: None,
        building: None,
        text: String::new(),
        global_text: String::new(),
    }
}

fn effects(g: &Game, event: &str) -> Vec<String> {
    event_effects(g, US, g.d.t::<EventType>(event), &data(g))
}

/// No option shows the name of the function that carries it out (F1170, F1174).
#[test]
fn no_option_shows_a_function_name() {
    let g = world();
    for (event, info) in g.d.events.iter_enumerated() {
        for line in event_effects(&g, US, event, &data(&g)) {
            for name in [&info.python_callback, &info.python_help] {
                assert!(name.is_empty() || !line.contains(name.as_str()), "{}: {line}", info.base.type_);
            }
        }
    }
}

/// The scripted options of the events the rules still fire say what they do (F1170).
#[test]
fn the_live_scripted_options_say_what_they_do() {
    let g = world();
    for (event, words) in [
        ("EVENT_EXPLORE_LAIR_DEPTHS_1", "50%"),
        ("EVENT_EXPLORE_LAIR_DWARF_VS_LIZARDMEN_1", "2 Axemen"),
        ("EVENT_EXPLORE_LAIR_DWARF_VS_LIZARDMEN_2", "2 Lizardmen"),
        ("EVENT_EXPLORE_LAIR_PORTAL_1", "random empty land tile"),
        ("EVENT_PICK_ALIGNMENT_1", "Good"),
        ("EVENT_PICK_ALIGNMENT_2", "Neutral"),
        ("EVENT_PICK_ALIGNMENT_3", "Evil"),
        ("EVENT_LETUM_FRIGUS_3", "Aggressive"),
        ("EVENT_TRAIT_INSANE", "3 random traits"),
        ("EVENT_TRAIT_RAIDERS", "Raiders"),
    ] {
        let lines = effects(&g, event);
        assert!(lines.iter().any(|l| l.contains(words)), "{event}: {lines:?}");
    }
}

/// Each option of Hyborem's Whisper names the city it takes and its civilization (F1174).
#[test]
fn hyborems_whisper_names_the_cities() {
    let mut g = world();
    let veil = g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");
    for (x, y) in [(3, 3), (8, 3), (13, 3), (8, 8)] {
        let c = g.player_init_city(THEM, x, y, true, true);
        g.cities[c].has_religion[veil] = true;
    }
    for n in 1..=3 {
        let c = g.cf_get_ashen_veil_city(n).expect("three cities qualify");
        let lines = effects(&g, &format!("EVENT_HYBOREMS_WHISPER_{n}"));
        assert_eq!(lines, [format!("Take control of {} (Bannor)", city_name(&g, c))]);
    }
}

/// An Adaptive option names the trait gained and exactly those the swap takes (F1170).
#[test]
fn an_adaptive_option_names_the_traits_it_takes() {
    let mut g = world();
    let d = g.d;
    let permanent = d.leader_heads[g.player_get_leader_type(US).expect("a leader")].permanent_trait;
    let trait_of = |name: &str| d.t::<TraitType>(name);
    let lost = ["TRAIT_ARCANE", "TRAIT_CREATIVE"].map(trait_of).into_iter().find(|&t| permanent != Some(t)).unwrap();
    let kept = ["TRAIT_FINANCIAL", "TRAIT_ORGANIZED"].map(trait_of).into_iter().find(|&t| permanent != Some(t)).unwrap();
    g.player_set_has_trait(US, lost, true);
    g.player_set_has_trait(US, kept, true);
    g.players[US].card_traits.push(kept);
    let insane = effects(&g, "EVENT_TRAIT_INSANE");
    // The card's trait stays, and those no choice gives: the Hippus' own Horselord (F1185).
    let insane_trait = trait_of("TRAIT_INSANE");
    let stay: Vec<TraitType> = d.traits.keys().filter(|&t| t != insane_trait && g.players[US].traits[t] && (t == kept || !d.traits[t].selectable)).collect();
    assert!(stay.contains(&trait_of("TRAIT_HORSELORD")) && stay.contains(&kept));
    let names: Vec<&str> = stay.iter().map(|&t| d.text.name(&d.traits[t].base.description)).collect();
    assert_eq!(insane, [format!("Lose your traits except Insane, {}; gain 3 random traits", names.join(", "))]);
    let before: Vec<TraitType> = d.traits.keys().filter(|&t| g.players[US].traits[t]).collect();

    let event = d.t::<EventType>("EVENT_TRAIT_SPIRITUAL");
    let lines = effects(&g, "EVENT_TRAIT_SPIRITUAL");
    assert_eq!(lines[0], "Gain the Spiritual trait");
    let id = g.player_add_event_triggered(US, data(&g));
    g.player_apply_event(US, event, id, true);
    assert!(!g.players[US].traits[lost] && g.players[US].traits[kept]);
    let gone: Vec<&str> = before.into_iter().filter(|&t| !g.players[US].traits[t]).map(|t| d.text.name(&d.traits[t].base.description)).collect();
    assert_eq!(lines[1..], [format!("Lose: {}", gone.join(", "))]);
}

/// A unit's line names the civilization's own unit of the class (F1178).
#[test]
fn an_option_names_the_unit_the_player_gets() {
    let g = world();
    let lines = effects(&g, "EVENT_MAGNADINE_HIRE_UNITS_MERCENARY");
    assert!(lines.iter().any(|l| l == "1 x Mounted Mercenary"), "{lines:?}");
}

/// An option that gives a promotion to a class or a combat type of units names both (F698).
#[test]
fn a_promotion_for_a_kind_of_unit_is_shown() {
    let g = world();
    let d = g.d;
    let lines = effects(&g, "EVENT_HORSESHOE_1");
    let promotion = d.text.name(&d.promotions[d.t::<PromotionType>("PROMOTION_FLANKING1")].base.description);
    assert!(lines.iter().any(|l| l.contains(promotion) && l.contains("Horseman")), "{lines:?}");
    let (event, promotion) = d
        .events
        .iter_enumerated()
        .find_map(|(e, info)| info.unit_combat_promotion.iter().find_map(|p| *p).map(|p| (e, p)))
        .expect("an event promotes a combat type");
    let promotion = d.text.name(&d.promotions[promotion].base.description);
    let lines = event_effects(&g, US, event, &data(&g));
    assert!(lines.iter().any(|l| l.contains(promotion) && l.contains("present and future")), "{lines:?}");
}
