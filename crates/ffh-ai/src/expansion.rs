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
use crate::units::{alive, can_start, hold, push, skip};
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
    let civ_war = g.teams.keys().any(|t| t != team && !g.team_is_barbarian(t) && g.teams[t].alive_count > 0 && g.at_war(team, t));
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
    // The sites are the landmass's, not this city's: a settler that found no way to them from here
    // tells that the next one would not either. (Another city may lie on their side of a border or a
    // mountain range.)
    if area_sites > 0 && shut_in(g, p, c, 0) {
        return No;
    }
    if area_sites == 0 {
        // Overseas: one settler at a time, from a coastal city that has (or can build) a ship, or
        // from which it crosses in boats.
        let overseas = sites::overseas_sites(ai, g, p);
        if overseas.is_empty() || settlers > 0 || !crate::naval::is_coastal_city(g, c) || pop < 3 && !pl.ignore_food {
            return No;
        }
        if crate::naval::num_transports(g, p) == 0
            && best_unit(g, c, Role::Transport).is_none()
            && !crate::naval::boats_reach(g, p, g.city_plot(c), &overseas)
        {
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

/// Has settler `u` no way by land to any site, by its last decision ([`settler`]): it holds asleep
/// where it stands, or waits in port for a ship? Not one that waits for an escort (its group is
/// marked `MISSIONAI_FOUND`), nor one that skipped a turn or has had no orders yet (awake).
fn no_way_by_land(g: &Game, u: UnitId) -> bool {
    let Some(grp) = g.units[u].group.filter(|_| !g.unit_is_cargo(u)) else { return false };
    let group = &g.groups[grp];
    match group.ai_mission_ai_type {
        Some(MissionAIType::MISSIONAI_LOAD_SETTLER) => true,
        None => group.activity_type == ActivityType::ACTIVITY_SLEEP,
        _ => false,
    }
}

/// Does a settler of `p`, more than `turns` turns old, stand in city `c` with no way by land to any
/// site ([`no_way_by_land`])?
fn shut_in(g: &Game, p: PlayerId, c: CityId, turns: i32) -> bool {
    g.map.plots[g.city_plot(c)].units.iter().any(|&u| {
        let unit = &g.units[u];
        unit.owner == p && g.d.units[unit.unit_type].found && g.game_turn() - unit.game_turn_created > turns && no_way_by_land(g, u)
    })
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
/// settler under way. Whatever their number, the order of a city goes too where a settler has stood
/// more than ESCORT_PATIENCE turns with no way to a site ([`shut_in`]).
pub fn drop_settlers_without_a_site(ai: &Ai, g: &mut Game, p: PlayerId) {
    let settlers = count_ai(g, p, UnitAIType::UNITAI_SETTLE);
    let sites_now = sites::num_sites(ai, g, p);
    let mut ordered: Vec<(i32, CityId)> = Vec::new();
    let mut shut: Vec<(i32, CityId)> = Vec::new();
    for &c in &g.players[p].cities {
        if crate::ext::city_locked(g, c) {
            continue;
        }
        let Some((i, u)) = settler_order(g, c) else { continue };
        let turns = g.city_production_turns_left_unit(c, u, i as i32);
        if turns <= NEARLY_DONE {
            continue;
        }
        if shut_in(g, p, c, ESCORT_PATIENCE) {
            shut.push((turns, c));
        } else {
            ordered.push((turns, c));
        }
    }
    let left = settlers - shut.len() as i32;
    let over = if ordered.is_empty() || left <= sites_now { 0 } else { left - sites_now.max(sites::lasting_sites(ai, g, p).len() as i32) };
    ordered.sort_by(|a, b| b.cmp(a));
    let w = crate::production_alloc::Writer::Expansion;
    let gone = shut.into_iter().map(|(turns, c)| (turns, c, "out_of_reach"));
    for (turns, c, why) in gone.chain(ordered.into_iter().take(over.max(0) as usize).map(|(turns, c)| (turns, c, "no_site"))) {
        let Some((i, _)) = settler_order(g, c) else { continue };
        crate::trace!(g, p, "{}: no site for its settler ({}, {} turns to go)", g.cities[c].name, why, turns);
        g.tel_decision(p, "settler", "drop_order", why, turns as i64, String::new);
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
/// behind the settler in production, at the head of the queue when a settler waits (an escort queued
/// further back, behind a long building, moves up). In a governed city the escort is an empire order,
/// right behind the settler's: else the governor's next empire order, a wonder, went in front of it, and
/// the settler waited for that. A settler
/// that has one escort gets a second when it waits because the first does not cover the risk
/// ([`settler`] marks its group so); one with two waits for no third.
pub fn prepare_escorts(ai: &Ai, g: &mut Game, p: PlayerId) {
    if sites::sites(ai, g, p).is_empty() && (count_ai(g, p, UnitAIType::UNITAI_SETTLE) == 0 || sites::lasting_sites(ai, g, p).is_empty()) {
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
            // (One that holds with no way to a site takes no escort.)
            if g.groups[grp].activity_type == ActivityType::ACTIVITY_SLEEP {
                return false;
            }
            let fighters = escorts_in(g, grp);
            let too_weak = g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_FOUND) && g.group_ai_get_mission_ai_plot(grp) == Some(plot);
            fighters == 0 || fighters < MAX_ESCORTS && too_weak
        });
        if !building_settler && !waiting {
            continue;
        }
        if escort_on_plot(g, p, plot).is_some() {
            continue;
        }
        // (Nothing goes in front of a world ritual under way.)
        let locked = crate::ext::city_locked(g, c);
        let governed = g.city_is_governed(c) && !locked && (waiting || g.cities[c].order_queue[0].empire);
        // A fighter on order that comes soon enough: in a governed city among the empire orders (the
        // next of those goes in front of the governor's own build); in another behind the settler, and
        // first of the city's own orders once the settler waits. Not a muster pick: it joins its army.
        let lead = g.city_lead_orders(c);
        let fighter = |o: &ffh_core::structs::OrderData| o.order_type == OrderType::ORDER_TRAIN && o.muster.is_none() && g.d.units[UnitType::from_usize(o.data1 as usize)].attack_rating() > 0;
        let soon = if governed { lead } else if waiting && !locked { lead + 1 } else { usize::MAX };
        let ordered = g.cities[c].order_queue.iter().position(fighter);
        if ordered.is_some_and(|i| i < soon) {
            continue;
        }
        let w = crate::production_alloc::Writer::Expansion;
        // (A governed city in danger trains its defender before any empire order, `governor::turn`.)
        if governed && crate::governor::defender_first(g, c) {
            continue;
        }
        if let Some(i) = ordered.filter(|_| !governed) {
            crate::trace!(g, p, "{}: the escort ordered goes first", g.cities[c].name);
            crate::production_alloc::order_first(g, w, c, i);
            continue;
        }
        let Some(u) = escort_unit(g, c) else { continue };
        crate::trace!(g, p, "{}: escort {} for the settler", g.cities[c].name, g.d.units[u].base.type_);
        if governed && crate::production_alloc::push_empire(g, w, p, c, OrderType::ORDER_TRAIN, u.i(), UnitAIType::UNITAI_ATTACK.i()).is_ok() {
            continue;
        }
        if governed && ordered.is_some() {
            continue;
        }
        crate::production_alloc::push(g, w, c, OrderType::ORDER_TRAIN, u.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, building_settler || locked, false);
    }
}

/// The most fighters that leave with a settler (docs/AI.md, "Settlers and escorts"): a second when the
/// first does not cover the risk.
const MAX_ESCORTS: usize = 2;

/// The fighters in settler group `grp`.
fn escorts_in(g: &Game, grp: GroupId) -> usize {
    g.groups[grp].units.iter().filter(|&&o| fights(g, o)).count()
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
        cands.push((u, crate::production::city_defense_rating(d, info), g.city_production_turns_left_unit(c, u, 0)));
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
/// group: it has its settler. Nor one that cannot move (Held, entangled): the settler could not
/// leave with it.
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
        if !fights(g, o) || g.unit_moves_left(o) <= 0 || g.unit_get_immobile_timer(o) > 0 || g.unit_is_cargo(o) {
            continue;
        }
        let def = defense_power(g, o);
        let is_garrison = matches!(unit.ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER) | Some(UnitAIType::UNITAI_CITY_SPECIAL));
        let ok = match unit.ai_type {
            Some(UnitAIType::UNITAI_ATTACK) | Some(UnitAIType::UNITAI_COUNTER) | Some(UnitAIType::UNITAI_RESERVE) | Some(UnitAIType::UNITAI_ATTACK_CITY) => true,
            _ => is_garrison && garrison_n > keep && !crate::grand_plan::garrison_keeps(g, o) && (garrison_def - def) * 3 / 2 >= threat * 2,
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

/// What a settler meets on plot `q`: its danger, none in a city of ours.
fn step_danger(g: &Game, v: &View, q: PlotIdx) -> i32 {
    if g.map.plots[q].plot_city.is_some_and(|c| g.cities[c].owner == v.p) { 0 } else { v.danger_at(q) }
}

/// The danger on the way of settler group `grp` from `here` to `site`, `None` when the rules give it no
/// way (danger aside, which passes): the worst on the plots the move takes (`move_to_site`'s: over
/// safe territory, else the direct way), so that a step on its way leaves the rest of the same way.
/// For a group already `under_way` to the site, in the field, only where it stands and where its turn
/// ends: what has come up farther on may be gone when it gets there, and if not it turns back then, and
/// its city sends it out no more.
fn way_danger(g: &Game, v: &View, grp: GroupId, here: PlotIdx, site: PlotIdx, under_way: bool) -> Option<i32> {
    let flags = [MOVE_SAFE_TERRITORY | MOVE_IGNORE_DANGER, MOVE_IGNORE_DANGER];
    if under_way {
        let end = flags.iter().find_map(|&f| g.group_find_path(grp, here, site, f))?.end_turn_plot.unwrap_or(site);
        return Some(step_danger(g, v, here).max(step_danger(g, v, end)));
    }
    let way = flags.iter().find_map(|&f| g.group_path_plots(grp, here, site, f))?;
    Some(way.into_iter().map(|q| step_danger(g, v, q)).max().unwrap_or(0))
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

/// A site a settler may go to.
#[derive(Copy, Clone, Debug)]
struct Site {
    plot: PlotIdx,
    score: i64,
    /// What its escort has to cover: twice the danger at the site (a new city has to hold it), and,
    /// once `way` is asked, the danger on the way there ([`way_danger`]).
    risk: i32,
    /// The way has been asked for and there is one (or needs none).
    way: bool,
}

/// The unclaimed `candidates` (site, value) in `reach` of a settler at `here`, the way there not asked
/// yet.
fn score_sites(v: &View, candidates: &[(PlotIdx, i32)], reach: &[crate::reach::Reached], here: PlotIdx, first_city: bool, previous: Option<PlotIdx>) -> Vec<Site> {
    let mut scored: Vec<Site> = Vec::new();
    for &(site, value) in candidates {
        if v.is_claimed(site) {
            continue;
        }
        let Some(r) = reach.iter().find(|r| r.plot == site) else { continue };
        let settled = first_city || site == here;
        let risk = if settled { 0 } else { v.danger_at(site) * 2 };
        // Founding on the first turn matters more than a slightly better plot.
        let mut score = value as i64 * 10 / (r.turns as i64 + if first_city { 1 } else { 3 });
        // The site we were already walking to keeps its pull (re-planning every turn from a new
        // position otherwise flips between sites of similar value).
        if previous == Some(site) {
            score = score * 3 / 2;
        }
        scored.push(Site { plot: site, score, risk, way: settled });
    }
    scored
}

/// The best of `scored` whose risk `tolerance` covers (the first of equals).
fn best_site(scored: &[Site], tolerance: i32) -> Option<Site> {
    let mut best: Option<Site> = None;
    for &s in scored {
        if s.risk <= tolerance && best.map_or(true, |b| s.score > b.score) {
            best = Some(s);
        }
    }
    best
}

/// [`best_site`] with the way asked for: takes out of `scored` the sites the rules give the group no way
/// to and adds the danger on the way to the risk of the others, until the best one that `tolerance`
/// covers stays the best. The flood that offered them is an estimate: it walks over unrevealed land
/// that may be a mountain or closed. A site is not dropped for danger on the way, which passes. (One
/// path search a site, and a player has few: `sites::MAX_SITES`.)
fn best_with_a_way(g: &Game, v: &View, grp: GroupId, here: PlotIdx, scored: &mut Vec<Site>, tolerance: i32, previous: Option<PlotIdx>) -> Option<Site> {
    let in_city = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == v.p);
    while let Some(best) = best_site(scored, tolerance) {
        if best.way {
            return Some(best);
        }
        match way_danger(g, v, grp, here, best.plot, !in_city && previous == Some(best.plot)) {
            Some(danger) => {
                let s = scored.iter_mut().find(|s| s.plot == best.plot)?;
                s.risk = s.risk.max(danger);
                s.way = true;
            }
            None => scored.retain(|s| s.plot != best.plot),
        }
    }
    None
}

/// A settler group crosses the water in boats (docs/NAVAL.md, 3.2) to the best site it reaches so in
/// `naval::BOATS_VOYAGE` turns, or goes on when it is at sea. In boats it defends with strength 1, so
/// it does not leave for or land beside an enemy warship it sees. Its escort crosses with it, under
/// the rules of a settler on land: with none, or one too weak for the site, it waits in its city. True:
/// its turn is over (it goes, or waits for an escort); false: no site in boats.
pub(crate) fn settler_in_boats(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let here = g.unit_plot(u);
    if v.barbarian || g.players[p].human || !g.groups[grp].units.iter().all(|&o| g.unit_can_use_boats(o)) {
        return false;
    }
    let at_sea = g.plot_is_water(here);
    let team = g.players[p].team;
    if !at_sea && crate::naval::enemy_warship_near(g, team, here, 3) {
        return false;
    }
    let previous = if g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_FOUND) { g.group_ai_get_mission_ai_plot(grp) } else { None };
    let mut scored: Vec<Site> = Vec::new();
    for (site, value) in sites::sites_by_ship(ai, g, p) {
        if v.is_claimed(site) || crate::naval::enemy_warship_near(g, team, site, 3) {
            continue;
        }
        let Some(path) = g.group_find_path(grp, here, site, MOVE_BOATS | MOVE_IGNORE_DANGER) else { continue };
        if path.turns > crate::naval::BOATS_VOYAGE {
            continue;
        }
        let score = value as i64 * 10 / (path.turns as i64 + 3);
        scored.push(Site { plot: site, score: if previous == Some(site) { score * 3 / 2 } else { score }, risk: v.danger_at(site) * 2, way: true });
    }
    if scored.is_empty() {
        return false;
    }
    let in_city = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
    if in_city {
        for _ in escorts_in(g, grp)..MAX_ESCORTS {
            let power = escort_power(g, grp);
            if power > 0 && best_site(&scored, i32::MAX).is_some_and(|s| s.risk <= power) {
                break;
            }
            let Some(e) = escort_on_plot(g, p, here).filter(|&e| g.unit_can_use_boats(e)) else { break };
            g.unit_join_group(e, Some(grp), true);
        }
    }
    let power = escort_power(g, grp);
    let waited = g.game_turn() - g.units[u].game_turn_created;
    let site = if in_city && power == 0 && waited <= ESCORT_PATIENCE {
        None
    } else {
        best_site(&scored, if at_sea || waited > ESCORT_PATIENCE { power * 2 } else { power })
    };
    let Some(Site { plot: site, .. }) = site else {
        if !in_city {
            return false;
        }
        crate::trace!(g, p, "settler {:?} waits for an escort to cross in boats (power {})", u, power);
        g.tel_decision(p, "settler", "wait", "boats_escort", power as i64, String::new);
        if escorts_in(g, grp) < MAX_ESCORTS {
            v.escort_requests.push(here);
        }
        g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_FOUND), Some(here), None);
        return true;
    };
    v.claimed.push(site);
    crate::trace!(g, p, "settler {:?} at {:?} crosses in boats to {:?} (escort {})", u, g.map.xy(here), g.map.xy(site), power);
    if !at_sea {
        g.tel_decision(p, "settler", "boats", "overseas", power as i64, String::new);
    }
    move_to_site(g, grp, site, MOVE_BOATS | MOVE_IGNORE_DANGER);
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
    true
}

