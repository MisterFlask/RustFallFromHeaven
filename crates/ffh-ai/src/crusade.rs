//! Crusades and allied loans (docs/CRUSADE.md, "Host behaviour", "AI decisions").
//!
//! - **The Host** (a crusade's own AI player) runs the suggested state machine, its state kept in
//!   `Crusade::ai` so saves resume it: *Muster* (gather the delivered units at a rally point: the
//!   lender's or victim's city nearest the objective) until the mustered strength reaches
//!   `muster_percent` of the pledges or the pledge deadline passes; *March* toward the current
//!   objective; *Engage* (assault the objective city and enemy units next to the army when the
//!   odds are worth it, else besiege next to it); *Recover* (heal in the nearest lender or victim
//!   city, at most `recover_turns`) when the army's average health falls below
//!   `recover_health_percent`. It never sits idle except to muster or heal; one unit garrisons
//!   each city it holds.
//! - **A civ's one decision** is how much to lend ([`pledge`]): the value of lending a strength
//!   `S` is expected spoils + goal value - expected unit losses - homeland risk - the standing a
//!   shortfall still costs, kept as separate terms ([`LendValue`]) so they can be tuned and
//!   traced. It lends in increments while the next adds value, keeping a home-defence floor;
//!   pledging the best amount or refusing outright, whichever costs less, falls out of the same
//!   maximum (refusing is the value at 0). Refusing a council costs what the rules make of it: the
//!   work of the citizens its defiance anger idles ([`refusal_anger`]) and the loyal membership. How
//!   a member votes on the resolution that would make the call reads the same value
//!   ([`council_answer`]). Pledged units are delivered on its turns ([`deliver`]): army units,
//!   strongest first, the last one the weakest that covers the rest; garrisons and a home-defence
//!   floor are kept.
//! - **Draft**: cities near our own are worth more; one on another landmass, or more than twice
//!   [`FAR_CITY`] plots from our cities, is more burden than prize and left for wealth.
//! - **Loans**: a lender accepts when payment plus goal value beat losses and risk, and counters
//!   with the gold it would need; a borrower at war with a stronger enemy asks friendly civs.

use ffh_core::crusade::loan::{LoanAnswer, LoanMission, LoanProposal, LoanTerms};
use ffh_core::crusade::{CrusadeId, CrusadeKind, HostAi, HostState, Objective, Pledge};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::TradeData;
use ffh_data::*;

use crate::military::{is_army_unit, MAX_STACK};
use crate::naval::has_way;
use crate::units::{alive, hold, move_to, push, skip};
use crate::view::View;

/// A draft city farther than this from our cities is left for wealth.
pub const FAR_CITY: i32 = 10;
/// Expected share of lent strength lost in a crusade.
const LOSS_PERCENT: i64 = 50;
/// Homeland risk of lending at peace with the target, as a percent of a war's with it: lending
/// declares none, but gives it a casus belli.
const PEACE_RISK_PERCENT: i64 = 50;
/// Share of our strength always kept home (more when the target borders us).
const HOME_FLOOR_PERCENT: i64 = 35;
/// Gold a hammer is worth here (the army's cost, a citizen's work).
const GOLD_PER_HAMMER: i64 = 2;
/// Gold value of the loyal membership of a council, which a refused call loses and a call met
/// gives back.
const MEMBERSHIP_GOLD: i64 = 150;

// ----------------------------------------------------------------------------
// Valuation
// ----------------------------------------------------------------------------

/// Gold value, in hundredths, of one strength point of `p`'s army (production cost per strength, at
/// [`GOLD_PER_HAMMER`]).
fn gold_per_strength_x100(g: &Game, p: PlayerId) -> i64 {
    let (mut cost, mut strength) = (0i64, 0i64);
    for &u in &g.players[p].units {
        if g.units.contains(u) && g.crusade_unit_lendable(u) {
            cost += g.d.units[g.units[u].unit_type].production_cost.max(0) as i64;
            strength += g.crusade_unit_force(u) as i64;
        }
    }
    if strength <= 0 {
        return 30; // (no army: 0.3 gold a strength point, 30 a strength-1 unit)
    }
    (cost * GOLD_PER_HAMMER * 100 / strength).max(10)
}

/// Military strength of team `t` (its alive players' lendable strength, which is every combat
/// land unit).
fn team_strength(g: &Game, t: TeamId) -> i64 {
    g.player_ids().filter(|&q| g.players[q].alive && g.players[q].team == t).map(|q| g.crusade_military_strength(q) as i64).sum()
}

/// Distance from `p`'s capital (or first city) to `t`'s nearest city (map max if none).
fn distance_to_team(g: &Game, p: PlayerId, t: TeamId) -> i32 {
    let Some(&home) = g.players[p].capital_city.iter().chain(g.players[p].cities.iter()).find(|&&c| g.cities.contains(c)) else {
        return g.map.max_plot_distance();
    };
    let (hx, hy) = (g.cities[home].x, g.cities[home].y);
    g.player_ids()
        .filter(|&q| g.players[q].alive && g.players[q].team == t)
        .flat_map(|q| g.players[q].cities.iter().map(|&c| g.plot_distance(hx, hy, g.cities[c].x, g.cities[c].y)))
        .min()
        .unwrap_or_else(|| g.map.max_plot_distance())
}

/// The separate terms of the value of lending a strength (gold equivalents).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct LendValue {
    pub spoils: i64,
    pub goal: i64,
    pub losses: i64,
    pub risk: i64,
    /// Standing still lost to a shortfall against the obligation (all of it at 0).
    pub standing: i64,
}

impl LendValue {
    pub fn total(&self) -> i64 {
        self.spoils + self.goal - self.losses - self.risk - self.standing
    }
}

/// What the defiance anger of one more refused call of council `vs` would cost `p`, in gold. Each city
/// the council angers gets the rules' timer of anger (`city_change_defy_resolution_anger_timer`), on top of
/// what is left of a running one after `wait` turns (when the call is settled) and of those of the calls
/// `p` has refused and that are not settled yet: every length begun is another
/// `defy_resolution_pop_anger` of unhappiness. Over the turns it lasts, the citizens it angers that were
/// content (none while the city's happiness covers it) at what one works
/// (`valuation::citizen_points`).
pub(crate) fn refusal_anger(g: &Game, p: PlayerId, vs: VoteSourceType, wait: i32) -> i64 {
    let hammer = crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_PRODUCTION.idx()] as i64 * 10;
    let step = g.d.defines.defy_resolution_pop_anger;
    let angered = |vs: VoteSourceType, c: CityId| g.vote_source_religions[vs].is_none_or(|r| g.cities[c].has_religion[r]);
    // The councils whose refusal is not settled yet.
    let pending: Vec<VoteSourceType> = g
        .crusades
        .iter()
        .filter(|c| c.calls.iter().any(|x| x.player == p && !x.settled && x.answer == Some(Pledge::Refuse)))
        .filter_map(|c| match c.kind {
            CrusadeKind::Council(s) => Some(s),
            _ => None,
        })
        .collect();
    let mut points = 0i64;
    for &c in &g.players[p].cities {
        if g.city_is_no_unhappiness(c) || !angered(vs, c) {
            continue;
        }
        let length = g.city_flat_defy_resolution_anger_length(c).max(1);
        let begun = |timer: i32| (timer.max(0) + length - 1) / length;
        let timer = g.cities[c].defy_resolution_anger_timer;
        let before = (timer - wait.max(0)).max(0) + length * pending.iter().filter(|&&s| angered(s, c)).count() as i32;
        let (base, happy, pop) = (g.city_unhappy_level(c, 0) - begun(timer) * step, g.city_happy_level(c), g.cities[c].population);
        let angry = |lengths: i32| (base + lengths * step - happy).clamp(0, pop) as i64;
        let turns: i64 = (0..before + length).map(|t| angry(begun(before + length - t)) - angry(begun(before - t))).sum();
        points += turns * crate::valuation::citizen_points(g, c, false) as i64;
    }
    points * GOLD_PER_HAMMER / hammer
}

