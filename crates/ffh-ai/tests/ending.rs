//! The AI and the Armageddon ending (`ending.rs`; docs/ARMAGEDDON_ENDING.md): each test builds
//! its civilizations by hand (cities on the best free sites of a generated map), brings the
//! counter to 100, and asks what a civilization would do. No turn is played.

use ffh_ai::ending::{self, Stance};
use ffh_ai::victory::{self, Goal};
use ffh_core::armageddon::LifeboatKind;
use ffh_core::ffh::cards::world;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const CIVS: [(&str, &str); 3] = [("CIVILIZATION_BANNOR", "LEADER_SABATHIEL"), ("CIVILIZATION_LJOSALFAR", "LEADER_ARENDEL"), ("CIVILIZATION_SHEAIM", "LEADER_TEBRYN")];
const BANNOR: PlayerId = PlayerId(0);
const ELVES: PlayerId = PlayerId(1);
const SHEAIM: PlayerId = PlayerId(2);

/// The three civilizations with two cities each, no barbarian spawns, no starting units.
fn game() -> Game {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, CIVS.len(), "WORLDSIZE_SMALL", 11);
    for (slot, (civ, leader)) in CIVS.iter().enumerate() {
        setup.players[slot].civ = Some(d.t::<CivilizationType>(civ));
        setup.players[slot].leader = Some(d.t::<LeaderHeadType>(leader));
    }
    let mut g = Game::new(d, setup);
    g.setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    g.game_init();
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    for i in 0..CIVS.len() {
        for _ in 0..2 {
            let taken: Vec<PlotIdx> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
            let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).collect();
            let site = world::best_sites(&g, &land, 1, None, &taken)[0];
            let (x, y) = g.map.xy(site);
            g.player_init_city(PlayerId(i as u8), x, y, true, true);
        }
    }
    g.elapsed_game_turns = 20;
    g.setup.game_turn = 20;
    g
}

/// The counter reaches 100: Armageddon begins, Carcosa rises, Hyborem comes.
fn begin(g: &mut Game) {
    g.global_counter = g.global_counter_limit;
    g.armageddon_do_turn();
    assert!(g.armageddon_began());
}

fn carcosa(g: &Game) -> CityId {
    let l = g.armageddon.lifeboats.iter().find(|l| l.kind == LifeboatKind::Carcosa).expect("Carcosa rose");
    g.map.plots[l.plot].plot_city.expect("Carcosa stands")
}

/// Carcosa changes hands (its id with it).
fn give_carcosa(g: &mut Game, p: PlayerId) -> CityId {
    let c = carcosa(g);
    g.player_acquire_city(p, c, false, true, true);
    carcosa(g)
}

/// The Infernals, summoned when the counter passed 75, with their first city founded (they
/// arrive with settlers).
fn infernals(g: &mut Game) -> PlayerId {
    let infernal = g.d.t::<CivilizationType>("CIVILIZATION_INFERNAL");
    let h = g.player_ids().find(|&p| g.players[p].alive && g.player_get_civilization_type(p) == Some(infernal)).expect("Hyborem came");
    if g.players[h].cities.is_empty() {
        let taken: Vec<PlotIdx> = g.cities.ids().into_iter().map(|c| g.city_plot(c)).collect();
        let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && g.map.plots[q].owner.is_none()).collect();
        let site = world::best_sites(g, &land, 1, None, &taken)[0];
        let (x, y) = g.map.xy(site);
        g.player_init_city(h, x, y, true, true);
    }
    h
}

/// Past the turns in which Carcosa cannot be razed.
fn past_protection(g: &mut Game) {
    let n = g.carcosa_protected_turns();
    g.setup.game_turn += n;
    g.elapsed_game_turns += n;
    assert_eq!(g.carcosa_protected_turns(), 0);
}

#[test]
fn nothing_before_the_counter_reaches_100() {
    let g = game();
    for p in [BANNOR, ELVES, SHEAIM] {
        assert_eq!(ending::stance(&g, p), Stance::None);
        assert!(ending::targets(&g, p).is_empty() && ending::rival(&g, p).is_none() && !ending::musters(&g, p));
    }
    let c = g.players[BANNOR].cities[0];
    assert_eq!((ending::guard(&g, c), ending::city_bonus(&g, ELVES, c), ending::raze_captured(&g, ELVES, c)), (0, 0, None));
}

