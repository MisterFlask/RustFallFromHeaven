//! The AI's battle estimator on the rules' own battle code (docs/CALIBRATION.md, "The battle
//! forecast"): a thin layer over [`Game::engage_forecast_if`] and [`Game::engage_forecast_waves`],
//! which play the real engagement (formations, morale, the opening, the resolver) many times on a
//! private RNG for a battle that need not be on the board yet, or for the battles a turn's
//! attacks fight one after another.
//!
//! - [`attack`]: one battle, our units attacking a plot from a plot next to it (the engagement
//!   one attack fights): the chance the plot falls, our line is wiped out or repulsed, and the
//!   losses on each side.
//! - [`attack_turn`], [`assault`]: the battles our units next to a plot (a city) fight in a
//!   turn, each plot's pool and then its reserve, until it falls.
//! - [`holds`]: the defensive question for one of our cities: each enemy stack we see that can
//!   reach it within [`HOLD_STRIKE_TURNS`] turns (and the union of one player's stacks), its
//!   attacks on the city as the garrison stands and with the units of ours that can get there
//!   first.
//!
//! What it reads is what the AI may read: an attack is forecast only on a plot whose units the
//! AI knows ([`crate::view::sees_units`], the fog rule of its attacks), against the defenders the
//! rules let the attack meet (never an invisible unit); a defense sees the enemy units the AI's
//! threat assessment sees ([`crate::view::known_threat`]).
//!
//! Pure and deterministic. The AI's attack decisions read it (switch `FORECAST`: the field rule
//! in `military.rs` through [`decide_turn`], the strike in `campaign.rs` through
//! [`decide_assault`], the attackers pressing on), and every estimate is
//! recorded beside `combat_sim`'s in the prediction ledger (`predict.rs`). The
//! [`Cache`] (one per player and turn, kept by the controller and lent to the [`crate::view::View`])
//! remembers the forecasts of the turn by their inputs and a fingerprint of the state they read.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use ffh_core::engagement::{Forecast, ForecastCopies, ForecastSight, ForecastTurn, Side, WarTest};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::reach::Flood;

/// Battles played per forecast of an attack (the rules' preview plays
/// `ENGAGEMENT_PREVIEW_RUNS`, 200; a 60-run estimate of a 50% chance is within 6.5 points 1 time
/// in 1.5, ample for a decision and a third of the cost).
pub const RUNS: i32 = 60;
/// Battles played per forecast of a defense ([`holds`]: several per city).
pub const HOLD_RUNS: i32 = 40;
/// Enemy stacks within this many plots of the city count (the radius of `local_threat`, `peril`).
pub const HOLD_RADIUS: i32 = 3;
/// A stack counts if it can stand next to the city within this many of its turns (0: it can
/// attack on its next turn).
pub const HOLD_STRIKE_TURNS: i32 = 2;
/// At most this many stacks, the soonest first.
pub const HOLD_MAX_STACKS: usize = 6;
/// Reinforcements: our units within this many plots of the city ...
pub const REINFORCE_RADIUS: i32 = 6;
/// ... the nearest this many of them, each counted if it reaches the city before the stack can
/// strike.
pub const REINFORCE_K: usize = 6;

/// An attack's forecast, in per mille (chances) and hundredths (units).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Est {
    /// The plot falls (no defender left on it: the city is taken, the stack cleared).
    pub p_take: i32,
    /// The defender's line is wiped out (the plot may still hold a reserve).
    pub p_wipe: i32,
    /// Our line is wiped out.
    pub p_repulsed: i32,
    /// Expected units fallen: ours, theirs (x100).
    pub own_lost_x100: i32,
    pub enemy_lost_x100: i32,
    /// Committed fighters: ours, theirs.
    pub n_att: i32,
    pub n_def: i32,
}

impl Est {
    pub fn of(f: &Forecast) -> Est {
        let n = |s: Side| f.per.iter().filter(|x| x.side == s).count() as i32;
        Est {
            p_take: f.falls_permille,
            p_wipe: f.wiped_permille,
            p_repulsed: f.repulsed_permille,
            own_lost_x100: f.lost_x100[0],
            enemy_lost_x100: f.lost_x100[1],
            n_att: n(Side::Attacker),
            n_def: n(Side::Defender),
        }
    }

    /// Does the trade favour the attacker, `own` units strong (a barbarian band against a
    /// guarded city, docs/BARBARIANS.md): the defenders are expected to lose at least as many
    /// units as the attacker, some, and the attacker less than half of its own.
    pub fn trade_favours(&self, own: i32) -> bool {
        self.enemy_lost_x100 > 0 && self.enemy_lost_x100 >= self.own_lost_x100 && self.own_lost_x100 * 2 < own * 100
    }
}

/// The forecasts of one player's turn (module comment), with the counts telemetry reports.
#[derive(Default)]
pub struct Cache {
    /// The game turn the entries belong to.
    turn: Cell<i32>,
    /// Inputs -> (fingerprint of the state read, the forecast or `None` when refused).
    map: RefCell<BTreeMap<Vec<u32>, (u64, Option<Forecast>)>>,
    /// Forecasts asked for, and played (not found in the cache).
    pub calls: Cell<i64>,
    pub played: Cell<i64>,
    /// The game turn the incoming-attack estimate was last recorded (`predict::incoming`: once
    /// per player-turn).
    pub incoming_turn: Cell<Option<i32>>,
    /// The game turn Layer 1's estimate was last recorded (`predict::oracle`: once per
    /// player-turn).
    pub oracle_turn: Cell<Option<i32>>,
}