/// A call to a crusade, made ([`call_of`]) or expected ([`council_answer`]).
struct CallTerms {
    target: TeamId,
    obligation: i32,
    /// Strength the other participants are expected to bring.
    others: i64,
    /// The council that calls, when one does, and the turns until the call is settled.
    council: Option<(VoteSourceType, i32)>,
    draft: bool,
}

/// What `p` knows about a crusade it is called to, for valuing its share.
struct Outlook {
    /// Strength the other participants are expected to bring.
    others: i64,
    /// Estimated draft pool value (the target's cities the crusade can expect to take, plus
    /// plunder).
    pool: i64,
    /// Value of the target's defeat for `p`'s own goals.
    goal: i64,
    obligation: i64,
    /// The defiance anger of a full refusal ([`refusal_anger`]); a shortfall gives its share.
    anger: i64,
    /// What a refusal loses of the council's membership, and what falling short does (a member out of
    /// favour is not taken back).
    membership: (i64, i64),
    gold_per_strength: i64,
    /// Homeland exposure per strength lent (gold per strength point x100).
    risk_per_strength: i64,
    our_strength: i64,
    at_war: bool,
    draft: bool,
}

/// The terms on which `p` is called to crusade `idx`.
fn call_of(g: &Game, p: PlayerId, idx: usize) -> CallTerms {
    let c = &g.crusades[idx];
    let others: i64 = c
        .calls
        .iter()
        .filter(|x| x.player != p)
        .map(|x| match x.answer {
            Some(Pledge::Strength(s)) => s as i64,
            Some(Pledge::Refuse) => 0,
            None => x.obligation as i64 / 2,
        })
        .sum::<i64>()
        + c.lenders.iter().filter(|l| l.player != p).map(|l| l.delivered as i64).sum::<i64>();
    CallTerms {
        target: c.target,
        obligation: c.calls.iter().find(|x| x.player == p).map_or(0, |x| x.obligation),
        others,
        council: match c.kind {
            CrusadeKind::Council(vs) => Some((vs, c.deadline_turn - g.game_turn())),
            _ => None,
        },
        draft: !matches!(c.kind, CrusadeKind::Loan { .. }),
    }
}

fn outlook(g: &Game, p: PlayerId, call: &CallTerms, plan: &crate::victory::Plan) -> Outlook {
    let target = call.target;
    let team = g.players[p].team;
    let (obligation, others) = (call.obligation as i64, call.others);
    let target_strength = team_strength(g, target).max(1);
    let cities: Vec<CityId> = g.player_ids().filter(|&q| g.players[q].alive && g.players[q].team == target).flat_map(|q| g.players[q].cities.clone()).collect();
    let city_values: i64 = cities.iter().map(|&x| g.crusade_city_value(x) as i64).sum();
    // The crusade takes a share of the target's cities that grows with the force against it.
    let force = others + obligation.max(1);
    let take_percent = (force * 50 / (target_strength * 3 / 2)).clamp(0, 50);
    let pool = city_values * take_percent / 100 + 100;
    let mut goal = 0i64;
    if g.at_war(team, target) {
        goal += 150; // we fight it anyway: a second army helps
    }
    if plan.rival.is_some_and(|(r, _)| g.players[r].team == target) {
        goal += 300; // the rival for our victory
    }
    if let Some(leader) = g.team_get_leader_id(target) {
        if crate::diplomacy::relation(g, p, leader) < 0 {
            goal += 100;
        }
    }
    let (anger, membership) = match call.council {
        Some((vs, wait)) => (refusal_anger(g, p, vs, wait), (MEMBERSHIP_GOLD, if g.players[p].loyal_member[vs] { 0 } else { MEMBERSHIP_GOLD })),
        None => (0, (0, 0)),
    };
    let our_strength = g.crusade_military_strength(p) as i64;
    let gps = gold_per_strength_x100(g, p);
    // Exposure: a close, strong target can strike what we left behind.
    let dist = distance_to_team(g, p, target) as i64;
    let max = g.map.max_plot_distance().max(1) as i64;
    let near = (100 - dist * 100 / max).max(0);
    let ratio = (target_strength * 100 / our_strength.max(1)).min(300);
    let risk_per_strength = gps * near * ratio / 100 / 100 / if g.at_war(team, target) { 3 } else { 100 / PEACE_RISK_PERCENT };
    Outlook {
        others,
        pool,
        goal,
        obligation,
        anger,
        membership,
        gold_per_strength: gps,
        risk_per_strength,
        our_strength,
        at_war: g.at_war(team, target),
        draft: call.draft,
    }
}

fn lend_value(o: &Outlook, s: i64) -> LendValue {
    let spoils = if o.draft && s > 0 { o.pool * s / (o.others + s).max(1) } else { 0 };
    // The goal value is what our part adds to the target's defeat, up to the obligation's worth.
    let goal = if o.obligation > 0 { o.goal * s.min(o.obligation) / o.obligation } else if s > 0 { o.goal / 2 } else { 0 };
    let losses = s * LOSS_PERCENT / 100 * o.gold_per_strength / 100;
    let risk = s * o.risk_per_strength / 100 + if s > 0 && !o.at_war { o.risk_per_strength * o.our_strength / 1000 } else { 0 };
    let standing = if s == 0 {
        o.anger + o.membership.0
    } else if s < o.obligation {
        o.anger * (o.obligation - s) / o.obligation + o.membership.1
    } else {
        0
    };
    LendValue { spoils, goal, losses, risk, standing }
}

/// Strength `p` may lend at most (the rest is the home-defence floor and garrisons).
fn lendable_strength(g: &Game, p: PlayerId) -> i64 {
    spare_units(g, p).iter().map(|&u| g.crusade_unit_force(u) as i64).sum()
}

/// `Controller::crusade_pledge`: the best amount to pledge, or a refusal.
pub fn pledge(g: &Game, p: PlayerId, id: CrusadeId) -> Option<Pledge> {
    let idx = g.crusade_index(id)?;
    if g.crusade_can_lend(id, p).is_err() {
        return Some(Pledge::Refuse);
    }
    let o = outlook(g, p, &call_of(g, p, idx), &crate::victory::plan(g, p));
    let max = lendable_strength(g, p);
    let (_, best) = best_pledge(&o, max);
    crate::trace!(g, p, "crusade {} pledge: obligation {} lendable {} best {} ({:?})", id.0, o.obligation, max, best, lend_value(&o, best));
    if best == 0 {
        Some(Pledge::Refuse)
    } else {
        Some(Pledge::Strength(best as i32))
    }
}

/// The best strength to lend of at most `max`, with its value (0: refuse).
fn best_pledge(o: &Outlook, max: i64) -> (i64, i64) {
    let step = (o.obligation / 4).max(100).max(max / 8);
    let mut best = (lend_value(o, 0).total(), 0i64);
    let mut s = 0;
    // Increments while the next one adds value (the value is not concave in general: keep the
    // best seen up to the floor).
    while s + step <= max {
        s += step;
        let v = lend_value(o, s).total();
        if v > best.0 {
            best = (v, s);
        }
    }
    // What the call asks, to the point: the steps pass it by, and a little short of it is no
    // call met.
    if (1..=max).contains(&o.obligation) {
        let v = lend_value(o, o.obligation).total();
        if v >= best.0 {
            best = (v, o.obligation);
        }
    }
    best
}

/// How `p` would answer a call of council `vs` against `target`, were the war resolution passed now: the
/// value of its best answer (gold; losses are negative) and whether that is a refusal. `None` when it would
/// not be called.
pub(crate) fn council_answer(g: &Game, p: PlayerId, vs: VoteSourceType, target: TeamId, plan: &crate::victory::Plan) -> Option<(i64, bool)> {
    let called = g.crusade_council_called(vs, target);
    if !called.contains(&p) {
        return None;
    }
    let call = CallTerms {
        target,
        obligation: g.crusade_obligation(p, target),
        others: called.iter().filter(|&&q| q != p).map(|&q| g.crusade_obligation(q, target) as i64 / 2).sum(),
        council: Some((vs, ffh_core::crusade::speed_turns(g, g.crusade_rules().pledge_deadline))),
        draft: true,
    };
    let (value, best) = best_pledge(&outlook(g, p, &call, plan), lendable_strength(g, p));
    Some((value, best == 0))
}

