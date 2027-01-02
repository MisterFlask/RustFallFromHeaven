//! The grand plan (docs/AI.md, "The grand plan"): how a civilization means to win (its **route**)
//! and what it does about it for the next few dozen turns (its **step**). Everything else in this
//! crate decides by the board of the turn; the plan is what it remembers (`Player::grand_plan`,
//! saved), so that research, production and diplomacy work toward the same thing.
//!
//! **Routes** ([`choose_route`]): the best score among those open, looked at every
//! [`REVIEW_TURNS`], kept for [`ROUTE_TURNS`] unless it closes, and left only for a clearly better
//! one ([`KEEP_ROUTE`]).
//! - *Domination*: the conquerors, and whoever is close to it. Its spikes want every city.
//! - *BuildLifeboat*: when `victory::prep_races` has one in time. The planner starts earlier, and
//!   prefers it to a victory by conquest.
//! - *SeizeLifeboat*: everyone else. The army peaks as the counter reaches 100 ([`peak`]).
//! - *Doom*: the civilizations that win only the demonic way, and the evil ones that can come to
//!   it by the Ashen Veil and Hyborem's Contract ([`veil_open`], [`contract`]).
//! - *HoldBack* (the Elohim) and *Outlast* (the highest score beside them): the turn limit before
//!   the counter reaches 100, when [`counter_at_limit`] says that it can happen. They win together,
//!   so they spare each other ([`partners`]), and neither builds a lifeboat (+20 each).
//!
//! With the counter switched off (`GAMEOPTION_NO_GLOBAL_COUNTER`) Armageddon never comes and the
//! turn limit decides: SeizeLifeboat and Doom are not offered, and the others are open to the
//! demonic side too.
//!
//! A route also leans on the state religion ([`faith_bias`]): Doom needs the Ashen Veil, and those
//! who hold the counter down shun a religion that raises it.
//!
//! **Steps** ([`review`]): *Survive* while a war is being lost; *Secure* with a lifeboat to hold;
//! *Expand* while good land is free; *Spike*, a war with a named victim, attacker, date and number
//! of cities ([`choose_spike`]); else *BuildUp*. A spike first researches its attacker ([`techs`]),
//! then prepares the war as any other (`diplomacy::manage` declares it), and ends with its cities
//! taken, its edge gone, or its time up ([`review_spike`]): then peace, and a rest.
//!
//! **Orders** ([`order`], [`give`]): somebody outside (`ffh-play`'s `set_plan`) may set the route, the
//! step, or both; the review keeps what was ordered until the order is taken back or cannot go on
//! ([`GrandPlan::order_ended`] says why). An ordered war is not held to the AI's own bars for
//! beginning or going on with one; a war being lost ends it all the same.
//!
//! Turn counts are at Quick and scale with the game speed ([`scaled`]).

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::player::grand_plan::{GrandPlan, PlanOrder, Route, Step};
use ffh_data::*;

use crate::switches::GRAND_PLAN;
use crate::Ai;

const REVIEW_TURNS: i32 = 5;
const ROUTE_TURNS: i32 = 20;
/// What the current route counts for against a new one.
const KEEP_ROUTE: i64 = 15;

/// The most turns of research, and of research and massing together, a spike may be away.
const SPIKE_TECH_TURNS: i64 = 25;
const SPIKE_TURNS: i64 = 45;
/// The slack a spike has over its estimate before it is given up.
const SPIKE_SLACK: i32 = 15;
/// Turns of war without a city taken after which a spike ends.
const SPIKE_WAR_TURNS: i32 = 30;
/// Turns of peace after a spike before the next (a conqueror takes none).
const REST_TURNS: i32 = 12;
/// A spike's attacker is this much stronger than what we train now, in percent.
const SPIKE_STEP_PCT: i64 = 120;
/// ... and this strong against the best defender the victim can have by then.
const SPIKE_EDGE_PCT: i64 = 90;
/// The share of the empire's hammers that goes into a spike's army.
const MASS_SHARE_PCT: i64 = 75;
/// Our edge over the victim (`diplomacy::war_edge`, in percent) below which a spike's war is over: at
/// most this ...
const EDGE_GONE_PCT: i64 = 80;
/// ... and at most this much of the leader's bar for beginning a war, in percent. An eager leader
/// begins one at 85: with nothing between the two bars, the first losses ended it.
const EDGE_GONE_OF_BAR_PCT: i64 = 67;
/// A rival at war with a victim beats it with this much of its power, in percent ([`beaten_by`]) ...
const RIVAL_BEATS_PCT: i64 = 200;
/// ... and takes it before us unless our power is this much of the rival's, in percent.
const OUTDO_RIVAL_PCT: i64 = 150;
/// The army peaks from this many turns before the counter reaches 100.
const PEAK_TURNS: i32 = 40;

/// `turns` at Quick in turns of this game's speed.
fn scaled(g: &Game, turns: i32) -> i32 {
    (turns * g.d.game_speeds[g.game_speed_type()].victory_delay_percent / 67).max(1)
}

/// The turns a war is given to take a city ([`SPIKE_WAR_TURNS`] at this game's speed).
pub(crate) fn war_turns(g: &Game) -> i32 {
    scaled(g, SPIKE_WAR_TURNS)
}

/// Does `p` play by a plan: an AI civilization that is nobody's vassal?
fn plans(g: &Game, p: PlayerId) -> bool {
    let pl = &g.players[p];
    pl.alive && !pl.human && !g.player_is_barbarian(p) && !pl.cities.is_empty() && !g.team_is_a_vassal(pl.team) && GRAND_PLAN.on(g, p)
}

pub fn route(g: &Game, p: PlayerId) -> Route {
    g.players[p].grand_plan.route
}

pub fn step(g: &Game, p: PlayerId) -> Step {
    g.players[p].grand_plan.step
}

// ----------------------------------------------------------------------------
// Routes
// ----------------------------------------------------------------------------

/// Is the counter switched off: it never moves, and Armageddon never comes?
fn counter_off(g: &Game) -> bool {
    g.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER)
}

/// The counter (percent) to expect at the turn limit: today's, and for the turns left the clock's
/// rise and three quarters again for what the civilizations add (the clock made 57 of the 100
/// points in 47 games: docs/AI_LOG.md, "The doom clock at half its rate"). Switched off, it stays.
pub fn counter_at_limit(g: &Game) -> i32 {
    if g.armageddon.reached || g.max_turns() <= 0 {
        return 100;
    }
    if counter_off(g) {
        return g.get_global_counter();
    }
    let left = (g.max_turns() - g.elapsed_game_turns).max(0);
    g.get_global_counter() + left * 175 / g.doom_clock_turns()
}

fn is_elohim(g: &Game, p: PlayerId) -> bool {
    g.d.ty::<CivilizationType>("CIVILIZATION_ELOHIM").is_some_and(|c| g.player_get_civilization_type(p) == Some(c))
}

/// Would `p` win at the turn limit without Armageddon, by the scores of today?
fn wins_at_limit(g: &Game, p: PlayerId) -> bool {
    g.averted_winners().contains(&g.players[p].team)
}

/// Do `p` and `other` win together: at the turn limit, one of them working for it (`p`, or an AI
/// `other`), or the demonic way, neither with a lifeboat?
pub fn partners(g: &Game, p: PlayerId, other: PlayerId) -> bool {
    let doomed = |q: PlayerId| {
        let s = g.player_sides(q);
        s.demonic && !s.mortal && !crate::victory::has_lifeboat(g, q)
    };
    if !counter_off(g) && route(g, p) == Route::Doom && g.players[p].team != g.players[other].team && doomed(p) && doomed(other) {
        return true;
    }
    let waits = |q: PlayerId| matches!(route(g, q), Route::HoldBack | Route::Outlast);
    (waits(p) || waits(other)) && g.players[p].team != g.players[other].team && wins_at_limit(g, p) && wins_at_limit(g, other)
}