impl Cache {
    /// This cache for game turn `turn`: emptied when it belonged to another turn.
    pub fn for_turn(self, turn: i32) -> Cache {
        if self.turn.get() != turn {
            self.map.borrow_mut().clear();
            self.turn.set(turn);
        }
        self
    }
}

/// FNV-1a, 64 bits.
fn fnv(h: &mut u64, v: i64) {
    for b in v.to_le_bytes() {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// What a forecast reads that changes within a turn: every unit involved (and every unit on the
/// target): where it is, its health, moves, attacks, experience, level, which promotions it has
/// (each promotion's id, in id order: a spell that swaps one promotion for another changes the
/// key) and fortification; the target's owner, feature and improvement, and its city's defence
/// damage. (A city's guards are units on the target.)
fn fingerprint(g: &Game, units: &[UnitId], target: PlotIdx) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv(&mut h, g.game_turn() as i64);
    let on_target = g.map.plots[target].units.iter().copied();
    for u in units.iter().copied().chain(on_target) {
        fnv(&mut h, u.0 as i64);
        let Some(x) = g.units.get(u) else {
            fnv(&mut h, -1);
            continue;
        };
        for v in [x.x, x.y, x.damage, x.moves, x.attacks_made, x.made_attack as i32, x.experience, x.level, x.fortify_turns, x.owner.0 as i32] {
            fnv(&mut h, v as i64);
        }
        for p in g.d.promotions.keys().filter(|&p| x.has_promotion[p]) {
            fnv(&mut h, p.idx() as i64);
        }
        // The end of the unit's promotions (no promotion id is negative).
        fnv(&mut h, -1);
    }
    let plot = &g.map.plots[target];
    fnv(&mut h, plot.owner.map_or(-1, |o| o.0 as i64));
    fnv(&mut h, plot.feature_type.map_or(-1, |f| f.idx() as i64));
    fnv(&mut h, plot.improvement_type.map_or(-1, |i| i.idx() as i64));
    fnv(&mut h, plot.plot_city.map_or(-1, |c| g.cities.get(c).map_or(-2, |c| c.defense_damage as i64)));
    h
}

/// Attacks on one plot: units and the plot next to it each group attacks from.
pub type Attacks = Vec<(Vec<UnitId>, PlotIdx)>;

/// The rules' forecast of `attackers` attacking `target` as if from `from` against what stands
/// there plus `extras`: one battle ([`Game::engage_forecast_if`]), no sight test (the callers
/// apply the AI's own), through `cache` when given. `None`: refused (no attacker could, nobody
/// to fight).
pub fn forecast(g: &Game, cache: Option<&Cache>, attackers: &[UnitId], from: PlotIdx, target: PlotIdx, extras: &[UnitId], runs: i32, when: ForecastTurn) -> Option<Forecast> {
    forecast_in(g, cache, Mode::One, &[(attackers.to_vec(), from)], target, extras, runs, when, WarTest::AtWar)
}

/// The rules' forecast of the battles `attacks` fight on `target` one after another in a turn
/// (each group's pool, then its reserve: [`Game::engage_forecast_waves`]), against what stands
/// there plus `extras`; as [`forecast`] otherwise.
pub fn forecast_turn(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extras: &[UnitId], runs: i32, when: ForecastTurn) -> Option<Forecast> {
    forecast_in(g, cache, Mode::Waves, attacks, target, extras, runs, when, WarTest::AtWar)
}

/// [`forecast_turn`] under `war` ([`WarTest::DeclareWar`]: the battles once that war is declared,
/// for an attack weighed before the declaration: `invasion.rs`).
pub fn forecast_turn_war(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extras: &[UnitId], runs: i32, when: ForecastTurn, war: WarTest) -> Option<Forecast> {
    forecast_in(g, cache, Mode::Waves, attacks, target, extras, runs, when, war)
}

/// The rules' forecast of the turn's assault `attacks` make on `target`, the attackers pressing
/// on as the rules allow (a unit that fought a city may fight it again, up to
/// `ENGAGEMENT_ASSAULT_BATTLES` battles a turn: [`Game::engage_forecast_assault`]); as
/// [`forecast_turn`] otherwise (on a plot without a city each unit fights once there too).
pub fn forecast_assault(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extras: &[UnitId], runs: i32, when: ForecastTurn) -> Option<Forecast> {
    forecast_in(g, cache, Mode::Assault, attacks, target, extras, runs, when, WarTest::AtWar)
}

/// Which of the rules' forecasts [`forecast_in`] plays.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Mode {
    /// One battle ([`Game::engage_forecast_if`]).
    One,
    /// The turn's battles, every unit once ([`Game::engage_forecast_waves_war`]).
    Waves,
    /// The turn's assault, the attackers pressing on ([`Game::engage_forecast_assault_war`]).
    Assault,
}

#[allow(clippy::too_many_arguments)]
fn forecast_in(g: &Game, cache: Option<&Cache>, mode: Mode, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extras: &[UnitId], runs: i32, when: ForecastTurn, war: WarTest) -> Option<Forecast> {
    forecast_staged(g, cache, None, mode, attacks, target, extras, &[runs], when, war, &|_| false).pop().flatten()
}

