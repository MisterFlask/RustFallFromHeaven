//! The Sidar's own rules (`ffh_core::sidar`): units that fade, killed veterans that come back as
//! Shades, settled Shades that leave a lost city, raiders a city cannot see.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::raid::RaidState;
use ffh_core::setup::GameSetup;
use ffh_data::*;

const US: PlayerId = PlayerId(0);
const THEM: PlayerId = PlayerId(1);

struct World {
    g: Game,
    /// Our capital and our second city.
    capital: CityId,
    second: CityId,
}

/// The Sidar with two cities, the Bannor with none, at war, the starting units gone.
fn world() -> World {
    let d = ffh_data::global();
    let mut setup = GameSetup::standard(d, 2, "WORLDSIZE_SMALL", 7);
    setup.options[GameOptionType::GAMEOPTION_NO_BARBARIANS] = true;
    for (i, civ, leader) in [(0, "CIVILIZATION_SIDAR", "LEADER_SANDALPHON"), (1, "CIVILIZATION_BANNOR", "LEADER_SABATHIEL")] {
        setup.players[i].civ = Some(d.t::<CivilizationType>(civ));
        setup.players[i].leader = Some(d.t::<LeaderHeadType>(leader));
    }
    let mut g = Game::new(d, setup);
    g.game_init();
    g.log.enabled = true;
    for u in g.players.iter().flat_map(|pl| pl.units.clone()).collect::<Vec<_>>() {
        if g.units.contains(u) {
            g.unit_kill(u, false, None);
        }
    }
    let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q)).collect();
    let far = |a: PlotIdx, b: PlotIdx| {
        let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
        (ax - bx).abs().max((ay - by).abs()) >= 8
    };
    let a = land[0];
    let b = *land.iter().find(|&&q| far(a, q)).unwrap();
    let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
    let capital = g.player_init_city(US, ax, ay, true, true);
    let second = g.player_init_city(US, bx, by, true, true);
    assert!(g.city_is_capital(capital));
    let (s, t) = (g.players[US].team, g.players[THEM].team);
    g.team_meet(s, t, false);
    g.team_declare_war(t, s, false, None);
    World { g, capital, second }
}

impl World {
    fn unit(&mut self, p: PlayerId, name: &str, q: PlotIdx) -> UnitId {
        let (x, y) = self.g.map.xy(q);
        self.g.player_init_unit(p, self.g.d.t::<UnitType>(name), x, y, None, None)
    }

    fn hidden(&self, u: UnitId) -> bool {
        self.g.units[u].has_promotion[self.g.d.t::<PromotionType>("PROMOTION_HIDDEN")]
    }

    /// Open land next to our capital (`ours`) or out of everybody's borders.
    fn field(&self, ours: bool) -> PlotIdx {
        let g = &self.g;
        g.map
            .plot_ids()
            .find(|&q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none() && g.map.plots[q].units.is_empty() && g.map.plots[q].owner == ours.then_some(US))
            .expect("open land")
    }

    fn shades(&self) -> Vec<UnitId> {
        let t = self.g.d.t::<UnitType>("UNIT_SHADE");
        self.g.players[US].units.iter().copied().filter(|&u| self.g.units[u].unit_type == t).collect()
    }

    fn kill_by_harm(&mut self, u: UnitId) {
        self.g.unit_set_damage(u, self.g.d.defines.max_hit_points, Some(THEM));
        if self.g.units.contains(u) {
            self.g.unit_do_delayed_death(u);
        }
        assert!(!self.g.units.contains(u));
    }

