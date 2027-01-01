//! Layer 3a of the AI (docs/AI_ARCHITECTURE.md, section 6): the military allocator. It collects
//! section 6.1's jobs and the groups that can fill them, and assigns the groups (section 6.2); the
//! executors of Phase 3a (`military::JobKind`) carry the assignments out.
//!
//! Phase 3b's first piece is the job the counts pointed to first: a city of ours in danger,
//! defended with units from elsewhere ([`Job::DefendCity`]). The main operation stays today's
//! single operation (`campaign.rs`): its stacks past gathering are not offered here (section 6.2,
//! step 6), its gathering ones are, as today's `DefendCity` link takes them.
//!
//! Its second job is the siege ([`Job::RelieveSiege`], [`relieve`]; docs/AI_LOG.md, "Siege
//! relief"): a city of ours with a besieger next to it ([`besiegers`]) takes the
//! stacks standing in it and the nearest groups offered that stand in it within
//! [`RELIEF_TURNS`], until our soldiers there have [`RELIEF_FORCE_PCT`] of the besiegers' force,
//! and nothing when everything in reach has less than [`RELIEF_MIN_PCT`] of it. It is made
//! before the alarm's jobs and lasts while a besieger stands: Layer 1's forecast looks
//! `forecast::HOLD_STRIKE_TURNS` ahead and was silent on three siege turns in four, while a
//! barbarian siege that takes a city lasts a median 5 turns. In the city the stacks attack out
//! by the forecast of their plot's pool (`military::attack_adjacent`, one link before the job).
//!
//! The groups the plan sends go one link ahead of the peril rule (`military::defend_city`), which
//! then sends the other stacks as before: the plan decides for its groups, and the peril rule does
//! not decide for them again. It does not hold stacks back from a city on Layer 1's read: a
//! version that replaced the peril rule for the cities it priced (no other stack sent to a city it
//! filled, nor a group it priced with no gain) lost cities to bands it could not see, which come
//! in waves past the forecast's turns (docs/AI_LOG.md, "The military allocator's defence job,
//! bounded").
//!
//! - **The job.** Each city of ours whose Layer 1 `lost` (the garrison as it stands,
//!   `oracle::lost_with`) is at or above [`BAR`]. Only a city a hostile stack can strike within
//!   `forecast::HOLD_STRIKE_TURNS` can be one (a struck city: below that the approach alone reads
//!   under the bar), so every job has a battle forecast to price units against.
//! - **The groups offered** ([`Source`]): field stacks not in an operation past gathering, and
//!   the soldiers of a city of ours beyond its last soldier, none of them standing in a struck
//!   city (whose own price they change; section 6.2, step 1). Each with the turn its slowest
//!   fighter stands in the city (`reach::Flood::arrival`); only those there within the forecast's
//!   turns count (a unit that comes later changes nothing Layer 1 sees).
//! - **The price** (section 6.2, step 2): the screen first (arrival, then defense power), and
//!   the forecast only for a struck city with a group offered. The alarm first, at its cost
//!   bound (`oracle::lost_reaches`, the garrison as it stands, stopping at the bar): `lost` at
//!   [`BAR`] and at least [`MIN_GAIN`] over the floor no defence lowers (`lost_with` is never
//!   under it, so below that no group can be worth its move). Then only the few prefixes that
//!   matter: `lost_with` all of them first; when they lower `lost` by less than [`MIN_GAIN`] the
//!   job is left (nothing in reach changes the outcome); otherwise the shortest of a few prefixes
//!   whose `lost_with` reaches the job's bar ([`BAR`], or [`FILL_MARGIN`] over the floor), else
//!   all of them.
//! - **Continuity** (section 6.2, step 3): assignments are kept by unit, so a group that splits
//!   (a heal split, `military::heal`) keeps its units' job; a group whose saved mission guards
//!   the job's city (`MISSIONAI_GUARD_CITY`, its plot) is tried first.
//!
//! The plan is a pure function of `Game`, made on the first call of a player's turn
//! (`Ai::play_turn`): a game resumed mid-turn recognises that call the same way, and on a later
//! call the units sent are already on their way (section 6.3).
//!
//! The executors (`military::JobKind::DefendCity` for a stack, `units::garrison_unit` for a
//! soldier) walk the group to the city or hold it there, its mission `MISSIONAI_GUARD_CITY` on the
//! city; a group sent decides again even while it walks under an order (`units::play`).
//!
//! With telemetry on, each struck city at the alarm records a `decision` `alloc` with its price
//! and the units of ours in reach by where they stood, offered or not (the instrument of
//! docs/AI_LOG.md, "The military allocator's defence job").

use std::collections::{BTreeMap, BTreeSet};

use ffh_core::engagement::ForecastCopies;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::telemetry::Obj;
use ffh_data::*;

use crate::oracle::LostWith;
use crate::units::{alive, hold, move_to};
use crate::view::View;

/// A city is in danger at this Layer 1 `lost` (per mille, the garrison as it stands): the defence
/// step's bar (`oracle::DEFENCE_LOST`), fitted to fire as often as today's emergency switch.
pub const BAR: i32 = crate::oracle::DEFENCE_LOST;
/// A job is filled once `lost_with` is under its bar: [`BAR`], or this much over the floor no
/// defence lowers (`LostWith::floor`: a civilization's stack next to the city reads 124 at a fall
/// of 0).
pub const FILL_MARGIN: i32 = 16;
/// The units in reach must lower `lost` by this much (per mille) for the job to take them.
pub const MIN_GAIN: i32 = 16;
/// The runs of the allocator's forecasts (`oracle::DEFENCE_RUNS`, the screening runs of 4.7).
pub const RUNS: i32 = crate::oracle::DEFENCE_RUNS;
/// Groups farther than this many plots (step distance) from the city are not flooded.
pub const SCREEN_PLOTS: i32 = 10;
/// The groups a job's forecast takes at most (the nearest first).
pub const MAX_GROUPS: usize = 6;