/// The forecasts of `attacks` with `stages[0]` runs, then, while `go_on` says so of the last one,
/// with `stages[1]` runs, and so on: each the forecast [`forecast_in`] gives with its runs, through
/// `cache` under its own key. The waves and the assault play the stages they do not find in the
/// cache in one call of the rules ([`Game::engage_forecast_waves_staged`],
/// [`Game::engage_forecast_assault_staged`]: the battle plans, most of the cost, made once, and the
/// runs of a stage not played again by the next); one battle plays each stage on its own. `None`
/// for a refused stage, the last.
/// `copies`: the copies of the game the waves' plans share with the other forecasts of a pass
/// ([`ForecastCopies`]; the same forecasts).
#[allow(clippy::too_many_arguments)]
fn forecast_staged(g: &Game, cache: Option<&Cache>, copies: Option<&ForecastCopies>, mode: Mode, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, extras: &[UnitId], stages: &[i32], when: ForecastTurn, war: WarTest, go_on: &dyn Fn(&Forecast) -> bool) -> Vec<Option<Forecast>> {
    // Canonical inputs: the same units in any order are the same battle.
    let mut seen: Vec<UnitId> = Vec::new();
    let mut att: Vec<(Vec<UnitId>, PlotIdx)> = Vec::new();
    for (units, from) in attacks {
        let mut u: Vec<UnitId> = units.iter().copied().filter(|x| !seen.contains(x)).collect();
        u.sort();
        u.dedup();
        seen.extend(&u);
        if !u.is_empty() {
            att.push((u, *from));
        }
    }
    if att.is_empty() {
        return vec![None];
    }
    let mut ext: Vec<UnitId> = extras.iter().copied().filter(|u| !seen.contains(u)).collect();
    ext.sort();
    ext.dedup();
    // The stages `from` on (one call of the rules for the waves and the assault), each `None` when
    // refused.
    let play = |from: &[i32]| -> Vec<Option<Forecast>> {
        let one = |runs: i32| g.engage_forecast_if(&att[0].0, att[0].1, target, &ext, runs, ForecastSight::Defender, when).ok();
        let staged = match mode {
            Mode::One => None,
            Mode::Waves => Some(g.engage_forecast_waves_staged(&att, target, &ext, from, ForecastSight::Defender, when, war, copies, go_on)),
            Mode::Assault => Some(g.engage_forecast_assault_staged(&att, target, &ext, from, ForecastSight::Defender, when, war, go_on)),
        };
        if let Some(staged) = staged {
            return staged.map_or_else(|_| vec![None], |v| v.into_iter().map(Some).collect());
        }
        let mut out = Vec::new();
        for &runs in from {
            let f = one(runs);
            let more = f.as_ref().is_some_and(go_on);
            out.push(f);
            if !more {
                break;
            }
        }
        out
    };
    let Some(cache) = cache else { return play(stages) };
    // The mode (one battle 0, waves 1, assault 4), + 2 on the attacker's next turn.
    let mode_key = match mode {
        Mode::One => 0,
        Mode::Waves => 1,
        Mode::Assault => 4,
    };
    let key_of = |runs: i32| -> Vec<u32> {
        let mut key: Vec<u32> = Vec::with_capacity(seen.len() + ext.len() + 2 * att.len() + 4);
        key.extend([mode_key + 2 * (when == ForecastTurn::Next) as u32, target.0, runs as u32]);
        if let WarTest::DeclareWar(t) = war {
            key.extend([u32::MAX - 2, t.0 as u32]);
        }
        for (u, from) in &att {
            key.push(from.0);
            key.extend(u.iter().map(|x| x.0));
            key.push(u32::MAX);
        }
        key.push(u32::MAX - 1);
        key.extend(ext.iter().map(|u| u.0));
        key
    };
    let involved: Vec<UnitId> = seen.iter().chain(&ext).copied().collect();
    let fp = fingerprint(g, &involved, target);
    let mut out: Vec<Option<Forecast>> = Vec::new();
    let mut i = 0;
    while i < stages.len() {
        cache.calls.set(cache.calls.get() + 1);
        let cached = cache.map.borrow().get(&key_of(stages[i])).filter(|(f, _)| *f == fp).map(|(_, f)| f.clone());
        let got = match cached {
            Some(f) => vec![f],
            None => {
                let got = play(&stages[i..]);
                for (k, f) in got.iter().enumerate() {
                    if k > 0 {
                        cache.calls.set(cache.calls.get() + 1);
                    }
                    cache.played.set(cache.played.get() + 1);
                    cache.map.borrow_mut().insert(key_of(stages[i + k]), (fp, f.clone()));
                }
                got
            }
        };
        i += got.len();
        let more = got.last().is_some_and(|f| f.as_ref().is_some_and(go_on));
        out.extend(got);
        if !more {
            break;
        }
    }
    out
}

/// Our `units` next to `target` grouped by the plot they stand on, the plot with the most first
/// (then the lower plot index): the battles a strike from there fights, in that order.
pub fn by_plot(g: &Game, units: &[UnitId], target: PlotIdx) -> Attacks {
    let (tx, ty) = g.map.xy(target);
    let mut at: BTreeMap<PlotIdx, Vec<UnitId>> = BTreeMap::new();
    for &u in units {
        let Some(q) = g.unit_plot_opt(u) else { continue };
        let (x, y) = g.map.xy(q);
        if g.step_distance(x, y, tx, ty) == 1 {
            at.entry(q).or_default().push(u);
        }
    }
    let mut out: Attacks = at.into_iter().map(|(q, u)| (u, q)).collect();
    out.sort_by_key(|(u, q)| (std::cmp::Reverse(u.len()), *q));
    out
}

