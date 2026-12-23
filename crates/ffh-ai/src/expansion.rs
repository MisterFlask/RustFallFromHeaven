//! Expansion: when a city builds settlers (`settler_choice`, called by `production::decide`),
//! the settlers in production whose site is gone (`drop_settlers_without_a_site`, once per turn),
//! the escort that leaves with each settler (`prepare_escorts`, once per turn), and where
//! settlers go (`settler`, the settler role of `units::play`). See docs/AI.md "Settlers and
//! escorts".
//!
//! A settler leaves a city with an escort that covers the danger on its way and at the site,
//! and the escort becomes the new city's first garrison: a city founded without a defender
//! builds one at one or two hammers a turn while the barbarians walk in.
//!
//! A faster "expert opening" (settlers under a threat the garrison holds, one in flight per
//! city, fewer capital defenders, no buildings while growing toward a settler) was measured and
//! reverted: docs/AI_LOG.md, "Expansion: the expert opening".

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::production::{best_unit, count_ai, garrison, Choice, Role};
use crate::sites;
use crate::units::{alive, can_start, hold, move_to, push, skip};
use crate::view::{attack_power, defense_power, View};
use crate::Ai;

// ----------------------------------------------------------------------------
// Production
// ----------------------------------------------------------------------------

#[derive(PartialEq, Eq)]
pub enum SettlerPlan {
    No,
    /// Build one now.
    Now(Choice),
    /// Once the city has grown.
    Soon,
}

/// The city facts the settler decision reads (the same values `production::decide` uses).
struct CityFacts {
    n_cities: i32,
    pop: i32,
    food_surplus: i32,
    production: i32,
    happy_room: i32,
    at_war: bool,
    broke: bool,
}

fn facts(g: &Game, c: CityId) -> CityFacts {
    let city = &g.cities[c];
    let p = city.owner;
    let pl = &g.players[p];
    let team = pl.team;
    let barb = g.barbarian_team();
    let civ_war = g.teams.keys().any(|t| t != team && t != barb && g.teams[t].alive_count > 0 && g.at_war(team, t));
    CityFacts {
        n_cities: pl.cities.len() as i32,
        pop: city.population,
        food_surplus: g.city_yield_rate(c, YieldType::YIELD_FOOD) - g.city_food_consumption(c, false, 0),
        production: g.city_yield_rate(c, YieldType::YIELD_PRODUCTION),
        happy_room: g.city_happy_level(c) - g.city_unhappy_level(c, 0),
        at_war: civ_war || crate::diplomacy::preparing_target(g, team).is_some(),
        broke: crate::production::financial_trouble(g, p),
    }
}