/// A besieged city of ours draws the groups that can stand in it within this many turns (the
/// barbarians' sieges that take a city last a median 6 turns: docs/AI_LOG.md, "Siege relief").
pub const RELIEF_TURNS: i32 = 5;
/// It draws them until our soldiers in it and on their way have this many percent of the
/// besiegers' force (the rules' `crusade_unit_force` on both sides).
pub const RELIEF_FORCE_PCT: i32 = 200;
/// Below this many percent with everything in reach nothing is sent: at the forks of 212
/// barbarian sieges, groups sent with less than the besiegers' force saved no city (19% lost
/// without them, 21% with), and with it or more halved the falls (docs/AI_LOG.md, "Siege relief").
pub const RELIEF_MIN_PCT: i32 = 100;

/// A job of section 6.1 the allocator fills.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// A city of ours at Layer 1's alarm, defended with units from elsewhere.
    DefendCity(CityId),
    /// A besieged city of ours ([`besiegers`]), relieved with units from elsewhere
    /// until the besiegers are gone.
    RelieveSiege(CityId),
}

impl Job {
    pub fn city(self) -> CityId {
        match self {
            Job::DefendCity(c) | Job::RelieveSiege(c) => c,
        }
    }
}

/// Where a group in reach of a job stood when the plan was made: what it was doing.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// A field stack in no operation (offered).
    Field,
    /// A field stack of an operation still gathering (offered).
    OpGather,
    /// Soldiers of a city of ours no hostile stack can strike within the forecast's turns (Layer
    /// 1's price of that city does not change without them), beyond its last soldier (offered).
    GarrisonSpare,
    /// A field stack of an operation past gathering (not offered: section 6.2, step 6).
    OpMoving,
    /// The last soldier of such a city (not offered).
    GarrisonLast,
    /// Soldiers walking (not offered: they go to the city that needs them, `units.rs`).
    GarrisonWalking,
    /// A stack or soldiers standing in another city of ours a hostile stack can strike within the
    /// forecast's turns: its own price would change without them (not offered).
    InStruckCity,
    /// Anything else that fights (casters, explorers, heroes moving alone; not offered).
    Other,
}

impl Source {
    fn offered(self) -> bool {
        matches!(self, Source::Field | Source::OpGather | Source::GarrisonSpare)
    }

    fn name(self) -> &'static str {
        match self {
            Source::Field => "field",
            Source::OpGather => "op_gather",
            Source::GarrisonSpare => "garrison_spare",
            Source::OpMoving => "op_moving",
            Source::GarrisonLast => "garrison_last",
            Source::GarrisonWalking => "garrison_walking",
            Source::InStruckCity => "in_struck_city",
            Source::Other => "other",
        }
    }
}

/// A group of ours that can stand in a job's city in time.
#[derive(Clone, Debug)]
struct Cand {
    grp: GroupId,
    /// Its fighters (what the forecast adds).
    units: Vec<UnitId>,
    turns: i32,
    source: Source,
    power: i32,
    /// Its saved mission guards this city.
    tagged: bool,
    /// Soldiers of a city of ours: that city and its soldiers (their last one stays).
    from: Option<(CityId, i32)>,
    /// Where it stood (the instrument).
    at: PlotIdx,
}

/// A job as the plan filled it.
#[derive(Clone, Debug)]
pub struct Filled {
    pub job: Job,
    pub plot: PlotIdx,
    pub price: LostWith,
    /// The groups sent (their fighters).
    pub units: Vec<UnitId>,
}

/// The turn's plan ([`plan`]).
#[derive(Default)]
pub struct Plan {
    pub built: bool,
    pub jobs: Vec<Filled>,
    /// The job of each unit sent (an index into `jobs`).
    pub of_unit: BTreeMap<UnitId, usize>,
}

impl Plan {

    /// The job a group's units were sent to: its head's, else any of its units'.
    pub fn job_of(&self, g: &Game, grp: GroupId) -> Option<&Filled> {
        let units = &g.groups[grp].units;
        let head = g.group_get_head_unit(grp);
        head.and_then(|h| self.of_unit.get(&h)).or_else(|| units.iter().find_map(|u| self.of_unit.get(u))).map(|&i| &self.jobs[i])
    }
}

/// A fighter of ours that can defend a city: a land unit that fights and can defend, not a city
/// guard (guards never leave their city) nor a caravan.
fn defender(g: &Game, u: UnitId) -> bool {
    g.units.contains(u)
        && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND
        && g.d.units[g.units[u].unit_type].fights()
        && g.unit_can_defend(u, None)
        && !g.unit_is_city_guard(u)
        && !g.unit_is_caravan(u)
}

/// A garrison unit (its AI type is a city defender's).
fn garrison_ai(g: &Game, u: UnitId) -> bool {
    let unit = &g.units[u];
    let ai = unit.ai_type.or(g.d.units[unit.unit_type].default_unit_ai_type);
    matches!(ai, Some(UnitAIType::UNITAI_CITY_DEFENSE | UnitAIType::UNITAI_CITY_COUNTER | UnitAIType::UNITAI_CITY_SPECIAL))
}

