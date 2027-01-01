//! Diplomacy: war plans, war declarations, peace, which deals to accept.
//!
//! - The rules keep the C++ AI counters (`team_ai_do_counter`: at war / at peace / war plan
//!   state); war success is counted by combat.
//! - War (C++ `AI_doWar`, simplified): when at peace, every few turns an aggressive enough
//!   leader picks a reachable, weaker, disliked neighbour and starts preparing
//!   (`WARPLAN_PREPARING_TOTAL`: production builds an army, stacks gather on the rally city
//!   nearest the target); the war is declared once the army is ready (or preparation drags on).
//!   The willingness is a deterministic function of the turn and the leader's `iMaxWarRand`,
//!   so the AI draws nothing from the game RNG.
//! - Peace: when the war goes badly (war success and power against us), or drags on without
//!   gains, a peace treaty is offered through a real deal the other side's controller judges.
//!
//! Relations are a small explicit score (alignment, religion, shared borders, war history, the
//! wrongs it remembers, the Trust spell) instead of the C++ attitude machinery.

use std::cell::RefCell;
use std::collections::BTreeMap;

use ffh_core::controller::OfferVerdict;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::TradeData;
use ffh_core::telemetry::{Obj, Outcome, Prediction};
use ffh_data::*;

use crate::view::View;

/// Power ratio (ours * 100 / their defensive power) at which the AI judges itself decisively
/// stronger than a rival -- strong enough to commit to total war (conquering the civ) rather than
/// a limited land grab. Reused as the "stronger than its neighbour" bar for guns-vs-butter siege
/// research (`research::siege_offense`), so both read the same notion of clear superiority.
pub(crate) const TOTAL_WAR_RATIO: i64 = 140;

/// Turns of war after which a winner sells the war (the cash-out), or takes the enemy's peace,
/// even while its operation against them is under way ([`crate::campaign::under_way`]): ten
/// turns before peace can be made, then the march.
const MARCH_ON_TURNS: i32 = 30;

/// Why [`judge_offer`] refuses a peace while the march on holds ([`marches_on`]).
const MARCH_ON_REFUSAL: &str = "war continues while a city of yours can be taken";

/// The terms of [`relation`] (what each is, and its value), in its order; they sum to it. The
/// human's diplomacy screen shows them as the reasons of an attitude.
pub fn relation_parts(g: &Game, p: PlayerId, other: PlayerId) -> Vec<(&'static str, i32)> {
    let a = &g.players[p];
    let b = &g.players[other];
    let mut out = Vec::new();
    if crate::grand_plan::partners(g, p, other) {
        out.push(("win together", 3));
    }
    match (a.alignment, b.alignment) {
        (Some(x), Some(y)) if x != y => out.push(("different alignment", -(x.idx() as i32 - y.idx() as i32).abs() * 2)),
        (Some(_), Some(_)) => out.push(("same alignment", 1)),
        _ => {}
    }
    match (g.player_get_state_religion(p), g.player_get_state_religion(other)) {
        (Some(x), Some(y)) if x == y => out.push(("same state religion", 2)),
        (Some(_), Some(_)) => out.push(("different state religion", -1)),
        _ => {}
    }
    let (ta, tb) = (a.team, b.team);
    if g.teams[ta].ai_at_war_counter[tb] > 0 {
        out.push(("war between us", -1));
    }
    // The wrongs `p` remembers of `other` (the rules' memories, which fade: ffh-core
    // `player_add_memory`, `player_do_memory_decay`), each its own term.
    for (mem, label) in MEMORY_TERMS {
        let n = memory_part(g, p, mem, a.ai_memory_count[other][mem]);
        if n != 0 {
            out.push((label, n));
        }
    }
    if g.team_is_open_borders(ta, tb) {
        out.push(("open borders", 1));
    }
    let trade = trade_part(crate::caravans::trade_share_pct(g, p, tb));
    if trade != 0 {
        out.push(("trade between us", trade));
    }
    // Members of one council (C++ `AI_getCivicShareAttitude`; the Overcouncil +6, the
    // Undercouncil +2 on FfH's scale, halved like the modifiers below).
    let share: i32 = a.civics.iter().flatten().filter(|&&c| b.civics.iter().any(|&x| x == Some(c))).map(|&c| shared_civic_part(g.d, c)).sum();
    if share != 0 {
        out.push(("fellow council member", share));
    }
    // The Trust spell (Spirit III, once a game: "Raises other leaders' attitudes towards you")
    // only sets the feat; its effect is the AI's attitude, as in FfH (C++
    // `CvPlayerAI::AI_getTrustAttitude`: +4, about one attitude step on that scale). Here 2 is a
    // step: Cautious to Pleased, Pleased to Friendly.
    if b.feat_accomplished[FeatType::FEAT_TRUST] {
        out.push(("the Trust spell", 2));
    }
    // The rules' attitude modifiers (C++ `AI_getAttitudeExtra`: FfH's events and spells; the cards,
    // docs/CARDS.md: a civilization's birth, a city bought or annexed) and a born civilization's leaning toward an
    // alignment (`Player::alignment_attitude`). They are on FfH's scale, where 4 is about a step;
    // here 2 is one, so they count half (as the Trust spell does).
    let extra = a.ai_attitude_extra[other] / 2;
    if extra != 0 {
        out.push(("attitude modifier", extra));
    }
    if let Some(alignment) = b.alignment {
        let lean = a.alignment_attitude[alignment] / 2;
        if lean != 0 {
            out.push(("alignment leaning", lean));
        }
    }
    // Gifts received and demands paid in the last turns (ffh-core `tribute`).
    let (gifts, demands) = g.tribute_relations(p, other);
    if gifts > 0 {
        out.push(("gifts", gifts));
    }
    if demands < 0 {
        out.push(("demands paid", demands));
    }
    out
}

/// What two players that both hold `civic` add to their relation for it ([`relation_parts`]).
pub fn shared_civic_part(d: &GameData, civic: CivicType) -> i32 {
    d.civics[civic].attitude_share_mod / 2
}

/// The term of [`relation_parts`] for trade routes that bring `share` percent of a player's commerce.
fn trade_part(share: i64) -> i32 {
    match share {
        i64::MIN..=9 => 0,
        10..=29 => 1,
        30..=49 => 2,
        _ => 3,
    }
}

/// The memories [`relation_parts`] weighs, with their labels: the wrongs of the owner's decision
/// of 2026-11-18 (FFH2's other memories are not read).
pub const MEMORY_TERMS: [(MemoryType, &str); 2] = [(MemoryType::MEMORY_DECLARED_WAR, "declared war on us"), (MemoryType::MEMORY_TOOK_CITY, "took our cities")];

/// A memory term of [`relation_parts`] is at most this many points either way.
pub const MEMORY_TERM_CAP: i32 = 3;

/// The term of [`relation_parts`] for `count` memories `mem` held by player `p`: `count x` its
/// leader's `memory_attitude_percent / 100` (C++ `AI_getMemoryAttitude`, FfH's scale: 4 about a
/// step), halved to this scale (2 a step) as the rules' attitude modifiers are, capped at
/// [`MEMORY_TERM_CAP`]. 0 without a leader. The screens read it to state what an act will do
/// ([`memory_added`]).
pub fn memory_part(g: &Game, p: PlayerId, mem: MemoryType, count: i32) -> i32 {
    let percent = g.players[p].personality_type.map_or(0, |l| g.d.leader_heads[l].memory_attitude_percent[mem]);
    // FfH's points (count x percent / 100) at half, rounded half away from zero, so that a single
    // wrong always counts (a city taken, -1.5 FfH points, is -1 here; a declared war -2).
    let v = count * percent;
    let half = if v < 0 { -((-v + 100) / 200) } else { (v + 100) / 200 };
    half.clamp(-MEMORY_TERM_CAP, MEMORY_TERM_CAP)
}

/// How far one more memory `mem` of `of` moves player `p`'s relation toward `of` now: the term
/// with the count + 1 less the term now (0 at the cap, and for a human, who has no attitude).
pub fn memory_added(g: &Game, p: PlayerId, of: PlayerId, mem: MemoryType) -> i32 {
    if g.players[p].human {
        return 0;
    }
    let count = g.players[p].ai_memory_count[of][mem];
    memory_part(g, p, mem, count + 1) - memory_part(g, p, mem, count)
}

/// Relation of player `p` towards `other`: < 0 hostile, > 0 friendly.
pub fn relation(g: &Game, p: PlayerId, other: PlayerId) -> i32 {
    relation_parts(g, p, other).iter().map(|t| t.1).sum()
}

/// The terms of [`attitude`]'s score: [`relation_parts`], and the war itself while at war.
pub fn attitude_parts(g: &Game, p: PlayerId, towards: PlayerId) -> Vec<(&'static str, i32)> {
    let mut out = relation_parts(g, p, towards);
    if g.at_war(g.players[p].team, g.players[towards].team) {
        out.push(("at war", -2));
    }
    out
}

/// The attitude of a score (the sum of [`attitude_parts`]).
pub fn attitude_of_score(r: i32) -> AttitudeType {
    match r {
        i32::MIN..=-4 => AttitudeType::ATTITUDE_FURIOUS,
        -3..=-1 => AttitudeType::ATTITUDE_ANNOYED,
        0 => AttitudeType::ATTITUDE_CAUTIOUS,
        1..=2 => AttitudeType::ATTITUDE_PLEASED,
        _ => AttitudeType::ATTITUDE_FRIENDLY,
    }
}

/// Attitude from the relation score (C++ `AI_getAttitude` thresholds are not reproduced).
pub fn attitude(g: &Game, p: PlayerId, towards: PlayerId) -> AttitudeType {
    if p == towards {
        return AttitudeType::ATTITUDE_FRIENDLY;
    }
    attitude_of_score(attitude_parts(g, p, towards).iter().map(|t| t.1).sum())
}

pub(crate) fn is_team_leader(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    g.player_ids().into_iter().find(|&q| g.players[q].alive && g.players[q].team == team) == Some(p)
}

/// May `p` and `other` make a deal: both can contact the other (`CvPlayer::canContact`: met, not
/// a war under a civic without diplomacy with enemies -- the Bannor's Crusade -- nor one too young to
/// end). C++ `AI_doDiplo` asks only the proposer's side; both are asked here. It also
/// refuses a player FfH has just created (its temporary-player timer), a vassal's own peace and a
/// permanent war or peace, which the AI-to-AI deals ignored too.
pub(crate) fn can_talk(g: &Game, p: PlayerId, other: PlayerId) -> bool {
    g.player_can_contact(p, other) && g.player_can_contact(other, p)
}

/// The alive (non-barbarian) leader player of a team.
pub(crate) fn team_leader(g: &Game, t: TeamId) -> Option<PlayerId> {
    g.player_ids().into_iter().find(|&q| g.players[q].alive && g.players[q].team == t)
}

/// The power (the scale of `UnitInfo::power_value`) a city guard of type `guard` stands for in the
/// AI's power comparisons ([`team_guard_power`]): the power of the trainable land unit type with
/// the most defence that is no more than the guard's (of those, the most powerful); at least 1.
fn guard_equivalent_power(d: &GameData, guard: UnitType) -> i64 {
    let def = d.units[guard].defense_rating();
    d.units
        .keys()
        .map(|u| &d.units[u])
        .filter(|i| i.city_guard == 0 && i.production_cost > 0 && i.power_value > 0 && i.domain_type == Some(DomainType::DOMAIN_LAND) && i.defense_rating() <= def)
        .max_by_key(|i| (i.defense_rating(), i.power_value))
        .map_or(1, |i| i.power_value.max(1) as i64)
}

/// The power the city guards of team `t` (and of its vassals) add to its defensive power in the
/// AI's comparisons: one city's guard squad, the mean of its cities' ([`guard_equivalent_power`]
/// each). Guards have no power of their own in the rules (docs/SIEGES.md), yet they hold a city as
/// the soldiers they replaced did, and the war gates were set on garrisons of soldiers, which
/// count in the power: without the guards every civilization's defensive power read low, and the
/// gates opened twice as often (the guardrail of 2026-12-01). Counted whole (every guard of the
/// empire), the gates hardly opened: unlike soldiers, guards never gather, and an army meets them
/// one city at a time.
fn team_guard_power(g: &Game, t: TeamId) -> i64 {
    let mut by_type: BTreeMap<UnitType, i64> = BTreeMap::new();
    let mut cities = 0i64;
    for p in g.player_ids() {
        let pl = &g.players[p];
        if !pl.alive || !(pl.team == t || g.teams[pl.team].vassal[t]) {
            continue;
        }
        cities += pl.cities.len() as i64;
        for &u in &pl.units {
            if g.units.contains(u) && g.unit_is_city_guard(u) {
                *by_type.entry(g.units[u].unit_type).or_insert(0) += 1;
            }
        }
    }
    by_type.into_iter().map(|(ut, n)| n * guard_equivalent_power(g.d, ut)).sum::<i64>() / cities.max(1)
}

/// The guard power of the teams whose power `team_get_defensive_power(t)` counts (`t`, its vassals
/// and those of its defensive-pact partners that `answers` says count).
fn defensive_guard_power(g: &Game, t: TeamId, answers: impl Fn(TeamId) -> bool) -> i64 {
    g.team_ids()
        .into_iter()
        .filter(|&o| !g.team_is_barbarian(o) && g.team_is_alive(o) && !g.team_is_a_vassal(o) && (t == o || g.teams[t].vassal[o] || g.teams[t].defensive_pact[o] && answers(o)))
        .map(|o| team_guard_power(g, o))
        .sum()
}

/// `Game::team_get_defensive_power` with the city guards' power ([`guard_equivalent_power`]).
pub(crate) fn defensive_power(g: &Game, t: TeamId) -> i64 {
    g.team_get_defensive_power(t) as i64 + defensive_guard_power(g, t, |_| true)
}

/// `Game::team_defensive_power_against` with the city guards' power.
pub(crate) fn defensive_power_against(g: &Game, target: TeamId, declarer: TeamId) -> i64 {
    g.team_defensive_power_against(target, declarer) as i64 + defensive_guard_power(g, target, |_| g.team_pacts_answer(declarer, target))
}

/// The defensive power `team` faces in the war it is fighting with `target`, with the city guards'
/// power: of `target`'s pact partners, those that joined the war (at war with us too). A partner that
/// stayed out when the war was declared stays out.
fn defensive_power_in_war(g: &Game, target: TeamId, team: TeamId) -> i64 {
    let joined = |o: TeamId| g.at_war(team, o);
    let soldiers: i64 = g
        .civ_team_ids()
        .filter(|&o| g.team_is_alive(o) && !g.team_is_a_vassal(o) && (o == target || g.teams[target].vassal[o] || g.teams[target].defensive_pact[o] && joined(o)))
        .map(|o| g.team_get_power(o, true) as i64)
        .sum();
    soldiers + defensive_guard_power(g, target, joined)
}

/// The edge of `team` in its war with `target`, in percent, measured as the gate that chose the war
/// measures it ([`territory_check`]): our power with that of the target's other enemies
/// ([`dogpile_power`]), against what defends the target ([`defensive_power_in_war`]).
pub(crate) fn war_edge(g: &Game, team: TeamId, target: TeamId) -> i64 {
    (g.team_get_power(team, true) as i64 + dogpile_power(g, team, target)) * 100 / defensive_power_in_war(g, target, team).max(1)
}

/// Our attack units (army roles), alive or in training.
pub fn army_size(g: &Game, p: PlayerId) -> i32 {
    let pl = &g.players[p];
    let mut n = 0;
    for a in [UnitAIType::UNITAI_ATTACK, UnitAIType::UNITAI_ATTACK_CITY, UnitAIType::UNITAI_COLLATERAL, UnitAIType::UNITAI_COUNTER] {
        n += pl.ai_num_ai_units[a];
    }
    n
}

/// Our city nearest to a city of `target` on its landmass.
fn border_city(g: &Game, p: PlayerId, target: TeamId) -> Option<PlotIdx> {
    let mut best: Option<(i32, CityId)> = None;
    for &c in &g.players[p].cities {
        let area = g.map.plots[g.city_plot(c)].area;
        for q in g.player_ids() {
            if !g.players[q].alive || g.players[q].team != target {
                continue;
            }
            for &o in &g.players[q].cities {
                if g.map.plots[g.city_plot(o)].area != area {
                    continue;
                }
                let d = g.plot_distance(g.cities[c].x, g.cities[c].y, g.cities[o].x, g.cities[o].y);
                if best.map_or(true, |b| (d, c) < b) {
                    best = Some((d, c));
                }
            }
        }
    }
    best.map(|(_, c)| g.city_plot(c))
}

/// Army units within 3 plots of the city where the campaign gathers them for a war against `target`
/// (`campaign::gathering_plot`): the force staged for it. While the campaign has no operation against it,
/// of our city nearest to a city of theirs (on a shared landmass).
pub(crate) fn staged_army(g: &Game, p: PlayerId, target: TeamId) -> i32 {
    let Some(rally) = crate::campaign::gathering_plot(g, p, target).or_else(|| border_city(g, p, target)) else { return 0 };
    let (rx, ry) = g.map.xy(rally);
    let army = [UnitAIType::UNITAI_ATTACK, UnitAIType::UNITAI_ATTACK_CITY, UnitAIType::UNITAI_COLLATERAL, UnitAIType::UNITAI_COUNTER];
    g.players[p]
        .units
        .iter()
        .filter(|&&u| g.units[u].ai_type.is_some_and(|a| army.contains(&a)) && g.plot_distance(g.units[u].x, g.units[u].y, rx, ry) <= 3)
        .count() as i32
}

/// Army we want before declaring a prepared war: a squad more than before the starting squads
/// (docs/START.md). Every player starts with a field squad of attack units, which [`army_size`]
/// counts, and every capital with a home squad, so the five a player was given are not most of a
/// war's army: counted without it, the AI declared nearly twice the wars for a fifth more cities
/// taken (docs/START.md, "The whole package").
pub fn army_needed_for_war(g: &Game, p: PlayerId, target: TeamId) -> i32 {
    let their_cities = g.teams[target].num_cities;
    (4 + g.player_squad_places(p) + g.players[p].cities.len() as i32 / 2 + their_cities / 2).min(14)
}

/// The turns a war on `target` is prepared at most (fewer against one whose ending's timer runs,
/// [`crate::ending::no_peace`]).
pub(crate) fn longest_wait(g: &Game, p: PlayerId, target: TeamId) -> i32 {
    if crate::ending::no_peace(g, p, target) {
        crate::ending::THRONE_WAIT
    } else {
        40
    }
}

/// The team we are preparing war against (C++ `WARPLAN_PREPARING_*`).
pub fn preparing_target(g: &Game, team: TeamId) -> Option<TeamId> {
    g.team_ids().into_iter().find(|&o| o != team && g.team_is_alive(o) && !g.teams[team].at_war[o] && g.team_ai_is_sneak_attack_preparing(team, o))
}

/// A shared landmass with `target`, and a way over it.
fn by_land(g: &Game, team: TeamId, target: TeamId, ways: &LandWays) -> bool {
    reach_distance(g, team, target).is_some() && ways.way(g, team, target)
}

/// An overseas city of `target` that `p` can ship an army to.
fn by_sea(g: &Game, p: PlayerId, target: TeamId) -> bool {
    team_leader(g, target).is_some_and(|q| crate::naval::amphibious_city(g, p, q).is_some())
}

/// Can an army of `p` get to `target` at all? A war prepared on a team it cannot is dropped.
pub fn can_reach(g: &Game, p: PlayerId, target: TeamId) -> bool {
    by_land(g, g.players[p].team, target, &LandWays::default()) || by_sea(g, p, target)
}

/// Distance (plots) from our nearest city to their nearest city, if both have cities in a
/// shared land area.
pub(crate) fn reach_distance(g: &Game, team: TeamId, other: TeamId) -> Option<i32> {
    let mut best: Option<i32> = None;
    for p in g.player_ids() {
        if !g.players[p].alive || g.players[p].team != team {
            continue;
        }
        for &c in &g.players[p].cities {
            let ac = g.map.plots[g.city_plot(c)].area;
            for q in g.player_ids() {
                if !g.players[q].alive || g.players[q].team != other {
                    continue;
                }
                for &o in &g.players[q].cities {
                    if g.map.plots[g.city_plot(o)].area != ac {
                        continue;
                    }
                    let d = g.plot_distance(g.cities[c].x, g.cities[c].y, g.cities[o].x, g.cities[o].y);
                    best = Some(best.map_or(d, |b: i32| b.min(d)));
                }
            }
        }
    }
    best
}

/// Per team: may land units and ships of `team` enter its borders once `team` is at war with `target`:
/// friendly, barbarian, or under open borders with us, at war with us, `target`, or a team that
/// joins its side at the declaration (its vassals, its master, and its defensive pacts that answer).
pub(crate) fn open_teams(g: &Game, team: TeamId, target: TeamId) -> Vec<bool> {
    let declared = !g.at_war(team, target) && !g.team_is_barbarian(target);
    let pacts = declared && g.team_pacts_answer(team, target);
    g.team_ids()
        .map(|o| {
            o == team
                || o == target
                || g.team_is_barbarian(o)
                || g.at_war(team, o)
                || g.team_is_friendly_territory(team, Some(o))
                || g.team_is_open_borders(team, o)
                || declared && (g.teams[o].vassal[target] || g.teams[target].vassal[o])
                || pacts && g.teams[o].defensive_pact[target]
        })
        .collect()
}

/// Has an army of `team` a way by land from one of its cities to a city of `target` it has seen, once
/// they are at war? [`reach_distance`] measures plots and asks for no way. A flood over the land its
/// ordinary land units enter: not impassable (unless it climbs peaks), not in borders closed to it
/// ([`open_teams`]), and Causeways and crossable straits; unrevealed land counts as open. One flood
/// over the landmass: ask it after the cheap tests, through a review's [`LandWays`].
pub(crate) fn land_way(g: &Game, team: TeamId, target: TeamId) -> bool {
    let open = open_teams(g, team, target);
    let (climbs, ferries) = (g.team_peak_movement(team), g.team_strait_crossing(team));
    let enters = |q: PlotIdx| {
        let plot = &g.map.plots[q];
        if !plot.revealed[team] {
            return !g.plot_is_water(q);
        }
        if g.plot_is_impassable(q) && !(climbs && g.plot_is_peak(q) && !plot.feature_type.is_some_and(|f| g.d.features[f].impassable)) {
            return false;
        }
        if g.plot_is_water(q) && !g.plot_is_land_bridge(q) && !(ferries && g.plot_is_strait(q)) {
            return false;
        }
        g.plot_get_team(q).is_none_or(|o| open[o.idx()])
    };
    let mut asked = vec![false; g.map.num_plots()];
    let mut next: Vec<PlotIdx> = Vec::new();
    for p in g.player_ids() {
        if g.players[p].alive && g.players[p].team == team {
            for &c in &g.players[p].cities {
                let q = g.city_plot(c);
                asked[q.idx()] = true;
                next.push(q);
            }
        }
    }
    while let Some(q) = next.pop() {
        let (x, y) = g.map.xy(q);
        for i in 0..DirectionType::NUM {
            let Some(r) = g.plot_direction(x, y, DirectionType::from_usize(i)) else { continue };
            if asked[r.idx()] {
                continue;
            }
            asked[r.idx()] = true;
            if !enters(r) {
                continue;
            }
            let plot = &g.map.plots[r];
            if plot.revealed[team] && plot.plot_city.is_some_and(|c| g.cities.contains(c) && g.city_team(c) == target) {
                return true;
            }
            next.push(r);
        }
    }
    false
}