// ----------------------------------------------------------------------------
// Delivering units
// ----------------------------------------------------------------------------

/// `p`'s units it can lend without baring its cities: lendable units except one defender per
/// city (two in the capital), city-defense units, casters, and what the home-defence floor
/// ([`HOME_FLOOR_PERCENT`]) still lacks.
pub fn spare_units(g: &Game, p: PlayerId) -> Vec<UnitId> {
    let mut keep_in_city: std::collections::BTreeMap<PlotIdx, i32> = std::collections::BTreeMap::new();
    for &c in &g.players[p].cities {
        keep_in_city.insert(g.city_plot(c), 1 + i32::from(g.city_is_capital(c)));
    }
    let mut candidates: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&u| g.units.contains(u) && g.crusade_unit_lendable(u)).collect();
    // Garrisons keep their best defenders.
    candidates.sort_by_key(|&u| (std::cmp::Reverse(g.unit_defense_rating(u)), u));
    let mut out = Vec::new();
    let total: i64 = candidates.iter().map(|&u| g.crusade_unit_force(u) as i64).sum();
    let mut kept: i64 = 0;
    for u in candidates {
        let plot = g.unit_plot(u);
        let ai = g.units[u].ai_type;
        if let Some(k) = keep_in_city.get_mut(&plot) {
            if *k > 0 {
                *k -= 1;
                kept += g.crusade_unit_force(u) as i64;
                continue;
            }
        }
        if matches!(ai, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_SPECIAL) | Some(UnitAIType::UNITAI_MAGE) | Some(UnitAIType::UNITAI_WARWIZARD) | Some(UnitAIType::UNITAI_MEDIC) | Some(UnitAIType::UNITAI_TERRAFORMER) | Some(UnitAIType::UNITAI_MANA_UPGRADE) | Some(UnitAIType::UNITAI_WORKER) | Some(UnitAIType::UNITAI_SETTLE)) {
            kept += g.crusade_unit_force(u) as i64;
            continue;
        }
        out.push(u);
    }
    // Home-defence floor: a share of the whole army stays.
    let floor = total * HOME_FLOOR_PERCENT / 100;
    out.sort_by_key(|&u| (!is_army_unit(g, u), std::cmp::Reverse(g.crusade_unit_force(u)), u));
    let mut lendable: i64 = out.iter().map(|&u| g.crusade_unit_force(u) as i64).sum();
    while kept < floor && !out.is_empty() {
        let u = out.pop().expect("non-empty");
        let s = g.crusade_unit_force(u) as i64;
        kept += s;
        lendable -= s;
    }
    let _ = lendable;
    out
}

/// Deliver the pledged strength of every crusade `p` pledged to (its own turn, before its units
/// move): army units first, strongest first, nearest the target among equals.
pub fn deliver(g: &mut Game, p: PlayerId) {
    if g.crusades.is_empty() {
        return;
    }
    let ids: Vec<(CrusadeId, i32)> = g
        .crusades
        .iter()
        .filter(|c| !c.dissolving)
        .filter_map(|c| c.calls.iter().find(|x| x.player == p).and_then(|x| match x.answer {
            Some(Pledge::Strength(s)) => Some((c.id, s)),
            _ => None,
        }))
        .collect();
    for (id, pledged) in ids {
        let Some(idx) = g.crusade_index(id) else { continue };
        let owed = pledged - g.crusade_delivered(idx, p);
        if owed <= 0 || g.crusade_can_lend(id, p).is_err() {
            continue;
        }
        let units = pick_units(g, p, owed as i64);
        if units.is_empty() {
            continue;
        }
        let result = g.crusade_lend(id, p, &units);
        crate::trace!(g, p, "crusade {} delivers {} units: {:?}", id.0, units.len(), result);
    }
}

/// Spare units of `p` reaching `strength` with the least overshoot: while one spare unit covers
/// what is left, the weakest such unit; otherwise the strongest (army units first).
pub fn pick_units(g: &Game, p: PlayerId, strength: i64) -> Vec<UnitId> {
    let mut spare = spare_units(g, p);
    let mut out = Vec::new();
    let mut left = strength;
    while left > 0 && !spare.is_empty() {
        let s = |u: UnitId| g.crusade_unit_force(u) as i64;
        let i = match spare.iter().enumerate().filter(|&(_, &u)| s(u) >= left).min_by_key(|&(_, &u)| (s(u), u)) {
            Some((i, _)) => i,
            None => 0, // (strongest first: `spare_units` sorts army units by strength)
        };
        let u = spare.remove(i);
        left -= s(u);
        out.push(u);
    }
    out
}

// ----------------------------------------------------------------------------
// Draft
// ----------------------------------------------------------------------------

/// `Controller::crusade_draft_pick`: the near city worth most within the budget (or, for a city
/// next to our lands, an affordable overdraw); `None` takes wealth.
pub fn draft_pick(g: &Game, p: PlayerId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
    crate::trace!(g, p, "draft: budget {} offered {:?}", budget, offered.iter().map(|&(c, v)| (g.map.xy(g.city_plot(c)), v)).collect::<Vec<_>>());
    let ours: Vec<(i32, i32, Option<AreaId>)> = g.players[p].cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y, g.map.plots[g.city_plot(c)].area)).collect();
    let mut best: Option<(i64, CityId)> = None;
    for &(c, v) in offered {
        let area = g.map.plots[g.city_plot(c)].area;
        let Some(dist) = ours.iter().filter(|o| o.2 == area).map(|&(x, y, _)| g.plot_distance(x, y, g.cities[c].x, g.cities[c].y)).min() else { continue };
        if dist > 2 * FAR_CITY {
            continue;
        }
        let over = (v - budget).max(0);
        // Overdraw for a city within reach, paying at most half our treasury (the alternative is
        // a pro rata cut of gold that is short whenever a city goes unclaimed).
        if over > 0 && (dist > FAR_CITY || over > g.players[p].gold / 2) {
            continue;
        }
        // A near city is worth more than its draft price, a far one less (but the share's gold
        // is short when cities go unclaimed, so a city on our landmass still beats it).
        let worth = v as i64 * (3 * FAR_CITY as i64 - dist as i64) / (2 * FAR_CITY as i64) - over as i64;
        if worth <= 0 {
            continue;
        }
        if best.is_none_or(|(bw, bc)| (worth, std::cmp::Reverse(c)) > (bw, std::cmp::Reverse(bc))) {
            best = Some((worth, c));
        }
    }
    best.map(|(_, c)| c)
}

// ----------------------------------------------------------------------------
// Loans
// ----------------------------------------------------------------------------

/// What `items`, received by `p` from `other` as part of a loan of `duration` turns, are worth to
/// `p` in gold: the AI's trade valuation (`trade::deal_val`: technologies, resources, gold), with
/// gold per turn counted for the turns it is paid (a loan's ongoing payment runs as long as the
/// loan).
fn loan_items_val(g: &Game, p: PlayerId, other: PlayerId, items: &[TradeData], duration: i32) -> i64 {
    let once: Vec<TradeData> = items.iter().filter(|t| t.item_type != TradeableItem::TRADE_GOLD_PER_TURN).cloned().collect();
    let per_turn: i64 = items.iter().filter(|t| t.item_type == TradeableItem::TRADE_GOLD_PER_TURN).map(|t| t.data.max(0) as i64).sum();
    crate::trade::deal_val(g, p, other, &once, false, 1) as i64 + per_turn * duration.max(0) as i64 * crate::trade::gold_trade_value_percent(g, p) as i64 / 100
}