/// Make the turn's plan for `v.p` (module comment). Called on the first call of a player's turn,
/// after the operations (`campaign::plan`); the cost instrument (`FFH_THREAT_COST=alloc ffh
/// bench`, `ffh-cli`'s `threat_cost.rs`) makes it again on a view of its own, carried out by
/// nobody.
pub fn plan(g: &Game, v: &mut View) {
    if v.alloc.built {
        return;
    }
    v.alloc.built = true;
    let p = v.p;
    if v.barbarian || g.players[p].cities.is_empty() {
        return;
    }
    let a = crate::threat::Approach::of(g, &mut v.flood, p);
    let cities: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| g.cities.contains(c)).collect();
    // The cities a hostile stack can strike within the forecast's turns: only their ceiling
    // reaches the bar (`LostWith::ceiling`).
    let struck: Vec<CityId> = cities.iter().copied().filter(|&c| crate::oracle::lost_bounds(g, &a, c).ceiling >= BAR).collect();
    let mut taken: BTreeSet<GroupId> = BTreeSet::new();
    // The soldiers the jobs before drew from each city of ours: its last soldier stays across the
    // jobs too (each job's candidates counted only their own draws).
    let mut sent: BTreeMap<CityId, i32> = BTreeMap::new();
    // The sieges first: a besieger next to a city is a fact, the alarm an estimate.
    relieve(g, v, &cities, &struck, &mut taken, &mut sent);
    if struck.is_empty() {
        return;
    }
    let copies = ForecastCopies::new(g);
    let tel = g.telemetry.on();
    // Each struck city's groups in reach, and its price with the offered ones: forecast only where
    // a group is offered (the screen first, section 6.2 step 2), or for the instrument. A city
    // under the bar is no job.
    let mut alarms: Vec<(CityId, PlotIdx, LostWith, Vec<Cand>, Vec<GroupId>)> = Vec::new();
    for &c in &struck {
        let cp = g.city_plot(c);
        let cands = candidates(g, p, &v.campaign, &mut v.flood, cp, &struck, tel, crate::forecast::HOLD_STRIKE_TURNS, false);
        let first: Vec<&Cand> = cands.iter().filter(|x| x.source.offered()).take(MAX_GROUPS).collect();
        if first.is_empty() && !tel {
            continue;
        }
        // The alarm first, at its cost bound (`oracle::lost_reaches`): `lost` at the bar, and
        // far enough over the floor no defence lowers for a gain to be possible (`lost_with` is
        // never under the floor). The instrument prices every struck city.
        let floor = crate::oracle::lost_bounds(g, &a, c).floor;
        let alarm = BAR.max(floor + MIN_GAIN);
        if !tel && !crate::oracle::lost_reaches(g, Some(&v.forecasts), &copies, &mut v.flood, &a, c, alarm, RUNS) {
            continue;
        }
        let offered: Vec<(UnitId, i32)> = first.iter().flat_map(|x| x.units.iter().map(|&u| (u, x.turns))).collect();
        let price = crate::oracle::lost_with(g, Some(&v.forecasts), &copies, &mut v.flood, &a, c, &offered, RUNS);
        if price.lost < alarm {
            continue;
        }
        let mut first: Vec<GroupId> = first.iter().map(|x| x.grp).collect();
        first.sort();
        alarms.push((c, cp, price, cands, first));
    }
    // The survival jobs, the city most likely lost first.
    alarms.sort_by_key(|(c, _, price, _, _)| (std::cmp::Reverse(price.lost), *c));
    for (c, cp, price, cands, first) in alarms {
        let mut room: BTreeMap<CityId, i32> = BTreeMap::new();
        let mut offered: Vec<&Cand> = Vec::new();
        for x in cands.iter().filter(|x| x.source.offered() && !taken.contains(&x.grp)) {
            if let (Source::GarrisonSpare, Some((o, soldiers))) = (x.source, x.from) {
                let r = room.entry(o).or_insert_with(|| soldiers - crate::grand_plan::soldiers_kept(g, o) - sent.get(&o).copied().unwrap_or(0));
                if *r < x.units.len() as i32 {
                    continue;
                }
                *r -= x.units.len() as i32;
            }
            offered.push(x);
        }
        offered.sort_by_key(|x| (!x.tagged, x.turns, std::cmp::Reverse(x.power), x.grp));
        offered.truncate(MAX_GROUPS);
        let with = |k: usize| -> Vec<(UnitId, i32)> { offered[..k].iter().flat_map(|x| x.units.iter().map(|&u| (u, x.turns))).collect() };
        // All of them: the price of the first pass, unless the groups differ (an earlier job took
        // some).
        let same = {
            let mut now: Vec<GroupId> = offered.iter().map(|x| x.grp).collect();
            now.sort();
            now == first
        };
        let full = if same { price } else { crate::oracle::lost_with(g, Some(&v.forecasts), &copies, &mut v.flood, &a, c, &with(offered.len()), RUNS) };
        let bar = BAR.max(price.floor + FILL_MARGIN);
        let mut chosen: Option<(usize, LostWith)> = None;
        let why = if offered.is_empty() {
            "none_in_reach"
        } else if price.lost - full.lost_with < MIN_GAIN {
            "no_gain"
        } else {
            // The shortest of a few prefixes that reaches the bar, else all of them.
            let n = offered.len();
            let mut tries: Vec<usize> = vec![1, n.div_ceil(2)];
            tries.retain(|&k| k < n);
            tries.dedup();
            for k in tries {
                let lw = crate::oracle::lost_with(g, Some(&v.forecasts), &copies, &mut v.flood, &a, c, &with(k), RUNS);
                if lw.lost_with < bar {
                    chosen = Some((k, lw));
                    break;
                }
            }
            let (k, lw) = chosen.unwrap_or((n, full));
            chosen = Some((k, lw));
            if lw.lost_with < bar {
                "filled"
            } else {
                "short"
            }
        };
        let units: Vec<UnitId> = chosen.map(|(k, _)| offered[..k].iter().flat_map(|x| x.units.iter().copied()).collect()).unwrap_or_default();
        if let Some((k, _)) = chosen {
            taken.extend(offered[..k].iter().map(|x| x.grp));
            for x in &offered[..k] {
                if let (Source::GarrisonSpare, Some((o, _))) = (x.source, x.from) {
                    *sent.entry(o).or_insert(0) += x.units.len() as i32;
                }
            }
        }
        // The instrument: the price, the units in reach by where they stood, and with all of them.
        if tel {
            let all: Vec<(UnitId, i32)> = cands.iter().flat_map(|x| x.units.iter().map(|&u| (u, x.turns))).collect();
            let everyone = if all.len() > full_len(&offered) { Some(crate::oracle::lost_with(g, Some(&v.forecasts), &copies, &mut v.flood, &a, c, &all, RUNS)) } else { None };
            let chosen_lw = chosen.map_or(price.lost, |(_, lw)| lw.lost_with);
            g.tel_decision(p, "alloc", "defend", why, units.len() as i64, || {
                let mut by: BTreeMap<&'static str, (i32, i32)> = BTreeMap::new();
                for x in &cands {
                    let e = by.entry(x.source.name()).or_insert((0, 0));
                    e.0 += x.units.len() as i32;
                    e.1 += x.power;
                }
                let by = by.iter().map(|(k, (n, pw))| format!("\"{k}\":[{n},{pw}]")).collect::<Vec<_>>().join(",");
                let (x, y) = (g.cities[c].x, g.cities[c].y);
                Obj::new()
                    .i("city", c.0 as i64)
                    .i("x", x as i64)
                    .i("y", y as i64)
                    .i("eta", price.eta.map_or(-1, |e| e as i64))
                    .i("floor", price.floor as i64)
                    .i("ceiling", price.ceiling as i64)
                    .i("lost", price.lost as i64)
                    .i("lost_with_offered", full.lost_with as i64)
                    .i("lost_with_chosen", chosen_lw as i64)
                    .i("lost_with_all", everyone.map_or(full.lost_with, |e| e.lost_with) as i64)
                    .i("offered_groups", offered.len() as i64)
                    .i("chosen_groups", chosen.map_or(0, |(k, _)| k) as i64)
                    .b("besieged", g.city_siege_counts(c))
                    .i("pop", g.cities[c].population as i64)
                    .raw("by", &format!("{{{by}}}"))
                    .raw("chosen", &format!("[{}]", offered[..chosen.map_or(0, |(k, _)| k)].iter().map(|x| { let (ax, ay) = g.map.xy(x.at); format!("[{},{},\"{}\",{ax},{ay}]", x.units.len(), x.turns, x.source.name()) }).collect::<Vec<_>>().join(",")))
                    .end()
            });
        }
        if units.is_empty() {
            continue;
        }
        let i = v.alloc.jobs.len();
        for &u in &units {
            v.alloc.of_unit.insert(u, i);
        }
        v.alloc.jobs.push(Filled { job: Job::DefendCity(c), plot: cp, price: chosen.map_or(price, |(_, lw)| lw), units });
    }
}