/// The routes open to `p`, each with its score (0 to 100). None to a lifeboat or to the demonic
/// victory while the counter is switched off.
fn routes(g: &Game, p: PlayerId) -> Vec<(Route, i64)> {
    let sides = g.player_sides(p);
    let off = counter_off(g);
    if !sides.mortal && !off {
        return if sides.demonic { vec![(Route::Doom, 100)] } else { Vec::new() };
    }
    let team = g.players[p].team;
    let others: Vec<i64> = g.civ_player_ids().filter(|&q| g.players[q].alive && g.players[q].team != team && !g.player_is_barbarian(q) && !g.player_is_crusade_host(q)).map(|q| g.team_get_power(g.players[q].team, true) as i64).collect();
    let mean = (others.iter().sum::<i64>() / others.len().max(1) as i64).max(1);
    // Our power over the others' mean, in percent over par.
    let strength = (g.team_get_power(team, true) as i64 * 100 / mean - 100).max(0);
    let mut out = Vec::new();
    if !off {
        out.push((Route::SeizeLifeboat, 30 + (strength / 10).min(15)));
    }
    // The weaker an evil civilization, the better it does on the demons' side.
    if !off && veil_open(g, p) {
        let held = g.player_get_state_religion(p).is_some() && g.player_get_state_religion(p) == veil(g);
        out.push((Route::Doom, 38 - (strength / 10).min(15) + if held { 8 } else { 0 }));
    }
    if g.armageddon_began() {
        return out;
    }
    let left = crate::victory::turns_to_100_likely(g);
    let close = [crate::victory::domination_eta(g, p), crate::victory::conquest_eta(g, p)].into_iter().flatten().any(|eta| eta <= left);
    let late = if left < scaled(g, 20) && !close { 40 } else { 0 };
    let drive = if crate::campaign::conqueror(g, p) { 38 } else { 10 };
    out.push((Route::Domination, drive + (strength / 5).min(25) + if close { 40 } else { 0 } - late));
    if counter_at_limit(g) < 100 && wins_at_limit(g, p) {
        out.push((if is_elohim(g, p) { Route::HoldBack } else { Route::Outlast }, 75));
    }
    // (Before half the planner's start its estimates are of an empire that does not exist yet.)
    if g.game_turn() >= crate::victory::start_turn(g) / 2 {
        let deadline = crate::victory::prep_turns(g).max(1) as i64;
        if let Some(eta) = crate::victory::prep_races(g, p).into_iter().filter(|r| r.goal != crate::victory::Goal::Culture).map(|r| r.eta as i64).min() {
            let begun = if crate::victory::tower_begun(g, p) { 15 } else { 0 };
            out.push((Route::BuildLifeboat, 40 + 30 * (deadline - eta).clamp(0, deadline) / deadline + begun));
        } else if crate::victory::culture_bid(g, p).is_some() {
            out.push((Route::BuildLifeboat, 50));
        }
    }
    out
}

fn veil(g: &Game) -> Option<ReligionType> {
    g.d.ty::<ReligionType>("RELIGION_THE_ASHEN_VEIL")
}

/// Can `p`, still mortal, come to the demonic side: evil, the Contract untaken, and the
/// Ashen Veil in one of its cities or its to found within [`SPIKE_TECH_TURNS`]?
fn veil_open(g: &Game, p: PlayerId) -> bool {
    let Some(r) = veil(g) else { return false };
    if g.players[p].alignment != Some(AlignmentType::ALIGNMENT_EVIL) || g.players[p].agnostic {
        return false;
    }
    let taken = g.contract_project().map_or(true, |c| g.team_ids().into_iter().any(|t| g.teams[t].project_count[c] > 0));
    if taken {
        return false;
    }
    if g.players[p].has_religion_count[r] > 0 {
        return true;
    }
    let rate = crate::tech_plan::base_rate(g, p) as i64;
    let near = |t: TechType| crate::tech_plan::path(g, p, t).is_some_and(|x| x.techs.iter().map(|&t| crate::tech_plan::effective_left(g, p, t)).sum::<i64>() <= rate * scaled(g, SPIKE_TECH_TURNS as i32) as i64);
    g.religion_game_turn_founded[r] == -1 && g.d.religions[r].tech_prereq.is_some_and(near)
}

/// What the route adds to a religion's worth, or takes from it (`empire::religion_value`; as much
/// as a leader's strongest liking).
const FAITH_BIAS: i32 = 100;

/// The route's part in `empire::religion_value` of `r`: the way to Doom is the Ashen Veil, and
/// those who hold the counter down shun a religion that raises it (not one switched off). What a religion gives its
/// followers, and the leader's own liking (the elves' for the Fellowship), are counted there.
pub fn faith_bias(g: &Game, p: PlayerId, r: ReligionType) -> i32 {
    let info = &g.d.religions[r];
    match route(g, p) {
        Route::Doom if veil(g) == Some(r) => FAITH_BIAS,
        Route::HoldBack | Route::Outlast if !counter_off(g) && (info.global_counter_found > 0 || info.global_counter_spread > 0) => -FAITH_BIAS,
        _ => 0,
    }
}

/// The techs the way to Doom needs: the one that founds the Ashen Veil while nobody has, then, for
/// a civilization that is not on the demonic side yet, the one Hyborem's Contract needs (the
/// Infernal Pact) while nobody has completed it. Each within [`SPIKE_TECH_TURNS`].
fn faith_techs(g: &Game, p: PlayerId) -> Vec<TechType> {
    let Some(r) = veil(g).filter(|_| route(g, p) == Route::Doom) else { return Vec::new() };
    let info = &g.d.religions[r];
    let goal = if g.player_get_state_religion(p) == Some(r) {
        let contract = g.contract_project().filter(|&c| !g.player_sides(p).demonic && !g.is_project_maxed_out(c, 0));
        contract.and_then(|c| g.d.projects[c].tech_prereq)
    } else if g.religion_game_turn_founded[r] == -1 {
        info.tech_prereq
    } else {
        None
    };
    let Some(path) = goal.filter(|&t| !g.team_is_has_tech(g.players[p].team, Some(t))).and_then(|t| crate::tech_plan::path(g, p, t)) else { return Vec::new() };
    let left: i64 = path.techs.iter().map(|&t| crate::tech_plan::effective_left(g, p, t)).sum();
    let rate = crate::tech_plan::base_rate(g, p) as i64;
    if left <= rate * scaled(g, SPIKE_TECH_TURNS as i32) as i64 { path.techs } else { Vec::new() }
}

/// Hyborem's Contract in our most productive city, for a civilization on the way to Doom that
/// can still win only the mortal way.
pub fn contract(g: &Game, c: CityId) -> Option<crate::production::Choice> {
    let p = g.cities[c].owner;
    if route(g, p) != Route::Doom || g.player_sides(p).demonic || crate::victory::has_lifeboat(g, p) {
        return None;
    }
    crate::civs::own::first_ritual(g, c, "PROJECT_HYBOREMS_CONTRACT")
}

/// The Raising of Carcosa in our most productive city, as soon as it can be begun.
pub fn raise_carcosa(g: &Game, c: CityId) -> Option<crate::production::Choice> {
    crate::civs::own::first_ritual(g, c, ffh_core::armageddon::CARCOSA_RITUAL)
}

fn choose_route(g: &Game, p: PlayerId, plan: &mut GrandPlan) {
    let open = routes(g, p);
    // A route is kept for a while though it looks closed (an estimate of a lifeboat's turns goes
    // back and forth over the deadline), unless the civilization cannot win that way at all.
    let sides = g.player_sides(p);
    let off = counter_off(g);
    let able = plan.route != Route::None && if off { !matches!(plan.route, Route::Doom | Route::SeizeLifeboat) } else { sides.mortal || plan.route == Route::Doom };
    if let Some(ordered) = plan.order.route {
        if able && plan.route == ordered {
            return;
        }
        plan.order.route = None;
        end_order(g, p, plan, "route_closed");
    }
    if able && g.game_turn() - plan.route_since < scaled(g, ROUTE_TURNS) {
        return;
    }
    let mut best: Option<(Route, i64)> = None;
    for &(r, score) in &open {
        let score = score + if r == plan.route { KEEP_ROUTE } else { 0 };
        if best.map_or(true, |b| score > b.1) {
            best = Some((r, score));
        }
    }
    let (route, score) = best.unwrap_or_default();
    if route != plan.route {
        crate::trace!(g, p, "route: {:?} (score {}), was {:?}", route, score, plan.route);
        g.tel_decision(p, "plan", "route", route_name(route), score, String::new);
        plan.route = route;
        plan.route_since = g.game_turn();
    }
}

/// Records that an order (or a part of one, already taken off the plan) ended by itself.
fn end_order(g: &Game, p: PlayerId, plan: &mut GrandPlan, why: &str) {
    crate::trace!(g, p, "order over: {}", why);
    plan.order_ended = Some((g.game_turn(), why.to_string()));
}

/// Does the army of `p` peak now: it means to take a lifeboat, and the counter is close to 100?
pub fn peak(g: &Game, p: PlayerId) -> bool {
    route(g, p) == Route::SeizeLifeboat && !g.armageddon_began() && crate::victory::turns_to_100_likely(g) <= scaled(g, PEAK_TURNS)
}

// ----------------------------------------------------------------------------
// Spikes
// ----------------------------------------------------------------------------

/// The techs `p` lacks to train `u` (its own and its building's, prerequisites included) and the
/// research they take. `None` if one is out of reach for good.
fn missing_techs(g: &Game, p: PlayerId, u: UnitType) -> Option<(Vec<TechType>, i64)> {
    let d = g.d;
    let info = &d.units[u];
    let team = g.players[p].team;
    let mut goals: Vec<TechType> = info.prereq_and_tech.into_iter().chain(info.prereq_and_techs.iter().copied()).collect();
    if let Some(b) = g.player_get_civilization_type(p).and_then(|civ| crate::production::unit_building(d, civ, info)) {
        goals.extend(d.buildings[b].prereq_and_tech);
        goals.extend(d.buildings[b].prereq_and_techs.iter().flatten().copied());
    }
    let mut techs: Vec<TechType> = Vec::new();
    for t in goals {
        if g.team_is_has_tech(team, Some(t)) {
            continue;
        }
        for x in crate::tech_plan::path(g, p, t)?.techs {
            if !techs.contains(&x) {
                techs.push(x);
            }
        }
    }
    let left = techs.iter().map(|&t| crate::tech_plan::effective_left(g, p, t)).sum();
    Some((techs, left))
}