/// The gold `items` take from their giver over a loan of `duration` turns (gold, and gold per
/// turn for the loan's turns).
fn payment_gold(items: &[TradeData], duration: i32) -> i64 {
    items.iter().filter(|t| t.item_type == TradeableItem::TRADE_GOLD).map(|t| t.data.max(0) as i64).sum::<i64>()
        + items.iter().filter(|t| t.item_type == TradeableItem::TRADE_GOLD_PER_TURN).map(|t| t.data.max(0) as i64 * duration.max(0) as i64).sum::<i64>()
}

/// `items` with `extra` more of item kind `kind` (gold or gold per turn), merged into an existing
/// entry.
fn with_more(items: &[TradeData], kind: TradeableItem, extra: i32) -> Vec<TradeData> {
    let mut out = items.to_vec();
    match out.iter_mut().find(|x| x.item_type == kind) {
        Some(x) => x.data += extra,
        None => out.push(TradeData { item_type: kind, data: extra, offering: false, hidden: false }),
    }
    out
}

/// What lending `t.strength` costs `lender` (losses and risk) less what helping the borrower and
/// fighting the target are worth to it, in gold.
fn loan_cost(g: &Game, lender: PlayerId, t: &LoanTerms) -> i64 {
    let gps = gold_per_strength_x100(g, lender);
    let s = t.strength as i64;
    let losses = s * LOSS_PERCENT / 100 * gps / 100 * t.duration.min(20) as i64 / 20;
    let team = g.players[lender].team;
    let dist = distance_to_team(g, lender, t.target) as i64;
    let max = g.map.max_plot_distance().max(1) as i64;
    let near = (100 - dist * 100 / max).max(0);
    let ours = g.crusade_military_strength(lender).max(1) as i64;
    let ratio = (team_strength(g, t.target) * 100 / ours).min(300);
    let risk = if g.at_war(team, t.target) { 0 } else { (gps * near * ratio / 100 / 100 * ours / 1000 + s * gps * near / 100 / 200) * PEACE_RISK_PERCENT / 100 };
    let mut help = 0;
    if crate::diplomacy::relation(g, lender, t.borrower) > 0 {
        help += 80;
    }
    if g.at_war(team, t.target) {
        help += s * gps / 100 / 4;
    }
    losses + risk - help
}

/// `Controller::consider_loan`.
pub fn consider_loan(g: &Game, p: PlayerId, prop: &LoanProposal) -> LoanAnswer {
    let t = &prop.terms;
    if g.loan_check(t).is_err() {
        return LoanAnswer::Refuse;
    }
    if p == t.lender {
        if lendable_strength(g, p) < t.strength as i64 {
            return LoanAnswer::Refuse;
        }
        let cost = loan_cost(g, p, t);
        // The price is whatever the deal carries (valued as any trade), less what we give with it.
        let paid = loan_items_val(g, p, t.borrower, &prop.borrower_gives, t.duration) - loan_items_val(g, t.borrower, p, &prop.lender_gives, t.duration);
        crate::trace!(g, p, "loan to {} of strength {} for {}: cost {} paid {} (borrower gold {})", t.borrower.0, t.strength, t.duration, cost, paid, g.players[t.borrower].gold);
        if paid >= cost {
            return LoanAnswer::Accept;
        }
        // Counter with the shortfall in gold, or spread over the loan's turns as gold per turn
        // when the borrower's treasury cannot pay it at once.
        let pct = crate::trade::gold_trade_value_percent(g, p).max(1) as i64;
        let short = ((cost - paid).max(1) * 100 + pct - 1) / pct;
        let have = payment_gold(&prop.borrower_gives, 0);
        let mut counter = prop.clone();
        counter.from = p;
        if have + short <= g.players[t.borrower].gold as i64 {
            counter.borrower_gives = with_more(&prop.borrower_gives, TradeableItem::TRADE_GOLD, short as i32);
            return LoanAnswer::Counter(counter);
        }
        let turns = t.duration.max(1) as i64;
        let per_turn = ((short + turns - 1) / turns) as i32;
        counter.borrower_gives = with_more(&prop.borrower_gives, TradeableItem::TRADE_GOLD_PER_TURN, per_turn);
        let item = counter.borrower_gives.iter().find(|x| x.item_type == TradeableItem::TRADE_GOLD_PER_TURN).expect("added").clone();
        if g.player_can_trade_item(t.borrower, p, &item, false) && g.player_calculate_gold_rate(t.borrower) + g.players[t.borrower].gold / t.duration.max(1) >= item.data {
            return LoanAnswer::Counter(counter);
        }
        LoanAnswer::Refuse
    } else {
        // An offer to lend to us: worth it while we fight a stronger enemy, for what we can spare.
        let us = team_strength(g, g.players[p].team);
        let them = team_strength(g, t.target);
        let price = payment_gold(&prop.borrower_gives, t.duration) - loan_items_val(g, p, t.lender, &prop.lender_gives, t.duration);
        if them * 100 >= us * 110 && price <= (g.players[p].gold / 3) as i64 {
            LoanAnswer::Accept
        } else {
            LoanAnswer::Refuse
        }
    }
}

/// A borrower at war with a stronger civ asks one friendly civ a turn for a loan (every few
/// turns per enemy), paying what it can.
pub fn ask_for_loans(g: &mut Game, p: PlayerId) {
    let turn = g.game_turn();
    if (turn + p.0 as i32) % 5 != 0 || g.players[p].cities.is_empty() {
        return;
    }
    let team = g.players[p].team;
    let us = team_strength(g, team);
    let enemies: Vec<TeamId> = g.civ_team_ids().filter(|&t| t != team && g.team_is_alive(t) && g.at_war(team, t) && !g.team_is_crusade_host(t) && !g.team_is_barbarian(t)).collect();
    for enemy in enemies {
        let them = team_strength(g, enemy);
        crate::trace!(g, p, "loans: at war with team {} (strength {} vs ours {})", enemy.0, them, us);
        if them * 100 < us * 120 || g.loan_general(p, enemy).is_some() {
            continue;
        }
        let deficit = (them - us).max(100);
        let lenders: Vec<PlayerId> = g
            .civ_player_ids()
            .filter(|&l| l != p && g.players[l].alive && !g.player_is_crusade_host(l) && crate::diplomacy::relation(g, p, l) > 0 && g.player_can_contact(p, l))
            .collect();
        for l in lenders {
            let strength = (lendable_strength(g, l) / 2).min(deficit) as i32;
            if strength < 200 {
                continue;
            }
            let ours_in_danger = g.players[p].cities.iter().any(|&c| g.map.plots[g.city_plot(c)].units.iter().any(|&u| g.unit_get_team(u) == enemy));
            let mission = if ours_in_danger { LoanMission::Defend } else { LoanMission::Attack };
            // Ten turns (or the longest loan), paying a quarter of our gold; the lender may ask
            // for more (its counter-offer).
            let offer = (g.players[p].gold / 4).max(0);
            let duration = ffh_core::crusade::speed_turns(g, g.crusade_rules().loan_max_turns).min(10);
            let terms = LoanTerms { lender: l, borrower: p, target: enemy, mission, strength, duration };
            if let Err(e) = g.loan_check(&terms) {
                crate::trace!(g, p, "loans: {} cannot lend {}: {:?}", l.0, strength, e);
                continue;
            }
            let borrower_gives = if offer > 0 { vec![TradeData { item_type: TradeableItem::TRADE_GOLD, data: offer, offering: false, hidden: false }] } else { vec![] };
            let prop = LoanProposal { terms, from: p, lender_gives: vec![], borrower_gives };
            match g.loan_propose(&prop) {
                Ok((LoanAnswer::Accept, _)) => {
                    crate::trace!(g, p, "loan from {} against team {} agreed", l.0, enemy.0);
                    return;
                }
                Ok((LoanAnswer::Counter(c), _)) => {
                    if payment_gold(&c.borrower_gives, duration) <= (g.players[p].gold / 2) as i64 + g.player_calculate_gold_rate(p).max(0) as i64 * duration as i64 / 2 && g.loan_agree(&c).is_ok() {
                        crate::trace!(g, p, "loan from {} against team {} agreed on its counter", l.0, enemy.0);
                    }
                    return;
                }
                other => crate::trace!(g, p, "loans: {} answered {:?}", l.0, other),
            }
        }
    }
}