/// The rules' force of a unit (`crusade_unit_force`: its rating scaled by its hit points).
fn force(g: &Game, units: &[UnitId]) -> i32 {
    units.iter().map(|&u| g.crusade_unit_force(u)).sum()
}

/// The units beside our city `c` that may attack it: the rules' `city_besiegers` but wild animals, which
/// enter no owned land, not even to attack. (A pride on a den beside a city held a dozen soldiers in it
/// for 90 turns.)
pub(crate) fn besiegers(g: &Game, c: CityId) -> Vec<UnitId> {
    g.city_besiegers(c).into_iter().filter(|&u| !g.unit_is_wild_animal(u)).collect()
}

/// The relief jobs ([`Job::RelieveSiege`]): each besieged city of ours, the one with the most
/// besiegers first, takes the stacks standing in it and the nearest groups offered that stand in
/// it within [`RELIEF_TURNS`], until our soldiers there have [`RELIEF_FORCE_PCT`] of the
/// besiegers' force. A stack in the city attacks out when the forecast of its plot's pool says
/// so (`military::attack_adjacent`, one link before the job), a soldier by its sortie; the job
/// gathers the force that makes that forecast pass, and lasts while a besieger stands.
fn relieve(g: &Game, v: &mut View, cities: &[CityId], struck: &[CityId], taken: &mut BTreeSet<GroupId>, sent: &mut BTreeMap<CityId, i32>) {
    let p = v.p;
    let mut sieges: Vec<(CityId, i32)> = cities.iter().filter_map(|&c| Some((c, force(g, &besiegers(g, c)))).filter(|&(_, f)| f > 0)).collect();
    if sieges.is_empty() {
        return;
    }
    sieges.sort_by_key(|&(c, f)| (std::cmp::Reverse(f), c));
    // A group in another besieged or struck city is not offered: it has its own city to hold.
    let mut held: Vec<CityId> = struck.to_vec();
    held.extend(sieges.iter().map(|&(c, _)| c));
    let tel = g.telemetry.on();
    // The groups with business elsewhere: an operation's past gathering, a raiding party, the seal squad.
    // They are only passing through a city they stand in.
    let raiding = crate::raid_wars::groups_out(g, p);
    let leaves = |ops: &crate::campaign::Plan, grp: GroupId| ops.op_of(grp).is_some_and(|i| ops.ops[i].phase != crate::campaign::Phase::Gather) || raiding.contains(&grp) || crate::doom_sites::is_squad(g, grp);
    for &(c, enemy) in &sieges {
        let cp = g.city_plot(c);
        let others: Vec<CityId> = held.iter().copied().filter(|&o| o != c).collect();
        let cands = candidates(g, p, &v.campaign, &mut v.flood, cp, &others, false, RELIEF_TURNS, true);
        // Its soldiers that are not a stack's (a stack in the city is a candidate at 0 turns), nor about
        // to march off.
        let in_stacks: BTreeSet<UnitId> = cands.iter().filter(|x| x.at == cp).flat_map(|x| x.units.iter().copied()).collect();
        let inside: Vec<UnitId> = g.map.plots[cp].units.iter().copied().filter(|&u| g.units[u].owner == p && defender(g, u) && !in_stacks.contains(&u) && !g.units[u].group.is_some_and(|grp| leaves(&v.campaign, grp))).collect();
        let need = enemy * RELIEF_FORCE_PCT / 100;
        let mut have = force(g, &inside);
        let mut room: BTreeMap<CityId, i32> = BTreeMap::new();
        let mut offered: Vec<&Cand> = Vec::new();
        for x in cands.iter().filter(|x| x.source.offered() && !taken.contains(&x.grp)) {
            if let (Source::GarrisonSpare, Some((o, soldiers))) = (x.source, x.from) {
                let r = room.entry(o).or_insert_with(|| soldiers - crate::grand_plan::soldiers_kept(g, o) - sent.get(&o).copied().unwrap_or(0));
                if *r < x.units.len() as i32 {
                    continue;
                }
                *r -= x.units.len() as i32;
            }
            offered.push(x);
        }
        let reach: i32 = have + offered.iter().map(|x| force(g, &x.units)).sum::<i32>();
        let mut chosen: Vec<&Cand> = Vec::new();
        let why = if have >= need {
            "enough"
        } else if offered.is_empty() {
            "none_in_reach"
        } else if reach < enemy * RELIEF_MIN_PCT / 100 {
            "outmatched"
        } else {
            for x in &offered {
                if have >= need {
                    break;
                }
                have += force(g, &x.units);
                chosen.push(x);
            }
            if have >= need {
                "filled"
            } else {
                "short"
            }
        };
        if tel {
            let (n_units, far) = (chosen.iter().map(|x| x.units.len()).sum::<usize>(), chosen.iter().map(|x| x.turns).max().unwrap_or(0));
            g.tel_decision(p, "alloc", "relieve", why, n_units as i64, || {
                let (x, y) = (g.cities[c].x, g.cities[c].y);
                Obj::new()
                    .i("city", c.0 as i64)
                    .i("x", x as i64)
                    .i("y", y as i64)
                    .i("enemy", enemy as i64)
                    .b("barb", besiegers(g, c).iter().all(|&u| g.player_is_barbarian(g.units[u].owner)))
                    .i("here", force(g, &g.map.plots[cp].units.iter().copied().filter(|&u| g.units[u].owner == p && defender(g, u)).collect::<Vec<_>>()) as i64)
                    .i("inside", force(g, &inside) as i64)
                    .i("have", have as i64)
                    .i("reach", reach as i64)
                    .i("offered_groups", offered.len() as i64)
                    .i("chosen_groups", chosen.len() as i64)
                    .i("far", far as i64)
                    .b("invested", g.city_siege_counts(c))
                    .raw("chosen", &format!("[{}]", chosen.iter().map(|x| { let (ax, ay) = g.map.xy(x.at); format!("[{},{},\"{}\",{ax},{ay}]", x.units.len(), x.turns, x.source.name()) }).collect::<Vec<_>>().join(",")))
                    .end()
            });
        }
        if chosen.is_empty() {
            continue;
        }
        let units: Vec<UnitId> = chosen.iter().flat_map(|x| x.units.iter().copied()).collect();
        taken.extend(chosen.iter().map(|x| x.grp));
        for x in &chosen {
            if let (Source::GarrisonSpare, Some((o, _))) = (x.source, x.from) {
                *sent.entry(o).or_insert(0) += x.units.len() as i32;
            }
        }
        let i = v.alloc.jobs.len();
        for &u in &units {
            v.alloc.of_unit.insert(u, i);
        }
        v.alloc.jobs.push(Filled { job: Job::RelieveSiege(c), plot: cp, price: LostWith::default(), units });
    }
}

