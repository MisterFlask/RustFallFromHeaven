//! Engagement combat scenarios (formation battles; docs/ENGAGEMENTS.md):
//! whole engagements through the rules' entries (`group_attack`, `group_attack_force`,
//! `unit_attack`) on small staged worlds: a squad's places and lanes, each kind's reach in the log
//! and a city's capture; the plot that falls only when no defender is left (a squad in reserve);
//! an ordered squad and the strongest; large units; siege units' caps on either side; defensive
//! strikes from the reserve and splash; fear; withdrawals on both sides; a
//! held line; hidden nationality in the report; the defenders left; an immortal reborn; a
//! conversion once after two kills; battle XP before the per-kill effects; captures and slaves
//! outside the army; Hidden's quirk with no free plot; Blitz; Taunt; the AI's preamble; a missile
//! strike and its kill; the capture of non-combatants; ships keeping the duel; saves; the ground's
//! rules in the log, a large unit's hits in a forest and wading across a river.
//!
//! Every battle is one squad against one squad (docs/ENGAGEMENTS.md, "Squads"), and units made
//! one at a time outside a city are one-unit armies: a test whose units fight together forms them
//! into one army first ([`World::army`]).
//!
//! The outcomes are random: a test either asserts what holds in every battle, or runs a handful
//! of seeds and asserts what must happen in at least one (each says which).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use ffh_core::controller::{AiHook, Controller};
use ffh_core::defs::MOVE_DIRECT_ATTACK;
use ffh_core::engagement::report::{BattleLog, BattleReport, DecidedBy, LogEvent, LogFate, SatOutWhy};
use ffh_core::engagement::formation::GroundRule;
use ffh_core::engagement::{EngageResult, FighterIdx, Side};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::rng::Rng;
use ffh_core::setup::GameSetup;
use ffh_data::*;

/// A duel map, players 0 and 1 at war (both AI), `from` and `to` two unowned flat grassland plots
/// side by side with no feature, improvement or river crossing.
struct World {
    g: Game,
    p0: PlayerId,
    p1: PlayerId,
    from: PlotIdx,
    to: PlotIdx,
}

fn world_with(war: bool) -> World {
    world_sized(war, "WORLDSIZE_DUEL")
}

fn world_sized(war: bool, size: &str) -> World {
    world_of(war, size, 2)
}

/// [`world_sized`] with `players` players (0 and 1 at war when `war`).
fn world_of(war: bool, size: &str, players: usize) -> World {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, players, size, 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let flat = |g: &Game, p: PlotIdx| {
        let plot = &g.map.plots[p];
        !g.plot_is_water(p)
            && !g.plot_is_peak(p)
            && !g.plot_is_hills(p)
            && plot.units.is_empty()
            && plot.owner.is_none()
            && plot.feature_type.is_none()
            && plot.improvement_type.is_none()
            && g.plot_defense_modifier(p, None, false) == 0
    };
    let (from, to) = g
        .map
        .plot_ids()
        .filter(|&p| flat(&g, p))
        .find_map(|p| {
            let (x, y) = g.map.xy(p);
            let q = g.map.plot_xy(x + 1, y)?;
            (flat(&g, q) && !g.plot_is_river_crossing(p, Some(DirectionType::DIRECTION_EAST))).then_some((p, q))
        })
        .expect("two flat plots side by side");
    let grass = d.t::<TerrainType>("TERRAIN_GRASS");
    g.map.plots[from].terrain_type = Some(grass);
    g.map.plots[to].terrain_type = Some(grass);
    let (p0, p1) = (PlayerId(0), PlayerId(1));
    for t in g.team_ids() {
        for tech in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
            g.team_set_has_tech(t, d.t::<TechType>(tech), true, None, false, false);
        }
    }
    if war {
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_declare_war(t0, t1, false, None);
    }
    World { g, p0, p1, from, to }
}

fn world() -> World {
    world_with(true)
}

impl World {
    fn unit(&mut self, owner: PlayerId, name: &str, at: PlotIdx) -> UnitId {
        let (x, y) = self.g.map.xy(at);
        let ty = self.g.d.t::<UnitType>(name);
        let u = self.g.player_init_unit(owner, ty, x, y, None, None);
        self.g.player_army_sync(owner);
        u
    }

    fn units(&mut self, owner: PlayerId, name: &str, at: PlotIdx, n: usize) -> Vec<UnitId> {
        (0..n).map(|_| self.unit(owner, name, at)).collect()
    }

    /// `units` (army units of `owner` on one plot, made one at a time: one-unit armies each) form
    /// one army, its squads auto-sorted into as few as hold them (docs/ENGAGEMENTS.md, "Squads"):
    /// up to five make one squad, which fights together. Its squads on the plot, in order.
    fn army(&mut self, owner: PlayerId, units: &[UnitId]) -> Vec<SquadId> {
        self.g.army_form(owner, units).expect("an army");
        let at = self.g.unit_plot(units[0]);
        let squads: Vec<SquadId> = self.g.squad_layouts_at(owner, at).iter().filter_map(|l| l.squad).collect();
        self.g.squad_auto_sort(owner, &squads).expect("sorted");
        self.g.squad_layouts_at(owner, at).iter().filter_map(|l| l.squad).collect()
    }

    fn promote(&mut self, u: UnitId, name: &str) {
        let p = self.g.d.t::<PromotionType>(name);
        self.g.unit_set_has_promotion(u, p, true);
    }

    fn city(&mut self, owner: PlayerId, at: PlotIdx, pct: i32) -> CityId {
        let (x, y) = self.g.map.xy(at);
        let c = self.g.player_init_city(owner, x, y, true, true);
        // (These battles are about the units placed: the city's guards, docs/SIEGES.md, are
        // removed.)
        self.g.city_remove_guards(c);
        let total = self.g.city_total_defense(c, false);
        self.g.cities[c].building_defense += pct - total;
        c
    }

    /// The same world (a save and load), its sync RNG seeded with `seed`.
    fn fork(&self, seed: u32) -> World {
        let mut g = Game::load(self.g.d, &self.g.save()).expect("a save of this build");
        g.soren_rand = Rng::new(seed);
        World { g, ..*self }
    }

    /// `u`'s group attacks `to` (an AI move order's direct attack); the reports it added.
    fn attack(&mut self, u: UnitId) -> (bool, Vec<BattleReport>) {
        let before = self.g.battle_report_next;
        let grp = self.g.units[u].group.expect("a group");
        let (x, y) = self.g.map.xy(self.to);
        let (attacked, _) = self.g.group_attack(grp, x, y, MOVE_DIRECT_ATTACK);
        let reports = self.g.battle_reports.iter().filter(|r| r.id >= before).cloned().collect();
        (attacked, reports)
    }

    fn alive(&self, u: UnitId) -> bool {
        self.g.units.contains(u) && !self.g.unit_is_dead(u)
    }
}

fn events(r: &BattleReport) -> &[LogEvent] {
    &r.log.as_ref().expect("a logged battle").events
}

/// Replays `log`'s battle on its grids and checks each action's reach against the field as it
/// stood: a strike (and a charge where flanking does not work) hits the front unit of one of the
/// target's lanes, a shot, spell or bombardment the backmost; no action comes from or falls on a
/// unit that is not on the field (fallen, escaped, sat out). Returns the actions checked.
fn check_reach(log: &BattleLog) -> usize {
    use ffh_data::ActionKind as K;
    let n = log.fighters.len();
    let mut row: Vec<Option<u8>> = log.fighters.iter().map(|f| f.place.map(|p| p.1)).collect();
    let mut on: Vec<bool> = log.fighters.iter().map(|f| f.place.is_some()).collect();
    for e in &log.events {
        if let LogEvent::SatOut { unit, .. } = e {
            on[*unit as usize] = false;
        }
    }
    let lanes = |i: usize| {
        let f = &log.fighters[i];
        let l = f.place.map_or(0, |p| p.0);
        l..=l + f.large as u8
    };
    let mut checked = 0;
    for e in &log.events {
        let LogEvent::Action(a) = e else { continue };
        assert!(on[a.actor as usize], "fighter {} acts off the field: {a:?}", a.actor);
        if let (Some(t), Some(first)) = (a.target, a.hits.first()) {
            let t = t as usize;
            assert_eq!(first.target as usize, t);
            assert!(on[t], "fighter {t} hit off the field: {a:?}");
            let side = log.fighters[t].side;
            let shares = |j: usize| j != t && on[j] && log.fighters[j].side == side && lanes(j).any(|l| lanes(t).contains(&l));
            let ahead = |j: usize| shares(j) && row[j] < row[t];
            let behind = |j: usize| shares(j) && row[j] > row[t];
            let field_charge = a.kind == K::Charge && log.ground.flanking();
            if a.kind == K::Strike || (a.kind == K::Charge && !field_charge) {
                assert!(!(0..n).any(ahead), "a strike past the front of its lane: {a:?}");
                checked += 1;
            }
            if matches!(a.kind, K::Shoot | K::Spell | K::Bombard) {
                assert!(!(0..n).any(behind), "a shot short of the back of its lane: {a:?}");
                checked += 1;
            }
        }
        for h in &a.hits {
            if h.killed || h.withdrew {
                on[h.target as usize] = false;
            }
        }
        if let Some(k) = &a.knocked {
            assert_eq!(row[k.unit as usize], Some(k.from));
            row[k.unit as usize] = Some(k.to);
        }
    }
    checked
}

