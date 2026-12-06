//! `FFH_THREAT_COST=1 ffh bench ...`: the cost of the incoming-attack estimate (`ffh_ai::threat`)
//! with telemetry off, on the states the AI sees (docs/CALIBRATION.md, "P3"). At the first
//! `play_turn` of each civilization with cities in each game turn (the state `View::analyze`
//! reads), before the AI plays (`run::Timed::before_turn`), the estimators run on the game as it
//! stands, each with a cache and flood of its own, and are timed. They only read the game: the
//! game plays as without the instrument (its checksum is the same), and its own time is the run's
//! time less theirs.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use ffh_ai::forecast::Cache;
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
}

pub struct ThreatCost {
    pub totals: Mutex<Totals>,
}

impl ThreatCost {
    pub fn new() -> ThreatCost {
        ThreatCost { totals: Mutex::new(Totals::default()) }
    }

    pub fn total(&self) -> Duration {
        let t = self.totals.lock().unwrap();
        t.threats.time + t.incoming.time + t.approach.time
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
        vec![
            format!("threat cost: {} player-turns; the game's own time {:.2} s ({:.3} ms a player-turn)", t.calls, own, own * 1000.0 / n),
            line("threats (stacks, target choice)", &t.threats),
            line("incoming (force, reinforcements)", &t.incoming),
            line("approach (baseline)", &t.approach),
        ]
    }
}