// ----------------------------------------------------------------------------
// The Host
// ----------------------------------------------------------------------------

pub(crate) fn health_percent(g: &Game, u: UnitId) -> i32 {
    let max = g.d.defines.max_hit_points.max(1);
    (max - g.units[u].damage).max(0) * 100 / max
}

/// The Host's army: its combat land units on the map.
fn army(g: &Game, p: PlayerId) -> Vec<UnitId> {
    g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| g.units.contains(u) && !g.units[u].death_delay && g.unit_can_fight(u) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND && !g.unit_is_cargo(u))
        .collect()
}

/// Is the city on `plot` held by an enemy of crusade `idx`?
fn enemy_city(g: &Game, idx: usize, plot: PlotIdx) -> bool {
    g.map.plots[plot].plot_city.is_some_and(|c| g.cities.contains(c) && g.crusade_is_enemy_team(idx, g.players[g.cities[c].owner].team))
}

/// How many goals without a way to them the Host passes over before it gives up.
pub(crate) const REFUSED_GOALS: usize = 8;

/// The objective: the enemy city the Host goes for next, nearest its stack led by `lead` of those the
/// stack has a way to (the previous one while it stands and the way does; with a way to none, the
/// previous or the best one all the same).
fn objective(g: &Game, idx: usize, lead: UnitId) -> Option<PlotIdx> {
    let c = &g.crusades[idx];
    let from = g.unit_plot(lead);
    let comes = |q: PlotIdx| g.units[lead].group.is_some_and(|grp| has_way(g, grp, q));
    let previous = c.ai.goal.filter(|&q| enemy_city(g, idx, q));
    if let Some(goal) = previous.filter(|&q| comes(q)) {
        return Some(goal);
    }
    let host_team = g.players[c.host].team;
    let area = g.map.plots[from].area;
    let (fx, fy) = g.map.xy(from);
    let listed: Vec<PlotIdx> = match &c.objective {
        Objective::Capture(plots) => plots.clone(),
        Objective::Recover => c.victim_plots.clone(),
        Objective::Term => Vec::new(),
    };
    let mut candidates: Vec<PlotIdx> = listed.into_iter().filter(|&q| enemy_city(g, idx, q)).collect();
    if candidates.is_empty() && (!c.defend || !c.victim_plots.is_empty()) {
        let defend_plots: Vec<PlotIdx> = c.victim_plots.iter().copied().filter(|&q| enemy_city(g, idx, q)).collect();
        candidates = if c.defend && !defend_plots.is_empty() {
            defend_plots
        } else {
            g.player_ids()
                .filter(|&q| g.players[q].alive && g.crusade_is_enemy_team(idx, g.players[q].team))
                .flat_map(|q| g.players[q].cities.iter().map(|&x| g.city_plot(x)))
                .filter(|&q| g.map.plots[q].revealed[host_team])
                .collect()
        };
    }
    // The nearest city the army can take (its attack power beats the defense we see by a
    // third), else the least defended one.
    let power: i64 = army(g, c.host).iter().map(|&u| crate::view::attack_power(g, u) as i64).sum();
    let host_units = army(g, c.host);
    let covers = |q: PlotIdx| -> bool {
        if !g.plot_is_visible(q, host_team) {
            return false;
        }
        let defs = crate::combat_sim::visible_defenders(g, host_team, q);
        // (A city's defence grows its guards only: `combat_sim::pair`; the Host's engines
        // bombard the guards first, as the standard AI's siege counts them.)
        let pct = g.map.plots[q].plot_city.filter(|&c| g.cities.contains(c)).map_or(0, |c| crate::combat_sim::guard_bombard(g, c, &host_units));
        crate::combat_sim::simulate(g, q, &defs, &host_units, pct, crate::combat_sim::Order::Strike, 100, 100).used.is_some()
    };
    // (A city's defence grows its guards only, docs/SIEGES.md.)
    let defense = |q: PlotIdx| -> i64 {
        let city = g.map.plots[q].plot_city.filter(|&c| g.cities.contains(c));
        crate::combat_sim::visible_defenders(g, host_team, q).iter().map(|&u| crate::view::defense_power(g, u) as i64 * (100 + if g.unit_is_city_guard(u) { city.map_or(0, |c| g.city_guard_defense(c)) } else { 0 }) as i64 / 100).sum::<i64>()
    };
    candidates.retain(|&q| g.map.plots[q].area == area);
    candidates.sort_by_cached_key(|&q| {
        let (x, y) = g.map.xy(q);
        let dfn = defense(q);
        let feasible = covers(q) || !g.plot_is_visible(q, host_team) && power * 3 >= dfn * 4;
        (!feasible, if feasible { 0 } else { dfn }, g.plot_distance(fx, fy, x, y), q)
    });
    let pick = candidates.iter().copied().take(REFUSED_GOALS).find(|&q| comes(q)).or(previous).or_else(|| candidates.first().copied());
    if let Some(q) = pick {
        crate::trace!(g, c.host, "host objective {:?}: power {} vs defense {}", g.map.xy(q), power, defense(q));
    }
    pick
}

/// Friendly ground for the Host: its lenders' and the victim's cities (and its own).
fn friendly_cities(g: &Game, idx: usize) -> Vec<CityId> {
    let c = &g.crusades[idx];
    let mut owners: Vec<PlayerId> = c.lenders.iter().map(|l| l.player).collect();
    owners.extend(c.victim);
    owners.push(c.host);
    owners.iter().filter(|&&q| g.players[q].alive).flat_map(|&q| g.players[q].cities.clone()).collect()
}

/// The one of `cities` on `area` nearest `to` that group `grp` stands in or has a way to.
fn nearest_city_to(g: &Game, cities: &[CityId], to: PlotIdx, area: Option<AreaId>, grp: GroupId) -> Option<CityId> {
    let (x, y) = g.map.xy(to);
    let mut near: Vec<(i32, CityId)> = cities.iter().filter(|&&c| g.map.plots[g.city_plot(c)].area == area).map(|&c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c)).collect();
    near.sort();
    near.into_iter().take(REFUSED_GOALS).map(|(_, c)| c).find(|&c| has_way(g, grp, g.city_plot(c)))
}

/// The plot next to `goal` the army stands on to strike: free of enemies, with a way there for the
/// stack led by `head`, best defense, nearest `from`.
pub(crate) fn staging(g: &Game, head: UnitId, goal: PlotIdx, from: PlotIdx) -> Option<PlotIdx> {
    let (gx, gy) = g.map.xy(goal);
    let (fx, fy) = g.map.xy(from);
    let team = g.unit_get_team(head);
    let grp = g.units[head].group?;
    let mut plots: Vec<(i32, PlotIdx)> = Vec::new();
    for dir in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(gx, gy, DirectionType::from_usize(dir)) else { continue };
        if g.plot_is_impassable(q) || g.plot_is_water(q) || g.map.plots[q].area != g.map.plots[goal].area {
            continue;
        }
        if g.map.plots[q].units.iter().any(|&o| g.units.contains(o) && g.at_war(g.unit_get_team(o), team)) {
            continue;
        }
        let (x, y) = g.map.xy(q);
        let score = g.plot_distance(fx, fy, x, y) * 10 - g.plot_defense_modifier(q, Some(team), false) / 10;
        plots.push((score, q));
    }
    plots.sort();
    plots.into_iter().map(|(_, q)| q).find(|&q| has_way(g, grp, q))
}

