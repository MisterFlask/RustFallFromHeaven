//! Loki's Disrupt (`spellDisrupt`): it converts a city whose owner has no culture left in it,
//! except with "No City Flipping From Culture" (docs/PORTING.md, "Changes from FFH2").

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// A duel game; player 1's city with no culture of its own left, and player 0's Loki in it.
/// Returns the game, the city and Loki.
fn loki_in_a_city_without_culture(no_flipping: bool) -> (Game, CityId, UnitId) {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    g.setup.options[GameOptionType::GAMEOPTION_NO_CITY_FLIPPING] = no_flipping;
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let at = g
        .map
        .plot_ids()
        .find(|&p| {
            let (x, y) = g.map.xy(p);
            !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].units.is_empty() && g.player_can_found(p1, x, y, false)
        })
        .expect("a plot player 1 can found a city on");
    let (x, y) = g.map.xy(at);
    let c = g.player_init_city(p1, x, y, true, true);
    let culture = g.city_culture(c, p1);
    g.city_change_culture(c, p1, -culture, true, true);
    assert_eq!(g.city_culture(c, p1), 0);
    let loki = g.d.t::<UnitType>("UNIT_LOKI");
    let u = g.player_init_unit(p0, loki, x, y, None, None);
    (g, c, u)
}

#[test]
fn disrupt_converts_a_city_without_its_owners_culture() {
    let (mut g, c, u) = loki_in_a_city_without_culture(false);
    let plot = g.city_plot(c);
    let spell = g.d.t::<SpellType>("SPELL_DISRUPT");
    g.unit_cast(u, spell);
    let now = g.map.plots[plot].plot_city.expect("the city stands");
    assert_eq!(g.cities[now].owner, PlayerId(0), "the city is Loki's owner's");
}

#[test]
fn no_city_flipping_keeps_a_disrupted_city_with_its_owner() {
    let (mut g, c, u) = loki_in_a_city_without_culture(true);
    let spell = g.d.t::<SpellType>("SPELL_DISRUPT");
    let anger = g.cities[c].hurry_anger_timer;
    g.unit_cast(u, spell);
    assert!(g.cities.contains(c), "the same city");
    assert_eq!(g.cities[c].owner, PlayerId(1), "it stays its owner's");
    assert!(g.cities[c].hurry_anger_timer > anger, "the unrest stays");
}

/// One City Challenge: a human with a city gets no second one; the unrest stays (the entity audit,
/// F1906).
#[test]
fn one_city_challenge_keeps_a_disrupted_city_from_a_human() {
    for human in [true, false] {
        let (mut g, c, u) = loki_in_a_city_without_culture(false);
        let p0 = PlayerId(0);
        g.setup.options[GameOptionType::GAMEOPTION_ONE_CITY_CHALLENGE] = true;
        g.players[p0].human = false;
        let at = g
            .map
            .plot_ids()
            .find(|&p| {
                let (x, y) = g.map.xy(p);
                !g.plot_is_water(p) && !g.plot_is_peak(p) && g.map.plots[p].units.is_empty() && g.player_can_found(p0, x, y, false)
            })
            .expect("a plot player 0 can found a city on");
        let (x, y) = g.map.xy(at);
        g.player_init_city(p0, x, y, true, true);
        g.players[p0].human = human;
        let (plot, anger) = (g.city_plot(c), g.cities[c].hurry_anger_timer);
        g.unit_cast(u, g.d.t::<SpellType>("SPELL_DISRUPT"));
        let now = g.map.plots[plot].plot_city.expect("the city stands");
        assert_eq!(g.cities[now].owner, if human { PlayerId(1) } else { p0 }, "human {human}");
        if human {
            assert!(g.cities[now].hurry_anger_timer > anger, "the unrest stays");
        }
    }
}

#[test]
fn disrupt_takes_no_more_culture_than_is_left() {
    // Ten casts (each loses 0 to 2) on a city that stays its owner's.
    let (mut g, c, u) = loki_in_a_city_without_culture(true);
    let spell = g.d.t::<SpellType>("SPELL_DISRUPT");
    g.city_change_culture_times100(c, PlayerId(1), 150, true, true);
    for _ in 0..10 {
        g.units[u].has_casted = false;
        g.unit_cast(u, spell);
        assert!(g.cities[c].culture[PlayerId(1)] >= 0, "never a debt");
    }
    // A city that flips keeps no debt of its old owner's, whatever the roll.
    for draws in 0..6 {
        let (mut g, c, u) = loki_in_a_city_without_culture(false);
        for _ in 0..draws {
            g.soren_rand_num(3, "test");
        }
        let plot = g.city_plot(c);
        g.unit_cast(u, spell);
        let now = g.map.plots[plot].plot_city.expect("the city stands");
        assert_eq!(g.cities[now].owner, PlayerId(0));
        assert!(g.cities[now].culture.iter().all(|&x| x >= 0));
    }
}
