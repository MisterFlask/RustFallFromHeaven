//! Layer 1 of the AI (docs/AI_ARCHITECTURE.md, section 4): the one place the AI's estimates of its
//! cities' defence, and the gates built on them, are answered.
//!
//! Two questions, kept apart (section 4.2):
//! - **The battle**: if the forces in reach attack, does the city (or the plot) fall? The rules'
//!   own battle code, played many times (`forecast.rs`): [`city_holds`], [`city_assault`],
//!   [`field_attack`].
//! - **The attack**: will a stack attack this city, when, and with what (`threat.rs`): [`threats`],
//!   [`incoming`]. Unvalidated on fresh seeds and costly; only the ledger reads it.
//! - **Both**: the chance the city is lost within 10 turns, [`city_threat`] ([`CityThreat`]): the
//!   attack from the directional-approach baseline (`threat::Approach`), the battle from
//!   `forecast::holds`. Validated on fresh seeds (docs/CALIBRATION.md, "Layer 1's `lost`"); only
//!   the ledger reads it (the peril gate on it was measured and not kept, [`peril`]; so was the
//!   defence step, [`defence`], its read bounded for a gate).
//!
//! **The gates** on a city's defence, today scalar comparisons of `production::local_threat`
//! (weighted enemy attack power) against `production::garrison` (defense power): [`peril`] (which
//! cities defenders move to, `View::peril`), [`garrison_holds`] (whether a raider adds a defender
//! to the quota), [`sortie_ok`] (whether a defender may attack out), [`garrison_endangered`]
//! (switching a city to a defender: `production::emergency`, `governor::yield_to_defense`). Phase
//! 1c re-expresses each as a bar on the estimates' probabilities, one at a time (section 4.5);
//! each says which.
//!
//! Every gate records its answer in the prediction ledger with telemetry on (docs/CALIBRATION.md);
//! recording changes no decision. Pure reads of the game: the game's RNG is never drawn (the
//! forecasts play on a private one), and the only memory is the turn's forecast cache the caller
//! lends.

use ffh_core::engagement::ForecastCopies;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::telemetry::{Obj, Outcome, Prediction};
use ffh_data::*;

use crate::forecast::{self, Cache, Est, Hold, HoldAsk};
use crate::reach::Flood;
use crate::threat::{self, Incoming, Threats};
use crate::view::{attack_power, defense_power};

// -------------------------------------------------------------------------------------------
// The battle: the rules' forecast (`forecast.rs`)
// -------------------------------------------------------------------------------------------

/// The battle for our city `city`: each enemy stack we see that can strike it within
/// [`forecast::HOLD_STRIKE_TURNS`] turns (and the union of one player's stacks) against its
/// garrison as it stands and with the units of ours that arrive first ([`forecast::holds`];
/// chances per mille). Read by `world_rituals::locked` and the ledger (`predict::holds2`).
pub fn city_holds(g: &Game, cache: Option<&Cache>, flood: &mut Flood, city: CityId) -> Hold {
    forecast::holds(g, cache, flood, city)
}

/// Our units assaulting `city` this turn, each group of `attacks` from its plot next to it
/// ([`forecast::assault`]; `p_take`: the city taken). `None` when the AI does not know the units
/// there or the rules refuse the battle. Read by the ledger (`predict::city2`).
pub fn city_assault(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], city: CityId) -> Option<Est> {
    forecast::assault(g, cache, attacks, city)
}

/// Our units attacking plot `target` this turn in the battles `attacks` fight one after another
/// ([`forecast::attack_turn`]; `p_take`: the plot falls by the last of them). `None` as
/// [`city_assault`]. Read by the ledger (`predict::field2`).
pub fn field_attack(g: &Game, cache: Option<&Cache>, attacks: &[(Vec<UnitId>, PlotIdx)], target: PlotIdx) -> Option<Est> {
    forecast::attack_turn(g, cache, attacks, target)
}

// -------------------------------------------------------------------------------------------
// The attack: the incoming-attack estimate (`threat.rs`)
// -------------------------------------------------------------------------------------------

/// The hostile stacks and forces that can reach a city of `p` within [`threat::THREAT_TURNS`]
/// ([`Threats::of`]): what [`incoming`] reads. Read by the ledger (`predict::incoming`).
pub fn threats(g: &Game, cache: Option<&Cache>, flood: &mut Flood, p: PlayerId) -> Threats {
    Threats::of(g, cache, flood, p)
}

/// The incoming attacks on our city `city` from the turn's threats `t` ([`threat::incoming`]): the
/// chance it is attacked within each of [`threat::HORIZONS`], when, by what, and the forecast of
/// that force against the garrison. Read by the ledger (`predict::incoming`).
pub fn incoming(g: &Game, cache: Option<&Cache>, flood: &mut Flood, t: &Threats, city: CityId) -> Incoming {
    threat::incoming(g, cache, flood, t, city)
}

// -------------------------------------------------------------------------------------------
// Both: the chance a city is lost (`CityThreat`)
// -------------------------------------------------------------------------------------------

/// [`CityThreat::lost`] is the chance the city is lost within this many turns (the ledger's
/// `peril` and `garrison_holds` horizon).
pub const LOST_HORIZON: i32 = crate::predict::CITY_LOST_HORIZON;