/// The plot next to `goal` holding most of the Host's army (where the other stacks join it).
fn siege_camp(g: &Game, idx: usize, goal: PlotIdx, from: PlotIdx) -> Option<PlotIdx> {
    let host = g.crusades[idx].host;
    let (gx, gy) = g.map.xy(goal);
    let (fx, fy) = g.map.xy(from);
    let mut best: Option<(usize, i32, PlotIdx)> = None;
    for dir in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(gx, gy, DirectionType::from_usize(dir)) else { continue };
        let n = g.map.plots[q].units.iter().filter(|&&o| g.units.contains(o) && g.units[o].owner == host).count();
        if n == 0 {
            continue;
        }
        let (x, y) = g.map.xy(q);
        let d = g.plot_distance(fx, fy, x, y);
        if best.is_none_or(|(bn, bd, bq)| (n, -d, std::cmp::Reverse(q)) > (bn, -bd, std::cmp::Reverse(bq))) {
            best = Some((n, d, q));
        }
    }
    best.map(|(_, _, q)| q)
}

/// Merge the Host's fresh units on each plot into stacks of up to `MAX_STACK` (none that cannot move:
/// it would keep the stack there).
fn merge_stacks(g: &mut Game, p: PlayerId) {
    let mut by_plot: std::collections::BTreeMap<PlotIdx, Vec<UnitId>> = std::collections::BTreeMap::new();
    for u in army(g, p) {
        by_plot.entry(g.unit_plot(u)).or_default().push(u);
    }
    for (plot, units) in by_plot {
        let mut lead: Option<GroupId> = None;
        for u in units {
            if g.unit_get_immobile_timer(u) != 0 {
                continue;
            }
            let Some(grp) = g.units[u].group else { continue };
            let fresh = g.unit_moves_left(u) == g.unit_max_moves(u);
            match lead {
                Some(l) if l != grp && fresh && g.groups[l].units.len() < MAX_STACK && g.unit_can_join_group(u, plot, l) => {
                    g.unit_join_group(u, Some(l), true);
                }
                Some(l) if g.groups[l].units.len() >= MAX_STACK => lead = Some(grp),
                None => lead = Some(grp),
                _ => {}
            }
        }
    }
}

/// The Host's whole turn (`first_call`: as `Ai::play_turn` tells the first call of the turn).
pub fn host_turn(g: &mut Game, p: PlayerId, first_call: bool) {
    let Some(idx) = g.crusade_of_host(p) else { return };
    let id = g.crusades[idx].id;
    let rules = g.crusade_rules().clone();
    let turn = g.game_turn();
    let units = army(g, p);
    if units.is_empty() {
        crate::units::finalize(g, p);
        return;
    }
    // The state machine moves once a turn, on the first call (the rules call again while units
    // still move).
    merge_stacks(g, p);
    let v = View::new(g, p);

    // Garrisons: one unit holds each city the Host holds (its best defender there).
    let mut garrison: Vec<UnitId> = Vec::new();
    for &c in &g.players[p].cities.clone() {
        let cp = g.city_plot(c);
        if let Some(&u) = units.iter().filter(|&&u| g.unit_plot(u) == cp).max_by_key(|&&u| (g.unit_defense_rating(u), u)) {
            garrison.push(u);
        }
    }
    let field: Vec<UnitId> = units.iter().copied().filter(|u| !garrison.contains(u)).collect();
    let lead = field.iter().copied().max_by_key(|&u| (g.crusade_unit_force(u), std::cmp::Reverse(u))).unwrap_or(units[0]);
    let here = g.unit_plot(lead);
    let goal = objective(g, idx, lead);
    let avg_health = if field.is_empty() { 100 } else { field.iter().map(|&u| health_percent(g, u)).sum::<i32>() / field.len() as i32 };

    // The rally point: the friendly city nearest the objective that the leading stack has a way to.
    let friends = friendly_cities(g, idx);
    let mut ai: HostAi = g.crusades[idx].ai.clone();
    if ai.rally.is_none() {
        ai.rally = goal.and_then(|q| nearest_city_to(g, &friends, q, g.map.plots[q].area, g.units[lead].group?)).map(|c| g.city_plot(c)).or(Some(here));
    }
    let rally = ai.rally.expect("rally set");
    let pledged: i64 = g.crusades[idx].calls.iter().map(|x| match x.answer {
        Some(Pledge::Strength(s)) => s as i64,
        _ => 0,
    }).sum::<i64>().max(g.crusades[idx].lenders.iter().map(|l| l.delivered as i64).sum());
    let (rx, ry) = g.map.xy(rally);
    let mustered: i64 = field.iter().filter(|&&u| {
        let (x, y) = (g.units[u].x, g.units[u].y);
        g.plot_distance(x, y, rx, ry) <= 2
    }).map(|&u| g.crusade_unit_force(u) as i64).sum();
    let near_goal = goal.is_some_and(|q| {
        let (qx, qy) = g.map.xy(q);
        field.iter().any(|&u| g.plot_distance(g.units[u].x, g.units[u].y, qx, qy) <= 2)
    });
    let old = ai.state;
    ai.state = if !first_call { ai.state } else { match ai.state {
        HostState::Muster => {
            if mustered * 100 >= rules.muster_percent as i64 * pledged.max(1) || turn >= g.crusades[idx].deadline_turn {
                HostState::March
            } else {
                HostState::Muster
            }
        }
        HostState::March | HostState::Engage if avg_health < rules.recover_health_percent => HostState::Recover,
        HostState::March => if near_goal { HostState::Engage } else { HostState::March },
        HostState::Engage => if goal.is_none() || !near_goal { HostState::March } else { HostState::Engage },
        HostState::Recover => {
            if avg_health >= 90 || turn - ai.since >= rules.recover_turns {
                HostState::March
            } else {
                HostState::Recover
            }
        }
    } };
    if ai.state != old {
        ai.since = turn;
    }
    ai.goal = goal;
    crate::trace!(g, p, "host of crusade {}: {:?} -> {:?}, goal {:?}, mustered {} of {}, health {}", id.0, old, ai.state, goal.map(|q| g.map.xy(q)), mustered, pledged, avg_health);
    if let Some(i) = g.crusade_index(id) {
        g.crusades[i].ai = ai.clone();
    }

    for &u in &garrison {
        if g.units.contains(u) {
            if let Some(grp) = g.units[u].group {
                if g.groups[grp].units.len() > 1 {
                    g.unit_join_group(u, None, true);
                }
            }
            if let Some(grp) = g.units[u].group {
                if g.group_ready_to_move(grp, false) {
                    hold(g, grp);
                }
            }
        }
    }

    let groups: Vec<GroupId> = g.players[p].groups.clone();
    if first_call {
        // Field stacks decide afresh every turn (a fortified or healing stack is not "ready").
        for &grp in &groups {
            let head = g.group_get_head_unit(grp);
            if alive(g, grp) && head.is_some_and(|h| field.contains(&h)) {
                g.group_clear_mission_queue(grp);
                g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
            }
        }
    }
    // Engage: every stack next to the objective strikes together, as a civ's siege operation
    // does (`campaign::strike`: the expected outcome with the whole force next to the city, the
    // attackers in order, the victors moving in).
    if let (HostState::Engage | HostState::March, Some(goal)) = (ai.state, goal) {
        let (gx, gy) = g.map.xy(goal);
        let next: Vec<GroupId> = groups
            .iter()
            .copied()
            .filter(|&grp| {
                alive(g, grp)
                    && g.group_ready_to_move(grp, false)
                    && g.group_get_head_unit(grp).is_some_and(|h| field.contains(&h) && {
                        let (x, y) = g.map.xy(g.unit_plot(h));
                        g.plot_distance(x, y, gx, gy) == 1
                    })
            })
            .collect();
        if let (false, Some(city)) = (next.is_empty(), g.map.plots[goal].plot_city) {
            let op = crate::campaign::Op {
                city,
                plot: goal,
                civ: true,
                phase: crate::campaign::Phase::Strike,
                groups: next.clone(),
                rally: Some(rally),
                assembly: None,
                staging: None,
                struck: false,
                at_war: true,
                need: 0,
                have: next.iter().map(|&grp| g.groups[grp].units.len() as i32).sum(),
                probe: false,
            };
            let mut v2 = View::new(g, p);
            crate::campaign::strike(g, &mut v2, &op);
        }
    }
    for grp in groups {
        if !alive(g, grp) || !g.group_ready_to_move(grp, false) {
            continue;
        }
        let Some(head) = g.group_get_head_unit(grp) else { continue };
        if garrison.contains(&head) || !field.contains(&head) {
            if g.group_ready_to_move(grp, false) {
                hold(g, grp);
            }
            continue;
        }
        act(g, &v, idx, grp, head, ai.state, goal, rally, &friends);
        if alive(g, grp) && g.group_ready_to_move(grp, true) {
            skip(g, grp);
        }
    }
    crate::units::finalize(g, p);
}

