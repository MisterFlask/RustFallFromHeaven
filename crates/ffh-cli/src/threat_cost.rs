//! `FFH_THREAT_COST=1 ffh bench ...`: the cost of the incoming-attack estimate (`ffh_ai::threat`)
//! with telemetry off, on the states the AI sees (docs/CALIBRATION.md, "P3"). At the first
//! `play_turn` of each civilization with cities in each game turn (the state `View::analyze`
//! reads), before the AI plays (`run::Timed::before_turn`), the estimators run on the game as it
//! stands, each with a cache and flood of its own, and are timed. They only read the game: the
//! game plays as without the instrument (its checksum is the same), and its own time is the run's
//! time less theirs.
//!
//! `FFH_THREAT_COST=alloc`: the military allocator's plan instead (`ffh_ai::military_alloc`, made
//! again on a view of its own after the operations the AI makes first, their own time not
//! counted, and carried out by nobody), with its jobs and forecasts. The game's own time includes
//! the AI's own plan.
//!
//! `FFH_THREAT_COST=oracle`: Layer 1's estimate of every city instead (`ffh_ai::oracle::city_threat`
//! after `threat::Approach`, as `predict::oracle` computes it; docs/CALIBRATION.md, "Layer 1's
//! `lost`"), with its forecasts, the copies of the game they made and found again, and the slowest
//! game turn's share.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use ffh_ai::forecast::Cache;
use ffh_core::engagement::ForecastCopies;
use ffh_ai::reach::Flood;
use ffh_ai::threat::{self, Approach, Threats};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::Idx;

/// The totals of one estimator.
#[derive(Default, Clone, Copy)]
pub struct Part {
    pub time: Duration,
    pub floods: i64,
    pub forecasts: i64,
}

#[derive(Default)]
pub struct Totals {
    /// Player-turns measured.
    pub calls: i64,
    /// `Threats::of`: the stacks, their floods and the target choice's forecasts (what
    /// `incoming3/6/10` read).
    pub threats: Part,
    /// `threat::incoming` for every city: the expected force's forecasts and the reinforcements'
    /// floods (what `lost2_*` add).
    pub incoming: Part,
    /// The directional-approach baseline (`threat::Approach`), every city.
    pub approach: Part,
    /// The last game turn measured per player.
    seen: Vec<i32>,
    /// Layer 1's estimate (`FFH_THREAT_COST=oracle`): its time, the cities answered and those whose
    /// battle was forecast, the forecasts asked for and played, the copies of the game made and
    /// found again, and its time per game turn.
    pub oracle: Part,
    pub oracle_cities: i64,
    pub oracle_forecast: i64,
    pub oracle_alarms: i64,
    /// The approach baseline's time, and the time of the cities whose battle was forecast.
    pub oracle_split: (Duration, Duration),
    pub oracle_played: i64,
    pub oracle_copies: (i64, i64),
    pub oracle_turns: std::collections::BTreeMap<i32, Duration>,
}

pub struct ThreatCost {
    pub totals: Mutex<Totals>,
    /// Layer 1's estimate alone (`FFH_THREAT_COST=oracle`).
    oracle_only: bool,
    /// The defence step's read instead (`FFH_THREAT_COST=defence`, `ffh_ai::oracle::defence`).
    defence: bool,
    /// The military allocator's plan instead (`FFH_THREAT_COST=alloc`).
    alloc: bool,
}

impl ThreatCost {
    pub fn new(mode: &str) -> ThreatCost {
        ThreatCost { totals: Mutex::new(Totals::default()), oracle_only: mode == "oracle" || mode == "defence" || mode == "alloc", defence: mode == "defence", alloc: mode == "alloc" }
    }

    pub fn total(&self) -> Duration {
        let t = self.totals.lock().unwrap();
        t.threats.time + t.incoming.time + t.approach.time + t.oracle.time
    }