/// The answers of [`land_way`] for one team in one review of its wars, each flooded at most once.
#[derive(Default)]
pub(crate) struct LandWays(RefCell<Vec<(TeamId, bool)>>);

impl LandWays {
    pub(crate) fn way(&self, g: &Game, team: TeamId, target: TeamId) -> bool {
        let known = self.0.borrow().iter().find(|e| e.0 == target).map(|e| e.1);
        known.unwrap_or_else(|| {
            let way = land_way(g, team, target);
            self.0.borrow_mut().push((target, way));
            way
        })
    }
}

pub fn manage(g: &mut Game, v: &View) {
    let p = v.p;
    if v.barbarian || !is_team_leader(g, p) {
        return;
    }
    let team = v.team;
    let turn = g.game_turn();

    let plan = crate::victory::plan(g, p); // victory-pursuit
    // Peace when the war goes badly or drags on without gains -- or, when we are clearly winning and
    // the war has run its course (>10 turns), a peace that converts our edge into reparations (gold)
    // instead of a valueless white peace (C++ `AI_doDiplo` peace build). A winner pursuing
    // conquest/domination against this enemy, or winning a total war (press_conquest), keeps fighting
    // to take cities rather than cashing out.
    for &enemy in &v.civ_enemies {
        let Some(other) = team_leader(g, enemy).filter(|&q| !g.players[q].human) else { continue };
        let Some(sought) = seeks_peace(g, p, enemy, &plan) else { continue };
        let SoughtPeace { winner_initiated, quiet, our_want, their_want, .. } = sought;
        let item = TradeData { item_type: TradeableItem::TRADE_PEACE_TREATY, data: 0, offering: false, hidden: false };
        if !can_talk(g, p, other) || !g.player_can_trade_item(p, other, &item, true) || !g.player_can_trade_item(other, p, &item, true) {
            continue;
        }
        // (Read only where the peace could be offered, after the trade check: a vassal, or a vassal
        // outside our bloc, makes no deal.)
        if keeps_marching(g, p, enemy, &sought) {
            continue;
        }
        let mut ours_list = vec![item.clone()];
        let mut theirs_list = vec![item];
        if their_want > our_want {
            // Winning: demand reparations from them (added to their side of the deal).
            let tribute = crate::trade::peace_tribute(g, p, other, their_want - our_want);
            // Fight on when the next city is close: a cash-out sells the war only when the tribute
            // pays for what the army at their gates is worth to us (the drop in our want for peace
            // that the forces at the front make; nothing when no army is near).
            if sought.cash_out() {
                let at_gates = end_war_val(g, team, enemy) - our_want;
                let worth = crate::trade::deal_val(g, p, other, &tribute, false, 1);
                if at_gates > 0 && worth < at_gates {
                    crate::trace!(g, p, "fights on against team {:?}: the next city is close (tribute {} < {})", enemy, worth, at_gates);
                    g.tel_decision(p, "peace", &format!("team {}", enemy.0), "fight_on", at_gates as i64, String::new);
                    if g.telemetry.on() {
                        let pr = Prediction::new("fight_on", Outcome::AnyCityCapturedFrom { team, victim: enemy }, crate::predict::FIGHT_ON_HORIZON, 100);
                        g.tel_prediction(p, pr.score(at_gates as i64).acted(true), || Obj::new().i("tribute", worth as i64).i("at_gates", at_gates as i64).end());
                    }
                    continue;
                }
            }
            theirs_list.extend(tribute);
        }
        let mut accept = g.controller(other).consider_offer(g, other, p, &ours_list, &theirs_list);
        // Losing, and the winner refuses the bare peace: sweeten it with a tribute of our own that
        // makes the peace worth it to them. (They may well take the bare one, and one short of
        // that is refused as the bare one is.)
        if !accept && our_want > their_want {
            if let Some(tribute) = crate::trade::closing_tribute(g, other, p, our_want - their_want) {
                ours_list.push(tribute);
                accept = g.controller(other).consider_offer(g, other, p, &ours_list, &theirs_list);
            }
        }
        if accept {
            crate::trace!(g, p, "peace with team {:?} after {} turns (we take {}, we give {})", enemy, g.teams[team].ai_at_war_counter[enemy], theirs_list.len() - 1, ours_list.len() - 1);
            g.tel_decision(p, "peace", &format!("team {}", enemy.0), if winner_initiated { "cash_out" } else if quiet { "quiet_war" } else { "want_peace" }, (their_want - our_want) as i64, String::new);
            g.implement_deal(p, other, &ours_list, &theirs_list, false);
            // Open borders again at once when the rules allow it and a trade route is a reason.
            if crate::caravans::open_borders_reason(g, p, other) {
                offer_open_borders(g, p, other);
            }
        }
    }

    // Trade with friendly neighbours every few turns (staggered): open borders, resources.
    if (turn + p.0 as i32) % 5 == 0 {
        trade(g, p);
        // A weaker civ's check against a stronger, warlike neighbour (pacts need peace all round).
        if v.civ_enemies.is_empty() {
            crate::pacts::seek(g, p);
        }
    }

    // While at war, pay a third AI (gold) to pile onto one of our enemies (C++ war bribe).
    if !v.civ_enemies.is_empty() {
        for bribee in g.player_ids() {
            if bribee == p {
                continue;
            }
            let bp = &g.players[bribee];
            if !bp.alive || bp.human || bp.team == team || g.player_is_barbarian(bribee) || !is_team_leader(g, bribee) || !g.teams[team].has_met[bp.team] {
                continue;
            }
            hire_war_ally(g, p, bribee, &plan);
        }
    }

    // The demonic side declares on lifeboats' owners at once (`ending::wars_now`): there is no time to
    // prepare a war, nor to end another one or a raid war first. (A probe's wars are its own, below.)
    if crate::probes::probe(g, p).is_none() {
        for target in crate::ending::wars_now(g, p) {
            // (An earlier declaration may have brought it in, or barred this one.)
            if !g.team_can_declare_war(team, target) {
                continue;
            }
            crate::trace!(g, p, "declares war on team {:?}: its lifeboat stands", target);
            g.tel_war_reason(team, target, || "a lifeboat of theirs stands".to_string());
            g.team_declare_war(team, target, true, Some(WarPlanType::WARPLAN_TOTAL));
        }
    }

    // A raid war's enemy is a war target like any other: the raid war becomes a war when the
    // enemy passes the war of expansion's bar (docs/RAIDS.md, section 13).
    if !crate::grand_plan::ordered_peace(g, p) && escalate_raid(g, p) {
        return;
    }

    // One war at a time (a raid war counts), but for a raid war that pays for itself beside it.
    if !v.civ_enemies.is_empty() {
        if turn >= 50 && (turn + p.0 as i32 * 3) % 5 == 0 && g.players[p].cities.len() >= 2 && !crate::grand_plan::ordered_peace(g, p) {
            declare_raid(g, p);
        }
        return;
    }
    // A probe's wars (probes.rs): its own targets and declarations, or none.
    if crate::ext::war(g, p) {
        return;
    }

    // A prepared war: declare when the army is ready, or give up when the target is gone.
    if let Some(target) = preparing_target(g, team) {
        // Reachable by land (a shared landmass, and a way over it) or by sea (an overseas city we can
        // ship an army to).
        let ways = LandWays::default();
        // Once Armageddon has begun, the war the ending calls for comes before the one we were preparing.
        if crate::ending::truce(g, p, target) && victory_war(g, p, &plan, &ways).is_some_and(|(t, _)| t != target) {
            crate::trace!(g, p, "drops its war plan on team {:?} for the ending's rival", target);
            g.team_ai_set_war_plan(team, target, None, true);
            crate::grand_plan::dropped(g, p, target, "ending");
            return;
        }
        let by_land = by_land(g, team, target, &ways);
        let reachable = by_land || by_sea(g, p, target);
        if !reachable || !g.team_can_declare_war(team, target) {
            g.team_ai_set_war_plan(team, target, None, true);
            crate::grand_plan::dropped(g, p, target, "unreachable");
            return;
        }
        let army = army_size(g, p);
        let needed = army_needed_for_war(g, p, target);
        let ready = army >= needed && crate::grand_plan::mustered(g, p, target);
        let waited = g.teams[team].ai_war_plan_state_counter[target];
        // An expert declares with the army already at the border: the war's first turns are
        // spent fighting, not marching while the enemy mobilises (and the war's first ten turns,
        // before peace can be made, are not spent on the road).
        let staged = by_land && staged_army(g, p, target) * 3 >= army_needed_for_war(g, p, target) * 2 || crate::naval::invasion_ready(g, p, target, by_land);
        if waited >= 5 && !(ready && staged) {
            crate::trace!(g, p, "war on team {:?} not declared yet: army {} of {}, spike's attackers together {}, staged {} (prepared {} turns)", target, army, needed, crate::grand_plan::mustered(g, p, target), staged, waited);
        }
        let longest = longest_wait(g, p, target);
        // On the last turn of our casus belli a ready army does not wait to be staged: from the next
        // turn on the war would cost the full war weariness and bring in the target's pact partners.
        let last_turn = by_land && g.team_casus_belli(team, target).is_some_and(|c| c.until.is_some_and(|u| u <= turn));
        if ready && (staged && waited >= 5 || last_turn) || waited >= longest {
            // The last chance to change our mind (MNAI `AI_doWar`): a target that no longer passes
            // the gate that chose it -- new pacts behind it, its cities no longer takeable, a
            // friendship since -- is dropped, the army kept for the next choice.
            // So is one the long wait has not found half an army for: the wait ends a march to the
            // border, not a war nobody was trained for (but on the Endless Winter's holder).
            let gate = if army * 2 < needed && !crate::ending::no_peace(g, p, target) { Err("no_army") } else if crate::grand_plan::ordered_war(g, p, target) { Ok(()) } else { still_a_target(g, p, target, &plan, ways) };
            if let Err(why) = gate {
                crate::trace!(g, p, "drops its war plan on team {:?}: it no longer passes the gate ({}, prepared {} turns)", target, why, waited);
                g.tel_decision(p, "war_drop", why, "recheck_dropped", waited as i64, String::new);
                predict_war(g, p, target, false, waited);
                g.team_ai_set_war_plan(team, target, None, true);
                crate::grand_plan::dropped(g, p, target, why);
                return;
            }
            crate::trace!(g, p, "declares war on team {:?} (army {}, prepared {} turns)", target, army_size(g, p), waited);
            predict_war(g, p, target, true, waited);
            g.tel_war_reason(team, target, || format!("{} after {} turns: army {} of {}", if ready && staged && waited >= 5 { "army ready" } else if ready && last_turn { "last turn of the casus belli" } else { "waited long" }, waited, army_size(g, p), army_needed_for_war(g, p, target)));
            let plan = if g.teams[team].ai_war_plan[target] == Some(WarPlanType::WARPLAN_PREPARING_LIMITED) { WarPlanType::WARPLAN_LIMITED } else { WarPlanType::WARPLAN_TOTAL };
            g.team_declare_war(team, target, true, Some(plan));
        }
        return;
    }

    // The plan's spike has its attacker: the army is massed as for any war. (Not once Armageddon has
    // begun and the ending calls for another war: `victory_war`, below.)
    if let Some(target) = crate::grand_plan::strike_target(g, p).filter(|&t| !crate::ending::truce(g, p, t)) {
        crate::trace!(g, p, "prepares war on team {:?} for its spike", target);
        g.tel_war_reason(team, target, || "spike".to_string());
        g.tel_decision(p, "war_prep", &format!("team {}", target.0), "spike", 0, String::new);
        g.team_ai_set_war_plan(team, target, Some(WarPlanType::WARPLAN_PREPARING_TOTAL), false);
        return;
    }

    // Start preparing a war: rarely, against a weaker, disliked neighbour we can reach. Not with one
    // city, but for the demonic side in the ending: the Infernals often hold only Carcosa, and their legion.
    let one_city = g.players[p].cities.len() < 2 && crate::ending::stance(g, p) != crate::ending::Stance::Destroy;
    if turn < 50 || (turn + p.0 as i32 * 3) % 5 != 0 || one_city {
        return;
    }
    // victory-pursuit: a war our victory plan calls for (a rival about to win, our domination
    // or conquest) needs no roll and no grudge.
    let ways = LandWays::default();
    if let Some((target, why)) = victory_war(g, p, &plan, &ways) {
        crate::trace!(g, p, "prepares war on team {:?} for the victory plan ({})", target, why);
        g.tel_war_reason(team, target, || format!("victory plan ({why})"));
        g.tel_decision(p, "war_prep", &format!("team {}", target.0), "victory_plan", 0, String::new);
        g.team_ai_set_war_plan(team, target, Some(WarPlanType::WARPLAN_PREPARING_TOTAL), false);
        return;
    }
    // Greedy expansion by war: prepare war on the reachable rival whose territory we can take at
    // acceptable risk, for the best gain -- no dice roll and no grudge requirement. A civ uses the
    // military power it has to take land whenever the opportunity is good (domination and conquest
    // are this greedy rule run to its conclusion; the victory planner no longer drives wars).
    // Flavour biases the bar, not the drive: a war-eager leader (low C++ iMaxWarRand) strikes at
    // near parity and will hit anyone, a cautious one needs a clear edge and spares civs it likes.
    let broke = crate::production::financial_trouble(g, p);
    if broke && g.player_calculate_gold_rate(p) < 0 && crate::economy::spend_pct(g, p) == 0 {
        crate::trace!(g, p, "would expand by war but is bankrupt");
        return;
    }
    let mut bar = war_bar(g, p);
    bar.ways = ways;
    let mut best: Option<(TeamId, Target)> = None;
    // Telemetry: every target that passed the gates, with its score.
    let mut scored: Vec<(TeamId, i64)> = Vec::new();
    for other in g.player_ids() {
        let Some(t) = territory_target(g, p, &bar, other, false) else { continue };
        let ot = g.players[other].team;
        if !crate::grand_plan::may_expand_by_war(g, p, ot) {
            continue;
        }
        scored.push((ot, t.score));
        if best.as_ref().map_or(true, |(_, b)| t.score > b.score) {
            best = Some((ot, t));
        }
    }
    if let Some((target, t)) = best {
        let plan = if t.ratio >= TOTAL_WAR_RATIO { WarPlanType::WARPLAN_PREPARING_TOTAL } else { WarPlanType::WARPLAN_PREPARING_LIMITED };
        let why = if t.allies > 0 { "dogpile" } else { "territory" };
        crate::trace!(g, p, "prepares war on team {:?} to take territory ({:?}, power ratio {}, its enemies' power {})", target, plan, t.ratio, t.allies);
        if g.telemetry.on() {
            let (ratio, allies, need_ratio) = (t.ratio, t.allies, bar.need_against(g, p, target));
            g.tel_war_reason(team, target, || {
                if allies > 0 {
                    format!("dogpile (power ratio {ratio} with its enemies' {allies}, needed {need_ratio})")
                } else {
                    format!("territory (power ratio {ratio}, needed {need_ratio})")
                }
            });
            let names: Vec<(String, i64)> = scored.iter().map(|&(t, s)| (format!("team {}", t.0), s)).collect();
            g.tel_decision(p, "war_prep", &format!("team {}", target.0), why, t.score, || ffh_core::telemetry::tel_alts(names.iter().map(|(n, s)| (n.as_str(), *s))));
        }
        g.team_ai_set_war_plan(team, target, Some(plan), false);
        crate::grand_plan::adopt(g, p, target, plan == WarPlanType::WARPLAN_PREPARING_TOTAL);
    } else if !crate::grand_plan::ordered_peace(g, p) {
        // No war of expansion: a raid that pays (docs/RAIDS.md, section 13).
        declare_raid(g, p);
    }
}

/// Why `p` seeks peace with an enemy ([`seeks_peace`]), and what peace is worth to each side
/// ([`end_war_val_seen`]).
pub(crate) struct SoughtPeace {
    /// The war goes badly or drags on ([`want_peace`]).
    pub wanted: bool,
    /// We are winning and would sell the war for reparations.
    pub winner_initiated: bool,
    /// Nothing happens in the war ([`quiet_war`]).
    pub quiet: bool,
    pub our_want: i32,
    pub their_want: i32,
}

impl SoughtPeace {
    /// Is the tribute the only reason for this peace?
    pub fn cash_out(&self) -> bool {
        self.winner_initiated && !self.wanted && !self.quiet
    }
}

/// Does `p` seek peace with `enemy` now, and why; `None` when it does not. For its offers to AIs
/// ([`manage`]) and to humans (`offers.rs`) alike.
pub(crate) fn seeks_peace(g: &Game, p: PlayerId, enemy: TeamId, plan: &crate::victory::Plan) -> Option<SoughtPeace> {
    let team = g.players[p].team;
    // A war we were ordered to fight ends as its order says, or lost.
    if holds_ordered_war(g, p, team, enemy) {
        return None;
    }
    let our_want = end_war_val_seen(g, team, enemy); // iOurValue: how much WE want peace
    let their_want = end_war_val_seen(g, enemy, team); // iTheirValue: how much THEY want peace
    let spike = crate::grand_plan::wants_peace(g, p, enemy) == Some(false);
    let victory_war = spike || crate::victory::wants_conquest(plan) || crate::victory::rival_team(g, plan) == Some(enemy);
    // Don't sell a conquest war we are winning: press on to take cities instead (see press_conquest).
    let winner_initiated = their_want > our_want && g.teams[team].ai_at_war_counter[enemy] > 10 && !victory_war && !press_conquest(g, team, enemy) && !crate::vassals::holds_capital(g, team, enemy);
    // A probe's peace (probes.rs): the Turtle and the Expand seek it, the Rush fights on while
    // it can take a city.
    let stance = crate::ext::peace(g, p, enemy);
    if stance == Some(false) {
        return None;
    }
    let wanted = stance.unwrap_or_else(|| want_peace(g, team, enemy, plan));
    if stance.is_none() && crate::ending::no_peace(g, p, enemy) {
        return None;
    }
    // A war where nothing happens ends (MNAI): neither side has an army at the other's cities.
    let quiet = !wanted && quiet_war(g, team, enemy);
    (wanted || winner_initiated || quiet).then_some(SoughtPeace { wanted, winner_initiated, quiet, our_want, their_want })
}

/// Does `p` keep the war it would sell (`sought`) because its army is on its way? The cash-out after
/// ten turns sold wars declared with the army a march away from their cities before it arrived (the
/// war's stacks committed to a city of theirs, the force covering it, the ring two plots out
/// within reach). Not past [`MARCH_ON_TURNS`] of war.
pub(crate) fn keeps_marching(g: &Game, p: PlayerId, enemy: TeamId, sought: &SoughtPeace) -> bool {
    let counter = g.teams[g.players[p].team].ai_at_war_counter[enemy];
    if !sought.cash_out() || counter > MARCH_ON_TURNS {
        return false;
    }
    let Some((city, eta)) = crate::campaign::under_way(g, p, enemy) else { return false };
    crate::trace!(g, p, "fights on against team {:?}: its army marches on {} ({} turns from it)", enemy, g.cities[city].name, eta);
    g.tel_decision(p, "peace", &format!("team {}", enemy.0), "march_on", eta as i64, || Obj::new().i("city", city.0 as i64).i("counter", counter as i64).i("eta", eta as i64).end());
    true
}

/// What a raid war must bring in, in turns of our whole commerce, on a target as strong as we are: the
/// goodwill, the deals and the open borders it ends, and the war it may turn into.
const RAID_WAR_TURNS: i32 = 2;

/// The gold a raid war on team `ot` must bring player `p` to be worth declaring: [`RAID_WAR_TURNS`] of its
/// commerce, by the target's power over ours (half at least, since the ill will is there whatever its power),
/// half as much when the raid is deniable (the Council of Esus: no ill will), and twice as much beside
/// another war.
fn raid_war_cost(g: &Game, p: PlayerId, ot: TeamId, second: bool) -> i32 {
    let team = g.players[p].team;
    let commerce: i32 = g.players[p].cities.iter().map(|&c| g.city_yield_rate(c, YieldType::YIELD_COMMERCE)).sum();
    let ratio = (g.team_get_power(ot, true) as i64 * 100 / g.team_get_power(team, true).max(1) as i64).clamp(50, 300) as i32;
    let deniable = g.player_get_state_religion(p).is_some_and(|r| g.d.religions[r].deniable_raids);
    commerce * RAID_WAR_TURNS * ratio / 100 * if second { 2 } else { 1 } / if deniable { 2 } else { 1 }
}