/// The chance (per mille) a civilization takes our city within [`LOST_HORIZON`] when its soonest
/// stack can stand next to the city in `eta` turns (0..=[`threat::APPROACH_TURNS`]), indexed
/// `[heading][eta]` (`heading`: the city is that stack's soonest city of ours; `eta` 0 is always
/// heading): `(at a forecast of 0, at a forecast of 1000)`, the level read along the rules'
/// forecast of the civilizations' stacks in reach against the garrison ([`forecast::Hold::civ_now`];
/// a stack the forecast does not reach, `eta` 3 or more than [`forecast::HOLD_RADIUS`] plots away,
/// reads 0). Fitted on seeds 1-9 (docs/CALIBRATION.md, "Layer 1's `lost`").
pub const CIV_LOST: [[(i32, i32); 4]; 2] = [[(124, 394), (42, 110), (22, 107), (14, 14)], [(124, 394), (64, 313), (25, 222), (24, 24)]];

/// The same for the bands, by their soonest stack's `eta` (the forecast of the bands' stacks,
/// [`forecast::Hold::band_now`]).
pub const BAND_LOST: [(i32, i32); 4] = [(63, 606), (11, 155), (6, 157), (4, 4)];

/// Layer 1's estimate of one of our cities (docs/AI_ARCHITECTURE.md, 4.3), per mille: the attack
/// from the directional-approach baseline ([`threat::Approach`]: each hostile owner's soonest stack
/// within [`threat::APPROACH_TURNS`] turns, by its eta and heading), the battle from the rules'
/// forecast of the stacks within reach of it ([`forecast::holds`]), the civilizations and the bands
/// apart ([`CIV_LOST`], [`BAND_LOST`]); owners independent. Read by the ledger
/// (`predict::oracle`); computed for every city each turn it adds 0.7 times the game's own CPU
/// (docs/CALIBRATION.md, "Layer 1's `lost`"), so a gate that reads it needs a bound first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CityThreat {
    /// The soonest civilization stack: turns until it can stand next to the city, and whether a
    /// stack of an owner at that eta heads for it.
    pub civ_eta: Option<i32>,
    pub civ_heading: bool,
    /// Civilizations with a stack in reach.
    pub civ_owners: i32,
    /// The bands' soonest stack.
    pub band_eta: Option<i32>,
    /// The battle: the worst of the civilizations' / the bands' stacks that can strike within
    /// [`forecast::HOLD_STRIKE_TURNS`] takes the city, as the garrison stands and with the units of
    /// ours that arrive first (0: none in the forecast's reach).
    pub civ_fall: i32,
    pub civ_fall_reinforced: i32,
    pub band_fall: i32,
    pub band_fall_reinforced: i32,
    /// Lost within [`LOST_HORIZON`] to a civilization / to the bands, as the garrison stands.
    pub p_civ: i32,
    pub p_band: i32,
    /// Lost within [`LOST_HORIZON`] to anyone, as the garrison stands / reinforced.
    pub lost: i32,
    pub lost_reinforced: i32,
    /// The battle was forecast (a stack can strike within [`forecast::HOLD_STRIKE_TURNS`]).
    pub forecast: bool,
}

impl CityThreat {
    /// Anything hostile in reach of the baseline.
    pub fn seen(&self) -> bool {
        self.civ_eta.is_some() || self.band_eta.is_some()
    }
}

/// A level `(at 0, at 1000)` of [`CIV_LOST`] or [`BAND_LOST`] at forecast `fall` (per mille).
fn along(level: (i32, i32), fall: i32) -> i64 {
    level.0 as i64 + (level.1 - level.0) as i64 * fall.clamp(0, 1000) as i64 / 1000
}

/// The attack half of [`CityThreat`] for our city `c`: each hostile owner's soonest stack from the
/// approach baseline `a`, the civilizations' (eta, heading) and the bands' soonest eta.
struct Reach {
    civs: Vec<(i32, bool)>,
    civ_eta: Option<i32>,
    civ_heading: bool,
    band_eta: Option<i32>,
}

impl Reach {
    fn of(g: &Game, a: &threat::Approach, c: CityId) -> Reach {
        let mut out = Reach { civs: Vec::new(), civ_eta: None, civ_heading: false, band_eta: None };
        for (&o, &(eta, heading, _)) in &a.owners(c) {
            let eta = eta.clamp(0, threat::APPROACH_TURNS);
            if g.player_is_barbarian(o) {
                out.band_eta = Some(out.band_eta.map_or(eta, |e: i32| e.min(eta)));
                continue;
            }
            out.civs.push((eta, heading || eta == 0));
            if out.civ_eta.is_none_or(|e| eta < e) {
                out.civ_eta = Some(eta);
                out.civ_heading = heading || eta == 0;
            } else if out.civ_eta == Some(eta) {
                out.civ_heading |= heading;
            }
        }
        out
    }

    /// A stack of the civilizations / of the bands can strike within
    /// [`forecast::HOLD_STRIKE_TURNS`]: their battle is forecast.
    fn strikes(&self) -> (bool, bool) {
        let strike = |e: Option<i32>| e.is_some_and(|e| e <= forecast::HOLD_STRIKE_TURNS);
        (strike(self.civ_eta), strike(self.band_eta))
    }