/// Our units attacking `target` this turn in the battles `attacks` fight one after another
/// ([`forecast_turn`]): [`Est`] (`p_take`: the plot falls by the last of them). `None` as
/// [`attack`].
pub fn attack_turn(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx) -> Option<Est> {
    let &u = attacks.iter().flat_map(|a| a.0.iter()).next()?;
    let team = g.players[g.units[u].owner].team;
    if !crate::view::sees_units(g, team, target) {
        return None;
    }
    forecast_turn(g, cache, attacks, target, &[], RUNS, ForecastTurn::Now).map(|f| Est::of(&f))
}

/// Our `units` attacking plot `target` from `from` (next to it): [`Est`]. `None` when the AI does
/// not know the units there ([`crate::view::sees_units`]) or the rules refuse the battle.
pub fn attack(g: &Game, cache: Option<&Cache>, units: &[UnitId], from: PlotIdx, target: PlotIdx) -> Option<Est> {
    attack_full(g, cache, units, from, target).map(|f| Est::of(&f))
}

/// [`attack`] with the whole forecast (each fighter's chance to fall).
pub fn attack_full(g: &Game, cache: Option<&Cache>, units: &[UnitId], from: PlotIdx, target: PlotIdx) -> Option<Forecast> {
    let &u = units.first()?;
    let team = g.players[g.units[u].owner].team;
    if !crate::view::sees_units(g, team, target) {
        return None;
    }
    forecast(g, cache, units, from, target, &[], RUNS, ForecastTurn::Now)
}

/// Our units assaulting `city` this turn ([`attack_turn`] on its plot; `p_take`: the city
/// taken), each group of `attacks` from its plot next to it.
pub fn assault(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], city: CityId) -> Option<Est> {
    attack_turn(g, cache, attacks, g.city_plot(city))
}

/// Our units assaulting `city` this turn, pressing on as the rules allow ([`forecast_assault`],
/// [`RUNS`]; `p_take`: the city taken), each group of `attacks` from its plot next to it. `None`
/// as [`attack_turn`]. Recorded in the prediction ledger beside [`assault`] (`strike3`,
/// `assault3`: `predict::city2`); the strike decides on it ([`decide_assault`]).
pub fn assault_pressing(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], city: CityId) -> Option<Est> {
    let &u = attacks.iter().flat_map(|a| a.0.iter()).next()?;
    let team = g.players[g.units[u].owner].team;
    let tp = g.city_plot(city);
    if !crate::view::sees_units(g, team, tp) {
        return None;
    }
    forecast_assault(g, cache, attacks, tp, &[], RUNS, ForecastTurn::Now).map(|f| Est::of(&f))
}

/// The battles player `p`'s units next to `target` fight from the plots `units` stand on: every
/// unit of `p` there that can attack it now (an order from a plot commits them all: the
/// formation, then the reserve), the plot with the most first ([`by_plot`]'s order).
pub fn ring(g: &Game, p: PlayerId, units: &[UnitId], target: PlotIdx) -> Attacks {
    let mut out: Attacks = by_plot(g, units, target).into_iter().filter_map(|(_, q)| Some((g.engage_attackers(p, q, target, WarTest::AtWar), q)).filter(|a| !a.0.is_empty())).collect();
    out.sort_by_key(|(u, q)| (std::cmp::Reverse(u.len()), *q));
    out
}

/// Unit `u`'s attack with the pool `units` on `target` from `from` (one battle, [`RUNS`]) as the
/// prediction ledger scores it ([`Game::engage_forecast_if_verdicts`]), in per mille: the chance
/// it wins (its side takes or clears the plot and it stands) and loses (it falls or its side is
/// repulsed); `committed`: `u` fights the battle (else the side's chances, the battle `u` sits
/// out). `None` as [`attack`].
pub fn attack_verdict(g: &Game, units: &[UnitId], u: UnitId, from: PlotIdx, target: PlotIdx) -> Option<(i32, i32, bool)> {
    let team = g.players[g.units[u].owner].team;
    if !crate::view::sees_units(g, team, target) {
        return None;
    }
    let v = g.engage_forecast_if_verdicts(units, from, target, &[], RUNS, ForecastSight::Defender, ForecastTurn::Now).ok()?;
    Some(match v.per.iter().find(|x| x.0 == u) {
        Some(&(_, won, lost)) => (won, lost, true),
        None => (v.won_permille, v.repulsed_permille, false),
    })
}

/// Battles played in a decision's first look ([`decide_turn`], [`decide_assault`]): a third of
/// [`RUNS`]. The forecast's seed does not depend on the runs, so these are the first runs of the
/// full one (an assault plays both looks in one call of the rules, its battle plans made once).
pub const FAST_RUNS: i32 = 20;
/// A first look whose `p_take` is this close to one of the decision's bars (per mille; about two
/// standard errors of a 20-run estimate of a 50% chance) is played again with [`RUNS`].
pub const RECHECK_MARGIN: i32 = 200;