/// The raider's rule (docs/AI.md, "Raid wars"): a team leader preparing no war, in no raid war, with a small
/// land army at home to send (the raiding party), declares a raid war when the raid it would make pays for
/// it. The candidates are the reachable neighbours (a shared landmass, within 16 plots) it has met, likes
/// less than Pleased and may declare a raid on (no vassal or master of ours, no treaty holding) where the
/// party's raid walk finds a countryside plot now (`plunder::raid_spot`, within the raid war's quiet window,
/// `raid_wars::walk_turns`); the one whose raid takes most over its cost ([`raid_war_cost`]) is declared on,
/// and the party sets out the same turn. Nobody's traits are asked for: the forecast holds what they are
/// worth.
///
/// At peace with every civilization, on the turns the war of expansion is considered, when no target
/// passes its bar. Beside a war of conquest (`second`) also only with an army that war can spare
/// (`raid_wars::spare_party`), before Armageddon, with no city of ours in peril, and on a target neither
/// stronger than us nor a vassal (its master would come too): the raided side may turn the raid war into a
/// war. True if it declared.
pub(crate) fn declare_raid(g: &mut Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    let second = g.team_ids().any(|o| o != team && !g.team_is_barbarian(o) && g.team_is_alive(o) && g.teams[team].at_war[o]);
    if preparing_target(g, team).is_some() || g.team_ids().any(|o| g.team_in_raid_war(team, o)) || second && crate::ending::under_an_ending(g) {
        return false;
    }
    let mut cands: Vec<PlayerId> = Vec::new();
    for q in g.player_ids() {
        let ot = g.players[q].team;
        if ot == team || !g.players[q].alive || g.player_is_barbarian(q) || g.players[q].cities.is_empty() || !is_team_leader(g, q) {
            continue;
        }
        if !g.teams[team].has_met[ot] || !g.team_can_declare_raid(team, ot) {
            continue;
        }
        if g.teams[team].vassal[ot] || g.teams[ot].vassal[team] {
            continue;
        }
        if second && (g.team_is_a_vassal(ot) || g.team_get_power(ot, true) > g.team_get_power(team, true)) {
            continue;
        }
        // Peace treaties hold for a while.
        if g.teams[team].ai_at_peace_counter[ot] < 10 && g.teams[team].ai_has_met_counter[ot] > 10 {
            continue;
        }
        if !reach_distance(g, team, ot).is_some_and(|d| d <= 16) || attitude(g, p, q) >= AttitudeType::ATTITUDE_PLEASED {
            continue;
        }
        cands.push(q);
    }
    if cands.is_empty() {
        return false;
    }
    let mut fv = crate::view::View::new(g, p);
    if second && !fv.peril.is_empty() {
        return false;
    }
    let party = if second { crate::raid_wars::spare_party(g, &mut fv) } else { crate::raid_wars::party_candidate(g, p) };
    let Some(party) = party else { return false };
    let Some(grp) = g.armies[party].group else { return false };
    let Some(u) = g.group_get_head_unit(grp) else { return false };
    // The best: (percent of the cost its raid takes, how little we like it, it, where from).
    let mut best: Option<(i32, i32, PlayerId, crate::plunder::RaidSpot)> = None;
    for q in cands {
        let ot = g.players[q].team;
        let theirs = move |g: &Game, _: &crate::view::View, c: CityId| g.cities.contains(c) && g.players[g.cities[c].owner].team == ot;
        let Some(spot) = crate::plunder::raid_spot(g, &mut fv, grp, u, party, crate::raid_wars::walk_turns(g), 0, &theirs) else { continue };
        let pays = spot.take(g) * 100 / raid_war_cost(g, p, ot, second).max(1);
        let dislike = -relation(g, p, q);
        g.tel_decision(p, "raid_war", "weighs", if pays >= 100 { "pays" } else { "dear" }, pays as i64, String::new);
        if pays >= 100 && best.is_none_or(|b| (pays, dislike) > (b.0, b.1)) {
            best = Some((pays, dislike, q, spot));
        }
    }
    let Some((pays, _, q, spot)) = best else { return false };
    let ot = g.players[q].team;
    let why = if second { "second_front" } else { "pays" };
    crate::trace!(g, p, "raid war: declares a raid on team {:?} ({}, {}% of its cost, party {:?} to {:?}, {} turns)", ot, why, pays, party, g.map.xy(spot.plot), spot.turns);
    g.tel_decision(p, "raid_war", "declares", why, pays as i64, String::new);
    g.team_declare_raid(team, ot, true);
    if g.groups.contains(grp) && g.units.contains(u) {
        g.tel_decision(p, "raid_war", "party", "sets_out", 1, String::new);
        crate::plunder::raid_set_out(g, &mut fv, grp, u, spot);
    }
    true
}

/// A raid war (docs/RAIDS.md, section 13) becomes a war: on the turns the war of expansion is
/// considered, with no war of conquest under way, the raid war's enemy that passes its gate
/// (`territory_target`, the same bar as any target) with the best score is declared war on (the
/// rules escalate the raid war). True if it declared.
fn escalate_raid(g: &mut Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    let turn = g.game_turn();
    if turn < 50 || (turn + p.0 as i32 * 3) % 5 != 0 || g.players[p].cities.len() < 2 {
        return false;
    }
    let civ = |g: &Game, o: TeamId| o != team && g.team_is_alive(o) && !g.team_is_barbarian(o);
    if !g.team_ids().any(|o| civ(g, o) && g.team_in_raid_war(team, o)) || g.team_ids().any(|o| civ(g, o) && g.team_at_full_war(team, o)) {
        return false;
    }
    let bar = war_bar(g, p);
    let mut best: Option<(TeamId, Target)> = None;
    for other in g.player_ids() {
        let ot = g.players[other].team;
        if !g.team_in_raid_war(team, ot) {
            continue;
        }
        let Some(t) = territory_target(g, p, &bar, other, false) else { continue };
        if best.as_ref().map_or(true, |(_, b)| t.score > b.score) {
            best = Some((ot, t));
        }
    }
    let Some((target, t)) = best else { return false };
    let side = if g.team_raid_side(team, target) == ffh_core::raid_war::RaidSide::Raider { "raider" } else { "raided" };
    crate::trace!(g, p, "raid war: declares war on team {:?}, which passes the war bar (power ratio {}, needed {})", target, t.ratio, bar.need_ratio);
    g.tel_decision(p, "raid_war", "escalates", side, t.score, String::new);
    let (ratio, need) = (t.ratio, bar.need_ratio);
    g.tel_war_reason(team, target, || format!("raid war escalated (power ratio {ratio}, needed {need})"));
    let plan = if t.ratio >= TOTAL_WAR_RATIO { WarPlanType::WARPLAN_TOTAL } else { WarPlanType::WARPLAN_LIMITED };
    g.team_declare_war(team, target, true, Some(plan));
    true
}

/// The power edge player `p`'s leader needs to start a war of expansion, and whether it spares
/// civs it likes. iMaxWarRand is the leader's propensity to start total war -- LOW = eager. It maps
/// to the power edge we require over the target's defence: eager leaders accept near parity (even a
/// slight underdog, acceptable risk for a warmonger), cautious ones want clear superiority. A broke
/// empire wants a bigger edge (a captured city has to pay for itself in plunder and land).
pub(crate) struct WarBar {
    pub need_ratio: i64,
    pub spare_friends: bool,
    /// The ways by land asked for so far with this bar.
    pub ways: LandWays,
    ours: i64,
}

impl WarBar {
    /// The edge `p` needs to choose a war on team `target`: more by the percent of its commerce that comes
    /// from trade with it, which the war ends. For the choice only: preparing the war ends the open
    /// borders, and the routes close with them.
    pub(crate) fn need_against(&self, g: &Game, p: PlayerId, target: TeamId) -> i64 {
        self.need_ratio * (100 + crate::caravans::trade_share_pct(g, p, target)) / 100
    }
}

pub(crate) fn war_bar(g: &Game, p: PlayerId) -> WarBar {
    let leader = g.players[p].personality_type.map(|l| &g.d.leader_heads[l]);
    let broke = crate::production::financial_trouble(g, p);
    let war_rand = leader.map_or(150, |l| l.max_war_rand);
    let need_ratio = (80 + war_rand as i64 / 4).clamp(85, 180) + if broke { 30 } else { 0 };
    WarBar {
        need_ratio,
        spare_friends: war_rand > 80,
        ways: LandWays::default(),
        ours: g.team_get_power(g.players[p].team, true).max(1) as i64,
    }
}

/// A war of expansion against one civ, as [`territory_target`] scores it.
pub(crate) struct Target {
    pub score: i64,
    /// Our power (with `allies`) per 100 of their defensive power.
    pub ratio: i64,
    /// The power of their current enemies counted with ours (dogpile).
    pub allies: i64,
}

/// The power bar against a team we hold a casus belli against, in percent of the leader's bar.
const CASUS_BELLI_BAR_PCT: i64 = 90;
/// What a casus belli adds to a target's score: as much as the opposed alignment.
const CASUS_BELLI_SCORE: i64 = 30;

/// The power of `target`'s current enemies other than `team` (MNAI `AI_doWar`'s dogpile power):
/// a civ at war is a weaker target than its defensive power says, its army busy on another front.
/// An enemy that does not share a landmass with it counts half (its war is fought over water).
pub(crate) fn dogpile_power(g: &Game, team: TeamId, target: TeamId) -> i64 {
    let mut sum = 0;
    for t in g.team_ids() {
        // (Our vassals' power is in ours.)
        if t == team || t == target || g.teams[t].vassal[team] || !g.team_is_alive(t) || g.team_is_barbarian(t) || !g.at_war(t, target) {
            continue;
        }
        let power = g.team_get_power(t, false) as i64;
        sum += if reach_distance(g, t, target).is_some() { power } else { power / 2 };
    }
    sum
}

/// The war-of-expansion gate against `other`'s team (see `manage`): met, can be declared on, at
/// peace for a while, not a friend a cautious leader spares, our power edge (with the power of its
/// current enemies) over its defensive power at the leader's bar (higher against a trading partner,
/// [`WarBar::need_against`]), and a city we can
/// reach and take. `recheck`: the same test just before the declaration, with 10% slack on the bar
/// (a prepared army is not given up for a small swing).
pub(crate) fn territory_target(g: &Game, p: PlayerId, bar: &WarBar, other: PlayerId, recheck: bool) -> Option<Target> {
    territory_check(g, p, bar, other, recheck).ok()
}

/// [`territory_target`], or the test the target fails.
fn territory_check(g: &Game, p: PlayerId, bar: &WarBar, other: PlayerId, recheck: bool) -> Result<Target, &'static str> {
    let team = g.players[p].team;
    let op = &g.players[other];
    if !op.alive || op.team == team || g.player_is_barbarian(other) || op.cities.is_empty() {
        return Err("gone");
    }
    let ot = op.team;
    // A vassal's cities are its master's to defend, and the war is with the master: the master is
    // weighed as a target of its own (`grand_plan::review_spike` ends a war plan on a vassal too).
    if g.team_is_a_vassal(ot) {
        return Err("vassal");
    }
    if !g.teams[team].has_met[ot] || !g.team_can_declare_war(team, ot) {
        return Err("cannot_declare");
    }
    if crate::grand_plan::partners(g, p, other) {
        return Err("partner");
    }
    // Peace treaties hold for a while (a raid war's enemy is at war with us).
    if !g.team_in_raid_war(team, ot) && g.teams[team].ai_at_peace_counter[ot] < 10 && g.teams[team].ai_has_met_counter[ot] > 10 {
        return Err("treaty");
    }
    let rel = relation(g, p, other);
    // A cautious leader does not attack a civ it likes; a war-eager one takes any opening.
    if bar.spare_friends && rel > 1 {
        return Err("friend");
    }
    let theirs = defensive_power_against(g, ot, team).max(1);
    let allies = dogpile_power(g, team, ot);
    let ratio = (bar.ours + allies) * 100 / theirs;
    // A casus belli halves the war's weariness, and it runs out (its pact partners stay out too,
    // which the power above has counted).
    let casus_belli = g.team_casus_belli(team, ot).is_some();
    let need = bar.need_against(g, p, ot) * if casus_belli { CASUS_BELLI_BAR_PCT } else { 100 } / 100;
    if ratio < if recheck { need * 9 / 10 } else { need } {
        return Err("power");
    }
    // Reachable and takeable: by land (a shared landmass within 16 plots, whose weakest city
    // our best trainable attacker can take, with a way there: `land_way`), or, failing that, by sea (an overseas city we
    // can ship an army to and take -- `amphibious_city` already checks its takeability). No
    // hardcoded unit or stat; reachability from the flood/distance helpers.
    // At the re-check the army is massed at the border: our best attacker need only match their
    // weakest city's best defender (the 120% fortification margin selects wars, see AI_LOG "Wars").
    let near = reach_distance(g, team, ot).filter(|&d| d <= 16);
    let takeable = near.is_some() && can_take_cities_at(g, p, other, if recheck { 100 } else { 120 });
    let land = near.filter(|_| takeable && bar.ways.way(g, team, ot));
    let dist = match land {
        Some(d) => d,
        None => match crate::naval::amphibious_city(g, p, other) {
            Some(a) => a.dist,
            None if near.is_some() && !takeable => return Err("not_takeable"),
            None => return Err("unreachable"),
        },
    };
    // Flavor bias (secondary): prefer striking a rival of the opposed alignment -- the
    // good/evil conflict at the heart of FFH. Added only to the score, so it re-ranks targets
    // we can already reach and take (the reachability/takeability gate above has run); it never
    // makes us attack an unreachable civ, so it cannot trade away the greedy territory-grab.
    let flavor = {
        let good = g.d.ty::<AlignmentType>("ALIGNMENT_GOOD");
        let evil = g.d.ty::<AlignmentType>("ALIGNMENT_EVIL");
        let (us, them) = (g.players[p].alignment, op.alignment);
        if (us == good && them == evil) || (us == evil && them == good) { 30 } else { 0 }
    };
    // Greedy gain: a bigger edge, more and closer cities; minus how much we like them; a
    // flavor nudge toward alignment-opposites.
    let score = ratio - dist as i64 * 6 - rel as i64 * 15 + op.cities.len() as i64 * 10 + flavor + if casus_belli { CASUS_BELLI_SCORE } else { 0 };
    Ok(Target { score, ratio, allies })
}

/// Does team `target` still pass a gate that would choose it now: the victory
/// plan's (a rival about to win; our domination or conquest) or the war of expansion's, with slack (a first version kept takeability's 120% margin and dropped half the wars: docs/AI_LOG.md, "Round 7c").
/// `Err` names the test the war of expansion's gate fails (for traces and telemetry).
fn still_a_target(g: &Game, p: PlayerId, target: TeamId, plan: &crate::victory::Plan, ways: LandWays) -> Result<(), &'static str> {
    let mut bar = war_bar(g, p);
    bar.ways = ways;
    let mut why = "gone";
    for q in g.player_ids().into_iter().filter(|&q| g.players[q].alive && g.players[q].team == target) {
        if (plan.rival.is_some_and(|(r, race)| r == q && victory_target(g, p, q, rival_ratio(race), &bar.ways).is_some())) || (crate::victory::wants_conquest(plan) && victory_target(g, p, q, 100, &bar.ways).is_some()) {
            return Ok(());
        }
        match territory_check(g, p, &bar, q, true) {
            Ok(_) => return Ok(()),
            Err(e) => why = e,
        }
    }
    Err(why)
}

/// C++ `AI_doDiplo` war-bribe (CvPlayerAI.cpp:13986): while at war, pay a third AI (`bribee`, at
/// peace with us) gold to declare war on one of our enemies (C++ pays a tech first: technology is in
/// no deal here). Deterministic (ffh-ai draws no RNG): the targets are tried from the enemy the bribee
/// is most hostile to (`AI_getAttitudeWeight`) down, the payment is gold worth the whole price to the
/// bribee (`trade::gold_for_price`); the C++ random target/tech picks and the
/// 1/`DeclareWarTradeRand` roll are replaced by value-ranked picks and a deterministic staggered
/// cadence. The bribee's `consider_offer` is the final judge (its `AI_declareWarTrade` gates + value
/// test), so an underpriced or refused offer does nothing. We never pay our victory rival (project
/// "do not prop up a rival" rule). Argument order for the price follows the C++ offer path
/// (this = briber, eWarTeam = target, eTeam = bribee); the bribee re-derives the same value in its
/// `consider_offer`.
fn hire_war_ally(g: &mut Game, p: PlayerId, bribee: PlayerId, plan: &crate::victory::Plan) {
    let (team, bribee_team) = (g.players[p].team, g.players[bribee].team);
    if g.at_war(team, bribee_team) || crate::victory::rival_team(g, plan) == Some(bribee_team) || !can_talk(g, p, bribee) {
        return;
    }
    // Deterministic cadence (replaces the getDeclareWarTradeRand roll); staggered by the pair.
    let period = g.players[p].personality_type.map_or(1, |l| g.d.leader_heads[l].declare_war_trade_rand).max(1);
    if (g.game_turn() + 7 * p.0 as i32 + 3 * bribee.0 as i32).rem_euclid(period) != 0 {
        return;
    }
    // Target: an enemy of ours the bribee is not at war with, not already dogpiled, that the bribee
    // can be bribed to attack. The one the bribee is most hostile to first (C++ picks by weight x rand).
    let cap = 2.max(g.team_ids().filter(|&t| g.team_is_alive(t) && !g.team_is_barbarian(t)).count() as i32 / 2);
    let mut targets: Vec<(i64, TeamId)> = Vec::new();
    for target in g.team_ids() {
        if !g.team_is_alive(target) || !g.at_war(team, target) || g.at_war(bribee_team, target) || g.team_get_at_war_count(target, true) >= cap {
            continue;
        }
        let item = TradeData { item_type: TradeableItem::TRADE_WAR, data: target.0 as i32, offering: false, hidden: false };
        if !g.player_can_trade_item(bribee, p, &item, true) {
            continue;
        }
        targets.push((attitude_weight(team_attitude(g, bribee_team, target)), target));
    }
    targets.sort();
    for (_, target) in targets {
        // The whole price in gold the bribee values at its own percentage, or no offer.
        let price = declare_war_trade_val(g, team, target, bribee_team);
        let (gold, paid) = crate::trade::gold_for_price(g, p, bribee, price);
        crate::trade::tel_gold_give(g, p, "war_bribe", gold, paid);
        if paid <= 0 {
            continue;
        }
        let ours = vec![crate::trade::gold_item(paid)];
        let theirs = vec![TradeData { item_type: TradeableItem::TRADE_WAR, data: target.0 as i32, offering: false, hidden: false }];
        crate::trace!(g, p, "bribes {:?} to war team {:?} (pay {} gold, price {})", bribee, target, paid, price);
        if g.controller(bribee).consider_offer(g, bribee, p, &ours, &theirs) {
            g.implement_deal(p, bribee, &ours, &theirs, false);
            return;
        }
    }
}

/// The team holding a clear lead in the world: a share of the world (score) at least 1.5 times the
/// runner-up's, as the victory planner reads a lead (`victory::active`). What a human sees on the
/// scoreboard.
pub(crate) fn clear_leader(g: &Game) -> Option<TeamId> {
    let scores = g.world_scores();
    let mut teams: Vec<(TeamId, i64)> = Vec::new();
    for q in g.civ_player_ids() {
        let pl = &g.players[q];
        if !pl.alive || g.team_is_barbarian(pl.team) {
            continue;
        }
        match teams.iter_mut().find(|(t, _)| *t == pl.team) {
            Some(e) => e.1 += scores[q.idx()] as i64,
            None => teams.push((pl.team, scores[q.idx()] as i64)),
        }
    }
    teams.sort_by_key(|&(t, s)| (std::cmp::Reverse(s), t));
    match teams.as_slice() {
        [(t, a), (_, b), ..] if a * 2 >= b * 3 => Some(*t),
        _ => None,
    }
}

/// `p` offers open borders to the AI player `other` when it is Pleased with it, or one attitude step
/// less with a trade-route reason (caravans.rs: a route of ours to their cities, or of theirs into
/// ours), it prepares no war on it, and the rules let both trade the item; `other` answers by its
/// own rule. Whether the deal
/// was made.
pub(crate) fn offer_open_borders(g: &mut Game, p: PlayerId, other: PlayerId) -> bool {
    let (team, ot) = (g.players[p].team, g.players[other].team);
    if g.team_is_open_borders(team, ot) || g.at_war(team, ot) || g.players[other].human || !can_talk(g, p, other) || preparing_target(g, team) == Some(ot) {
        return false;
    }
    let rel = relation(g, p, other);
    let why = if rel < 1 { crate::caravans::open_borders_why(g, p, other) } else { None };
    let step = if why.is_some() { crate::caravans::OPEN_BORDERS_STEP } else { 0 };
    if rel + step < 1 {
        return false;
    }
    let item = TradeData { item_type: TradeableItem::TRADE_OPEN_BORDERS, data: 0, offering: false, hidden: false };
    if !(g.player_can_trade_item(p, other, &item, true) && g.player_can_trade_item(other, p, &item, true)) {
        // (The rules allow the item once either team has a tech with `open_borders_trading`.)
        let tech = g.team_is_open_borders_trading(team) || g.team_is_open_borders_trading(ot);
        g.tel_decision(p, "caravan", "open_borders", if tech { "item_refused" } else { "no_tech" }, 1, String::new);
        return false;
    }
    if let Some(w) = why {
        g.tel_decision(p, "caravan", "open_borders", match w { "own" => "route_reason_offer_own", "army" => "army_reason_offer", _ => "route_reason_offer_inbound" }, 1, String::new);
    }
    let ours = vec![item.clone()];
    let theirs = vec![item];
    if g.controller(other).consider_offer(g, other, p, &ours, &theirs) {
        crate::trace!(g, p, "open borders with {:?}", other);
        if why.is_some() {
            g.tel_decision(p, "caravan", "open_borders", if why == Some("army") { "army_reason_signed" } else { "route_reason_signed" }, 1, String::new);
        }
        g.implement_deal(p, other, &ours, &theirs, false);
        return true;
    }
    false
}

/// Open borders, resource and map trades with the AI leaders of teams we know and like well enough.
fn trade(g: &mut Game, p: PlayerId) {
    let team = g.players[p].team;
    for other in g.player_ids() {
        let op = &g.players[other];
        if other == p || !op.alive || op.human || op.team == team || g.player_is_barbarian(other) || !is_team_leader(g, other) {
            continue;
        }
        let ot = op.team;
        if !g.teams[team].has_met[ot] || g.at_war(team, ot) || !can_talk(g, p, other) {
            continue;
        }
        let rel = relation(g, p, other);
        // Open borders (trade routes, passage).
        offer_open_borders(g, p, other);
        if rel <= 0 {
            demand_gold(g, p, other);
        }
        if rel < 0 {
            continue;
        }
        // A resource of theirs we want, paid for with a surplus of ours or with gold.
        resource_trade(g, p, other);
        map_trade(g, p, other);
    }
}

/// Offer `other` a trade of world maps ([`trade::map_offer`][crate::trade::map_offer]), unless we
/// prepare a war on it; it judges the deal through its own `consider_offer`.
fn map_trade(g: &mut Game, p: PlayerId, other: PlayerId) {
    if preparing_target(g, g.players[p].team) == Some(g.players[other].team) {
        return;
    }
    let Some((ours, theirs)) = crate::trade::map_offer(g, p, other) else { return };
    if g.controller(other).consider_offer(g, other, p, &ours, &theirs) {
        crate::trace!(g, p, "trades maps with {:?}", other);
        g.implement_deal(p, other, &ours, &theirs, false);
    }
}

/// The least gold worth a demand: the payer thinks less of us for it (-1 for 30 turns).
const DEMAND_MIN_GOLD: i32 = 25;

/// Demand gold of the AI leader `other`, whom `p` does not like: what a much stronger neighbour can
/// extort ([`max_extorted`]), at most the gold `other` parts with for that ([`crate::trade::gold_affordable`]).
/// `other` judges it through its own `consider_offer`, and pays no second one within the rules' pause.
/// Never of a human, a vassal or a master of ours, nor of a team we prepare a war on.
fn demand_gold(g: &mut Game, p: PlayerId, other: PlayerId) {
    let (team, ot) = (g.players[p].team, g.players[other].team);
    if g.players[other].human || g.teams[ot].vassal[team] || g.teams[team].vassal[ot] || preparing_target(g, team) == Some(ot) || g.demand_pause(other, p) > 0 {
        return;
    }
    let Ok(most) = max_extorted(g, other, p) else { return };
    // (The payer counts the gold at its worth to us when that is more than its own cost.)
    let worth = most as i64 * 100 / crate::trade::gold_trade_value_percent(g, p).max(1) as i64;
    let gold = crate::trade::gold_affordable(g, other, most as i64).min(worth as i32);
    if gold < DEMAND_MIN_GOLD {
        return;
    }
    let theirs = vec![crate::trade::gold_item(gold)];
    if !g.player_can_trade_item(other, p, &theirs[0], true) {
        return;
    }
    let paid = g.controller(other).consider_offer(g, other, p, &[], &theirs);
    crate::trace!(g, p, "demands {} gold of {:?}: {}", gold, other, if paid { "paid" } else { "refused" });
    g.tel_decision(p, "demand", &format!("player {}", other.0), if paid { "paid" } else { "refused" }, gold as i64, String::new);
    if paid {
        // (As the diplomacy screen does: the payer remembers the demand.)
        g.implement_proposal(p, other, &[], &theirs);
    }
}