    /// Lost to the civilizations (owners independent), to the bands, and to anyone, at the given
    /// falls (per mille).
    fn lost_at(&self, civ_fall: i32, band_fall: i32) -> (i32, i32, i32) {
        let none_civ = self.civs.iter().fold(1000i64, |none, &(eta, heading)| none * (1000 - along(CIV_LOST[heading as usize][eta as usize], civ_fall)) / 1000);
        let civ = 1000 - none_civ;
        let band = self.band_eta.map_or(0, |eta| along(BAND_LOST[eta as usize], band_fall));
        (civ as i32, band as i32, (1000 - (1000 - civ) * (1000 - band) / 1000) as i32)
    }
}

/// Layer 1's estimate for our city `c` ([`CityThreat`]) from the turn's approach baseline `a`
/// (`threat::Approach::of` for the city's owner). The battle is forecast only when a stack can
/// strike within [`forecast::HOLD_STRIKE_TURNS`]: every stack in the forecast's reach when a
/// civilization's is, else the bands' alone ([`forecast::holds_bands`]). `copies`: the copies of
/// the game the forecasts' battle plans share with the pass's other cities ([`ForecastCopies`]).
pub fn city_threat(g: &Game, cache: Option<&Cache>, copies: &ForecastCopies, flood: &mut Flood, a: &threat::Approach, c: CityId) -> CityThreat {
    let r = Reach::of(g, a, c);
    let mut out = CityThreat { civ_eta: r.civ_eta, civ_heading: r.civ_heading, civ_owners: r.civs.len() as i32, band_eta: r.band_eta, ..CityThreat::default() };
    let (civ_strikes, band_strikes) = r.strikes();
    if civ_strikes || band_strikes {
        out.forecast = true;
        let h = forecast::holds_ask(g, cache, copies, flood, c, HoldAsk { bands_only: !civ_strikes, ..HoldAsk::default() });
        (out.civ_fall, out.civ_fall_reinforced, out.band_fall, out.band_fall_reinforced) = (h.civ_now, h.civ_reinforced, h.band_now, h.band_reinforced);
    }
    (out.p_civ, out.p_band, out.lost) = r.lost_at(out.civ_fall, out.band_fall);
    out.lost_reinforced = r.lost_at(out.civ_fall_reinforced, out.band_fall_reinforced).2;
    out
}

/// What our units buy a city: Layer 1's `lost` for our city `c` as the garrison stands, and
/// `lost_with` those units added (docs/AI_ARCHITECTURE.md, 4.3), read by the military allocator
/// (`military_alloc.rs`). Per mille.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LostWith {
    /// The approach alone decides `lost` between these: at a fall of 0 (no defence changes it)
    /// and at a fall of 1000.
    pub floor: i32,
    pub ceiling: i32,
    pub lost: i32,
    pub lost_with: i32,
    /// The soonest hostile stack (civilization or band) can stand next to the city in this many
    /// turns.
    pub eta: Option<i32>,
    /// The battle was forecast (a stack can strike within [`forecast::HOLD_STRIKE_TURNS`]): only
    /// then can units added change `lost`.
    pub forecast: bool,
}

/// [`LostWith`]'s bounds for our city `c` from the turn's approach baseline `a`, without a
/// forecast: `lost` lies between `floor` and `ceiling`, and `lost_with` too.
pub fn lost_bounds(g: &Game, a: &threat::Approach, c: CityId) -> LostWith {
    let r = Reach::of(g, a, c);
    let eta = [r.civ_eta, r.band_eta].into_iter().flatten().min();
    let (civ_strikes, band_strikes) = r.strikes();
    let floor = r.lost_at(0, 0).2;
    let ceiling = r.lost_at(if civ_strikes { 1000 } else { 0 }, if band_strikes { 1000 } else { 0 }).2;
    LostWith { floor, ceiling, lost: floor, lost_with: floor, eta, forecast: false }
}

/// Layer 1's `lost` for our city `c` and `lost_with` the units `with` added (each with the turns
/// it takes to stand in the city; a unit counts against the stacks that strike once it is there),
/// on `runs` runs of each forecast: the battle forecast once for both (`forecast::HoldAsk::with`),
/// only when a stack can strike within [`forecast::HOLD_STRIKE_TURNS`] (otherwise both are the
/// approach's floor).
pub fn lost_with(g: &Game, cache: Option<&Cache>, copies: &ForecastCopies, flood: &mut Flood, a: &threat::Approach, c: CityId, with: &[(UnitId, i32)], runs: i32) -> LostWith {
    let r = Reach::of(g, a, c);
    let mut out = lost_bounds(g, a, c);
    let (civ_strikes, band_strikes) = r.strikes();
    if !civ_strikes && !band_strikes {
        return out;
    }
    out.forecast = true;
    let h = forecast::holds_ask(g, cache, copies, flood, c, HoldAsk { bands_only: !civ_strikes, with: Some(with), runs, empty_falls: true, ..HoldAsk::default() });
    out.lost = r.lost_at(h.civ_now, h.band_now).2;
    out.lost_with = r.lost_at(h.civ_reinforced, h.band_reinforced).2;
    out
}