/// A squad of 5 Axemen against an Axeman and 3 Archers, the garrison's one squad, in a city of
/// 50% defence (no wall building: docs/SIEGES.md):
/// each side commits its squad (5 places a side, the city's defence costs none) on its 3 lanes,
/// every strike and shot falls in its reach, and the city falls only when none of its defenders is
/// left: then the launcher's group takes it; else nobody moves. Every battle: the places, lanes and
/// reach; some seed of eight: the city taken.
#[test]
fn axemen_storm_a_walled_city_of_archers() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let c = w.city(p1, to, 50);
    w.g.city_set_population(c, 6);
    w.g.players[p1].human = true; // the battle log is written for a human's battle
    w.unit(p1, "UNIT_AXEMAN", to);
    w.units(p1, "UNIT_ARCHER", to, 3);
    assert_eq!(w.g.squad_layouts_at(p1, to).len(), 1, "the garrison's one squad");
    let axemen = w.units(p0, "UNIT_AXEMAN", from, 5);
    // Veterans: five of them can clear the four defenders in a battle's rounds (eight Axemen did
    // in the old ten slots).
    for &a in &axemen {
        w.g.unit_change_extra_combat_percent(a, 100);
    }
    assert_eq!(w.army(p0, &axemen).len(), 1);
    let (mut taken, mut checked) = (0, 0);
    for seed in 0..8 {
        let mut f = w.fork(seed);
        let (attacked, reports) = f.attack(axemen[0]);
        assert!(attacked);
        assert_eq!(reports.len(), 1, "one order, one engagement");
        let r = &reports[0];
        let log = r.log.as_ref().unwrap();
        assert_eq!(log.slots[0].total, 5, "a squad's 5 places, the city's defence costs none: {:?}", log.slots[0]);
        assert_eq!((r.sides[0].committed, r.sides[1].committed), (5, 4));
        assert_eq!((r.sides[0].slots, r.sides[1].slots), (5, 5), "the report keeps the slots");
        assert_eq!((r.sides[0].lanes, r.sides[1].lanes), (3, 3));
        assert_eq!(log.lanes, [3, 3]);
        assert!(log.ground.city && !log.ground.flanking());
        assert!(r.place.city.is_some());
        assert!(!log.ordered[0], "the rules' auto formation");
        checked += check_reach(log);
        let c_now = f.g.map.plots[to].plot_city.expect("the city stands");
        if r.outcome.result == EngageResult::Taken {
            assert_eq!(f.g.cities[c_now].owner, p0, "a taken city is captured");
            assert!(r.outcome.plot_taken && r.outcome.city_captured == Some(c_now));
            assert_eq!((r.sides[1].standing, r.outcome.defenders_left), (0, 0));
            assert!(!f.alive(axemen[0]) || f.g.unit_plot_opt(axemen[0]) == Some(to), "the launcher moved in unless it fell");
            taken += 1;
        } else {
            assert_eq!(f.g.cities[c_now].owner, p1);
            assert!(r.outcome.defenders_left > 0 && !r.outcome.plot_taken);
            assert!(axemen.iter().all(|&a| !f.alive(a) || f.g.unit_plot(a) == from), "seed {seed}: nobody moves");
        }
        // Every attacker that fought has made its attack.
        for &a in &axemen {
            if f.alive(a) {
                assert!(f.g.units[a].made_attack && f.g.units[a].attacks_made == 1);
            }
        }
    }
    assert!(taken > 0, "five axemen never took the city");
    assert!(checked > 50, "{checked} actions checked");
}

/// Who lost and what it does to the plot (docs/ENGAGEMENTS.md, "The result"): five axemen at
/// +400% against half-hurt warriors in a forest lose far less HP for any seed. Five warriors (one
/// squad): the survivors are pushed back and the launcher moves in. Eight in one army (two squads:
/// one fights, the other is the reserve) on open ground: the reserve is pushed back off the plot
/// with the line, away from the attackers, and the launcher moves in. Ten in a city (two
/// squads): nobody is pushed back, the reserve holds the plot and nobody moves. Every battle.
#[test]
fn the_plot_falls_to_a_won_battle_with_no_defender_left() {
    for (n, city) in [(5, false), (8, false), (10, true)] {
        let mut w = world();
        let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
        w.g.map.plots[to].feature_type = Some(w.g.d.t::<FeatureType>("FEATURE_FOREST"));
        if city {
            w.city(p1, to, 0);
        }
        w.g.players[p1].human = true;
        let defenders = w.units(p1, "UNIT_WARRIOR", to, n);
        for &d in &defenders {
            w.g.units[d].damage = 50;
        }
        assert_eq!(w.army(p1, &defenders).len(), if n > 5 { 2 } else { 1 });
        let axemen = w.units(p0, "UNIT_AXEMAN", from, 5);
        for &a in &axemen {
            w.g.unit_change_extra_combat_percent(a, 400);
            w.g.units[a].stat_pct[StatType::Defense.idx()] = 1000;
        }
        w.army(p0, &axemen);
        for seed in 0..4 {
            let mut f = w.fork(seed);
            let (_, reports) = f.attack(axemen[0]);
            let r = &reports[0];
            assert!(check_reach(r.log.as_ref().unwrap()) > 0);
            assert_eq!(r.outcome.loser, Some(Side::Defender), "seed {seed}: {:?}", r.outcome);
            assert!(r.outcome.hp_lost[1] > r.outcome.hp_lost[0], "seed {seed}: {:?}", r.outcome);
            let left: Vec<UnitId> = defenders.iter().copied().filter(|&d| f.alive(d)).collect();
            if city {
                assert!(matches!(r.outcome.result, EngageResult::Cleared | EngageResult::Held), "seed {seed}");
                assert!(!r.outcome.plot_taken && r.outcome.pushed == 0 && r.outcome.defenders_left == n as i32 - r.sides[1].fallen, "seed {seed}: {:?}", r.outcome);
                assert!(left.iter().all(|&d| f.g.unit_plot(d) == to), "seed {seed}: nobody is pushed back from a city");
                assert!(axemen.iter().all(|&a| f.g.unit_plot(a) == from), "seed {seed}: nobody moves");
            } else {
                assert_eq!(r.outcome.result, EngageResult::Taken, "seed {seed}");
                assert!(r.outcome.plot_taken && r.outcome.defenders_left == 0, "seed {seed}: {:?}", r.outcome);
                assert_eq!(r.outcome.pushed, left.len() as i32, "seed {seed}: every survivor is pushed back");
                let (tx, ty) = f.g.map.xy(to);
                for &d in &left {
                    let at = f.g.unit_plot(d);
                    let (x, y) = f.g.map.xy(at);
                    assert!(at != to && at != from && f.g.step_distance(x, y, tx, ty) == 1, "seed {seed}: pushed next to the plot, not onto the attackers");
                }
                assert_eq!(f.g.unit_plot(axemen[0]), to, "seed {seed}: the launcher moved in");
            }
        }
    }
}

/// A battle lost by HP does not take the plot: one healthy
/// warrior with Defense raised so far that it is hardly hurt, against a dying attacker that a
/// sure withdrawal saves (it loses all the HP it had left). The warrior stays, the attacker
/// stays; and the same rule holds for every report of the game's battles. Every battle.
#[test]
fn a_battle_lost_by_hp_does_not_take_the_plot() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let d = w.unit(p1, "UNIT_WARRIOR", to);
    w.g.units[d].stat_pct[StatType::Defense.idx()] = 100_000;
    let a = w.unit(p0, "UNIT_HORSEMAN", from);
    w.g.unit_change_extra_withdrawal(a, 100);
    w.g.units[a].damage = 70;
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(a);
        let r = &reports[0];
        assert_eq!(r.outcome.loser, Some(Side::Attacker), "seed {seed}: {:?}", r.outcome);
        assert_eq!((r.outcome.loser, r.outcome.decided_by), ffh_core::engagement::engage_verdict(r.tally()));
        assert_eq!(r.outcome.decided_by, DecidedBy::Damage, "seed {seed}: nobody fell, the HP decide");
        assert!(!r.outcome.plot_taken && r.outcome.pushed == 0, "seed {seed}");
        assert!(f.alive(d) && f.g.unit_plot(d) == to, "seed {seed}: the winner holds");
        assert!(f.alive(a) && f.g.unit_plot(a) == from, "seed {seed}: the loser stays where it was");
    }
}