/// Offer `other` a resource trade ([`trade::buy_resource_offer`][crate::trade::buy_resource_offer]
/// builds the deal); the AI leader `other` judges it through its own `consider_offer`.
fn resource_trade(g: &mut Game, p: PlayerId, other: PlayerId) {
    let Some((ours, theirs)) = crate::trade::buy_resource_offer(g, p, other) else { return };
    if g.controller(other).consider_offer(g, other, p, &ours, &theirs) {
        let got = BonusType::from_usize(theirs[0].data as usize);
        crate::trace!(g, p, "buys {} from {:?}", g.d.bonuses[got].base.type_, other);
        g.implement_deal(p, other, &ours, &theirs, false);
    }
}

/// Our best trainable land attacker's effective city-attack strength (x100), and whether we
/// can train a siege engine. `None` when we have no capital to train from. No hardcoded unit:
/// every land attacker the capital can train is weighed (combat + damage types, city-attack
/// bonus), siege engines noted for the bombard discount.
pub(crate) fn best_trainable_attack(g: &Game, p: PlayerId) -> Option<(i32, bool)> {
    let d = g.d;
    let c = g.players[p].capital_city.filter(|&c| g.cities.contains(c))?;
    let mut best_attack = 0;
    let mut siege = false;
    for u in d.units.keys() {
        let info = &d.units[u];
        if info.domain_type != Some(DomainType::DOMAIN_LAND) || info.attack_rating() <= 0 || info.only_defensive {
            continue;
        }
        if !g.city_offers_unit(c, u) || !g.city_can_train(c, u, false, false, false, false) {
            continue;
        }
        // (With the promotions it starts with.)
        let own = 100 + g.player_new_unit_stats(p, u)[StatType::Attack.idx()];
        best_attack = best_attack.max(info.attack_rating() * own / 1000 * (100 + info.city_attack_modifier.max(0)));
        siege |= info.bombard_rate > 0;
    }
    Some((best_attack, siege))
}

/// A unit type's strength (x100) as a city defender: its defense strength with its city
/// defense bonus.
fn defender_strength(info: &UnitInfo) -> i32 {
    let def = if info.defense_rating() > 0 { info.defense_rating() } else { info.attack_rating() } / 10;
    def * (100 + info.city_defense_modifier.max(0))
}

/// The strength (x100) of city `c`'s best defender as we see it (fortified city bonuses), or
/// `None` when the city plot is not revealed to our team. The garrison (stealthed units left out)
/// is read through fog ([`crate::view::sees_units`], the owner's call: docs/AI.md, "Fog of war").
fn city_best_defense(g: &Game, p: PlayerId, c: CityId) -> Option<i32> {
    let team = g.players[p].team;
    let cp = g.city_plot(c);
    if !g.map.plots[cp].revealed[team] {
        return None;
    }
    let other = g.cities[c].owner;
    let mut best = 0;
    for &e in &g.map.plots[cp].units {
        if g.units[e].owner != other || g.unit_is_invisible(e, team, false) {
            continue;
        }
        let info = &g.d.units[g.units[e].unit_type];
        if info.attack_rating() <= 0 {
            continue;
        }
        // A guard (docs/SIEGES.md) grows by the city's defence in a battle.
        let grow = if g.unit_is_city_guard(e) { g.city_guard_defense(c) } else { 0 };
        // (With its promotions.)
        let own = (100 + g.units[e].stat_pct[StatType::Defense.idx()]).max(0);
        best = best.max(defender_strength(info) * own / 100 * (100 + grow) / 100);
    }
    Some(best)
}

/// Can our best trainable attacker realistically take city `c`: its best defender (fortified in
/// the city, with city bonuses), siege engines lowering the bar. False when we cannot train an
/// attacker or the city plot is not revealed.
pub(crate) fn can_take_city(g: &Game, p: PlayerId, c: CityId) -> bool {
    let Some((best_attack, siege)) = best_trainable_attack(g, p) else { return false };
    let Some(best_defense) = city_best_defense(g, p, c) else { return false };
    // Fortified in a city: roughly +50%; siege engines take most of that away.
    let needed = best_defense * if siege { 85 } else { 120 } / 100;
    best_attack >= needed
}

/// Can our units realistically take `other`'s cities: our best trainable attacker against
/// their weakest revealed city's best defender (fortified, with city bonuses), or siege
/// engines to wear the walls down.
fn can_take_cities(g: &Game, p: PlayerId, other: PlayerId) -> bool {
    can_take_cities_at(g, p, other, 120)
}

/// [`can_take_cities`] with `margin`% instead of the fortification's 120% (without siege engines).
pub(crate) fn can_take_cities_at(g: &Game, p: PlayerId, other: PlayerId, margin: i32) -> bool {
    take_cities_edge(g, p, other, margin).is_some_and(|(attack, needed)| attack >= needed)
}

/// What [`can_take_cities_at`] compares: our best trainable attacker's strength and what their
/// weakest city's best defender needs (after siege engines and our casters' softening). None when
/// we cannot train an attacker or see none of their cities.
fn take_cities_edge(g: &Game, p: PlayerId, other: PlayerId, margin: i32) -> Option<(i32, i32)> {
    let (best_attack, siege) = best_trainable_attack(g, p)?;
    // Their weakest city (the one we would attack first): its best defender.
    let mut weakest: Option<i32> = None;
    for &oc in &g.players[other].cities {
        if let Some(best) = city_best_defense(g, p, oc) {
            weakest = Some(weakest.map_or(best, |w: i32| w.min(best)));
        }
    }
    let best_defense = weakest?;
    // Fortified in a city: roughly +50%; siege engines take most of that away.
    let needed = best_defense * if siege { 85 } else { margin } / 100;
    // Our Mages' Fireballs soften the defenders first: a defender left at 80% of its
    // health fights at 80% of its strength.
    let soften = magic_soften_pct(g, p);
    if soften > 0 && best_attack < needed && best_attack >= needed * (100 - soften) / 100 {
        crate::trace!(g, p, "  magic war: our casters make {:?}'s cities takeable (attack {} against {} less {}%)", other, best_attack, needed, soften);
    }
    Some((best_attack, needed * (100 - soften) / 100))
}

/// Prediction ledger (docs/CALIBRATION.md): the war on `target` that `p` declares (`acted`) or
/// drops at the re-check takes a city of theirs. The estimator is `can_take_cities_at` at the
/// re-check's margin (yes/no), the score its edge in percent.
fn predict_war(g: &Game, p: PlayerId, target: TeamId, acted: bool, waited: i32) {
    if !g.telemetry.on() {
        return;
    }
    let Some(other) = team_leader(g, target) else { return };
    let team = g.players[p].team;
    let edge = take_cities_edge(g, p, other, 100);
    let takes = edge.is_some_and(|(a, n)| a >= n);
    let score = edge.map_or(0, |(a, n)| a as i64 * 100 / n.max(1) as i64);
    let takes_120 = can_take_cities_at(g, p, other, 120);
    let ratio = g.team_get_power(team, true) as i64 * 100 / defensive_power(g, target).max(1);
    let amphibious = reach_distance(g, team, target).is_none();
    let pr = Prediction::new("war_takes_city", Outcome::AnyCityCapturedFrom { team, victim: target }, crate::predict::WAR_HORIZON, if takes { 100 } else { 0 });
    g.tel_prediction(p, pr.score(score).acted(acted), || {
        Obj::new()
            .b("takes_120", takes_120)
            .i("power_ratio", ratio)
            .i("army", army_size(g, p) as i64)
            .i("needed", army_needed_for_war(g, p, target) as i64)
            .i("waited", waited as i64)
            .b("amphibious", amphibious)
            .i("their_cities", g.teams[target].num_cities as i64)
            .end()
    });
}

/// How much of a city defender's health our casters' damage takes before our attackers go in, in
/// percent: 10 for each caster of ours whose spells hurt (a Mage's Fireball:
/// 15 to 30 hit points on a fortified defender, but not every caster reaches every strike), 40 at
/// most. An expert who fights with Mages counts their Fireballs when he judges a city takeable;
/// without it a magic civilization judged its targets by its swords alone.
fn magic_soften_pct(g: &Game, p: PlayerId) -> i32 {
    let n = g.players[p].units.iter().filter(|&&u| crate::mana::is_caster(g, u) && crate::magic::damage_caster(g, u)).count() as i32;
    (n * 10).min(40)
}

/// The war our victory plan calls for (victory-pursuit): against the rival about to win, else,
/// when our goal is domination or conquest, against the weakest civ we can reach -- any civ we
/// can reach over land within 20 plots whose weakest city we can take, whose defensive power
/// is below ours (the rival's: below 1.5x ours). Returns the team and why.
/// The victory plan's war gate against `other` (see [`victory_war`]): its defensive power at most
/// `ratio_pct`% of our power, and a city we can take: over land within 20 plots with a way there
/// ([`land_way`]), or, failing that, an overseas one we can ship an army to
/// (`naval::amphibious_city`), as in [`territory_check`], or one near a wild gate of ours. The score.
fn victory_target(g: &Game, p: PlayerId, other: PlayerId, ratio_pct: i64, ways: &LandWays) -> Option<i64> {
    let team = g.players[p].team;
    let ours = g.team_get_power(team, true).max(1) as i64;
    let ot = g.players[other].team;
    if !g.players[other].alive || ot == team || g.player_is_barbarian(other) || g.players[other].cities.is_empty() {
        return None;
    }
    if !g.teams[team].has_met[ot] || !g.team_can_declare_war(team, ot) {
        return None;
    }
    if g.teams[team].ai_at_peace_counter[ot] < 10 && g.teams[team].ai_has_met_counter[ot] > 10 {
        return None;
    }
    let theirs = defensive_power_against(g, ot, team).max(1);
    if theirs * 100 > ours * ratio_pct {
        return None;
    }
    let land = reach_distance(g, team, ot).filter(|&d| d <= 20 && can_take_cities(g, p, other) && ways.way(g, team, ot));
    let dist = land.or_else(|| crate::naval::amphibious_city(g, p, other).map(|a| a.dist)).or_else(|| crate::wild_gates::reaches(g, team, ot))?;
    Some(ours * 100 / theirs - dist as i64 * 6)
}

/// How much stronger than us (their defense in percent of our power) a rival may be and still
/// be attacked for its victory: 150, and far more for a lifeboat ([`crate::ending::WAR_RATIO`]).
fn rival_ratio(race: crate::victory::Race) -> i64 {
    if race.goal == crate::victory::Goal::Lifeboat {
        crate::ending::WAR_RATIO
    } else {
        150
    }
}

/// Does `p` fight `rival` for the ending already, or could it begin that war now ([`victory_war`]'s gate)?
pub(crate) fn ending_war(g: &Game, p: PlayerId, rival: PlayerId) -> bool {
    g.at_war(g.players[p].team, g.players[rival].team) || victory_target(g, p, rival, crate::ending::WAR_RATIO, &LandWays::default()).is_some()
}

fn victory_war(g: &Game, p: PlayerId, plan: &crate::victory::Plan, ways: &LandWays) -> Option<(TeamId, &'static str)> {
    let broke = crate::production::financial_trouble(g, p);
    if broke && g.player_calculate_gold_rate(p) < 0 {
        return None;
    }
    let ok = |other: PlayerId, ratio_pct: i64| victory_target(g, p, other, ratio_pct, ways);
    if let Some((q, race)) = plan.rival {
        if ok(q, rival_ratio(race)).is_some() {
            return Some((g.players[q].team, if race.goal == crate::victory::Goal::Lifeboat { "a lifeboat" } else { "a rival close to victory" }));
        }
    }
    if !crate::victory::wants_conquest(plan) {
        return None;
    }
    let mut best: Option<(TeamId, i64)> = None;
    for other in g.player_ids() {
        if let Some(score) = ok(other, 100) {
            let ot = g.players[other].team;
            if best.map_or(true, |(_, s)| score > s) {
                best = Some((ot, score));
            }
        }
    }
    best.map(|(t, _)| (t, "domination or conquest"))
}

/// Power ratio (ours * 100 / their defensive power) at or above which a winner should press a war to
/// taking cities (conquest) rather than cash out for a token tribute -- an *overwhelming* edge (2x),
/// well above the `TOTAL_WAR_RATIO` = 140 bar for merely committing to a war. Below it (a 1-2x edge)
/// the enemy's cities are not reliably stormable, so a tribute peace is a sensible outcome and this
/// does not fire; at or above it, conquest is achievable and selling it for a tech forfeits the
/// primary goal. Tunable by A/B (the siege/launch bar is deliberately lower).
pub(crate) const PRESS_CONQUEST_RATIO: i64 = 200;

/// Are we overwhelmingly winning this war and should press it to taking cities rather than cashing
/// out for tribute? True when our power is at least `PRESS_CONQUEST_RATIO`% of the enemy's defensive
/// power -- a civ this far ahead can take cities, and conquest (the primary goal) must not be sold
/// for a secondary tech. Without this a strong civ tribute-farms a weak victim for the whole game
/// instead of finishing it; the plain victory-plan guard misses it because it keys on the civ's
/// overall victory goal, not on this war's power edge. The war plan is *not* used: an AI's active war
/// plan is overwritten to LIMITED/DOGPILE on declaration (never TOTAL), and the cash-out fires at the
/// first legal turn before war success accrues, so only the immediate power ratio is reliable. Both
/// the offer path (`manage`) and the acceptance path (`consider_offer`) consult this so a winner
/// neither offers nor accepts a peace that abandons a conquest it is winning.
pub(crate) fn press_conquest(g: &Game, team: TeamId, enemy: TeamId) -> bool {
    let ours = g.team_get_power(team, true).max(1) as i64;
    let theirs = defensive_power(g, enemy).max(1);
    ours * 100 >= theirs * PRESS_CONQUEST_RATIO
}

/// Team-level attitude as the leaders' attitude (ffh-ai has no team-averaged `AI_getAttitude`).
fn team_attitude(g: &Game, t: TeamId, towards: TeamId) -> AttitudeType {
    match (team_leader(g, t), team_leader(g, towards)) {
        (Some(a), Some(b)) => attitude(g, a, b),
        _ => AttitudeType::ATTITUDE_CAUTIOUS,
    }
}

/// C++ `AI_getAttitudeWeight` (CvTeamAI.cpp:3814): a signed weight used to bias the choice of which
/// enemy to bribe a third party against.
fn attitude_weight(a: AttitudeType) -> i64 {
    match a {
        AttitudeType::ATTITUDE_FURIOUS => -100,
        AttitudeType::ATTITUDE_ANNOYED => -40,
        AttitudeType::ATTITUDE_PLEASED => 50,
        AttitudeType::ATTITUDE_FRIENDLY => 100,
        _ => -5, // CAUTIOUS
    }
}

/// C++ `CvTeamAI::AI_declareWarTradeVal` (CvTeamAI.cpp:1932): the price `this_team` puts on declaring
/// war on `war_team` as a favour to `other_team`. Integer math byte-faithful (each `/` truncates).
/// Team attitude is the leaders' `attitude` (no team-averaged attitude in ffh-ai); `AI_isAllyLandTarget`
/// is unported and assumed false (the common case -> the x2 branch, a conservative upward bias on the
/// price); nukes are 0 in FfH 0.41. Widened to i64 to avoid the C++ `int` overflow on large powers.
pub(crate) fn declare_war_trade_val(g: &Game, this_team: TeamId, war_team: TeamId, other_team: TeamId) -> i32 {
    let mut v: i64 = 0;
    v += g.teams[war_team].num_cities as i64 * 10;
    v += g.team_get_total_population(war_team, true) as i64 * 2;
    let i_modifier: i64 = match team_attitude(g, other_team, war_team) {
        AttitudeType::ATTITUDE_ANNOYED => 25,
        AttitudeType::ATTITUDE_CAUTIOUS => 50,
        AttitudeType::ATTITUDE_PLEASED => 150,
        AttitudeType::ATTITUDE_FRIENDLY => 400,
        _ => 0, // FURIOUS
    };
    v *= (i_modifier + 100).max(0);
    v /= 100;
    let their_power = g.team_get_power(other_team, true) as i64;
    let war_power = g.team_get_power(war_team, true) as i64;
    v *= 50 + (100 * war_power) / (their_power + war_power + 1);
    v /= 100;
    v *= 2; // AI_isAllyLandTarget unported -> assume not an ally land target
    if !g.at_war(this_team, war_team) {
        v *= 3;
    } else {
        v *= 150;
        let ws = g.teams[this_team].ai_war_success[war_team] as i64;
        let pop = g.team_get_total_population(this_team, false) as i64;
        let inner = (100 * ws / (8 + pop)).min(100);
        v /= (100 + (50 * inner) / 100).max(1);
    }
    v += g.teams[other_team].num_cities as i64 * 20;
    v += g.team_get_total_population(other_team, true) as i64 * 15;
    if g.at_war(this_team, war_team) {
        let at_war_count = g.team_get_at_war_count(this_team, true) as i64;
        let mult: i64 = match team_attitude(g, other_team, this_team) {
            AttitudeType::ATTITUDE_PLEASED => (100 - at_war_count * 10).max(75),
            AttitudeType::ATTITUDE_FRIENDLY => (100 - at_war_count * 20).max(50),
            _ => 100, // FURIOUS / ANNOYED / CAUTIOUS
        };
        v *= mult;
        v /= 100;
    }
    v += g.team_get_num_nuke_units(war_team) as i64 * 250;
    v += g.team_get_num_nuke_units(other_team) as i64 * 150;
    if g.team_get_at_war_count(war_team, false) == 0 {
        v *= 2;
        for i in g.team_ids() {
            // (ffh_core::casus_belli: no pact partner answers a declarer holding a casus belli)
            if g.team_is_alive(i) && i != this_team && i != war_team && i != other_team && g.teams[war_team].defensive_pact[i] && g.team_pacts_answer(this_team, war_team) {
                v += g.teams[i].num_cities as i64 * 30;
                v += g.team_get_total_population(i, true) as i64 * 20;
            }
        }
    }
    v *= 60 + (140 * g.game_turn() as i64) / (g.estimate_end_turn as i64).max(1);
    v /= 100;
    let remainder = g.d.defines.diplomacy_value_remainder.max(1) as i64;
    v -= v.rem_euclid(remainder);
    if g.team_is_human(this_team) {
        v = v.max(remainder);
    }
    v as i32
}

/// C++ `CvTeamAI::AI_endWarVal` (CvTeamAI.cpp:992): value to `team` of ending its war with `enemy`.
/// Large when we are weak / losing, cut to a fifth once we dominate (>120% power) -- this gap is
/// what funds reparations at peace. Integer math throughout (each `/` truncates). The
/// warmonger-continue sub-factors needing unported strategy/financial state (DAGGER, financial
/// trouble, the maxWar/limitedWar/dogpileWar rands) are omitted; the land-ratio cut and the
/// war-plan multiplier -- both with ported inputs -- are kept. Cities-as-tribute is not valued here
/// (`AI_cityTradeVal` unported). Widened to i64 like the rest of this module's power math to avoid
/// the C++ `int` overflow on large late-game powers.
pub(crate) fn end_war_val(g: &Game, team: TeamId, enemy: TeamId) -> i32 {
    let mut v: i64 = 100;
    v += g.teams[team].num_cities as i64 * 3;
    v += g.teams[enemy].num_cities as i64 * 3;
    v += g.team_get_total_population(team, true) as i64;
    v += g.team_get_total_population(enemy, true) as i64;
    v += g.teams[enemy].ai_war_success[team] as i64 * 20; // how hard THEY have hit US
    let our_power = g.team_get_power(team, true).max(1) as i64;
    let their_power = defensive_power(g, enemy).max(1);
    v *= their_power + 10;
    v /= (our_power + 10).max(1); // FfH (Kael 04/23/2009): divide by OUR power only
    if our_power * 100 > their_power * 120 {
        v /= 5; // FfH: if we are >120% power, peace is worth a fifth
    }
    let our_plan = g.teams[team].ai_war_plan[enemy];
    let their_plan = g.teams[enemy].ai_war_plan[team];
    // Warmonger-continue block: only when we are not human and clearly stronger. C++ also folds in
    // DAGGER / financial-trouble / warRand sub-factors (unported strategy + financial state) --
    // omitted here; only the land-ratio cut has all inputs ported.
    if !g.team_is_human(team) && our_power > 120 * their_power / 100 {
        let land_ratio = g.team_get_total_land(team, true) as i64 * 100 / (g.team_get_total_land(enemy, true).max(1) as i64);
        if land_ratio > 120 {
            v = v * (9 * 100) / (10 * land_ratio);
        }
    }
    // War-plan multiplier (either side's plan toward the other).
    let total = (!g.team_is_human(team) && our_plan == Some(WarPlanType::WARPLAN_TOTAL))
        || (!g.team_is_human(enemy) && their_plan == Some(WarPlanType::WARPLAN_TOTAL));
    let dogpile = (!g.team_is_human(team) && our_plan == Some(WarPlanType::WARPLAN_DOGPILE) && g.team_get_at_war_count(enemy, true) > 1)
        || (!g.team_is_human(enemy) && their_plan == Some(WarPlanType::WARPLAN_DOGPILE) && g.team_get_at_war_count(team, true) > 1);
    if total {
        v *= 2;
    } else if dogpile {
        v = v * 3 / 2;
    }
    // (C++ AGGRESSIVE_AI endangered-cities block not ported: the option is gone.)
    let remainder = g.d.defines.diplomacy_value_remainder.max(1) as i64;
    v -= v.rem_euclid(remainder);
    if g.team_is_human(team) {
        v = v.max(remainder);
    }
    v as i32
}

/// Can unit `u` take part in a fight for a city: a land unit able to attack, not aboard a ship and
/// not standing in a city of its own team (a garrison is not an army in the field).
fn front_unit(g: &Game, u: UnitId) -> bool {
    if crate::view::attack_power(g, u) <= 0 || g.unit_get_domain_type(u) != DomainType::DOMAIN_LAND || g.unit_is_cargo(u) {
        return false;
    }
    let plot = g.unit_plot(u);
    !(g.map.plots[plot].plot_city.is_some() && g.plot_get_team(plot) == Some(g.unit_get_team(u)))
}

