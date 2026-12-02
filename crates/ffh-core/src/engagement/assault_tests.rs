//! Assaults (`assault.rs`; docs/ENGAGEMENTS.md): a unit that attacked a city presses on, in a
//! world built by hand. The attackers have HP no battle here can take (`stat_flat`), and the city
//! more defenders than three battles can kill, so every battle leaves the attackers alive and the
//! city standing whatever the RNG draws.

use ffh_data::*;

use crate::engagement::report::EngageResult;
use crate::engagement::EngageOutcome;
use crate::game::Game;
use crate::ids::*;
use crate::engagement::engage::{EngageOrder, SallyForce};
use crate::engagement::preview::PreviewInput;
use crate::engagement::report::LogEvent;
use crate::engagement::stats::HitCtx;
use crate::engagement::{Side, WarTest};
use crate::setup::GameSetup;

/// A duel map, players 0 and 1 at war; `west`, `from` and `to` three flat grassland plots in a
/// row, a city of player 1 on `to` held by 16 Warriors, a Warrior of player 1 on `west`; three
/// Champions of player 0 (one army, one squad) on `from`, each with 5000 more HP.
struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
    west: PlotIdx,
    from: PlotIdx,
    to: PlotIdx,
    city: CityId,
    att: Vec<UnitId>,
}

fn world_with(extra: &[&str]) -> World {
    let d = ffh_data::global();
    let mut g = Game::new(d, GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5));
    g.game_init();
    let flat = |g: &Game, p: PlotIdx| {
        let plot = &g.map.plots[p];
        !g.plot_is_water(p) && !g.plot_is_peak(p) && !g.plot_is_hills(p) && plot.units.is_empty() && plot.owner.is_none() && plot.feature_type.is_none() && plot.improvement_type.is_none()
    };
    let (west, from, to) = g
        .map
        .plot_ids()
        .filter(|&p| flat(&g, p))
        .find_map(|p| {
            let (x, y) = g.map.xy(p);
            let q = g.map.plot_xy(x + 1, y)?;
            let r = g.map.plot_xy(x - 1, y)?;
            (flat(&g, q) && flat(&g, r) && !g.plot_is_river_crossing(p, Some(DirectionType::DIRECTION_EAST)) && !g.plot_is_river_crossing(p, Some(DirectionType::DIRECTION_WEST))).then_some((r, p, q))
        })
        .expect("three flat plots in a row");
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    for p in [west, from, to] {
        g.map.plots[p].terrain_type = Some(grass);
    }
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    let (x, y) = g.map.xy(to);
    let city = g.player_init_city(p1, x, y, true, true);
    let (t0, t1) = (g.players[p0].team, g.players[p1].team);
    for t in [t0, t1] {
        for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
            g.team_set_has_tech(t, d.t::<TechType>(tech), true, None, false, false);
        }
    }
    g.team_declare_war(t0, t1, false, None);
    let mk = |g: &mut Game, owner: PlayerId, name: &str, at: PlotIdx| {
        let (x, y) = g.map.xy(at);
        g.player_init_unit(owner, g.d.t::<UnitType>(name), x, y, None, None)
    };
    for _ in 0..16 {
        mk(&mut g, p1, "UNIT_WARRIOR", to);
    }
    mk(&mut g, p1, "UNIT_WARRIOR", west);
    let mut att: Vec<UnitId> = (0..3).map(|_| mk(&mut g, p0, "UNIT_CHAMPION", from)).collect();
    att.extend(extra.iter().map(|n| mk(&mut g, p0, n, from)));
    for &u in &att {
        g.units[u].stat_flat[StatType::Hp.idx()] = 5000;
    }
    g.army_form(p0, &att).expect("an army");
    g.player_army_sync(p0);
    g.player_army_sync(p1);
    World { g, p0, p1, west, from, to, city, att }
}

fn world() -> World {
    world_with(&[])
}

impl World {
    fn order(&self, to: PlotIdx, squad: Option<SquadId>, log: bool) -> EngageOrder {
        EngageOrder { p: self.p0, from: self.from, to, launcher: None, squad, forced: None, log: Some(log), surprise: false }
    }

    fn fight(&mut self, squad: Option<SquadId>) -> EngageOutcome {
        let o = self.order(self.to, squad, false);
        self.g.engage(o).expect("a battle")
    }

    fn live(&self) -> Vec<UnitId> {
        self.att.iter().copied().filter(|&u| self.g.units.contains(u) && !self.g.unit_is_dead(u)).collect()
    }
}