#[test]
fn everyone_seeks_carcosa_under_its_neutral_garrison() {
    let mut g = game();
    begin(&mut g);
    let c = carcosa(&g);
    for p in [BANNOR, ELVES, SHEAIM] {
        assert_eq!(ending::stance(&g, p), Stance::Seek, "{p:?}");
        assert_eq!(ending::targets(&g, p), vec![c]);
        assert!(ending::musters(&g, p), "it builds an army for the lifeboat");
        assert!(ending::city_bonus(&g, p, c) > 0);
        // Nobody to go to war with: the garrison is the barbarians'.
        assert_eq!(ending::rival(&g, p), None);
    }
    // The Infernals win only with every lifeboat razed.
    let h = infernals(&mut g);
    assert_eq!(ending::stance(&g, h), Stance::Destroy);
    assert_eq!(ending::targets(&g, h), vec![c]);
    // An ordinary city is nobody's target.
    let other = g.players[BANNOR].cities[0];
    assert_eq!(ending::city_bonus(&g, ELVES, other), 0);
    // The timer is the time the planner has left.
    assert_eq!(victory::turns_left(&g), g.armageddon_turns_left().unwrap());
}

#[test]
fn the_holder_keeps_its_lifeboat_and_the_others_come_for_it() {
    let mut g = game();
    begin(&mut g);
    let c = give_carcosa(&mut g, BANNOR);
    assert_eq!(ending::stance(&g, BANNOR), Stance::Hold);
    assert!(ending::targets(&g, BANNOR).is_empty() && !ending::musters(&g, BANNOR));
    assert!(ending::guard(&g, c) > 0, "the lifeboat keeps more defenders");
    assert_eq!(ending::guard(&g, g.players[BANNOR].cities[0]), 0);
    // Holding it until the timer runs out is the holder's victory plan.
    let plan = victory::plan(&g, BANNOR);
    assert_eq!(plan.goal(), Some(Goal::Lifeboat));
    assert_eq!(plan.rival, None);
    // The others still seek it, and its holder is the rival their plans name.
    for p in [ELVES, SHEAIM] {
        assert_eq!(ending::stance(&g, p), Stance::Seek);
        assert_eq!(ending::rival(&g, p), Some(BANNOR));
        let plan = victory::plan(&g, p);
        assert_eq!(plan.rival.map(|(q, r)| (q, r.goal)), Some((BANNOR, Goal::Lifeboat)));
        assert_eq!(victory::rival_team(&g, &plan), Some(g.players[BANNOR].team));
    }
    let h = infernals(&mut g);
    assert_eq!(ending::rival(&g, h), Some(BANNOR));
}

#[test]
fn a_captured_lifeboat_is_kept_by_mortals_and_razed_by_the_demonic_side() {
    let mut g = game();
    begin(&mut g);
    let c = carcosa(&g);
    let h = infernals(&mut g);
    assert_eq!(ending::raze_captured(&g, BANNOR, c), Some(false));
    // The Sheaim win either way: they keep a lifeboat they take.
    assert_eq!(ending::raze_captured(&g, SHEAIM, c), Some(false));
    assert_eq!(ending::raze_captured(&g, h, c), Some(true));
    assert!(ffh_ai::diplomacy::raze_conquered_city(&g, h, c));
    assert!(!ffh_ai::diplomacy::raze_conquered_city(&g, BANNOR, c));
    // Another city is the usual question.
    assert_eq!(ending::raze_captured(&g, h, g.players[BANNOR].cities[0]), None);
}

#[test]
fn the_demonic_side_razes_its_own_lifeboat_last() {
    let mut g = game();
    // A second lifeboat: the Elves' capital, legendary when the counter reaches 100.
    let capital = g.players[ELVES].capital_city.unwrap();
    let legendary = g.culture_threshold(g.d.t::<CultureLevelType>("CULTURELEVEL_LEGENDARY"));
    g.city_set_culture(capital, ELVES, legendary, true, true);
    begin(&mut g);
    assert!(g.city_is_lifeboat(capital));
    let h = infernals(&mut g);
    let c = give_carcosa(&mut g, h);
    past_protection(&mut g);
    assert_eq!(ending::stance(&g, h), Stance::Destroy);
    // The Elves' lifeboat still stands: Carcosa is the Infernals' own city until it is the last.
    assert_eq!(ending::targets(&g, h), vec![capital]);
    ending::raze_own(&mut g, h);
    assert!(g.cities.contains(c) && g.city_is_lifeboat(c), "kept while another lifeboat is left to take");
    // The Elves' lifeboat goes: nothing is left to take, and the Infernals raze their own.
    g.city_kill(capital, true);
    assert!(ending::targets(&g, h).is_empty());
    ending::raze_own(&mut g, h);
    assert!(g.lifeboats_standing().is_empty(), "the last lifeboat is razed");
}