/// Turns after which a settler with no site on its landmass is disbanded ([`no_use_left`]).
const DISBAND_AGE: i32 = 20;

/// May settler `u`, for which the caller found no site on its landmass and no way overseas, go for
/// good: an AI civilization's with a city, [`DISBAND_AGE`] turns old, that has stood still since it
/// last had somewhere to go for as many turns as the rules count (`MAX_FORTIFY_TURNS`)? It costs
/// support every turn, and while it lives its owner trains no other settler for a site overseas.
fn no_use_left(g: &Game, v: &View, u: UnitId) -> bool {
    let unit = &g.units[u];
    !v.barbarian
        && !g.players[v.p].human
        && !g.players[v.p].cities.is_empty()
        && g.game_turn() - unit.game_turn_created >= DISBAND_AGE
        && unit.fortify_turns >= g.d.defines.max_fortify_turns
        && !g.unit_is_cargo(u)
        && g.unit_can_scrap(u)
}

/// One decision for a settler group: pick up an escort, choose the best site whose risk the
/// escort covers, and go (or found); wait in a city when no site is safe enough.
pub fn settler(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let p = v.p;
    let here = g.unit_plot(u);
    let first_city = g.players[p].cities.is_empty();
    // On a landmass without a city of ours (a ship brought it), the sites the ship chose from.
    let area = g.map.plots[here].area;
    let ashore = !first_city && g.players[p].cities.iter().all(|&c| g.map.plots[g.city_plot(c)].area != area);
    let mut candidates = if ashore { sites::sites_by_ship(ai, g, p) } else { sites::sites(ai, g, p) };
    // None left for it here at the value our costs and war plans ask for now: any that is worth a
    // city at all (`sites::lasting_sites`). The Settler is paid for, and a poorer city beats none.
    let left_here = |all: &[(PlotIdx, i32)], v: &View| all.iter().any(|&(q, _)| g.map.plots[q].area == area && !v.is_claimed(q));
    if !first_city && !left_here(&candidates, v) {
        for s in sites::lasting_sites(ai, g, p) {
            if g.map.plots[s.0].area == area && candidates.iter().all(|&(q, _)| q != s.0) {
                candidates.push(s);
            }
        }
    }
    // (A first city that can stand here waits for no site farther than 3 turns.)
    let mut reach = v.flood.run(g, u, if first_city && g.unit_can_found(u, here, false) { 3 } else { 10 }, false);
    let in_city = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
    let previous = if g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_FOUND) { g.group_ai_get_mission_ai_plot(grp) } else { None };
    let mut scored = score_sites(v, &candidates, &reach, here, first_city, previous);
    best_with_a_way(g, v, grp, here, &mut scored, i32::MAX, previous);
    // None within 10 turns, but one on this landmass: farther out. The cities train a settler for any
    // site of their landmass (`settler_choice`), and one that looks no farther holds for good.
    if scored.is_empty() && !first_city && candidates.iter().any(|&(q, _)| !v.is_claimed(q) && g.map.plots[q].area == area) {
        reach = v.flood.run(g, u, FAR_SITE_TURNS, false);
        scored = score_sites(v, &candidates, &reach, here, first_city, previous);
        best_with_a_way(g, v, grp, here, &mut scored, i32::MAX, previous);
    }
    // An escort from this plot, and a second one when the best site needs more than the first.
    if !first_city {
        for _ in escorts_in(g, grp)..MAX_ESCORTS {
            let power = escort_power(g, grp);
            let need = best_with_a_way(g, v, grp, here, &mut scored, i32::MAX, previous).map_or(0, |s| s.risk);
            if (power > 0 && need <= power) || scored.is_empty() {
                break;
            }
            let Some(e) = escort_on_plot(g, p, here) else { break };
            crate::trace!(g, p, "settler {:?} takes escort {:?} (power {}, risk {})", u, e, power, need);
            g.unit_join_group(e, Some(grp), true);
            // (A slower group may take another way.)
            scored = score_sites(v, &candidates, &reach, here, first_city, previous);
        }
    }
    let power = escort_power(g, grp);
    let waited = g.game_turn() - g.units[u].game_turn_created;
    let tolerance = if power > 0 && waited > ESCORT_PATIENCE { power * 2 } else { power };
    // A new city needs a defender from its first turn: an unescorted settler leaves a city only
    // after waiting long.
    let must_wait = power == 0 && in_city && waited <= ESCORT_PATIENCE && !first_city;
    let mut best: Option<(PlotIdx, i64)> = if must_wait {
        scored.iter().find(|s| s.plot == here && s.risk <= tolerance).map(|s| (s.plot, s.score))
    } else {
        best_with_a_way(g, v, grp, here, &mut scored, tolerance, previous).map(|s| (s.plot, s.score))
    };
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
    // No site we can walk to: across the water, by the ship in port, else in boats, else it waits
    // for a ship.
    if best.is_none() && !first_city && scored.is_empty() {
        let boats = crate::naval::ship_in_port(ai, g, v, u).is_none() && settler_in_boats(ai, g, v, grp, u);
        if boats || crate::naval::settler_overseas(ai, g, v, grp, u) {
            return;
        }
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
                // (With two escorts it asks for no more.)
                if escorts_in(g, grp) < MAX_ESCORTS {
                    v.escort_requests.push(here);
                }
                // (The turn skipped with this city as the group's target: the escort it has, if any,
                // is too weak, `prepare_escorts`.)
                g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_FOUND), Some(here), None);
                return;
            }
            if crate::units::walk_to_a_city(g, grp, here) {
                crate::trace!(g, p, "settler {:?} falls back from {:?}", u, g.map.xy(here));
                g.tel_decision(p, "settler", "fall_back", "no_safe_site", power as i64, String::new);
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    skip(g, grp);
                }
                return;
            }
        }
        let why = if !scored.is_empty() {
            "no_safe_site"
        } else if candidates.is_empty() {
            "no_site"
        } else if candidates.iter().all(|&(q, _)| v.is_claimed(q)) {
            "claimed"
        } else {
            "out_of_reach"
        };
        // (The last settler in a port no ship serves stays while there are sites across the water: its
        // city would train the next one for them at once, `settler_choice`, and that one fares no better.)
        let replaced = || in_city && count_ai(g, p, UnitAIType::UNITAI_SETTLE) <= 1 && !sites::overseas_sites(ai, g, p).is_empty();
        if scored.is_empty() && !candidates.iter().any(|&(q, _)| g.map.plots[q].area == area) && no_use_left(g, v, u) && !replaced() {
            crate::trace!(g, p, "disbands settler {:?} at {:?}: no site for it", u, g.map.xy(here));
            g.tel_decision(p, "settler", "disband", why, 0, String::new);
            // (Its escort stays as a group of its own, as after a city is founded.)
            g.unit_scrap(u);
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
            return;
        }
        // Nowhere to go: wait in a city.
        if !in_city && crate::units::walk_to_a_city(g, grp, here) {
            g.tel_decision(p, "settler", "go_home", why, 0, String::new);
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
            return;
        }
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
        top.sort_by_key(|s| (std::cmp::Reverse(s.score), s.plot));
        let names: Vec<(String, i64)> = top.iter().take(4).map(|s| (xy(s.plot), s.score)).collect();
        let why = if site == here { "here" } else if first_city { "first_city" } else { "walk" };
        g.tel_decision(p, "settle_target", &xy(site), why, site_score, || ffh_core::telemetry::tel_alts(names.iter().map(|(n, s)| (n.as_str(), *s))));
    }
    crate::trace!(g, p, "settler {:?} at {:?} -> site {:?} (danger here {}, site {}, escort {})", u, g.map.xy(here), g.map.xy(site), v.danger_at(here), v.danger_at(site), power);
    if site == here {
        if can_start(g, grp, MissionType::MISSION_FOUND, -1, -1) {
            push(g, grp, MissionType::MISSION_FOUND, -1, -1, 0, false);
        } else {
            g.tel_decision(p, "settler", "hold", "cannot_found", 0, String::new);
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
        // Path failed (danger on the way, or no moves left): try again next turn.
        if g.unit_plot(u) == here && g.unit_moves_left(u) > 0 {
            g.tel_decision(p, "settler", "hold", "path_refused", 0, String::new);
        }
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

    /// The Tower of the Elements' Held guardian, the strongest field unit in the city, escorts no
    /// settler: the settler could not leave with it.
    #[test]
    fn a_held_unit_escorts_no_settler() {
        let p = PlayerId(0);
        let (mut g, _, c) = settler_game(6, 5, Some((6, 5)));
        let d = g.d;
        let here = g.city_plot(c.unwrap());
        crate::testkit::remove_guards(&mut g);
        let elemental = g.player_init_unit(p, d.t::<UnitType>("UNIT_EARTH_ELEMENTAL"), 6, 5, None, None);
        g.units[elemental].moves = 0;
        assert_eq!(escort_on_plot(&g, p, here), Some(elemental), "free to move, it goes");
        g.unit_set_has_promotion(elemental, d.t::<PromotionType>("PROMOTION_HELD"), true);
        assert_eq!(escort_on_plot(&g, p, here), None);
        let warrior = g.player_init_unit(p, d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.units[warrior].moves = 0;
        assert_eq!(escort_on_plot(&g, p, here), Some(warrior));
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

    /// A settler with no site on its landmass goes to a city, waits there, and is disbanded when it is
    /// 20 turns old and has stood still a while; its escort stays. While a site is left it stays.
    #[test]
    fn a_settler_with_no_site_goes_home_and_is_disbanded() {
        let p = PlayerId(0);
        for (age, stood, site, gone) in [(30, 5, false, true), (30, 0, false, false), (10, 5, false, false), (30, 5, true, false)] {
            let (mut g, u, _) = settler_game(6, 5, Some((6, 5)));
            crate::testkit::cities_only_where(&mut g, |x, _| site && x >= 11);
            let e = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let grp = g.units[u].group.unwrap();
            g.unit_join_group(e, Some(grp), true);
            g.units[u].game_turn_created = g.game_turn() - age;
            g.units[u].fortify_turns = stood;
            g.players[p].turn_active = true;
            let ai = Ai::new();
            let mut v = View::new(&g, p);
            settler(&ai, &mut g, &mut v, grp, u);
            // (A scrapped unit is dead at once and leaves the list later.)
            assert_eq!(!g.units.contains(u) || g.units[u].death_delay, gone, "age {age}, stood {stood}, site {site}");
            assert!(g.units.contains(e));
        }
        // In the field it walks home.
        let (mut g, u, _) = settler_game(6, 5, Some((6, 5)));
        crate::testkit::cities_only_where(&mut g, |_, _| false);
        g.player_init_city(p, 12, 5, true, true);
        g.unit_kill(u, false, None);
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 9, 5, Some(UnitAIType::UNITAI_SETTLE), None);
        g.players[p].turn_active = true;
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, p);
        settler(&Ai::new(), &mut g, &mut v, grp, u);
        assert_ne!(g.units[u].x, 9, "it leaves the field");
    }

    /// A war plan doubles the value the AI asks of a site: it trains no settler for a poorer one, but
    /// the settler it has goes there.
    #[test]
    fn a_settler_takes_a_site_below_the_value_a_war_plan_asks() {
        let p = PlayerId(0);
        let (mut g, u, _) = settler_game(6, 5, Some((6, 5)));
        g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        // Sites worth a city, none of them twice as much.
        let floor = g.player_ai_min_found_value(p);
        let worth = |g: &Game, q: PlotIdx| {
            let (x, y) = g.map.xy(q);
            g.player_ai_found_value(p, x, y, -1, false, &[])
        };
        let poor: Vec<(i32, i32)> = g.map.plot_ids().filter(|&q| (floor..floor * 2).contains(&worth(&g, q))).map(|q| g.map.xy(q)).collect();
        assert!(!poor.is_empty());
        crate::testkit::cities_only_where(&mut g, |x, y| poor.contains(&(x, y)));
        let (us, them) = (g.players[p].team, g.players[PlayerId(1)].team);
        g.team_ai_set_war_plan(us, them, Some(WarPlanType::WARPLAN_PREPARING_TOTAL), false);
        let ai = Ai::new();
        assert!(sites::sites(&ai, &g, p).is_empty(), "none at the raised value");
        assert!(!sites::lasting_sites(&ai, &g, p).is_empty());
        g.players[p].turn_active = true;
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, p);
        settler(&ai, &mut g, &mut v, grp, u);
        assert_ne!(g.units[u].x, 6, "on its way");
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

    /// Three cities west of a mountain range (x 6 and 7), one east of it, and city sites only east of
    /// it (x 13 and more): the first and the last city, and a settler in the first, `age` turns old.
    /// Each city makes 10 hammers.
    fn walled_game(age: i32) -> (Game, CityId, CityId, UnitId) {
        let p = PlayerId(0);
        let (mut g, u, c) = settler_game(3, 5, Some((3, 5)));
        let near = c.unwrap();
        g.player_init_city(p, 3, 3, true, true);
        g.player_init_city(p, 3, 8, true, true);
        let far = g.player_init_city(p, 10, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        for y in 3..=8 {
            for x in [6, 7] {
                let q = g.map.plot_xy(x, y).unwrap();
                g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
            }
        }
        crate::testkit::cities_only_where(&mut g, |x, _| x >= 13);
        for c in g.players[p].cities.clone() {
            g.city_set_population(c, 2);
            let now = g.city_yield_rate(c, YieldType::YIELD_PRODUCTION);
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 10 - now);
            g.city_clear_order_queue(c);
        }
        g.players[p].commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] = 100;
        g.units[u].game_turn_created = g.game_turn() - age;
        g.players[p].turn_active = true;
        (g, near, far, u)
    }

    /// A city where a settler stands with no way to the sites left trains no further one for them, and
    /// no escort for it; a city on their side of the mountains trains one.
    #[test]
    fn a_city_that_no_settler_can_leave_trains_no_more() {
        let p = PlayerId(0);
        let (mut g, near, far, u) = walled_game(1);
        let choice = |g: &Game, c: CityId| matches!(settler_choice(&Ai::new(), g, c, p, 0, 0), SettlerPlan::Now(_));
        assert!(sites::sites(&Ai::new(), &g, p).len() >= 2, "more sites than settlers");
        assert!(choice(&g, near), "before the settler has looked for a way");
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, p);
        settler(&Ai::new(), &mut g, &mut v, grp, u);
        assert_eq!((g.units[u].x, g.units[u].y), (3, 5), "no way out");
        assert!(!choice(&g, near));
        assert!(choice(&g, far));

        // Nor does it train an escort for the one that holds there.
        let worker = g.d.t::<UnitType>("UNIT_WORKER");
        g.city_push_order(near, OrderType::ORDER_TRAIN, worker.i(), UnitAIType::UNITAI_WORKER.i(), false, false, true, true);
        prepare_escorts(&Ai::new(), &mut g, p);
        assert_eq!(g.city_production_unit(near), Some(worker));
        assert_eq!(g.cities[near].order_queue.len(), 1);
    }

    /// The order for one more settler goes from a city where one has long stood with no way out,
    /// though there are sites for both; not where the first has only just looked.
    #[test]
    fn a_settler_ordered_where_none_can_leave_is_dropped() {
        let p = PlayerId(0);
        for age in [1, ESCORT_PATIENCE + 1] {
            let (mut g, near, _, u) = walled_game(age);
            let kind = g.d.t::<UnitType>("UNIT_SETTLER");
            g.city_push_order(near, OrderType::ORDER_TRAIN, kind.i(), UnitAIType::UNITAI_SETTLE.i(), false, false, true, true);
            assert!(g.city_production_turns_left(near) > NEARLY_DONE);
            assert!(count_ai(&g, p, UnitAIType::UNITAI_SETTLE) <= sites::num_sites(&Ai::new(), &g, p));
            let grp = g.units[u].group.unwrap();
            let mut v = View::new(&g, p);
            settler(&Ai::new(), &mut g, &mut v, grp, u);
            drop_settlers_without_a_site(&Ai::new(), &mut g, p);
            assert_eq!(settler_order(&g, near).is_some(), age <= ESCORT_PATIENCE, "a settler {age} turns old");
        }
    }

    /// A site behind mountains nobody has seen looks near to the flood, but the rules give no way to
    /// it: a settler does not take it, and goes to a site it can reach if there is one.
    #[test]
    fn a_settler_passes_over_a_site_without_a_way() {
        let p = PlayerId(0);
        for west in [false, true] {
            let (mut g, u, _) = settler_game(6, 5, Some((6, 5)));
            crate::testkit::cities_only_where(&mut g, |x, _| x >= 11 || west && x <= 3);
            g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let team = g.players[p].team;
            for y in 3..=8 {
                let q = g.map.plot_xy(9, y).unwrap();
                g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
                g.plot_set_revealed(q, team, false, false, None, false);
            }
            g.players[p].turn_active = true;
            let (here, grp) = (g.unit_plot(u), g.units[u].group.unwrap());
            let ai = Ai::new();
            let mut v = View::new(&g, p);
            let east: Vec<PlotIdx> = sites::sites(&ai, &g, p).into_iter().map(|(q, _)| q).filter(|&q| g.map.xy(q).0 >= 11).collect();
            let reach = v.flood.run(&g, u, 10, false);
            assert!(east.iter().any(|&q| reach.iter().any(|r| r.plot == q)), "the flood reaches one");
            assert!(east.iter().all(|&q| g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_none()), "the rules do not");
            settler(&ai, &mut g, &mut v, grp, u);
            assert!(east.iter().all(|&q| !v.is_claimed(q)), "{:?}", v.claimed);
            assert_eq!(g.units[u].x < 6, west, "at {}", g.units[u].x);
        }
    }

    /// One more turn for the settler's group: orders as `units::play` gives them, all its moves back.
    fn next_turn(g: &mut Game, u: UnitId, danger: &dyn Fn(i32, i32) -> i32) {
        let p = PlayerId(0);
        let grp = g.units[u].group.unwrap();
        g.group_clear_mission_queue(grp);
        g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        for o in g.groups[grp].units.clone() {
            g.units[o].moves = 0;
        }
        let mut v = View::new(g, p);
        for q in g.map.plot_ids() {
            let (x, y) = g.map.xy(q);
            v.danger[q.idx()] = danger(x, y);
        }
        settler(&Ai::new(), g, &mut v, grp, u);
    }

    /// The Warrior that escorts settler `u`, in its group.
    fn escorted_by_a_warrior(g: &mut Game, u: UnitId) {
        let e = g.player_init_unit(PlayerId(0), g.d.t::<UnitType>("UNIT_WARRIOR"), g.units[u].x, g.units[u].y, Some(UnitAIType::UNITAI_ATTACK), None);
        g.unit_join_group(e, g.units[u].group, true);
    }

    /// A danger on the way to the only site, round a mountain range, that the straight line there misses:
    /// the settler stays in its city and does not set out and turn back turn after turn.
    #[test]
    fn a_settler_judges_the_way_it_walks() {
        let p = PlayerId(0);
        for danger in [0, 1_000_000] {
            let (mut g, u, _) = settler_game(3, 8, Some((3, 8)));
            for y in 4..=8 {
                let q = g.map.plot_xy(6, y).unwrap();
                g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
            }
            crate::testkit::cities_only_where(&mut g, |x, y| x == 10 && y == 8);
            g.players[p].turn_active = true;
            escorted_by_a_warrior(&mut g, u);
            for turn in 0..6 {
                next_turn(&mut g, u, &|x, y| if (5..=7).contains(&x) && y <= 4 { danger } else { 0 });
                assert_eq!(g.units[u].x == 3 && g.units[u].y == 8, danger > 0, "turn {turn}: at ({}, {})", g.units[u].x, g.units[u].y);
            }
        }
    }

    /// A settler on its way goes on while the danger that has come up is far ahead, turns back once it
    /// would end its turn in it, and does not set out again while the danger lasts.
    #[test]
    fn a_settler_turns_back_once() {
        let p = PlayerId(0);
        let (mut g, u, _) = settler_game(3, 8, Some((3, 8)));
        crate::testkit::cities_only_where(&mut g, |x, y| x == 10 && y == 8);
        g.players[p].turn_active = true;
        escorted_by_a_warrior(&mut g, u);
        next_turn(&mut g, u, &|_, _| 0);
        let mut at = vec![3, g.units[u].x];
        assert!(at[1] > 3, "it sets out");
        for _ in 0..12 {
            next_turn(&mut g, u, &|x, _| if (8..=9).contains(&x) { 1_000_000 } else { 0 });
            at.push(g.units[u].x);
        }
        assert!(at[2] > at[1], "the danger is far: {at:?}");
        let top = at.iter().copied().max().unwrap();
        let turned = at.iter().position(|&x| x == top).unwrap();
        assert!(top < 8 && at[turned..].windows(2).all(|w| w[1] <= w[0]) && at.last() == Some(&3), "{at:?}");
    }

    /// A settler whose two escorts do not cover the risk takes no third one turn after turn.
    #[test]
    fn a_settler_takes_two_escorts_at_most() {
        let p = PlayerId(0);
        let (mut g, u, _) = settler_game(6, 5, Some((6, 5)));
        g.players[p].turn_active = true;
        for _ in 0..5 {
            g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), 6, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        for turn in 0..3 {
            next_turn(&mut g, u, &|_, _| 1_000_000);
            assert_eq!(escorts_in(&g, g.units[u].group.unwrap()), 2, "turn {turn}");
        }
    }

    /// The fighters in city `c`'s queue: where each stands and whether it is an empire order.
    fn fighters_ordered(g: &Game, c: CityId) -> Vec<(usize, bool)> {
        let fights = |o: &ffh_core::structs::OrderData| o.order_type == OrderType::ORDER_TRAIN && g.d.units[UnitType::from_usize(o.data1 as usize)].attack_rating() > 0;
        g.cities[c].order_queue.iter().enumerate().filter(|(_, o)| fights(o)).map(|(i, o)| (i, o.empire)).collect()
    }

    /// The escort ordered behind a long building goes first once its settler stands in the city, and
    /// stays there when asked again.
    #[test]
    fn a_waiting_settlers_escort_is_trained_first() {
        let p = PlayerId(0);
        let (mut g, u, c) = settler_game(6, 5, Some((6, 5)));
        let c = c.unwrap();
        crate::testkit::remove_guards(&mut g);
        g.units[u].game_turn_created = g.game_turn() - 1;
        g.city_clear_order_queue(c);
        let (worker, warrior) = (g.d.t::<UnitType>("UNIT_WORKER"), g.d.t::<UnitType>("UNIT_WARRIOR"));
        g.city_push_order(c, OrderType::ORDER_TRAIN, worker.i(), UnitAIType::UNITAI_WORKER.i(), false, false, true, true);
        g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, true, true);
        assert_eq!(fighters_ordered(&g, c), vec![(1, false)]);
        for _ in 0..2 {
            prepare_escorts(&Ai::new(), &mut g, p);
            assert_eq!(fighters_ordered(&g, c), vec![(0, false)]);
            assert_eq!(g.cities[c].order_queue.len(), 2);
        }
    }

    /// In a governed city the escort is an empire order right behind the settler's, whatever its
    /// governor builds, and is ordered once.
    #[test]
    fn a_governed_citys_escort_follows_the_settler() {
        let p = PlayerId(0);
        let (mut g, u, c) = settler_game(6, 5, Some((6, 5)));
        let c = c.unwrap();
        crate::testkit::remove_guards(&mut g);
        g.unit_kill(u, false, None);
        let civic = g.d.t::<CivicType>("CIVIC_CITY_STATES");
        g.player_set_civics(p, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
        assert!(g.city_is_governed(c));
        // (Not a city in danger, which trains its defender first.)
        g.player_init_unit(p, g.d.t::<UnitType>("UNIT_ARCHER"), 6, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        g.city_clear_order_queue(c);
        let (kind, warrior) = (g.d.t::<UnitType>("UNIT_SETTLER"), g.d.t::<UnitType>("UNIT_WARRIOR"));
        g.city_push_order(c, OrderType::ORDER_TRAIN, warrior.i(), UnitAIType::UNITAI_CITY_DEFENSE.i(), false, false, true, true);
        g.city_push_empire_order(p, c, OrderType::ORDER_TRAIN, kind.i(), UnitAIType::UNITAI_SETTLE.i()).unwrap();
        g.cities[c].unit_production[kind] = g.city_production_needed_unit(c, kind) - 1;
        assert!(g.city_production_turns_left(c) <= NEARLY_DONE);
        for _ in 0..2 {
            prepare_escorts(&Ai::new(), &mut g, p);
            assert_eq!(fighters_ordered(&g, c), vec![(1, true), (2, false)]);
        }
    }
}