/// Whether Layer 1's `lost` for our city `c` as the garrison stands reaches `bar` (per mille), at
/// its cost bound (the defence step's, [`defence`]): the bounds first, and the battle forecast
/// only between them, on the garrison as it stands, stopping once a forecast reaches the bar. The
/// military allocator's alarm (`military_alloc.rs`), before it prices units.
pub fn lost_reaches(g: &Game, cache: Option<&Cache>, copies: &ForecastCopies, flood: &mut Flood, a: &threat::Approach, c: CityId, bar: i32, runs: i32) -> bool {
    let r = Reach::of(g, a, c);
    let (civ_strikes, band_strikes) = r.strikes();
    let lo = r.lost_at(0, 0).2;
    let hi = r.lost_at(if civ_strikes { 1000 } else { 0 }, if band_strikes { 1000 } else { 0 }).2;
    if lo >= bar || hi < bar {
        return lo >= bar;
    }
    let enough = |band: i32, civ: i32| r.lost_at(civ, band).2 >= bar;
    let h = forecast::holds_ask(g, cache, copies, flood, c, HoldAsk { bands_only: !civ_strikes, now_only: true, enough: Some(&enough), runs, empty_falls: true, ..HoldAsk::default() });
    r.lost_at(h.civ_now, h.band_now).2 >= bar
}

// -------------------------------------------------------------------------------------------
// The defence step on `lost` (section 4.5)
// -------------------------------------------------------------------------------------------

/// The defence step's bar (docs/AI_ARCHITECTURE.md, 4.5; per mille of [`CityThreat::lost`], the
/// garrison as it stands): a city at or above it whose soonest strike comes before a defender
/// started a turn later would be trained switches to a defender ([`defence`]). Fitted on seeds 1-9
/// to fire as often as today's emergency switch (`garrison_endangered` within 2 plots). A band
/// next to the city that the forecast says cannot take it reads 63 (`BAND_LOST`), just under it.
pub const DEFENCE_LOST: i32 = 64;

/// The runs of the defence step's forecasts (the estimate's are `forecast::HOLD_RUNS`): its
/// answer at [`DEFENCE_LOST`] on 10 runs differs from the answer on 40 on about 1 city player-turn
/// in 500 (docs/AI_LOG.md, "The defence step on Layer 1's `lost`").
pub const DEFENCE_RUNS: i32 = 10;

/// What the defence step reads of our city `c` ([`defence`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Defence {
    /// Train a defender now: [`CityThreat::lost`] at or above [`DEFENCE_LOST`], and the soonest
    /// stack's eta (civilization or band) before the turns the city takes to train its defender.
    pub alarm: bool,
    pub eta: Option<i32>,
    /// Turns to train the city's defender (`production::best_unit`, `Role::Defense`); `None`: it
    /// trains none.
    pub train: Option<i32>,
    /// `lost`, or the bounds that decided it without the forecast (at a fall of 0, of 1000).
    pub lost: (i32, i32),
    /// The battle was forecast.
    pub forecast: bool,
}

/// The defence step for our city `c` (docs/AI_ARCHITECTURE.md, 4.5): whether it would train a
/// defender now ([`Defence::alarm`]), on Layer 1's [`CityThreat::lost`] as the garrison stands,
/// with the soonest strike's eta against the turns to train: a city whose defender, started a turn
/// later, would still stand before the soonest strike (`eta >= train`) waits. Measured as the
/// alarm of `production::emergency`, the garrison steps of `production::decide` and
/// `governor::decide` and the governor's yield, and not kept (docs/AI_LOG.md, "The defence step on
/// Layer 1's `lost`"); the AI does not read it. Timed by `FFH_THREAT_COST=defence` (`ffh bench`).
///
/// Its cost bound: only what decides the bar is computed. The battle is forecast only when the
/// approach alone does not decide it ([`CityThreat::lost`] at a fall of 0 at or above the bar, or
/// at a fall of 1000 under it) and the eta is before the turns to train, as the garrison stands
/// only (no reinforcement), on [`DEFENCE_RUNS`] runs, and stops once a forecast reaches the bar
/// ([`forecast::HoldAsk`]). On 40 runs the answer is the whole estimate's at the bar.
pub fn defence(g: &Game, cache: Option<&Cache>, copies: &ForecastCopies, flood: &mut Flood, a: &threat::Approach, c: CityId) -> Defence {
    let r = Reach::of(g, a, c);
    let eta = [r.civ_eta, r.band_eta].into_iter().flatten().min();
    let mut out = Defence { eta, ..Defence::default() };
    let Some(eta) = eta else { return out };
    out.train = crate::production::best_unit(g, c, crate::production::Role::Defense).map(|u| g.city_production_turns_left_unit(c, u, 0));
    // No defender to train, or one started next turn is still in time.
    if !out.train.is_some_and(|t| eta < t) {
        return out;
    }
    let (civ_strikes, band_strikes) = r.strikes();
    let lo = r.lost_at(0, 0).2;
    let hi = r.lost_at(if civ_strikes { 1000 } else { 0 }, if band_strikes { 1000 } else { 0 }).2;
    out.lost = (lo, hi);
    if lo >= DEFENCE_LOST || hi < DEFENCE_LOST {
        out.alarm = lo >= DEFENCE_LOST;
        return out;
    }
    out.forecast = true;
    let enough = |band: i32, civ: i32| r.lost_at(civ, band).2 >= DEFENCE_LOST;
    let h = forecast::holds_ask(g, cache, copies, flood, c, HoldAsk { bands_only: !civ_strikes, now_only: true, enough: Some(&enough), runs: DEFENCE_RUNS, ..HoldAsk::default() });
    let lost = r.lost_at(h.civ_now, h.band_now).2;
    out.lost = (lost, lost);
    out.alarm = lost >= DEFENCE_LOST;
    out
}