/// Settlers: while sites remain in this city's area, a bounded number at a time, from cities
/// big enough to pay for them (food goes into settler production, so growth stops).
/// `threat`/`defense`: the threat around city `c` (of player `p`) and its garrison's
/// defense. Any threat stops settlers: letting them go under a held threat founded
/// more cities but lost more to the barbarians (measured twice, see docs/AI.md).
pub fn settler_choice(ai: &Ai, g: &Game, c: CityId, p: PlayerId, threat: i32, defense: i32) -> SettlerPlan {
    use SettlerPlan::No;
    // Any visible threat stops settler production, even one the garrison holds: training them
    // under a threat held twice over founded 10% more cities by turn 100 and cost 7% of the techs
    // by turn 300 (docs/AI_LOG.md, "Settlers under a threat the garrison holds").
    let _ = defense;
    let ctx = facts(g, c);
    let pl = &g.players[p];
    if threat > 0 || g.city_is_occupation(c) {
        return No;
    }
    let settlers = count_ai(g, p, UnitAIType::UNITAI_SETTLE);
    let max_cities = if pl.max_cities > 0 { pl.max_cities } else { i32::MAX };
    if ctx.n_cities + settlers >= max_cities {
        return No;
    }
    let area = g.map.plots[g.city_plot(c)].area;
    let sites = sites::sites(ai, g, p);
    let area_sites = sites.iter().filter(|(q, _)| g.map.plots[*q].area == area).count() as i32;
    let pop = ctx.pop;
    if area_sites == 0 {
        // Overseas: one settler at a time, from a coastal city that has (or can build) a ship.
        let overseas = sites::overseas_sites(ai, g, p);
        if overseas.is_empty() || settlers > 0 || !crate::naval::is_coastal_city(g, c) || pop < 3 && !pl.ignore_food {
            return No;
        }
        if crate::naval::num_transports(g, p) == 0 && best_unit(g, c, Role::Transport).is_none() {
            return No;
        }
        if ctx.broke && crate::economy::spend_pct(g, p) < 20 {
            return No;
        }
        return match best_unit(g, c, Role::Settler) {
            Some(u) => SettlerPlan::Now(Choice::Train(u, UnitAIType::UNITAI_SETTLE)),
            None => No,
        };
    }
    let mut max_settlers = (((ctx.n_cities + 1) / 2).max(1) + crate::ext::extra_settlers(g, p)).min(area_sites); // trait-play
    // C++ AI_chooseProduction: no settlers while in financial trouble.
    if ctx.broke && crate::economy::spend_pct(g, p) < 20 {
        return No;
    }
    if ctx.at_war {
        max_settlers = (max_settlers + 1) / 2;
    }
    // Size: grow first while growth is cheap and happy (a settler eats the food surplus as
    // production, so a size-2 city takes 30+ turns for one, a size-4 city half that); a city at
    // its happy cap gains nothing from growing, so it builds settlers at once, and so does the city
    // of a player that ignores food, which never grows by it.
    let min_pop = if pl.ignore_food || ctx.happy_room <= 0 { 1 } else if ctx.food_surplus >= 3 { 4 } else { 3 };
    // An Expand probe: more settlers at a time, from smaller cities (probes.rs).
    let (max_settlers, min_pop) = crate::ext::settler_limits(g, p, (max_settlers, min_pop), area_sites);
    if settlers >= max_settlers {
        return No;
    }
    if pop < min_pop {
        return if settlers == 0 && ctx.n_cities <= 3 { SettlerPlan::Soon } else { No };
    }
    // A city with almost no output would take forever; let better cities build them.
    if ctx.n_cities > 1 && ctx.food_surplus.max(0) + ctx.production < 4 {
        return No;
    }
    let Some(u) = best_unit(g, c, Role::Settler) else { return No };
    // A slow city leaves settlers to a much faster one on the same landmass (it would hold the
    // settler slot for ages while the fast city waits).
    let turns = g.city_production_turns_left_unit(c, u, 0);
    let fastest = pl
        .cities
        .iter()
        .filter(|&&o| o != c && g.map.plots[g.city_plot(o)].area == area && !g.city_is_occupation(o))
        .map(|&o| g.city_production_turns_left_unit(o, u, 0))
        .min()
        .unwrap_or(i32::MAX);
    if turns > 15 && turns > fastest.saturating_mul(2).saturating_add(4) {
        return No;
    }
    SettlerPlan::Now(Choice::Train(u, UnitAIType::UNITAI_SETTLE))
}

/// Turns left at which a settler in production is finished whatever becomes of its site, and at
/// which its escort is ordered ([`prepare_escorts`]).
const NEARLY_DONE: i32 = 3;

/// The place in city `c`'s queue of an order for a settler, and the unit it trains.
fn settler_order(g: &Game, c: CityId) -> Option<(usize, UnitType)> {
    let settle = UnitAIType::UNITAI_SETTLE.i();
    let i = g.cities[c].order_queue.iter().position(|o| o.order_type == OrderType::ORDER_TRAIN && o.data2 == settle && o.muster.is_none())?;
    Some((i, UnitType::from_usize(g.cities[c].order_queue[i].data1 as usize)))
}

/// Once per turn (from `play_turn`): [`settler_choice`] asks for a free site when it orders a
/// settler, which takes a city 20 turns or more and stops its growth. While we have more settlers,
/// alive and in production, than sites, the orders with the most turns left go, and their cities
/// choose again (what was put into the settler stays with it). The sites are counted at the value
/// that costs and war plans raise for a while (`sites::lasting_sites`): a passing plan stops no
/// settler under way.
pub fn drop_settlers_without_a_site(ai: &Ai, g: &mut Game, p: PlayerId) {
    let settlers = count_ai(g, p, UnitAIType::UNITAI_SETTLE);
    let sites_now = sites::num_sites(ai, g, p);
    if g.players[p].cities.is_empty() || settlers <= sites_now {
        return;
    }
    let mut ordered: Vec<(i32, CityId)> = Vec::new();
    for &c in &g.players[p].cities {
        if crate::ext::city_locked(g, c) {
            continue;
        }
        let Some((i, u)) = settler_order(g, c) else { continue };
        let turns = g.city_production_turns_left_unit(c, u, i as i32);
        if turns > NEARLY_DONE {
            ordered.push((turns, c));
        }
    }
    if ordered.is_empty() {
        return;
    }
    let over = settlers - sites_now.max(sites::lasting_sites(g, p).len() as i32);
    ordered.sort_by(|a, b| b.cmp(a));
    let w = crate::production_alloc::Writer::Expansion;
    for (turns, c) in ordered.into_iter().take(over.max(0) as usize) {
        let Some((i, _)) = settler_order(g, c) else { continue };
        crate::trace!(g, p, "{}: no site left for its settler ({} turns to go)", g.cities[c].name, turns);
        g.tel_decision(p, "settler", "drop_order", "no_site", turns as i64, String::new);
        if g.cities[c].order_queue[i].empire {
            // (Its governor chooses, and may get another empire order this turn, `governor::turn`.)
            let _ = crate::production_alloc::remove_empire(g, w, p, c, i);
        } else {
            crate::production::clear_own_orders(g, c, w);
            crate::production::choose_by(ai, g, c, w);
        }
    }
}