/// A hand-set squad is the one fought, cell for cell (docs/ENGAGEMENTS.md, "Squads"): the log
/// says the squad was ordered, a large unit fills two cells; a squad that cannot attack there is
/// refused and changes nothing. Without an order, the strongest squad, as the layout has it.
/// Every battle.
#[test]
fn the_ordered_squad_is_the_one_fought() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p1].human = true;
    w.units(p1, "UNIT_WARRIOR", to, 2);
    let axemen = w.units(p0, "UNIT_AXEMAN", from, 2);
    let archer = w.unit(p0, "UNIT_ARCHER", from);
    let giant = w.unit(p0, "UNIT_WAR_ELEPHANT", from);
    let all: Vec<UnitId> = axemen.iter().copied().chain([archer, giant]).collect();
    let army = w.g.army_form(p0, &all).expect("an army");
    let grp = w.g.armies[army].group.expect("the army's group");
    let (x, y) = w.g.map.xy(to);
    // One squad of 5 places: the archer in front, the axemen behind, the war elephant (an animal
    // is no army unit, so it may stand in the army's squad) in the rear across lanes 1 and 2.
    let order = [(archer, 0u8, 0u8), (axemen[0], 0, 1), (axemen[1], 2, 1), (giant, 1, 2)];
    let squad = w.g.units[axemen[0]].squad.expect("a squad");
    for &(u, lane, row) in &order {
        w.g.units[u].squad = Some(squad);
        w.g.units[u].squad_cell = row * 3 + lane;
    }
    w.g.squads[squad].hand_set = true;
    w.g.player_army_sync(p0);
    for &(u, lane, row) in &order {
        assert_eq!((w.g.units[u].squad, w.g.units[u].squad_cell), (Some(squad), row * 3 + lane), "{u:?}");
    }
    let mut f = w.fork(3);
    f.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, Some(squad)).expect("the attack");
    let r = f.g.battle_reports.last().expect("a report").clone();
    let log = r.log.as_ref().unwrap();
    assert!(log.ordered[0] && !log.ordered[1]);
    for &(u, lane, row) in &order {
        let lf = log.fighters.iter().find(|lf| lf.unit == u).expect("in the log");
        assert_eq!(lf.place, Some((lane, row)), "{u:?}");
    }
    let g = log.fighters.iter().find(|lf| lf.unit == giant).unwrap();
    assert!(g.large && g.max_hp == 75, "a large unit: two cells and its own HP, 150% of a frontline unit's ({})", g.max_hp);
    assert_eq!((r.sides[0].committed, r.sides[0].used), (4, 5));
    check_reach(log);

    // A squad that cannot attack there (the defender's): refused, nothing changed.
    let mut f = w.fork(3);
    f.g.player_army_sync(p1);
    let theirs = f.g.map.plots[to].units.iter().find_map(|&u| f.g.units[u].squad).expect("their squad");
    let before = f.g.save();
    assert!(f.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, Some(theirs)).is_err());
    assert!(f.g.save() == before, "a refused order changes nothing");

    // No order: the strongest squad, as its cells say.
    let mut f = w.fork(3);
    f.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, None).expect("the attack");
    let r = f.g.battle_reports.last().unwrap().clone();
    let log = r.log.as_ref().unwrap();
    assert!(!log.ordered[0]);
    for &(u, lane, row) in &order {
        let lf = log.fighters.iter().find(|lf| lf.unit == u).expect("in the log");
        assert_eq!(lf.place, Some((lane, row)));
    }
}

/// Attacking catapults never take a defender past their combat limit, and leave once every
/// target is at it: a city held by one warrior is not emptied. Defending catapults have no limit
/// and fight to the end. Every battle.
#[test]
fn siege_units_cap_on_attack_and_fight_to_the_end_on_defense() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.city(p1, to, 0);
    let warrior = w.unit(p1, "UNIT_WARRIOR", to);
    let cats = w.units(p0, "UNIT_CATAPULT", from, 3);
    for seed in 0..6 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(cats[0]);
        let r = &reports[0];
        assert!(f.alive(warrior), "seed {seed}");
        assert!(f.g.units[warrior].damage <= 75, "seed {seed}: {}", f.g.units[warrior].damage);
        assert!(!r.outcome.plot_taken);
        assert_ne!(r.outcome.result, EngageResult::Taken);
        assert_eq!(f.g.cities[f.g.map.plots[to].plot_city.unwrap()].owner, p1);
    }
    // Defending catapults have no limit: they fall to the axemen. Some seed of four.
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.city(p1, to, 0);
    w.units(p1, "UNIT_CATAPULT", to, 2);
    let axemen = w.units(p0, "UNIT_AXEMAN", from, 4);
    let mut lost = 0;
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(axemen[0]);
        lost += reports[0].sides.iter().map(|s| s.fallen).sum::<i32>();
    }
    assert!(lost > 0, "nobody ever fell");
}

/// Ten archers in one army, two squads of five: the squad left in reserve still makes defensive
/// strikes, and the catapult (collateral damage) in the attacking squad splashes its hits on the
/// target's neighbours. Some seed of six for each.
#[test]
fn the_reserve_strikes_and_the_catapult_splashes() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p1].human = true;
    let archers = w.units(p1, "UNIT_ARCHER", to, 10);
    assert_eq!(w.army(p1, &archers).len(), 2);
    let cat = w.unit(p0, "UNIT_CATAPULT", from);
    // Tough enough to outlive the archers' first volleys (it acts last: speed 1).
    w.g.units[cat].stat_pct[StatType::Defense.idx()] = 2000;
    let axemen = w.units(p0, "UNIT_AXEMAN", from, 4);
    let squad: Vec<UnitId> = axemen.iter().copied().chain([cat]).collect();
    assert_eq!(w.army(p0, &squad).len(), 1);
    let (mut strikes, mut collateral) = (0, 0);
    for seed in 0..6 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(cat);
        let r = &reports[0];
        assert_eq!((r.sides[0].committed, r.sides[1].committed), (5, 5));
        // The squad in reserve and the line's survivors: on the plot, or pushed back with the
        // line when it lost (outside a city).
        assert_eq!(r.outcome.defenders_left + r.outcome.pushed, 5 + r.sides[1].standing + r.sides[1].sat_out, "seed {seed}: {:?}", r.outcome);
        let log = r.log.as_ref().unwrap();
        let cat_b = log.fighters.iter().position(|lf| lf.unit == cat).expect("the catapult fights") as u16;
        for ev in &log.events {
            match ev {
                LogEvent::DefStrike { striker, .. } if log.fighters[*striker as usize].place.is_none() => strikes += 1,
                LogEvent::Action(a) if a.actor == cat_b => collateral += a.hits.iter().filter(|h| h.splash && h.dmg > 0).count(),
                _ => {}
            }
        }
        check_reach(log);
    }
    assert!(strikes > 0, "no reserve archer ever struck");
    assert!(collateral > 0, "the catapult never splashed");
}

/// A Fear defender makes some attackers sit out (their attack spent, their cell empty: they never
/// act). Some seed.
#[test]
fn fear_sits_attackers_out() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p1].human = true;
    let scary = w.unit(p1, "UNIT_AXEMAN", to);
    w.g.units[scary].fear = 1;
    let warriors = w.units(p0, "UNIT_WARRIOR", from, 4);
    // One squad: all four fight (a unit of another squad would neither fight nor spend its attack).
    assert_eq!(w.army(p0, &warriors).len(), 1);
    let mut sat = 0;
    for seed in 0..6 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(warriors[0]);
        let r = &reports[0];
        let afraid = events(r).iter().filter(|e| matches!(e, LogEvent::SatOut { why: SatOutWhy::Afraid, .. })).count() as i32;
        assert_eq!(afraid, r.sides[0].sat_out);
        let log = r.log.as_ref().unwrap();
        assert_eq!(log.fighters.iter().filter(|lf| lf.fate == Some(LogFate::SatOut)).count() as i32, afraid);
        check_reach(log);
        sat += afraid;
        for &u in &warriors {
            if f.alive(u) {
                assert_eq!(f.g.units[u].attacks_made, 1, "a unit that sat out spent its attack too");
            }
        }
    }
    assert!(sat > 0, "nobody was ever afraid");
}

/// A defender with a sure defensive withdrawal leaves the battle alive and flees outside a city;
/// in a city it has no withdrawal and stays. Every battle.
#[test]
fn defensive_withdrawal_only_outside_cities() {
    for in_city in [false, true] {
        let mut w = world();
        let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
        if in_city {
            w.city(p1, to, 0);
        }
        let runner = w.unit(p1, "UNIT_WARRIOR", to);
        w.g.unit_change_extra_withdrawal(runner, 100);
        let axemen = w.units(p0, "UNIT_AXEMAN", from, 5);
        w.army(p0, &axemen);
        for seed in 0..4 {
            let mut f = w.fork(seed);
            let (_, reports) = f.attack(axemen[0]);
            let r = &reports[0];
            if in_city {
                assert_eq!(r.sides[1].escaped, 0);
            } else {
                assert_eq!(r.sides[1].escaped, 1, "seed {seed}");
                assert!(f.alive(runner) && f.g.unit_plot(runner) != to);
            }
        }
    }
}

