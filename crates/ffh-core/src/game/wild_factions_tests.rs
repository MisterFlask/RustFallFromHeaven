//! The four wild factions (docs/BARBARIANS.md, "Four factions"): who is at war with whom, whose a
//! spawn is, and what a city one of them takes becomes.

use crate::game::Game;
use crate::ids::*;
use crate::setup::{GameSetup, SetupOptions};
use ffh_data::*;

fn game() -> Game {
    let d = ffh_data::global();
    let mut o = SetupOptions::new(d, 3, "WORLDSIZE_SMALL", 5);
    o.options.push(GameOptionType::GAMEOPTION_NO_LAIRS);
    let mut setup = GameSetup::from_options(d, &o);
    // The Clan of Embers has the Barbarian trait, the Bannor have not.
    for (p, civ, leader) in [(0, "CIVILIZATION_CLAN_OF_EMBERS", "LEADER_JONAS"), (1, "CIVILIZATION_BANNOR", "LEADER_SABATHIEL")] {
        setup.players[p].civ = Some(d.t(civ));
        setup.players[p].leader = Some(d.t(leader));
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    g
}

const CLAN: PlayerId = PlayerId(0);
const BANNOR: PlayerId = PlayerId(1);

fn wars(g: &Game, p: PlayerId) -> [bool; 4] {
    let t = g.players[p].team;
    let wars = g.wild_teams().map(|w| g.at_war(t, w));
    assert_eq!(wars, g.wild_teams().map(|w| g.at_war(w, t)), "on both sides");
    wars
}

#[test]
fn a_barbarian_ally_is_at_peace_with_the_barbarians_alone_and_the_infernals_with_the_devils() {
    let mut g = game();
    // Barbarians, Animals, Devils, Seal Guardians.
    assert_eq!(wars(&g, CLAN), [false, true, true, true]);
    assert_eq!(wars(&g, BANNOR), [true; 4]);
    let infernals = g.infernals_new_player();
    assert_eq!(wars(&g, infernals), [true, true, false, true]);
    for a in g.wild_teams() {
        assert!(g.wild_teams().iter().all(|&b| !g.at_war(a, b)), "the factions leave one another alone");
    }
}

#[test]
fn a_spawn_is_of_the_faction_of_its_kind() {
    let g = game();
    let d = g.d;
    for (unit, owner) in [
        ("UNIT_LION", g.animal_player()),
        ("UNIT_GIANT_SPIDER", g.animal_player()),
        ("UNIT_BALOR", g.devil_player()),
        ("UNIT_PIT_BEAST", g.devil_player()),
        ("UNIT_STEPHANOS", g.devil_player()),
        ("UNIT_WRATH", g.devil_player()),
        ("UNIT_SKELETON", g.barbarian_player()),
        ("UNIT_LIZARDMAN", g.barbarian_player()),
        ("UNIT_ORTHUS", g.barbarian_player()),
    ] {
        assert_eq!(g.wild_player_for(d.t(unit)), owner, "{unit}");
    }
}

#[test]
fn a_barbarian_ally_clears_an_animals_den_and_not_a_skeletons() {
    let mut g = game();
    let d = g.d;
    let plots: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty() && g.map.plots[q].plot_city.is_none()).take(2).collect();
    for (q, lair, cleared) in [(plots[0], "IMPROVEMENT_LION_DEN", true), (plots[1], "IMPROVEMENT_BARROW", false)] {
        g.plot_set_improvement_type(q, Some(d.t(lair)));
        let (x, y) = g.map.xy(q);
        let u = g.player_init_unit(CLAN, d.t("UNIT_WARRIOR"), 0, 0, None, None);
        g.unit_set_xy(u, x, y, false);
        assert_eq!(g.map.plots[q].improvement_type.is_none(), cleared, "{lair}");
    }
}

#[test]
fn wild_factions_do_not_fight_and_animals_attack_a_barbarian_ally() {
    let mut g = game();
    let d = g.d;
    let animals = g.animal_player();
    let lion = g.player_init_unit(animals, d.t("UNIT_LION"), 1, 1, None, None);
    for w in g.wild_teams() {
        assert!(!g.unit_is_enemy(lion, Some(w), None));
    }
    assert!(g.unit_is_enemy(lion, Some(g.players[CLAN].team), None));
    assert!(g.unit_is_enemy(lion, Some(g.players[BANNOR].team), None));
}

#[test]
fn a_city_the_devils_take_is_the_barbarians() {
    let mut g = game();
    let start = g.player_get_starting_plot(BANNOR).unwrap();
    let (x, y) = g.map.xy(start);
    let c = g.player_init_city(BANNOR, x, y, true, true);
    let devils = g.devil_player();
    g.player_acquire_city(devils, c, true, false, true);
    // (Or razed at once, as a barbarian conquest can be.)
    if let Some(c) = g.map.plots[start].plot_city {
        assert_eq!(g.cities[c].owner, g.barbarian_player());
    }
    assert!(g.players[devils].cities.is_empty());
}