/// After a battle at the city, a unit may attack it again and no other plot; the later battles
/// cost no attack and no movement and need no movement left; the count stops it at
/// `ENGAGEMENT_ASSAULT_BATTLES`; the reply's `press_on` says so; the turn resets it.
#[test]
fn a_unit_presses_on_at_the_city_and_nowhere_else() {
    let mut w = world();
    let (to, west) = (w.to, w.west);
    assert_eq!(w.g.engage_assault_battles(), 3);
    for &u in &w.att {
        assert!(w.g.unit_can_engage(u, west, WarTest::AtWar), "a fresh unit may attack the field");
    }
    let out = w.fight(None);
    assert_ne!(out.result, EngageResult::Taken, "16 Warriors: one battle does not take the city");
    assert!(out.press_on, "{out:?}");
    assert!(w.g.battle_report(out.report).is_some_and(|r| r.outcome.press_on));
    let live = w.live();
    assert_eq!(live.len(), 3);
    for &u in &live {
        assert_eq!(w.g.units[u].assault, Some((to, 1)));
        assert_eq!((w.g.units[u].attacks_made, w.g.units[u].made_attack), (1, true));
        assert!(w.g.unit_assault_left(u, to));
        assert!(w.g.unit_can_engage(u, to, WarTest::AtWar), "it may attack the city again");
        assert!(!w.g.unit_can_engage(u, west, WarTest::AtWar), "its attack is spent for every other plot");
    }
    // No movement left: the later battle needs none, and charges none.
    for &u in &live {
        w.g.units[u].moves = w.g.unit_max_moves(u);
        assert!(!w.g.unit_can_move(u));
        assert!(w.g.unit_can_engage(u, to, WarTest::AtWar), "no movement is needed");
    }
    let out = w.fight(None);
    assert!(out.press_on);
    for &u in &w.live() {
        assert_eq!(w.g.units[u].assault, Some((to, 2)));
        assert_eq!(w.g.units[u].attacks_made, 1, "a later battle costs no attack");
        assert_eq!(w.g.units[u].moves, w.g.unit_max_moves(u), "nor movement");
    }
    // With movement left, a later battle charges none either.
    for &u in &w.live() {
        w.g.units[u].moves = 0;
    }
    let out = w.fight(None);
    assert!(!out.press_on, "the third battle is the last");
    for &u in &w.live() {
        assert_eq!(w.g.units[u].assault, Some((to, 3)));
        assert_eq!((w.g.units[u].attacks_made, w.g.units[u].moves), (1, 0));
        assert!(!w.g.unit_assault_left(u, to) && w.g.unit_assault_spent(u, to));
        assert!(!w.g.unit_can_engage(u, to, WarTest::AtWar), "the count stops it");
    }
    let o = w.order(to, None, false);
    assert!(w.g.engage(o).is_err(), "no unit can attack there");
    // The turn resets it.
    for u in w.live() {
        w.g.unit_do_turn(u);
        assert_eq!(w.g.units[u].assault, None);
        assert_eq!(w.g.units[u].attacks_made, 0);
    }
}

/// Blitz: a unit that fought an assault's battles attacks that city no more this turn, but keeps
/// its second attack for another plot.
#[test]
fn blitz_keeps_its_attack_for_another_plot() {
    let mut w = world();
    let (to, west) = (w.to, w.west);
    let blitz = w.g.d.t::<PromotionType>("PROMOTION_BLITZ");
    for &u in &w.att.clone() {
        w.g.unit_set_has_promotion(u, blitz, true);
    }
    for _ in 0..3 {
        w.fight(None);
    }
    for &u in &w.live() {
        w.g.units[u].moves = 0;
        assert!(w.g.unit_has_attack_left(u));
        assert!(!w.g.unit_can_engage(u, to, WarTest::AtWar));
        assert!(w.g.unit_can_engage(u, west, WarTest::AtWar));
    }
}