/// The forces at the front of the war between `team` and `enemy` (MNAI `CvTeamAI::AI_endWarVal`'s
/// attackers en route against the enemy's in our land): our units able to attack within 2 plots of
/// their city where we have the most of them (their next city), and their units able to attack
/// within 2 plots of one of our cities, fog included (`view::known_threat`: threats to us are
/// seen through fog, docs/AI.md "Fog of war").
pub(crate) fn front_forces(g: &Game, team: TeamId, enemy: TeamId) -> (i32, i32) {
    let cities_of = |t: TeamId| -> Vec<(i32, i32)> {
        let mut v = Vec::new();
        for q in g.player_ids() {
            if g.players[q].alive && g.players[q].team == t {
                v.extend(g.players[q].cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y)));
            }
        }
        v
    };
    let (theirs_c, ours_c) = (cities_of(enemy), cities_of(team));
    // Whose eyes judge the enemy's units near our cities (`view::known_threat`).
    let leader = g.team_get_leader_id(team);
    let mut per_city = vec![0; theirs_c.len()];
    let mut theirs = 0;
    for q in g.player_ids() {
        let pl = &g.players[q];
        if !pl.alive || (pl.team != team && pl.team != enemy) {
            continue;
        }
        for &u in &pl.units {
            if !front_unit(g, u) {
                continue;
            }
            let (x, y) = (g.units[u].x, g.units[u].y);
            if pl.team == team {
                for (i, &(cx, cy)) in theirs_c.iter().enumerate() {
                    if g.plot_distance(x, y, cx, cy) <= 2 {
                        per_city[i] += 1;
                    }
                }
            } else if leader.is_some_and(|l| crate::view::known_threat(g, l, u)) && ours_c.iter().any(|&(cx, cy)| g.plot_distance(x, y, cx, cy) <= 2) {
                theirs += 1;
            }
        }
    }
    (per_city.into_iter().max().unwrap_or(0), theirs)
}

/// How much of its value peace keeps for `team` given the forces at the front (percent, 100 down
/// to 33): MNAI's `x 200 / range(iAttackerRatio, 200, 600)`, with our units near their next city
/// against theirs near ours (at least 2). An army at their gates, unopposed, makes peace worth a
/// third: the next city is close.
pub(crate) fn forces_pct(g: &Game, team: TeamId, enemy: TeamId) -> i64 {
    let (ours, theirs) = front_forces(g, team, enemy);
    let ratio = ours as i64 * 100 / theirs.max(2) as i64;
    200 * 100 / ratio.clamp(200, 600)
}

/// [`end_war_val`] as the AI judges it: scaled by the forces at the front
/// ([`forces_pct`]) -- sell the war when the next city is out of reach, fight on when it is close.
pub(crate) fn end_war_val_seen(g: &Game, team: TeamId, enemy: TeamId) -> i32 {
    let mut v = end_war_val(g, team, enemy) as i64 * forces_pct(g, team, enemy) / 100;
    let remainder = g.d.defines.diplomacy_value_remainder.max(1) as i64;
    v -= v.rem_euclid(remainder);
    if g.team_is_human(team) {
        v = v.max(remainder);
    }
    v as i32
}

/// A war where nothing happens (MNAI `CvTeamAI::AI_doWar`, "making peace due to time and no
/// fighting"): past 15 turns, fewer than two attacks' worth of war success on both sides, no army
/// of ours near their cities nor of theirs near ours, and no stack of ours marching
/// on them.
pub(crate) fn quiet_war(g: &Game, team: TeamId, enemy: TeamId) -> bool {
    if g.teams[team].ai_at_war_counter[enemy] < 15 {
        return false;
    }
    if front_forces(g, team, enemy) != (0, 0) {
        return false;
    }
    // A war across the water that neither side can fight (switch `INVASION`): no landmass shared,
    // no affordable invasion either way, no army at the other's cities. Phony, whatever it won at
    // sea or in skirmishes so far.
    if phony_overseas(g, team, enemy) {
        return true;
    }
    let success = g.teams[team].ai_war_success[enemy] + g.teams[enemy].ai_war_success[team];
    if success >= 2 * g.d.defines.war_success_attacking.max(1) {
        return false;
    }
    !g.player_ids().into_iter().any(|q| {
        g.players[q].alive
            && g.players[q].team == team
            && g.players[q].groups.iter().any(|&grp| crate::campaign::tagged(g, grp).is_some_and(|pl| g.plot_get_team(pl) == Some(enemy)))
    })
}

/// A war between `team` and `enemy` that cannot be fought (switch `INVASION`, for `team`'s
/// leader): their cities share no landmass, and neither side has an invasion of the other it can
/// afford (`naval::amphibious_city`, which under the switch answers only an affordable one, or a
/// landing already ashore).
pub(crate) fn phony_overseas(g: &Game, team: TeamId, enemy: TeamId) -> bool {
    let (Some(us), Some(them)) = (team_leader(g, team), team_leader(g, enemy)) else { return false };
    if !crate::invasion::on(g, us) || reach_distance(g, team, enemy).is_some() {
        return false;
    }
    crate::naval::amphibious_city(g, us, them).is_none() && crate::naval::amphibious_city(g, them, us).is_none()
}

/// Is `team` losing its war with `enemy`: they hit harder and are not weaker?
pub(crate) fn losing_war(g: &Game, team: TeamId, enemy: TeamId) -> bool {
    let (ours, theirs) = (g.team_get_power(team, true).max(1) as i64, g.team_get_power(enemy, true).max(1) as i64);
    g.teams[enemy].ai_war_success[team] > g.teams[team].ai_war_success[enemy] + 10 && ours * 10 < theirs * 12
}

/// Should `team` seek peace with `enemy`?
pub(crate) fn want_peace(g: &Game, team: TeamId, enemy: TeamId, plan: &crate::victory::Plan) -> bool {
    let counter = g.teams[team].ai_at_war_counter[enemy];
    if counter < 10 {
        return false;
    }
    // A loan general we borrowed fights this war for us (docs/CRUSADE.md): see it through.
    if !g.crusades.is_empty() && g.player_ids().any(|p| g.players[p].alive && g.players[p].team == team && g.loan_general(p, enemy).is_some()) {
        return false;
    }
    // The Endless Winter's holder, then a lifeboat's, comes before every other enemy (`ending.rs`).
    if let Some(p) = team_leader(g, team).filter(|_| crate::ending::under_an_ending(g)) {
        if crate::ending::no_peace(g, p, enemy) {
            return false;
        }
        if crate::ending::truce(g, p, enemy) {
            return true;
        }
    }
    let ours = g.team_get_power(team, true).max(1) as i64;
    let theirs = g.team_get_power(enemy, true).max(1) as i64;
    let success = g.teams[team].ai_war_success[enemy] as i64;
    let their_success = g.teams[enemy].ai_war_success[team] as i64;
    if losing_war(g, team, enemy) {
        return true;
    }
    // The grand plan: a spike's war goes on until it is over, then ends.
    if let Some(peace) = team_leader(g, team).and_then(|p| crate::grand_plan::wants_peace(g, p, enemy)) {
        return peace;
    }
    // victory-pursuit: a war for our domination or conquest, or against a rival about to win,
    // goes on while it is not lost.
    if crate::victory::wants_conquest(plan) || crate::victory::rival_team(g, plan) == Some(enemy) {
        return false;
    }
    // Clearly winning: keep going (a long war still ends eventually).
    if ours > theirs * 2 && counter < 60 {
        return false;
    }
    // Stalemate.
    counter >= 40 && success < their_success * 2 + 20 || counter >= 80
}

/// Is the war with `enemy` (a raid war too) one `p` was ordered to fight, and not being lost? No
/// peace is made in it then, sought or offered (docs/AI.md, "Orders from outside").
pub(crate) fn holds_ordered_war(g: &Game, p: PlayerId, team: TeamId, enemy: TeamId) -> bool {
    crate::grand_plan::ordered_war(g, p, enemy) && !losing_war(g, team, enemy)
}

/// The march on, for a peace offered to us (docs/AI.md, "The march on"): the hold [`manage`]
/// puts on a winner's own cash-out holds on the enemy's offer too, or the enemy's peace would
/// end the war the winner keeps open. A winner (peace worth more to them than to us,
/// [`end_war_val_seen`]) that does not want peace ([`want_peace`]), in a war that is not quiet
/// ([`quiet_war`]) and at most [`MARCH_ON_TURNS`] turns old, takes no peace, bare or paid, while
/// its operation against them is under way ([`crate::campaign::under_way`]). Read only where the
/// peace would be taken; `tel` records the refusal.
fn marches_on(g: &Game, p: PlayerId, team: TeamId, enemy: TeamId, plan: &crate::victory::Plan, tel: bool) -> bool {
    let counter = g.teams[team].ai_at_war_counter[enemy];
    if counter > MARCH_ON_TURNS || end_war_val_seen(g, enemy, team) <= end_war_val_seen(g, team, enemy) || want_peace(g, team, enemy, plan) || quiet_war(g, team, enemy) {
        return false;
    }
    let Some((city, eta)) = crate::campaign::under_way(g, p, enemy) else { return false };
    if tel {
        crate::trace!(g, p, "refuses peace with team {:?}: its army marches on {} ({} turns from it)", enemy, g.cities[city].name, eta);
        g.tel_decision(p, "peace", &format!("team {}", enemy.0), "march_on_refused", eta as i64, || Obj::new().i("city", city.0 as i64).i("counter", counter as i64).i("eta", eta as i64).end());
    }
    true
}

/// C++ `AI_considerOffer` equivalent: accept peace when the war is not going our way or has
/// lasted long, open borders with friends, and gifts. The answer of [`judge_offer`].
pub fn consider_offer(g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> bool {
    judge_offer(g, p, from, they_give, we_give, true).accept
}

/// What `p` makes of an offer from `from` (`they_give` to us for `we_give`): whether it accepts,
/// and what decided it -- the margin when value did (what we get minus what we give, each item
/// at [`crate::trade::item_value`]), the reason when a rule did. The diplomacy screen shows it to
/// the human while it puts a deal together. `tel`: record the decisions in telemetry (not for
/// that preview). The reasons are plain statements of the rule, speaking of `from` as "you".
///
/// What we give of the kinds of [`crate::prices::give_price`] (a city, a civic, a religion, an
/// embargo, peace with a third party) costs its price, added to our side of the deal; one it
/// refuses at any price (a permanent alliance, a city it keeps, ...) refuses the deal with that
/// reason. Outside the vassal branches, any other kind this function does not judge is refused.
/// One-off gold we give counts at what it costs us when that is more than its worth to `from`
/// ([`crate::trade::give_val`]); gold below our floor refuses the deal ("gold they keep").
/// Items of any kind on `from`'s side are taken at what [`crate::trade::deal_val`] gives them (0
/// for a city, a civic and the like: a gift of a city is still a gift; maps at their value). A
/// city is not given on demand, one city a deal, none of these kinds for a lease; in a peace treaty
/// a city is set against what peace itself is worth to us, not against their tribute, and no rule
/// of the peace branch grants a deal in which we give more than the treaty unweighed; a demand that
/// costs us nothing is granted. A declaration of war passes [`war_refusal`] first, demanded or paid
/// for, and is in no peace treaty. While either side
/// remembers an embargo the other made (`MEMORY_STOPPED_TRADING_RECENT`), no deal is made at
/// peace but gifts and demands. Open borders and a defensive pact keep their own rule inside a
/// larger deal: mutual, the rule of the pure deal, then the rest of the deal judged on its own.
pub fn judge_offer(g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData], tel: bool) -> OfferVerdict {
    let rule = |accept: bool, why_not: &str| OfferVerdict { accept, margin: None, why: (!accept).then(|| why_not.to_string()) };
    let no = |why: &str| rule(false, why);
    let because = |accept: bool, why: &str| OfferVerdict { accept, margin: None, why: Some(why.to_string()) };
    let on_value = |margin: i64| OfferVerdict { accept: margin >= 0, margin: Some(margin as i32), why: None };
    let has = |items: &[TradeData], kind: TradeableItem| items.iter().any(|t| t.item_type == kind);
    // Vassal states come with strings attached (vassals.rs): asked to become `from`'s vassal, or
    // offered `from` as ours.
    if let Some(yes) = crate::vassals::agree(g, p, from, we_give, tel) {
        return because(
            yes,
            match (has(we_give, TradeableItem::TRADE_SURRENDER), yes) {
                (true, true) => "you hold their capital",
                (true, false) => "a capitulation is a deal of its own",
                (false, _) => "only a lost war makes us a vassal",
            },
        );
    }
    if let Some(yes) = crate::vassals::accept_master(g, p, from, they_give, we_give, tel) {
        return rule(yes, if has(they_give, TradeableItem::TRADE_SURRENDER) { "your last cities can be taken instead" } else { "your wars would involve them" });
    }
    // What we give of the kinds `prices` prices costs its price (`extra`, added to our side
    // below), or refuses the deal; nothing else we put no price on leaves our side (`deal_val`
    // values the kinds below; no branch judges any other).
    let priced = |t: &TradeData| {
        matches!(
            t.item_type,
            TradeableItem::TRADE_RESOURCES
                | TradeableItem::TRADE_GOLD
                | TradeableItem::TRADE_GOLD_PER_TURN
                | TradeableItem::TRADE_PEACE_TREATY
                | TradeableItem::TRADE_WAR
                | TradeableItem::TRADE_OPEN_BORDERS
                | TradeableItem::TRADE_DEFENSIVE_PACT
                | TradeableItem::TRADE_MAPS
        )
    };
    let (mut extra, mut cities): (i64, i64) = (0, 0);
    for item in we_give {
        match crate::prices::give_price(g, p, from, item) {
            Some(Err(why)) => return no(why),
            Some(Ok(v)) => {
                extra += v as i64;
                if item.item_type == TradeableItem::TRADE_CITIES {
                    cities += v as i64;
                }
            }
            None if !priced(item) => return no("these items are not traded"),
            None => {}
        }
    }
    // One city a deal, at peace (one is sold to the same team in `prices::CITY_SALE_TURNS` turns)
    // and in a peace treaty.
    if we_give.iter().filter(|t| t.item_type == TradeableItem::TRADE_CITIES).count() > 1 {
        return no("one city a deal");
    }
    // We give something of the kinds `prices` prices.
    let gives_priced = we_give.iter().any(|t| crate::prices::is_give_kind(t.item_type));
    // What is given for good is not paid with a lease (a resource, gold per turn: either side may
    // cancel it after `peace_treaty_length` turns, and the city does not come back).
    let lease = |t: &TradeData| matches!(t.item_type, TradeableItem::TRADE_RESOURCES | TradeableItem::TRADE_GOLD_PER_TURN);
    if gives_priced && they_give.iter().any(lease) {
        return no("no lease in payment for a city, civic, religion, embargo or peace");
    }
    // A treaty or a pact binds both sides: one on a single side is no gift and no demand (a
    // demand for peace alone would count 0 and be paid as a demand is).
    for (kind, mutual) in [
        (TradeableItem::TRADE_PEACE_TREATY, "a peace treaty is mutual"),
        (TradeableItem::TRADE_OPEN_BORDERS, "open borders are mutual"),
        (TradeableItem::TRADE_DEFENSIVE_PACT, "a defensive pact is mutual"),
    ] {
        if has(they_give, kind) != has(we_give, kind) {
            return no(mutual);
        }
    }
    // A declaration of war, sold or demanded: the gates come before its price.
    if has(we_give, TradeableItem::TRADE_WAR) {
        if has(we_give, TradeableItem::TRADE_PEACE_TREATY) {
            return no("no declaration of war in a peace treaty");
        }
        if let Some(why) = war_refusal(g, p, from, we_give) {
            return no(why);
        }
    }
    if we_give.is_empty() {
        return OfferVerdict { accept: true, margin: Some(crate::trade::deal_val(g, p, from, they_give, false, 1)), why: Some("gift".into()) };
    }
    // A demand: `from` takes and gives nothing. Paid when it asks no more than we hand over to a
    // much stronger neighbour ([`max_extorted`]; the margin is that most less what it asks), and
    // not again soon after the last one we paid it (ffh-core `tribute`).
    if they_give.is_empty() {
        if has(we_give, TradeableItem::TRADE_CITIES) {
            return no("cities are not given on demand");
        }
        let asked = match crate::trade::give_val(g, p, from, we_give) {
            Ok(v) => v + extra,
            Err(why) => return no(why),
        };
        // A request that costs us nothing (a civic change without anarchy, ...) is no demand.
        if asked == 0 && we_give.iter().all(|t| crate::prices::is_give_kind(t.item_type)) {
            return OfferVerdict { accept: true, margin: Some(0), why: Some("no cost to them".into()) };
        }
        let pause = g.demand_pause(p, from);
        if pause > 0 {
            let ago = ffh_core::tribute::DEMAND_PAUSE_TURNS - pause;
            return OfferVerdict { accept: false, margin: Some(-asked as i32), why: Some(format!("demand paid {ago} turns ago: no further demands for {pause} turns")) };
        }
        return match max_extorted(g, p, from) {
            Ok(max) => on_value(max as i64 - asked),
            Err(why) => OfferVerdict { accept: false, margin: Some(-asked as i32), why: Some(why.into()) },
        };
    }
    let team = g.players[p].team;
    let their_team = g.players[from].team;
    let all = |items: &[TradeData], kind: TradeableItem| items.iter().all(|t| t.item_type == kind);
    // No new deal at peace while an embargo is remembered (it fades: a holder whose leader never
    // forgets it is skipped, so nothing lasts for ever).
    if !g.at_war(team, their_team) {
        let holds = |holder: PlayerId, of: PlayerId| {
            let m = MemoryType::MEMORY_STOPPED_TRADING_RECENT;
            g.players[holder].personality_type.is_some_and(|l| g.d.leader_heads[l].memory_decay_rand[m] > 0) && g.players[holder].ai_memory_count[of][m] > 0
        };
        if holds(p, from) {
            return no("you stopped trading with them");
        }
        if holds(from, p) {
            return no("they stopped trading with you");
        }
    }
    // The mutual pacts' rules, shared by the pure deals below and a pact inside a larger deal.
    const DP_WHY: &str = "defensive pact requires attitude Friendly or a common threat";
    const OB_WHY: &str = "open borders requires attitude Pleased, or one step less with a better trade route to your cities";
    const PREPARES_WHY: &str = "preparing war on you";
    let dp_holds = || crate::pacts::accept(g, p, from);
    // Why we open no borders with `from`; `None`: we do.
    let ob_refused = || {
        // Not with the team we are about to attack, however much we like it: its units would see our
        // army gather.
        if preparing_target(g, team) == Some(their_team) {
            return Some(PREPARES_WHY);
        }
        // A better route to one of their cities than ours is one attitude step (caravans.rs).
        let rel = relation(g, p, from);
        let why = if rel < 1 { crate::caravans::open_borders_why(g, p, from) } else { None };
        let step = if why.is_some() { crate::caravans::OPEN_BORDERS_STEP } else { 0 };
        if tel && rel < 1 && rel + step >= 1 && !g.at_war(team, their_team) {
            g.tel_decision(p, "caravan", "open_borders", match why { Some("own") => "route_reason_accept_own", Some("army") => "army_reason_accept", _ => "route_reason_accept_inbound" }, 1, String::new);
        }
        (g.at_war(team, their_team) || rel + step < 1).then_some(OB_WHY)
    };
    // A pact inside a larger deal (it is on both sides: above): its rule holds, then the rest of
    // the deal is judged on its own (only they give more: a gift; only we do: a demand).
    let pacts = [TradeableItem::TRADE_OPEN_BORDERS, TradeableItem::TRADE_DEFENSIVE_PACT];
    let in_deal = |kind: TradeableItem| has(we_give, kind);
    let pure = |kind: TradeableItem| all(they_give, kind) && all(we_give, kind);
    if pacts.iter().any(|&k| in_deal(k)) && !pacts.iter().any(|&k| pure(k)) {
        if let Some(why) = in_deal(TradeableItem::TRADE_OPEN_BORDERS).then(ob_refused).flatten() {
            return no(why);
        }
        if in_deal(TradeableItem::TRADE_DEFENSIVE_PACT) && !dp_holds() {
            return no(DP_WHY);
        }
        let rest = |items: &[TradeData]| items.iter().filter(|t| !pacts.contains(&t.item_type)).cloned().collect::<Vec<_>>();
        let (theirs, ours) = (rest(they_give), rest(we_give));
        if theirs.is_empty() && ours.is_empty() {
            return rule(true, "");
        }
        return judge_offer(g, p, from, &theirs, &ours, tel);
    }
    // Never hand over a resource our own judgement blocks (ported `AI_bonusTrade`).
    let refused_bonus = || {
        we_give.iter().find_map(|item| {
            if item.item_type != TradeableItem::TRADE_RESOURCES {
                return None;
            }
            crate::trade::bonus_trade_denial(g, p, BonusType::from_usize(item.data as usize), from).map(|d| match d {
                DenialType::DENIAL_WORST_ENEMY => "resource withheld from their worst enemy",
                DenialType::DENIAL_ATTITUDE => "resource withheld: attitude too low",
                DenialType::DENIAL_NO_GAIN | DenialType::DENIAL_JOKING => "you already have that resource",
                _ => "resource withheld",
            })
        })
    };
    // The friendly trades (resources, gold): only at peace with a civ we do not
    // dislike and are not about to attack.
    let unfriendly = || {
        if g.at_war(team, their_team) {
            Some("at war with you")
        } else if relation(g, p, from) < 0 {
            Some("attitude Annoyed or worse")
        } else if preparing_target(g, team) == Some(their_team) {
            Some(PREPARES_WHY)
        } else {
            None
        }
    };
    // Peace, possibly with reparations: each list carries a peace treaty, and either may also carry
    // tribute (gold). Value both sides as the at-war `AI_endWarVal` baseline plus the tribute
    // (C++ `AI_dealVal`/`AI_considerOffer`, CvPlayerAI.cpp:6815, 7057) and accept when what we get is
    // worth at least what we give.
    let has_peace = |items: &[TradeData]| items.iter().any(|t| t.item_type == TradeableItem::TRADE_PEACE_TREATY);
    if has_peace(they_give) && has_peace(we_give) {
        // We give nothing but the treaty: whatever else we give is weighed below.
        let bare = all(we_give, TradeableItem::TRADE_PEACE_TREATY);
        // A probe's peace (probes.rs): whether it makes peace.
        if let Some(yes) = crate::ext::accept_peace(g, p, their_team) {
            if !yes || bare {
                return because(yes, if yes { "peace accepted" } else { "war continues while a city of yours can be taken" });
            }
        }
        let counter = g.teams[team].ai_at_war_counter[their_team];
        if counter < 10 {
            return no("peace requires 10 turns of war");
        }
        // A war we were ordered to fight ends as its order says, or lost.
        if holds_ordered_war(g, p, team, their_team) {
            return no(MARCH_ON_REFUSAL);
        }
        if let Some(why) = refused_bonus() {
            return no(why);
        }
        if crate::ending::no_peace(g, p, their_team) {
            return no(if g.winter_holder() == Some(their_team) { "no peace while the Endless Winter would win you the game" } else { "no peace while your side holds a lifeboat" });
        }
        let ours = g.team_get_power(team, true).max(1) as i64;
        let theirs = g.team_get_power(their_team, true).max(1) as i64;
        let success = g.teams[team].ai_war_success[their_team] as i64;
        let their_success = g.teams[their_team].ai_war_success[team] as i64;
        // victory-pursuit / press-conquest OVERRIDE: a war for our domination or conquest, against a
        // rival about to win, a total war we are winning (press_conquest), or one in which we hold their
        // capital towards their capitulation (`vassals::holds_capital`), is not sold for tribute
        // -- it ends only when it is lost (or after 80 turns). Without the press_conquest arm a winning
        // conqueror would simply re-buy peace from the loser's sweetened side of the deal.
        // (Not once the ending calls for another war: two such enemies would each ask for the peace the
        // other refuses.)
        let truce = crate::ending::truce(g, p, their_team);
        let plan = crate::victory::plan(g, p);
        if !truce && (crate::victory::wants_conquest(&plan) || crate::victory::rival_team(g, &plan) == Some(their_team) || press_conquest(g, team, their_team) || crate::vassals::holds_capital(g, team, their_team)) {
            let losing = their_success > success + 10 && ours * 10 < theirs * 12;
            let why = match (losing, counter >= 80) {
                (true, _) => "losing the war",
                (false, true) => "war longer than 80 turns",
                _ => return no("war of conquest: peace only when losing or after 80 turns"),
            };
            // The rule decides that peace is on the table; what we give for it (gold, a resource,
            // a city, ...) is still weighed below.
            if bare {
                return because(true, why);
            }
        }
        // Reparations: value each side as the at-war `AI_endWarVal` baseline plus its tribute (C++
        // `AI_dealVal`/`AI_considerOffer`, CvPlayerAI.cpp:6815, 7057). A deal that pays us at least
        // what we give away -- a winner's reparations, or a loser sweetening the peace -- is taken.
        let their_v = end_war_val_seen(g, team, their_team) + crate::trade::deal_val(g, p, from, they_give, false, 1);
        // What we give: gold at its price to us when that is more (`trade::give_val`).
        let our_v = match crate::trade::give_val(g, p, from, we_give) {
            Ok(v) => end_war_val_seen(g, their_team, team) as i64 + v + extra,
            Err(why) => return no(why),
        };
        let margin = their_v as i64 - our_v;
        // A city is ceded for peace itself: its price is set against what peace is worth to us
        // beyond what it is worth to them, never against their tribute (a treaty would then be a
        // sale past the rules of a sale, `prices::city_refusal`).
        if cities > 0 {
            let peace = end_war_val_seen(g, team, their_team) as i64 - end_war_val_seen(g, their_team, team) as i64;
            if cities > peace {
                let short = (peace - cities).clamp(i32::MIN as i64, 0) as i32;
                return OfferVerdict { accept: false, margin: Some(short), why: Some("a city is ceded only for what peace itself is worth to them".into()) };
            }
        }
        // The deal leaves us behind on value. Give away tribute of our own only when it pays
        // (the test above) -- never fall through to accept a peace in which we also hand something
        // over.
        if margin >= 0 || we_give.iter().any(|t| t.item_type != TradeableItem::TRADE_PEACE_TREATY) {
            if margin >= 0 && marches_on(g, p, team, their_team, &plan, tel) {
                return OfferVerdict { accept: false, margin: Some(margin as i32), why: Some(MARCH_ON_REFUSAL.into()) };
            }
            return on_value(margin);
        }
        // A BARE peace (we give nothing but the treaty) still ends on plain willingness: we take it
        // unless we are clearly winning, and always once the war has dragged to exhaustion (keeps
        // the pre-reparations war-ending behaviour, so even/stalemated wars still resolve).
        let winning = ours > theirs * 3 / 2 && success > their_success + 20;
        // Nor while our army stands at their next city, three times what they have near ours:
        // the city is close.
        let losing = their_success > success + 10 && ours * 10 < theirs * 12;
        let at_gates = !losing && forces_pct(g, team, their_team) <= 66;
        if truce {
            return OfferVerdict { accept: true, margin: None, why: None };
        }
        let accept = !winning && !at_gates || counter >= 60;
        if accept && marches_on(g, p, team, their_team, &plan, tel) {
            // No tribute buys this peace (the paid branch above refuses it at any margin), so the
            // margin reads 0: `prices::PeaceParts::price` then quotes no price for it.
            return OfferVerdict { accept: false, margin: Some(0), why: Some(MARCH_ON_REFUSAL.into()) };
        }
        let why = if counter >= 60 {
            "war longer than 60 turns"
        } else if accept {
            "peace for no tribute: accepted when not winning"
        } else if winning {
            "winning the war"
        } else {
            "their army is at your cities"
        };
        return OfferVerdict { accept, margin: Some(margin as i32), why: Some(why.into()) };
    }
    // War bribe: `from` pays us (gold) to declare war on a third team. Judge as the bribee: the gates
    // were passed above ([`war_refusal`]); value both sides (`deal_val` scores the TRADE_WAR item via
    // `declare_war_trade_val`) and accept when the payment is worth at least our price (C++ 7057).
    if has(we_give, TradeableItem::TRADE_WAR) {
        let theirs = crate::trade::deal_val(g, p, from, they_give, false, 1);
        let ours = match crate::trade::give_val(g, p, from, we_give) {
            Ok(v) => v + extra,
            Err(why) => return no(why),
        };
        return on_value(theirs as i64 - ours);
    }
    if all(they_give, TradeableItem::TRADE_DEFENSIVE_PACT) && all(we_give, TradeableItem::TRADE_DEFENSIVE_PACT) {
        return rule(dp_holds(), DP_WHY);
    }
    if all(they_give, TradeableItem::TRADE_OPEN_BORDERS) && all(we_give, TradeableItem::TRADE_OPEN_BORDERS) {
        return ob_refused().map_or_else(|| rule(true, ""), no);
    }
    // Every other deal (resources, gold, maps, a city, a civic, ... and any mix): value both sides
    // in gold-equivalent (C++ `AI_dealVal`, our side plus the prices of what we give) and accept
    // when what we receive is worth at least what we give away. A friendly act, so only at peace
    // with a civ we do not dislike and are not about to attack; we refuse gold-for-gold, and never
    // hand over a resource our own judgement blocks (`trade::bonus_trade_denial`, the ported
    // `AI_bonusTrade`: our worst enemy, a resource they already have, or a strategic / happiness /
    // health resource to a civ we do not like enough).
    let tradeable = |items: &[TradeData]| {
        items
            .iter()
            .any(|t| matches!(t.item_type, TradeableItem::TRADE_RESOURCES | TradeableItem::TRADE_GOLD | TradeableItem::TRADE_GOLD_PER_TURN))
    };
    let theirs = crate::trade::deal_val(g, p, from, they_give, false, 1) as i64;
    // What we give: gold at its price to us when that is more (`trade::give_val`); gold we keep
    // refuses the deal once the rules below have spoken.
    let ours = crate::trade::give_val(g, p, from, we_give).map(|v| v + extra);
    if theirs > 0 || ours.map_or(true, |v| v > 0) || tradeable(they_give) || tradeable(we_give) {
        if crate::trade::is_gold_deal(they_give) && crate::trade::is_gold_deal(we_give) {
            return no("gold for gold");
        }
        if let Some(why) = unfriendly() {
            return no(why);
        }
        if let Some(why) = refused_bonus() {
            return no(why);
        }
        return match ours {
            Ok(ours) => on_value(theirs - ours),
            Err(why) => no(why),
        };
    }
    no("these items are not traded")
}