// ----------------------------------------------------------------------------
// Escorts
// ----------------------------------------------------------------------------

/// Turns a settler without an escort waits in a city (and an escorted one waits for one that
/// covers the risk) before it settles for less: unescorted only where nothing can reach it,
/// escorted where the escort covers half the risk.
const ESCORT_PATIENCE: i32 = 10;

/// Once per turn (from `play_turn`), while a site is left (here or overseas: with none the settler
/// goes nowhere, and [`settler`] takes no escort): a city about to finish a settler (3 turns or
/// less), or holding one that waits, with no fighter to spare trains the cheapest adequate one:
/// right after the settler in production, at the head of the queue when a settler waits. A settler
/// that has one escort gets a second when it waits because the first does not cover the risk
/// ([`settler`] marks its group so); one with two waits for no third.
pub fn prepare_escorts(ai: &Ai, g: &mut Game, p: PlayerId) {
    if sites::sites(ai, g, p).is_empty() {
        return;
    }
    for c in g.players[p].cities.clone() {
        if !g.cities.contains(c) || g.cities[c].order_queue.is_empty() {
            continue;
        }
        let plot = g.city_plot(c);
        let building_settler = g.city_production_unit(c).is_some_and(|u| g.d.units[u].found) && g.city_production_turns_left(c) <= NEARLY_DONE;
        let waiting = g.map.plots[plot].units.iter().any(|&u| {
            let unit = &g.units[u];
            if unit.owner != p || !g.d.units[unit.unit_type].found || g.unit_is_cargo(u) || g.game_turn() <= unit.game_turn_created {
                return false;
            }
            let Some(grp) = unit.group else { return true };
            let fighters = g.groups[grp].units.iter().filter(|&&o| fights(g, o)).count();
            let too_weak = g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_FOUND) && g.group_ai_get_mission_ai_plot(grp) == Some(plot);
            fighters == 0 || fighters == 1 && too_weak
        });
        if !building_settler && !waiting {
            continue;
        }
        if escort_on_plot(g, p, plot).is_some() {
            continue;
        }
        let queued = g.cities[c].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && g.d.units[UnitType::from_usize(o.data1 as usize)].attack_rating() > 0);
        if queued {
            continue;
        }
        let Some(u) = escort_unit(g, c) else { continue };
        // (Nothing goes in front of a world ritual under way.)
        let append = building_settler || crate::ext::city_locked(g, c);
        crate::trace!(g, p, "{}: escort {} for the settler", g.cities[c].name, g.d.units[u].base.type_);
        crate::production_alloc::push(g, crate::production_alloc::Writer::Expansion, c, OrderType::ORDER_TRAIN, u.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, append, false);
    }
}