/// A wounded attacker with a sure withdrawal against a far stronger defender leaves alive when a
/// hit would kill it, stays where it was, in its army, and has made its attack. Every battle.
#[test]
fn an_attacker_withdraws_and_stays_in_its_army() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let wall = w.unit(p1, "UNIT_AXEMAN", to);
    w.g.units[wall].stat_pct[StatType::Defense.idx()] = 900;
    w.g.unit_change_extra_combat_percent(wall, 900);
    // A sure hit: in a battle of one round its two strikes must not both miss.
    w.g.units[wall].stat_pct[StatType::Accuracy.idx()] = 200;
    let rider = w.unit(p0, "UNIT_HORSEMAN", from);
    w.g.unit_change_extra_withdrawal(rider, 100);
    w.g.units[rider].damage = 80;
    let army = w.g.units[rider].army;
    assert!(army.is_some());
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(rider);
        let r = &reports[0];
        assert_eq!(r.outcome.result, EngageResult::Repulsed, "seed {seed}");
        assert_eq!(r.sides[0].escaped, 1);
        assert!(f.alive(rider) && f.g.unit_plot(rider) == from);
        assert_eq!(f.g.units[rider].army, army);
        assert!(f.g.units[rider].made_attack);
    }
}

/// Two sides that can hardly hurt each other fight every round and both lines hold: the city
/// does not change hands and nobody moves (in a city nobody is pushed back, whoever lost the
/// hundredths of HP). Every battle.
#[test]
fn a_held_line_keeps_the_plot() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.city(p1, to, 0);
    let d = w.unit(p1, "UNIT_WARRIOR", to);
    let a = w.unit(p0, "UNIT_WARRIOR", from);
    for u in [a, d] {
        w.g.units[u].stat_pct[StatType::Defense.idx()] = 100_000;
    }
    let mut f = w.fork(1);
    let (_, reports) = f.attack(a);
    let r = &reports[0];
    assert_eq!((r.outcome.result, r.outcome.rounds), (EngageResult::Held, f.g.d.defines.engagement_rounds));
    assert!(!r.outcome.plot_taken && f.alive(a) && f.alive(d));
    assert_eq!(f.g.unit_plot(d), to);
}

/// A hidden-nationality force at peace attacks: the defender's report shows the barbarians as
/// the attacker, the attacker's its real owner.
#[test]
fn hidden_nationality_shows_the_barbarian() {
    let mut w = world_with(false);
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let d = w.unit(p1, "UNIT_WARRIOR", to);
    w.g.units[d].damage = 80;
    let a = w.unit(p0, "UNIT_AXEMAN", from);
    w.promote(a, "PROMOTION_HIDDEN_NATIONALITY");
    let barbarian = w.g.barbarian_player();
    let mut f = w.fork(1);
    let (attacked, reports) = f.attack(a);
    assert!(attacked);
    let r = &reports[0];
    let side = &r.sides[0];
    assert_eq!((side.player, side.shown_player), (p0, barbarian));
    assert_eq!(r.owner_for(p1, Side::Attacker, side.player, side.shown_player), barbarian);
    assert_eq!(r.owner_for(p0, Side::Attacker, side.player, side.shown_player), p0);
    assert!(!f.g.teams[f.g.players[p0].team].at_war[f.g.players[p1].team], "no war was declared");
}

/// An immortal defender killed in the battle is reborn in its capital.
#[test]
fn an_immortal_is_reborn() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let capital = w.g.players[p1].cities.first().copied().unwrap_or_else(|| {
        let (tx, ty) = w.g.map.xy(to);
        let at = w
            .g
            .map
            .plot_ids()
            .find(|&p| {
                let (x, y) = w.g.map.xy(p);
                !w.g.plot_is_water(p) && !w.g.plot_is_peak(p) && w.g.map.plots[p].owner.is_none() && w.g.plot_distance(x, y, tx, ty) > 6
            })
            .unwrap();
        w.city(p1, at, 0)
    });
    let hero = w.unit(p1, "UNIT_WARRIOR", to);
    w.promote(hero, "PROMOTION_IMMORTAL");
    w.g.units[hero].damage = 95;
    let axemen = w.units(p0, "UNIT_AXEMAN", from, 4);
    let mut reborn = 0;
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(axemen[0]);
        if reports[0].sides[1].lost.is_empty() {
            continue;
        }
        assert!(f.alive(hero), "seed {seed}: the immortal is gone");
        assert_eq!(f.g.unit_plot(hero), f.g.city_plot(capital));
        reborn += 1;
    }
    assert!(reborn > 0);
}

/// A Ravenous Werewolf (it always converts after a kill) that kills two units in one battle
/// converts once, into one Werewolf that keeps the XP of both kills.
#[test]
fn a_werewolf_converts_once_after_its_last_kill() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let victims = w.units(p1, "UNIT_WARRIOR", to, 2);
    for &v in &victims {
        w.g.units[v].damage = 97;
        // Weak hits: the wolf (60 HP) outlives the round whatever its rolls.
        w.g.units[v].stat_pct[StatType::Attack.idx()] = -90;
    }
    // One squad: both stand in the battle.
    w.army(p1, &victims);
    let wolf = w.unit(p0, "UNIT_RAVENOUS_WEREWOLF", from);
    let werewolf = w.g.d.t::<UnitType>("UNIT_WEREWOLF");
    let mut both = 0;
    for seed in 0..12 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(wolf);
        let r = &reports[0];
        let kills: i32 = r.sides[1].lost.iter().map(|(_, n)| n).sum();
        let new: Vec<UnitId> = f.g.players[p0].units.iter().copied().filter(|&u| f.g.units[u].unit_type == werewolf && !f.g.unit_is_dead(u)).collect();
        if kills == 0 {
            assert!(new.is_empty());
            continue;
        }
        assert_eq!(new.len(), 1, "seed {seed}: converted once");
        if kills == 2 {
            assert!(f.g.units[new[0]].experience >= 2 * f.g.d.defines.min_experience_per_combat, "the XP of both kills");
            both += 1;
        }
    }
    assert!(both > 0, "never two kills");
}

/// A Goblin that beats a Wolf becomes one Wolf Rider, which has made the Goblin's attack: it is
/// where the Goblin would be, and does not attack again this turn.
#[test]
fn a_goblin_that_beats_a_wolf_becomes_a_wolf_rider_that_has_attacked() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let wolf = w.unit(p1, "UNIT_WOLF", to);
    w.g.units[wolf].damage = 97;
    w.g.units[wolf].stat_pct[StatType::Attack.idx()] = -90;
    let goblin = w.unit(p0, "UNIT_GOBLIN", from);
    w.g.unit_change_extra_combat_percent(goblin, 400);
    w.g.units[goblin].stat_pct[StatType::Defense.idx()] = 1_000;
    let rider = w.g.d.t::<UnitType>("UNIT_WOLF_RIDER");
    let mut won = 0;
    for seed in 0..12 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(goblin);
        let r = &reports[0];
        let riders: Vec<UnitId> = f.g.players[p0].units.iter().copied().filter(|&u| f.g.units[u].unit_type == rider && !f.g.units[u].death_delay).collect();
        if f.alive(wolf) {
            assert!(riders.is_empty(), "seed {seed}: no kill, no rider");
            continue;
        }
        assert_eq!(riders.len(), 1, "seed {seed}: one rider");
        assert!(f.g.units[riders[0]].made_attack && f.g.units[riders[0]].moves > 0, "seed {seed}: the attack is spent");
        if r.outcome.plot_taken {
            assert_eq!(f.g.unit_plot(riders[0]), to, "seed {seed}: it advanced");
        }
        won += 1;
    }
    assert!(won > 0, "the Goblin never won");
}

/// Blitz: a second engagement in the turn, not a third. At a city the assault's battles
/// (docs/ENGAGEMENTS.md) cost no attack: three battles there, the Blitz attack kept, no fourth.
#[test]
fn blitz_attacks_twice() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    // In a city: the warrior is not pushed back by a lost battle, and is there to attack again.
    w.city(p1, to, 0);
    let d = w.unit(p1, "UNIT_WARRIOR", to);
    let a = w.unit(p0, "UNIT_HORSEMAN", from);
    w.promote(a, "PROMOTION_BLITZ");
    for u in [a, d] {
        w.g.units[u].stat_pct[StatType::Defense.idx()] = 100_000;
    }
    let mut f = w.fork(1);
    assert_eq!(f.attack(a).1.len(), 1);
    f.g.units[a].moves = 0;
    assert_eq!(f.attack(a).1.len(), 1, "the assault's second battle");
    f.g.units[a].moves = 0;
    assert_eq!(f.attack(a).1.len(), 1, "its third");
    assert_eq!(f.g.units[a].attacks_made, 1, "the later battles cost no attack");
    assert!(f.g.unit_has_attack_left(a), "Blitz: one more, elsewhere");
    f.g.units[a].moves = 0;
    let (attacked, reports) = f.attack(a);
    assert!(!attacked && reports.is_empty(), "no fourth battle at the city");
}