/// The forecast an attack decision reads (switch `FORECAST`): the battles `attacks` fight on
/// `target` this turn ([`attack_turn`]'s, with the whole forecast), played with [`FAST_RUNS`]
/// first and again with [`RUNS`] when the chance the plot falls is within [`RECHECK_MARGIN`] of
/// one of `bars` (per mille). `None` as [`attack_turn`]. With telemetry on, `checked` gets the
/// full forecast's `p_take` too (to count the first looks the full one would have overturned).
pub fn decide_turn(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, bars: &[i32], checked: Option<&Cell<i32>>) -> Option<Forecast> {
    decide_in(g, cache, Mode::Waves, attacks, target, bars, checked)
}

/// [`decide_turn`] on the assault that presses on ([`forecast_assault`]: a unit that fought the
/// city may fight it again this turn): the forecast the strike reads to start and to go on
/// (`campaign.rs`), the `strike3` estimate of the prediction ledger.
pub fn decide_assault(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, bars: &[i32], checked: Option<&Cell<i32>>) -> Option<Forecast> {
    decide_in(g, cache, Mode::Assault, attacks, target, bars, checked)
}

fn decide_in(g: &Game, cache: Option<&Cache>, mode: Mode, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx, bars: &[i32], checked: Option<&Cell<i32>>) -> Option<Forecast> {
    let &u = attacks.iter().flat_map(|a| a.0.iter()).next()?;
    let team = g.players[g.units[u].owner].team;
    if !crate::view::sees_units(g, team, target) {
        return None;
    }
    let near = |f: &Forecast| bars.iter().any(|&b| (f.falls_permille - b).abs() < RECHECK_MARGIN);
    // (One call of the rules for both looks of the waves or an assault: the plans made once.)
    let mut looks = forecast_staged(g, cache, None, mode, attacks, target, &[], &[FAST_RUNS, RUNS], ForecastTurn::Now, WarTest::AtWar, &|f| near(f) || checked.is_some()).into_iter();
    let fast = looks.next().flatten()?;
    if near(&fast) || checked.is_some() {
        let full = looks.next().flatten();
        if let (Some(c), Some(f)) = (checked, full.as_ref()) {
            c.set(f.falls_permille);
        }
        if near(&fast) {
            return full;
        }
    }
    Some(fast)
}

/// The defensive forecast of one of our cities ([`holds`]). Chances in per mille.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hold {
    /// An enemy stack can strike within [`HOLD_STRIKE_TURNS`].
    pub threat: bool,
    /// The city falls: the worst of the single stacks and the union, as the garrison stands ...
    pub p_fall_now: i32,
    /// ... and with the reinforcements that arrive in time.
    pub p_fall_reinforced: i32,
    /// The parts: the worst single stack, the union of one player's stacks (each, now and
    /// reinforced).
    pub single_now: i32,
    pub union_now: i32,
    pub single_reinforced: i32,
    pub union_reinforced: i32,
    /// The same worst of single stacks and unions, the bands' stacks alone (barbarian owners) and
    /// the civilizations' alone (0 without one): Layer 1 reads the bands' battle
    /// (`oracle::city_threat`).
    pub band_now: i32,
    pub band_reinforced: i32,
    pub civ_now: i32,
    pub civ_reinforced: i32,
    /// Our units that would have to come (those that arrive before the soonest stack strikes).
    pub reinforcements: Vec<UnitId>,
    /// Turns until the soonest stack can attack (0: on its next turn).
    pub turns: i32,
    /// Stacks counted and their units.
    pub stacks: i32,
    pub enemy_units: i32,
    /// Forecasts made for this answer.
    pub forecasts: i32,
    /// The players whose stacks count, in order.
    pub owners: Vec<PlayerId>,
}

/// An enemy stack near the city: its units, owner, where it attacks from and when.
struct Stack {
    units: Vec<UnitId>,
    owner: PlayerId,
    from: PlotIdx,
    turns: i32,
}

/// Can enemy unit `u` take part in an attack on our city (as `p` sees it)? A unit we see, of a
/// team at war with us, a land unit able to attack, not an animal (animals do not enter owned
/// land), not a garrison staying in its own city nor a seal's guard on its site
/// (`Game::doom_unit_guards`), and not one whose team is only in a raid war with ours: it may not
/// attack, besiege or enter our cities (docs/RAIDS.md, 13.6).
pub(crate) fn raider(g: &Game, p: PlayerId, u: UnitId) -> bool {
    let team = g.players[p].team;
    let unit = &g.units[u];
    let their = g.players[unit.owner].team;
    if their == team || !g.at_war(team, their) || g.team_in_raid_war(team, their) || !crate::view::known_threat(g, p, u) {
        return false;
    }
    let info = &g.d.units[unit.unit_type];
    if info.animal || g.unit_get_domain_type(u) != DomainType::DOMAIN_LAND || !g.unit_can_attack(u) || g.doom_unit_guards(u) {
        return false;
    }
    let at = g.unit_plot(u);
    !(g.map.plots[at].plot_city.is_some() && unit.ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE))
}