// -------------------------------------------------------------------------------------------
// The fortifications: `lost` with a building or a soldier (section 4.3, Layer 3b's demand)
// -------------------------------------------------------------------------------------------

/// The fortification read sees the hostile stacks within this many plots of the city (a raider in
/// sight) ...
pub const FORTIFY_RADIUS: i32 = 6;
/// ... that can stand next to it within this many of their turns.
pub const FORTIFY_TURNS: i32 = 6;
/// The runs of each of its forecasts. The read and its counterfactual play the same battles with
/// the same seeds where the formations are the same (a guard retyped keeps its unit and place), so
/// their difference is steadier than either.
pub const FORTIFY_RUNS: i32 = 20;

/// What a counterfactual read ([`lost_changed`]) changes in its copy of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Nothing: the city as it stands at the arrival.
    None,
    /// Guard-upgrading or defensive building `b` stands in the city.
    Building(BuildingType),
    /// A soldier of this type stands in the city, whole (it fights in its own squad, docs/SIEGES.md).
    Soldier(UnitType),
}

/// Layer 1's `lost` for our city `c` at the arrival of the stacks in sight, as it stands or with a
/// [`Change`] ([`lost_changed`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrival {
    /// Turns until the soonest stack in sight can stand next to the city (`None`: none in sight).
    pub eta: Option<i32>,
    /// The worst fall (per mille) of the bands' / the civilizations' stacks in sight, each attacking
    /// on its arrival the garrison as it will stand then ([`forecast::holds_ask`], as it stands, no
    /// reinforcement).
    pub band_fall: i32,
    pub civ_fall: i32,
    /// Lost within [`LOST_HORIZON`] once they stand next to the city: [`BAND_LOST`] and
    /// [`CIV_LOST`] at `eta` 0 (heading) along those falls; owners independent.
    pub lost: i32,
    /// `lost` at falls of 0 against the same owners: the least any garrison reads.
    pub floor: i32,
}

/// The guards of city `c` in copy `s` as the rules make them `eta` turns on (the type change of
/// `Game::city_do_guards` once the city is not besieged, then the muster of each of those turns: a
/// missing guard at `GUARD_MUSTER_HP_PERCENT`), the type change in place where it can be
/// ([`retype_guards`]).
fn guards_by(s: &mut Game, c: CityId, eta: i32) {
    if !s.city_is_besieged(c) {
        let t = s.city_guard_type(c);
        retype_guards(s, c, t);
        // (Another unit combat: the rules' type change, a new unit keeping the old one's damage.)
        s.city_sync_guard_type(c);
    }
    // (A stack at `eta` 0 strikes before the city's next turn.)
    for _ in 0..eta {
        if !s.cities.contains(c) {
            return;
        }
        s.city_do_guards(c);
    }
}

/// City `c`'s guards in copy `s` whose type fights as `t` (the same unit combat) become `t` in
/// place, each keeping its unit, place and damage. The rules' type change makes new units, and a
/// forecast's seed is drawn from its units' ids (`Game::engage_forecast_seed`): retyped in place,
/// a read and its counterfactual play the same battles (`FORTIFY_RUNS`).
fn retype_guards(s: &mut Game, c: CityId, t: UnitType) {
    for u in s.city_guard_units(c) {
        let old = s.units[u].unit_type;
        if old != t && s.d.units[old].unit_combat_type == s.d.units[t].unit_combat_type {
            s.units[u].unit_type = t;
        }
    }
}

/// Whether the read on `g` as it stands differs from the read at the arrival `eta` turns on: the
/// city's guards are short and its muster adds one by then, or their type waits for a siege's end.
fn guards_change_by(g: &Game, c: CityId, eta: i32) -> bool {
    let t = g.city_guard_type(c);
    let guards = g.city_guard_units(c);
    if !g.city_is_besieged(c) && guards.iter().any(|&u| g.units[u].unit_type != t) {
        return true;
    }
    let m = g.city_guard_muster(c);
    m.turns.is_some_and(|turns| turns <= eta)
}