fn full_len(offered: &[&Cand]) -> usize {
    offered.iter().map(|x| x.units.len()).sum()
}

/// Our groups that can stand in our city on `cp` within the forecast's turns, by where they
/// stand ([`Source`]), the nearest first: the groups offered, or with `all` every group that
/// fights (the instrument). `struck`: the cities a hostile stack can strike within the forecast's
/// turns (whose price the units in them change).
fn candidates(g: &Game, p: PlayerId, ops: &crate::campaign::Plan, flood: &mut crate::reach::Flood, cp: PlotIdx, struck: &[CityId], all: bool, max_turns: i32, with_here: bool) -> Vec<Cand> {
    let (cx, cy) = g.map.xy(cp);
    let area = g.map.plots[cp].area;
    let mut out: Vec<Cand> = Vec::new();
    // Soldiers already counted out of each city for this job (its last soldier stays; across the
    // jobs, `plan` counts them again).
    let mut drawn: BTreeMap<CityId, i32> = BTreeMap::new();
    let raiding = crate::raid_wars::groups_out(g, p);
    for &grp in &g.players[p].groups {
        let Some(head) = g.group_get_head_unit(grp) else { continue };
        if raiding.contains(&grp) || g.unit_is_cargo(head) || g.group_has_route_caravan(grp) || crate::doom_sites::is_squad(g, grp) {
            continue;
        }
        // A Held unit (the Tower of the Elements' guardians) goes nowhere, nor does its group.
        if g.groups[grp].units.iter().any(|&u| g.unit_is_held(u)) {
            continue;
        }
        let Some(at) = g.unit_plot_opt(head) else { continue };
        if at == cp && !with_here || g.map.plots[at].area != area {
            continue;
        }
        let (x, y) = g.map.xy(at);
        if g.step_distance(x, y, cx, cy) > SCREEN_PLOTS {
            continue;
        }
        // In the job's own city (`with_here`) only a stack is a candidate: its soldiers are its
        // garrison.
        if at == cp && !crate::units::plays_as_army(g, head) {
            continue;
        }
        let units: Vec<UnitId> = g.groups[grp].units.iter().copied().filter(|&u| defender(g, u)).collect();
        let Some(&slow) = units.iter().min_by_key(|&&u| (g.unit_max_moves(u), u)) else { continue };
        let city = g.map.plots[at].plot_city.filter(|&o| g.cities[o].owner == p);
        // Where it stands; a soldier in a city of ours is spare or its last once in reach.
        let garrison_in = if garrison_ai(g, head) { city } else { None };
        let source = if city.is_some_and(|o| struck.contains(&o)) {
            Source::InStruckCity
        } else if crate::units::plays_as_army(g, head) {
            match ops.op_of(grp) {
                Some(i) if ops.ops[i].phase != crate::campaign::Phase::Gather => Source::OpMoving,
                Some(_) => Source::OpGather,
                None => Source::Field,
            }
        } else if garrison_ai(g, head) {
            if city.is_none() {
                Source::GarrisonWalking
            } else {
                Source::GarrisonSpare
            }
        } else {
            Source::Other
        };
        // Only the groups offered are flooded (and all of them for the instrument).
        if !source.offered() && !all {
            continue;
        }
        let Some(turns) = (if at == cp { Some(0) } else { flood.arrival(g, slow, max_turns, cp) }) else { continue };
        let mut from = None;
        let source = match (source, garrison_in) {
            (Source::GarrisonSpare, Some(o)) => {
                let soldiers = crate::production::garrison(g, p, g.city_plot(o)).2;
                from = Some((o, soldiers));
                let d = drawn.entry(o).or_insert(0);
                if soldiers - *d - units.len() as i32 >= crate::grand_plan::soldiers_kept(g, o) {
                    *d += units.len() as i32;
                    Source::GarrisonSpare
                } else {
                    Source::GarrisonLast
                }
            }
            (s, _) => s,
        };
        let power = units.iter().map(|&u| crate::view::defense_power(g, u)).sum();
        let tagged = g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_GUARD_CITY) && g.group_ai_get_mission_ai_plot(grp) == Some(cp);
        out.push(Cand { grp, units, turns, source, power, tagged, from, at });
    }
    out.sort_by_key(|x| (x.turns, std::cmp::Reverse(x.power), x.grp));
    out
}