/// An attacker a spike could mass.
struct Arm {
    unit: UnitType,
    strength: i64,
    /// Turns of research to it (0: we can train it).
    tech_turns: i64,
}

/// The attackers `p` can mass within [`SPIKE_TECH_TURNS`]: the best it trains now, and every one a
/// clear step above it ([`SPIKE_STEP_PCT`]).
fn arms(g: &Game, p: PlayerId) -> Vec<Arm> {
    let rate = crate::tech_plan::base_rate(g, p) as i64;
    let all: Vec<(UnitType, i64)> = g.d.units.keys().filter_map(|u| crate::probes::attacker_strength(g, p, u).map(|s| (u, s))).filter(|&(u, _)| crate::probes::has_unit_resources(g, p, u)).collect();
    let mut now: Option<(UnitType, i64)> = None;
    let mut later = Vec::new();
    for (u, strength) in all {
        if g.player_can_train(p, u, false, false, false) {
            if now.map_or(true, |n| strength > n.1) {
                now = Some((u, strength));
            }
        } else {
            later.push((u, strength));
        }
    }
    let best = now.map_or(0, |n| n.1);
    let mut out: Vec<Arm> = now.into_iter().map(|(unit, strength)| Arm { unit, strength, tech_turns: 0 }).collect();
    for (unit, strength) in later {
        if strength * 100 < best * SPIKE_STEP_PCT {
            continue;
        }
        let Some((techs, left)) = missing_techs(g, p, unit) else { continue };
        let tech_turns = left / rate + 1;
        if !techs.is_empty() && tech_turns <= scaled(g, SPIKE_TECH_TURNS as i32) as i64 {
            out.push(Arm { unit, strength, tech_turns });
        }
    }
    out
}

/// The strength of the best city defender `q` can train in `turns` turns, at its research now.
fn best_defender(g: &Game, q: PlayerId, defenders: &[(UnitType, i64, i64)], turns: i64) -> i64 {
    let rate = crate::tech_plan::base_rate(g, q) as i64;
    defenders.iter().filter(|d| d.2 <= rate * turns).map(|d| d.1).max().unwrap_or(0)
}

/// The common land units `q` could garrison a city with: each with its strength there and the
/// research `q` lacks for it.
fn defenders(g: &Game, q: PlayerId) -> Vec<(UnitType, i64, i64)> {
    let d = g.d;
    let mut out = Vec::new();
    for u in d.units.keys() {
        let info = &d.units[u];
        let Some(class) = info.unit_class_type else { continue };
        if info.domain_type != Some(DomainType::DOMAIN_LAND) || info.found || info.production_cost <= 0 || info.min_level > 0 || !g.player_offers_unit(q, u) {
            continue;
        }
        if crate::production::is_hero(d, info) || info.prereq_religion.is_some() || ffh_core::utils::is_limited_unit_class(d, class) || !crate::probes::has_unit_resources(g, q, u) {
            continue;
        }
        // (The ratings alone, as the spike's attack: `SPIKE_EDGE_PCT` was measured with them.)
        let strength = crate::production::city_defense_rating(d, info);
        if g.player_can_train(q, u, false, false, false) {
            out.push((u, strength, 0));
        } else if let Some((_, left)) = missing_techs(g, q, u).filter(|m| !m.0.is_empty()) {
            out.push((u, strength, left));
        }
    }
    out
}

/// Attackers `p` has (or trains) at least four fifths as strong as its spike's.
fn massed(g: &Game, p: PlayerId, unit: UnitType) -> i32 {
    let bar = g.d.units[unit].attack_rating() * 4 / 5;
    let strong = |u: UnitType| {
        let info = &g.d.units[u];
        info.domain_type == Some(DomainType::DOMAIN_LAND) && !info.only_defensive && info.attack_rating() >= bar
    };
    g.players[p].units.iter().filter(|&&u| strong(g.units[u].unit_type) && crate::military::is_army_unit(g, u)).count() as i32
}

/// The rival that will have `target`, if `p`'s side with power `ours` cannot outdo it: at war with it
/// and stronger than it by [`RIVAL_BEATS_PCT`]. A beaten civilization capitulates to the enemy that
/// holds its capital (`vassals::demand`), or loses its cities to it, so whoever starts later
/// prepares for nothing (docs/AI_LOG.md, "No spike on a rival's victim"). Asked when a victim is
/// chosen; it says nothing any more once our own army stands. Our master and our vassals are no
/// rivals.
fn beaten_by(g: &Game, p: PlayerId, target: TeamId, ours: i64) -> Option<TeamId> {
    let team = g.players[p].team;
    let theirs = g.team_get_power(target, true).max(1) as i64;
    g.civ_team_ids().find(|&e| {
        e != team
            && e != target
            && g.team_is_alive(e)
            && !g.teams[e].vassal[team]
            && !g.teams[team].vassal[e]
            && g.team_at_full_war(e, target)
            && {
                let power = g.team_get_power(e, true).max(1) as i64;
                power * 100 >= theirs * RIVAL_BEATS_PCT && ours * 100 < power * OUTDO_RIVAL_PCT
            }
    })
}

/// A spike `p` could start.
struct Spike {
    target: TeamId,
    unit: UnitType,
    /// Turns until its army stands.
    turns: i64,
    goal: i32,
    score: i64,
}

/// May `p` prepare a war on `other`'s team at all (met, declarable, no fresh peace, no friend a
/// cautious leader spares, no partner), and how far is it over land, with a way there
/// (`diplomacy::land_way`)?
fn victim(g: &Game, p: PlayerId, bar: &crate::diplomacy::WarBar, other: PlayerId) -> Option<i32> {
    let (team, op) = (g.players[p].team, &g.players[other]);
    let ot = op.team;
    if !op.alive || ot == team || g.player_is_barbarian(other) || op.cities.is_empty() || !crate::diplomacy::is_team_leader(g, other) || g.team_is_a_vassal(ot) {
        return None;
    }
    if !g.teams[team].has_met[ot] || !g.team_can_declare_war(team, ot) || partners(g, p, other) {
        return None;
    }
    if g.teams[team].ai_at_peace_counter[ot] < 10 && g.teams[team].ai_has_met_counter[ot] > 10 {
        return None;
    }
    if bar.spare_friends && crate::diplomacy::relation(g, p, other) > 1 {
        return None;
    }
    crate::diplomacy::reach_distance(g, team, ot).filter(|&d| d <= 16 && bar.ways.way(g, team, ot))
}

/// The best spike open to `p`: for each neighbour in reach and each attacker of [`arms`], the
/// turns to research and mass it, the best defender the neighbour can have by then, and both
/// powers on that day.
fn choose_spike(g: &Game, p: PlayerId) -> Option<Spike> {
    let team = g.players[p].team;
    let bar = crate::diplomacy::war_bar(g, p);
    let victims: Vec<(PlayerId, i32)> = g.player_ids().into_iter().filter_map(|q| victim(g, p, &bar, q).map(|d| (q, d))).collect();
    if victims.is_empty() {
        return None;
    }
    let arms = arms(g, p);
    let route = route(g, p);
    let power = g.team_get_power(team, true).max(1) as i64;
    let hammers = g.players[p].cities.iter().map(|&c| g.city_yield_rate(c, YieldType::YIELD_PRODUCTION).max(0) as i64).sum::<i64>() * MASS_SHARE_PCT / 100;
    let mut best: Option<Spike> = None;
    for (other, dist) in victims {
        let target = g.players[other].team;
        let garrison = defenders(g, other);
        let theirs = crate::diplomacy::defensive_power_against(g, target, team).max(1);
        let needed = crate::diplomacy::army_needed_for_war(g, p, target);
        let need_ratio = bar.need_against(g, p, target);
        for arm in &arms {
            let missing = (needed - massed(g, p, arm.unit)).max(0) as i64;
            let mass = missing * g.player_get_production_needed_unit(p, arm.unit).max(1) as i64 / hammers.max(1);
            let turns = arm.tech_turns + mass;
            if turns > scaled(g, SPIKE_TURNS as i32) as i64 {
                continue;
            }
            let edge = arm.strength * 100 / best_defender(g, other, &garrison, turns).max(1);
            if edge < SPIKE_EDGE_PCT {
                continue;
            }
            // Both powers on the day: ours with the new army, theirs grown by a percent a turn.
            let ours = power + missing * g.player_unit_power(p, arm.unit).max(0) as i64;
            let ratio = ours * 100 / (theirs * (100 + turns) / 100).max(1);
            if ratio < need_ratio || beaten_by(g, p, target, ours).is_some() {
                continue;
            }
            let cities = g.teams[target].num_cities;
            let total = route == Route::Domination || ratio >= crate::diplomacy::TOTAL_WAR_RATIO;
            let goal = if total { cities } else { ((cities + 1) / 2).max(1) };
            // What the route wants of a victim.
            let aim = match route {
                Route::Outlast | Route::HoldBack if !counter_off(g) && g.player_sides(other).demonic => 40,
                Route::SeizeLifeboat | Route::Doom | Route::Outlast | Route::HoldBack if crate::victory::has_lifeboat(g, other) => 60,
                _ => 0,
            };
            let score = edge.min(200) + ratio.min(250) / 2 + cities as i64 * 10 - dist as i64 * 6 - turns * 3 - crate::diplomacy::relation(g, p, other) as i64 * 15 + aim;
            if best.as_ref().map_or(true, |b| score > b.score) {
                best = Some(Spike { target, unit: arm.unit, turns, goal, score });
            }
        }
    }
    best
}