/// The stacks that threaten the city on `cp` (module comment): enemy units within `radius` plots
/// ([`HOLD_RADIUS`] unless a [`HoldAsk`] widens it) grouped by plot and owner, each with the first
/// plot next to the city its slowest unit reaches within `strike_turns` turns (the reach flood, as
/// that unit moves, with full moves on its turn) and the turns it takes; the soonest
/// [`HOLD_MAX_STACKS`].
fn stacks_near(g: &Game, flood: &mut Flood, p: PlayerId, cp: PlotIdx, bands_only: bool, radius: i32, strike_turns: i32) -> Vec<Stack> {
    let (cx, cy) = g.map.xy(cp);
    let mut groups: BTreeMap<(PlotIdx, PlayerId), Vec<UnitId>> = BTreeMap::new();
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            let Some(q) = g.plot_xy(cx, cy, dx, dy) else { continue };
            if q == cp {
                continue;
            }
            for &u in &g.map.plots[q].units {
                if raider(g, p, u) && (!bands_only || g.player_is_barbarian(g.units[u].owner)) {
                    groups.entry((q, g.units[u].owner)).or_default().push(u);
                }
            }
        }
    }
    let next_to = |q: PlotIdx| {
        let (x, y) = g.map.xy(q);
        g.step_distance(x, y, cx, cy) == 1 && !g.plot_is_water(q) && g.map.plots[q].plot_city.is_none()
    };
    let mut out: Vec<Stack> = Vec::new();
    for ((q, owner), mut units) in groups {
        units.sort();
        let (from, turns) = if next_to(q) {
            (q, 0)
        } else {
            let Some(&slow) = units.iter().min_by_key(|&&u| (g.unit_max_moves(u), u)) else { continue };
            let moves = g.unit_max_moves(slow).max(1);
            let Some(r) = flood.run_moves(g, slow, moves, 0, strike_turns, false).into_iter().find(|r| next_to(r.plot)) else { continue };
            (r.plot, r.turns)
        };
        out.push(Stack { units, owner, from, turns });
    }
    out.sort_by_key(|s| (s.turns, s.from, s.owner));
    out.truncate(HOLD_MAX_STACKS);
    out
}

/// The turns until the soonest enemy stack within `radius` plots of our city `city` can stand next
/// to it, within `strike_turns` turns (`None`: none): the reach of a [`HoldAsk`] with that radius
/// and those turns, without its forecasts (the soonest stack's eta its [`Hold::turns`] reads).
pub fn soonest_stack(g: &Game, flood: &mut Flood, city: CityId, radius: i32, strike_turns: i32) -> Option<i32> {
    let p = g.cities[city].owner;
    stacks_near(g, flood, p, g.city_plot(city), false, radius, strike_turns).first().map(|s| s.turns)
}

/// The city of ours `city` against the enemy stacks near it (module comment, [`Hold`]); one with
/// nobody in it to defend it falls ([`HoldAsk::empty_falls`]) unless reinforcements come in time.
pub fn holds(g: &Game, cache: Option<&Cache>, flood: &mut Flood, city: CityId) -> Hold {
    holds_in(g, cache, None, flood, city, HoldAsk { empty_falls: true, ..HoldAsk::default() })
}

/// What a defensive forecast ([`holds_ask`]) plays.
#[derive(Clone, Copy, Default)]
pub struct HoldAsk<'a> {
    /// Each attack pressing on ([`holds_pressing`]).
    pub pressing: bool,
    /// The bands' stacks alone ([`holds_bands`]).
    pub bands_only: bool,
    /// The garrison as it stands only: no reinforcement searched or forecast (the answer's
    /// `*_reinforced` read as it stands, `reinforcements` empty).
    pub now_only: bool,
    /// Stop once this says the worst falls so far (bands, civilizations; as it stands) are enough
    /// for the caller (a bar already reached): the answer is then a lower bound. The unions are
    /// forecast first (one player's stacks together, mostly the worst).
    pub enough: Option<&'a dyn Fn(i32, i32) -> bool>,
    /// The runs of each forecast (0: [`HOLD_RUNS`]).
    pub runs: i32,
    /// The stacks within this many plots count (0: [`HOLD_RADIUS`]) ...
    pub radius: i32,
    /// ... that can stand next to the city within this many of their turns (0:
    /// [`HOLD_STRIKE_TURNS`]): the fortification read sees the stacks in sight
    /// (`oracle::on_arrival`).
    pub strike_turns: i32,
    /// The reinforcements to forecast, each of our units with the turns it takes to stand in the
    /// city (0: this turn), instead of the nearest ones found within [`REINFORCE_RADIUS`]: Layer
    /// 1's `lost_with` (`oracle::lost_with`, the military allocator's price of a defence).
    pub with: Option<&'a [(UnitId, i32)]>,
    /// A city with nothing of ours on it that can defend (its guards killed, no soldier in it) has
    /// nobody for the rules' battle to fight, so its forecast is refused: with this set it reads as
    /// falling (an enemy stack next to it walks in) instead of holding. Layer 1's prices of the
    /// military allocator (`oracle::lost_with`, `oracle::lost_reaches`) and the plain question
    /// ([`holds`], [`holds_pressing`]: the lock of a ritual).
    pub empty_falls: bool,
}

/// [`holds`] as `ask` says, with the copies of the game its forecasts' plans make their summons in
/// shared with the other forecasts of a pass over the same game ([`ForecastCopies`]: Layer 1's
/// estimate of every city, `oracle::city_threat`; the same answer).
pub fn holds_ask(g: &Game, cache: Option<&Cache>, copies: &ForecastCopies, flood: &mut Flood, city: CityId, ask: HoldAsk) -> Hold {
    holds_in(g, cache, Some(copies), flood, city, ask)
}