/// Why `p` declares no war that `from` asks for (the TRADE_WAR items of `we_give`), paid or demanded:
/// the AI-judgement denial gates `ai_declare_war_trade` leaves to the AI (C++ `AI_declareWarTrade`,
/// CvTeamAI.cpp:2096-2155); vassal/DP/can-declare are already enforced at construction by
/// `player_can_trade_item`. `None`: only the price is left to judge.
fn war_refusal(g: &Game, p: PlayerId, from: PlayerId, we_give: &[TradeData]) -> Option<&'static str> {
    let (team, their_team) = (g.players[p].team, g.players[from].team);
    let mut wars = we_give.iter().filter(|t| t.item_type == TradeableItem::TRADE_WAR);
    let target = TeamId(wars.next()?.data as u8);
    if wars.next().is_some() {
        return Some("one declaration of war a deal");
    }
    // A probe that declares no wars (probes.rs).
    if !crate::ext::declares_wars(g, p) {
        return Some("declares no wars");
    }
    // One war at a time (DENIAL_TOO_MANY_WARS).
    if g.team_get_at_war_count(team, true) > 0 {
        return Some("already at war");
    }
    if preparing_target(g, team).is_some() {
        return Some("preparing another war");
    }
    // A war we could not fight (switch `INVASION`): no landmass shared with the target and no
    // invasion of it we can afford.
    if crate::invasion::on(g, p) && reach_distance(g, team, target).is_none() && team_leader(g, target).map_or(true, |q| crate::naval::amphibious_city(g, p, q).is_none()) {
        return Some("cannot reach the target");
    }
    // Too strong even with the briber's help, when the briber is already at war with the target
    // (DENIAL_NO_GAIN; AI_isAllyLandTarget unported -> no /2).
    let briber_help = if g.at_war(their_team, target) { g.team_get_power(their_team, true) as i64 } else { 0 };
    if defensive_power_against(g, target, team) > g.team_get_power(team, true) as i64 + briber_help {
        return Some("target stronger than them");
    }
    // Won't declare war for a civ we dislike, nor against one we like too much.
    if let Some(l) = g.players[p].personality_type.map(|l| &g.d.leader_heads[l]) {
        if attitude(g, p, from).i() <= opt_to_i32(l.declare_war_refuse_attitude_threshold) {
            return Some("attitude towards you too low");
        }
        if team_attitude(g, team, target).i() > opt_to_i32(l.declare_war_them_refuse_attitude_threshold) {
            return Some("attitude towards the target too high");
        }
    }
    // (Target nukes: FfH 0.41 has none, and the briber is at war with the target anyway.)
    None
}

/// The most `p` hands over to `from` on demand (in the points of `deal_val`): nothing unless
/// `from`'s power is at least 1.5 times its own and a city of `from` is within 16 plots of one of
/// its own by land; then a gift tier (`Game::gift_tier`) per half of its own power that `from` has
/// beyond it (1.5 times: one tier, twice: two, at most six), less the demands of `from` it paid in
/// the last turns (`Game::demands_value`). `Err` names the condition not met.
pub fn max_extorted(g: &Game, p: PlayerId, from: PlayerId) -> Result<i32, &'static str> {
    let (team, their_team) = (g.players[p].team, g.players[from].team);
    let ours = g.team_get_power(team, true).max(1) as i64;
    let theirs = g.team_get_power(their_team, true) as i64;
    if theirs * 2 < ours * 3 {
        return Err("your power is below 1.5 times theirs");
    }
    if !reach_distance(g, their_team, team).is_some_and(|d| d <= 16) {
        return Err("no city of yours within 16 plots of theirs by land");
    }
    let halves = ((theirs - ours) * 2 / ours).min(6) as i32;
    Ok((g.gift_tier() * halves - g.demands_value(p, from)).max(0))
}

/// Would `p` keep a standing deal with the human `other` in which it gives `ours` for `theirs`
/// (C++ `AI_considerOffer(.., iChange = -1)`, the review of `AI_doDiplo`)? Not with a player it
/// dislikes or prepares a war on; open borders while it is pleased with `other` (the open borders
/// count); a defensive pact otherwise; what it gives for nothing in return while `other` could still
/// demand as much ([`max_extorted`]), whether `other` demanded it (`demanded`) or paid for it once
/// (gold, a map: no standing item), only the reason given differs; any other deal while what it gets
/// is worth at least what it gives, each
/// side valued as its loss (`deal_val` with change -1). `Err` names the reason to cancel.
pub fn keep_deal(g: &Game, p: PlayerId, other: PlayerId, ours: &[TradeData], theirs: &[TradeData], demanded: bool) -> Result<(), String> {
    let (team, their_team) = (g.players[p].team, g.players[other].team);
    let relation = relation(g, p, other);
    let all_ob = |items: &[TradeData]| !items.is_empty() && items.iter().all(|t| t.item_type == TradeableItem::TRADE_OPEN_BORDERS);
    // Open borders kept for a trade-route reason whatever the attitude (caravans.rs; the reason
    // excludes the war we prepare and our worst enemy).
    if all_ob(ours) && all_ob(theirs) && crate::caravans::open_borders_reason(g, p, other) {
        return Ok(());
    }
    if relation < 0 {
        return Err("attitude Annoyed or worse".into());
    }
    if preparing_target(g, team) == Some(their_team) {
        return Err("preparing war on you".into());
    }
    let all = |items: &[TradeData], kind: TradeableItem| !items.is_empty() && items.iter().all(|t| t.item_type == kind);
    if all(ours, TradeableItem::TRADE_OPEN_BORDERS) && all(theirs, TradeableItem::TRADE_OPEN_BORDERS) {
        return if relation >= 1 { Ok(()) } else { Err("open borders requires attitude Pleased".into()) };
    }
    if all(ours, TradeableItem::TRADE_DEFENSIVE_PACT) && all(theirs, TradeableItem::TRADE_DEFENSIVE_PACT) {
        return Ok(());
    }
    let give = crate::trade::deal_val(g, other, p, ours, false, -1);
    if theirs.is_empty() {
        return match max_extorted(g, p, other) {
            Ok(max) if max >= give => Ok(()),
            _ if !demanded => Err("its term has ended".into()),
            Ok(max) => Err(format!("demand of {give} exceeds the maximum extorted, {max}")),
            Err(why) => Err(format!("demand no longer paid: {why}")),
        };
    }
    let get = crate::trade::deal_val(g, p, other, theirs, false, -1);
    if get >= give {
        Ok(())
    } else {
        Err(format!("value received {get}, value given {give}"))
    }
}

/// C++ `AI_doDiplo`'s review of standing deals: a deal of `p`'s that may be cancelled (after
/// `PEACE_TREATY_LENGTH` turns, `deal_is_cancelable`) and has run twice that long is cancelled
/// when `p` would no longer make it -- with a human, when [`keep_deal`] says so (the human is
/// told why); with another AI, when a trade denial now applies to one of `p`'s items (ffh-core
/// ports only the rules' denials, so in practice never), or when `p` pays gold a turn for a resource
/// no longer worth it to `p` ([`crate::trade::keeps_paying`]) -- if the two can talk. A loan's payment runs
/// with its loan (`deal_is_loan`).
pub fn reconsider_deals(g: &mut Game, p: PlayerId) {
    let turn = g.game_turn();
    let length = g.d.defines.peace_treaty_length;
    for d in g.deals.ids() {
        if !g.deals.contains(d) {
            continue;
        }
        let deal = &g.deals[d];
        let (other, ours, theirs) = if deal.first_player == p {
            (deal.second_player, deal.first_trades.clone(), deal.second_trades.clone())
        } else if deal.second_player == p {
            (deal.first_player, deal.second_trades.clone(), deal.first_trades.clone())
        } else {
            continue;
        };
        let started = deal.initial_game_turn;
        if turn - started < length * 2 || !g.deal_is_cancelable(d, Some(p)) || g.deal_is_loan(d) || !can_talk(g, p, other) {
            continue;
        }
        // A vassal deal is never cancelable (vassals are permanent, docs/VASSALS.md):
        // `deal_is_cancelable` above already skips it.
        let human = g.players[other].human;
        let why = if human {
            // (A paid demand is recorded on the turn of its deal.)
            let demanded = g.tributes(p, other, true).any(|t| t.turn == started);
            keep_deal(g, p, other, &ours, &theirs, demanded).err()
        } else if !crate::trade::keeps_paying(g, p, other, &ours, &theirs) {
            Some("the resource is no longer worth its gold".to_string())
        } else {
            ours.iter().any(|t| g.player_get_trade_denial(p, other, t).is_some()).then(|| "trade denied".to_string())
        };
        let Some(why) = why else { continue };
        crate::trace!(g, p, "cancels deal {:?} with player {:?}: {}", d, other, why);
        if human {
            let name = g.player_get_name(p);
            g.log.msg(turn, Some(other), || format!("{name} cancelled a deal with you. Reason: {why}."));
        }
        g.deal_kill(d, true);
    }
}