    fn settle(&mut self, c: CityId, unit: &str) {
        let q = self.g.city_plot(c);
        let u = self.unit(US, unit, q);
        assert!(self.g.unit_join(u, Some(self.g.d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST"))), "{unit} settles");
    }

    fn sages(&self, c: CityId) -> i32 {
        self.g.cities[c].free_specialist_count[self.g.d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST")]
    }
}

#[test]
fn units_fade_in_their_own_borders_unless_they_attacked_or_cast() {
    let mut w = world();
    let (home, abroad) = (w.field(true), w.field(false));
    let quiet = w.unit(US, "UNIT_WARRIOR", home);
    let fought = w.unit(US, "UNIT_WARRIOR", home);
    let cast = w.unit(US, "UNIT_WARRIOR", home);
    let away = w.unit(US, "UNIT_WARRIOR", abroad);
    // (Another tile: enemies placed together are pushed apart.)
    let elsewhere = w.field(false);
    let theirs = w.unit(THEM, "UNIT_WARRIOR", elsewhere);
    assert_eq!(w.g.unit_plot(away), abroad);
    assert!(!w.hidden(quiet), "not as it is made");
    w.g.units[fought].made_attack = true;
    w.g.units[cast].has_casted = true;
    let all = [quiet, fought, cast, away, theirs];
    for u in all {
        w.g.unit_do_turn(u);
    }
    assert_eq!(all.map(|u| w.hidden(u)), [true, false, false, false, false]);
    assert!(w.g.unit_is_invisible(quiet, w.g.players[THEM].team, false));
    for u in all {
        w.g.unit_do_turn(u);
    }
    assert_eq!(all.map(|u| w.hidden(u)), [true, true, true, false, false], "a quiet turn later");
}

#[test]
fn into_the_mist_makes_them_fade_anywhere_for_its_turns() {
    let mut w = world();
    let abroad = w.field(false);
    let u = w.unit(US, "UNIT_WARRIOR", abroad);
    let hidden = w.g.d.t::<PromotionType>("PROMOTION_HIDDEN");
    w.g.players[US].sidar.mist_until = w.g.game_turn() + w.g.d.defines.into_the_mist_turns;
    assert_eq!(w.g.d.defines.into_the_mist_turns, 10);
    w.g.unit_do_turn(u);
    assert!(w.hidden(u));
    w.g.unit_set_has_promotion(u, hidden, false);
    w.g.players[US].sidar.mist_until = w.g.game_turn();
    w.g.unit_do_turn(u);
    assert!(!w.hidden(u), "over");
}

#[test]
fn a_killed_veteran_comes_back_as_a_shade_in_the_capital() {
    let mut w = world();
    let level = w.g.d.civilizations[w.g.d.t::<CivilizationType>("CIVILIZATION_SIDAR")].shade_level;
    assert_eq!(level, w.g.d.spells[w.g.d.t::<SpellType>("SPELL_WANE")].caster_min_level, "Wane's level too");
    let q = w.field(false);
    let [young, vet, disbanded] = [level - 1, level, level].map(|l| {
        let u = w.unit(US, "UNIT_WARRIOR", q);
        w.g.unit_set_level(u, l);
        u
    });
    w.kill_by_harm(young);
    w.g.unit_kill(disbanded, false, None);
    assert_eq!((w.g.players[US].sidar.shades_due, w.g.players[US].fallen.len()), (0, 1), "too young; not killed");
    w.kill_by_harm(vet);
    assert_eq!((w.g.players[US].sidar.shades_due, w.g.players[US].fallen.len()), (1, 1), "not Resurrection's too");
    assert!(w.shades().is_empty(), "not in the battle it died in");
    let g = Game::load(w.g.d, &w.g.save()).unwrap();
    assert_eq!(g.players[US].sidar, w.g.players[US].sidar);

    w.g.player_do_shades(US);
    let shades = w.shades();
    assert_eq!(shades.len(), 1);
    assert_eq!(w.g.unit_plot(shades[0]), w.g.city_plot(w.capital));
    // Four at most, those on their way counted.
    for _ in 0..5 {
        let u = w.unit(US, "UNIT_WARRIOR", q);
        w.g.unit_set_level(u, level);
        w.kill_by_harm(u);
    }
    assert_eq!((w.g.players[US].sidar.shades_due, w.g.player_unsettled_shades(US)), (3, 4));
    // Another civilization's stay dead, and a Shade does not come back.
    let theirs = w.unit(THEM, "UNIT_WARRIOR", q);
    w.g.unit_set_level(theirs, level);
    w.kill_by_harm(theirs);
    assert_eq!(w.g.players[THEM].sidar.shades_due, 0);
    w.kill_by_harm(shades[0]);
    assert_eq!(w.g.player_unsettled_shades(US), 3);
}

#[test]
fn settled_shades_leave_a_lost_city_for_the_capital() {
    let mut w = world();
    let second = w.second;
    w.settle(second, "UNIT_SHADE");
    w.settle(second, "UNIT_SHADE");
    w.settle(second, "UNIT_SCIENTIST");
    assert_eq!(w.sages(second), 3);
    let g = Game::load(w.g.d, &w.g.save()).unwrap();
    assert_eq!(g.cities[second].shades, w.g.cities[second].shades);
    let q = w.g.city_plot(second);
    // (A city of one is razed at its capture.)
    w.g.city_set_population(second, 4);
    w.g.player_acquire_city(THEM, second, true, false, true);
    let taken = w.g.map.plots[q].plot_city.expect("captured");
    assert_eq!(w.g.cities[taken].owner, THEM);
    assert_eq!((w.sages(taken), w.sages(w.capital)), (1, 2), "the great person stays with the captor");
    // The capital falls: they go on to the next city.
    let (x, y) = w.g.map.xy(w.field(false));
    let third = w.g.player_init_city(US, x, y, true, true);
    let capital = w.capital;
    w.g.city_kill(capital, true);
    assert_eq!(w.sages(third), 2);
    // With the last city they are gone.
    w.g.city_kill(third, true);
}

#[test]
fn a_kidnapped_shade_does_not_come_home() {
    let mut w = world();
    let second = w.second;
    let sage = w.g.d.t::<SpecialistType>("SPECIALIST_GREAT_SCIENTIST");
    w.settle(second, "UNIT_SHADE");
    w.settle(second, "UNIT_SHADE");
    w.settle(second, "UNIT_SCIENTIST");
    // The great person goes first, then a Shade.
    w.g.city_change_free_specialist_count(second, sage, -1);
    assert_eq!(w.g.cities[second].shades.0, [(sage, 2)]);
    w.g.city_change_free_specialist_count(second, sage, -1);
    assert_eq!(w.g.cities[second].shades.0, [(sage, 1)]);
    w.g.city_kill(second, true);
    assert_eq!(w.sages(w.capital), 1);
}

#[test]
fn raiders_the_city_cannot_see_take_the_contested_share() {
    let mut w = world();
    // Their city; our Hidden raider in its countryside, and a squad at home that would sally.
    let (x, y) = {
        let g = &w.g;
        let q = g.map.plot_ids().find(|&q| {
            g.map.plots[q].owner.is_none() && !g.plot_is_water(q) && !g.plot_is_impassable(q) && {
                let (x, y) = g.map.xy(q);
                g.plot_xy(x, y, 1, 0).is_some_and(|r| !g.plot_is_water(r) && !g.plot_is_impassable(r) && g.map.plots[r].owner.is_none())
            }
        });
        g.map.xy(q.expect("room for a city"))
    };
    let c = w.g.player_init_city(THEM, x, y, true, true);
    w.g.cities[c].sally = ffh_core::raid::Sally::Always;
    let (home, field) = (w.g.city_plot(c), w.g.plot_xy(x, y, 1, 0).unwrap());
    for _ in 0..3 {
        w.unit(THEM, "UNIT_WARRIOR", home);
    }
    w.g.player_army_sync(THEM);
    let u = w.unit(US, "UNIT_WARRIOR", field);
    let a = w.g.army_form(US, &[u]).unwrap();
    let hidden = w.g.d.t::<PromotionType>("PROMOTION_HIDDEN");
    assert_eq!(w.g.army_raid_forecast(a, c).percent, 50);
    w.g.unit_set_has_promotion(u, hidden, true);
    assert_eq!(w.g.army_raid_forecast(a, c).percent, 10);
    w.g.army_set_station(US, a, ffh_core::army::Station::Raid(c)).unwrap();
    let battles = w.g.battle_reports.len();
    for turn in 1..=5 {
        w.g.player_do_raids(THEM);
        assert_eq!(w.g.battle_reports.len(), battles, "no sally");
        if turn < 5 {
            assert_eq!((w.g.city_raid_state(c), w.g.cities[c].raid_percent), (RaidState::Haunted, 10));
        }
    }
    assert!(matches!(w.g.city_raid_state(c), RaidState::Stripped(_)), "it wears the countryside down as an overrun does");
}