/// [`holds`] against the bands' stacks alone (barbarian owners): the battle half of Layer 1's
/// estimate for the bands (`oracle::city_threat`; a civilization's attack is read by whether it
/// comes, docs/CALIBRATION.md, "P4").
pub fn holds_bands(g: &Game, cache: Option<&Cache>, flood: &mut Flood, city: CityId) -> Hold {
    holds_in(g, cache, None, flood, city, HoldAsk { bands_only: true, ..HoldAsk::default() })
}

/// [`holds`] with each attack pressing on as the rules allow ([`forecast_assault`]: each battle
/// the strongest squad on its plot, a unit that fought the city fighting it again, up to
/// `ENGAGEMENT_ASSAULT_BATTLES` battles a turn) instead of each unit once in the auto formation
/// ([`forecast_turn`]): the ledger's `holds3_*` beside `holds2_*` (docs/CALIBRATION.md, "P4").
pub fn holds_pressing(g: &Game, cache: Option<&Cache>, flood: &mut Flood, city: CityId) -> Hold {
    holds_in(g, cache, None, flood, city, HoldAsk { pressing: true, empty_falls: true, ..HoldAsk::default() })
}

fn holds_in(g: &Game, cache: Option<&Cache>, copies: Option<&ForecastCopies>, flood: &mut Flood, city: CityId, ask: HoldAsk) -> Hold {
    let p = g.cities[city].owner;
    let cp = g.city_plot(city);
    let radius = if ask.radius > 0 { ask.radius } else { HOLD_RADIUS };
    let strike_turns = if ask.strike_turns > 0 { ask.strike_turns } else { HOLD_STRIKE_TURNS };
    let stacks = stacks_near(g, flood, p, cp, ask.bands_only, radius, strike_turns);
    if stacks.is_empty() {
        return Hold::default();
    }
    let turns = stacks.iter().map(|s| s.turns).min().unwrap_or(0);
    let last = stacks.iter().map(|s| s.turns).max().unwrap_or(0);
    // Reinforcements: our units near the city that can defend, the nearest first; each with the
    // turns it takes to stand in the city (this turn: 0).
    let (cx, cy) = g.map.xy(cp);
    let search = !ask.now_only && ask.with.is_none();
    let mut near: Vec<(i32, UnitId)> = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| search && g.units.contains(u))
        .filter_map(|u| {
            let unit = &g.units[u];
            let at = g.unit_plot_opt(u)?;
            if at == cp || g.unit_get_domain_type(u) != DomainType::DOMAIN_LAND || !g.unit_can_defend(u, None) {
                return None;
            }
            let info = &g.d.units[unit.unit_type];
            if !info.fights() {
                return None;
            }
            let (x, y) = g.map.xy(at);
            let d = g.step_distance(x, y, cx, cy);
            (d <= REINFORCE_RADIUS).then_some((d, u))
        })
        .collect();
    near.sort();
    near.truncate(REINFORCE_K);
    let mut arrive: Vec<(UnitId, i32)> = ask.with.map(|w| w.to_vec()).unwrap_or_default();
    for &(_, u) in &near {
        if let Some(t) = flood.arrival(g, u, last, cp) {
            arrive.push((u, t));
        }
    }
    let by = |t: i32| -> Vec<UnitId> { arrive.iter().filter(|&&(_, at)| at <= t).map(|&(u, _)| u).collect() };
    let mut forecasts = 0;
    let runs = if ask.runs > 0 { ask.runs } else { HOLD_RUNS };
    // Each attack: its battles one after another (the stack's pool, then its reserve).
    // A city with nothing of ours on it that can defend: its forecast is refused, and with
    // `empty_falls` the city falls (`HoldAsk::empty_falls`).
    let empty = ask.empty_falls && !g.map.plots[cp].units.iter().any(|&u| g.units[u].owner == p && g.unit_can_defend(u, None));
    let mut fall = |attacks: &[(Vec<UnitId>, PlotIdx)], extras: &[UnitId]| -> Option<i32> {
        forecasts += 1;
        let f = if ask.pressing {
            forecast_assault(g, cache, attacks, cp, extras, runs, ForecastTurn::Next)
        } else {
            forecast_staged(g, cache, copies, Mode::Waves, attacks, cp, extras, &[runs], ForecastTurn::Next, WarTest::AtWar, &|_| false).pop().flatten()
        };
        match f {
            Some(f) => Some(f.falls_permille),
            None if empty && extras.is_empty() => Some(1000),
            None => None,
        }
    };
    // The worst by the owners' class: (bands now, bands reinforced, civilizations now, reinforced).
    let mut class = [0i32; 4];
    let note = |class: &mut [i32; 4], owner: PlayerId, now: i32, reinforced: i32| {
        let k = if g.player_is_barbarian(owner) { 0 } else { 2 };
        class[k] = class[k].max(now);
        class[k + 1] = class[k + 1].max(reinforced);
    };
    // The attacks: each stack alone, then the union of one player's stacks (each from its own
    // approach, the soonest first, once the last has come; the reinforcements that arrive by
    // then). With `enough`, the unions first.
    let owners: Vec<PlayerId> = {
        let mut o: Vec<PlayerId> = stacks.iter().map(|s| s.owner).collect();
        o.sort();
        o.dedup();
        o
    };
    let singles = stacks.iter().map(|s| (vec![(s.units.clone(), s.from)], s.owner, s.turns, false));
    let unions = owners.iter().filter_map(|&o| {
        let mine: Vec<&Stack> = stacks.iter().filter(|s| s.owner == o).collect();
        (mine.len() >= 2).then(|| (mine.iter().map(|s| (s.units.clone(), s.from)).collect::<Attacks>(), o, mine.iter().map(|s| s.turns).max().unwrap_or(0), true))
    });
    let attacks: Vec<(Attacks, PlayerId, i32, bool)> = if ask.enough.is_some() { unions.chain(singles).collect() } else { singles.chain(unions).collect() };
    let (mut single_now, mut single_reinforced, mut union_now, mut union_reinforced) = (0, 0, 0, 0);
    let mut any = false;
    for (attack, owner, turns, union) in &attacks {
        // (A union counts once a stack alone could be forecast: without `enough` none is
        // forecast when none could.)
        if *union && !any && ask.enough.is_none() {
            continue;
        }
        let Some(now) = fall(attack, &[]) else { continue };
        let help = by(*turns);
        let reinforced = if help.is_empty() { now } else { fall(attack, &help).unwrap_or(now) };
        if *union {
            union_now = union_now.max(now);
            union_reinforced = union_reinforced.max(reinforced);
        } else {
            any = true;
            single_now = single_now.max(now);
            single_reinforced = single_reinforced.max(reinforced);
        }
        note(&mut class, *owner, now, reinforced);
        if ask.enough.is_some_and(|f| f(class[0], class[2])) {
            any = true;
            break;
        }
    }
    if !any {
        return Hold { forecasts, ..Hold::default() };
    }
    let (union_now, union_reinforced) = (union_now.max(single_now), union_reinforced.max(single_reinforced));
    Hold {
        threat: true,
        p_fall_now: single_now.max(union_now),
        p_fall_reinforced: single_reinforced.max(union_reinforced),
        single_now,
        union_now,
        single_reinforced,
        union_reinforced,
        band_now: class[0],
        band_reinforced: class[1],
        civ_now: class[2],
        civ_reinforced: class[3],
        reinforcements: by(turns),
        turns,
        stacks: stacks.len() as i32,
        enemy_units: stacks.iter().map(|s| s.units.len() as i32).sum(),
        owners: {
            let mut o: Vec<PlayerId> = stacks.iter().map(|s| s.owner).collect();
            o.sort();
            o.dedup();
            o
        },
        forecasts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bombard changes the guards' damage, not the city's defence damage: the forecast's key
    /// changes with it (the guards are units on the target).
    #[test]
    fn the_key_reads_the_guards() {
        let (mut g, c, _) = crate::combat_sim::tests::walled_city();
        let guards = g.city_guard_units(c);
        let cat = g.player_init_unit(PlayerId(0), g.d.t::<UnitType>("UNIT_CATAPULT"), 11, 5, None, None);
        let tp = g.city_plot(c);
        let before = fingerprint(&g, &[cat], tp);
        assert_eq!(before, fingerprint(&g, &[cat], tp));
        g.units[guards[1]].damage = 30;
        let after = fingerprint(&g, &[cat], tp);
        assert_ne!(before, after);
        g.units[guards[1]].damage = 0;
        g.units[guards[0]].damage = 30;
        assert_ne!(after, fingerprint(&g, &[cat], tp), "which guard is hurt counts");
    }

    /// Three enemy warriors two plots from our city of one warrior threaten it in a war of conquest;
    /// in a raid war they may not touch it, and nobody reads them as coming for it.
    #[test]
    fn raid_war_enemies_take_no_city() {
        use ffh_core::raid_war::RaidSide;
        let (mut g, a, _, _) = crate::military_alloc::tests::game_at(7);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let read = |g: &Game| {
            let mut flood = Flood::default();
            let approach = crate::threat::Approach::of(g, &mut flood, p0);
            (approach.stacks.len(), crate::oracle::lost_bounds(g, &approach, a), holds(g, None, &mut flood, a).threat)
        };
        let (stacks, lost, threat) = read(&g);
        assert!(stacks > 0 && threat && lost.eta.is_some() && lost.ceiling >= crate::military_alloc::BAR, "{lost:?}");
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.teams[t1].raid_war[t0] = RaidSide::Raider;
        g.teams[t0].raid_war[t1] = RaidSide::Raided;
        let (stacks, lost, threat) = read(&g);
        assert!(stacks == 0 && !threat && lost.eta.is_none(), "{lost:?}");
        // (The raiders are still near: what protects units in the open counts them.)
        assert!(crate::production::local_threat(&g, p0, g.city_plot(a), 3) > 0);
    }

    /// An enemy stack next to our city strikes on its next turn; our soldier of one move next to it
    /// too walks in this turn, in time. With its move spent it comes too late.
    #[test]
    fn a_soldier_beside_the_city_is_there_for_the_next_attack() {
        let (mut g, a, ours, _) = crate::military_alloc::tests::game_at(6);
        assert_eq!(g.unit_max_moves(ours[0]), g.d.defines.move_denominator);
        g.units[ours[1]].moves = g.unit_max_moves(ours[1]);
        let h = holds(&g, None, &mut Flood::default(), a);
        assert_eq!(h.turns, 0);
        assert!(h.reinforcements.contains(&ours[0]) && !h.reinforcements.contains(&ours[1]), "{:?}", h.reinforcements);
    }
}