/// [`crate::military::JobKind::DefendCity`]'s executor for a field stack the plan sent: to the
/// city, or holding in it. True when the stack's turn went to it: not without a way there (the flood
/// that planned the relief crosses unknown land the rules may refuse).
pub fn defend(g: &mut Game, v: &mut View, grp: GroupId, here: PlotIdx) -> bool {
    let Some(job) = v.alloc.job_of(g, grp) else { return false };
    let c = job.job.city();
    let cp = job.plot;
    if !g.cities.contains(c) || g.cities[c].owner != v.p {
        return false;
    }
    if !crate::naval::has_way(g, grp, cp) {
        return false;
    }
    go(g, v, grp, here, cp, "field");
    true
}

/// The same for a garrison unit the plan drew from a city no hostile stack strikes: it counts in
/// the job city's garrison (`View::garrison`, and as arriving there while on its way).
pub fn defend_garrison(g: &mut Game, v: &mut View, grp: GroupId, here: PlotIdx) -> bool {
    let Some(job) = v.alloc.job_of(g, grp) else { return false };
    let c = job.job.city();
    let cp = job.plot;
    if !g.cities.contains(c) || g.cities[c].owner != v.p {
        return false;
    }
    if !crate::naval::has_way(g, grp, cp) {
        return false;
    }
    *v.garrison.entry(c).or_insert(0) += 1;
    if here != cp {
        *v.garrison_incoming.entry(c).or_insert(0) += 1;
    }
    go(g, v, grp, here, cp, "garrison");
    true
}

