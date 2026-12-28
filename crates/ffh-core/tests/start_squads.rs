//! The starting squad (docs/START.md): after `game_init` every starting player has, on its
//! starting plot, one army of its kit's units (the field squad, attack units), one Auto squad
//! with its Warriors in front, for a human and an AI seat; a save keeps it; a player that enters
//! later gets none. Its capital is founded with its guards (docs/SIEGES.md).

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

/// Checks player `p`'s starting army against its civilization's kit.
fn check_start(g: &Game, p: PlayerId) {
    let d = g.d;
    let civ = g.player_get_civilization_type(p).unwrap();
    let kit = &d.civilizations[civ].start_squads;
    assert_eq!(kit.len(), 1);
    let start = g.player_get_starting_plot(p).unwrap_or_else(|| panic!("{p:?} ({}, {} units, {} cities, human {}): no starting plot", d.civilizations[civ].base.type_, g.players[p].units.len(), g.players[p].cities.len(), g.players[p].human));
    let militia = d.civ_unit(civ, d.t::<UnitClassType>("UNITCLASS_MILITIA")).unwrap();
    let armies = &g.players[p].armies;
    assert!(!armies.is_empty(), "{p:?}: an army");
    let layouts = g.squad_layouts_at(p, start);
    for (i, squad) in kit.iter().enumerate() {
        let a = armies[i];
        assert_eq!(g.armies[a].name, "1st Group");
        assert_eq!(g.army_plot(a), Some(start), "{p:?}: army {i} on the starting plot");
        let units = g.army_units(a);
        let mut have: Vec<UnitType> = units.iter().map(|&u| g.units[u].unit_type).collect();
        let mut want: Vec<UnitType> = squad.iter().filter_map(|&k| d.civ_unit(civ, k)).collect();
        have.sort();
        want.sort();
        assert_eq!(have, want, "{p:?}: army {i} is the kit's squad");
        let ai = UnitAIType::UNITAI_ATTACK;
        assert!(units.iter().all(|&u| g.units[u].ai_type == Some(ai)), "{p:?}: army {i}'s unit AI");
        // One Auto squad, its front row holding the two Militia.
        let of: Vec<_> = layouts.iter().filter(|l| l.body == SquadBody::Army(a)).collect();
        assert_eq!(of.len(), 1, "{p:?}: army {i} stands as one squad");
        assert!(!of[0].hand_set, "an Auto squad");
        assert_eq!(of[0].units().len(), units.len());
        let front_militia = (0..3).filter_map(|lane| of[0].cells[lane]).filter(|&u| g.units[u].unit_type == militia).count();
        assert_eq!(front_militia, 2, "{p:?}: army {i}: two Militia in front");
    }
}

#[test]
fn every_start_has_one_squad_on_its_plot() {
    for (seed, human) in [(1, false), (2, true), (3, true)] {
        let g = game(seed, human);
        assert_eq!(g.players[PlayerId(0)].human, human);
        for p in civ_players(&g) {
            check_start(&g, p);
        }
    }
}

/// The start has one army (the field squad); the capital its first settler founds has the Palace
/// Guards of a capital, in their guard squad.
#[test]
fn one_army_and_the_capital_founded_with_its_guards() {
    let mut g = game(7, true);
    let d = g.d;
    let p = PlayerId(0);
    let real_armies: Vec<ArmyId> = g.players[p].armies.iter().copied().filter(|&a| g.army_units(a).len() >= 2).collect();
    assert_eq!(real_armies.len(), 1, "one squad's army");
    let settler = g.players[p].units.iter().copied().find(|&u| d.units[g.units[u].unit_type].found).expect("a settler");
    let (x, y) = g.map.xy(g.unit_plot(settler));
    g.player_found(p, x, y);
    let c = g.map.plots[g.unit_plot(settler)].plot_city.expect("the capital");
    let guards = g.city_guard_units(c);
    assert_eq!(guards.len() as i32, g.city_guard_cap(c));
    let palace_guard = d.t::<UnitType>("UNIT_PALACE_GUARD");
    assert!(guards.iter().all(|&u| g.units[u].unit_type == palace_guard && g.units[u].damage == 0));
    assert_eq!(g.cities[c].guard_muster, 0);
    let layouts = g.squad_layouts_at(p, g.city_plot(c));
    let of: Vec<_> = layouts.iter().filter(|l| l.body == SquadBody::Guard(c)).collect();
    assert_eq!(of.len(), 1, "one guard squad");
    assert_eq!(of[0].units().len(), guards.len());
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
    assert_eq!(g.armies[a].name, "1st Group");
    assert_eq!(g.players[p].armies, vec![a]);
}

/// The Deity AI's multiplier of the free units makes no second world unit (the Doviello's Lucian).
#[test]
fn a_deity_ai_starts_with_one_lucian() {
    let d = ffh_data::global();
    let mut o = SetupOptions::new(d, 2, "WORLDSIZE_SMALL", 3);
    o.handicap = d.t::<HandicapType>("HANDICAP_DEITY");
    assert!(d.handicaps[o.handicap].ai_starting_unit_multiplier > 0);
    let mut setup = GameSetup::from_options(d, &o);
    setup.players[0].civ = Some(d.t::<CivilizationType>("CIVILIZATION_DOVIELLO"));
    setup.players[0].leader = Some(d.t::<LeaderHeadType>("LEADER_MAHALA"));
    let mut g = Game::new(d, setup);
    // (`Game::new` takes Noble for a game without a human: as `Game::new_with_options`.)
    g.handicap = o.handicap;
    g.game_init();
    let count = |name: &str| {
        let t = d.t::<UnitType>(name);
        g.players[PlayerId(0)].units.iter().filter(|&&u| g.units[u].unit_type == t).count()
    };
    assert_eq!(count("UNIT_LUCIAN"), 1);
    assert!(count("UNIT_SETTLER") >= 2, "the other free units are multiplied");
}

/// An Arcane leader starts with one Adept on its starting plot, outside the field squad, an AI of any
/// difficulty too; no other leader does.
#[test]
fn an_arcane_leader_starts_with_an_adept() {
    let d = ffh_data::global();
    for handicap in ["HANDICAP_NOBLE", "HANDICAP_DEITY"] {
        let mut setup = GameSetup::from_options(d, &SetupOptions::new(d, 3, "WORLDSIZE_SMALL", 6));
        setup.handicap = d.t::<HandicapType>(handicap);
        for (slot, civ, leader) in [(0, "CIVILIZATION_AMURITES", "LEADER_DAIN"), (1, "CIVILIZATION_BANNOR", "LEADER_CAPRIA")] {
            setup.players[slot].civ = Some(d.t::<CivilizationType>(civ));
            setup.players[slot].leader = Some(d.t::<LeaderHeadType>(leader));
        }
        let mut g = Game::new(d, setup);
        g.game_init();
        let adept = d.t::<UnitType>("UNIT_ADEPT");
        let adepts = |p: PlayerId| g.players[p].units.iter().copied().filter(|&u| g.units[u].unit_type == adept).collect::<Vec<_>>();
        let dain = adepts(PlayerId(0));
        assert_eq!(dain.len(), 1, "{handicap}");
        assert_eq!(Some(g.unit_plot(dain[0])), g.player_get_starting_plot(PlayerId(0)));
        assert!(!g.units[dain[0]].has_promotion[d.t::<PromotionType>("PROMOTION_POTENCY")], "Arcane gives no Potency");
        check_start(&g, PlayerId(0));
        assert!(adepts(PlayerId(1)).is_empty(), "{handicap}: Capria is not Arcane");
    }
}