/// The cheapest unit this city can train that defends at least 70% as well as its best one (by the
/// ratings: in the field no Archer shoots from behind a city's guards, and a Warrior will do).
fn escort_unit(g: &Game, c: CityId) -> Option<UnitType> {
    let d = g.d;
    let mut cands: Vec<(UnitType, i64, i32)> = Vec::new();
    for u in d.units.keys() {
        let info = &d.units[u];
        if info.domain_type != Some(DomainType::DOMAIN_LAND) || info.attack_rating() <= 0 || info.found {
            continue;
        }
        if matches!(info.default_unit_ai_type, Some(UnitAIType::UNITAI_HERO) | Some(UnitAIType::UNITAI_MAGE) | Some(UnitAIType::UNITAI_EXPLORE)) {
            continue;
        }
        if !g.city_offers_unit(c, u) || !g.city_can_train(c, u, false, false, false, false) {
            continue;
        }
        // Not a national unit past its limit: the escort is a cheap job, and the Skirmisher
        // (550 against the Warrior's 375) would leave it the only candidate at five times its cost.
        if crate::production::national_full(g, c, u) {
            continue;
        }
        cands.push((u, crate::production::city_defense_rating(info), g.city_production_turns_left_unit(c, u, 0)));
    }
    let best_def = cands.iter().map(|&(_, d, _)| d).max()?;
    cands.into_iter().filter(|&(_, d, _)| d * 10 >= best_def * 7).min_by_key(|&(u, d, t)| (t, std::cmp::Reverse(d), u)).map(|(u, _, _)| u)
}

/// Summed defense of the group's fighters (what protects the settler).
fn escort_power(g: &Game, grp: GroupId) -> i32 {
    g.groups[grp].units.iter().filter(|&&o| !g.d.units[g.units[o].unit_type].found).map(|&o| defense_power(g, o)).sum()
}

/// Is `u` a fighter that may escort a settler (its attack rating, not a settler)?
fn fights(g: &Game, u: UnitId) -> bool {
    let info = &g.d.units[g.units[u].unit_type];
    info.attack_rating() > 0 && !info.found
}

/// Does the group hold a unit that can fight?
fn escorted(g: &Game, grp: GroupId) -> bool {
    g.groups[grp].units.iter().any(|&o| attack_power(g, o) > 0 || defense_power(g, o) > 0 && !g.d.units[g.units[o].unit_type].found)
}

/// A fighter on `plot` that can leave with a settler: a field unit, or a garrison unit the
/// city can spare (two defenders stay in the capital, one elsewhere, and they still hold the
/// threat). Field units first; of the garrison, the weakest that will do. Never one in a settler's
/// group: it has its settler.
fn escort_on_plot(g: &Game, p: PlayerId, plot: PlotIdx) -> Option<UnitId> {
    let escorts = |grp: GroupId| g.groups[grp].units.iter().any(|&o| g.d.units[g.units[o].unit_type].found);
    let city = g.map.plots[plot].plot_city.filter(|&c| g.cities[c].owner == p);
    let (garrison_n, garrison_def, _) = if city.is_some() { garrison(g, p, plot) } else { (0, 0, 0) };
    let threat = if city.is_some() { crate::production::local_threat(g, p, plot, 3) } else { 0 };
    let keep = if city.is_some_and(|c| g.city_is_capital(c)) { 2 } else { 1 };
    let mut best: Option<(UnitId, i32)> = None;
    for &o in &g.map.plots[plot].units {
        let unit = &g.units[o];
        if unit.owner != p || unit.group.is_some_and(escorts) || g.unit_get_domain_type(o) != DomainType::DOMAIN_LAND {
            continue;
        }
        if !fights(g, o) || g.unit_moves_left(o) <= 0 || g.unit_is_cargo(o) {
            continue;
        }
        let def = defense_power(g, o);
        let is_garrison = matches!(unit.ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER) | Some(UnitAIType::UNITAI_CITY_SPECIAL));
        let ok = match unit.ai_type {
            Some(UnitAIType::UNITAI_ATTACK) | Some(UnitAIType::UNITAI_COUNTER) | Some(UnitAIType::UNITAI_RESERVE) | Some(UnitAIType::UNITAI_ATTACK_CITY) => true,
            _ => is_garrison && garrison_n > keep && (garrison_def - def) * 3 / 2 >= threat * 2,
        };
        if !ok {
            continue;
        }
        let score = if is_garrison { -def } else { 100_000 + def };
        if best.map_or(true, |(_, b)| score > b) {
            best = Some((o, score));
        }
    }
    best.map(|(o, _)| o)
}

/// Highest danger on the straight line from `from` (excluded) to `to` (included), our cities
/// excepted: what a settler walking there may meet.
fn path_danger(g: &Game, v: &View, from: PlotIdx, to: PlotIdx) -> i32 {
    let (x0, y0) = g.map.xy(from);
    let (x1, y1) = g.map.xy(to);
    let dx = g.dx_wrap(x1 - x0);
    let dy = g.dy_wrap(y1 - y0);
    let n = dx.abs().max(dy.abs());
    let mut worst = 0;
    for i in 1..=n {
        let Some(q) = g.plot_xy(x0, y0, dx * i / n, dy * i / n) else { continue };
        if g.map.plots[q].plot_city.is_some_and(|c| g.cities[c].owner == v.p) {
            continue;
        }
        worst = worst.max(v.danger_at(q));
    }
    worst
}