/// Cities of ours taken from `target` since turn `since`.
fn taken(g: &Game, p: PlayerId, target: TeamId, since: i32) -> i32 {
    g.players[p].cities.iter().filter(|&&c| g.cities[c].game_turn_acquired >= since && g.cities[c].previous_owner.is_some_and(|q| g.players[q].team == target)).count() as i32
}

/// Is `p`'s edge in its spike's war on `target` gone: measured as the gate that began the war measured
/// it (the victim's other enemies counted, its pact partners that stayed out not), and clearly under
/// that gate's bar?
fn edge_gone(g: &Game, p: PlayerId, target: TeamId) -> bool {
    let bar = crate::diplomacy::war_bar(g, p).need_ratio * EDGE_GONE_OF_BAR_PCT / 100;
    crate::diplomacy::war_edge(g, g.players[p].team, target) < bar.min(EDGE_GONE_PCT)
}

/// The spike under way: `None` to go on, or why it is over. It is won with its cities taken (`goal`)
/// or the victim our vassal, cities or none.
fn review_spike(g: &Game, p: PlayerId, plan: &mut GrandPlan) -> Option<&'static str> {
    let team = g.players[p].team;
    let turn = g.game_turn();
    // (An ordered war is somebody else's judgment: our own doubts do not end it.)
    let ordered = plan.order.step == Some(Step::Spike);
    let Some(target) = plan.target else { return Some("no_target") };
    if !g.team_is_alive(target) {
        return Some("target_dead");
    }
    if let Some(master) = g.team_master(target) {
        return Some(if master == team { "our_vassal" } else { "their_vassal" });
    }
    let war = g.team_at_full_war(team, target);
    if war && !plan.at_war {
        plan.at_war = true;
        plan.since = turn;
        plan.until = turn + scaled(g, SPIKE_WAR_TURNS);
        return None;
    }
    if plan.at_war {
        if !war {
            return Some("peace");
        }
        let cities = taken(g, p, target, plan.since);
        if cities >= plan.goal {
            return Some("goal");
        }
        if !ordered && edge_gone(g, p, target) {
            return Some("edge_gone");
        }
        // Each city taken buys the war more time.
        if turn >= plan.until + cities * scaled(g, SPIKE_WAR_TURNS / 2) {
            return Some("war_time_up");
        }
        return None;
    }
    if turn >= plan.until && crate::diplomacy::preparing_target(g, team) != Some(target) {
        return Some("never_ready");
    }
    // (Whether the war is still worth it, `diplomacy::manage` asks before it declares.)
    let q = crate::diplomacy::team_leader(g, target)?;
    if !ordered && partners(g, p, q) {
        return Some("partner");
    }
    (!g.team_can_declare_war(team, target)).then_some("no_war")
}

// ----------------------------------------------------------------------------
// The review
// ----------------------------------------------------------------------------

/// Is `p` losing a war: an enemy half again as strong that has the better of the fighting?
fn losing(g: &Game, team: TeamId) -> bool {
    let ours = g.team_get_power(team, true).max(1) as i64;
    g.team_ids().into_iter().any(|t| {
        t != team
            && !g.team_is_barbarian(t)
            && g.team_is_alive(t)
            && g.team_at_full_war(team, t)
            && g.team_get_power(t, true) as i64 * 2 > ours * 3
            && g.teams[t].ai_war_success[team] > g.teams[team].ai_war_success[t] + 10
    })
}

/// Free sites enough to settle before anything else.
fn expands(ai: &Ai, g: &Game, p: PlayerId) -> bool {
    let pl = &g.players[p];
    let n = pl.cities.len();
    if n >= 7 || pl.max_cities > 0 && n as i32 >= pl.max_cities || crate::production::financial_trouble(g, p) {
        return false;
    }
    let sites = crate::sites::sites(ai, g, p).len();
    n < 4 && sites >= 1 || sites >= 3
}

fn set_step(g: &Game, p: PlayerId, plan: &mut GrandPlan, step: Step, why: &'static str) {
    if plan.step != step {
        crate::trace!(g, p, "step: {:?} ({}), was {:?}", step, why, plan.step);
        g.tel_decision(p, "plan", step_name(step), why, 0, String::new);
        plan.step = step;
        plan.since = g.game_turn();
    }
}

/// Once a turn, before the empire's decisions: the route and the step of player `p`.
pub fn review(ai: &Ai, g: &mut Game, p: PlayerId) {
    if !plans(g, p) {
        let old = std::mem::take(&mut g.players[p].grand_plan);
        let mut plan = GrandPlan { order_ended: old.order_ended, ..Default::default() };
        if old.order != PlanOrder::default() {
            end_order(g, p, &mut plan, if g.team_is_a_vassal(g.players[p].team) { "vassal" } else { "no_plan" });
        }
        g.players[p].grand_plan = plan;
        return;
    }
    let team = g.players[p].team;
    let turn = g.game_turn();
    let mut plan = g.players[p].grand_plan.clone();
    // (A garrison ordered for a city that is no longer ours goes with it.)
    plan.order.garrison.retain(|&(c, _)| g.cities.contains(c) && g.cities[c].owner == p);
    let due = (turn + p.0 as i32) % REVIEW_TURNS == 0;
    if due || plan.route == Route::None {
        choose_route(g, p, &mut plan);
        g.players[p].grand_plan.route = plan.route;
    }
    // The team to make peace with is forgotten once there is peace.
    if plan.step != Step::Spike && plan.target.is_some_and(|t| !g.team_is_alive(t) || !g.at_war(team, t)) {
        plan.target = None;
    }
    let mut over = false;
    if plan.step == Step::Spike {
        if let Some(why) = review_spike(g, p, &mut plan) {
            over = true;
            let ordered = plan.order.step.take_if(|s| *s == Step::Spike).is_some();
            if ordered {
                end_order(g, p, &mut plan, why);
            }
            let target = plan.target;
            // Somebody else had the victim before our war: the army stands, and has done nothing.
            let fresh = !plan.at_war && matches!(why, "their_vassal" | "target_dead");
            // (A victim that capitulates to us is all we came for.)
            let cities = if why == "our_vassal" { plan.goal } else { target.map_or(0, |t| taken(g, p, t, plan.since)) };
            crate::trace!(g, p, "spike on {:?} over: {} ({} cities of {})", target, why, if plan.at_war { cities } else { 0 }, plan.goal);
            g.tel_decision(p, "plan", "spike_over", why, if plan.at_war { cities as i64 } else { -1 }, String::new);
            // A war plan the spike made goes with it.
            if !plan.at_war {
                if let Some(t) = target.filter(|&t| crate::diplomacy::preparing_target(g, team) == Some(t)) {
                    g.team_ai_set_war_plan(team, t, None, true);
                }
                plan.target = None;
            }
            // The cities taken and twice their strength left: on to the rest of them.
            let more = target.filter(|&t| !ordered && why == "goal" && g.team_is_alive(t) && g.teams[t].num_cities > 0 && (plan.route == Route::Domination || crate::diplomacy::press_conquest(g, team, t)));
            if let Some(t) = more {
                plan.goal += g.teams[t].num_cities;
                over = false;
            } else {
                plan.at_war = false;
                plan.unit = None;
                plan.rest_until = turn + if plan.route == Route::Domination || fresh { 0 } else { scaled(g, REST_TURNS) };
                set_step(g, p, &mut plan, Step::BuildUp, why);
            }
        }
    }
    let at_war = g.team_ids().into_iter().any(|t| t != team && !g.team_is_barbarian(t) && g.team_is_alive(t) && g.at_war(team, t));
    if at_war && losing(g, team) {
        if plan.step != Step::Survive {
            plan.target = None;
            plan.unit = None;
            plan.at_war = false;
            set_step(g, p, &mut plan, Step::Survive, "losing");
            // (An ordered war is lost with it; a peaceful order goes on once we are safe.)
            if plan.order.step.take_if(|s| *s == Step::Spike).is_some() {
                end_order(g, p, &mut plan, "losing");
            }
        }
    } else if let Some(step) = plan.order.step.filter(|&s| s != Step::Spike) {
        set_step(g, p, &mut plan, step, "ordered");
    } else if plan.step != Step::Spike && !over && (due || plan.step == Step::Survive) {
        let target = plan.target;
        if crate::victory::has_lifeboat(g, p) {
            set_step(g, p, &mut plan, Step::Secure, "lifeboat");
        } else if !at_war && expands(ai, g, p) {
            set_step(g, p, &mut plan, Step::Expand, "sites");
        } else {
            set_step(g, p, &mut plan, Step::BuildUp, "default");
        }
        // (With four cities a war worth having comes before the fifth.)
        if plan.step == Step::BuildUp || plan.step == Step::Expand && g.players[p].cities.len() >= 4 {
            let ready = due && !at_war && target.is_none() && turn >= plan.rest_until && !g.armageddon_began() && crate::diplomacy::is_team_leader(g, p) && g.players[p].cities.len() >= 2;
            if ready && crate::diplomacy::preparing_target(g, team).is_none() && !crate::production::financial_trouble(g, p) {
                if let Some(s) = choose_spike(g, p) {
                    crate::trace!(g, p, "spike: {} against team {:?} in {} turns, for {} cities (score {})", g.d.units[s.unit].base.type_, s.target, s.turns, s.goal, s.score);
                    let what = format!("team {} with {}", s.target.0, g.d.units[s.unit].base.type_);
                    g.tel_decision(p, "plan", &what, "spike_target", s.turns, String::new);
                    plan.target = Some(s.target);
                    plan.unit = Some(s.unit);
                    plan.goal = s.goal;
                    plan.at_war = false;
                    plan.until = turn + s.turns as i32 + scaled(g, SPIKE_SLACK);
                    set_step(g, p, &mut plan, Step::Spike, "edge");
                }
            }
        }
    }
    g.players[p].grand_plan = plan;
}