/// One stack's move in state `state`.
#[allow(clippy::too_many_arguments)]
fn act(g: &mut Game, v: &View, idx: usize, grp: GroupId, head: UnitId, state: HostState, goal: Option<PlotIdx>, rally: PlotIdx, friends: &[CityId]) {
    let here = g.unit_plot(head);
    // Enemy units next to the stack: strike when the odds are worth it (never while healing).
    if state != HostState::Recover && state != HostState::Muster || v.danger_at(here) > 0 {
        if let Some(q) = best_adjacent(g, g.crusades[idx].host, grp, here, goal) {
            if host_assault(g, v, grp, q) {
                return;
            }
        }
    }
    if !alive(g, grp) {
        return;
    }
    match state {
        HostState::Muster => {
            if here == rally {
                hold(g, grp);
            } else {
                move_to(g, grp, rally, 0);
            }
        }
        HostState::Recover => {
            let area = g.map.plots[here].area;
            match nearest_city_to(g, friends, here, area, grp) {
                Some(c) if g.city_plot(c) != here => move_to(g, grp, g.city_plot(c), 0),
                _ => {
                    if g.group_can_start_mission(grp, MissionType::MISSION_HEAL, -1, -1, None, false) {
                        push(g, grp, MissionType::MISSION_HEAL, -1, -1, 0, false);
                    } else {
                        hold(g, grp);
                    }
                }
            }
        }
        HostState::March | HostState::Engage => {
            let Some(goal) = goal else {
                // Nothing to take on this landmass: guard the rally point.
                if here == rally { hold(g, grp) } else { move_to(g, grp, rally, 0) }
                return;
            };
            let ((hx, hy), (qx, qy)) = (g.map.xy(here), g.map.xy(goal));
            // An undefended objective: walk in (the city is captured).
            if !g.plot_is_visible_enemy_unit_for_unit(goal, head) && g.group_can_move_into(grp, goal, false) {
                move_to(g, grp, goal, 0);
                return;
            }
            if g.plot_distance(hx, hy, qx, qy) == 1 {
                if host_assault(g, v, grp, goal) {
                    return;
                }
                // Besiege: bombard if we can; the other stacks join this one; else raid
                // the city's countryside, else hold next to it.
                if g.group_can_start_mission(grp, MissionType::MISSION_BOMBARD, -1, -1, None, false) {
                    push(g, grp, MissionType::MISSION_BOMBARD, -1, -1, 0, false);
                } else if !crate::raids::host_raid(g, grp, head) {
                    hold(g, grp);
                }
                return;
            }
            // Stacks converge on the largest stack next to the goal.
            if let Some(q) = siege_camp(g, idx, goal, here).filter(|&q| has_way(g, grp, q)) {
                if q != here {
                    move_to(g, grp, q, 0);
                    return;
                }
            }
            match staging(g, head, goal, here) {
                Some(q) if q != here => move_to(g, grp, q, 0),
                _ => hold(g, grp),
            }
        }
    }
}

/// The Host exists to fight: it takes a fight a field army would wait for (the best attacker
/// wins more often than not, or the stack wears the defenders down).
fn host_attack_ok(a: &crate::military::Assessment) -> bool {
    a.n_def > 0 && (a.best >= 550 || (a.best >= 250 && a.effective >= a.n_def * 900))
}

/// Host assault on `q` while [`host_attack_ok`] holds (the military assault's loop with the
/// Host's odds); true if it fought.
pub(crate) fn host_assault(g: &mut Game, v: &View, grp: GroupId, q: PlotIdx) -> bool {
    let mut fought = false;
    for _ in 0..12 {
        if !alive(g, grp) {
            break;
        }
        let Some(head) = g.group_get_head_unit(grp) else { break };
        if !g.plot_is_visible_enemy_unit_for_unit(q, head) {
            break;
        }
        let Some(a) = crate::military::assess(g, grp, q) else { break };
        if !host_attack_ok(&a) {
            break;
        }
        let before = g.groups[grp].units.len();
        g.groups[grp].ai_group_attack = false;
        crate::units::attack_move(g, grp, q);
        fought = true;
        if !alive(g, grp) || g.groups[grp].units.len() == before && crate::military::assess(g, grp, q).is_some_and(|b| b.n_att == a.n_att) {
            break;
        }
    }
    // Defenders gone: move in (a city is captured).
    if fought && alive(g, grp) {
        if let Some(head) = g.group_get_head_unit(grp) {
            if g.unit_plot(head) != q && !g.plot_is_visible_enemy_unit_for_unit(q, head) && g.unit_moves_left(head) > 0 && g.group_can_move_into(grp, q, false) {
                move_to(g, grp, q, 0);
            }
        }
    }
    let _ = v;
    fought
}

/// Is `t` one of the teams host player `host` was raised against (its enemies but the barbarians)?
fn host_fights(g: &Game, host: PlayerId, t: TeamId) -> bool {
    !g.team_is_barbarian(t) && g.at_war(g.players[host].team, t)
}