/// Walk to the job's city `cp`, or hold there, the order tagged as guarding it.
fn go(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx, cp: PlotIdx, what: &'static str) {
    let p = v.p;
    crate::trace!(g, p, "alloc: {} {:?} defends the city at {:?}", what, grp, g.map.xy(cp));
    g.tel_decision(p, "military", "alloc_defend", what, g.groups[grp].units.len() as i64, String::new);
    if here == cp {
        hold(g, grp);
    } else {
        move_to(g, grp, cp, 0);
    }
    if alive(g, grp) {
        // (The tag last: an order clears it.)
        if g.group_ready_to_move(grp, true) {
            crate::units::skip(g, grp);
        }
        g.group_ai_set_mission_ai(grp, Some(MissionAIType::MISSIONAI_GUARD_CITY), Some(cp), None);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Our city on (5, 5) without guards and one warrior in it, three enemy warriors two plots
    /// from it at war (`ex`: 7; 6 puts them next to it, a siege); three warriors of ours in the
    /// field on its other side, and a lone defender in our other city (10, 5).
    fn game() -> (Game, CityId, Vec<UnitId>, UnitId) {
        game_at(7)
    }

    pub(crate) fn game_at(ex: i32) -> (Game, CityId, Vec<UnitId>, UnitId) {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let a = g.player_init_city(p0, 5, 5, true, true);
        g.player_init_city(p0, 10, 5, true, true);
        g.player_init_city(p1, 16, 6, true, true);
        crate::testkit::remove_guards(&mut g);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        for _ in 0..3 {
            g.player_init_unit(p1, w, ex, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        g.player_init_unit(p0, w, 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let ours: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(p0, w, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let lone = g.player_init_unit(p0, w, 10, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        // The start of our turn: our units have their moves.
        for u in g.players[p0].units.clone() {
            g.units[u].moves = 0;
        }
        (g, a, ours, lone)
    }

    /// The city at the alarm takes fighters of the field stack next to it (the fewest that bring
    /// its price under the bar), priced lower with them; the last soldier of the other city stays;
    /// the plan is the same when made again.
    #[test]
    fn a_city_in_danger_takes_the_field_stack_that_lowers_its_price() {
        let (g, a, ours, lone) = game();
        let mut v = crate::view::View::new(&g, PlayerId(0));
        plan(&g, &mut v);
        let job = v.alloc.jobs.iter().find(|j| j.job == Job::DefendCity(a)).expect("a job for the city");
        assert!(job.price.lost_with < job.price.lost, "{:?}", job.price);
        assert!(!job.units.is_empty() && job.units.iter().all(|u| ours.contains(u)), "the field stack goes: {:?}", job.units);
        assert!(!v.alloc.of_unit.contains_key(&lone), "a city's last soldier stays");
        let mut again = crate::view::View::new(&g, PlayerId(0));
        plan(&g, &mut again);
        assert_eq!(again.alloc.of_unit, v.alloc.of_unit);
    }

    /// Held soldiers in the field are not sent to the city in danger: they cannot leave.
    #[test]
    fn held_soldiers_are_not_sent_to_a_city() {
        let (mut g, a, ours, _lone) = game();
        let held = g.d.t::<PromotionType>("PROMOTION_HELD");
        for &u in &ours[..2] {
            g.unit_set_has_promotion(u, held, true);
        }
        let mut v = crate::view::View::new(&g, PlayerId(0));
        let cp = g.city_plot(a);
        let sent: Vec<UnitId> = candidates(&g, PlayerId(0), &v.campaign, &mut v.flood, cp, &[a], false, crate::forecast::HOLD_STRIKE_TURNS, false).into_iter().flat_map(|x| x.units).collect();
        assert!(sent.contains(&ours[2]), "the free soldier: {sent:?}");
        assert!(ours[..2].iter().all(|u| !sent.contains(u)), "not the Held ones: {sent:?}");
    }

    /// An empty city (no guard, no soldier) next to an enemy stack is lost: Layer 1 reads it at
    /// its ceiling, and the stack next to it lowers that.
    #[test]
    fn an_empty_city_reads_lost() {
        let (mut g, a, ours, _lone) = game();
        let cp = g.city_plot(a);
        for u in g.map.plots[cp].units.clone() {
            g.unit_kill(u, false, None);
        }
        let mut v = crate::view::View::new(&g, PlayerId(0));
        plan(&g, &mut v);
        let job = v.alloc.jobs.iter().find(|j| j.job == Job::DefendCity(a)).expect("a job for the city");
        assert_eq!(job.price.lost, job.price.ceiling, "{:?}", job.price);
        assert!(!job.units.is_empty() && job.units.iter().all(|u| ours.contains(u)), "{:?}", job.units);
    }

    /// Two empty cities of ours (6, 5) and (12, 5), each with an enemy warrior two plots beyond
    /// it, and between them our city (8, 5), struck by nobody, with two soldiers: a warrior in
    /// reach of the first only and a horseman in reach of both. Each job alone counts one of
    /// them spare; between them the jobs draw one, and the city keeps its last soldier.
    #[test]
    fn a_city_keeps_its_last_soldier_across_jobs() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let a = g.player_init_city(p0, 6, 5, true, true);
        let x = g.player_init_city(p0, 8, 5, true, true);
        let b = g.player_init_city(p0, 12, 5, true, true);
        g.player_init_city(p1, 16, 8, true, true);
        crate::testkit::remove_guards(&mut g);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        let (w, h) = (g.d.t::<UnitType>("UNIT_WARRIOR"), g.d.t::<UnitType>("UNIT_HORSEMAN"));
        g.player_init_unit(p1, w, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.player_init_unit(p1, w, 14, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let slow = g.player_init_unit(p0, w, 8, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let fast = g.player_init_unit(p0, h, 8, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        for u in g.players[p0].units.clone() {
            g.units[u].moves = 0;
        }
        let mut v = crate::view::View::new(&g, p0);
        let spare = |v: &mut crate::view::View, c: CityId| -> Vec<UnitId> {
            let cp = g.city_plot(c);
            candidates(&g, p0, &v.campaign, &mut v.flood, cp, &[a, b], false, crate::forecast::HOLD_STRIKE_TURNS, false).into_iter().filter(|x| x.source == Source::GarrisonSpare).flat_map(|x| x.units).collect()
        };
        assert_eq!(spare(&mut v, a), vec![slow], "the warrior is spare for the first city");
        assert_eq!(spare(&mut v, b), vec![fast], "the horseman is spare for the second");
        let mut v = crate::view::View::new(&g, p0);
        plan(&g, &mut v);
        let drawn: Vec<UnitId> = [slow, fast].into_iter().filter(|u| v.alloc.of_unit.contains_key(u)).collect();
        assert_eq!(drawn.len(), 1, "one soldier of the city at {:?} drawn: {drawn:?}", (g.cities[x].x, g.cities[x].y));
    }

    /// A besieged city (the enemy stack next to it) takes the field stack in reach, whose force
    /// with its soldier's matches the besiegers'; its own soldier is its garrison, not a group
    /// sent, and the other city's last soldier stays.
    #[test]
    fn a_besieged_city_draws_the_stack_in_reach() {
        let (g, a, ours, lone) = game_at(6);
        let mut v = crate::view::View::new(&g, PlayerId(0));
        plan(&g, &mut v);
        let job = v.alloc.jobs.iter().find(|j| j.job == Job::RelieveSiege(a)).expect("a relief job for the city");
        let mut sent = job.units.clone();
        sent.sort();
        assert_eq!(sent, ours, "the field stack goes");
        assert!(!v.alloc.of_unit.contains_key(&lone), "a city's last soldier stays");
        assert!(!v.alloc.jobs.iter().any(|j| j.job == Job::DefendCity(a)), "its groups are not decided twice");
    }

    /// With less than the besiegers' force in reach nothing is sent to the siege.
    #[test]
    fn an_outmatched_siege_is_not_fed() {
        let (mut g, a, _ours, _lone) = game_at(6);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        for _ in 0..3 {
            g.player_init_unit(PlayerId(1), w, 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let mut v = crate::view::View::new(&g, PlayerId(0));
        plan(&g, &mut v);
        assert!(!v.alloc.jobs.iter().any(|j| j.job == Job::RelieveSiege(a)), "{:?}", v.alloc.jobs);
    }

    /// Nothing hostile in reach: no job.
    #[test]
    fn no_job_without_a_threat() {
        let (mut g, _a, _ours, _lone) = game();
        for u in g.players[PlayerId(1)].units.clone() {
            g.unit_kill(u, false, None);
        }
        let mut v = crate::view::View::new(&g, PlayerId(0));
        plan(&g, &mut v);
        assert!(v.alloc.jobs.is_empty());
    }

    /// Lions on a den beside the city besiege nothing (they enter no owned land): no stack is held for
    /// them, and the one in the city may leave it. One barbarian soldier among them does.
    #[test]
    fn wild_animals_beside_a_city_are_no_siege() {
        for soldier in [false, true] {
            let (mut g, a, ours, _lone) = game();
            for u in g.players[PlayerId(1)].units.clone() {
                g.unit_kill(u, false, None);
            }
            let barb = g.barbarian_player();
            for _ in 0..3 {
                g.player_init_unit(barb, g.d.t::<UnitType>("UNIT_LION"), 6, 5, Some(UnitAIType::UNITAI_ANIMAL), None);
            }
            if soldier {
                g.player_init_unit(barb, g.d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            }
            assert!(!g.city_besiegers(a).is_empty(), "the rules count them: the city heals nobody");
            assert_eq!(besiegers(&g, a).len(), usize::from(soldier));
            let mut v = crate::view::View::new(&g, PlayerId(0));
            plan(&g, &mut v);
            assert_eq!(v.alloc.jobs.iter().any(|j| j.job == Job::RelieveSiege(a)), soldier, "{} at ours {:?}", soldier, ours);
        }
    }

    /// A stack marching on its operation's target through a besieged city is not counted as its soldiers:
    /// the free stack near by is sent. Still gathering, the stack in the city is the one that stays.
    #[test]
    fn a_stack_passing_through_does_not_relieve_the_city() {
        use crate::campaign::{Op, Phase};
        for phase in [Phase::March, Phase::Gather] {
            let (mut g, a, free, _lone) = game_at(6);
            let p = PlayerId(0);
            let w = g.d.t::<UnitType>("UNIT_WARRIOR");
            let passing: Vec<UnitId> = (0..5).map(|_| g.player_init_unit(p, w, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
            let grp = g.units[passing[0]].group.unwrap();
            for &u in &passing {
                g.units[u].moves = 0;
                g.unit_join_group(u, Some(grp), true);
            }
            let mut v = crate::view::View::new(&g, p);
            let city = g.players[PlayerId(1)].cities[0];
            v.campaign.built = true;
            v.campaign.ops.push(Op { city, plot: g.city_plot(city), civ: true, phase, groups: vec![grp], rally: None, assembly: None, staging: None, struck: false, at_war: true, need: 1, have: 5, probe: false });
            plan(&g, &mut v);
            let job = v.alloc.jobs.iter().find(|j| j.job == Job::RelieveSiege(a)).expect("a relief job");
            let marching = phase == Phase::March;
            assert_eq!(job.units.iter().any(|u| free.contains(u)), marching, "{phase:?}: {:?}", job.units);
            assert_eq!(job.units.iter().any(|u| passing.contains(u)), !marching, "{phase:?}: {:?}", job.units);
        }
    }
}