// ----------------------------------------------------------------------------
// Orders from outside
// ----------------------------------------------------------------------------

/// What `set_plan` asks: the route and the step to hold (`None`: the AI's own choice), and a spike's
/// war.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Orders {
    pub route: Option<Route>,
    pub step: Option<Step>,
    pub target: Option<TeamId>,
    /// The attacker to mass (`None`: the best `p` can train now).
    pub unit: Option<UnitType>,
    /// The cities to take (`None`: one).
    pub goal: Option<i32>,
    /// The turns to prepare the war in (`None`: [`SPIKE_TURNS`] at this speed).
    pub turns: Option<i32>,
    /// The least garrison of these cities, whatever the step.
    pub garrison: Vec<(CityId, i32)>,
}

/// The most turns an ordered war may be prepared in.
pub const ORDER_TURNS_MAX: i32 = 200;
/// The largest garrison that may be ordered for a city.
pub const ORDER_GARRISON_MAX: i32 = 10;

/// The routes open to `p`, the most promising first.
pub fn open_routes(g: &Game, p: PlayerId) -> Vec<Route> {
    let mut open = routes(g, p);
    open.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
    open.into_iter().map(|(r, _)| r).collect()
}

/// The attackers `p` could mass for a war, each with the turns of research to it (0: trainable now).
pub fn attackers(g: &Game, p: PlayerId) -> Vec<(UnitType, i64)> {
    arms(g, p).into_iter().map(|a| (a.unit, a.tech_turns)).collect()
}

/// The plan of `p` under orders `o`, or why they cannot be given. Nothing changes: [`give`] does.
/// Asked for a human too (its orders are for the turns the AI plays for it).
pub fn order(g: &Game, p: PlayerId, o: &Orders) -> Result<GrandPlan, String> {
    let team = g.players[p].team;
    let turn = g.game_turn();
    let old = &g.players[p].grand_plan;
    // No orders: nothing to refuse, whoever gives none.
    if *o == Orders::default() && (g.players[p].cities.is_empty() || g.team_is_a_vassal(team)) {
        return Ok(GrandPlan { order: PlanOrder::default(), order_ended: None, ..old.clone() });
    }
    if g.players[p].cities.is_empty() {
        return Err("no cities: nothing to plan with yet".into());
    }
    if g.team_is_a_vassal(team) {
        return Err("a vassal has no plan of its own".into());
    }
    let mut plan = old.clone();
    for &(c, n) in &o.garrison {
        if !g.cities.contains(c) || g.cities[c].owner != p {
            return Err(format!("garrison: city {} is not yours", c.0));
        }
        if !(1..=ORDER_GARRISON_MAX).contains(&n) {
            return Err(format!("garrison: 1 to {ORDER_GARRISON_MAX} units"));
        }
    }
    plan.order = PlanOrder { route: o.route, step: o.step, garrison: o.garrison.clone() };
    plan.order_ended = None;
    if let Some(route) = o.route {
        let open = open_routes(g, p);
        if !open.contains(&route) {
            let names: Vec<&str> = open.into_iter().map(route_name).collect();
            return Err(format!("the route {} is not open (open: {})", route_name(route), names.join(", ")));
        }
        if plan.route != route {
            plan.route = route;
            plan.route_since = turn;
        }
    }
    if o.step != Some(Step::Spike) && (o.target.is_some() || o.unit.is_some() || o.goal.is_some() || o.turns.is_some()) {
        return Err("target, unit, goal and turns belong to the step spike".into());
    }
    if o.step == Some(Step::Survive) {
        return Err("survive is the AI's own step, while it is losing a war".into());
    }
    // A war of the old plan under way is ended, or goes on when the orders are for the same one.
    let fought = old.target.filter(|_| old.step == Step::Spike && old.at_war);
    if o.step == Some(Step::Spike) {
        let target = o.target.ok_or("a spike needs a target")?;
        if target == team || !g.team_is_alive(target) || g.team_is_barbarian(target) || !g.teams[team].has_met[target] {
            return Err("the target is not a living civilization you have met".into());
        }
        if !g.at_war(team, target) && !g.team_can_declare_war(team, target) {
            return Err("you cannot declare war on the target now".into());
        }
        if !g.at_war(team, target) && !crate::diplomacy::can_reach(g, p, target) {
            return Err("your army has no way to the target now".into());
        }
        let unit = match o.unit {
            Some(u) => {
                let trainable = crate::probes::attacker_strength(g, p, u).is_some() && crate::probes::has_unit_resources(g, p, u) && missing_techs(g, p, u).is_some();
                if !trainable {
                    return Err(format!("{} is no attacker your cities can mass", g.d.units[u].base.type_));
                }
                u
            }
            None => arms(g, p).into_iter().find(|a| a.tech_turns == 0).map(|a| a.unit).ok_or("no attacker can be trained now: name a unit")?,
        };
        let goal = o.goal.unwrap_or(1);
        let turns = o.turns.unwrap_or_else(|| scaled(g, SPIKE_TURNS as i32));
        if goal < 1 {
            return Err("goal: at least one city".into());
        }
        if !(1..=ORDER_TURNS_MAX).contains(&turns) {
            return Err(format!("turns: 1 to {ORDER_TURNS_MAX}"));
        }
        plan.target = Some(target);
        plan.unit = Some(unit);
        plan.goal = goal;
        if fought != Some(target) {
            // The same order again goes on with the war: its time counts from the first.
            if old.order.step != Some(Step::Spike) || old.target != Some(target) {
                plan.since = turn;
            }
            plan.at_war = false;
            plan.until = plan.since + turns;
        }
        plan.step = Step::Spike;
    } else if let Some(step) = o.step {
        if plan.step != step {
            plan.step = step;
            plan.since = turn;
        }
        // (With a target left, `wants_peace` ends its war.)
        plan.target = fought;
        plan.at_war = false;
        plan.unit = None;
    } else if old.order.step.is_some() {
        // The step goes back to the AI, which chooses at its next review.
        plan.step = Step::BuildUp;
        plan.since = turn;
        plan.target = fought;
        plan.at_war = false;
        plan.unit = None;
    }
    Ok(plan)
}

/// Gives `p` the plan of [`order`]: a war it prepares on anybody but the plan's target is dropped.
pub fn give(g: &mut Game, p: PlayerId, plan: GrandPlan) {
    let team = g.players[p].team;
    let keep = plan.target.filter(|_| plan.step == Step::Spike);
    if plan.order.step.is_some() {
        if let Some(t) = crate::diplomacy::preparing_target(g, team).filter(|&t| Some(t) != keep) {
            g.team_ai_set_war_plan(team, t, None, true);
        }
    }
    g.players[p].grand_plan = plan;
}

/// Is `p` ordered into a peaceful step: it starts no war of expansion and no raid war?
pub fn ordered_peace(g: &Game, p: PlayerId) -> bool {
    g.players[p].grand_plan.order.step.is_some_and(|s| s != Step::Spike)
}

/// Is the war on `target` one `p` was ordered to fight?
pub fn ordered_war(g: &Game, p: PlayerId, target: TeamId) -> bool {
    let plan = &g.players[p].grand_plan;
    plan.order.step == Some(Step::Spike) && plan.target == Some(target)
}

/// The least garrison ordered for city `c`: soldiers that stay in it ([`garrison_soldiers`]), besides
/// its own guards, which it has unasked (0: none ordered).
/// For the turns the AI plays: a human's own turns read none.
pub fn ordered_garrison(g: &Game, c: CityId) -> i32 {
    let pl = &g.players[g.cities[c].owner];
    if pl.human {
        return 0;
    }
    pl.grand_plan.order.garrison.iter().filter(|x| x.0 == c).map(|x| x.1).max().unwrap_or(0)
}

/// The soldiers kept, besides the guards, in a city that decides a war ([`decides_war`]).
const CAPITAL_SOLDIERS: i32 = 2;