/// `unit_attack` (Taunt, events) is a one-unit engagement whatever the unit's moves and attacks
/// this turn: three units, three engagements.
#[test]
fn unit_attack_is_a_forced_engagement() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let d = w.unit(p1, "UNIT_AXEMAN", to);
    w.g.units[d].stat_pct[StatType::Defense.idx()] = 100_000;
    let taunted = w.units(p0, "UNIT_WARRIOR", from, 3);
    for &u in &taunted {
        w.g.units[u].made_attack = true;
        w.g.units[u].attacks_made = 1;
        w.g.units[u].stat_pct[StatType::Defense.idx()] = 100_000;
    }
    let mut f = w.fork(1);
    for &u in &taunted {
        f.g.unit_attack(u, to);
    }
    assert_eq!(f.g.battle_reports.len(), 3);
    assert!(f.g.battle_reports.iter().all(|r| r.sides[0].committed == 1 && r.sides[1].committed == 1));
}

/// A Fireball strikes one defender and dies; no engagement, no report.
#[test]
fn a_missile_strikes_and_dies() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let ds = w.units(p1, "UNIT_WARRIOR", to, 2);
    let fireball = w.unit(p0, "UNIT_FIREBALL", from);
    let mut f = w.fork(1);
    let (attacked, reports) = f.attack(fireball);
    assert!(attacked && reports.is_empty());
    assert!(!f.g.units.contains(fireball) || f.g.units[fireball].death_delay, "the missile dies");
    assert!(ds.iter().any(|&u| !f.alive(u) || f.g.units[u].damage > 0), "it hit someone");
}

/// No defender, only a slave: today's attack captures it.
#[test]
fn non_combatants_are_captured() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.unit(p1, "UNIT_SLAVE", to);
    let a = w.unit(p0, "UNIT_AXEMAN", from);
    let mut f = w.fork(1);
    let (attacked, reports) = f.attack(a);
    assert!(attacked && reports.is_empty());
    assert_eq!(f.g.unit_plot(a), to);
    assert!(f.g.map.plots[to].units.iter().all(|&u| f.g.units[u].owner == p0), "the slave is ours");
}

/// Ships fight ships in the duel: no engagement, no report.
#[test]
fn ships_keep_the_duel() {
    let mut w = world_with(true);
    let (p0, p1) = (w.p0, w.p1);
    // Two empty land plots side by side, away from `from` and `to`, made sea.
    let (a, b) = w
        .g
        .map
        .plot_ids()
        .filter(|&p| p != w.from && p != w.to && !w.g.plot_is_water(p) && w.g.map.plots[p].units.is_empty() && w.g.map.plots[p].owner.is_none())
        .find_map(|p| {
            let (x, y) = w.g.map.xy(p);
            let q = w.g.map.plot_xy(x, y + 1)?;
            (q != w.from && q != w.to && !w.g.plot_is_water(q) && w.g.map.plots[q].units.is_empty() && w.g.map.plots[q].owner.is_none()).then_some((p, q))
        })
        .expect("two land plots");
    for p in [a, b] {
        w.g.plot_set_plot_type(p, PlotType::PLOT_OCEAN, true);
    }
    assert!(w.g.plot_is_water(a) && w.g.plot_is_water(b));
    w.to = b;
    let ship = w.unit(p0, "UNIT_TRIREME", a);
    let target = w.unit(p1, "UNIT_TRIREME", b);
    let mut f = w.fork(7);
    let (attacked, reports) = f.attack(ship);
    assert!(attacked && reports.is_empty(), "a duel, no engagement");
    assert!(!f.alive(ship) || !f.alive(target) || f.g.units[ship].damage > 0 || f.g.units[target].damage > 0, "the duel was fought");
}

/// A real engagement's report, with its log, survives a save and load.
#[test]
fn reports_survive_a_save() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p1].human = true;
    w.units(p1, "UNIT_ARCHER", to, 2);
    let a = w.units(p0, "UNIT_AXEMAN", from, 3);
    let mut f = w.fork(2);
    let (_, reports) = f.attack(a[0]);
    assert!(reports[0].log.is_some());
    let h = Game::load(f.g.d, &f.g.save()).unwrap();
    assert_eq!(h.battle_reports, f.g.battle_reports);
    assert_eq!(h.battle_report_next, f.g.battle_report_next);
    // The fates of the log's committed fighters match the report.
    let log = reports[0].log.as_ref().unwrap();
    let killed = log.fighters.iter().filter(|lf| lf.side == Side::Defender && matches!(lf.fate, Some(LogFate::Fell { .. }))).count() as i32;
    assert_eq!(killed, reports[0].sides[1].fallen);
    assert_eq!(killed, reports[0].sides[1].lost.iter().map(|(_, n)| n).sum::<i32>());
}

/// The report counts the defender's units still on the plot (its reserve and its line's
/// survivors), also for a hidden-nationality attack at peace. In a city, where nobody is pushed
/// back. Every battle.
#[test]
fn the_report_counts_the_reserve_left() {
    let mut w = world_with(false);
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.city(p1, to, 0);
    let warriors = w.units(p1, "UNIT_WARRIOR", to, 9);
    for &d in &warriors {
        w.g.units[d].damage = 60;
    }
    // Nine in one army: two squads, one fights, the other is the reserve.
    assert_eq!(w.army(p1, &warriors).len(), 2);
    let a = w.units(p0, "UNIT_AXEMAN", from, 4);
    for &u in &a {
        w.promote(u, "PROMOTION_HIDDEN_NATIONALITY");
    }
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let (attacked, reports) = f.attack(a[0]);
        assert!(attacked);
        let r = &reports[0];
        let committed = r.sides[1].committed;
        assert_eq!(r.sides[1].slots, 5);
        assert!(committed == 4 || committed == 5, "seed {seed}: one of the two squads: {committed}");
        assert_eq!(r.outcome.defenders_left, 9 - committed + r.sides[1].standing + r.sides[1].sat_out, "seed {seed}: {:?}", r.outcome);
    }
}

/// Battle XP is granted before the per-kill effects (as the duel grants it before `combatWon`):
/// the log's XP of the killer is the battle's alone, its kill's heal and free XP follow, and the
/// unit ends with both XP. Every battle with a kill.
#[test]
fn battle_xp_comes_before_the_per_kill_effects() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.players[p1].human = true;
    let v = w.unit(p1, "UNIT_WARRIOR", to);
    w.g.units[v].damage = 90;
    let killer = w.unit(p0, "UNIT_AXEMAN", from);
    w.g.units[killer].damage = 50;
    w.g.units[killer].combat_heal_percent = 30;
    w.g.players[p0].free_xp_from_combat = 7;
    let mut kills = 0;
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let before = f.g.units[killer].experience;
        let (_, reports) = f.attack(killer);
        let r = &reports[0];
        if r.sides[1].lost.is_empty() {
            continue;
        }
        kills += 1;
        let evs = events(r);
        let xp_at = evs.iter().position(|e| matches!(e, LogEvent::Xp { unit: 0, .. })).expect("the killer's battle XP");
        let heal_at = evs.iter().position(|e| matches!(e, LogEvent::Heal { unit: 0, .. })).expect("the heal on a kill");
        assert!(xp_at < heal_at, "seed {seed}: battle XP first");
        let LogEvent::Xp { amount, .. } = evs[xp_at] else { unreachable!() };
        assert!(amount >= f.g.d.defines.min_experience_per_combat, "seed {seed}: {amount}");
        assert_eq!(f.g.units[killer].experience - before, amount + 7, "seed {seed}: the battle's XP, then the kill's free XP");
    }
    assert!(kills > 0, "never a kill");
}

