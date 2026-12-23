//! What an event's options say they do (`decision::event_effects`), against what the rules do, each
//! in a world built by hand (the entity audit).

use ffh_core::map::{Map, MapInitData};
use ffh_core::mapscript::FractalMapScript;
use ffh_core::structs::EventTriggeredData;
use ffh_core::{Game, GameSetup, PlayerId, TriggeredId};
use ffh_data::*;
use ffh_play::decision::{event_effects, pending_event, Pending};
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
    let names: Vec<&str> = std::iter::once(insane_trait).chain(stay).map(|t| d.text.name(&d.traits[t].base.description)).collect();
    assert_eq!(insane, [format!("Lose your traits except {}; gain 3 random traits", ffh_play::names::and_list(&names))]);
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

/// The Adaptive option for the trait held now keeps it (F1290).
#[test]
fn an_adaptive_option_for_the_held_trait_keeps_it() {
    let mut g = world();
    let d = g.d;
    let permanent = d.leader_heads[g.player_get_leader_type(US).expect("a leader")].permanent_trait;
    let (held, event) = [("TRAIT_CREATIVE", "EVENT_TRAIT_CREATIVE"), ("TRAIT_ARCANE", "EVENT_TRAIT_ARCANE")]
        .into_iter()
        .map(|(t, e)| (d.t::<TraitType>(t), e))
        .find(|&(t, _)| permanent != Some(t))
        .unwrap();
    let name = d.text.name(&d.traits[held].base.description);
    g.player_set_has_trait(US, held, false);
    assert_eq!(effects(&g, event)[0], format!("Gain the {name} trait"));
    g.player_set_has_trait(US, held, true);
    assert_eq!(effects(&g, event)[0], format!("Keep the {name} trait"));
    let aggressive = d.t::<TraitType>("TRAIT_AGGRESSIVE");
    for (has, verb) in [(false, "Gain"), (true, "Keep")] {
        g.player_set_has_trait(US, aggressive, has);
        assert_eq!(effects(&g, "EVENT_LETUM_FRIGUS_3"), [format!("{verb} the Aggressive trait")]);
    }
}

/// Every Adaptive option carries the trait whose help the popup shows (F1289).
#[test]
fn an_adaptive_option_carries_its_trait() {
    let mut g = world();
    let d = g.d;
    let id = g.player_add_event_triggered(US, data(&g));
    let popup = pending_event(&g, US, id).expect("the popup");
    assert!(!popup.options.is_empty());
    let traits: Vec<TraitType> = popup.options.iter().map(|o| o.gains.unwrap_or_else(|| panic!("{} has no trait", d.events[o.event].base.type_))).collect();
    for (o, &t) in popup.options.iter().zip(&traits) {
        assert_eq!(d.events[o.event].base.type_.strip_prefix("EVENT_"), Some(d.traits[t].base.type_.as_str()));
    }
    let json = Pending { events: vec![popup], ..Default::default() }.to_json().to_string();
    for t in traits {
        assert!(json.contains(&format!("[\"TraitType\",{}]", t.idx())), "{json}");
    }
}

/// The Godslayer's popup says that its answer gives the sword, and that no answer gives none (F1286).
#[test]
fn the_godslayers_popup_says_what_it_gives() {
    let mut g = world();
    let d = g.d;
    let fired = EventTriggeredData { trigger: d.t::<EventTriggerType>("EVENTTRIGGER_GODSLAYER"), ..data(&g) };
    let id = g.player_add_event_triggered(US, fired);
    let popup = pending_event(&g, US, id).expect("the popup");
    assert!(!popup.options.is_empty());
    for o in &popup.options {
        assert!(o.effects.iter().any(|l| l.contains("Gain the Godslayer") && l.contains("land tile")), "{:?}", o.effects);
        assert!(o.effects.iter().any(|l| l.contains("without an answer")), "{:?}", o.effects);
    }
    let event = popup.options[0].event;
    g.player_apply_event(US, event, id, true);
    let godslayer = d.t::<UnitType>("EQUIPMENT_GODSLAYER");
    assert!(g.players[US].units.iter().any(|&u| g.units[u].unit_type == godslayer));
}

/// The dwarves and lizardmen of a lair: the options name the weapons the barbarians' techs give
/// both sides, as the units then have them (F1284).
#[test]
fn the_dwarves_and_lizardmen_name_their_weapons() {
    let d = ffh_data::global();
    let (bronze, poison) = (d.t::<PromotionType>("PROMOTION_BRONZE_WEAPONS"), d.t::<PromotionType>("PROMOTION_POISONED_BLADE"));
    let (axeman, lizardman) = (d.t::<UnitType>("UNIT_AXEMAN"), d.t::<UnitType>("UNIT_LIZARDMAN"));
    for (has_bronze, has_poison, axemen, lizardmen) in [
        (false, false, "Axemen (Dwarven)", "Lizardmen"),
        (true, false, "Axemen (Dwarven, Bronze Weapons)", "Lizardmen"),
        (false, true, "Axemen (Dwarven)", "Lizardmen (Poisoned Blade)"),
        (true, true, "Axemen (Dwarven, Bronze Weapons)", "Lizardmen (Poisoned Blade)"),
    ] {
        for (event, gained, hostile) in [
            ("EVENT_EXPLORE_LAIR_DWARF_VS_LIZARDMEN_1", axemen, lizardmen),
            ("EVENT_EXPLORE_LAIR_DWARF_VS_LIZARDMEN_2", lizardmen, axemen),
        ] {
            let mut g = world();
            let barbarians = g.players[g.barbarian_player()].team;
            g.team_set_has_tech(barbarians, d.t::<TechType>("TECH_BRONZE_WORKING"), has_bronze, None, false, false);
            g.team_set_has_tech(barbarians, d.t::<TechType>("TECH_HUNTING"), has_poison, None, false, false);
            assert_eq!(effects(&g, event), [format!("Gain 2 {gained}; 3 barbarian {hostile} appear on an adjacent tile")]);
            let u = g.player_init_unit(US, d.t::<UnitType>("UNIT_WARRIOR"), 5, 5, None, None);
            let trigger = d.t::<EventTriggerType>("EVENTTRIGGER_EXPLORE_LAIR_DWARF_VS_LIZARDMEN");
            let fired = EventTriggeredData { trigger, plot_x: 5, plot_y: 5, unit: Some(u), ..data(&g) };
            let id = g.player_add_event_triggered(US, fired);
            g.player_apply_event(US, d.t::<EventType>(event), id, true);
            let mut seen = 0;
            for (_, unit) in g.units.iter() {
                if unit.unit_type == axeman {
                    assert_eq!(unit.has_promotion[bronze], has_bronze, "{event}: {axemen}");
                    seen += 1;
                } else if unit.unit_type == lizardman {
                    assert_eq!(unit.has_promotion[poison], has_poison, "{event}: {lizardmen}");
                    seen += 1;
                }
            }
            assert_eq!(seen, 5, "{event}");
        }
    }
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