    /// Before player `p`'s turn (`run::Timed`'s `before_turn`, outside the AI's time).
    pub fn measure(&self, g: &Game, p: PlayerId) {
        if g.player_is_barbarian(p) || g.players[p].cities.is_empty() {
            return;
        }
        let turn = g.game_turn();
        {
            let mut t = self.totals.lock().unwrap();
            if t.seen.len() <= p.idx() {
                t.seen.resize(p.idx() + 1, -1);
            }
            if t.seen[p.idx()] == turn {
                return;
            }
            t.seen[p.idx()] = turn;
        }
        let cities: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| g.cities.contains(c)).collect();
        if self.alloc {
            let mut v = ffh_ai::view::View::new(g, p);
            v.forecasts = Cache::default().for_turn(turn);
            ffh_ai::campaign::plan(g, &mut v);
            let t0 = Instant::now();
            ffh_ai::military_alloc::plan(g, &mut v);
            let time = t0.elapsed();
            let mut t = self.totals.lock().unwrap();
            t.calls += 1;
            t.oracle.time += time;
            t.oracle.forecasts += v.forecasts.calls.get();
            t.oracle_played += v.forecasts.played.get();
            t.oracle_cities += cities.len() as i64;
            t.oracle_alarms += v.alloc.jobs.len() as i64;
            t.oracle_forecast += v.alloc.of_unit.len() as i64;
            *t.oracle_turns.entry(turn).or_default() += time;
            return;
        }
        if self.oracle_only {
            let cache = Cache::default().for_turn(turn);
            let copies = ForecastCopies::new(g);
            let mut flood = Flood::default();
            let t0 = Instant::now();
            let a = Approach::of(g, &mut flood, p);
            let t_approach = t0.elapsed();
            let mut t_forecast = Duration::ZERO;
            let (mut forecast, mut alarms) = (0, 0);
            for &c in &cities {
                if self.defence {
                    let tc = Instant::now();
                    let d = ffh_ai::oracle::defence(g, Some(&cache), &copies, &mut flood, &a, c);
                    if d.forecast {
                        t_forecast += tc.elapsed();
                    }
                    forecast += d.forecast as i64;
                    alarms += d.alarm as i64;
                } else {
                    let t = ffh_ai::oracle::city_threat(g, Some(&cache), &copies, &mut flood, &a, c);
                    forecast += t.forecast as i64;
                }
            }
            let time = t0.elapsed();
            let mut t = self.totals.lock().unwrap();
            t.calls += 1;
            t.oracle.time += time;
            t.oracle.floods += a.floods as i64;
            t.oracle.forecasts += cache.calls.get();
            t.oracle_played += cache.played.get();
            t.oracle_cities += cities.len() as i64;
            t.oracle_forecast += forecast;
            t.oracle_alarms += alarms;
            t.oracle_split.0 += t_approach;
            t.oracle_split.1 += t_forecast;
            let (made, found) = copies.counts();
            t.oracle_copies.0 += made;
            t.oracle_copies.1 += found;
            *t.oracle_turns.entry(turn).or_default() += time;
            return;
        }
        // threat.rs, as the ledger runs it (`predict::incoming`).
        let cache = Cache::default().for_turn(turn);
        let mut flood = Flood::default();
        let t0 = Instant::now();
        let th = Threats::of(g, Some(&cache), &mut flood, p);
        let t_threats = t0.elapsed();
        let t1 = Instant::now();
        let (mut inc_floods, mut inc_forecasts) = (0i64, 0i64);
        for &c in &cities {
            let inc = threat::incoming(g, Some(&cache), &mut flood, &th, c);
            inc_floods += inc.floods as i64;
            inc_forecasts += inc.forecasts as i64;
        }
        let t_incoming = t1.elapsed();
        // The baseline.
        let mut flood = Flood::default();
        let t2 = Instant::now();
        let a = Approach::of(g, &mut flood, p);
        let mut sum = 0i64;
        for &c in &cities {
            sum += a.city(g, c).p_attacked_within[2] as i64;
        }
        let t_approach = t2.elapsed();
        std::hint::black_box(sum);
        let mut t = self.totals.lock().unwrap();
        t.calls += 1;
        t.threats.time += t_threats;
        t.threats.floods += th.floods as i64;
        t.threats.forecasts += th.forecasts as i64;
        t.incoming.time += t_incoming;
        t.incoming.floods += inc_floods;
        t.incoming.forecasts += inc_forecasts;
        t.approach.time += t_approach;
        t.approach.floods += a.floods as i64;
    }

    /// The report lines: each estimator's time, per player-turn, and against the game's own time.
    pub fn report(&self, game: Duration) -> Vec<String> {
        let t = self.totals.lock().unwrap();
        let n = t.calls.max(1) as f64;
        let own = game.as_secs_f64().max(1e-9);
        let line = |name: &str, x: &Part| {
            format!(
                "threat cost {name}: {:.2} s, {:.3} ms a player-turn, {:.1}% of the game's own time; floods {} ({:.1} a player-turn), forecasts {} ({:.1})",
                x.time.as_secs_f64(),
                x.time.as_secs_f64() * 1000.0 / n,
                100.0 * x.time.as_secs_f64() / own,
                x.floods,
                x.floods as f64 / n,
                x.forecasts,
                x.forecasts as f64 / n
            )
        };
        if self.alloc {
            let mut turns: Vec<Duration> = t.oracle_turns.values().copied().collect();
            turns.sort();
            let ms = |d: Option<&Duration>| d.map_or(0.0, |d| d.as_secs_f64() * 1000.0);
            return vec![
                format!("threat cost: {} player-turns; the game's own time {:.2} s ({:.3} ms a player-turn)", t.calls, own, own * 1000.0 / n),
                line("alloc (military_alloc::plan)", &t.oracle),
                format!(
                    "threat cost alloc: {} cities, {} jobs filled, {} units sent; forecasts played {}; a game turn: median {:.2} ms, slowest {:.1} ms",
                    t.oracle_cities,
                    t.oracle_alarms,
                    t.oracle_forecast,
                    t.oracle_played,
                    ms(turns.get(turns.len() / 2)),
                    ms(turns.last())
                ),
            ];
        }
        if self.oracle_only {
            let mut turns: Vec<Duration> = t.oracle_turns.values().copied().collect();
            turns.sort();
            let ms = |d: Option<&Duration>| d.map_or(0.0, |d| d.as_secs_f64() * 1000.0);
            return vec![
                format!("threat cost: {} player-turns; the game's own time {:.2} s ({:.3} ms a player-turn)", t.calls, own, own * 1000.0 / n),
                line("oracle (city_threat, every city)", &t.oracle),
                format!(
                    "threat cost oracle: {} cities answered, {} with the battle forecast, {} alarms; forecasts played {}; copies of the game made {}, found again {}; a game turn: median {:.1} ms, slowest {:.1} ms",
                    t.oracle_cities,
                    t.oracle_forecast,
                    t.oracle_alarms,
                    t.oracle_played,
                    t.oracle_copies.0,
                    t.oracle_copies.1,
                    ms(turns.get(turns.len() / 2)),
                    ms(turns.last())
                ),
                format!("threat cost oracle split: approach {:.2} s, cities forecast {:.2} s", t.oracle_split.0.as_secs_f64(), t.oracle_split.1.as_secs_f64()),
            ];
        }
        vec![
            format!("threat cost: {} player-turns; the game's own time {:.2} s ({:.3} ms a player-turn)", t.calls, own, own * 1000.0 / n),
            line("threats (stacks, target choice)", &t.threats),
            line("incoming (force, reinforcements)", &t.incoming),
            line("approach (baseline)", &t.approach),
        ]
    }
}