/// Does city `c` decide a war of its owner (`ffh_core::capitulation`): its capital while it is at
/// war with a civilization (raid wars aside), or an enemy's capital it holds towards a capitulation?
fn decides_war(g: &Game, c: CityId) -> bool {
    let (team, plot) = (g.city_team(c), g.city_plot(c));
    let capital = g.city_is_capital(c);
    g.civ_team_ids().any(|e| {
        e != team && g.team_is_alive(e) && g.team_at_full_war(team, e) && (capital || crate::vassals::holds_capital(g, team, e) && g.team_capital_hold(e, team).is_some_and(|h| h.plot == plot))
    })
}

/// The least garrison of city `c`, in soldiers as [`ordered_garrison`]'s: the one ordered, and
/// [`CAPITAL_SOLDIERS`] where the city decides a war. 0 for a human's city.
pub fn least_garrison(g: &Game, c: CityId) -> i32 {
    if g.players[g.cities[c].owner].human {
        return 0;
    }
    ordered_garrison(g, c).max(if decides_war(g, c) { CAPITAL_SOLDIERS } else { 0 })
}

/// Is `u` a unit whose work is to stay in a city?
fn garrison_role(g: &Game, u: UnitId) -> bool {
    matches!(g.units[u].ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE | UnitAIType::UNITAI_CITY_COUNTER | UnitAIType::UNITAI_CITY_SPECIAL))
}

/// The soldiers that stay in city `c` to defend it: not its guards, nor an army in it, which leaves
/// again.
pub fn garrison_soldiers(g: &Game, c: CityId) -> i32 {
    let (p, plot) = (g.cities[c].owner, g.city_plot(c));
    let guards = g.city_guard_units(c);
    g.map.plots[plot].units.iter().filter(|&&u| g.units[u].owner == p && garrison_role(g, u) && !guards.contains(&u) && g.unit_can_defend(u, Some(plot))).count() as i32
}

/// Does city `c` lack units of its least garrison ([`least_garrison`])?
pub fn garrison_short(g: &Game, c: CityId) -> bool {
    let n = least_garrison(g, c);
    n > 0 && garrison_soldiers(g, c) < n
}

/// Would `u`'s leaving its city leave it short of its least garrison?
pub fn garrison_keeps(g: &Game, u: UnitId) -> bool {
    let p = g.units[u].owner;
    let Some(c) = g.unit_plot_opt(u).and_then(|q| g.map.plots[q].plot_city).filter(|&c| g.cities[c].owner == p) else { return false };
    let n = least_garrison(g, c);
    n > 0 && garrison_role(g, u) && garrison_soldiers(g, c) <= n
}

/// The soldiers city `c` keeps when it lends its spare ones to another: one, or its least garrison.
pub fn soldiers_kept(g: &Game, c: CityId) -> i32 {
    least_garrison(g, c).max(1)
}

// ----------------------------------------------------------------------------
// What the plan asks of the rest
// ----------------------------------------------------------------------------

/// The victim of `p`'s spike before the war.
fn preparing(g: &Game, p: PlayerId) -> Option<(TeamId, UnitType)> {
    let plan = &g.players[p].grand_plan;
    (plan.step == Step::Spike && !plan.at_war).then_some(())?;
    plan.target.zip(plan.unit)
}

/// The team `p`'s spike is ready to prepare the war on: its attacker can be trained.
pub fn strike_target(g: &Game, p: PlayerId) -> Option<TeamId> {
    preparing(g, p).filter(|&(_, u)| g.player_can_train(p, u, false, false, false)).map(|(t, _)| t)
}

/// May `p` prepare a war of expansion on `target`: not with a lifeboat to hold, nor on another
/// while its spike waits for its attacker, nor a new one on a rival's victim ([`beaten_by`]).
pub fn may_expand_by_war(g: &Game, p: PlayerId, target: TeamId) -> bool {
    if ordered_peace(g, p) {
        return false;
    }
    match step(g, p) {
        Step::Secure | Step::Survive => false,
        Step::Spike => g.players[p].grand_plan.target == Some(target),
        _ => !plans(g, p) || beaten_by(g, p, target, g.team_get_power(g.players[p].team, true) as i64).is_none(),
    }
}

/// Has the spike on `target` its attackers together? True for any other war.
pub fn mustered(g: &Game, p: PlayerId, target: TeamId) -> bool {
    match preparing(g, p) {
        Some((t, u)) if t == target => massed(g, p, u) * 2 >= crate::diplomacy::army_needed_for_war(g, p, target),
        _ => true,
    }
}

/// A war of expansion `p` prepares on `target` becomes its spike, with its best attacker.
pub fn adopt(g: &mut Game, p: PlayerId, target: TeamId, total: bool) {
    let plan = &g.players[p].grand_plan;
    if !plans(g, p) || plan.order.step.is_some() || plan.step == Step::Spike && plan.target == Some(target) {
        return;
    }
    let Some(unit) = arms(g, p).into_iter().find(|a| a.tech_turns == 0).map(|a| a.unit) else { return };
    let cities = g.teams[target].num_cities;
    let mut plan = plan.clone();
    plan.target = Some(target);
    plan.unit = Some(unit);
    plan.goal = if total || plan.route == Route::Domination { cities } else { ((cities + 1) / 2).max(1) };
    plan.at_war = false;
    plan.until = g.game_turn() + scaled(g, 40);
    set_step(g, p, &mut plan, Step::Spike, "opening");
    g.players[p].grand_plan = plan;
}

/// The war prepared on `target` was dropped before it was declared, for `why`.
pub fn dropped(g: &mut Game, p: PlayerId, target: TeamId, why: &str) {
    let turn = g.game_turn();
    let rest = scaled(g, REST_TURNS);
    let mut plan = g.players[p].grand_plan.clone();
    if plan.step == Step::Spike && plan.target == Some(target) && !plan.at_war {
        g.tel_decision(p, "plan", "spike_over", "dropped", -1, String::new);
        plan.target = None;
        plan.unit = None;
        plan.rest_until = turn + rest;
        set_step(g, p, &mut plan, Step::BuildUp, "dropped");
        if plan.order.step.take_if(|s| *s == Step::Spike).is_some() {
            end_order(g, p, &mut plan, why);
        }
        g.players[p].grand_plan = plan;
    }
}

/// What the plan says of peace with `enemy`: `Some(false)` while a spike's war on it goes on,
/// `Some(true)` once the spike is over or a war is being lost.
pub fn wants_peace(g: &Game, p: PlayerId, enemy: TeamId) -> Option<bool> {
    let plan = &g.players[p].grand_plan;
    match plan.step {
        Step::Spike if plan.at_war && plan.target == Some(enemy) => Some(false),
        Step::Survive => (g.team_get_power(enemy, true) > g.team_get_power(g.players[p].team, true)).then_some(true),
        Step::Spike => None,
        _ => (plan.target == Some(enemy)).then_some(true),
    }
}

/// The techs `p`'s plan needs next, for `research::choose`: those of the spike's attacker, of the
/// best attacker in reach while the army peaks, else of the way to Doom.
pub fn techs(g: &Game, p: PlayerId) -> Vec<TechType> {
    let unit = match preparing(g, p) {
        Some((_, u)) => Some(u),
        None if peak(g, p) => arms(g, p).into_iter().max_by_key(|a| (a.strength, std::cmp::Reverse(a.unit))).map(|a| a.unit),
        None => None,
    };
    let arms = unit.and_then(|u| missing_techs(g, p, u)).map_or(Vec::new(), |m| m.0);
    if arms.is_empty() { faith_techs(g, p) } else { arms }
}

/// The peacetime army target of `p` under its plan, `standard` without, `least` the smallest.
pub fn army_target(g: &Game, p: PlayerId, standard: i32, least: i32) -> i32 {
    if peak(g, p) {
        standard * 3 / 2 + 1
    } else if step(g, p) == Step::Expand {
        standard.min(least)
    } else {
        standard
    }
}

/// Every route and step by the name [`route_name`] and [`step_name`] give it.
pub fn route_named(name: &str) -> Option<Route> {
    [Route::Domination, Route::BuildLifeboat, Route::SeizeLifeboat, Route::Doom, Route::HoldBack, Route::Outlast].into_iter().find(|&r| route_name(r) == name)
}

pub fn step_named(name: &str) -> Option<Step> {
    [Step::BuildUp, Step::Expand, Step::Spike, Step::Secure, Step::Survive].into_iter().find(|&s| step_name(s) == name)
}

pub fn route_name(r: Route) -> &'static str {
    match r {
        Route::None => "none",
        Route::Domination => "domination",
        Route::BuildLifeboat => "build_lifeboat",
        Route::SeizeLifeboat => "seize_lifeboat",
        Route::Doom => "doom",
        Route::HoldBack => "hold_back",
        Route::Outlast => "outlast",
    }
}