/// Captured and enslaved units appear on the capturer's plot outside the engagement and its army:
/// in a group of their own and in no army of the capturer's. Every battle with the kill.
#[test]
fn captures_and_slaves_are_outside_the_army() {
    // A captured animal (Subdue Animal captures every animal it kills).
    let mut w = world();
    let (p0, from, to) = (w.p0, w.from, w.to);
    let barbarian = w.g.barbarian_player();
    let wolf = w.unit(barbarian, "UNIT_WOLF", to);
    w.g.units[wolf].damage = 95;
    let tamer = w.unit(p0, "UNIT_AXEMAN", from);
    w.promote(tamer, "PROMOTION_SUBDUE_ANIMAL");
    // The wolf can hardly hurt it: the tamer wins the battle and moves in.
    w.g.units[tamer].stat_pct[StatType::Defense.idx()] = 100_000;
    let army = w.g.units[tamer].army;
    assert!(army.is_some());
    let wolf_type = w.g.d.t::<UnitType>("UNIT_WOLF");
    let mut captured = 0;
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(tamer);
        let r = &reports[0];
        if r.sides[1].lost.is_empty() {
            continue;
        }
        assert!(f.alive(tamer), "seed {seed}");
        let ours: Vec<UnitId> = f.g.players[p0].units.iter().copied().filter(|&u| f.g.units[u].unit_type == wolf_type).collect();
        assert_eq!(ours.len(), 1, "seed {seed}: the wolf is captured");
        let cu = ours[0];
        assert_eq!(f.g.unit_plot(cu), from, "seed {seed}: on the capturer's plot (the tamer moved in)");
        assert_eq!(f.g.unit_plot(tamer), to, "seed {seed}");
        assert_ne!(f.g.units[cu].group, f.g.units[tamer].group, "seed {seed}");
        assert_eq!(f.g.units[tamer].army, army, "seed {seed}");
        assert!(f.g.units[cu].army.is_none() || f.g.units[cu].army != army, "seed {seed}: not in the tamer's army");
        assert_eq!(r.sides[0].committed, 1, "seed {seed}: not in the engagement");
        captured += 1;
    }
    assert!(captured > 0, "the tamer never took the wolf");

    // A slave (the player's enslavement chance).
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let v = w.unit(p1, "UNIT_WARRIOR", to);
    w.g.units[v].damage = 95;
    let master = w.unit(p0, "UNIT_AXEMAN", from);
    w.units(p0, "UNIT_AXEMAN", from, 2);
    w.g.players[p0].enslavement_chance = 100;
    let slave = opt_from_i32::<UnitType>(w.g.d.defines.slave_unit).expect("a slave unit");
    let mut enslaved = 0;
    for seed in 0..4 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(master);
        if reports[0].sides[1].lost.is_empty() {
            continue;
        }
        let slaves: Vec<UnitId> = f.g.players[p0].units.iter().copied().filter(|&u| f.g.units[u].unit_type == slave).collect();
        assert_eq!(slaves.len(), 1, "seed {seed}: one slave");
        let su = slaves[0];
        assert_eq!(f.g.unit_plot(su), from, "seed {seed}: on the killer's plot");
        for a in f.g.players[p0].units.clone() {
            if a != su && f.alive(a) {
                assert_ne!(f.g.units[su].group, f.g.units[a].group, "seed {seed}");
                assert!(f.g.units[su].army.is_none() || f.g.units[su].army != f.g.units[a].army, "seed {seed}");
            }
        }
        enslaved += 1;
    }
    assert!(enslaved > 0, "the warrior never fell");
}

/// A Hidden attacker loses Hidden after the battle (removed by combat); with a visible enemy on its
/// plot and every plot around it taken, today's quirk kills it there and then. The post-battle
/// steps after that go on without the unit. Every battle (it always survives the fight).
#[test]
fn a_hidden_attacker_with_no_free_plot_dies_after_the_battle() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    // A city (nobody is pushed back from it) and eleven weak warriors in it: one stays in
    // reserve and keeps `to` taken.
    w.city(p1, to, 0);
    for d in w.units(p1, "UNIT_WARRIOR", to, 11) {
        w.g.units[d].damage = 90;
    }
    let hidden = w.unit(p0, "UNIT_AXEMAN", from);
    w.promote(hidden, "PROMOTION_HIDDEN");
    w.g.unit_change_extra_combat_percent(hidden, 3000);
    w.g.units[hidden].stat_pct[StatType::Defense.idx()] = 3000;
    assert!(w.g.unit_is_invisible(hidden, w.g.players[p1].team, true));
    // An enemy on the attacker's own plot (it does not see the Hidden unit) and on every other
    // land plot around it.
    let (fx, fy) = w.g.map.xy(from);
    for dx in -1..=1 {
        for dy in -1..=1 {
            if let Some(q) = w.g.map.plot_xy(fx + dx, fy + dy) {
                if q != to && !w.g.plot_is_water(q) && !w.g.plot_is_peak(q) {
                    w.unit(p1, "UNIT_WARRIOR", q);
                }
            }
        }
    }
    assert!(w.g.map.plots[from].units.iter().any(|&u| w.g.units[u].owner == p1), "an enemy shares the attacker's plot");
    for seed in 0..4 {
        let mut f = w.fork(seed);
        f.g.telemetry = ffh_core::telemetry::Telemetry::new(None);
        let (attacked, reports) = f.attack(hidden);
        assert!(attacked);
        let r = &reports[0];
        assert_eq!((r.sides[0].committed, r.sides[0].lost.len()), (1, 0), "seed {seed}: it fought and survived");
        assert_ne!(r.outcome.result, EngageResult::Taken, "seed {seed}: the reserve holds the plot");
        assert!(!r.outcome.plot_taken && r.outcome.defenders_left >= 1, "seed {seed}: {:?}", r.outcome);
        assert!(!f.g.units.contains(hidden), "seed {seed}: no free plot, the quirk killed it");
        assert!(f.g.players[p0].units.iter().all(|&u| u != hidden));
        assert!(f.g.players[p0].armies.iter().all(|&a| f.g.armies[a].group.map_or(true, |g| f.g.groups.contains(g))), "seed {seed}: armies settled");
    }
}

/// Taunt makes each adjacent enemy attack the caster, one engagement each; once one has killed
/// the caster the spell ends: one report. Every cast.
#[test]
fn taunt_stops_when_the_caster_dies() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let caster = w.unit(p0, "UNIT_HARLEQUIN", from);
    assert!(w.g.unit_engages_on_land(caster), "the Harlequin defends in an engagement");
    w.g.units[caster].damage = 99;
    w.g.unit_change_extra_withdrawal(caster, -1000);
    let taunted = w.units(p1, "UNIT_AXEMAN", to, 3);
    for &u in &taunted {
        w.g.units[u].resist = -1000;
        w.g.unit_change_extra_combat_percent(u, 900);
    }
    let taunt = w.g.d.t::<SpellType>("SPELL_TAUNT");
    for seed in 0..4 {
        let mut f = w.fork(seed);
        f.g.unit_cast(caster, taunt);
        assert!(!f.alive(caster), "seed {seed}: the caster fell");
        assert_eq!(f.g.battle_reports.len(), 1, "seed {seed}: one engagement, then the spell ends");
        assert_eq!(f.g.battle_reports[0].sides[0].committed, 1);
    }
}

/// Every adjacent enemy that fails its roll attacks, also when those before it died of it.
#[test]
fn taunt_draws_every_unit_of_a_stack() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let caster = w.unit(p0, "UNIT_HARLEQUIN", from);
    w.g.units[caster].stat_pct[StatType::Defense.idx()] = 100_000;
    w.g.unit_change_extra_combat_percent(caster, 900);
    let taunted = w.units(p1, "UNIT_AXEMAN", to, 3);
    for &u in &taunted {
        w.g.units[u].resist = -1000;
        w.g.units[u].damage = 97;
        w.g.unit_change_extra_withdrawal(u, -1000);
    }
    let taunt = w.g.d.t::<SpellType>("SPELL_TAUNT");
    // (Each has the least chance to resist, a few percent: not in every seed do all three attack.)
    let mut all = 0;
    for seed in 0..8 {
        let mut f = w.fork(seed);
        f.g.unit_cast(caster, taunt);
        let fell = taunted.iter().filter(|&&u| !f.alive(u)).count();
        assert!(f.g.battle_reports.len() <= 3 && f.g.battle_reports.iter().all(|r| r.sides[0].committed == 1), "seed {seed}: one engagement each");
        all += (f.g.battle_reports.len() == 3 && fell == 3) as i32;
    }
    assert!(all > 0, "a unit after one that died never attacked");
}

/// Records the AI's pre-attack casting hook.
struct AttackSpells(AtomicUsize);