/// No assault outside a city, in a forced attack (`unit_attack`) or a sally.
#[test]
fn no_assault_outside_a_city_a_forced_attack_or_a_sally() {
    let mut w = world();
    let (to, west) = (w.to, w.west);
    // A battle in the field.
    let o = w.order(west, None, false);
    let out = w.g.engage(o).expect("a battle");
    assert!(!out.press_on);
    for &u in &w.live() {
        assert_eq!(w.g.units[u].assault, None);
        assert_eq!(w.g.units[u].attacks_made, 1);
    }
    // A forced attack on the city.
    let mut w = world();
    let u = w.att[0];
    assert!(w.g.engage_unit_attack(u, to));
    assert_eq!(w.g.units[u].assault, None, "a forced attack starts none");
    // A sally: the city's guard attacks the plot next to it; it pays nothing and starts none.
    let mut w = world();
    let (p1, from) = (w.p1, w.from);
    let guard: Vec<UnitId> = w.g.map.plots[to].units.iter().copied().take(3).collect();
    let ctx = HitCtx::sally(to, from);
    let slots = w.g.engage_slots(&ctx);
    let places = w.g.engage_auto_formation(&guard, Side::Attacker, &slots, &ctx);
    let ord = EngageOrder { p: p1, from: to, to: from, launcher: None, squad: None, forced: None, log: Some(false), surprise: false };
    let out = w.g.engage_as(ord, Some(SallyForce { squad: None, places })).expect("a sally");
    assert!(!out.press_on);
    for &u in guard.iter().filter(|&&u| w.g.units.contains(u)) {
        assert_eq!((w.g.units[u].assault, w.g.units[u].attacks_made), (None, 0));
    }
}

/// The Thunderhead Tower strikes the assault's first battle only.
#[test]
fn the_pre_battle_strike_lands_once_in_an_assault() {
    let mut w = world_with(&["UNIT_CATAPULT"]);
    let tech = w.g.d.t::<TechType>("TECH_CARD_THUNDERHEAD_TOWER");
    for p in [w.p0, w.p1] {
        let t = w.g.players[p].team;
        w.g.team_set_has_tech(t, tech, true, None, false, false);
    }
    let b = w.g.d.t::<BuildingType>("BUILDING_THUNDERHEAD_TOWER");
    if let Some(class) = w.g.d.buildings[b].building_class_type {
        w.g.cities[w.city].building_tiers[class] = BuildingTierType::STANDARD;
    }
    w.g.city_set_num_real_building(w.city, b, 1);
    let strikes = |w: &mut World| {
        let o = w.order(w.to, None, true);
        let out = w.g.engage(o).expect("a battle");
        let log = w.g.battle_report(out.report).and_then(|r| r.log.clone()).expect("a log");
        log.events.iter().filter(|e| matches!(e, LogEvent::BuildingStrike { .. })).count()
    };
    assert_eq!(strikes(&mut w), 1, "the first battle is struck");
    assert_eq!(strikes(&mut w), 0, "a later battle of the assault is not");
}

/// The preview's assault: which battle this would be, of how many; none on a plot without a city;
/// the squad that just attacked is accepted for the next battle by its id.
#[test]
fn the_preview_counts_the_assault_and_takes_the_squad() {
    let mut w = world();
    let (p0, from, to, west) = (w.p0, w.from, w.to, w.west);
    let pv = w.g.engage_preview(&PreviewInput::new(p0, from, to)).expect("a plan");
    assert_eq!(pv.assault, Some((1, 3)));
    let pv = w.g.engage_preview(&PreviewInput::new(p0, from, west)).expect("a plan");
    assert_eq!(pv.assault, None);
    w.fight(None);
    let sq = w.live().iter().find_map(|&u| w.g.units[u].squad).expect("a squad");
    let pv = w.g.engage_preview(&PreviewInput { squad: Some(sq), ..PreviewInput::new(p0, from, to) }).expect("the squad may attack again");
    assert_eq!(pv.assault, Some((2, 3)));
    let out = w.fight(Some(sq));
    assert!(out.press_on);
    let pv = w.g.engage_preview(&PreviewInput { squad: Some(sq), ..PreviewInput::new(p0, from, to) }).expect("again");
    assert_eq!(pv.assault, Some((3, 3)));
    w.fight(Some(sq));
    assert!(w.g.engage_preview(&PreviewInput { squad: Some(sq), ..PreviewInput::new(p0, from, to) }).is_err(), "its battles are fought");
}

/// `Unit::assault` and a report's `press_on` are saved.
#[test]
fn the_assault_is_saved() {
    let mut w = world();
    let out = w.fight(None);
    let u = w.live()[0];
    let g2 = Game::load(w.g.d, &w.g.save()).expect("loads");
    assert_eq!(g2.units[u].assault, Some((w.to, 1)));
    assert_eq!(g2.battle_report(out.report).map(|r| r.outcome.press_on), Some(true));
}
