//! The starting squads (docs/START.md): after `game_init` every starting player has, on its
//! starting plot, two armies of its kit's units, each one Auto squad with its Warriors in front,
//! the first of city-defense units and the second of attack units, for a human and an AI seat; a
//! save keeps them; a player that enters later gets none.

use ffh_core::army::SquadBody;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::{GameSetup, SetupOptions, SlotStatus};
use ffh_data::*;

/// A small map of 4 AI civilizations, player 0 human when `human`.
fn game(seed: u32, human: bool) -> Game {
    let d = ffh_data::global();
    let o = SetupOptions::new(d, 4, "WORLDSIZE_SMALL", seed);
    let mut setup = GameSetup::from_options(d, &o);
    if human {
        setup.players[0].human = true;
        setup.players[0].slot_status = SlotStatus::Taken;
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    g
}

/// The civilizations that start the game: alive, with a starting plot (a map may find none for
/// a player, which then starts with nothing).
fn civ_players(g: &Game) -> Vec<PlayerId> {
    let barbarian = g.barbarian_player();
    let out: Vec<PlayerId> = g.player_ids().filter(|&p| p != barbarian && g.players[p].alive && g.player_get_starting_plot(p).is_some()).collect();
    assert!(out.len() >= 2);
    out
}

/// Checks player `p`'s two starting armies against its civilization's kit.
fn check_start(g: &Game, p: PlayerId) {
    let d = g.d;
    let civ = g.player_get_civilization_type(p).unwrap();
    let kit = &d.civilizations[civ].start_squads;
    assert_eq!(kit.len(), 2);
    let start = g.player_get_starting_plot(p).unwrap_or_else(|| panic!("{p:?} ({}, {} units, {} cities, human {}): no starting plot", d.civilizations[civ].base.type_, g.players[p].units.len(), g.players[p].cities.len(), g.players[p].human));
    let warrior = d.civ_unit(civ, d.t::<UnitClassType>("UNITCLASS_WARRIOR")).unwrap();
    let armies = &g.players[p].armies;
    assert!(armies.len() >= 2, "{p:?}: two armies");
    let layouts = g.squad_layouts_at(p, start);
    for (i, squad) in kit.iter().enumerate() {
        let a = armies[i];
        assert_eq!(g.armies[a].name, ["1st Army", "2nd Army"][i]);
        assert_eq!(g.army_plot(a), Some(start), "{p:?}: army {i} on the starting plot");
        let units = g.army_units(a);
        let mut have: Vec<UnitType> = units.iter().map(|&u| g.units[u].unit_type).collect();
        let mut want: Vec<UnitType> = squad.iter().filter_map(|&k| d.civ_unit(civ, k)).collect();
        have.sort();
        want.sort();
        assert_eq!(have, want, "{p:?}: army {i} is the kit's squad");
        let ai = if i == 0 { UnitAIType::UNITAI_CITY_DEFENSE } else { UnitAIType::UNITAI_ATTACK };
        assert!(units.iter().all(|&u| g.units[u].ai_type == Some(ai)), "{p:?}: army {i}'s unit AI");
        // One Auto squad, its front row of Warriors (each kit has at least three).
        let of: Vec<_> = layouts.iter().filter(|l| l.body == SquadBody::Army(a)).collect();
        assert_eq!(of.len(), 1, "{p:?}: army {i} stands as one squad");
        assert!(!of[0].hand_set, "an Auto squad");
        assert_eq!(of[0].units().len(), units.len());
        for lane in 0..3 {
            let u = of[0].cells[lane].expect("a full front row");
            assert_eq!(g.units[u].unit_type, warrior, "{p:?}: army {i}: a Warrior in front");
        }
    }
}

#[test]
fn every_start_has_two_squads_on_its_plot() {
    for (seed, human) in [(1, false), (2, true), (3, true)] {
        let g = game(seed, human);
        assert_eq!(g.players[PlayerId(0)].human, human);
        for p in civ_players(&g) {
            check_start(&g, p);
        }
    }
}

#[test]
fn a_save_keeps_the_squads() {
    let g = game(4, true);
    let g2 = Game::load(g.d, &g.save()).expect("a save of this build");
    for p in civ_players(&g2) {
        check_start(&g2, p);
        assert_eq!(g2.players[p].armies, g.players[p].armies);
    }
}

#[test]
fn a_player_entering_later_gets_none() {
    let mut g = game(5, false);
    let d = g.d;
    let bannor = d.t::<CivilizationType>("CIVILIZATION_BANNOR");
    let leader = d.leader_heads.keys().find(|&l| d.civilizations[bannor].leaders[l]).unwrap();
    let p = g.add_player_advanced(None, leader, bannor);
    assert!(g.players[p].units.is_empty());
    assert!(g.players[p].armies.is_empty());
}

#[test]
fn killed_starting_units_leave_no_army_names_taken() {
    let mut g = game(6, false);
    let p = PlayerId(0);
    for u in g.players[p].units.clone() {
        g.unit_kill(u, false, None);
    }
    let start = g.player_get_starting_plot(p).unwrap();
    let (x, y) = g.map.xy(start);
    let w = g.d.t::<UnitType>("UNIT_WARRIOR");
    let units: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p, w, x, y, None, None)).collect();
    let a = g.army_form(p, &units).expect("formed");
    assert_eq!(g.armies[a].name, "1st Army");
    assert_eq!(g.players[p].armies, vec![a]);
}