impl Controller for AttackSpells {
    fn hook(&self, _g: &mut Game, h: AiHook) {
        if matches!(h, AiHook::GroupAttackSpells(_)) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// `group_attack_force` with a formation runs today's AI preamble before the engagement: the
/// pre-attack casting hook, and the war declaration on the third party whose land the enemy
/// stands in (an AI with a war plan against it; the enemy is at war with it too, so the
/// declaration does not push it off the plot).
#[test]
fn a_forced_ai_attack_runs_the_preamble() {
    let mut w = world_of(true, "WORLDSIZE_TINY", 3);
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let p2 = PlayerId(2);
    let (t0, t1, t2) = (w.g.players[p0].team, w.g.players[p1].team, w.g.players[p2].team);
    w.g.team_meet(t0, t2, false);
    w.g.team_meet(t1, t2, false);
    w.g.team_declare_war(t1, t2, false, None);
    w.g.plot_set_owner(to, Some(p2), true, true);
    w.g.teams[t0].ai_war_plan[t2] = Some(WarPlanType::WARPLAN_LIMITED);
    assert!(!w.g.teams[t0].at_war[t2] && w.g.team_can_declare_war(t0, t2));
    let d = w.unit(p1, "UNIT_WARRIOR", to);
    w.g.units[d].damage = 50;
    let a = w.unit(p0, "UNIT_AXEMAN", from);
    let more = w.units(p0, "UNIT_AXEMAN", from, 2);
    w.army(p0, &[a, more[0], more[1]]);
    let hook = Arc::new(AttackSpells(AtomicUsize::new(0)));
    w.g.controllers[p0] = hook.clone();
    let grp = w.g.units[a].group.unwrap();
    let (x, y) = w.g.map.xy(to);
    let r = w.g.group_attack_force(grp, x, y, MOVE_DIRECT_ATTACK, None);
    assert_eq!(hook.0.load(Ordering::SeqCst), 1, "the pre-attack casting hook ran once");
    assert!(w.g.teams[t0].at_war[t2], "the AI declared war on the plot's owner");
    assert_eq!(r, Ok((true, false)));
    assert_eq!(w.g.battle_reports.len(), 1);
    assert_eq!(w.g.battle_reports[0].sides[0].committed, 3, "the squad of the three axemen");
}

/// A Fireball's kill counts as an engagement's kill does in telemetry (`kill_by`).
#[test]
fn a_missile_kill_counts_in_telemetry() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let v = w.unit(p1, "UNIT_WARRIOR", to);
    w.g.units[v].damage = 99;
    let fireball = w.unit(p0, "UNIT_FIREBALL", from);
    let mut f = w.fork(1);
    f.g.telemetry = ffh_core::telemetry::Telemetry::new(None);
    let (attacked, _) = f.attack(fireball);
    assert!(attacked && !f.alive(v), "the fireball killed the warrior");
    let json = f.g.telemetry_json().expect("telemetry on");
    assert!(json.contains("\"kill_by\":{\"UNIT_FIREBALL\":[1,"), "{json}");
    assert!(json.contains("\"engage_missile\":{\"kill\":[1,"), "{json}");
}

/// Each action's hit on its target in `log`, by unit: (actor, target, round, kind, expected,
/// the pair's A and Dv). Misses left out.
fn target_hits(log: &BattleLog) -> Vec<(UnitId, UnitId, u8, ActionKind, i32, (i32, i32))> {
    let unit = |i: FighterIdx| log.fighters[i as usize].unit;
    let pair = |h: FighterIdx, t: FighterIdx| log.pairs.iter().find(|p| p.h == h && p.t == t).map_or((0, 0), |p| (p.a_x100, p.dv_x100));
    log.events
        .iter()
        .filter_map(|e| match e {
            LogEvent::Action(a) => {
                let hit = a.hits.first().filter(|h| !h.miss && !h.splash && h.expected > 0)?;
                Some((unit(a.actor), unit(hit.target), a.round, a.kind, hit.expected, pair(a.actor, hit.target)))
            }
            _ => None,
        })
        .collect()
}

/// The ground's rules in a fought battle (docs/ENGAGEMENTS.md, "The ground"): the log lists the
/// rules of its ground (a forest's stab, ranged and large lines and no flanking; hills' uphill
/// charge and the attacker's cut; open ground's large line and charge; a marsh's large line),
/// and a large unit's hits in a forest are 75/120 of its hits on open ground, the same pair, the
/// same round. Every battle.
#[test]
fn the_battle_log_lists_the_grounds_rules_and_a_large_unit_deals_them() {
    let params = ffh_core::engagement::formation::params_from_defines(&ffh_data::global().defines);
    let w0 = world();
    let d = w0.g.d;
    let forest = d.t::<FeatureType>("FEATURE_FOREST");
    let marsh = d.t::<TerrainType>("TERRAIN_MARSH");
    let charge = 100 + params.charge_bonus;
    // (ground, rules it lists, rules it does not)
    let grounds: [(&str, Vec<GroundRule>, Vec<GroundRule>); 4] = [
        ("open", vec![GroundRule::LargeDealt { pct: params.open_large_pct }, GroundRule::Charge { pct: charge }], vec![GroundRule::NoFlanking]),
        (
            "forest",
            vec![
                GroundRule::ForestRanged { pct: params.forest_ranged_pct },
                GroundRule::ForestStab { pct: params.forest_stab_pct },
                GroundRule::LargeDealt { pct: params.rough_large_pct },
                GroundRule::NoFlanking,
            ],
            vec![GroundRule::Charge { pct: charge }],
        ),
        (
            "hills",
            vec![GroundRule::HillsAttacker { pct: params.hills_attacker_pct }, GroundRule::HillsDefenderRanged { pct: params.hills_defender_ranged_pct }, GroundRule::Uphill { pct: charge }],
            vec![GroundRule::Charge { pct: charge }, GroundRule::NoFlanking],
        ),
        ("marsh", vec![GroundRule::LargeDealt { pct: params.rough_large_pct }, GroundRule::NoFlanking], vec![GroundRule::Charge { pct: charge }]),
    ];
    assert_eq!((params.forest_stab_pct, params.rough_large_pct, params.open_large_pct), (150, 75, 120));
    let mut logs: Vec<Vec<Box<BattleLog>>> = Vec::new();
    for (name, has, not) in &grounds {
        let mut w = world();
        let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
        match *name {
            "forest" => w.g.map.plots[to].feature_type = Some(forest),
            "hills" => w.g.map.plots[to].plot_type = PlotType::PLOT_HILLS,
            "marsh" => w.g.map.plots[to].terrain_type = Some(marsh),
            _ => {}
        }
        w.g.players[p1].human = true;
        let defs = w.units(p1, "UNIT_WARRIOR", to, 2);
        for &u in &defs {
            w.g.units[u].stat_pct[StatType::Defense.idx()] = 400;
        }
        w.army(p1, &defs);
        let giant = w.unit(p0, "UNIT_HILL_GIANT", from);
        assert!(w.g.unit_engage_large(giant));
        let mut seen = Vec::new();
        for seed in 0..3 {
            let mut f = w.fork(seed);
            let (_, reports) = f.attack(giant);
            let log = reports[0].log.clone().expect("a human's battle is logged");
            assert_eq!(log.rules, log.ground.rules(&params), "{name}");
            for r in has {
                assert!(log.rules.contains(r), "{name}: {r:?} in {:?}", log.rules);
            }
            for r in not {
                assert!(!log.rules.contains(r), "{name}: {r:?} not in {:?}", log.rules);
            }
            check_reach(&log);
            seen.push(log);
        }
        logs.push(seen);
    }
    // The giant's hits, forest against open ground: the same pair (A and Dv), the same round.
    let mut compared = 0;
    for (open, wood) in logs[0].iter().zip(&logs[1]) {
        let open_hits = target_hits(open);
        for (actor, target, round, kind, e, pair) in target_hits(wood) {
            if wood.fighters.iter().find(|f| f.unit == actor).is_some_and(|f| f.side == Side::Attacker) {
                let Some(o) = open_hits.iter().find(|h| (h.0, h.1, h.2, h.3, h.5) == (actor, target, round, kind, pair)) else { continue };
                assert!((e as i64 * 120 - o.4 as i64 * 75).abs() <= 120, "{kind:?} round {round}: forest {e}, open {}", o.4);
                compared += 1;
            }
        }
    }
    assert!(compared > 0, "no hit of the giant to compare");
}

/// Across a river (docs/ENGAGEMENTS.md, "The ground"): the log lists Wading, and the attacker's
/// units that do not cross rivers freely act at `ENGAGEMENT_WADING_SPEED_PENALTY` (6) less speed
/// for the battle (never below 0), while a unit with `bRiver` (the Lizardman) and the defender's
/// keep theirs; no hit's expected damage changes. Every battle.
#[test]
fn wading_slows_the_units_that_do_not_cross_rivers() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let params = ffh_core::engagement::formation::params_from_defines(&w.g.d.defines);
    w.g.players[p1].human = true;
    let defs = w.units(p1, "UNIT_AXEMAN", to, 3);
    for &u in &defs {
        w.g.units[u].stat_pct[StatType::Defense.idx()] = 400;
    }
    w.army(p1, &defs);
    // One army of the Axemen and the Lizardmen (recon units: army units since 2026-11-29), one squad.
    let axemen = w.units(p0, "UNIT_AXEMAN", from, 2);
    let lizards = w.units(p0, "UNIT_LIZARDMAN", from, 2);
    assert_eq!(w.army(p0, &[axemen.clone(), lizards.clone()].concat()).len(), 1);
    assert!(w.g.unit_is_river(lizards[0]) && !w.g.unit_is_river(axemen[0]));
    assert!(lizards.iter().all(|&u| w.g.units[u].squad == w.g.units[axemen[0]].squad), "one squad");
    let mut wet = w.fork(0);
    wet.g.map.plots[from].river_crossing[DirectionType::DIRECTION_EAST.idx()] = true;
    assert_eq!(params.wading_speed, 6);
    let wading = GroundRule::Wading { speed: params.wading_speed };
    let (mut slowed, mut kept, mut compared) = (0, 0, 0);
    for seed in 0..4 {
        let (mut a, mut b) = (w.fork(seed), wet.fork(seed));
        let (_, dry) = a.attack(axemen[0]);
        let (_, waded) = b.attack(axemen[0]);
        let (dry, waded) = (dry[0].log.clone().expect("logged"), waded[0].log.clone().expect("logged"));
        assert!(waded.ground.crossing && waded.rules.contains(&wading), "{:?}", waded.rules);
        assert!(!dry.ground.crossing && !dry.rules.contains(&wading));
        for f in waded.fighters.iter() {
            let Some(o) = dry.fighters.iter().find(|o| o.unit == f.unit) else { continue };
            let u = f.unit;
            if axemen.contains(&u) {
                assert_eq!(f.speed, (o.speed - 6).max(0), "seed {seed}: an axeman wades");
                slowed += 1;
            } else {
                assert_eq!(f.speed, o.speed, "seed {seed}: {u:?} keeps its speed");
                kept += 1;
            }
        }
        let dry_hits = target_hits(&dry);
        for (actor, target, round, kind, e, pair) in target_hits(&waded) {
            let Some(o) = dry_hits.iter().find(|h| (h.0, h.1, h.2, h.3, h.5) == (actor, target, round, kind, pair)) else { continue };
            assert_eq!(e, o.4, "seed {seed}: {actor:?} round {round}: no damage rule");
            compared += 1;
        }
    }
    assert!(slowed > 0 && kept > 0 && compared > 0, "{slowed} slowed, {kept} kept, {compared} hits compared");
}