/// Best adjacent plot holding enemy units of the crusade worth attacking now (the objective
/// city included).
pub(crate) fn best_adjacent(g: &Game, host: PlayerId, grp: GroupId, here: PlotIdx, goal: Option<PlotIdx>) -> Option<PlotIdx> {
    let head = g.group_get_head_unit(grp)?;
    let (x, y) = g.map.xy(here);
    let mut best: Option<(i32, PlotIdx)> = None;
    for dir in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(dir)) else { continue };
        if !g.plot_is_visible_enemy_unit_for_unit(q, head) {
            continue;
        }
        let ours = g.map.plots[q].units.iter().any(|&o| g.units.contains(o) && host_fights(g, host, g.unit_get_team(o)));
        if !ours && Some(q) != goal {
            continue;
        }
        let Some(a) = crate::military::assess(g, grp, q) else { continue };
        if !host_attack_ok(&a) {
            continue;
        }
        let score = a.best + if Some(q) == goal { 500 } else { 0 };
        if best.is_none_or(|(s, bq)| (score, std::cmp::Reverse(q)) > (s, std::cmp::Reverse(bq))) {
            best = Some((score, q));
        }
    }
    best.map(|(_, q)| q)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stack of the Host musters and heals in the nearest friendly city it has a way to.
    #[test]
    fn a_stack_of_the_host_goes_to_a_city_it_has_a_way_to() {
        for wall in [false, true] {
            let mut g = crate::testkit::one_landmass_game(25);
            let p = PlayerId(0);
            let cities = [(11, 5), (3, 5)].map(|(x, y)| g.player_init_city(p, x, y, true, true));
            let u = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_AXEMAN"), 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            if wall {
                crate::testkit::hidden_peaks(&mut g, p, 9);
            }
            let (grp, here) = (g.units[u].group.unwrap(), g.unit_plot(u));
            let c = nearest_city_to(&g, &cities, here, g.map.plots[here].area, grp);
            assert_eq!(c, Some(cities[usize::from(wall)]), "mountains: {wall}");
        }
    }

    /// The Host's units on a plot merge into one stack without a Held one, whichever comes first.
    #[test]
    fn a_held_unit_is_in_no_stack_of_the_host() {
        let mut g = crate::testkit::one_landmass_game(25);
        let p = PlayerId(0);
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        let us: Vec<UnitId> = (0..3).map(|_| g.player_init_unit(p, axe, 6, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        for &u in &us {
            g.units[u].moves = 0;
        }
        g.unit_set_has_promotion(us[0], g.d.t::<PromotionType>("PROMOTION_HELD"), true);
        merge_stacks(&mut g, p);
        let grp = g.units[us[1]].group.unwrap();
        assert_eq!(g.units[us[2]].group, Some(grp), "one stack");
        assert_ne!(g.units[us[0]].group, Some(grp), "without the Held unit");
        assert!(g.group_can_all_move(grp));
    }

    /// A call met to the point is always among the answers weighed, though no step of the search lands on it
    /// (seed 21: 9627 owed of 25064 lendable, 9399 pledged).
    #[test]
    fn the_obligation_itself_is_weighed() {
        let o = Outlook { others: 0, pool: 0, goal: 0, obligation: 9627, anger: 5000, membership: (150, 0), gold_per_strength: 30, risk_per_strength: 0, our_strength: 40_000, at_war: true, draft: true };
        assert_eq!(best_pledge(&o, 25_064).1, 9627);
        assert!(best_pledge(&o, 9000).1 < 9627, "no more than it has");
        // With nothing lost by refusing, refused.
        assert_eq!(best_pledge(&Outlook { anger: 0, membership: (0, 0), ..o }, 25_064).1, 0);
    }

    /// Three civilizations, the first two members of the Overcouncil: us with `n` cities of eight citizens at
    /// their happiness cap and `axes` axemen at home, a fellow member, and a target far away. All met.
    fn council_of(n: i32, axes: i32) -> (Game, PlayerId, TeamId, VoteSourceType) {
        let mut g = crate::testkit::one_landmass_game_of(37, 3);
        let d = g.d;
        let (us, fellow, them) = (PlayerId(0), PlayerId(1), PlayerId(2));
        for i in 0..n {
            let c = g.player_init_city(us, 2 + 2 * (i % 5), 3 + 2 * (i / 5), true, true);
            g.city_set_population(c, 8);
        }
        g.player_init_city(fellow, 13, 8, true, true);
        for y in [3, 6] {
            g.player_init_city(them, 17, y, true, true);
        }
        let vs = d.t::<VoteSourceType>("DIPLOVOTE_OVERCOUNCIL");
        let civic = d.vote_sources[vs].civic.expect("the council's civic");
        for p in [us, fellow] {
            g.player_set_civics(p, d.civics[civic].civic_option_type.expect("its option"), Some(civic));
            g.player_set_loyal_member(p, vs, true);
        }
        for (a, b) in [(us, fellow), (us, them), (fellow, them)] {
            g.team_meet(g.players[a].team, g.players[b].team, false);
        }
        let axe = d.t::<UnitType>("UNIT_AXEMAN");
        for (p, count) in [(us, axes), (them, 10)] {
            let (x, y) = g.map.xy(g.city_plot(g.players[p].cities[0]));
            for _ in 0..count {
                g.player_init_unit(p, axe, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
            }
        }
        happy_room(&mut g, us, 0);
        let target = g.players[them].team;
        (g, us, target, vs)
    }

    /// Every city of `p` has `room` more happiness than unhappiness.
    fn happy_room(g: &mut Game, p: PlayerId, room: i32) {
        for c in g.players[p].cities.clone() {
            for _ in 0..3 {
                g.cities[c].extra_happiness += room - (g.city_happy_level(c) - g.city_unhappy_level(c, 0));
            }
            assert_eq!(g.city_happy_level(c) - g.city_unhappy_level(c, 0), room);
        }
    }

    /// Refusing a council costs the work of the citizens its anger idles: an empire at its happiness cap
    /// meets the call, one with happiness to spare refuses it; a call refused before makes the next dearer.
    #[test]
    fn a_refusal_costs_the_work_of_the_citizens_it_angers() {
        let (mut g, us, target, vs) = council_of(15, 100);
        let answer = |g: &Game| {
            let mut g = crate::testkit::copy_of(g);
            let id = g.crusade_call_council(vs, target).expect("a crusade");
            let call = g.crusade(id).unwrap().calls.iter().find(|x| x.player == us).unwrap().clone();
            (call.answer.expect("the AI answers at once"), call.obligation)
        };
        let (a, owed) = answer(&g);
        assert!(matches!(a, Pledge::Strength(s) if s >= owed), "{a:?} of {owed}");
        let price = refusal_anger(&g, us, vs, 0);
        // A running timer: the two stack.
        let c = g.players[us].cities[0];
        let length = g.city_flat_defy_resolution_anger_length(c);
        let mut angry = crate::testkit::copy_of(&g);
        happy_room(&mut angry, us, 5);
        assert_eq!(refusal_anger(&angry, us, vs, 0), 0, "room for one refusal");
        for c in angry.players[us].cities.clone() {
            angry.cities[c].defy_resolution_anger_timer = length;
        }
        assert!(refusal_anger(&angry, us, vs, 0) > 0, "not for two");
        assert_eq!(refusal_anger(&angry, us, vs, length), 0, "over by the time the call is settled");
        // A refusal not settled yet counts as the timer it will be.
        let mut refused = crate::testkit::copy_of(&g);
        happy_room(&mut refused, us, 5);
        let id = refused.crusade_call_council(vs, target).expect("a crusade");
        let i = refused.crusade_index(id).unwrap();
        let k = refused.crusades[i].calls.iter().position(|x| x.player == us).unwrap();
        refused.crusades[i].calls[k].answer = Some(Pledge::Strength(1));
        assert_eq!(refusal_anger(&refused, us, vs, 0), 0);
        refused.crusades[i].calls[k].answer = Some(Pledge::Refuse);
        assert!(refusal_anger(&refused, us, vs, 0) > 0);
        // Happiness to spare everywhere: only the membership is lost.
        happy_room(&mut g, us, 20);
        assert!(price > 0 && refusal_anger(&g, us, vs, 0) == 0);
        assert_eq!(answer(&g).0, Pledge::Refuse);
    }

    /// A member wants no crusade it would refuse to join, nor one that costs it more than the war is worth;
    /// one it gains by it votes for. It never defies the council over the price.
    #[test]
    fn a_war_resolution_is_worth_its_call_less_our_answer() {
        let (mut g, us, target, vs) = council_of(3, 120);
        let d = g.d;
        let team = g.players[us].team;
        g.team_declare_war(team, target, true, None);
        let leader = g.team_get_leader_id(target).unwrap();
        let vote = d.votes.keys().find(|&v| d.votes[v].force_war).expect("the war resolution");
        let data = ffh_core::structs::VoteSelectionSubData { vote, player: Some(leader), city: None, other_player: None, text: String::new() };
        let worth = |g: &Game| crate::council::value(g, &crate::council::seen(g, us), &data, vs);
        let mine = |g: &Game| council_answer(g, us, vs, target, &crate::victory::plan(g, us)).expect("a member is called");
        // Happiness to spare: it would refuse, and keep its army.
        happy_room(&mut g, us, 20);
        assert!(mine(&g).1, "{:?}", mine(&g));
        assert!(worth(&g) < 0);
        // At the cap it would pay rather than refuse: dear all the same.
        happy_room(&mut g, us, 0);
        let (gold, refuses) = mine(&g);
        assert!(!refuses && gold < -200, "{gold}");
        assert!((-100..0).contains(&worth(&g)), "{}", worth(&g));
        // Rich cities to share out: worth it.
        for c in g.players[leader].cities.clone() {
            g.city_set_population(c, 200);
        }
        let (gold, refuses) = mine(&g);
        assert!(!refuses && gold > 0, "{gold}");
        assert_eq!(worth(&g), 200);
    }
}