/// C++ `AI_conquerCity`: raze small, distant conquests we could not hold. Never a city that
/// holds a True Wonder: razing it removes the wonder from the game (docs/CARDS.md, section 1). Nor the
/// capital of an enemy whose capitulation holding it would force (docs/VASSALS.md, section 7).
pub fn raze_conquered_city(g: &Game, p: PlayerId, c: CityId) -> bool {
    if let Some(raze) = crate::ending::raze_captured(g, p, c) {
        return raze;
    }
    let city = &g.cities[c];
    if city.wonder.is_some() {
        return false;
    }
    // (A vassal's conquest counts for its master's hold.)
    let bloc = g.team_bloc_leader(g.players[p].team);
    if g.civ_team_ids().any(|t| g.team_is_alive(t) && g.team_capitulation_bar(t, bloc).is_none() && g.team_capital_hold(t, bloc).is_some_and(|h| h.plot == g.city_plot(c))) {
        return false;
    }
    if city.population > 2 || g.player_is_barbarian(p) || crate::ext::keeps_conquests(g, p) { // trait-play
        return false;
    }
    let (x, y) = (city.x, city.y);
    let nearest = g.players[p].cities.iter().filter(|&&o| o != c).map(|&o| g.plot_distance(x, y, g.cities[o].x, g.cities[o].y)).min().unwrap_or(i32::MAX);
    let holy = g.d.religions.keys().any(|r| g.get_holy_city(r) == Some(c));
    nearest > 10 && !holy && city.num_world_wonders == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    /// A small, distant conquest that holds a True Wonder is kept, whatever the answer without
    /// the wonder: razing it would remove the wonder from the game.
    #[test]
    fn a_true_wonder_conquest_is_never_razed() {
        let mut g = one_landmass_game(19);
        let d = g.d;
        let wonder = d.techs.keys().find(|&t| ffh_core::deck::is_true_wonder(d, t)).expect("a True Wonder");
        for (p, y) in [(PlayerId(0), 4), (PlayerId(1), 7)] {
            g.player_init_city(p, 3, y, true, true);
            let far = g.player_init_city(p, 16, y, true, true);
            assert!(g.plot_distance(3, y, 16, y) > 10 && g.cities[far].population <= 2, "a small city far from the player's other");
            let plain = raze_conquered_city(&g, p, far);
            g.cities[far].wonder = Some(wonder);
            assert!(!raze_conquered_city(&g, p, far), "player {} keeps it (without the wonder: raze = {plain})", p.0);
            g.cities[far].wonder = None;
        }
    }

    /// The army is staged for a war where the campaign gathers it: not at our city nearest to a city of
    /// theirs that nobody has found, while the operation is against another.
    #[test]
    fn the_army_is_staged_where_the_campaign_gathers_it() {
        let (us, them) = (PlayerId(0), PlayerId(1));
        let mut g = one_landmass_game(41);
        let (ours, theirs) = (g.players[us].team, g.players[them].team);
        let west = g.player_init_city(us, 3, 5, true, true);
        let east = g.player_init_city(us, 13, 5, true, true);
        let known = g.player_init_city(them, 7, 5, true, true);
        let hidden = g.player_init_city(them, 16, 5, true, true);
        let (kp, hp) = (g.city_plot(known), g.city_plot(hidden));
        g.map.plots[kp].revealed[ours] = true;
        g.map.plots[hp].revealed[ours] = false;
        g.team_meet(ours, theirs, false);
        g.teams[ours].ai_war_plan[theirs] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        assert_eq!(border_city(&g, us, theirs), Some(g.city_plot(east)));
        assert_eq!(staged_army(&g, us, theirs), 0, "no army");
        for _ in 0..3 {
            g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 3, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        assert_eq!(crate::campaign::gathering_plot(&g, us, theirs), Some(g.city_plot(west)));
        assert_eq!(staged_army(&g, us, theirs), 3);
        // With no city of theirs found there is no operation: our city nearest to them.
        g.map.plots[kp].revealed[ours] = false;
        assert_eq!(crate::campaign::gathering_plot(&g, us, theirs), None);
        assert_eq!(staged_army(&g, us, theirs), 0);
    }

    /// Two members of one council like each other for it: +3 in the Overcouncil, +1 in the
    /// Undercouncil, nothing for one member alone.
    #[test]
    fn fellow_council_members_like_each_other() {
        let mut g = one_landmass_game(19);
        let d = g.d;
        let (a, b) = (PlayerId(0), PlayerId(1));
        for (name, worth) in [("CIVIC_OVERCOUNCIL", 3), ("CIVIC_UNDERCOUNCIL", 1)] {
            let civic = d.t::<CivicType>(name);
            let option = d.civics[civic].civic_option_type.unwrap();
            let before = relation(&g, a, b);
            g.players[a].civics[option] = Some(civic);
            assert_eq!(relation(&g, a, b), before, "{name}: one member");
            g.players[b].civics[option] = Some(civic);
            assert_eq!(relation(&g, a, b), before + worth, "{name}: both");
            assert!(relation_parts(&g, b, a).contains(&("fellow council member", worth)));
            g.players[a].civics[option] = None;
            g.players[b].civics[option] = None;
        }
    }

    /// No war of conquest is chosen, prepared, or kept against a neighbour behind a third team's closed
    /// land, though it is near; open borders, or a war with that team, are a way.
    #[test]
    fn a_neighbour_behind_closed_land_is_no_target_by_land() {
        for open in [false, true] {
            let (mut g, us, enemy, third) = crate::testkit::neighbour_behind_a_strip(open);
            let (team, target) = (g.players[us].team, g.players[enemy].team);
            assert!(reach_distance(&g, team, target).is_some_and(|d| d <= 16));
            assert!(can_take_cities(&g, us, enemy));
            assert_eq!(land_way(&g, team, target), open);
            let bar = WarBar { need_ratio: 0, spare_friends: false, ways: LandWays::default(), ours: 1000 };
            assert_eq!(territory_check(&g, us, &bar, enemy, false).err(), (!open).then_some("unreachable"));
            assert_eq!(victory_target(&g, us, enemy, i64::MAX / 1_000_000_000, &LandWays::default()).is_some(), open);
            g.team_ai_set_war_plan(team, target, Some(WarPlanType::WARPLAN_PREPARING_TOTAL), false);
            // (Not a turn on which it trades: it could open borders with the third.)
            g.setup.game_turn = 1;
            let v = View::new(&g, us);
            manage(&mut g, &v);
            assert_eq!(preparing_target(&g, team), open.then_some(target), "open borders: {open}");
            let t2 = g.players[third].team;
            g.teams[team].at_war[t2] = true;
            g.teams[t2].at_war[team] = true;
            assert!(land_way(&g, team, target), "at war with the team between");
        }
    }

    /// Another civilization's vassal is no target of the war of expansion: its master is.
    #[test]
    fn a_vassal_is_no_target_of_expansion() {
        let (mut g, us, enemy, third) = crate::testkit::neighbour_behind_a_strip(true);
        let (target, master) = (g.players[enemy].team, g.players[third].team);
        let bar = WarBar { need_ratio: 0, spare_friends: false, ways: LandWays::default(), ours: 1000 };
        assert!(territory_check(&g, us, &bar, enemy, false).is_ok());
        g.teams[target].vassal[master] = true;
        assert_eq!(territory_check(&g, us, &bar, enemy, false).err(), Some("vassal"));
        assert_eq!(territory_check(&g, us, &bar, enemy, true).err(), Some("vassal"), "nor at the re-check");
    }

    /// A live casus belli lowers the power bar a little and makes its target the better one.
    #[test]
    fn a_casus_belli_lowers_the_bar() {
        use ffh_core::casus_belli::{CasusBelli, CasusBelliCause};
        let (mut g, us, enemy, _) = crate::testkit::neighbour_behind_a_strip(true);
        let (team, target) = (g.players[us].team, g.players[enemy].team);
        let bar = |need_ratio: i64| WarBar { need_ratio, spare_friends: false, ways: LandWays::default(), ours: 1000 };
        let plain = territory_check(&g, us, &bar(0), enemy, false).ok().expect("a target");
        let need = plain.ratio * 105 / 100 + 1;
        assert_eq!(territory_check(&g, us, &bar(need), enemy, false).err(), Some("power"));
        let turn = g.game_turn();
        g.teams[team].casus_belli[target] = Some(CasusBelli { cause: CasusBelliCause::Raided, until: Some(turn) });
        let with = territory_check(&g, us, &bar(need), enemy, false).ok().expect("a target with a casus belli");
        assert_eq!(with.score, plain.score + CASUS_BELLI_SCORE);
        g.setup.game_turn = turn + 1;
        assert_eq!(territory_check(&g, us, &bar(need), enemy, false).err(), Some("power"), "it ran out");
    }

    /// A mountain range from coast to coast is no way either.
    #[test]
    fn a_neighbour_behind_mountains_is_no_target_by_land() {
        let (mut g, us, enemy, _) = crate::testkit::neighbour_behind_a_strip(true);
        let (team, target) = (g.players[us].team, g.players[enemy].team);
        assert!(land_way(&g, team, target));
        crate::testkit::hidden_peaks(&mut g, us, 9);
        assert!(land_way(&g, team, target), "unseen land counts as open");
        for q in g.map.plot_ids() {
            g.plot_set_revealed(q, team, true, false, None, false);
        }
        assert!(reach_distance(&g, team, target).is_some() && !land_way(&g, team, target));
    }

    /// The war on a rival about to win crosses the sea when an army can be shipped to it, as the
    /// war of expansion does.
    #[test]
    fn a_victory_war_crosses_the_sea() {
        let mut g = crate::testkit::two_landmass_game(4);
        let (us, rival) = (PlayerId(0), PlayerId(1));
        g.player_init_city(us, 2, 5, true, true);
        g.player_init_city(rival, 14, 3, true, true);
        crate::testkit::remove_guards(&mut g);
        let (team, target) = (g.players[us].team, g.players[rival].team);
        g.team_meet(team, target, false);
        let d = g.d;
        for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
            g.team_set_has_tech(team, tech, true, Some(us), false, false);
        }
        g.player_init_unit(rival, d.t("UNIT_SCOUT"), 14, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        assert_eq!(reach_distance(&g, team, target), None);
        let gate = |g: &Game| victory_target(g, us, rival, 1_000_000, &LandWays::default()).is_some();
        // (A village builds no fleet in time: the ships are there.)
        for _ in 0..12 {
            g.player_init_unit(us, d.t("UNIT_GALLEON"), 2, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        }
        assert!(crate::naval::amphibious_city(&g, us, rival).is_some(), "the fixture: a city to ship an army to");
        assert!(gate(&g));
        crate::testkit::cut_sea(&mut g, true);
        assert_eq!(gate(&g), crate::naval::amphibious_city(&g, us, rival).is_some(), "no other way than the naval one");
    }

    #[test]
    fn the_trust_spell_raises_attitudes() {
        let mut g = one_landmass_game(19);
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (before, theirs) = (relation(&g, us, them), relation(&g, them, us));
        g.players[them].feat_accomplished[FeatType::FEAT_TRUST] = true;
        assert_eq!(relation(&g, us, them), before + 2, "Trust adds one attitude step towards its caster");
        assert!(attitude_parts(&g, us, them).contains(&("the Trust spell", 2)), "and the reason shows");
        assert_eq!(relation(&g, them, us), theirs, "the caster's own attitude is unchanged");
    }

    /// The remembered wrongs are terms of their own: `count x percent / 100`, halved (rounded
    /// half away from zero), capped at -3; a declared war is remembered by the side declared on,
    /// and fades.
    #[test]
    fn remembered_wrongs_are_terms_capped_at_three() {
        let mut g = one_landmass_game(19);
        let (us, them) = (PlayerId(0), PlayerId(1));
        let term = |g: &Game, label: &str| relation_parts(g, us, them).iter().find(|t| t.0 == label).map(|t| t.1);
        assert_eq!(term(&g, "declared war on us"), None);
        // MEMORY_DECLARED_WAR -300: -3 on FfH's scale a count, -2 here (-1.5 rounded away).
        let m = MemoryType::MEMORY_DECLARED_WAR;
        for (count, want) in [(1, Some(-2)), (2, Some(-3)), (5, Some(-3))] {
            g.players[us].ai_memory_count[them][m] = count;
            assert_eq!(term(&g, "declared war on us"), want, "{count} declarations");
        }
        // MEMORY_TOOK_CITY -150: a city is -0.75 here (-1), two -2, three -2, four the cap.
        let m = MemoryType::MEMORY_TOOK_CITY;
        for (count, want) in [(1, Some(-1)), (2, Some(-2)), (3, Some(-2)), (4, Some(-3)), (9, Some(-3))] {
            g.players[us].ai_memory_count[them][m] = count;
            assert_eq!(term(&g, "took our cities"), want, "{count} cities");
        }
        // A second declaration: -2 to -3; then the cap.
        g.players[us].ai_memory_count[them][MemoryType::MEMORY_DECLARED_WAR] = 1;
        assert_eq!(memory_added(&g, us, them, MemoryType::MEMORY_DECLARED_WAR), -1, "the second: -2 to -3");
        g.players[us].ai_memory_count[them][MemoryType::MEMORY_DECLARED_WAR] = 2;
        assert_eq!(memory_added(&g, us, them, MemoryType::MEMORY_DECLARED_WAR), 0, "at the cap");
        assert_eq!(memory_part(&g, us, MemoryType::MEMORY_TOOK_CITY, 100), -MEMORY_TERM_CAP);
        // A declaration is remembered by the side declared on, through these terms.
        let mut g = one_landmass_game(19);
        let (t0, t1) = (g.players[us].team, g.players[them].team);
        g.team_meet(t0, t1, false);
        assert_eq!(memory_added(&g, them, us, MemoryType::MEMORY_DECLARED_WAR), -2, "the preview");
        g.team_declare_war(t0, t1, true, Some(WarPlanType::WARPLAN_TOTAL));
        assert!(relation_parts(&g, them, us).contains(&("declared war on us", -2)));
        assert!(!relation_parts(&g, us, them).iter().any(|t| t.0 == "declared war on us"), "not by the declarer");
        for _ in 0..2000 {
            g.player_do_memory_decay(them);
        }
        assert!(!relation_parts(&g, them, us).iter().any(|t| t.0 == "declared war on us"), "it fades");
    }

    /// At war, a player under a civic without diplomacy with enemies (the Bannor's Crusade) makes
    /// no deal with its enemy, whichever of the two would propose it.
    #[test]
    fn no_deals_with_a_crusader_at_war() {
        let mut g = one_landmass_game(23);
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (t0, t1) = (g.players[us].team, g.players[them].team);
        g.team_meet(t0, t1, false);
        assert!(can_talk(&g, us, them), "met, at peace: they talk");
        g.team_declare_war(t0, t1, true, Some(WarPlanType::WARPLAN_TOTAL));
        for t in [t0, t1] {
            for o in [t0, t1] {
                g.teams[t].ai_at_war_counter[o] = 50;
            }
        }
        let talked = can_talk(&g, us, them);
        g.players[them].no_diplomacy_with_enemies = 1;
        assert!(talked && !can_talk(&g, us, them) && !can_talk(&g, them, us), "no diplomacy with enemies either way");
    }

    fn gold(n: i32) -> Vec<TradeData> {
        vec![TradeData { item_type: TradeableItem::TRADE_GOLD, data: n, offering: false, hidden: false }]
    }

    /// Two players on one landmass, met, with a city each 8 plots apart, gold trading and gold.
    fn neighbours(seed: u32) -> (Game, PlayerId, PlayerId) {
        let mut g = one_landmass_game(seed);
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (t0, t1) = (g.players[us].team, g.players[them].team);
        g.team_meet(t0, t1, false);
        g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(them, 12, 5, true, true);
        for t in [t0, t1] {
            g.teams[t].gold_trading_count += 1;
            g.teams[t].open_borders_trading_count += 1;
        }
        g.players[us].gold = 500;
        g.players[them].gold = 500;
        (g, us, them)
    }

    /// A much stronger AI demands gold of a neighbour it does not like, once in the rules' pause;
    /// never of a human, nor when it is not the stronger by enough.
    #[test]
    fn the_strong_demand_gold_of_ai_neighbours_only() {
        let (mut g, weak, strong) = neighbours(29);
        g.players[weak].power = 100;
        g.players[strong].power = 120;
        demand_gold(&mut g, strong, weak);
        assert_eq!(g.players[weak].gold, 500, "not strong enough");
        g.players[strong].power = 300;
        g.players[weak].human = true;
        demand_gold(&mut g, strong, weak);
        assert_eq!(g.players[weak].gold, 500, "a human is not asked");
        g.players[weak].human = false;
        demand_gold(&mut g, strong, weak);
        let paid = 500 - g.players[weak].gold;
        assert!(paid >= DEMAND_MIN_GOLD && g.players[strong].gold == 500 + paid, "paid {paid}");
        assert!(g.demand_pause(weak, strong) > 0);
        demand_gold(&mut g, strong, weak);
        assert_eq!(g.players[weak].gold, 500 - paid, "no second one within the pause");
    }

    /// A demand (ffh-core `tribute`) is refused by a civilization not much weaker than the
    /// demander, paid by one that is when it asks no more than a tier per half of the payer's
    /// power the demander has beyond it; a paid demand lowers relations by one and pauses the
    /// next; gifts raise relations by a step per tier.
    #[test]
    fn demands_are_paid_to_a_much_stronger_neighbour_and_gifts_raise_relations() {
        let (mut g, us, them) = neighbours(29);
        g.players[us].power = 100;
        g.players[them].power = 140;
        let v = judge_offer(&g, us, them, &[], &gold(10), false);
        assert!(!v.accept && v.why.as_deref().is_some_and(|w| w.contains("1.5 times")), "{v:?}");
        g.players[them].power = 300;
        let tier = g.gift_tier();
        // Spare gold beyond what is asked below: what it needs would be dearer.
        g.players[us].gold = g.players[us].gold.max(8 * tier + 500);
        assert_eq!(max_extorted(&g, us, them), Ok(4 * tier), "twice its power beyond: four tiers");
        let asked = crate::trade::deal_val(&g, them, us, &gold(10), false, 1);
        let v = judge_offer(&g, us, them, &[], &gold(10), false);
        assert_eq!((v.accept, v.margin), (true, Some(4 * tier - asked)), "{v:?}");
        let v = judge_offer(&g, us, them, &[], &gold(4 * tier), false);
        assert!(!v.accept && v.margin.is_some_and(|m| m < 0), "more than the most: {v:?}");
        g.implement_proposal(them, us, &[], &gold(10));
        assert_eq!(g.players[them].gold, 510, "paid");
        assert_eq!(g.demand_pause(us, them), ffh_core::tribute::DEMAND_PAUSE_TURNS);
        assert!(attitude_parts(&g, us, them).contains(&("demands paid", -1)));
        let v = judge_offer(&g, us, them, &[], &gold(10), false);
        assert!(!v.accept && v.why.as_deref().is_some_and(|w| w.contains("no further demands")), "{v:?}");
        assert_eq!(max_extorted(&g, us, them), Ok(4 * tier - asked), "what it paid counts against the next");
        // A gift worth at least two tiers to them, at the gold's deal percentage (200% for a gold
        // worth a beaker; less with the research slider at its top).
        let pct = crate::trade::gold_trade_value_percent(&g, us);
        g.implement_proposal(them, us, &gold((2 * tier * 100 + pct - 1) / pct), &[]);
        assert!(g.gifts_value(us, them) >= 2 * tier);
        assert!(attitude_parts(&g, us, them).iter().any(|&(why, n)| why == "gifts" && n >= 2), "{:?}", attitude_parts(&g, us, them));
    }

    /// Standing deals (Civ4 `AI_doDiplo`): the AI reconsiders a deal with a human from twice the
    /// cancellation delay and cancels it when it would no longer make it.
    #[test]
    fn the_ai_cancels_open_borders_it_no_longer_wants() {
        let (mut g, ai, human) = neighbours(31);
        g.players[human].human = true;
        g.players[human].alignment = g.players[ai].alignment;
        g.players[human].feat_accomplished[FeatType::FEAT_TRUST] = true;
        let (t0, t1) = (g.players[ai].team, g.players[human].team);
        let ob = vec![TradeData { item_type: TradeableItem::TRADE_OPEN_BORDERS, data: 0, offering: false, hidden: false }];
        g.implement_deal(human, ai, &ob, &ob, false);
        assert!(g.team_is_open_borders(t0, t1));
        let start = g.game_turn();
        let length = g.d.defines.peace_treaty_length;
        g.setup.game_turn = start + 2 * length - 1;
        g.players[human].feat_accomplished[FeatType::FEAT_TRUST] = false;
        g.players[human].alignment = Some(AlignmentType::from_usize(0));
        g.players[ai].alignment = Some(AlignmentType::from_usize(2));
        reconsider_deals(&mut g, ai);
        assert!(g.team_is_open_borders(t0, t1), "not before twice the cancellation delay");
        g.setup.game_turn = start + 2 * length;
        assert!(keep_deal(&g, ai, human, &ob, &ob, false).is_err());
        reconsider_deals(&mut g, ai);
        assert!(!g.team_is_open_borders(t0, t1), "cancelled once disliked");
    }

    fn td(kind: TradeableItem, data: i32) -> TradeData {
        TradeData { item_type: kind, data, offering: false, hidden: false }
    }

    /// What the AI gives of the priced kinds goes through its price or its refusal (the prices
    /// themselves: `prices::tests`): with one city it sells none, on demand or for gold; a
    /// permanent alliance is never signed; a demand for gold within the limit is still paid; such
    /// items given to it are taken.
    #[test]
    fn the_ai_gives_the_priced_kinds_at_their_price_or_refuses() {
        let (mut g, us, them) = neighbours(37);
        g.players[them].alignment = g.players[us].alignment;
        let city = g.players[us].cities[0].0 as i32;
        let their_city = g.players[them].cities[0].0 as i32;
        let civic = td(TradeableItem::TRADE_CIVIC, 0);
        let religion = td(TradeableItem::TRADE_RELIGION, 0);
        let why = |v: &OfferVerdict| v.why.clone().unwrap_or_default();
        // A much stronger neighbour, which a demand for gold would get.
        g.players[us].power = 100;
        g.players[them].power = 300;
        assert!(max_extorted(&g, us, them).is_ok_and(|m| m > 0));
        let v = judge_offer(&g, us, them, &[], &[td(TradeableItem::TRADE_CITIES, city)], false);
        assert!(!v.accept && why(&v) == "no city sold with 3 cities or fewer", "{v:?}");
        let v = judge_offer(&g, us, them, &[], &gold(10), false);
        assert!(v.accept, "gold within the limit is paid: {v:?}");
        g.players[them].power = 100;
        for (item, reason) in [
            (td(TradeableItem::TRADE_CITIES, city), "no city sold with 3 cities or fewer"),
            (td(TradeableItem::TRADE_PERMANENT_ALLIANCE, 0), "permanent alliances are not signed"),
        ] {
            let v = judge_offer(&g, us, them, &gold(1000), std::slice::from_ref(&item), false);
            assert!(!v.accept && why(&v) == reason, "{item:?}: {v:?}");
            assert!(!consider_offer(&g, us, them, &gold(1000), &[item]));
        }
        // Given to us, they are taken.
        for item in [td(TradeableItem::TRADE_CITIES, their_city), civic, religion] {
            let v = judge_offer(&g, us, them, std::slice::from_ref(&item), &[], false);
            assert!(v.accept, "{item:?}: {v:?}");
        }
    }

    /// Open borders inside a larger deal keep their rule: mutual, attitude Pleased (or the
    /// trade-route step), then the rest of the deal on its own.
    #[test]
    fn open_borders_keep_their_rule_inside_a_larger_deal() {
        let (mut g, us, them) = neighbours(41);
        let ob = td(TradeableItem::TRADE_OPEN_BORDERS, 0);
        let with_gold = |n: i32| {
            let mut v = vec![ob.clone()];
            v.extend(gold(n));
            v
        };
        // Different alignments: the rule fails.
        g.players[us].alignment = Some(AlignmentType::from_usize(0));
        g.players[them].alignment = Some(AlignmentType::from_usize(2));
        assert!(relation(&g, us, them) < 0);
        let v = judge_offer(&g, us, them, &with_gold(50), &[ob.clone()], false);
        assert!(!v.accept && v.why.as_deref() == Some("open borders requires attitude Pleased, or one step less with a better trade route to your cities"), "{v:?}");
        // The same alignment: it holds, and the gold is a sweetener.
        g.players[them].alignment = g.players[us].alignment;
        assert!(relation(&g, us, them) >= 1);
        let v = judge_offer(&g, us, them, &with_gold(50), &[ob.clone()], false);
        assert!(v.accept, "{v:?}");
        assert!(judge_offer(&g, us, them, &[ob.clone()], &[ob.clone()], false).accept, "the pure deal");
        // On one side only.
        let v = judge_offer(&g, us, them, &with_gold(50), &gold(10), false);
        assert!(!v.accept && v.why.as_deref() == Some("open borders are mutual"), "{v:?}");
        let v = judge_offer(&g, us, them, &gold(50), &with_gold(10), false);
        assert!(!v.accept && v.why.as_deref() == Some("open borders are mutual"), "{v:?}");
        let dp = td(TradeableItem::TRADE_DEFENSIVE_PACT, 0);
        let v = judge_offer(&g, us, them, &[dp, ob.clone()], &[ob.clone()], false);
        assert!(!v.accept && v.why.as_deref() == Some("a defensive pact is mutual"), "{v:?}");
        // The rest still judged: no city for open borders (one city: none sold).
        let v = judge_offer(&g, us, them, &[ob.clone()], &[ob.clone(), td(TradeableItem::TRADE_CITIES, g.players[us].cities[0].0 as i32)], false);
        assert!(!v.accept && v.why.as_deref() == Some("no city sold with 3 cities or fewer"), "{v:?}");
        // A pure gift is still taken.
        assert!(judge_offer(&g, us, them, &gold(20), &[], false).accept);
    }

    /// The priced trades still go through: gold for a resource.
    #[test]
    fn priced_trades_still_pass() {
        let (mut g, us, them) = neighbours(43);
        g.players[them].alignment = g.players[us].alignment;
        let bonus = g.d.t::<BonusType>("BONUS_WINE").i();
        let v = judge_offer(&g, us, them, &gold(400), &[td(TradeableItem::TRADE_RESOURCES, bonus)], false);
        assert!(v.accept, "{v:?}");
    }

    /// [`neighbours`] who like each other, their capitals joined by a road under open borders, with
    /// `spare` copies of each of `goods` in `them`'s hands.
    fn traders(goods: &[&str], spare: i32) -> (Game, PlayerId, PlayerId) {
        let (mut g, us, them) = neighbours(43);
        g.players[them].alignment = g.players[us].alignment;
        for (a, b) in [(us, them), (them, us)] {
            let (ta, tb) = (g.players[a].team, g.players[b].team);
            g.teams[ta].open_borders[tb] = true;
            g.players[a].feat_accomplished[FeatType::FEAT_TRUST] = true;
        }
        for x in 4..=12 {
            let q = g.map.plot_xy(x, 5).unwrap();
            g.plot_set_route_type(q, Some(g.d.t::<RouteType>("ROUTE_ROAD")), true);
        }
        g.update_plot_groups();
        assert!(g.player_can_trade_network_with(them, us));
        let pg = g.plot_get_owner_plot_group(g.city_plot(g.player_get_capital_city(them).unwrap())).unwrap();
        for name in goods {
            g.plot_group_change_num_bonuses(pg, g.d.t::<BonusType>(name), spare);
        }
        (g, us, them)
    }

    /// Of a neighbour's spare resources the AI buys the most wanted one the neighbour sells and the
    /// treasury pays for: not one it has, nor one kept from it, and a dear one does not stop the
    /// purchase of a cheaper one.
    #[test]
    fn the_ai_buys_the_best_resource_it_can_have() {
        let goods = ["BONUS_WINE", "BONUS_IRON", "BONUS_MITHRIL"];
        let (mut g, us, them) = traders(&goods, 3);
        let iron = g.d.t::<BonusType>("BONUS_IRON");
        let price = |g: &Game, b: BonusType| crate::trade::bonus_trade_val(g, us, b, them, 1);
        let mut ids: Vec<BonusType> = goods.iter().map(|&n| g.d.t::<BonusType>(n)).filter(|&b| crate::trade::bonus_trade_denial(&g, them, b, us).is_none()).collect();
        ids.sort_by_key(|&b| (std::cmp::Reverse(price(&g, b)), b));
        assert!(ids.len() >= 2 && price(&g, ids[0]) > price(&g, ids[1]), "two on sale at two prices");
        let offer = |g: &Game| {
            let (ours, theirs) = crate::trade::buy_resource_offer(g, us, them)?;
            assert!(judge_offer(g, them, us, &ours, &theirs, false).accept, "the seller takes it: {ours:?}");
            Some((ours[0].item_type, BonusType::from_usize(theirs[0].data as usize)))
        };
        // No gold a turn to spare, and no deficit: only the treasury pays.
        g.players[us].gold_per_turn = -crate::finance::state(&g, us).gold_at_target;
        g.players[us].gold = 1_000_000;
        assert_eq!(offer(&g), Some((TradeableItem::TRADE_GOLD, ids[0])));
        let need = |g: &mut Game| {
            (1..5000).find(|&n| {
                g.players[us].gold = n * 10;
                offer(g).is_some()
            })
        };
        let least = need(&mut g).expect("enough gold buys something");
        g.players[us].gold = least * 10;
        assert!(price(&g, offer(&g).unwrap().1) < price(&g, ids[0]), "the first it can pay for is a cheaper one");
        // One it has is no purchase.
        g.players[us].gold = 1_000_000;
        let ours = g.plot_get_owner_plot_group(g.city_plot(g.player_get_capital_city(us).unwrap())).unwrap();
        g.plot_group_change_num_bonuses(ours, ids[0], 1);
        assert_eq!(offer(&g).map(|o| o.1), Some(ids[1]));
        // A leader that dislikes us keeps its strategic resource from us: no offer names it.
        if let Some(l) = g.players[them].personality_type {
            g.players[them].ai_attitude_extra[us] = -100;
            assert!(opt_to_i32(g.d.leader_heads[l].strategic_bonus_refuse_attitude_threshold) < 0 || crate::trade::bonus_trade_denial(&g, them, iron, us).is_some());
            assert!(crate::trade::buy_resource_offer(&g, us, them).map_or(true, |(_, t)| crate::trade::bonus_trade_denial(&g, them, BonusType::from_usize(t[0].data as usize), us).is_none()));
        }
    }

    /// With an empty treasury and an income above its costs, the AI pays for a resource in gold per
    /// turn; it ends the deal when its gold has grown dearer than the resource.
    #[test]
    fn a_resource_is_paid_for_out_of_a_surplus() {
        let (mut g, us, them) = traders(&["BONUS_WINE"], 3);
        let wine = g.d.t::<BonusType>("BONUS_WINE");
        g.players[us].gold = 0;
        g.players[us].gold_per_turn = -1000;
        assert!(crate::trade::buy_resource_offer(&g, us, them).is_none(), "a deficit pays for nothing");
        g.players[us].gold_per_turn = 1000;
        let (ours, theirs) = crate::trade::buy_resource_offer(&g, us, them).expect("a surplus pays");
        assert_eq!(ours[0].item_type, TradeableItem::TRADE_GOLD_PER_TURN);
        assert!(consider_offer(&g, them, us, &ours, &theirs));
        resource_trade(&mut g, us, them);
        assert_eq!(g.players[us].gold_per_turn, 1000 - ours[0].data);
        assert_eq!(g.player_get_num_available_bonuses(us, wine), 1);
        g.setup.game_turn += 2 * g.d.defines.peace_treaty_length;
        reconsider_deals(&mut g, us);
        assert_eq!(g.player_get_num_available_bonuses(us, wine), 1, "still worth its gold");
        // A second source of its own: this copy is worth little now.
        let pg = g.plot_get_owner_plot_group(g.city_plot(g.player_get_capital_city(us).unwrap())).unwrap();
        g.plot_group_change_num_bonuses(pg, wine, 1);
        reconsider_deals(&mut g, us);
        assert_eq!((g.player_get_num_available_bonuses(us, wine), g.players[us].gold_per_turn), (1, 1000));
    }

    /// Maps are traded one for the other, with gold from the side whose map shows less; the other
    /// side does not ask.
    #[test]
    fn maps_are_traded_for_maps_and_gold() {
        let (mut g, us, them) = neighbours(43);
        g.players[them].alignment = g.players[us].alignment;
        for p in [us, them] {
            g.players[p].feat_accomplished[FeatType::FEAT_TRUST] = true;
        }
        let (tu, tt) = (g.players[us].team, g.players[them].team);
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            // We know the west, they everything but the farthest west.
            g.map.plots[q].revealed[tu] = g.map.xy(q).0 <= 6;
            g.map.plots[q].revealed[tt] = g.map.xy(q).0 >= 4;
        }
        assert!(crate::trade::map_offer(&g, us, them).is_none(), "no map trading yet");
        g.teams[tu].map_trading_count += 1;
        assert!(crate::trade::map_offer(&g, them, us).is_none(), "ours shows them less");
        let (ours, theirs) = crate::trade::map_offer(&g, us, them).expect("a trade of maps");
        assert!(ours.len() == 2 && theirs.len() == 1, "map and gold for map: {ours:?} {theirs:?}");
        map_trade(&mut g, us, them);
        assert!(g.map.plot_ids().all(|q| g.map.plots[q].revealed[tu] && g.map.plots[q].revealed[tt]));
        assert_eq!(g.players[us].gold, 500 - ours[1].data);
        assert!(crate::trade::map_offer(&g, us, them).is_none(), "nothing left to show");
    }

    /// The losing side asks for the bare peace first and pays only a winner that refuses it, then all it
    /// takes: the tribute makes the peace worth it to the winner, or there is none.
    #[test]
    fn a_tribute_for_peace_is_paid_in_full_or_not_at_all() {
        for (success, treasury) in [(0, 100_000), (50, 100_000), (50, 60)] {
            let (mut g, us, them) = neighbours(43);
            let (tu, tt) = (g.players[us].team, g.players[them].team);
            g.team_declare_war(tu, tt, true, Some(WarPlanType::WARPLAN_LIMITED));
            for (a, b) in [(tu, tt), (tt, tu)] {
                g.teams[a].ai_at_war_counter[b] = 30;
            }
            // Winning: more than 1.5 times our power, and war success.
            g.players[us].power = 100;
            g.players[them].power = 170;
            g.teams[tt].ai_war_success[tu] = success;
            g.players[us].gold = treasury;
            let (our_want, their_want) = (end_war_val_seen(&g, tu, tt), end_war_val_seen(&g, tt, tu));
            assert!(our_want > their_want);
            let treaty = vec![td(TradeableItem::TRADE_PEACE_TREATY, 0)];
            assert_eq!(consider_offer(&g, them, us, &treaty, &treaty), success == 0);
            let tribute = crate::trade::closing_tribute(&g, them, us, our_want - their_want);
            assert_eq!(tribute.is_some(), treasury > 1000);
            if let Some(t) = &tribute {
                assert!(consider_offer(&g, them, us, &[treaty[0].clone(), t.clone()], &treaty), "all they ask");
            }
            let v = View::new(&g, us);
            manage(&mut g, &v);
            let bought = success > 0 && tribute.is_some();
            assert_eq!(g.at_war(tu, tt), success > 0 && !bought);
            assert_eq!(g.players[us].gold, treasury - if bought { tribute.unwrap().data } else { 0 });
        }
    }

    /// A payment is worth the price at the receiver's own value of gold, not the payer's; one the
    /// payer cannot make whole is not made.
    #[test]
    fn a_price_is_paid_in_the_receivers_gold() {
        let (mut g, us, them) = neighbours(43);
        g.players[us].gold = 100_000;
        // A receiver with a deficit and nothing in reserve: gold is worth more to it.
        g.players[them].gold = 0;
        g.players[them].gold_per_turn = -1000;
        let (pct_us, pct_them) = (crate::trade::gold_trade_value_percent(&g, us), crate::trade::gold_trade_value_percent(&g, them));
        assert_ne!(pct_us, pct_them);
        for want in [95, 640, 3000] {
            let (amount, paid) = crate::trade::gold_for_price(&g, us, them, want);
            assert_eq!(amount, paid);
            assert!(crate::trade::deal_val(&g, them, us, &gold(paid), false, 1) >= want);
            assert!(crate::trade::deal_val(&g, them, us, &gold(paid - 10), false, 1) < want, "and no more than that");
        }
        g.players[us].gold = 20;
        assert_eq!(crate::trade::gold_for_price(&g, us, them, 3000).1, 0);
    }

    /// The gold the AI gives costs it what it needs it for (`trade::give_val`): asked for all its
    /// gold for a resource worth that gold's flat price, it refuses; for its spare gold, it
    /// accepts.
    #[test]
    fn gold_it_needs_costs_more_than_spare_gold() {
        let (mut g, us, them) = neighbours(43);
        g.players[them].alignment = g.players[us].alignment;
        let wine = td(TradeableItem::TRADE_RESOURCES, g.d.t::<BonusType>("BONUS_WINE").i());
        let worth = crate::trade::deal_val(&g, us, them, std::slice::from_ref(&wine), false, 1) as i64;
        let pct = crate::trade::gold_trade_value_percent(&g, us) as i64;
        // A treasury whose flat price is the resource's worth.
        g.players[us].gold = (worth * 100 / pct) as i32;
        let (all, need) = (g.players[us].gold, crate::trade::gold_need(&g, us));
        assert!(need > 0 && all > need + 10, "a need band and spare gold: {all} {need}");
        assert!(all as i64 * pct / 100 <= worth);
        let v = judge_offer(&g, us, them, std::slice::from_ref(&wine), &gold(all), false);
        assert!(!v.accept && v.margin.is_some_and(|m| m < 0), "all its gold: {v:?}");
        let spare = all - need;
        assert!(crate::trade::deal_val(&g, them, us, &gold(spare), false, 1) as i64 <= worth);
        let v = judge_offer(&g, us, them, std::slice::from_ref(&wine), &gold(spare), false);
        assert!(v.accept, "its spare gold: {v:?}");
        // On demand too: the gold it needs is dearer.
        assert!(crate::trade::give_val(&g, us, them, &gold(all)).unwrap() > crate::trade::deal_val(&g, them, us, &gold(all), false, 1) as i64);
    }

    /// Gold below a civilization's floor (the Khazad's vault level) is not for sale, whatever is
    /// offered for it.
    #[test]
    fn the_khazad_keep_their_vault_gold() {
        let mut g = crate::testkit::one_landmass_game_with(47, &["CIVILIZATION_KHAZAD"]);
        let (us, them) = (PlayerId(0), PlayerId(1));
        let (t0, t1) = (g.players[us].team, g.players[them].team);
        g.team_meet(t0, t1, false);
        g.player_init_city(us, 4, 5, true, true);
        g.player_init_city(them, 12, 5, true, true);
        for t in [t0, t1] {
            g.teams[t].gold_trading_count += 1;
        }
        g.players[them].alignment = g.players[us].alignment;
        g.players[us].gold = 520;
        g.players[them].gold = 5000;
        let floor = crate::ext::gold_floor(&g, us);
        assert_eq!(floor, 500, "the top vault level: 500 a city");
        let wine = td(TradeableItem::TRADE_RESOURCES, g.d.t::<BonusType>("BONUS_WINE").i());
        let v = judge_offer(&g, us, them, std::slice::from_ref(&wine), &gold(30), false);
        assert!(!v.accept && v.why.as_deref() == Some(crate::trade::GOLD_KEPT), "{v:?}");
        let v = judge_offer(&g, us, them, std::slice::from_ref(&wine), &gold(20), false);
        assert!(v.why.as_deref() != Some(crate::trade::GOLD_KEPT), "above the floor it is priced: {v:?}");
        assert_eq!(crate::trade::item_value(&g, us, them, &gold(30)[0], false), None);
        assert_eq!(crate::trade::gold_affordable(&g, us, 1_000_000), 20);
    }

    /// Us (0), them (1) and a small third civilization (2), a city each on one landmass, all met, the
    /// two big ones liking each other.
    fn three(seed: u32) -> (Game, PlayerId, PlayerId, PlayerId) {
        let mut g = crate::testkit::one_landmass_game_of(seed, 3);
        let (us, them, x) = (PlayerId(0), PlayerId(1), PlayerId(2));
        for (p, at) in [(us, 4), (them, 10), (x, 16)] {
            g.player_init_city(p, at, 5, true, true);
            let t = g.players[p].team;
            g.teams[t].gold_trading_count += 1;
            g.players[p].alignment = Some(AlignmentType::ALIGNMENT_GOOD);
            g.players[p].gold = 100_000;
        }
        for (a, b) in [(us, them), (us, x), (them, x)] {
            g.team_meet(g.players[a].team, g.players[b].team, false);
        }
        (g, us, them, x)
    }

    /// Sets `p`'s attitude towards `q` by the attitude modifier.
    fn feels(g: &mut Game, p: PlayerId, q: PlayerId, want: AttitudeType) {
        for n in -60..=60 {
            g.players[p].ai_attitude_extra[q] = n;
            if attitude(g, p, q) == want {
                return;
            }
        }
        panic!("no modifier gives {want:?}");
    }

    /// A war demanded for nothing passes the same gates as one paid for; a peace treaty holds none, and a
    /// deal no two.
    #[test]
    fn a_declaration_of_war_is_judged_whoever_asks() {
        let (mut g, us, them, x) = three(43);
        let (tu, tt, tx) = (g.players[us].team, g.players[them].team, g.players[x].team);
        g.team_declare_war(tt, tx, true, Some(WarPlanType::WARPLAN_TOTAL));
        g.players[us].power = 100;
        g.players[them].power = 500;
        g.players[x].power = 1;
        // (A leader that attacks no friend: some do.)
        g.players[us].personality_type = g.d.leader_heads.keys().find(|&l| {
            let h = &g.d.leader_heads[l];
            h.declare_war_them_refuse_attitude_threshold == Some(AttitudeType::ATTITUDE_PLEASED) && h.declare_war_refuse_attitude_threshold.is_some_and(|a| a < AttitudeType::ATTITUDE_PLEASED)
        });
        assert!(g.players[us].personality_type.is_some());
        feels(&mut g, us, them, AttitudeType::ATTITUDE_FRIENDLY);
        feels(&mut g, us, x, AttitudeType::ATTITUDE_FURIOUS);
        let war = td(TradeableItem::TRADE_WAR, tx.0 as i32);
        let asked = |g: &Game| judge_offer(g, us, them, &[], std::slice::from_ref(&war), false);
        let why = |v: OfferVerdict| v.why.unwrap_or_default();
        let v = asked(&g);
        assert!(v.accept, "within what it would extort: {v:?}");
        // Liked: refused on attitude, not on price.
        feels(&mut g, us, x, AttitudeType::ATTITUDE_FRIENDLY);
        assert_eq!(why(asked(&g)), "attitude towards the target too high");
        feels(&mut g, us, x, AttitudeType::ATTITUDE_FURIOUS);
        // Stronger than both of us.
        g.players[x].power = 1000;
        assert_eq!(why(asked(&g)), "target stronger than them");
        g.players[x].power = 1;
        // Two wars for one price.
        let two = [war.clone(), td(TradeableItem::TRADE_WAR, tx.0 as i32)];
        assert_eq!(why(judge_offer(&g, us, them, &gold(90_000), &two, false)), "one declaration of war a deal");
        assert!(judge_offer(&g, us, them, &gold(90_000), &two[..1], false).accept, "one is for sale");
        // At war already (with the asker itself: a treaty holds no declaration).
        g.team_declare_war(tu, tt, true, Some(WarPlanType::WARPLAN_TOTAL));
        for (a, b) in [(tu, tt), (tt, tu)] {
            g.teams[a].ai_at_war_counter[b] = 90;
        }
        assert_eq!(why(asked(&g)), "already at war");
        let treaty = td(TradeableItem::TRADE_PEACE_TREATY, 0);
        let mut rich = gold(90_000);
        rich.push(treaty.clone());
        assert_eq!(why(judge_offer(&g, us, them, &rich, &[treaty, war.clone()], false)), "no declaration of war in a peace treaty");
    }

    /// Of two enemies alike, the AI pays for the war on the one the third party dislikes.
    #[test]
    fn a_war_bribe_names_the_enemy_the_bribee_dislikes() {
        for hated in [1u8, 2] {
            let mut g = crate::testkit::one_landmass_game_of(43, 4);
            let (us, a, b, bribee) = (PlayerId(0), PlayerId(1), PlayerId(2), PlayerId(3));
            for (p, at) in [(us, (3, 4)), (a, (15, 4)), (b, (15, 7)), (bribee, (9, 5))] {
                g.player_init_city(p, at.0, at.1, true, true);
                let t = g.players[p].team;
                g.teams[t].gold_trading_count += 1;
                g.players[p].alignment = Some(AlignmentType::ALIGNMENT_GOOD);
                g.players[p].power = if p == a || p == b { 1 } else { 1000 };
                for q in [us, a, b, bribee].into_iter().filter(|&q| q != p) {
                    g.team_meet(t, g.players[q].team, false);
                }
            }
            g.players[us].gold = 1_000_000;
            let t = |g: &Game, p: PlayerId| g.players[p].team;
            for e in [a, b] {
                let (tu, te) = (t(&g, us), t(&g, e));
                g.team_declare_war(tu, te, true, Some(WarPlanType::WARPLAN_TOTAL));
                let mood = if e == PlayerId(hated) { AttitudeType::ATTITUDE_FURIOUS } else { AttitudeType::ATTITUDE_CAUTIOUS };
                feels(&mut g, bribee, e, mood);
            }
            feels(&mut g, bribee, us, AttitudeType::ATTITUDE_FRIENDLY);
            for turn in 20..120 {
                g.setup.game_turn = turn;
                hire_war_ally(&mut g, us, bribee, &crate::victory::Plan::default());
            }
            let fights: Vec<PlayerId> = [a, b].into_iter().filter(|&e| g.at_war(t(&g, bribee), t(&g, e))).collect();
            assert_eq!(fights.first(), Some(&PlayerId(hated)), "{fights:?}");
            assert_eq!(fights.len(), 1);
        }
    }

    /// A resource a human paid for with gold goes back at the review as a term that has ended, one it
    /// demanded as a demand no longer paid.
    #[test]
    fn a_sale_is_not_ended_as_a_demand() {
        for demanded in [false, true] {
            let (mut g, human, ai) = traders(&["BONUS_WINE"], 3);
            g.players[human].human = true;
            g.players[human].power = if demanded { 1000 } else { 100 };
            g.players[ai].power = 100;
            let wine = td(TradeableItem::TRADE_RESOURCES, g.d.t::<BonusType>("BONUS_WINE").i());
            g.implement_proposal(human, ai, if demanded { vec![] } else { gold(200) }.as_slice(), &[wine]);
            let bonus = g.d.t::<BonusType>("BONUS_WINE");
            assert_eq!(g.player_get_num_available_bonuses(human, bonus), 1);
            g.players[human].power = 100;
            g.log.enabled = true;
            g.setup.game_turn += 2 * g.d.defines.peace_treaty_length;
            reconsider_deals(&mut g, ai);
            assert_eq!(g.player_get_num_available_bonuses(human, bonus), 0, "ended");
            let said = g.log.entries.iter().rev().find(|e| e.text.contains("cancelled a deal")).expect("the human is told").text.clone();
            assert_eq!(said.contains("demand"), demanded, "{said}");
            assert_eq!(said.contains("its term has ended"), !demanded, "{said}");
        }
    }

    /// However well it likes a neighbour, the AI signs no open borders with it while it prepares a war on it.
    #[test]
    fn no_open_borders_with_the_team_it_is_about_to_attack() {
        let (mut g, us, them) = neighbours(41);
        g.players[them].alignment = g.players[us].alignment;
        for p in [us, them] {
            g.players[p].feat_accomplished[FeatType::FEAT_TRUST] = true;
        }
        let (tu, tt) = (g.players[us].team, g.players[them].team);
        let ob = vec![td(TradeableItem::TRADE_OPEN_BORDERS, 0)];
        let mut with_gold = ob.clone();
        with_gold.extend(gold(50));
        g.team_ai_set_war_plan(tu, tt, Some(WarPlanType::WARPLAN_PREPARING_TOTAL), false);
        for theirs in [&ob, &with_gold] {
            let v = judge_offer(&g, us, them, theirs, &ob, false);
            assert_eq!((v.accept, v.why.as_deref()), (false, Some("preparing war on you")), "{v:?}");
        }
        assert!(!offer_open_borders(&mut g, us, them));
        g.team_ai_set_war_plan(tu, tt, None, true);
        for theirs in [&ob, &with_gold] {
            assert!(judge_offer(&g, us, them, theirs, &ob, false).accept);
        }
        assert!(offer_open_borders(&mut g, us, them));
    }

    /// A small, far city is razed, but not the capital of an enemy that holding it makes capitulate.
    #[test]
    fn a_war_capital_is_held_not_razed() {
        let (mut g, us, them) = (one_landmass_game(31), PlayerId(0), PlayerId(1));
        g.player_init_city(us, 3, 5, true, true);
        let capital = g.player_init_city(them, 16, 5, true, true);
        let other = g.player_init_city(them, 16, 8, true, true);
        let (tu, tt) = (g.players[us].team, g.players[them].team);
        g.team_meet(tu, tt, false);
        g.team_declare_war(tu, tt, true, Some(WarPlanType::WARPLAN_TOTAL));
        assert_eq!(g.player_get_capital_city(them), Some(capital));
        assert!(g.cities[capital].population <= 2 && g.cities[capital].num_world_wonders == 0 && !crate::ext::keeps_conquests(&g, us));
        assert!(raze_conquered_city(&g, us, capital), "no Code of Laws: no capitulation to force");
        g.team_set_has_tech(tu, g.d.t::<TechType>("TECH_CODE_OF_LAWS"), true, Some(us), false, false);
        assert_eq!(g.team_capitulation_bar(tt, tu), None);
        assert!(!raze_conquered_city(&g, us, capital));
        assert!(raze_conquered_city(&g, us, other), "not the capital");
    }

    /// Resources offered to a human are paid with what the AI itself would sign: a surplus or gold worth
    /// at most what it gets, and not much less.
    #[test]
    fn a_human_is_offered_what_the_ai_would_sign() {
        let (mut g, ai, human) = traders(&["BONUS_WINE"], 3);
        g.players[human].human = true;
        g.players[ai].gold = 1_000_000;
        // Gold is worth more to it than to the AI, and no round share of the price.
        g.players[human].gold = 0;
        g.players[human].gold_per_turn = -1000;
        let d = g.d;
        let wine = d.t::<BonusType>("BONUS_WINE");
        let want = crate::trade::bonus_trade_val(&g, ai, wine, human, 1);
        let pct = crate::trade::gold_trade_value_percent(&g, human);
        assert_ne!(want * 100 / pct % 10, 0, "the fixture: a price that does not divide evenly");
        let offer = |g: &Game| {
            let (ours, theirs) = crate::trade::buy_resource_offer(g, ai, human).expect("an offer");
            let v = judge_offer(g, ai, human, &theirs, &ours, false);
            assert!(v.accept, "{ours:?}: {v:?}");
            assert!(crate::trade::deal_val(g, human, ai, &ours, false, 1) * 4 >= want * 3 - 4 * 10 * pct / 100, "{ours:?}");
            ours[0].clone()
        };
        assert_eq!(offer(&g).item_type, TradeableItem::TRADE_GOLD);
        // A surplus of ours: one worth more to them than the wine is to us is kept, one worth nearly as
        // much is swapped.
        let pg = g.plot_get_owner_plot_group(g.city_plot(g.player_get_capital_city(ai).unwrap())).unwrap();
        let (mut dear, mut fair) = (0, 0);
        for b in d.bonuses.keys().filter(|&b| b != wine) {
            g.plot_group_change_num_bonuses(pg, b, 3);
            let v = crate::trade::bonus_trade_val(&g, human, b, ai, 1);
            if crate::trade::bonus_trade_denial(&g, ai, b, human).is_none() && g.player_can_trade_item(ai, human, &td(TradeableItem::TRADE_RESOURCES, b.i()), true) && v > 0 {
                let given = offer(&g);
                if v > want {
                    dear += 1;
                    assert_eq!(given.item_type, TradeableItem::TRADE_GOLD, "{}", d.bonuses[b].base.type_);
                } else if v * 4 >= want * 3 {
                    fair += 1;
                    assert_eq!((given.item_type, given.data), (TradeableItem::TRADE_RESOURCES, b.i()));
                }
            }
            g.plot_group_change_num_bonuses(pg, b, -3);
        }
        assert!(dear > 0 && fair > 0, "the fixture: {dear} dear, {fair} fair");
    }
}