/// Who lost (docs/ENGAGEMENTS.md, "The result"): the first rule that tells the sides apart, (1)
/// all of a side's units that fought fell, (2) more of them fell, (3) more HP lost; none: no loser.
#[test]
fn the_verdict_is_all_fallen_then_more_fallen_then_more_hp() {
    use ffh_core::engagement::{engage_verdict, SideTally};
    let t = |fought, fell, hp_lost| SideTally { fought, fell, hp_lost };
    // (1) beats (2) and (3): the defenders' two fell, the attackers lost three of five and more HP.
    assert_eq!(engage_verdict([t(5, 3, 90_000), t(2, 2, 2_000)]), (Some(Side::Defender), DecidedBy::Wiped));
    assert_eq!(engage_verdict([t(2, 2, 100), t(5, 0, 50_000)]), (Some(Side::Attacker), DecidedBy::Wiped));
    // Both all fell: (2) decides.
    assert_eq!(engage_verdict([t(3, 3, 30_000), t(1, 1, 9_000)]), (Some(Side::Attacker), DecidedBy::Deaths));
    // (2) beats (3): one fell against two, whatever the HP.
    assert_eq!(engage_verdict([t(5, 1, 40_000), t(5, 2, 10_000)]), (Some(Side::Defender), DecidedBy::Deaths));
    // (3): as many fell.
    assert_eq!(engage_verdict([t(5, 1, 40_000), t(5, 1, 10_000)]), (Some(Side::Attacker), DecidedBy::Damage));
    assert_eq!(engage_verdict([t(5, 0, 0), t(3, 0, 1)]), (Some(Side::Defender), DecidedBy::Damage));
    // Nothing tells them apart.
    assert_eq!(engage_verdict([t(4, 1, 700), t(4, 1, 700)]), (None, DecidedBy::Even));
    // A side with no unit that fought is not all fallen.
    assert_eq!(engage_verdict([t(3, 0, 5_000), t(0, 0, 1_000)]), (Some(Side::Attacker), DecidedBy::Damage));
    // A withdrawn unit did not fall: not all fallen.
    assert_eq!(engage_verdict([t(2, 1, 9_000), t(1, 0, 3_000)]), (Some(Side::Attacker), DecidedBy::Deaths));
}

/// Wiping out a wounded line wins, however little HP it had left: five axemen at +400% against five
/// warriors at 5% HP in a forest (one squad a side). Whenever every warrior fell and no axeman did, the
/// defenders lost by rule 1 and the launcher moved in. Every battle.
#[test]
fn wiping_out_a_wounded_line_wins() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    w.g.map.plots[to].feature_type = Some(w.g.d.t::<FeatureType>("FEATURE_FOREST"));
    let warriors = w.units(p1, "UNIT_WARRIOR", to, 5);
    for &d in &warriors {
        w.g.units[d].damage = 95;
    }
    w.army(p1, &warriors);
    let axemen = w.units(p0, "UNIT_AXEMAN", from, 5);
    for &a in &axemen {
        w.g.unit_change_extra_combat_percent(a, 400);
    }
    w.army(p0, &axemen);
    let mut wiped = 0;
    for seed in 0..6 {
        let mut f = w.fork(seed);
        let (_, reports) = f.attack(axemen[0]);
        let r = &reports[0];
        assert_eq!((r.outcome.loser, r.outcome.decided_by), ffh_core::engagement::engage_verdict(r.tally()), "seed {seed}");
        if r.sides[1].fallen == r.sides[1].committed && r.sides[0].fallen == 0 {
            wiped += 1;
            assert_eq!((r.outcome.loser, r.outcome.decided_by), (Some(Side::Defender), DecidedBy::Wiped), "seed {seed}: {:?}", r.outcome);
            assert!(r.outcome.plot_taken && f.g.unit_plot(axemen[0]) == to, "seed {seed}");
        }
    }
    assert!(wiped > 0, "the axemen never wiped the line out");
}

/// A carrier that kills passes its affliction to the enemies left on its victim's plot: each living
/// one rolls COMBAT_APPLY_CHANCE (50%); golems and Immune to Disease never catch it. Every battle:
/// who may catch it; some seed of eight: one does.
#[test]
fn afflictions_spread_to_the_victims_plot() {
    for (carrier_has, passes) in [("PROMOTION_PLAGUE_CARRIER", "PROMOTION_PLAGUED"), ("PROMOTION_DISEASED", "PROMOTION_DISEASED"), ("PROMOTION_VILE_TOUCH", "PROMOTION_WITHERED")] {
        let mut w = world();
        let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
        let passed = w.g.d.t::<PromotionType>(passes);
        let carrier = w.unit(p0, "UNIT_AXEMAN", from);
        w.promote(carrier, carrier_has);
        w.g.unit_change_extra_combat_percent(carrier, 400);
        w.g.units[carrier].stat_pct[StatType::Defense.idx()] = 1000;
        // One-unit armies: one of them fights, the others only stand there.
        let warriors = w.units(p1, "UNIT_WARRIOR", to, 6);
        let golem = w.unit(p1, "UNIT_WOOD_GOLEM", to);
        let immune = w.unit(p1, "UNIT_WARRIOR", to);
        for &v in warriors.iter().chain([&golem, &immune]) {
            w.g.units[v].damage = 90;
        }
        if carrier_has != "PROMOTION_VILE_TOUCH" {
            w.promote(immune, "PROMOTION_IMMUNE_DISEASE");
        }
        let mut infected = 0;
        for seed in 0..8 {
            let mut f = w.fork(seed);
            f.attack(carrier);
            // (A carrier that fell passes it to its killer instead: not this test.)
            if !f.alive(carrier) {
                continue;
            }
            infected += warriors.iter().filter(|&&v| f.g.units.contains(v) && f.g.units[v].has_promotion[passed]).count();
            assert!(!f.g.units.contains(golem) || !f.g.units[golem].has_promotion[passed], "seed {seed}: {passes} needs a living unit");
            if carrier_has != "PROMOTION_VILE_TOUCH" && f.g.units.contains(immune) {
                assert!(!f.g.units[immune].has_promotion[passed], "seed {seed}: immune to {passes}");
            }
        }
        assert!(infected > 0, "{carrier_has} never passed {passes} on");
    }
}

/// The duel (ships, a strike of one unit) spreads them the same way, and not to the fallen.
#[test]
fn a_duel_s_winner_spreads_its_affliction() {
    let mut w = world();
    let (p0, p1, from, to) = (w.p0, w.p1, w.from, w.to);
    let plagued = w.g.d.t::<PromotionType>("PROMOTION_PLAGUED");
    let carrier = w.unit(p0, "UNIT_AXEMAN", from);
    w.promote(carrier, "PROMOTION_PLAGUE_CARRIER");
    let fallen = w.unit(p1, "UNIT_WARRIOR", to);
    let warriors = w.units(p1, "UNIT_WARRIOR", to, 6);
    w.g.units[fallen].damage = w.g.unit_max_hit_points(fallen);
    let mut infected = 0;
    for seed in 0..8 {
        let mut f = w.fork(seed);
        f.g.unit_combat_won(carrier, fallen, true);
        infected += warriors.iter().filter(|&&v| f.g.units[v].has_promotion[plagued]).count();
        assert!(!f.g.units.contains(fallen) || !f.g.units[fallen].has_promotion[plagued], "seed {seed}: the fallen catches nothing");
    }
    assert!(infected > 0, "the winner never passed Plagued on");
}