/// Move toward a city site, remembering it as the group's mission target (`MISSIONAI_FOUND`,
/// saved with the game, so a resumed game re-plans identically).
fn move_to_site(g: &mut Game, grp: GroupId, site: PlotIdx, flags: i32) {
    let (x, y) = g.map.xy(site);
    g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, x, y, flags, false, false, Some(MissionAIType::MISSIONAI_FOUND), Some(site), None);
}

// ----------------------------------------------------------------------------
// Settlers
// ----------------------------------------------------------------------------

/// Turns a settler of a player with cities walks to a site when none is within 10.
const FAR_SITE_TURNS: i32 = 30;

/// The unclaimed `candidates` (site, value) in `reach` of a settler at `here`: (site, score, risk).
/// The risk is the worst danger on the way, or twice the danger at the site (a new city has to hold
/// it).
fn score_sites(g: &Game, v: &View, candidates: &[(PlotIdx, i32)], reach: &[crate::reach::Reached], here: PlotIdx, first_city: bool, previous: Option<PlotIdx>) -> Vec<(PlotIdx, i64, i32)> {
    let mut scored: Vec<(PlotIdx, i64, i32)> = Vec::new();
    for &(site, value) in candidates {
        if v.is_claimed(site) {
            continue;
        }
        let Some(r) = reach.iter().find(|r| r.plot == site) else { continue };
        let risk = if first_city || site == here { 0 } else { path_danger(g, v, here, site).max(v.danger_at(site) * 2) };
        // Founding on the first turn matters more than a slightly better plot.
        let mut score = value as i64 * 10 / (r.turns as i64 + if first_city { 1 } else { 3 });
        // The site we were already walking to keeps its pull (re-planning every turn from a new
        // position otherwise flips between sites of similar value).
        if previous == Some(site) {
            score = score * 3 / 2;
        }
        scored.push((site, score, risk));
    }
    scored
}