/// A copy of `g` (`Game::scratch_copy`, never the game itself) with `change` made in our city `c`
/// and its guards as the rules make them `eta` turns on ([`guards_by`]). A building is set without
/// a first build's effects (`city_set_num_real_building_timed`): its city defence grows the guards
/// at once, and the guards take the type it gives unless the city is besieged (the type change
/// waits for the siege's end, docs/SIEGES.md).
pub fn changed_copy(g: &Game, c: CityId, change: Change, eta: i32) -> Game {
    let mut s = g.scratch_copy();
    let owner = s.cities[c].owner;
    match change {
        Change::None => {}
        Change::Building(b) => {
            // The guards take the type it gives in place first: the building's own type change
            // would make new guards, whose battles have other seeds than the read without it.
            let rank = s.d.units[s.city_guard_type(c)].city_guard;
            if let Some(t) = s.d.buildings[b].guard_unit.filter(|&t| s.d.units[t].city_guard > rank) {
                if !s.city_is_besieged(c) {
                    retype_guards(&mut s, c, t);
                }
            }
            let turn = s.game_turn();
            s.city_set_num_real_building_timed(c, b, 1, false, Some(owner), turn);
        }
        Change::Soldier(u) => {
            let (x, y) = (s.cities[c].x, s.cities[c].y);
            s.player_init_unit(owner, u, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
    }
    if s.cities.contains(c) {
        guards_by(&mut s, c, eta);
    }
    s
}

/// Layer 1's `lost` for our city `c` at the arrival of the stacks in sight ([`Arrival`]): each
/// hostile stack within [`FORTIFY_RADIUS`] plots that can stand next to the city within
/// [`FORTIFY_TURNS`] turns (and each owner's stacks together) attacks on its arrival the garrison
/// as it stands ([`forecast::holds_ask`], [`FORTIFY_RUNS`] runs, no reinforcement), read at
/// `eta` 0. Pure: the forecasts play on `g` (or a copy of it), never on its RNG.
pub fn on_arrival(g: &Game, copies: &ForecastCopies, flood: &mut Flood, c: CityId) -> Arrival {
    let ask = HoldAsk { now_only: true, runs: FORTIFY_RUNS, radius: FORTIFY_RADIUS, strike_turns: FORTIFY_TURNS, ..HoldAsk::default() };
    let h = forecast::holds_ask(g, None, copies, flood, c, ask);
    if !h.threat {
        return Arrival::default();
    }
    let band = h.owners.iter().any(|&o| g.player_is_barbarian(o));
    let civs = h.owners.iter().any(|&o| !g.player_is_barbarian(o));
    let lost = |civ_fall: i32, band_fall: i32| {
        let civ = if civs { along(CIV_LOST[1][0], civ_fall) } else { 0 };
        let band_lost = if band { along(BAND_LOST[0], band_fall) } else { 0 };
        (1000 - (1000 - civ) * (1000 - band_lost) / 1000) as i32
    };
    Arrival { eta: Some(h.turns), band_fall: h.band_now, civ_fall: h.civ_now, lost: lost(h.civ_now, h.band_now), floor: lost(0, 0) }
}

/// The turns until the soonest hostile stack [`on_arrival`] reads can stand next to our city `c`
/// (`None`: none in sight), from the reach alone: no forecast.
pub fn arrival_eta(g: &Game, flood: &mut Flood, c: CityId) -> Option<i32> {
    forecast::soonest_stack(g, flood, c, FORTIFY_RADIUS, FORTIFY_TURNS)
}

/// [`on_arrival`] with `change` made ([`changed_copy`]), on the guards as the rules make them by
/// the soonest stack's eta; `now` is the read as it stands (the same stacks: the copy holds the
/// same units). `Change::None` gives the read with the guards by the eta (the muster's guards
/// counted).
pub fn lost_changed(g: &Game, flood: &mut Flood, c: CityId, now: &Arrival, change: Change) -> Arrival {
    let Some(eta) = now.eta else { return now.clone() };
    let s = changed_copy(g, c, change, eta);
    let copies = ForecastCopies::new(&s);
    on_arrival(&s, &copies, flood, c)
}

/// The read the fortification demand compares (docs/AI_ARCHITECTURE.md, 4.3 and 7.2): Layer 1's
/// `lost` for our city `c` at the arrival of the stacks in sight, as the guards will stand then
/// without building `b` ([`lost_changed`] `Change::None`, or `now` when the guards will not change),
/// and if guard-upgrading or defensive building `b` stood there: the guards of the type the
/// building gives at their HP (a guard mustered by then at the muster's HP), grown by the
/// building's city defence. `(without, with)`, per mille; `None` with no stack in sight.
pub fn lost_with_building(g: &Game, copies: &ForecastCopies, flood: &mut Flood, c: CityId, b: BuildingType) -> Option<(Arrival, Arrival)> {
    let now = on_arrival(g, copies, flood, c);
    now.eta?;
    Some(lost_with_building_from(g, flood, c, &now, b))
}

/// [`lost_with_building`] from the read as it stands, `now` (a stack in sight).
pub fn lost_with_building_from(g: &Game, flood: &mut Flood, c: CityId, now: &Arrival, b: BuildingType) -> (Arrival, Arrival) {
    (lost_by_eta(g, flood, c, now), lost_changed(g, flood, c, now, Change::Building(b)))
}

/// The read without a change, with the guards as the rules make them by the soonest stack's eta
/// ([`lost_changed`] `Change::None`), or `now` itself when they will not change by then.
pub fn lost_by_eta(g: &Game, flood: &mut Flood, c: CityId, now: &Arrival) -> Arrival {
    if guards_change_by(g, c, now.eta.unwrap_or(0)) {
        lost_changed(g, flood, c, now, Change::None)
    } else {
        now.clone()
    }
}

// -------------------------------------------------------------------------------------------
// The gates
// -------------------------------------------------------------------------------------------

/// Is city `c` of player `p` in peril this turn, and by how much? What `View::peril` stores for it
/// (which cities defenders move to, `military.rs`; and what the cards, casters, rituals and
/// invasions hold back for): the city's plot and its shortfall, when the enemy attack power within
/// 3 plots (`production::local_threat`) exceeds 1.5 times its garrison's defense power
/// (`production::garrison`), or the city is besieged; the shortfall is the threat beyond that
/// defense, at least 1. `civ_war`: at war with a civilization (the ledger's context).
///
/// Phase 1c measured this gate on Layer 1's [`CityThreat::lost`] (in peril at 7.6% or more, or
/// besieged: as often as this one) and did not keep it: a little better as an alarm at the same
/// rate on fresh seeds, but at its firings the cities it added were lost as often with the
/// defenders it sent, the cities it dropped a little more often, its games lost more cities, and
/// its games took 1.9 times the CPU (docs/AI_LOG.md, "The peril gate on Layer 1's `lost`").
///
/// With telemetry on and a threat in sight, records the ledger's `peril` (in peril says the city
/// is lost) and the rules' forecast of the same question beside it (`predict::holds2`).
pub fn peril(g: &Game, cache: Option<&Cache>, flood: &mut Flood, p: PlayerId, c: CityId, civ_war: bool) -> Option<(PlotIdx, i32)> {
    let cp = g.city_plot(c);
    let threat = crate::production::local_threat(g, p, cp, 3);
    let defense = crate::production::garrison(g, p, cp).1 * 3 / 2;
    let peril = (threat > defense || g.city_siege_counts(c)).then(|| (cp, (threat - defense).max(1)));
    // Prediction ledger (docs/CALIBRATION.md): with a threat in sight, "in peril" says the city is
    // lost.
    if threat > 0 && g.telemetry.on() {
        let pr = Prediction::new("peril", Outcome::CityLost { city: c }, crate::predict::CITY_LOST_HORIZON, if threat > defense { 100 } else { 0 });
        g.tel_prediction(p, pr.score((threat - defense) as i64).per_answer(), || {
            Obj::new().i("threat", threat as i64).i("defense", defense as i64).b("civ_war", civ_war).b("capital", g.city_is_capital(c)).end()
        });
        // The rules' forecast of the same question (`forecast::holds`), recorded beside it.
        crate::predict::holds2(g, cache, flood, p, c, threat > defense, threat, defense);
    }
    peril
}

/// Does the garrison of our city on `plot` hold the barbarians it sees, so that a raider in sight
/// adds no defender to its quota (`production::decide`, `governor::garrison_need`,
/// `production::second_defender_wanted`)? Units trained are kept (`finance::disband_military`),
/// so the question is asked of an interior city when one more defender would cost gold: at war
/// with the barbarians, the visible threat within 3 plots (`threat`, `production::local_threat`)
/// no more than the garrison's defense (`defense`), nothing in sight included; no unit of a
/// civilization at war with us within 3 plots; no city of another civilization within 8 plots; no
/// free unit slot left. Then a raider in sight adds no defender to the city's quota: under More
/// Naval AI's rule a defender trained against a raider the garrison holds is kept and paid for
/// long after the raider has gone (docs/AI_LOG.md, "More Naval AI's disband rule"). A border city
/// keeps the reactive defender: the defenders trained against raiders are also the ones that hold
/// it when a neighbour attacks (the same rule in every city lost civ cities to rivals). While units
/// are free a defender costs nothing to keep. Lairs still count, and so do the barbarians of a
/// civilization at peace with them (the Clan of Embers' garrison term, docs/AI_LOG.md, "Allied
/// barbarians no longer counted as a threat").
/// Phase 1c: `lost` under a bar.
pub(crate) fn garrison_holds(g: &Game, p: PlayerId, plot: PlotIdx, threat: i32, defense: i32) -> bool {
    let held = garrison_holds_answer(g, p, plot, threat, defense);
    // Prediction ledger (docs/CALIBRATION.md): with a threat in sight, "holds" says the city is
    // not lost.
    if threat > 0 && g.telemetry.on() {
        if let Some(c) = g.map.plots[plot].plot_city.filter(|&c| g.cities[c].owner == p) {
            let pr = Prediction::new("garrison_holds", Outcome::CityLost { city: c }, crate::predict::CITY_LOST_HORIZON, if held { 0 } else { 100 });
            g.tel_prediction(p, pr.score((defense - threat) as i64).acted(held).per_answer(), || {
                Obj::new()
                    .i("threat", threat as i64)
                    .i("defense", defense as i64)
                    .b("barb_war", g.at_war(g.players[p].team, g.barbarian_team()))
                    .b("unit_costs", crate::economy::marginal_unit_cost_x100(g, p, true) > 0)
                    .b("civ_enemy_near", civ_enemy_near(g, p, plot, 3))
                    .b("rival_city_near", rival_city_near(g, p, plot, 8))
                    .b("capital", g.city_is_capital(c))
                    .end()
            });
        }
    }
    held
}

/// [`garrison_holds`]'s answer, not recorded.
pub(crate) fn garrison_holds_answer(g: &Game, p: PlayerId, plot: PlotIdx, threat: i32, defense: i32) -> bool {
    g.at_war(g.players[p].team, g.barbarian_team())
        && threat <= defense
        && crate::economy::marginal_unit_cost_x100(g, p, true) > 0
        && !civ_enemy_near(g, p, plot, 3)
        && !rival_city_near(g, p, plot, 8)
}

/// A unit of a civilization we are at war with within `range` plots, fog included
/// ([`crate::view::known_threat`]).
fn civ_enemy_near(g: &Game, p: PlayerId, plot: PlotIdx, range: i32) -> bool {
    let team = g.players[p].team;
    let barb = g.barbarian_team();
    let (x, y) = g.map.xy(plot);
    for dx in -range..=range {
        for dy in -range..=range {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            if g.map.plots[q].units.iter().any(|&u| {
                let t = g.players[g.units[u].owner].team;
                t != team && t != barb && g.at_war(team, t) && crate::view::known_threat(g, p, u)
            }) {
                return true;
            }
        }
    }
    false
}

/// A city of another civilization (not a vassal of ours, not the barbarians) that we have seen,
/// within `range` plots: a border city.
fn rival_city_near(g: &Game, p: PlayerId, plot: PlotIdx, range: i32) -> bool {
    let team = g.players[p].team;
    let (x, y) = g.map.xy(plot);
    g.player_ids().any(|o| {
        let t = g.players[o].team;
        t != team
            && !g.player_is_barbarian(o)
            && g.players[o].alive
            && !g.teams[t].vassal[team]
            && g.players[o].cities.iter().any(|&c| {
                let city = &g.cities[c];
                g.plot_distance(x, y, city.x, city.y) <= range && g.map.plots[g.city_plot(c)].revealed[team]
            })
    })
}

/// Strength in the city against the enemy's within two plots, percent ([`sortie_ok`]).
const SORTIE_EDGE: i64 = 175;

/// May defender `u` of our city on `plot` attack out of it (a sortie, `units.rs`: a defender beyond
/// its city's quota; More Naval AI's `AI_leaveAttack(1, 70, 175)`)? Always under investment, and
/// with no visible enemy next to the city; else our units' defense power there must be at least
/// [`SORTIE_EDGE`] percent of the attack power of the enemy units within two plots, fog included
/// ([`crate::view::known_threat`]).
/// Phase 1c: `lost_without(c, [u])` under a bar.
pub fn sortie_ok(g: &Game, p: PlayerId, plot: PlotIdx, u: UnitId) -> bool {
    // Under investment the caller may take a locally winning attack even at the garrison quota.
    if g.map.plots[plot].plot_city.is_some_and(|c| g.cities[c].owner == p && g.city_siege_counts(c)) { return true; }
    let team = g.players[p].team;
    let (x, y) = g.map.xy(plot);
    // Nothing next to the city to attack: nothing to hold back.
    if !(0..DirectionType::NUM).filter_map(|dir| g.plot_direction(x, y, DirectionType::from_usize(dir))).any(|q| g.plot_is_visible_enemy_unit_for_unit(q, u)) {
        return true;
    }
    // (As in C++, the sortie unit counts: the strength in the city as it stands. The defenders
    // the city's quota wants stay whatever happens.)
    let ours: i64 = g.map.plots[plot].units.iter().filter(|&&o| g.units[o].owner == p).map(|&o| defense_power(g, o) as i64).sum();
    let mut theirs = 0i64;
    for dx in -2..=2 {
        for dy in -2..=2 {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            for &e in &g.map.plots[q].units {
                let et = g.unit_get_team(e);
                if et != team && g.at_war(team, et) && crate::view::known_threat(g, p, e) {
                    theirs += attack_power(g, e) as i64;
                }
            }
        }
    }
    let ok = ours * 100 >= theirs * SORTIE_EDGE;
    // Prediction ledger (docs/CALIBRATION.md): "may sortie" says the city is not lost.
    if g.telemetry.on() {
        if let Some(c) = g.map.plots[plot].plot_city.filter(|&c| g.cities[c].owner == p) {
            let pr = Prediction::new("sortie", Outcome::CityLost { city: c }, crate::predict::SORTIE_HORIZON, if ok { 0 } else { 100 });
            g.tel_prediction(p, pr.score(ours * 100 - theirs * SORTIE_EDGE).acted(ok).per_answer(), || Obj::new().i("ours", ours).i("theirs", theirs).end());
        }
    }
    if !ok {
        crate::trace!(g, p, "sortie held at {:?}: ours {} against {}", g.map.xy(plot), ours, theirs);
        g.tel_decision(p, "military", "sortie_held", "rival_defense", 1, String::new);
    }
    ok
}

/// Is a city's garrison missing or overwhelmed, so that the city switches to a defender: a city
/// run by hand drops the muster picks leading its queue and, under a threat, its build
/// (`production::emergency`, with the threat within 2 plots); a governed city drops its empire
/// orders (`governor::yield_to_defense`, within 3)? No defender (`defenders`, `defense` and
/// `soldiers` as `production::garrison` counts them); or, with a threat in sight (`threat`,
/// `production::local_threat`), no soldier beside the city's guards against a threat of at least
/// half their defense (guards cannot heal while besieged), or the threat above 1.5 times the
/// defense (fortified defenders fight at about 1.5 times their strength).
/// Phase 1c measured it, the ladder's and the governor's garrison steps with it, on Layer 1's
/// `lost` at a bar with the eta against the turns to train ([`defence`]) and did not keep it: at
/// its firings it lost as many cities, for more production and more CPU (docs/AI_LOG.md, "The
/// defence step on Layer 1's `lost`").
pub fn garrison_endangered(defenders: i32, defense: i32, soldiers: i32, threat: i32) -> bool {
    let guards_exposed = threat > 0 && soldiers == 0 && threat * 2 >= defense;
    defenders == 0 || guards_exposed || threat > 0 && defense * 3 / 2 < threat
}