pub fn step_name(s: Step) -> &'static str {
    match s {
        Step::BuildUp => "build_up",
        Step::Expand => "expand",
        Step::Spike => "spike",
        Step::Secure => "secure",
        Step::Survive => "survive",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    /// A victim a stronger rival is beating is left to it, unless we outdo the rival.
    #[test]
    fn a_rivals_victim_is_left_to_it() {
        let mut g = crate::testkit::one_landmass_game_of(3, 3);
        let (p, victim, rival) = (PlayerId(0), PlayerId(1), PlayerId(2));
        for (q, x) in [(p, 3), (victim, 9), (rival, 16)] {
            g.player_init_city(q, x, 5, true, true);
        }
        crate::testkit::remove_guards(&mut g);
        let (vt, rt) = (g.players[victim].team, g.players[rival].team);
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        for _ in 0..6 {
            g.player_init_unit(rival, axe, 16, 5, None, None);
        }
        let ours = g.team_get_power(g.players[p].team, true) as i64;
        assert_eq!(beaten_by(&g, p, vt, ours), None, "no war yet");
        g.team_declare_war(rt, vt, false, None);
        assert_eq!(beaten_by(&g, p, vt, ours), Some(rt));
        assert!(!may_expand_by_war(&g, p, vt));
        assert_eq!(beaten_by(&g, p, vt, g.team_get_power(rt, true) as i64 * 2), None, "we would take it first");
    }

    /// A spike's edge is measured as the gate that began its war measures it: the victim's other
    /// enemies count, and its pact partners only when they joined.
    #[test]
    fn a_spikes_edge_counts_the_victims_other_enemies() {
        let mut g = crate::testkit::one_landmass_game_of(3, 3);
        let (p, victim, third) = (PlayerId(0), PlayerId(1), PlayerId(2));
        for (q, x) in [(p, 3), (victim, 9), (third, 16)] {
            g.player_init_city(q, x, 5, true, true);
        }
        crate::testkit::remove_guards(&mut g);
        let (pt, vt, tt) = (g.players[p].team, g.players[victim].team, g.players[third].team);
        g.team_declare_war(pt, vt, false, None);
        for (q, power) in [(p, 500), (victim, 1000), (third, 1600)] {
            g.players[q].power = power;
        }
        assert!(edge_gone(&g, p, vt), "half its power, alone");
        g.teams[vt].defensive_pact[tt] = true;
        g.teams[tt].defensive_pact[vt] = true;
        g.players[p].power = 1000;
        assert!(!edge_gone(&g, p, vt), "a partner that stayed out does not count");
        g.teams[pt].at_war[tt] = true;
        g.teams[tt].at_war[pt] = true;
        assert!(edge_gone(&g, p, vt), "one that joined does");
        for (a, b) in [(pt, tt), (tt, pt)] {
            g.teams[a].at_war[b] = false;
        }
        for (a, b) in [(vt, tt), (tt, vt)] {
            g.teams[a].defensive_pact[b] = false;
            g.teams[a].at_war[b] = true;
        }
        g.players[p].power = 500;
        assert!(!edge_gone(&g, p, vt), "its army is busy with the third");
    }

    /// Only a player with a city has a plan.
    fn settle(g: &mut Game, p: PlayerId) {
        g.player_init_city(p, 5, 5, true, true);
        assert!(plans(g, p));
    }

    /// The Ashen Veil is the way to Doom, and shunned by whoever holds the counter down.
    #[test]
    fn the_veil_follows_the_route() {
        let mut g = one_landmass_game(3);
        let (p, veil) = (PlayerId(0), g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
        settle(&mut g, p);
        g.players[p].grand_plan.route = Route::Doom;
        assert!(faith_bias(&g, p, veil) > 0);
        g.players[p].grand_plan.route = Route::Outlast;
        assert!(faith_bias(&g, p, veil) < 0);
    }

    /// The Infernal Pact is rushed for Hyborem's Contract, so not once somebody has completed it.
    #[test]
    fn the_infernal_pact_is_a_goal_only_while_the_contract_is_untaken() {
        let mut g = crate::testkit::one_landmass_game_with(3, &["CIVILIZATION_CALABIM", "CIVILIZATION_BANNOR"]);
        let (p, d) = (PlayerId(0), g.d);
        settle(&mut g, p);
        let team = g.players[p].team;
        let pact = d.t::<TechType>("TECH_INFERNAL_PACT");
        g.team_set_has_tech(team, d.t::<TechType>("TECH_CORRUPTION_OF_SPIRIT"), true, Some(p), false, false);
        g.players[p].state_religion_count = 1;
        g.players[p].last_state_religion = Some(d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL"));
        g.players[p].grand_plan.route = Route::Doom;
        let nearly = g.team_get_research_cost(team, pact) - 1;
        g.team_set_research_progress(team, pact, nearly, p);
        assert_eq!(faith_techs(&g, p), vec![pact]);
        g.infernals_new_player();
        assert_eq!(faith_techs(&g, p), vec![pact], "the Contract needs it whether or not the Infernals have come");
        let (contract, rival) = (g.contract_project().unwrap(), g.players[PlayerId(1)].team);
        g.team_change_project_count(rival, contract, 1);
        g.project_created_count[contract] = 1;
        assert!(faith_techs(&g, p).is_empty(), "the Contract is taken");
    }

    /// At the start the clock alone brings Armageddon before the turn limit; near the limit with
    /// a low counter it does not.
    #[test]
    fn the_turn_limit_is_in_reach_only_with_a_low_counter() {
        let mut g = one_landmass_game(3);
        assert!(counter_at_limit(&g) >= 100);
        g.elapsed_game_turns = g.max_turns() - 10;
        g.global_counter = g.global_counter_limit / 2;
        assert!(counter_at_limit(&g) < 100);
    }

    /// With the counter switched off nobody plans for Armageddon, the demonic side no more than the
    /// others: the turn limit decides, and two of the demonic side are no partners.
    #[test]
    fn without_a_counter_nobody_plans_for_armageddon() {
        let mut g = one_landmass_game(3);
        let (p, q) = (PlayerId(0), PlayerId(1));
        settle(&mut g, p);
        g.player_init_city(q, 14, 5, true, true);
        let contract = g.contract_project().expect("Hyborem's Contract");
        for o in [p, q] {
            let team = g.players[o].team;
            g.teams[team].project_count[contract] = 1;
            g.players[o].grand_plan.route = Route::Doom;
            assert!(!g.player_sides(o).mortal && g.player_sides(o).demonic);
        }
        assert_eq!(routes(&g, p), vec![(Route::Doom, 100)]);
        assert!(partners(&g, p, q));
        let veil = g.d.t::<ReligionType>("RELIGION_THE_ASHEN_VEIL");

        g.setup.options[GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER] = true;
        assert_eq!(counter_at_limit(&g), g.get_global_counter());
        assert!(!partners(&g, p, q));
        for mortal in [false, true] {
            if mortal {
                for o in [p, q] {
                    let team = g.players[o].team;
                    g.teams[team].project_count[contract] = 0;
                }
            }
            let open = routes(&g, p);
            assert!(open.iter().any(|r| r.0 == Route::Domination), "{open:?}");
            assert!(open.iter().all(|r| !matches!(r.0, Route::Doom | Route::SeizeLifeboat | Route::BuildLifeboat)), "{open:?}");
        }
        // A plan for Doom from before is given up at once.
        let mut plan = g.players[p].grand_plan.clone();
        plan.route_since = g.game_turn();
        choose_route(&g, p, &mut plan);
        assert_ne!(plan.route, Route::Doom);
        g.players[p].grand_plan.route = Route::Outlast;
        assert_eq!(faith_bias(&g, p, veil), 0, "no counter to hold down");
    }

    /// A spike looks for a victim it has a way to, not only a near one.
    #[test]
    fn a_neighbour_behind_closed_land_is_no_victim() {
        for open in [false, true] {
            let (g, us, enemy, _) = crate::testkit::neighbour_behind_a_strip(open);
            let mut bar = crate::diplomacy::war_bar(&g, us);
            bar.spare_friends = false;
            assert_eq!(victim(&g, us, &bar, enemy).is_some(), open, "open borders: {open}");
        }
    }

    /// A spike's war is not given up for peace, and is once the spike is over; a human has no plan.
    #[test]
    fn a_spike_holds_its_war() {
        let mut g = one_landmass_game(3);
        let (p, target) = (PlayerId(0), g.players[PlayerId(1)].team);
        g.players[p].grand_plan = GrandPlan { step: Step::Spike, target: Some(target), at_war: true, goal: 2, ..Default::default() };
        assert_eq!(wants_peace(&g, p, target), Some(false));
        g.players[p].grand_plan.step = Step::BuildUp;
        assert_eq!(wants_peace(&g, p, target), Some(true));
        assert!(may_expand_by_war(&g, p, target));
        g.players[p].grand_plan.step = Step::Secure;
        assert!(!may_expand_by_war(&g, p, target));
        g.players[p].human = true;
        let ai = Ai::default();
        review(&ai, &mut g, p);
        assert_eq!(g.players[p].grand_plan, GrandPlan::default());
    }

    /// Two civilizations that have met, a city each, and the orders for a war between them.
    fn two_met() -> (Game, PlayerId, TeamId, Orders) {
        let mut g = one_landmass_game(3);
        let (p, other) = (PlayerId(0), PlayerId(1));
        settle(&mut g, p);
        g.player_init_city(other, 12, 5, true, true);
        let (team, target) = (g.players[p].team, g.players[other].team);
        g.team_meet(team, target, false);
        assert!(g.team_can_declare_war(team, target));
        let unit = Some(g.d.t::<UnitType>("UNIT_WARRIOR"));
        (g, p, target, Orders { step: Some(Step::Spike), target: Some(target), unit, goal: Some(1), turns: Some(30), ..Default::default() })
    }

    /// The review keeps an ordered step, whatever it would choose itself.
    #[test]
    fn an_ordered_step_stays() {
        let ai = Ai::default();
        for step in [Step::BuildUp, Step::Expand, Step::Secure] {
            let (mut g, p, target, _) = two_met();
            let plan = order(&g, p, &Orders { step: Some(step), ..Default::default() }).unwrap();
            give(&mut g, p, plan);
            for turn in 60..70 {
                g.setup.game_turn = turn;
                review(&ai, &mut g, p);
                assert_eq!(g.players[p].grand_plan.step, step);
            }
            assert!(!may_expand_by_war(&g, p, target));
            // Taken back, the AI chooses again.
            let plan = order(&g, p, &Orders::default()).unwrap();
            give(&mut g, p, plan);
            assert_eq!(g.players[p].grand_plan.order, PlanOrder::default());
            assert!(!ordered_peace(&g, p));
        }
    }

    /// An ordered war goes on though our edge is gone, and ends with its cities or its time, saying why.
    #[test]
    fn an_ordered_war_ends_with_a_reason() {
        let ai = Ai::default();
        let (mut g, p, target, o) = two_met();
        let team = g.players[p].team;
        let plan = order(&g, p, &o).unwrap();
        give(&mut g, p, plan);
        review(&ai, &mut g, p);
        assert!(ordered_war(&g, p, target));
        g.team_declare_war(team, target, false, None);
        g.players[p].power = 100;
        g.players[PlayerId(1)].power = 140; // stronger, and not beating us
        review(&ai, &mut g, p);
        review(&ai, &mut g, p);
        assert!(g.players[p].grand_plan.at_war && ordered_war(&g, p, target), "{:?}", g.players[p].grand_plan);
        assert_eq!(wants_peace(&g, p, target), Some(false));
        g.setup.game_turn = g.players[p].grand_plan.until;
        review(&ai, &mut g, p);
        let plan = &g.players[p].grand_plan;
        assert_eq!(plan.order.step, None);
        assert_eq!(plan.order_ended.as_ref().map(|e| e.1.as_str()), Some("war_time_up"));
    }

    /// At war the capital keeps soldiers beside its guards, ordered or not; so does a captured capital
    /// held towards a capitulation.
    #[test]
    fn a_city_that_decides_a_war_keeps_soldiers() {
        let (mut g, p, enemy, _) = two_met();
        let c = g.players[p].cities[0];
        assert!(g.city_is_capital(c));
        assert_eq!(least_garrison(&g, c), 0, "at peace");
        g.team_declare_war(g.players[p].team, enemy, false, None);
        assert_eq!((least_garrison(&g, c), ordered_garrison(&g, c)), (CAPITAL_SOLDIERS, 0));
        assert!(garrison_short(&g, c));
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        for _ in 0..CAPITAL_SOLDIERS {
            let u = g.player_init_unit(p, warrior, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            assert!(garrison_keeps(&g, u));
        }
        assert!(!garrison_short(&g, c));
        g.players[p].human = true;
        assert_eq!(least_garrison(&g, c), 0);
    }

    /// An ordered garrison is kept under any step, asked for in production, not lent or disbanded,
    /// and forgotten with its city; an army passing through is none of it.
    #[test]
    fn an_ordered_garrison_is_kept() {
        let ai = Ai::default();
        let (mut g, p, _, war) = two_met();
        let c = g.players[p].cities[0];
        let guards = crate::production::counted_guards(&g, c);
        assert!(guards > 0);
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        for role in [UnitAIType::UNITAI_ATTACK, UnitAIType::UNITAI_ATTACK] {
            g.player_init_unit(p, warrior, 5, 5, Some(role), None);
        }
        let quota = |g: &Game| crate::units::garrison_quota(g, &crate::view::View::new(g, p), c);
        assert!(!garrison_short(&g, c));
        let plan = order(&g, p, &Orders { garrison: vec![(c, 6)], ..war }).unwrap();
        give(&mut g, p, plan);
        review(&ai, &mut g, p);
        assert_eq!((ordered_garrison(&g, c), garrison_soldiers(&g, c), quota(&g)), (6, 0, 6 + guards));
        assert!(garrison_short(&g, c));
        for n in 1..=7 {
            let u = g.player_init_unit(p, warrior, 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            assert_eq!(garrison_short(&g, c), n < 6);
            assert_eq!(garrison_keeps(&g, u), n <= 6, "{n}");
        }
        assert_eq!(soldiers_kept(&g, c), 6);
        g.players[p].human = true;
        assert_eq!(ordered_garrison(&g, c), 0);
        g.players[p].human = false;
        // Refused: another's city, none, too many.
        let theirs = g.players[PlayerId(1)].cities[0];
        for bad in [(theirs, 2), (c, 0), (c, ORDER_GARRISON_MAX + 1)] {
            assert!(order(&g, p, &Orders { garrison: vec![bad], ..Default::default() }).is_err(), "{bad:?}");
        }
        g.players[p].grand_plan.order.garrison.push((theirs, 3));
        review(&ai, &mut g, p);
        assert_eq!(g.players[p].grand_plan.order.garrison, vec![(c, 6)]);
    }

    /// The same order given again does not begin its time again; one on another target does.
    #[test]
    fn an_order_repeated_keeps_its_time() {
        let (mut g, p, _, o) = two_met();
        g.setup.game_turn = 60;
        let plan = order(&g, p, &o).unwrap();
        assert_eq!(plan.until, 90);
        give(&mut g, p, plan);
        g.setup.game_turn = 70;
        assert_eq!(order(&g, p, &o).unwrap().until, 90);
        assert_eq!(order(&g, p, &Orders { turns: Some(50), ..o.clone() }).unwrap().until, 110);
        g.players[p].grand_plan.order.step = None;
        assert_eq!(order(&g, p, &o).unwrap().until, 100);
    }

    /// Orders that cannot be carried out are refused.
    #[test]
    fn impossible_orders_are_refused() {
        let (g, p, _, o) = two_met();
        let bad = [
            Orders { target: None, ..o.clone() },
            Orders { target: Some(g.players[p].team), ..o.clone() },
            Orders { goal: Some(0), ..o.clone() },
            Orders { turns: Some(ORDER_TURNS_MAX + 1), ..o.clone() },
            Orders { unit: Some(g.d.t::<UnitType>("UNIT_SETTLER")), ..o.clone() },
            Orders { step: Some(Step::BuildUp), ..o.clone() },
            Orders { step: Some(Step::Survive), ..Default::default() },
        ];
        for b in bad {
            assert!(order(&g, p, &b).is_err(), "{b:?}");
        }
        assert!(order(&g, p, &o).is_ok());
    }

    /// No peace is made in an ordered war, before it is declared (a raid war) or after.
    #[test]
    fn an_ordered_war_makes_no_peace() {
        let (mut g, p, target, o) = two_met();
        let team = g.players[p].team;
        assert!(!crate::diplomacy::holds_ordered_war(&g, p, team, target));
        let plan = order(&g, p, &o).unwrap();
        give(&mut g, p, plan);
        assert!(!g.players[p].grand_plan.at_war);
        assert!(crate::diplomacy::holds_ordered_war(&g, p, team, target));
        // Nor the bare peace another war of conquest ends with after 80 turns.
        let enemy = PlayerId(1);
        let mut war = crate::testkit::copy_of(&g);
        war.team_declare_war(team, target, true, None);
        war.players[p].power = 1000;
        for (a, b) in [(team, target), (target, team)] {
            war.teams[a].ai_at_war_counter[b] = 80;
        }
        assert!(crate::diplomacy::press_conquest(&war, team, target));
        let treaty = [ffh_core::structs::TradeData { item_type: TradeableItem::TRADE_PEACE_TREATY, data: 0, offering: false, hidden: false }];
        assert!(!crate::diplomacy::consider_offer(&war, p, enemy, &treaty, &treaty));
        war.players[p].grand_plan.order = PlanOrder::default();
        assert!(crate::diplomacy::consider_offer(&war, p, enemy, &treaty, &treaty), "without the order");
        let plan = order(&g, p, &Orders { step: Some(Step::BuildUp), ..Default::default() }).unwrap();
        give(&mut g, p, plan);
        assert!(!crate::diplomacy::holds_ordered_war(&g, p, team, target));
    }

    /// A vassal is ordered nothing, and may be told so: no orders are never refused.
    #[test]
    fn no_orders_are_never_refused() {
        let (mut g, p, target, o) = two_met();
        assert!(order(&g, p, &Orders::default()).is_ok());
        let team = g.players[p].team;
        g.team_set_vassal(team, target, true, true);
        assert!(g.team_is_a_vassal(team));
        assert!(order(&g, p, &o).is_err());
        assert!(order(&g, p, &Orders::default()).is_ok());
    }
}