/// One decision for a settler group: pick up an escort, choose the best site whose risk the
/// escort covers, and go (or found); wait in a city when no site is safe enough.
pub fn settler(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let p = v.p;
    let here = g.unit_plot(u);
    let first_city = g.players[p].cities.is_empty();
    let candidates = sites::sites(ai, g, p);
    // (A first city that can stand here waits for no site farther than 3 turns.)
    let mut reach = v.flood.run(g, u, if first_city && g.unit_can_found(u, here, false) { 3 } else { 10 }, false);
    let in_city = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
    let previous = if g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_FOUND) { g.group_ai_get_mission_ai_plot(grp) } else { None };
    let mut scored = score_sites(g, v, &candidates, &reach, here, first_city, previous);
    // None within 10 turns, but one on this landmass: farther out. The cities train a settler for any
    // site of their landmass (`settler_choice`), and one that looks no farther holds for good.
    if scored.is_empty() && !first_city && candidates.iter().any(|&(q, _)| !v.is_claimed(q) && g.map.plots[q].area == g.map.plots[here].area) {
        reach = v.flood.run(g, u, FAR_SITE_TURNS, false);
        scored = score_sites(g, v, &candidates, &reach, here, first_city, previous);
    }
    // An escort from this plot, and a second one when the best site needs more than the first.
    if !first_city {
        for _ in 0..2 {
            let power = escort_power(g, grp);
            let need = scored.iter().max_by_key(|&&(q, s, _)| (s, std::cmp::Reverse(q))).map_or(0, |&(_, _, r)| r);
            if (power > 0 && need <= power) || scored.is_empty() {
                break;
            }
            let Some(e) = escort_on_plot(g, p, here) else { break };
            crate::trace!(g, p, "settler {:?} takes escort {:?} (power {}, risk {})", u, e, power, need);
            g.unit_join_group(e, Some(grp), true);
        }
    }
    let power = escort_power(g, grp);
    let waited = g.game_turn() - g.units[u].game_turn_created;
    let tolerance = if power > 0 && waited > ESCORT_PATIENCE { power * 2 } else { power };
    // A new city needs a defender from its first turn: an unescorted settler leaves a city only
    // after waiting long.
    let must_wait = power == 0 && in_city && waited <= ESCORT_PATIENCE && !first_city;
    let mut best: Option<(PlotIdx, i64)> = None;
    for &(site, score, risk) in &scored {
        if risk > tolerance || must_wait && site != here {
            continue;
        }
        if best.map_or(true, |(_, s)| score > s) {
            best = Some((site, score));
        }
    }
    // The first city: found in place unless a clearly better site is a step away.
    if first_city && g.unit_can_found(u, here, false) {
        let (x, y) = g.map.xy(here);
        let here_value = g.player_ai_found_value(p, x, y, -1, false, &[]) as i64;
        let better = best.is_some_and(|(site, _)| {
            let r = reach.iter().find(|r| r.plot == site).map_or(9, |r| r.turns);
            let (sx, sy) = g.map.xy(site);
            r == 0 && (g.player_ai_found_value(p, sx, sy, -1, false, &[]) as i64) * 100 > here_value * 125
        });
        if !better {
            best = Some((here, 0));
        }
    }
    // No site we can walk to: across the water.
    if best.is_none() && !first_city && scored.is_empty() && crate::naval::settler_overseas(ai, g, v, grp, u) {
        return;
    }
    let Some((site, site_score)) = best.or_else(|| {
        // No scored site: the first settler founds where it stands if it can.
        if first_city && g.unit_can_found(u, here, false) { Some((here, 0)) } else { None }
    }) else {
        if !scored.is_empty() {
            // Sites, but none safe enough: wait in a city for an escort, or go back to one.
            if in_city {
                crate::trace!(g, p, "settler {:?} waits for an escort (power {})", u, power);
                g.tel_decision(p, "settler", "wait", "no_safe_site", power as i64, String::new);
                v.escort_requests.push(here);
                // (The turn skipped with this city as the group's target: the escort it has, if any,
                // is too weak, `prepare_escorts`.)
                g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_FOUND), Some(here), None);
                return;
            }
            if let Some(c) = crate::units::nearest_city(g, p, here) {
                crate::trace!(g, p, "settler {:?} falls back to {}", u, g.cities[c].name);
                g.tel_decision(p, "settler", "fall_back", "no_safe_site", power as i64, String::new);
                move_to(g, grp, g.city_plot(c), 0);
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    skip(g, grp);
                }
                return;
            }
        }
        // Nowhere to go: wait in a city.
        let why = if !scored.is_empty() {
            "no_safe_site"
        } else if candidates.is_empty() {
            "no_site"
        } else if candidates.iter().all(|&(q, _)| v.is_claimed(q)) {
            "claimed"
        } else {
            "out_of_reach"
        };
        g.tel_decision(p, "settler", "hold", why, 0, String::new);
        hold(g, grp);
        return;
    };
    v.claimed.push(site);
    if previous != Some(site) && g.telemetry.on() {
        let xy = |q: PlotIdx| {
            let (x, y) = g.map.xy(q);
            format!("{x},{y}")
        };
        let mut top = scored.clone();
        top.sort_by_key(|&(q, s, _)| (std::cmp::Reverse(s), q));
        let names: Vec<(String, i64)> = top.iter().take(4).map(|&(q, s, _)| (xy(q), s)).collect();
        let why = if site == here { "here" } else if first_city { "first_city" } else { "walk" };
        g.tel_decision(p, "settle_target", &xy(site), why, site_score, || ffh_core::telemetry::tel_alts(names.iter().map(|(n, s)| (n.as_str(), *s))));
    }
    crate::trace!(g, p, "settler {:?} at {:?} -> site {:?} (danger here {}, site {}, escort {})", u, g.map.xy(here), g.map.xy(site), v.danger_at(here), v.danger_at(site), power);
    if site == here {
        if can_start(g, grp, MissionType::MISSION_FOUND, -1, -1) {
            push(g, grp, MissionType::MISSION_FOUND, -1, -1, 0, false);
        } else {
            skip(g, grp);
        }
        return;
    }
    move_to_site(g, grp, site, MOVE_SAFE_TERRITORY);
    if alive(g, grp) && g.group_ready_to_move(grp, false) && g.unit_moves_left(u) > 0 && (escorted(g, grp) || v.danger_at(site) == 0) {
        // No safe path (it crosses a neighbour's or unrevealed land): the direct way.
        move_to_site(g, grp, site, 0);
    }
    if first_city && alive(g, grp) && g.unit_plot(u) == here && g.unit_can_found(u, here, false) && can_start(g, grp, MissionType::MISSION_FOUND, -1, -1) {
        // The better site is out of reach after all (the rules give an unescorted settler no
        // path through danger): the capital goes where the settler stands, not nowhere.
        crate::trace!(g, p, "settler {:?} cannot reach {:?}: founds in place", u, g.map.xy(site));
        push(g, grp, MissionType::MISSION_FOUND, -1, -1, 0, false);
    } else if alive(g, grp) && g.group_ready_to_move(grp, false) {
        // Path failed (or no moves left): try again next turn.
        skip(g, grp);
    } else if alive(g, grp) && g.unit_plot(u) == site && can_start(g, grp, MissionType::MISSION_FOUND, -1, -1) {
        push(g, grp, MissionType::MISSION_FOUND, -1, -1, 0, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small city grows before it trains a settler; one whose owner ignores food never grows by
    /// it, so it trains the settler now.
    #[test]
    fn a_city_that_ignores_food_does_not_wait_to_grow() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        // Plains: hammers, which make a site for a player that ignores food.
        let land: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).collect();
        for q in land {
            g.plot_set_terrain_type(q, g.d.t("TERRAIN_PLAINS"), false);
        }
        g.players[p].ignore_food = true;
        let c = g.player_init_city(p, 6, 5, true, true);
        g.city_set_population(c, 2);
        g.city_change_extra_happiness(c, 5);
        assert!(g.city_happy_level(c) > g.city_unhappy_level(c, 0), "room to grow");
        assert!(!sites::sites(&Ai::new(), &g, p).is_empty(), "a site to settle");
        assert!(matches!(settler_choice(&Ai::new(), &g, c, p, 0, 0), SettlerPlan::Now(Choice::Train(_, UnitAIType::UNITAI_SETTLE))));
    }

    /// Player 0 (the Bannor) on one landmass of plains, a settler of its own at (x, y).
    fn settler_game(x: i32, y: i32, city: Option<(i32, i32)>) -> (Game, UnitId, Option<CityId>) {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(43, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        crate::testkit::plains_are_sites(&mut g, p);
        let c = city.map(|(x, y)| g.player_init_city(p, x, y, true, true));
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), x, y, Some(UnitAIType::UNITAI_SETTLE), None);
        (g, u, c)
    }

    /// A civilization without a city whose settler stands where no city may, with no site near,
    /// looks farther and goes there.
    #[test]
    fn a_settler_without_a_city_walks_to_a_far_site() {
        let p = PlayerId(0);
        let (mut g, u, _) = settler_game(2, 5, None);
        crate::testkit::cities_only_where(&mut g, |x, _| x >= 11);
        g.players[p].turn_active = true;
        let ai = Ai::new();
        let found = sites::sites(&ai, &g, p);
        assert!(!found.is_empty(), "the sites 9 plots away");
        assert!(found.iter().all(|&(q, _)| g.map.xy(q).0 >= 11));
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, p);
        settler(&ai, &mut g, &mut v, grp, u);
        assert!(g.units[u].x > 2, "on its way, at {}", g.units[u].x);
    }

    /// A settler waiting in a city gets an escort trained while there is a site to go to, and none
    /// when there is not.
    #[test]
    fn no_escort_for_a_settler_without_a_site() {
        let p = PlayerId(0);
        let (mut g, u, c) = settler_game(6, 5, Some((6, 5)));
        let c = c.unwrap();
        crate::testkit::remove_guards(&mut g);
        g.units[u].game_turn_created = g.game_turn() - 1;
        g.city_clear_order_queue(c);
        let worker = g.d.t::<UnitType>("UNIT_WORKER");
        g.city_push_order(c, OrderType::ORDER_TRAIN, worker.i(), UnitAIType::UNITAI_WORKER.i(), false, false, true, true);
        let first = |g: &Game| g.city_production_unit(c);
        assert_eq!(first(&g), Some(worker));

        crate::testkit::cities_only_where(&mut g, |_, _| false);
        prepare_escorts(&Ai::new(), &mut g, p);
        assert_eq!(first(&g), Some(worker), "no site: the build goes on");
        assert_eq!(g.cities[c].order_queue.len(), 1);

        crate::testkit::cities_only_where(&mut g, |_, _| true);
        prepare_escorts(&Ai::new(), &mut g, p);
        assert!(first(&g).is_some_and(|t| g.d.units[t].attack_rating() > 0), "a site: the escort first");
    }

    /// A settler in a city whose escort does not cover the risk at any site waits there, and the
    /// city trains it a second one; with two it trains no third.
    #[test]
    fn a_settler_with_too_weak_an_escort_gets_a_second() {
        let p = PlayerId(0);
        for escorts in [1, 2] {
            let (mut g, u, c) = settler_game(6, 5, Some((6, 5)));
            let c = c.unwrap();
            crate::testkit::remove_guards(&mut g);
            let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
            let grp = g.units[u].group.unwrap();
            for _ in 0..escorts {
                let e = g.player_init_unit(p, warrior, 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
                g.unit_join_group(e, Some(grp), true);
                assert_eq!(g.units[e].group, Some(grp));
            }
            g.units[u].game_turn_created = g.game_turn() - 1;
            g.city_clear_order_queue(c);
            let worker = g.d.t::<UnitType>("UNIT_WORKER");
            g.city_push_order(c, OrderType::ORDER_TRAIN, worker.i(), UnitAIType::UNITAI_WORKER.i(), false, false, true, true);
            g.players[p].turn_active = true;
            let ai = Ai::new();
            let mut v = View::new(&g, p);
            v.danger.fill(1_000_000);
            settler(&ai, &mut g, &mut v, grp, u);
            assert_eq!((g.units[u].x, g.units[u].y), (6, 5), "it waits");
            prepare_escorts(&ai, &mut g, p);
            let fighter_first = g.city_production_unit(c).is_some_and(|t| g.d.units[t].attack_rating() > 0);
            assert_eq!(fighter_first, escorts == 1, "with {escorts}");
        }
    }

    /// A settler in production is taken off when the last site is gone, and goes on while one is left.
    #[test]
    fn a_settler_in_production_without_a_site_is_dropped() {
        let p = PlayerId(0);
        for sites_left in [false, true] {
            let (mut g, u, c) = settler_game(6, 5, Some((6, 5)));
            let c = c.unwrap();
            g.unit_kill(u, false, None);
            g.city_clear_order_queue(c);
            let settler = g.d.t::<UnitType>("UNIT_SETTLER");
            g.city_push_order(c, OrderType::ORDER_TRAIN, settler.i(), UnitAIType::UNITAI_SETTLE.i(), false, false, true, true);
            assert!(g.city_production_turns_left(c) > NEARLY_DONE);
            assert_eq!(count_ai(&g, p, UnitAIType::UNITAI_SETTLE), 1);
            crate::testkit::cities_only_where(&mut g, |_, _| sites_left);
            drop_settlers_without_a_site(&Ai::new(), &mut g, p);
            assert_eq!(settler_order(&g, c).is_some(), sites_left);
            assert!(!g.cities[c].order_queue.is_empty(), "the city builds something");
        }
    }

    /// A settler of a player with cities sets out for a site more than 10 turns away when none is
    /// nearer.
    #[test]
    fn a_settler_sets_out_for_a_site_beyond_ten_turns() {
        let p = PlayerId(0);
        let (mut g, u, _) = settler_game(2, 5, Some((2, 5)));
        g.player_init_city(p, 11, 5, true, true);
        // Forested hills between, a turn each for a settler; the sites are past them.
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            let (x, _) = g.map.xy(q);
            if !g.plot_is_water(q) && (3..=14).contains(&x) && g.map.plots[q].plot_city.is_none() {
                g.plot_set_plot_type(q, PlotType::PLOT_HILLS, false);
                g.plot_set_feature_type(q, Some(g.d.t::<FeatureType>("FEATURE_FOREST")));
            }
        }
        crate::testkit::cities_only_where(&mut g, |x, _| x >= 16);
        g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), 2, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.players[p].turn_active = true;
        let ai = Ai::new();
        let found = sites::sites(&ai, &g, p);
        assert!(!found.is_empty() && found.iter().all(|&(q, _)| g.map.xy(q).0 >= 16), "{found:?}");
        let mut v = View::new(&g, p);
        assert!(v.flood.run(&g, u, 10, false).iter().all(|r| found.iter().all(|&(q, _)| q != r.plot)), "none within 10 turns");
        let grp = g.units[u].group.unwrap();
        settler(&ai, &mut g, &mut v, grp, u);
        let target = g.group_ai_get_mission_ai_plot(grp);
        assert!(target.is_some_and(|t| found.iter().any(|&(q, _)| q == t)), "{target:?}");
        assert!(g.units[u].x > 2, "on its way");
    }
}
