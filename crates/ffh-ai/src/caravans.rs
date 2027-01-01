//! Caravans and trade routes (docs/TRADE.md, section 8; a rules change's AI, kept small:
//! docs/AI.md, "Caravans").
//!
//! - **What an offer is worth** ([`worth`], [`best_of`]): what the route would pay us a turn, in
//!   hundredths: its owner's pay, plus the destination's share when the destination is ours, plus
//!   on a foreign route its cargo's premium ([`cargo_worth`]: each loaded caravan's half x its
//!   premium / 100). Offers whose path crosses a sea an enemy closes to us or patrols at least as
//!   strongly as we do, as we see it, are skipped ([`threatened`]): a closed route keeps its slot.
//! - **Cargo** ([`choose_cargo`]): on a foreign route each caravan takes a luxury of which we have
//!   a spare copy (never an only copy), the highest premium first, the two different; a strategic
//!   or mana resource the same way only to our vassal or master or a team at war with a
//!   civilization we are at war with. A Caravan can also set the cargo of a route that runs already
//!   ([`best_refit`]).
//! - **Asking for Caravans** ([`ask`], [`turn`]): on a plan turn ([`plan_turn`]: every
//!   [`FREE_EVERY`] turns with a route free, every [`REPLACE_EVERY`] with none, staggered by player
//!   id), one for each route free that no Caravan alive or in training claims, each for the next of
//!   the plans ([`plans`]: the best offer of the cities that can be an origin now, then the best
//!   once that is established, ...) that repays its Caravan (one hammer for one commerce) within
//!   [`REPAY_TURNS`] turns, or [`QUICK_REPAY_TURNS`] for one beside another in training or from an
//!   only city (a foreign route's). It is put first in the origin's queue (an empire order in a
//!   governed city); when the origin cannot train it, trains one already, is unsafe (no defender, or
//!   a threat above half its defence) or holds a ritual in progress, in the nearest city of its
//!   landmass within [`STAND_IN_DIST`] plots that can. A city trains one at a time.
//! - **Before Caravans** ([`first_routes`]): what the first routes would pay is the technology's
//!   worth in research (`research::caravan_value`).
//! - **Replacing**: with no route free and no route-less Caravan, the plan is the best offer from a
//!   city that could be the origin once our least-paying route is dissolved, when it is worth at
//!   least [`REPLACE_FACTOR`] times what that route pays ([`route_pays`]: a closed route counts what
//!   it paid until [`CLOSED_TURNS`] turns after closing, 0 from then or at once when closed by war
//!   with the destination's owner). Or, when that gains more: a refit of a foreign route, for the premium
//!   it adds. Above the limit only a refit is left ([`origin_after_dissolving`]).
//! - **The Caravan with no route** ([`caravan`]): where it can establish a route on any turn, else
//!   on plan turns: with a plan from the city it stands in it establishes it with its cargo,
//!   dissolving the route it replaces in the same decision; else it walks to the origin of the best
//!   plan where no other waits (an ordinary land move, on its landmass, only to an origin it has a
//!   unit path to); with no plan it waits in the nearest city of ours.
//! - **Caravans in a route** take no orders and are left alone by every AI loop
//!   (`units::play`, the garrison count `production::garrison`).
//! - **Raids**: an enemy caravan is a hunt target ([`plunder`] adds to its value in
//!   `military::find_targets`) and a warship's target at sea (`warships::targets`).
//! - **Open borders** ([`open_borders_why`]): one attitude step ([`OPEN_BORDERS_STEP`]) toward open
//!   borders when a route of ours to their cities would beat our alternative, or a route of theirs
//!   into our cities would pay our city at least [`INBOUND_X100`] a turn, or our armies reach the war's
//!   enemy only over their land (`campaign::passage_wanted`); the deal is then kept
//!   whatever the attitude (`diplomacy::keep_deal`) and offered again right after a peace.
//! - **Value** ([`route_worth_x100`]): the data keys `trade_routes`, `coastal_trade_routes` and
//!   `trade_route_modifier` are valued at what one of our routes pays now.
//!
//! The memo ([`Memo`]) keeps each city's offers and the player's plan for the turn while nothing
//! they depend on changed (our routes, the cities, our wars and open borders): it saves path
//! searches and changes no decision.

use std::collections::BTreeMap;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::seas::SeaControl;
use ffh_core::trade::{CargoClass, CargoOption, RouteOffer, RouteRefusal, CARAVAN_SLOTS};
use ffh_data::*;

use crate::production::Choice;
use crate::units::{alive, move_to, skip};
use crate::view::View;
use crate::Ai;

/// A Caravan must repay its hammers within this many turns of its route's pay.
pub const REPAY_TURNS: i32 = 30;
/// ... and one beside another in training, or out of our only city, within this many: it holds up a
/// second city's builds, or all we build.
pub const QUICK_REPAY_TURNS: i32 = 15;
/// A Caravan that repays quickly and is trained within this many turns is trained under a threat too
/// ([`safe`]).
pub const QUICK_TRAIN_TURNS: i32 = 3;
/// A route is replaced by an offer worth at least this many times what it pays.
pub const REPLACE_FACTOR: i32 = 2;
/// The worth of one route (hundredths of commerce a turn) when we have none open to read it from.
pub const DEFAULT_ROUTE_X100: i32 = 300;
/// A city within this many plots of the origin, on its landmass, trains the Caravan when the origin
/// cannot (a long walk alone gets the Caravan killed).
pub const STAND_IN_DIST: i32 = 5;
/// A closed route counts as paying nothing for the replace rule once closed this many turns.
pub const CLOSED_TURNS: i32 = 10;
/// With a route free, production looks for a plan once every this many turns (staggered by player
/// id): a plan costs a route search per city that can be an origin.
pub const FREE_EVERY: i32 = 5;
/// With every route used, the replace rule is looked at once every this many turns (staggered
/// by player id).
pub const REPLACE_EVERY: i32 = 10;
/// A route of theirs into one of our cities that would pay our city this much a turn (hundredths)
/// is a reason for open borders with them.
pub const INBOUND_X100: i32 = 100;
/// The value of a caravan as a target per gold of plunder (`military::find_targets`).
pub const PLUNDER_VALUE: i32 = 5;

// ----------------------------------------------------------------------------
// The memo
// ----------------------------------------------------------------------------

/// What a player's cities' offers depend on, besides the map: the turn, its routes, the cities,
/// its team's wars and open borders.
#[derive(Clone, PartialEq, Eq, Default)]
struct Key {
    turn: i32,
    routes: Vec<RouteId>,
    cities: Vec<CityId>,
    war: Vec<bool>,
    open: Vec<bool>,
}

/// Each player's offers per origin city (module comment).
#[derive(Default)]
pub struct Memo {
    by_player: BTreeMap<PlayerId, (Key, BTreeMap<CityId, Vec<RouteOffer>>)>,
    /// Each player's plans over all its cities (`plan_all`), for the same key.
    plans: BTreeMap<PlayerId, (Key, Vec<Plan>)>,
}


fn key(g: &Game, p: PlayerId) -> Key {
    let team = g.players[p].team;
    Key {
        turn: g.game_turn(),
        routes: g.player_routes(p),
        cities: g.cities.ids(),
        war: g.team_ids().map(|t| g.teams[team].at_war[t]).collect(),
        open: g.team_ids().map(|t| g.team_is_open_borders(team, t)).collect(),
    }
}

/// Whether `offer`'s path crosses a sea that an enemy closes to `team`, or may soon: one it patrols
/// at least as strongly as `team` does, as far as `team` knows. (A sea closes at twice our strength.
/// The patrol of a team at peace with us closes nothing.)
fn threatened(g: &Game, team: TeamId, offer: &RouteOffer) -> bool {
    offer.seas.iter().any(|&s| {
        let st = g.sea_state_known(s, team);
        match st.control {
            SeaControl::HeldBy(_) => true,
            SeaControl::Contested(_) => st.theirs >= st.ours,
            _ => false,
        }
    })
}

/// The offers of a route from city `c` (`Game::route_offers`), those through a sea an enemy
/// threatens left out (module comment).
pub fn offers(ai: &Ai, g: &Game, c: CityId) -> Vec<RouteOffer> {
    let p = g.cities[c].owner;
    let k = key(g, p);
    {
        let memo = ai.caravans.lock().unwrap();
        if let Some((mk, m)) = memo.by_player.get(&p) {
            if *mk == k {
                if let Some(v) = m.get(&c) {
                    return v.clone();
                }
            }
        }
    }
    let team = g.players[p].team;
    let all = g.route_offers(c);
    let skipped = all.iter().filter(|o| threatened(g, team, o)).count();
    if skipped > 0 {
        g.tel_decision(p, "caravan", "offer_skipped", "patrolled_sea", skipped as i64, String::new);
    }
    let kept: Vec<RouteOffer> = all.into_iter().filter(|o| !threatened(g, team, o)).collect();
    let mut memo = ai.caravans.lock().unwrap();
    let entry = memo.by_player.entry(p).or_insert_with(|| (k.clone(), BTreeMap::new()));
    if entry.0 != k {
        *entry = (k, BTreeMap::new());
    }
    entry.1.insert(c, kept.clone());
    kept
}

// ----------------------------------------------------------------------------
// Worth
// ----------------------------------------------------------------------------

/// What `offer` would pay `p` a turn, in hundredths (module comment).
pub fn worth(offer: &RouteOffer) -> i32 {
    offer.owner_pay_x100 + if offer.foreign { 0 } else { offer.dest_pay_x100 }
}

/// What route `r` pays its owner a turn now, in hundredths, the destination's share included when
/// it is the owner's. Closed: 0 once closed [`CLOSED_TURNS`] turns or more, or at once when closed
/// by war with the destination's owner; before that what it paid open (its growth, the plot
/// distance as its length: a closed route keeps no path). Before its first caravan arrives, what it
/// will pay then.
pub fn route_pays(g: &Game, r: RouteId) -> i32 {
    let route = &g.routes[r];
    if !g.cities.contains(route.origin) || !g.cities.contains(route.destination) {
        return 0;
    }
    let domestic = g.cities[route.destination].owner == route.owner;
    let share = |total: i32| total + if domestic { total * g.d.defines.trade_dest_percent / 100 } else { 0 };
    if !route.is_open() {
        if matches!(route.closed, Some(RouteRefusal::AtWar(_))) || g.game_turn() - route.closed_since >= CLOSED_TURNS {
            return 0;
        }
        let (o, d) = (&g.cities[route.origin], &g.cities[route.destination]);
        let length = g.plot_distance(o.x, o.y, d.x, d.y);
        return share(g.route_pay_total_x100(route.owner, route.origin, route.destination, length, false, route.growth));
    }
    if route.arrived {
        return route.owner_pay_x100() + if domestic { route.dest_pay_x100 } else { 0 };
    }
    let water = route.path.iter().any(|&q| g.plot_is_water(q));
    share(g.route_pay_total_x100(route.owner, route.origin, route.destination, route.length, water, route.growth))
}

/// What the open routes between `p` and team `other` pay `p` a turn, in hundredths: its own to their
/// cities ([`route_pays`]), and its cities' share of theirs. War, or the end of open borders, closes them.
pub fn trade_with_x100(g: &Game, p: PlayerId, other: TeamId) -> i64 {
    g.routes
        .iter()
        .filter(|(_, r)| r.is_open() && g.cities.contains(r.destination))
        .map(|(id, r)| {
            let dest = g.cities[r.destination].owner;
            if r.owner == p && g.players[dest].team == other {
                route_pays(g, id) as i64
            } else if dest == p && g.players[r.owner].team == other {
                r.dest_pay_x100 as i64
            } else {
                0
            }
        })
        .sum()
}

/// [`trade_with_x100`] as a percent of `p`'s commerce, 0 to 100.
pub fn trade_share_pct(g: &Game, p: PlayerId, other: TeamId) -> i64 {
    let trade = trade_with_x100(g, p, other);
    if trade == 0 {
        return 0;
    }
    let commerce: i64 = g.players[p].cities.iter().map(|&c| g.city_yield_rate(c, YieldType::YIELD_COMMERCE) as i64).sum();
    (trade / commerce.max(1)).min(100)
}

/// Our least-paying route (ties: the lower id) and what it pays.
pub fn least_route(g: &Game, p: PlayerId) -> Option<(RouteId, i32)> {
    g.player_routes(p).into_iter().map(|r| (r, route_pays(g, r))).min_by_key(|&(r, pay)| (pay, r))
}

/// What one route of `p` is worth a turn, in hundredths: the mean of its open routes' pay
/// ([`route_pays`]), [`DEFAULT_ROUTE_X100`] with none. For the value functions: no path search.
pub fn route_worth_x100(g: &Game, p: PlayerId) -> i32 {
    let pays: Vec<i32> = g.player_routes(p).into_iter().filter(|&r| g.routes[r].is_open()).map(|r| route_pays(g, r)).collect();
    if pays.is_empty() {
        DEFAULT_ROUTE_X100
    } else {
        (pays.iter().sum::<i32>() / pays.len() as i32).max(1)
    }
}

// ----------------------------------------------------------------------------
// Cargo (docs/TRADE.md, section 5)
// ----------------------------------------------------------------------------

/// A cargo the AI would load: the resource, its class and the premium it would earn (percent).
pub type Cargo = (BonusType, CargoClass, i32);

/// Whether `p` may send a strategic or mana resource to `rec`: its vassal or master, or a team at
/// war with a civilization we are at war with (the barbarians do not count).
fn strategic_ok(g: &Game, p: PlayerId, rec: PlayerId) -> bool {
    let (team, rt) = (g.players[p].team, g.players[rec].team);
    if g.teams[team].vassal[rt] || g.teams[rt].vassal[team] {
        return true;
    }
    g.team_ids().any(|t| t != team && t != rt && g.team_is_alive(t) && !g.team_is_barbarian(t) && g.at_war(team, t) && g.at_war(rt, t))
}

/// The cargos `p` loads on a route from `origin` to foreign `dest` (module comment): luxuries of
/// which it has a spare copy (never an only copy), the highest premium first (ties: the lower
/// resource), the two caravans different; a strategic or mana resource the same way only to a
/// recipient [`strategic_ok`] accepts. None on a domestic route.
pub fn choose_cargo(g: &Game, p: PlayerId, origin: CityId, dest: CityId) -> [Option<Cargo>; CARAVAN_SLOTS] {
    if !g.cities.contains(dest) || g.cities[dest].owner == p {
        return [None; CARAVAN_SLOTS];
    }
    let rec = g.cities[dest].owner;
    let strategic = strategic_ok(g, p, rec);
    let opts = g.route_cargo_options(p, origin, dest, None);
    pick_cargo(opts, strategic)
}

/// The cargos of [`choose_cargo`] among `opts`.
fn pick_cargo(opts: Vec<CargoOption>, strategic: bool) -> [Option<Cargo>; CARAVAN_SLOTS] {
    let mut out = [None; CARAVAN_SLOTS];
    let mut opts: Vec<Cargo> = opts
        .into_iter()
        .filter(|o| !o.only_copy && o.free_copies > 0 && (o.class == CargoClass::Luxury || strategic))
        .map(|o| (o.bonus, o.class, o.premium_percent))
        .collect();
    opts.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    for (i, c) in opts.into_iter().take(CARAVAN_SLOTS).enumerate() {
        out[i] = Some(c);
    }
    out
}

/// What `cargo` adds to a route paying its owner `owner_pay_x100` (both halves): each loaded
/// caravan's half x its premium / 100.
pub fn cargo_worth(owner_pay_x100: i32, cargo: &[Option<Cargo>; CARAVAN_SLOTS]) -> i32 {
    let halves = [owner_pay_x100 - owner_pay_x100 / 2, owner_pay_x100 / 2];
    (0..CARAVAN_SLOTS).map(|i| cargo[i].map_or(0, |c| halves[i] * c.2 / 100)).sum()
}

/// The open foreign route of `p`, from an origin `keep` accepts, that gains most a turn (hundredths) by a
/// refit (docs/TRADE.md, 5), and its new cargo: the premiums of what [`choose_cargo`] would load now over
/// those of what it carries. `None` when none gains.
pub fn best_refit(g: &Game, p: PlayerId, keep: &dyn Fn(CityId) -> bool) -> Option<(RouteId, i32, [Option<Cargo>; CARAVAN_SLOTS])> {
    let mut best: Option<(RouteId, i32, [Option<Cargo>; CARAVAN_SLOTS])> = None;
    for r in g.player_routes(p) {
        let route = &g.routes[r];
        if !route.is_open() || !g.cities.contains(route.origin) || !g.cities.contains(route.destination) || g.cities[route.destination].owner == p || g.cities[route.origin].owner != p {
            continue;
        }
        let opts = g.route_cargo_options(p, route.origin, route.destination, Some(r));
        // (What it carries and may not be loaded again now earns nothing.)
        let carried = route.slots.each_ref().map(|s| s.cargo.and_then(|b| opts.iter().find(|o| o.bonus == b)).map(|o| (o.bonus, o.class, o.premium_percent)));
        let cargo = pick_cargo(opts, strategic_ok(g, p, g.cities[route.destination].owner));
        let water = route.path.iter().any(|&q| g.plot_is_water(q));
        let pay = g.route_pay_total_x100(p, route.origin, route.destination, route.length, water, route.growth);
        let gain = cargo_worth(pay, &cargo) - cargo_worth(pay, &carried);
        if gain > best.as_ref().map_or(0, |b| b.1) && keep(route.origin) {
            best = Some((r, gain, cargo));
        }
    }
    best
}

/// The largest premium a cargo earns (percent): the bound [`best_of`] prunes with.
fn max_premium(g: &Game) -> i32 {
    g.d.defines.trade_cargo_new_percent.max(g.d.defines.trade_cargo_percent).max(0)
}

/// Whether `worth` repays a Caravan of `cost` hammers within [`REPAY_TURNS`] turns, counted at
/// the game's speed: a slower game trains for more hammers and lasts as many more turns, so the
/// turns scale with the speed's `train_percent` (on Marathon no route repaid a Caravan otherwise).
pub fn repays(g: &Game, worth: i32, cost: i32, within: i32) -> bool {
    let turns = within as i64 * g.d.game_speeds[g.game_speed_type()].train_percent.max(1) as i64 / 100;
    worth as i64 * turns >= cost as i64 * 100
}

/// The best offer of city `c` that links no pair of `taken` again, its cargo counted (ties: the
/// lower destination id), with its worth and cargo. A foreign offer's cargo is chosen only while its worth with the largest premium on
/// both halves could still beat the best so far.
fn best_of(ai: &Ai, g: &Game, c: CityId, taken: &[Plan]) -> Option<(RouteOffer, i32, [Option<Cargo>; CARAVAN_SLOTS])> {
    let p = g.cities[c].owner;
    let mut all = offers(ai, g, c);
    all.retain(|o| !linked(taken, c, o.destination));
    let top = max_premium(g);
    let bound = |o: &RouteOffer| worth(o) + if o.foreign { o.owner_pay_x100 * top / 100 } else { 0 };
    all.sort_by(|a, b| bound(b).cmp(&bound(a)).then(a.destination.cmp(&b.destination)));
    let mut best: Option<(RouteOffer, i32, [Option<Cargo>; CARAVAN_SLOTS])> = None;
    for o in all {
        if best.as_ref().is_some_and(|b| bound(&o) < b.1) {
            break;
        }
        let cargo = if o.foreign { choose_cargo(g, p, c, o.destination) } else { [None; CARAVAN_SLOTS] };
        let w = worth(&o) + cargo_worth(o.owner_pay_x100, &cargo);
        if best.as_ref().is_none_or(|b| w > b.1 || w == b.1 && o.destination < b.0.destination) {
            best = Some((o, w, cargo));
        }
    }
    best
}

/// A plan for a Caravan: establish `offer` from `origin`, dissolving `replaces` first; or, with `refits`,
/// load `cargo` on that route of ours, `offer` being the route as it runs.
#[derive(Clone, Debug)]
pub struct Plan {
    pub origin: CityId,
    pub offer: RouteOffer,
    /// Its worth, the cargo's premium included.
    pub worth: i32,
    pub cargo: [Option<Cargo>; CARAVAN_SLOTS],
    pub replaces: Option<RouteId>,
    pub refits: Option<RouteId>,
}

/// Whether city `c` could be the origin of one more route of its owner once route `r` is
/// dissolved (`Game::city_origin_refusal` with `r` left out). Never while its owner has more routes
/// than its limit (a civic or building that gave one is gone; the routes stay): one less leaves no
/// route free, and the paying route would be dissolved for nothing.
fn origin_after_dissolving(g: &Game, c: CityId, r: RouteId) -> bool {
    let p = g.cities[c].owner;
    if g.cities[c].outpost || g.player_routes_used(p) > g.player_route_limit(p) + g.player_coastal_route_extra(p) {
        return false;
    }
    let old = g.routes[r].origin;
    let freed = i32::from(old == c);
    if g.city_origin_used(c) - freed >= g.city_origin_limit(c) {
        return false;
    }
    if !g.city_is_route_coastal(c) {
        let inland = g.player_routes(p).into_iter().filter(|&o| !(g.cities.contains(g.routes[o].origin) && g.city_is_route_coastal(g.routes[o].origin))).count() as i32;
        let freed_inland = i32::from(!(g.cities.contains(old) && g.city_is_route_coastal(old)));
        if inland - freed_inland >= g.player_route_limit(p) {
            return false;
        }
    }
    true
}

/// Are `a` and `b` the two ends of one of `plans`? (Two cities are linked once, either way.)
fn linked(plans: &[Plan], a: CityId, b: CityId) -> bool {
    plans.iter().any(|x| (x.origin, x.offer.destination) == (a, b) || (x.origin, x.offer.destination) == (b, a))
}

/// The plans of `p` now (module comment), among origins `keep` accepts, best first: with routes
/// free, one for each (as many as there are origins and pairs of cities for), as if each were
/// established before the next is chosen; with none, the replacement worth making or the refit ([`best_refit`]), whichever gains
/// more, if any. The
/// worth test against the Caravan's cost is the caller's.
pub fn plans(ai: &Ai, g: &Game, p: PlayerId, keep: &dyn Fn(CityId) -> bool) -> Vec<Plan> {
    // (`keep` may search a path: it is asked after the cheap tests.)
    let mut cities: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| g.cities.contains(c)).collect();
    cities.sort();
    let base = g.player_route_limit(p);
    let free = base + g.player_coastal_route_extra(p) - g.player_routes_used(p);
    let mut out: Vec<Plan> = Vec::new();
    if free > 0 {
        cities.retain(|&c| g.city_origin_refusal(c).is_none() && keep(c));
        let inland_free = base - g.player_routes(p).into_iter().filter(|&r| !(g.cities.contains(g.routes[r].origin) && g.city_is_route_coastal(g.routes[r].origin))).count() as i32;
        while (out.len() as i32) < free {
            let inland = out.iter().filter(|x| !g.city_is_route_coastal(x.origin)).count() as i32;
            let mut best: Option<Plan> = None;
            for &c in &cities {
                let from = out.iter().filter(|x| x.origin == c).count() as i32;
                if g.city_origin_used(c) + from >= g.city_origin_limit(c) || inland >= inland_free && !g.city_is_route_coastal(c) {
                    continue;
                }
                let Some((o, w, cargo)) = best_of(ai, g, c, &out) else { continue };
                if best.as_ref().is_none_or(|b| w > b.worth) {
                    best = Some(Plan { origin: c, offer: o, worth: w, cargo, replaces: None, refits: None });
                }
            }
            let Some(best) = best else { break };
            out.push(best);
        }
        return out;
    }
    let Some((least, pays)) = least_route(g, p) else { return out };
    let mut best: Option<Plan> = None;
    let refit = best_refit(g, p, keep);
    for &c in &cities {
        if !origin_after_dissolving(g, c, least) || !keep(c) {
            continue;
        }
        let Some((o, w, cargo)) = best_of(ai, g, c, &[]) else { continue };
        if w < REPLACE_FACTOR * pays || w <= pays {
            continue;
        }
        if best.as_ref().is_none_or(|b| w > b.worth) {
            best = Some(Plan { origin: c, offer: o, worth: w, cargo, replaces: Some(least), refits: None });
        }
    }
    if let Some((r, gain, cargo)) = refit.filter(|x| best.as_ref().is_none_or(|b| x.1 > b.worth - pays)) {
        let route = &g.routes[r];
        let offer = RouteOffer { destination: route.destination, length: route.length, path: route.path.clone(), owner_pay_x100: route.owner_pay_x100(), dest_pay_x100: route.dest_pay_x100, foreign: true, seas: Vec::new() };
        best = Some(Plan { origin: route.origin, offer, worth: gain, cargo, replaces: None, refits: Some(r) });
    }
    out.extend(best);
    out
}

/// [`plans`] over all of `p`'s cities, kept for the turn while nothing the offers depend on changed
/// (the memo's key): the Caravans that decide in a turn share it.
pub fn plan_all(ai: &Ai, g: &Game, p: PlayerId) -> Vec<Plan> {
    let k = key(g, p);
    if let Some((mk, pl)) = ai.caravans.lock().unwrap().plans.get(&p) {
        if *mk == k {
            return pl.clone();
        }
    }
    let pl = plans(ai, g, p, &|_| true);
    ai.caravans.lock().unwrap().plans.insert(p, (k, pl.clone()));
    pl
}

// ----------------------------------------------------------------------------
// Production
// ----------------------------------------------------------------------------

/// Our Caravans with no route alive, and in training.
pub fn idle_caravans(g: &Game, p: PlayerId) -> (Vec<UnitId>, i32) {
    let alive: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&u| g.unit_is_caravan(u) && !g.unit_in_route(u)).collect();
    let Some(t) = g.caravan_unit_type() else { return (alive, 0) };
    let training = g.players[p]
        .cities
        .iter()
        .filter(|&&c| g.cities.contains(c))
        .flat_map(|&c| g.cities[c].order_queue.iter())
        .filter(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == t.i() as i32)
        .count() as i32;
    (alive, training)
}

/// Whether city `c` of `p` is safe enough to train a Caravan: a defender in it (a governed city
/// without one drops the empire order for its garrison) and the threat near it at most half its
/// garrison's defence (`production::decide`'s `safe`). A Caravan done within [`QUICK_TRAIN_TURNS`]
/// turns, whose route repays quickly (`quick`), is trained under any threat that does not take the
/// order off again (`oracle::garrison_endangered`).
fn safe(g: &Game, p: PlayerId, c: CityId, t: UnitType, quick: bool) -> bool {
    let plot = g.city_plot(c);
    let (n, defense, soldiers) = crate::production::garrison(g, p, plot);
    let threat = crate::production::local_threat(g, p, plot, 3);
    n > 0 && (threat * 2 <= defense || quick && !crate::oracle::garrison_endangered(n, defense, soldiers, threat) && g.city_production_turns_left_unit(c, t, 0) <= QUICK_TRAIN_TURNS)
}

/// Was a Caravan begun in a city of `p` that trains none now: the order was taken off for the garrison
/// (`governor::yield_to_defense`), and what was put into it stays in the city?
fn caravan_interrupted(g: &Game, p: PlayerId, t: UnitType) -> bool {
    g.players[p].cities.iter().any(|&c| g.cities.contains(c) && g.cities[c].unit_production[t] > 0 && !trains_caravan(g, c, t))
}

/// Has city `c` a Caravan (type `t`) in its queue?
fn trains_caravan(g: &Game, c: CityId, t: UnitType) -> bool {
    g.cities[c].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == t.i() as i32)
}

/// Where `p` trains Caravans now, and for what plans (module comment): on a plan turn
/// ([`plan_turn`]), or on any turn while a Caravan begun waits half trained in a city that gave way to
/// its garrison ([`caravan_interrupted`]), one for each route free that no Caravan alive or in training claims (those take
/// the best plans), with a plan that repays it; with none free, none alive and none in training, a
/// replacement's. The first in training is asked for within [`REPAY_TURNS`], one beside it or from an
/// only city within [`QUICK_REPAY_TURNS`]. Each in the plan's origin, else (it cannot train one, is
/// unsafe, trains one already, or has a ritual in progress) in the nearest city of its landmass
/// within [`STAND_IN_DIST`] plots that can: a city trains one at a time.
pub fn ask(ai: &Ai, g: &Game, p: PlayerId) -> Vec<(CityId, Plan)> {
    let mut out: Vec<(CityId, Plan)> = Vec::new();
    let Some(t) = g.caravan_unit_type() else { return out };
    // (Nothing to plan before its technology: a plan costs path searches.)
    let known = g.team_is_has_tech(g.players[p].team, g.d.units[t].prereq_and_tech);
    if g.player_is_barbarian(p) || !known || !plan_turn(g, p) && !caravan_interrupted(g, p, t) {
        return out;
    }
    let (alive, training) = idle_caravans(g, p);
    let claimed = alive.len() + training as usize;
    let limit = g.player_route_limit(p) + g.player_coastal_route_extra(p);
    let free = limit - g.player_routes_used(p);
    if limit <= 0 || claimed as i32 >= free.max(1) {
        return out;
    }
    let cost = g.player_get_production_needed_unit(p, t);
    // Why city `c` does not train one now.
    // (A ritual in progress would lose its production behind the Caravan, or refuse the empire order.)
    let refusal = |c: CityId, quick: bool| {
        if trains_caravan(g, c, t) {
            Some("training")
        } else if !g.city_can_train(c, t, false, false, false, false) {
            Some("cannot_train")
        } else if g.city_ritual_in_progress(c).is_some() {
            Some("ritual")
        } else if !safe(g, p, c, t, quick) {
            Some("unsafe")
        } else {
            None
        }
    };
    let only_city = g.player_num_real_cities(p) < 2;
    for plan in plan_all(ai, g, p).into_iter().skip(claimed) {
        crate::trace!(g, p, "caravans: origin {} to {} worth {} (cost {}, replaces {:?}, cargo {:?})", g.cities[plan.origin].name, g.cities[plan.offer.destination].name, plan.worth, cost, plan.replaces, plan.cargo);
        // (A refit is no route more: it must be quick.)
        let within = if only_city || training > 0 || !out.is_empty() || plan.refits.is_some() { QUICK_REPAY_TURNS } else { REPAY_TURNS };
        // (The plans come best first.)
        if !repays(g, plan.worth, cost, within) {
            break;
        }
        let quick = repays(g, plan.worth, cost, QUICK_REPAY_TURNS);
        let fits = |c: CityId| !out.iter().any(|x| x.0 == c) && refusal(c, quick).is_none();
        let at = if fits(plan.origin) {
            Some(plan.origin)
        } else {
            let (o, area) = (&g.cities[plan.origin], g.map.plots[g.city_plot(plan.origin)].area);
            let mut near: Vec<(i32, CityId)> = g.players[p]
                .cities
                .iter()
                .copied()
                .filter(|&c| c != plan.origin && g.cities.contains(c) && g.map.plots[g.city_plot(c)].area == area)
                .map(|c| (g.plot_distance(o.x, o.y, g.cities[c].x, g.cities[c].y), c))
                .filter(|&(d, _)| d <= STAND_IN_DIST)
                .collect();
            near.sort();
            near.into_iter().map(|(_, c)| c).find(|&c| fits(c))
        };
        match at {
            Some(c) => out.push((c, plan)),
            None => {
                // (Nor could a city near it.)
                let why = refusal(plan.origin, quick).unwrap_or("training");
                crate::trace!(g, p, "caravans: no city trains it; {} refuses: {}", g.cities[plan.origin].name, why);
                g.tel_decision(p, "caravan", "no_city", why, 0, String::new);
            }
        }
    }
    out
}

/// Once a turn (module comment): each Caravan [`ask`] names is put first in its city's queue (an
/// empire order in a governed city); the build it interrupts keeps its production.
pub fn turn(ai: &Ai, g: &mut Game, p: PlayerId) {
    let Some(t) = g.caravan_unit_type() else { return };
    for (c, plan) in ask(ai, g, p) {
        let choice = Choice::Train(t, UnitAIType::UNITAI_UNKNOWN);
        let placed = if g.city_is_governed(c) {
            crate::governor::place(g, c, choice, "caravan", crate::production_alloc::Writer::Caravan)
        } else {
            crate::production_alloc::push(g, crate::production_alloc::Writer::Caravan, c, OrderType::ORDER_TRAIN, t.i() as i32, UnitAIType::UNITAI_UNKNOWN.i() as i32, false, false, false, false);
            g.cities[c].order_queue.iter().any(|o| o.order_type == OrderType::ORDER_TRAIN && o.data1 == t.i() as i32)
        };
        crate::trace!(g, p, "caravans: {} at {:?} trains a Caravan ({})", g.cities[c].name, (g.cities[c].x, g.cities[c].y), if placed { "placed" } else { "refused" });
        if placed {
            g.tel_decision(p, "caravan", if plan.replaces.is_some() { "ask_replace" } else if plan.refits.is_some() { "ask_refit" } else { "ask" }, if plan.offer.foreign { "foreign" } else { "domestic" }, plan.worth as i64, String::new);
        } else {
            g.tel_decision(p, "caravan", "ask_refused", if g.city_is_governed(c) { "governed" } else { "own" }, 0, String::new);
        }
    }
}

/// What the first routes of `p` would pay it a turn (hundredths) and the hammers of their
/// Caravans, before it can train any: the best pairs of its own cities on a landmass, or of one of
/// them and a foreign city there that it knows, of a civilization it may trade with now (open borders), as many as its
/// limit, each city an origin once and each pair linked once. Estimated by plot distance
/// (`Game::route_pay_total_x100`: no path search); a foreign route's cargo and the destination's share,
/// which is not ours, are left out. `None` without a pair.
pub fn first_routes(g: &Game, p: PlayerId) -> Option<(i32, i32)> {
    let t = g.caravan_unit_type()?;
    let team = g.players[p].team;
    let known = |q: PlayerId| -> Vec<CityId> {
        let mut cities: Vec<CityId> = g.players[q].cities.iter().copied().filter(|&c| g.cities.contains(c) && !g.cities[c].outpost && (q == p || g.city_is_revealed(c, team, false))).collect();
        cities.sort();
        cities
    };
    let cities = known(p);
    let foreign: Vec<CityId> = g.player_ids().filter(|&q| q != p && g.players[q].alive && !g.player_is_barbarian(q) && g.player_can_have_trade_routes_with(p, q) && g.player_can_have_trade_routes_with(q, p)).flat_map(|q| known(q)).collect();
    let area = |c: CityId| g.map.plots[g.city_plot(c)].area;
    let total_pay = |a: CityId, b: CityId| {
        let length = g.plot_distance(g.cities[a].x, g.cities[a].y, g.cities[b].x, g.cities[b].y);
        g.route_pay_total_x100(p, a, b, length, false, 0)
    };
    // Each pair with the cities of it that may be its origin (either end of two of ours).
    let mut pairs: Vec<(i32, CityId, CityId, Option<CityId>)> = Vec::new();
    for (i, &a) in cities.iter().enumerate() {
        for &b in cities[i + 1..].iter().filter(|&&b| area(b) == area(a)) {
            let pay = total_pay(a, b);
            pairs.push((pay + pay * g.d.defines.trade_dest_percent / 100, a, b, Some(b)));
        }
        for &b in foreign.iter().filter(|&&b| area(b) == area(a)) {
            pairs.push((total_pay(a, b), a, b, None));
        }
    }
    pairs.sort_by_key(|&(pay, a, b, _)| (std::cmp::Reverse(pay), a, b));
    let mut origins: Vec<CityId> = Vec::new();
    let mut total = 0;
    for (pay, a, _, b) in pairs {
        if origins.len() as i32 >= g.player_route_limit(p) {
            break;
        }
        if let Some(o) = [Some(a), b].into_iter().flatten().find(|c| !origins.contains(c)) {
            origins.push(o);
            total += pay;
        }
    }
    let n = origins.len() as i32;
    (n > 0).then(|| (total, n * g.player_get_production_needed_unit(p, t)))
}

// ----------------------------------------------------------------------------
// The Caravan with no route
// ----------------------------------------------------------------------------

/// Whether this is a turn on which player `p` looks for a plan: once every [`FREE_EVERY`] turns
/// with a route free, every [`REPLACE_EVERY`] with none (staggered by player id).
pub fn plan_turn(g: &Game, p: PlayerId) -> bool {
    let free = g.player_routes_used(p) < g.player_route_limit(p) + g.player_coastal_route_extra(p);
    (g.game_turn() + p.0 as i32) % if free { FREE_EVERY } else { REPLACE_EVERY } == 0
}

/// Whether `u` is a Caravan of ours with no route whose orders are re-planned this turn: on its
/// owner's plan turns ([`plan_turn`]; between them it keeps walking where it was sent), and on any
/// turn it can establish a route where it stands.
pub fn replans(g: &Game, u: UnitId) -> bool {
    g.unit_is_caravan(u) && !g.unit_in_route(u) && (plan_turn(g, g.units[u].owner) || g.unit_can_establish_route(u))
}

/// A Caravan of ours with no route (module comment). False if `u` is none; true: its turn is
/// decided.
pub fn caravan(ai: &Ai, g: &mut Game, v: &View, grp: GroupId, u: UnitId) -> bool {
    if v.barbarian || !g.units.contains(u) || !g.unit_is_caravan(u) || g.unit_in_route(u) {
        return false;
    }
    let p = v.p;
    let here = g.unit_plot(u);
    // Between plan turns it waits (one that walks goes on where it was sent), unless it stands in a
    // city of ours that may be an origin (`replans`).
    if !replans(g, u) {
        skip(g, grp);
        return true;
    }
    let area = g.map.plots[here].area;
    let on_land = |c: CityId| g.map.plots[g.city_plot(c)].area == area;
    // (An origin the Caravan can walk to: the route's path may cross land the unit may not enter.)
    let reachable = |c: CityId| on_land(c) && (g.city_plot(c) == here || g.group_find_path(grp, here, g.city_plot(c), 0).is_some());
    let cost = g.caravan_unit_type().map_or(0, |t| g.player_get_production_needed_unit(p, t));
    // Of the plans that repay it, the one from here, if any; else the best whose origin has no Caravan
    // waiting and that it can walk to.
    let all = plan_all(ai, g, p);
    let waiting: Vec<PlotIdx> = idle_caravans(g, p).0.into_iter().filter(|&o| o != u).map(|o| g.unit_plot(o)).collect();
    let taken = |c: CityId| waiting.contains(&g.city_plot(c));
    let pays = |pl: &Plan| repays(g, pl.worth, cost, REPAY_TURNS);
    let paying: Vec<&Plan> = all.iter().filter(|pl| pays(pl)).collect();
    let plan = paying.iter().find(|pl| g.city_plot(pl.origin) == here).or_else(|| paying.iter().find(|pl| !taken(pl.origin) && reachable(pl.origin))).map(|&pl| pl.clone());
    // (With a route free, the plans among fewer origins are worth no more than these: none to look for
    // when none repays.)
    let better = !paying.is_empty() || all.iter().any(|pl| pl.replaces.is_some() || pl.refits.is_some());
    let plan = plan.or_else(|| if better { plans(ai, g, p, &reachable).into_iter().next().filter(pays) } else { None });
    let Some(plan) = plan else {
        crate::trace!(g, p, "caravan {:?} at {:?} waits: no plan it repays and walks to", u, g.map.xy(here));
        // Nothing worth a route: wait in the nearest city of ours it has a way to, deciding again
        // each turn.
        let in_ours = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
        if !in_ours {
            if let Some((q, flags)) = crate::units::city_with_a_way(g, grp, here) {
                move_to(g, grp, q, flags);
            }
        }
        if alive(g, grp) && g.group_ready_to_move(grp, true) {
            skip(g, grp);
        }
        return true;
    };
    let origin_plot = g.city_plot(plan.origin);
    if here != origin_plot {
        crate::trace!(g, p, "caravan {:?} at {:?} walks to {} at {:?} for {}", u, g.map.xy(here), g.cities[plan.origin].name, g.map.xy(origin_plot), g.cities[plan.offer.destination].name);
        move_to(g, grp, origin_plot, 0);
        if alive(g, grp) && g.units.contains(u) && g.group_ready_to_move(grp, true) {
            skip(g, grp);
        }
        return true;
    }
    if let Some(r) = plan.refits {
        let bonuses = plan.cargo.map(|c| c.map(|c| c.0));
        match g.unit_refit_route(u, r, bonuses) {
            Ok(()) => {
                crate::trace!(g, p, "caravan {:?} refits {} to {} (gains {}, cargo {:?})", u, g.cities[plan.origin].name, g.cities[plan.offer.destination].name, plan.worth, bonuses);
                g.tel_decision(p, "caravan", "refit", "foreign", plan.worth as i64, String::new);
                for c in plan.cargo.iter().flatten() {
                    g.tel_decision(p, "caravan", "cargo", cargo_key(g, c), c.2 as i64, String::new);
                }
            }
            Err(why) => {
                g.tel_decision(p, "caravan", "refit_failed", why.key(), 0, String::new);
                if alive(g, grp) && g.group_ready_to_move(grp, true) {
                    skip(g, grp);
                }
            }
        }
        return true;
    }
    let foreign = plan.offer.foreign;
    if let Some(r) = plan.replaces {
        // The origin and the destination must still pass with the route gone (the limits, the path, the
        // borders).
        if !origin_after_dissolving(g, plan.origin, r) || g.route_destination_refusal(p, plan.origin, plan.offer.destination).is_some() {
            skip(g, grp);
            return true;
        }
        g.tel_decision(p, "caravan", "replace", if foreign { "foreign" } else { "domestic" }, plan.worth as i64, String::new);
        g.route_dissolve(r);
    }
    // The cargo chosen now (the copies may have changed since the plan); refused, none.
    let cargo = choose_cargo(g, p, plan.origin, plan.offer.destination);
    let bonuses = [cargo[0].map(|c| c.0), cargo[1].map(|c| c.0)];
    let mut done = g.unit_establish_route(u, plan.offer.destination, bonuses);
    let loaded = done.is_ok();
    if matches!(done, Err(RouteRefusal::CargoDomestic | RouteRefusal::CargoNoCopy(_) | RouteRefusal::CargoSame)) {
        done = g.unit_establish_route(u, plan.offer.destination, [None, None]);
    }
    match done {
        Ok(_) => {
            crate::trace!(g, p, "caravan {:?} establishes {} to {} (worth {}, cargo {:?})", u, g.cities[plan.origin].name, g.cities[plan.offer.destination].name, plan.worth, bonuses);
            g.tel_decision(p, "caravan", "establish", if foreign { "foreign" } else { "domestic" }, plan.worth as i64, String::new);
            if loaded {
                for c in cargo.iter().flatten() {
                    g.tel_decision(p, "caravan", "cargo", cargo_key(g, c), c.2 as i64, String::new);
                }
            }
        }
        Err(why) => {
            crate::trace!(g, p, "caravan {:?} could not establish: {:?}", u, why);
            g.tel_decision(p, "caravan", if plan.replaces.is_some() { "replace_failed" } else { "establish_failed" }, why.key(), 0, String::new);
            if alive(g, grp) && g.group_ready_to_move(grp, true) {
                skip(g, grp);
            }
        }
    }
    true
}

/// The telemetry key of a cargo loaded: its class and premium level (`new`: the premium for a
/// resource the recipient lacks; `cargo`: the ordinary one).
fn cargo_key(g: &Game, c: &Cargo) -> &'static str {
    let new = c.2 >= g.d.defines.trade_cargo_new_percent;
    match (c.1, new) {
        (CargoClass::Luxury, true) => "luxury_new",
        (CargoClass::Luxury, false) => "luxury_cargo",
        (CargoClass::Mana, true) => "mana_new",
        (CargoClass::Mana, false) => "mana_cargo",
        (CargoClass::Strategic, true) => "strategic_new",
        (CargoClass::Strategic, false) => "strategic_cargo",
    }
}

// ----------------------------------------------------------------------------
// Raids
// ----------------------------------------------------------------------------

/// The plunder (gold) that killing caravan `e` of a route would give: `TRADE_PLUNDER_TURNS` x
/// its pay, rounded; 0 for a unit in no route.
pub fn plunder(g: &Game, e: UnitId) -> i32 {
    let Some(r) = g.units[e].route.filter(|&r| g.routes.contains(r)) else { return 0 };
    let pay = g.routes[r].slots.iter().find(|s| s.unit == Some(e)).map_or(0, |s| s.pay_x100);
    ffh_core::trade::round_x100(g.d.defines.trade_plunder_turns * pay).max(0)
}

/// Whether plot `q` holds, as `team` (of player `p`) sees it, a caravan of a route of
/// a team at war with ours. Returns the caravan with the most plunder.
pub fn caravan_on(g: &Game, p: PlayerId, q: PlotIdx) -> Option<UnitId> {
    let team = g.players[p].team;
    if !g.plot_is_visible(q, team) {
        return None;
    }
    g.map.plots[q]
        .units
        .iter()
        .copied()
        .filter(|&e| g.unit_in_route(e) && !g.unit_is_invisible(e, team, false))
        .filter(|&e| g.at_war(team, g.unit_get_team(e)))
        .max_by_key(|&e| (plunder(g, e), std::cmp::Reverse(e)))
}

/// Records an attack of ours on a plot holding a caravan (telemetry `caravan.attack`).
pub fn note_attack(g: &Game, p: PlayerId, q: PlotIdx) {
    if let Some(e) = g.map.plots[q].units.iter().copied().find(|&e| g.unit_in_route(e)) {
        g.tel_decision(p, "caravan", "attack", "war", plunder(g, e) as i64, String::new);
    }
}

// ----------------------------------------------------------------------------
// Open borders
// ----------------------------------------------------------------------------

/// Why open borders between `p` and `other` would bring `p` routes (module comment), as `p`
/// decides it, `None` when they would not: `"own"`, a route of ours to one of their cities would
/// pay us more than our best domestic pair (with a route free) or our least-paying route (with
/// none); `"inbound"`, a route of theirs into one of our cities would pay our city at least
/// [`INBOUND_X100`] a turn (the destination's share: commerce for nothing). Estimated by plot
/// distance as the length, over land, at growth 0 (`Game::route_pay_total_x100`; no path search).
/// `"army"`, no route but a way: our field armies reach the war's enemy only through their land
/// (`campaign::passage_wanted`).
/// Never with the team we prepare a war on or our worst enemy.
pub fn open_borders_why(g: &Game, p: PlayerId, other: PlayerId) -> Option<&'static str> {
    let (team, ot) = (g.players[p].team, g.players[other].team);
    if team == ot || g.player_is_barbarian(p) || g.player_is_barbarian(other) || crate::diplomacy::preparing_target(g, team) == Some(ot) || g.teams[team].ai_worst_enemy == Some(ot) {
        return None;
    }
    let cities_of = |q: PlayerId, seen_by: TeamId| -> Vec<CityId> { g.players[q].cities.iter().copied().filter(|&c| g.cities.contains(c) && !g.cities[c].outpost && (g.players[q].team == seen_by || g.city_is_revealed(c, seen_by, false))).collect() };
    let ours = cities_of(p, team);
    let theirs = cities_of(other, team);
    let dist = |a: CityId, b: CityId| g.plot_distance(g.cities[a].x, g.cities[a].y, g.cities[b].x, g.cities[b].y);
    let pct = g.d.defines.trade_dest_percent;
    if own_reason(g, p, &ours, &theirs, &dist) {
        return Some("own");
    }
    // Theirs into ours: what our city would get, by the best pair of their routes' limits.
    if g.player_route_limit(other) + g.player_coastal_route_extra(other) > 0 {
        let inbound = theirs.iter().flat_map(|&a| ours.iter().map(move |&b| (a, b))).map(|(a, b)| g.route_pay_total_x100(other, a, b, dist(a, b), false, 0) * pct / 100).max().unwrap_or(0);
        if inbound >= INBOUND_X100 {
            return Some("inbound");
        }
    }
    crate::campaign::passage_wanted(g, p, other).then_some("army")
}

/// The "own" side of [`open_borders_why`].
fn own_reason(g: &Game, p: PlayerId, ours: &[CityId], theirs: &[CityId], dist: &dyn Fn(CityId, CityId) -> i32) -> bool {
    let limit = g.player_route_limit(p) + g.player_coastal_route_extra(p);
    if limit <= 0 {
        return false;
    }
    let foreign = ours.iter().flat_map(|&a| theirs.iter().map(move |&b| (a, b))).map(|(a, b)| g.route_pay_total_x100(p, a, b, dist(a, b), false, 0)).max().unwrap_or(0);
    if foreign <= 0 {
        return false;
    }
    let bar = if g.player_routes_used(p) < limit {
        let pct = g.d.defines.trade_dest_percent;
        let routes = g.player_routes(p);
        let linked = |a: CityId, b: CityId| routes.iter().any(|&r| (g.routes[r].origin, g.routes[r].destination) == (a, b) || (g.routes[r].origin, g.routes[r].destination) == (b, a));
        ours.iter()
            .flat_map(|&a| ours.iter().map(move |&b| (a, b)))
            .filter(|&(a, b)| a != b && !linked(a, b))
            .map(|(a, b)| {
                let t = g.route_pay_total_x100(p, a, b, dist(a, b), false, 0);
                t + t * pct / 100
            })
            .max()
            .unwrap_or(0)
    } else {
        least_route(g, p).map_or(0, |(_, pay)| pay)
    };
    foreign > bar
}

/// Whether [`open_borders_why`] gives a reason.
pub fn open_borders_reason(g: &Game, p: PlayerId, other: PlayerId) -> bool {
    open_borders_why(g, p, other).is_some()
}

/// The attitude step a trade-route reason is worth toward open borders, on `diplomacy::relation`'s
/// scale (where 2 is a step).
pub const OPEN_BORDERS_STEP: i32 = 2;

// ----------------------------------------------------------------------------
// What the data's route keys are worth
// ----------------------------------------------------------------------------

/// What building `info` is worth in city `c` for routes, on `production::building_value`'s scale
/// (70 a commerce, as any lasting commerce there): the routes its `trade_routes` open
/// ([`opened_routes`]) and its `coastal_trade_routes` (more routes of the player from its coastal cities) at what one of our
/// routes pays ([`route_worth_x100`]); `trade_route_modifier` as its percent of the pay of the routes from
/// this city (one such route when it has none).
pub fn building_value(g: &Game, c: CityId, info: &BuildingInfo) -> i32 {
    let p = g.cities[c].owner;
    let worth = route_worth_x100(g, p);
    let commerce = crate::valuation::BUILDING_COMMERCE_POINTS;
    let mut v = (opened_routes(g, c, info.trade_routes) + info.coastal_trade_routes) * worth * commerce / 100;
    if info.trade_route_modifier != 0 {
        let from: i32 = g.city_routes_from(c).into_iter().map(|r| g.routes[r].owner_pay_x100()).sum();
        let base = if from > 0 { from } else { worth };
        v += info.trade_route_modifier * base / 100 * commerce / 100;
    }
    v
}

/// The routes more its owner could have if city `c` could be the origin of `more` more (a
/// building's `trade_routes`, docs/TRADE.md 3.1): of its routes still free, those past the ones its
/// cities can already be the origin of. From a city that is not coastal, a route of
/// `coastal_trade_routes` is not free. None from an outpost.
fn opened_routes(g: &Game, c: CityId, more: i32) -> i32 {
    if more <= 0 || g.cities[c].outpost {
        return 0;
    }
    let p = g.cities[c].owner;
    let base = g.player_route_limit(p);
    let mut free = base + g.player_coastal_route_extra(p) - g.player_routes_used(p);
    if !g.city_is_route_coastal(c) {
        let coastal = |r: RouteId| g.cities.contains(g.routes[r].origin) && g.city_is_route_coastal(g.routes[r].origin);
        let inland = g.player_routes(p).into_iter().filter(|&r| !coastal(r)).count() as i32;
        free = free.min(base - inland);
    }
    let origins: i32 = g.players[p].cities.iter().filter(|&&o| g.cities.contains(o) && !g.cities[o].outpost).map(|&o| (g.city_origin_limit(o) - g.city_origin_used(o)).max(0)).sum();
    (free - origins).min(more).max(0)
}

/// The turns from a route slot freed now to a route paying in it, and between two slots filled
/// one after the other, as `p` fills them ([`ask`]): half the plan-turn period ([`FREE_EVERY`]),
/// the Caravan's training in the quickest of `p`'s cities that may be an origin and can train one,
/// then its first leg at the caravans' pace (`CARAVAN_MOVE` a turn) along the mean path cost of
/// `p`'s routes (a plot without a route cost now at `CARAVAN_COST_LAND`; nothing with no route
/// to read); the next slot half a period and a training later (as if one Caravan trained at a time: more do
/// only when their routes repay quickly, [`ask`]).
/// The walk to the origin is left out. `None` when no such city can train a Caravan.
pub fn route_fill_turns(g: &Game, p: PlayerId) -> Option<(i32, i32)> {
    let t = g.caravan_unit_type()?;
    let train = g.players[p]
        .cities
        .iter()
        .copied()
        .filter(|&c| g.cities.contains(c) && !g.cities[c].outpost && g.city_origin_used(c) < g.city_origin_limit(c) && g.city_can_train(c, t, false, false, false, false))
        .map(|c| g.city_production_turns_left_unit(c, t, 0).max(1))
        .min()?;
    let d = &g.d.defines;
    let team = g.players[p].team;
    let costs: Vec<i32> = g
        .player_routes(p)
        .into_iter()
        .filter(|&r| g.routes[r].path.len() > 1)
        .map(|r| g.routes[r].path[1..].iter().map(|&q| g.plot_route_cost(team, q).unwrap_or(d.caravan_cost_land)).sum())
        .collect();
    let leg = if costs.is_empty() { 0 } else { (costs.iter().sum::<i32>() / costs.len() as i32 + d.caravan_move.max(1) - 1) / d.caravan_move.max(1) };
    let wait = FREE_EVERY / 2;
    Some((wait + train + leg, (wait + train).max(1)))
}

/// The commerce (x100 a turn) a civic's routes are worth to player `p` (Phase 4b, civics): the
/// route slots it adds (`trade_routes`, and `coastal_trade_routes` when `p` has a coastal city)
/// that `p` fills within the horizon (`valuation::horizon`), each at what `p`'s routes pay
/// ([`route_worth_x100`]) for the share of the horizon left once its route pays
/// ([`route_fill_turns`]). The slots fill in order, the free ones first: adopted, the civic's
/// come after the slots free now; held, they are the last of the limit, and dropping it closes
/// only those of them still free (the rules read the limit only when a route is established,
/// docs/TRADE.md 3.1: the routes past the limit without it stay). Only as many slots as `p` has
/// cities that may still be an origin. A no-foreign-trade civic: less the foreign routes it closes,
/// `p`'s own at what they pay and those of others into `p`'s cities at what they pay the city
/// (held, those it keeps closed, which reopen when it is dropped). A route with a teammate, a
/// vassal or a master stays open (`player_can_have_trade_routes_with`).
pub fn civic_route_commerce_x100(g: &Game, p: PlayerId, info: &CivicInfo, held: bool) -> i32 {
    let mut v = 0;
    let has_coast = g.players[p].cities.iter().any(|&c| g.cities.contains(c) && g.city_is_route_coastal(c));
    let k = info.trade_routes + if has_coast { info.coastal_trade_routes } else { 0 };
    if k > 0 {
        let limit = g.player_route_limit(p) + if has_coast { g.player_coastal_route_extra(p) } else { 0 };
        // The civic's slots in fill order: from the routes free without it to those free with it
        // (a route past the limit takes one of them).
        let free = limit - g.player_routes_used(p);
        let (lo, hi) = if held { (free - k, free) } else { (free, free + k) };
        let origins = g.players[p].cities.iter().filter(|&&c| g.cities.contains(c) && !g.cities[c].outpost && g.city_origin_used(c) < g.city_origin_limit(c)).count() as i32;
        let (from, to) = (lo.max(0), hi.max(0).min(origins));
        if from < to {
            if let Some((first, next)) = route_fill_turns(g, p) {
                let (h, worth) = (crate::valuation::horizon(g), route_worth_x100(g, p));
                v += (from..to).map(|i| worth * (h - first - i * next).max(0) / h).sum::<i32>();
            }
        }
    }
    if info.no_foreign_trade {
        let team = g.players[p].team;
        let closes = |q: PlayerId| {
            let t = g.players[q].team;
            t != team && !g.teams[team].vassal[t] && !g.teams[t].vassal[team]
        };
        for (r, route) in g.routes.iter() {
            if !g.cities.contains(route.destination) {
                continue;
            }
            let to = g.cities[route.destination].owner;
            if route.owner == p && closes(to) {
                v -= route_pays(g, r);
            } else if to == p && closes(route.owner) {
                // The destination's share, which `route_pays` leaves out of a foreign route's pay.
                v -= if route.is_open() && route.arrived { route.dest_pay_x100 } else { route_pays(g, r) * g.d.defines.trade_dest_percent / 100 };
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::one_landmass_game;

    /// Player 0 with three cities on the one landmass, at peace and alone (player 1 has none),
    /// knowing Cartography so Caravans can be trained.
    fn three_cities() -> (Game, PlayerId, [CityId; 3]) {
        let mut g = one_landmass_game(31);
        let p = PlayerId(0);
        let team = g.players[p].team;
        let cartography = g.d.t::<TechType>("TECH_CARTOGRAPHY");
        g.team_set_has_tech(team, cartography, true, Some(p), false, false);
        let a = g.player_init_city(p, 3, 5, true, true);
        let b = g.player_init_city(p, 9, 5, true, true);
        let c = g.player_init_city(p, 16, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        let warrior = g.d.t::<UnitType>("UNIT_WARRIOR");
        for &x in &[a, b, c] {
            g.city_set_population(x, 6);
            let (cx, cy) = (g.cities[x].x, g.cities[x].y);
            g.player_init_unit(p, warrior, cx, cy, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        (g, p, [a, b, c])
    }

    fn caravan_at(g: &mut Game, p: PlayerId, c: CityId) -> UnitId {
        let t = g.caravan_unit_type().unwrap();
        let (x, y) = (g.cities[c].x, g.cities[c].y);
        g.player_init_unit(p, t, x, y, Some(UnitAIType::UNITAI_UNKNOWN), None)
    }

    /// A civic's route slots (Foreign Trade's) are worth what a route pays for the share of the
    /// horizon left once a Caravan fills them, in fill order (the free slots first), as many as
    /// cities may still be an origin; held, only its slots still free (dropping it ends no route).
    #[test]
    fn a_civic_route_slot_is_worth_a_route_from_when_it_is_filled() {
        let (mut g, p, cities) = three_cities();
        let d = g.d;
        let ft = &d.civics[d.t::<CivicType>("CIVIC_FOREIGN_TRADE")];
        assert!(ft.trade_routes > 0 && !ft.no_foreign_trade);
        let has_coast = cities.iter().any(|&c| g.city_is_route_coastal(c));
        let k = ft.trade_routes + if has_coast { ft.coastal_trade_routes } else { 0 };
        let h = crate::valuation::horizon(&g);
        let slot = |g: &Game, i: i32| {
            let (first, next) = route_fill_turns(g, p).expect("the cities can train a Caravan");
            assert!(first >= next && next >= 1);
            route_worth_x100(g, p) * (h - first - i * next).max(0) / h
        };
        let limit = g.player_route_limit(p) + g.player_coastal_route_extra(p);
        assert_eq!(limit, 2);
        // The third city has a Caravan all but trained: its slot fills within the horizon.
        let t = g.caravan_unit_type().unwrap();
        let slow = route_fill_turns(&g, p).unwrap();
        g.cities[cities[2]].unit_production[t] = g.city_production_needed_unit(cities[2], t) - 1;
        let quick = route_fill_turns(&g, p).unwrap();
        assert!(quick.0 < slow.0 && quick.0 < h, "{quick:?} {slow:?}");
        // No route yet: the civic's slot comes after the two free ones (the third city's).
        let queued = civic_route_commerce_x100(&g, p, ft, false);
        assert_eq!(queued, slot(&g, 2));
        for (o, d) in [(cities[0], cities[1]), (cities[1], cities[2])] {
            let u = caravan_at(&mut g, p, o);
            g.unit_establish_route(u, d, [None, None]).unwrap();
        }
        // The limit filled, one city (the third) may still be an origin: one slot, filled first.
        let first = civic_route_commerce_x100(&g, p, ft, false);
        assert_eq!(first, slot(&g, 0));
        assert!(first > 0 && first < route_worth_x100(&g, p), "a slot pays only once filled");
        assert_eq!(civic_route_commerce_x100(&g, p, ft, true), 0, "held, every slot filled: dropping it ends no route");
        // Held with its slots still free: dropping it closes them.
        g.players[p].trade_routes += ft.trade_routes;
        g.players[p].coastal_trade_routes += ft.coastal_trade_routes;
        assert_eq!(civic_route_commerce_x100(&g, p, ft, true), slot(&g, 0), "the third city's slot, its last origin");
        // A route past the limit (as the civic's slot leaves when it is dropped): held or adopted
        // again, no slot is free and no city may be an origin.
        let u = caravan_at(&mut g, p, cities[2]);
        g.unit_establish_route(u, cities[0], [None, None]).unwrap();
        g.players[p].trade_routes -= ft.trade_routes;
        g.players[p].coastal_trade_routes -= ft.coastal_trade_routes;
        assert_eq!(g.player_routes_used(p), limit + 1);
        assert_eq!(civic_route_commerce_x100(&g, p, ft, true), 0);
        assert_eq!(civic_route_commerce_x100(&g, p, ft, false), 0, "every city is an origin already");
        g.cities[cities[0]].extra_trade_routes += 1;
        assert_eq!(civic_route_commerce_x100(&g, p, ft, false), (k - 1).min(1) * slot(&g, 0));
        // No city can train a Caravan: no slot is filled.
        let team = g.players[p].team;
        let cartography = g.d.t::<TechType>("TECH_CARTOGRAPHY");
        g.team_set_has_tech(team, cartography, false, Some(p), false, false);
        assert_eq!(route_fill_turns(&g, p), None);
        assert_eq!(civic_route_commerce_x100(&g, p, ft, false), 0);
    }

    /// A building that lets its city be the origin of one more route (an Inn) is worth a route only
    /// where the player has more routes free than cities to start them: the limit is the player's.
    #[test]
    fn a_route_origin_is_worth_a_route_only_past_the_free_origins() {
        let (mut g, p, cities) = three_cities();
        let inn = &g.d.buildings[g.d.t::<BuildingType>("BUILDING_INN")];
        assert_eq!((inn.trade_routes, inn.coastal_trade_routes), (1, 0));
        let c = cities[0];
        let mut worth = |limit: i32| {
            g.players[p].trade_routes = limit - g.trade_routes;
            g.players[p].coastal_trade_routes = 0;
            assert_eq!(g.player_route_limit(p), limit);
            building_value(&g, c, inn)
        };
        let percent = worth(0);
        assert_eq!(worth(2), percent, "two routes free, three cities to start them");
        assert_eq!(worth(3), percent);
        assert_eq!(worth(4), percent + DEFAULT_ROUTE_X100 * crate::valuation::BUILDING_COMMERCE_POINTS / 100, "the fourth route needs one more origin");
        assert_eq!(worth(6), worth(4), "one origin, one route");
        // Routes only a coastal city can start: this one is inland.
        g.players[p].trade_routes = 3 - g.trade_routes;
        g.players[p].coastal_trade_routes = 2;
        assert!(!g.city_is_route_coastal(c));
        assert_eq!(building_value(&g, c, inn), percent);
    }

    #[test]
    fn the_best_origin_trains_a_caravan_and_only_there() {
        let ai = Ai::new();
        let (mut g, p, cities) = three_cities();
        let best = plans(&ai, &g, p, &|_| true);
        let t = g.caravan_unit_type().unwrap();
        // Two routes free and three cities: a plan for each route, from two origins, over two pairs.
        assert_eq!(best.len() as i32, g.player_route_limit(p) + g.player_coastal_route_extra(p));
        assert!(best[0].origin != best[1].origin && best[0].worth >= best[1].worth);
        assert!(!linked(&best[..1], best[1].origin, best[1].offer.destination));
        let plan = best[0].clone();
        assert!(repays(&g, plan.worth, g.player_get_production_needed_unit(p, t), REPAY_TURNS), "a route over 6 or 7 plots between cities of 6 repays a Caravan");
        // Without Cartography, no city can train a Caravan.
        let team = g.players[p].team;
        let cartography = g.d.t::<TechType>("TECH_CARTOGRAPHY");
        g.team_set_has_tech(team, cartography, false, Some(p), false, false);
        assert!(ask(&ai, &g, p).is_empty(), "no Caravan before Cartography");
        g.team_set_has_tech(team, cartography, true, Some(p), false, false);
        let cost = g.player_get_production_needed_unit(p, t);
        let asked = ask(&ai, &g, p);
        assert_eq!((asked[0].0, asked[0].1.origin), (plan.origin, plan.origin), "the best origin trains one");
        // The other free route's at once, in another city, when it repays quickly.
        assert_eq!(asked.len(), if repays(&g, best[1].worth, cost, QUICK_REPAY_TURNS) { 2 } else { 1 });
        // The turn step puts each first in its city's queue, and asks for no more than the routes.
        turn(&ai, &mut g, p);
        for (c, _) in &asked {
            let head = g.cities[*c].order_queue.first().cloned().expect("an order");
            assert_eq!((head.order_type, head.data1), (OrderType::ORDER_TRAIN, t.i() as i32));
        }
        let again = ask(&ai, &g, p);
        assert!(asked.len() + again.len() <= best.len() && again.iter().all(|x| x.0 != plan.origin), "a city trains one at a time");
        let _ = cities;
    }

    #[test]
    fn no_caravan_with_one_city_or_one_already_claiming_the_free_routes() {
        let ai = Ai::new();
        let mut g = one_landmass_game(31);
        let p = PlayerId(0);
        let a = g.player_init_city(p, 3, 5, true, true);
        let _ = a;
        assert!(ask(&ai, &g, p).is_empty(), "one city alone: no route to have");
        let (mut g, p, cities) = three_cities();
        let free = g.player_route_limit(p) + g.player_coastal_route_extra(p);
        for _ in 0..free {
            caravan_at(&mut g, p, cities[0]);
        }
        assert!(ask(&ai, &g, p).is_empty(), "every free route claimed");
        let _ = cities;
    }

    /// Before Cartography the routes to come are read from the pairs of our cities, and give the
    /// technology a worth; a city alone has none.
    #[test]
    fn the_first_routes_are_read_before_caravans_open() {
        let (g, p, _) = three_cities();
        let (pay, hammers) = first_routes(&g, p).expect("three cities on one landmass");
        let t = g.caravan_unit_type().unwrap();
        assert_eq!(hammers, g.player_route_limit(p) * g.player_get_production_needed_unit(p, t));
        assert!(pay > 0);
        let mut g = one_landmass_game(31);
        g.player_init_city(p, 3, 5, true, true);
        assert_eq!(first_routes(&g, p), None);
    }

    /// With open borders signed, the pairs with a foreign city we know count before Cartography too: for
    /// a player of one city they are all it has.
    #[test]
    fn the_first_routes_count_foreign_cities_behind_open_borders() {
        let (mut g, p0, p1, [_, _, f]) = foreign_world();
        assert!(first_routes(&g, p1).is_some(), "one city, and the neighbour's");
        let open = first_routes(&g, p0).unwrap();
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.cities[f].revealed[t0] = false;
        assert!(first_routes(&g, p0).unwrap().0 < open.0, "a city we do not know counts for nothing");
        g.cities[f].revealed[t0] = true;
        g.team_set_open_borders(t0, t1, false);
        g.team_set_open_borders(t1, t0, false);
        assert_eq!(first_routes(&g, p1), None);
        assert!(first_routes(&g, p0).unwrap().0 < open.0);
    }

    /// A Caravan whose order gave way to the garrison is asked for again on the next turn, not on the
    /// next plan turn.
    #[test]
    fn an_interrupted_caravan_is_asked_for_again_at_once() {
        let ai = Ai::new();
        let (mut g, p, _) = three_cities();
        let t = g.caravan_unit_type().unwrap();
        let c = ask(&ai, &g, p).first().expect("a plan turn").0;
        g.set_game_turn(g.game_turn() + 1);
        assert!(!plan_turn(&g, p));
        assert!(ask(&ai, &g, p).is_empty());
        g.cities[c].unit_production[t] = 5;
        assert_eq!(ask(&ai, &g, p).first().map(|x| x.0), Some(c));
    }

    /// A Caravan trained in a city that has a plan of its own stays for it, though another city's is
    /// better: the best city's Caravan takes that one.
    #[test]
    fn each_caravan_takes_the_plan_of_its_own_city() {
        let ai = Ai::new();
        let (mut g, p, _) = three_cities();
        let best = plans(&ai, &g, p, &|_| true);
        let second = caravan_at(&mut g, p, best[1].origin);
        let grp = g.units[second].group.unwrap();
        let v = View::new(&g, p);
        assert!(caravan(&ai, &mut g, &v, grp, second));
        let r = g.units[second].route.expect("it establishes where it stands");
        assert_eq!(g.routes[r].origin, best[1].origin);
    }

    #[test]
    fn a_caravan_in_its_origin_establishes_and_elsewhere_walks_there() {
        let ai = Ai::new();
        let (mut g, p, cities) = three_cities();
        let best = plans(&ai, &g, p, &|_| true);
        let plan = best[0].clone();
        let elsewhere = *cities.iter().find(|&&c| best.iter().all(|x| x.origin != c)).unwrap();
        let u = caravan_at(&mut g, p, elsewhere);
        let grp = g.units[u].group.unwrap();
        let v = View::new(&g, p);
        assert!(caravan(&ai, &mut g, &v, grp, u));
        assert!(!g.unit_in_route(u), "not in the origin: no route yet");
        let m = &g.groups[g.units[u].group.unwrap()];
        let moved = g.unit_plot(u) != g.city_plot(elsewhere) || m.mission_queue.iter().any(|q| q.mission_type == MissionType::MISSION_MOVE_TO);
        assert!(moved, "it walks to the origin");
        let w = caravan_at(&mut g, p, plan.origin);
        let grp = g.units[w].group.unwrap();
        assert!(caravan(&ai, &mut g, &v, grp, w));
        assert!(g.unit_in_route(w), "in the origin it establishes");
        let r = g.units[w].route.unwrap();
        assert_eq!((g.routes[r].origin, g.routes[r].destination), (plan.origin, plan.offer.destination));
    }

    #[test]
    fn a_route_is_replaced_by_one_worth_twice_as_much() {
        let ai = Ai::new();
        let (mut g, p, cities) = three_cities();
        let limit = g.player_route_limit(p) + g.player_coastal_route_extra(p);
        assert_eq!(limit, 2, "the test's three cities hold two routes (INITIAL_TRADE_ROUTES)");
        let mut made = Vec::new();
        for (o, d) in [(cities[0], cities[1]), (cities[1], cities[2])] {
            let u = caravan_at(&mut g, p, o);
            made.push(g.unit_establish_route(u, d, [None, None]).unwrap());
        }
        assert_eq!(g.player_routes_used(p), limit);
        // Route 0 is made to pay nothing (not arrived, length 0): the least-paying.
        let r = made[0];
        g.routes[r].length = 0;
        assert_eq!(least_route(&g, p), Some((r, 0)));
        let pl = plans(&ai, &g, p, &|_| true).pop().expect("a replacement");
        assert_eq!(pl.replaces, Some(r));
        assert!(pl.worth >= REPLACE_FACTOR * route_pays(&g, r) && pl.worth > 0);
        // Production asks for its Caravan in its origin.
        assert_eq!(ask(&ai, &g, p).first().map(|x| x.0), Some(pl.origin));
        // Standing in the origin, the Caravan dissolves the route and establishes the new one.
        let u = caravan_at(&mut g, p, pl.origin);
        let grp = g.units[u].group.unwrap();
        let v = View::new(&g, p);
        assert!(caravan(&ai, &mut g, &v, grp, u));
        assert!(!g.routes.contains(r), "the least-paying route is dissolved");
        let nr = g.units[u].route.expect("the new route");
        assert_eq!((g.routes[nr].origin, g.routes[nr].destination), (pl.origin, pl.offer.destination));
        assert_eq!(g.player_routes_used(p), limit);
        // One route more than the limit (what gave it is gone): dissolving one would free none.
        g.routes[nr].length = 0;
        g.players[p].trade_routes -= 1;
        assert_eq!(g.player_routes_used(p), g.player_route_limit(p) + 1);
        assert!(plans(&ai, &g, p, &|_| true).is_empty(), "no replacement above the limit");
        let ai = Ai::new();
        assert!(g.cities.ids().into_iter().all(|c| !origin_after_dissolving(&g, c, nr)));
        g.players[p].trade_routes += 1;
        // With a route free there is no replacement plan.
        g.route_dissolve(nr);
        assert!(plans(&ai, &g, p, &|_| true).iter().all(|pl| pl.replaces.is_none()));
    }

    #[test]
    fn caravans_in_a_route_are_left_alone() {
        let ai = Ai::new();
        let (mut g, p, cities) = three_cities();
        let plan = plans(&ai, &g, p, &|_| true).remove(0);
        let u = caravan_at(&mut g, p, plan.origin);
        g.unit_establish_route(u, plan.offer.destination, [None, None]).unwrap();
        let grp = g.units[u].group.unwrap();
        let v = View::new(&g, p);
        assert!(!caravan(&ai, &mut g, &v, grp, u), "the caravan play skips it");
        // A whole AI turn of the player gives it no order and does not count it as a garrison.
        let before = (g.unit_plot(u), g.groups[grp].mission_queue.len());
        let mut v = View::new(&g, p);
        crate::units::play(&ai, &mut g, &mut v);
        assert!(g.units.contains(u) && g.unit_in_route(u));
        assert_eq!((g.unit_plot(u), g.groups[g.units[u].group.unwrap()].mission_queue.len()), before);
        assert_eq!(crate::production::garrison(&g, p, g.city_plot(plan.origin)).0, 1, "the warrior defends, not the caravan");
        let _ = cities;
    }

    /// Player 0's two cities and player 1's one, open borders between them.
    fn foreign_world() -> (Game, PlayerId, PlayerId, [CityId; 3]) {
        let mut g = one_landmass_game(33);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let a = g.player_init_city(p0, 3, 5, true, true);
        let b = g.player_init_city(p0, 6, 5, true, true);
        let f = g.player_init_city(p1, 16, 5, true, true);
        for &c in &[a, b, f] {
            g.city_set_population(c, 6);
        }
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_set_open_borders(t0, t1, true);
        g.team_set_open_borders(t1, t0, true);
        for &c in &[a, b, f] {
            g.cities[c].revealed[t0] = true;
            g.cities[c].revealed[t1] = true;
        }
        g.trade_refresh_pay();
        (g, p0, p1, [a, b, f])
    }

    #[test]
    fn cargo_is_spare_luxuries_the_highest_premium_first_and_strategic_only_to_a_friend() {
        let (mut g, p0, p1, [a, _b, f]) = foreign_world();
        let (gems, silk) = (g.d.t::<BonusType>("BONUS_GEMS"), g.d.t::<BonusType>("BONUS_SILK"));
        let strat = g.d.bonuses.keys().find(|&b| g.bonus_cargo_class(b) == CargoClass::Strategic).expect("a strategic resource");
        assert_eq!(choose_cargo(&g, p0, a, f), [None, None], "no copies: nothing");
        // One copy of gems is the only copy: never loaded.
        g.city_change_free_bonus(a, gems, 1);
        g.trade_refresh_pay();
        assert_eq!(choose_cargo(&g, p0, a, f), [None, None], "an only copy stays home");
        // Spare gems and silk: both, different; a spare strategic resource: not to a stranger.
        g.city_change_free_bonus(a, gems, 1);
        g.city_change_free_bonus(a, silk, 2);
        g.city_change_free_bonus(a, strat, 2);
        g.trade_refresh_pay();
        let c = choose_cargo(&g, p0, a, f);
        let picked: Vec<BonusType> = c.iter().flatten().map(|x| x.0).collect();
        assert_eq!(picked.len(), 2);
        assert!(picked.contains(&gems) && picked.contains(&silk), "{picked:?}");
        assert!(c[0].unwrap().2 >= c[1].unwrap().2, "the higher premium first");
        // No luxury spare, the recipient our vassal: the strategic resource goes.
        g.city_change_free_bonus(a, gems, -2);
        g.city_change_free_bonus(a, silk, -2);
        g.trade_refresh_pay();
        assert_eq!(choose_cargo(&g, p0, a, f), [None, None], "strategic: not to a stranger");
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.teams[t1].vassal[t0] = true;
        assert_eq!(choose_cargo(&g, p0, a, f)[0].map(|x| x.0), Some(strat), "strategic to our vassal");
        // Domestic: never.
        assert_eq!(choose_cargo(&g, p0, a, _b), [None, None]);
    }

    #[test]
    fn the_cargo_premium_counts_in_an_offers_worth() {
        let lux = |b: usize, pct: i32| Some((BonusType::from_usize(b), CargoClass::Luxury, pct));
        // Halves 501 and 500: 501 x 150% + 500 x 50%.
        assert_eq!(cargo_worth(1001, &[lux(0, 150), lux(1, 50)]), 501 * 150 / 100 + 500 * 50 / 100);
        assert_eq!(cargo_worth(1001, &[None, lux(1, 50)]), 250);
        // The plan's worth of a foreign offer with spare luxuries is above the bare offer's.
        let (mut g, p0, _p1, [a, _b, f]) = foreign_world();
        let ai = Ai::new();
        let bare = best_of(&ai, &g, a, &[]).unwrap();
        g.city_change_free_bonus(a, g.d.t::<BonusType>("BONUS_GEMS"), 2);
        g.trade_refresh_pay();
        let ai = Ai::new();
        let with = best_of(&ai, &g, a, &[]).unwrap();
        if with.0.destination == f {
            assert!(with.1 > worth(&with.0), "cargo adds to the worth");
            assert!(with.2[0].is_some());
        }
        assert!(with.1 >= bare.1);
        let _ = p0;
    }

    /// With no route free, a Caravan loads a foreign route that runs without cargo, once we have a spare
    /// luxury for it, when that gains more than a replacement.
    #[test]
    fn a_route_without_cargo_is_refitted() {
        let ai = Ai::new();
        let (mut g, p0, _, [a, _, f]) = foreign_world();
        g.players[p0].trade_routes = 1 - g.trade_routes;
        let (cartography, team) = (g.d.t::<TechType>("TECH_CARTOGRAPHY"), g.players[p0].team);
        g.team_set_has_tech(team, cartography, true, Some(p0), false, false);
        let u = caravan_at(&mut g, p0, a);
        let r = g.unit_establish_route(u, f, [None, None]).unwrap();
        assert_eq!(best_refit(&g, p0, &|_| true), None, "nothing to load");
        let gems = g.d.t::<BonusType>("BONUS_GEMS");
        g.city_change_free_bonus(a, gems, 2);
        let (at, gain, cargo) = best_refit(&g, p0, &|_| true).expect("gems to load");
        assert_eq!((at, cargo[0].map(|c| c.0)), (r, Some(gems)));
        assert!(gain > 0);
        let plan = plans(&ai, &g, p0, &|_| true).remove(0);
        assert_eq!((plan.refits, plan.origin), (Some(r), a));
        while !plan_turn(&g, p0) {
            g.set_game_turn(g.game_turn() + 1);
        }
        let u = caravan_at(&mut g, p0, a);
        let grp = g.units[u].group.unwrap();
        let v = View::new(&g, p0);
        assert!(caravan(&ai, &mut g, &v, grp, u));
        assert_eq!(g.routes[r].slots[0].cargo, Some(gems));
        assert_eq!(best_refit(&g, p0, &|_| true), None, "loaded");
    }

    #[test]
    fn a_closed_route_counts_its_pay_until_ten_turns_or_a_war() {
        let (mut g, p, cities) = three_cities();
        let u = caravan_at(&mut g, p, cities[0]);
        let r = g.unit_establish_route(u, cities[1], [None, None]).unwrap();
        // Closed by a lost path this turn: what it paid open (estimated), not 0.
        let turn = g.game_turn();
        g.routes[r].closed = Some(RouteRefusal::NoPath);
        g.routes[r].closed_since = turn;
        assert!(route_pays(&g, r) > 0, "closed this turn: counted as paying");
        g.routes[r].closed_since = turn - (CLOSED_TURNS - 1);
        assert!(route_pays(&g, r) > 0);
        g.routes[r].closed_since = turn - CLOSED_TURNS;
        assert_eq!(route_pays(&g, r), 0, "closed ten turns: nothing");
        // Closed by war with the destination's owner: nothing at once.
        g.routes[r].closed = Some(RouteRefusal::AtWar(PlayerId(1)));
        g.routes[r].closed_since = turn;
        assert_eq!(route_pays(&g, r), 0, "war: nothing at once");
    }

    /// A civic without foreign trade closes the routes of others into our cities too: their pay to
    /// our cities is part of its cost, held or not; a vassal's route stays open.
    #[test]
    fn no_foreign_trade_costs_the_inbound_routes_too() {
        let (mut g, p0, p1, [a, _b, f]) = foreign_world();
        let civic = g.d.t::<CivicType>("CIVIC_MERCANTILISM");
        let info = &g.d.civics[civic];
        assert!(info.no_foreign_trade);
        let none = civic_route_commerce_x100(&g, p0, info, false);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.teams[t0].has_met[t1] = true;
        g.teams[t1].has_met[t0] = true;
        let u = caravan_at(&mut g, p1, f);
        let r = g.unit_establish_route(u, a, [None, None]).unwrap();
        let ours = route_pays(&g, r) * g.d.defines.trade_dest_percent / 100;
        assert!(ours > 0 && g.player_routes(p0).is_empty());
        assert_eq!(civic_route_commerce_x100(&g, p0, info, false), none - ours, "their route into our city closes");
        // Arrived: what our city gets of it now.
        g.routes[r].arrived = true;
        g.routes[r].dest_pay_x100 = 123;
        assert_eq!(civic_route_commerce_x100(&g, p0, info, false), none - 123);
        // Closed by the civic we hold: what it would pay again.
        let turn = g.game_turn();
        g.routes[r].closed = Some(RouteRefusal::NoForeignTrade(p0));
        g.routes[r].closed_since = turn;
        let held = |g: &Game| civic_route_commerce_x100(g, p0, info, true);
        let shut = held(&g);
        g.routes[r].closed_since = turn - CLOSED_TURNS;
        let forgotten = held(&g);
        assert!(shut < forgotten, "{shut} {forgotten}");
        // Our vassal's route stays open.
        g.routes[r].closed = None;
        g.routes[r].closed_since = -1;
        g.teams[t1].vassal[t0] = true;
        assert_eq!(civic_route_commerce_x100(&g, p0, info, false), none);
    }

    /// Trade with a civilization is a reason to like it, and raises the edge a war on it needs, by its share
    /// of our commerce; a closed route counts for nothing.
    #[test]
    fn a_trading_partner_is_liked_and_a_worse_victim() {
        let (mut g, p0, p1, [a, _b, f]) = foreign_world();
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.teams[t0].has_met[t1] = true;
        g.teams[t1].has_met[t0] = true;
        let part = |g: &Game| crate::diplomacy::relation_parts(g, p0, p1).iter().find(|t| t.0 == "trade between us").map(|t| t.1);
        let bar = crate::diplomacy::war_bar(&g, p0);
        assert_eq!((trade_share_pct(&g, p0, t1), part(&g), bar.need_against(&g, p0, t1)), (0, None, bar.need_ratio));
        let u = caravan_at(&mut g, p1, f);
        let r = g.unit_establish_route(u, a, [None, None]).unwrap();
        g.routes[r].arrived = true;
        let commerce: i32 = g.players[p0].cities.iter().map(|&c| g.city_yield_rate(c, YieldType::YIELD_COMMERCE)).sum();
        assert!(commerce > 0);
        for (share, liked) in [(5, None), (10, Some(1)), (30, Some(2)), (50, Some(3)), (100, Some(3))] {
            // The share of their route that our city gets (a percent of commerce is a hundredth of it a point).
            g.routes[r].dest_pay_x100 = commerce * share;
            assert_eq!(trade_share_pct(&g, p0, t1), share as i64);
            assert_eq!(part(&g), liked, "{share}%");
            assert_eq!(bar.need_against(&g, p0, t1), bar.need_ratio * (100 + share as i64) / 100);
        }
        g.routes[r].closed = Some(RouteRefusal::NoOpenBorders(p1));
        assert_eq!((trade_share_pct(&g, p0, t1), part(&g)), (0, None));
    }

    /// The Harbor's percent of a route's pay is priced as any commerce of a building.
    #[test]
    fn a_harbors_route_pay_is_worth_its_commerce() {
        let (g, _p, cities) = three_cities();
        let harbor = &g.d.buildings[g.d.t::<BuildingType>("BUILDING_HARBOR")];
        assert!(harbor.trade_route_modifier > 0 && harbor.trade_routes == 0 && harbor.coastal_trade_routes == 0);
        let pay_x100 = harbor.trade_route_modifier * DEFAULT_ROUTE_X100 / 100;
        assert_eq!(building_value(&g, cities[0], harbor), pay_x100 * crate::valuation::BUILDING_YIELD_WEIGHTS[YieldType::YIELD_COMMERCE.idx()] * 10 / 100);
    }

    #[test]
    fn the_open_borders_reason_has_two_sides() {
        let (mut g, p0, p1, [_a, _b, f]) = foreign_world();
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_set_open_borders(t0, t1, false);
        g.team_set_open_borders(t1, t0, false);
        // Our two cities 3 plots apart, theirs 10 to 13 away: our own route reason.
        assert_eq!(open_borders_why(&g, p0, p1), Some("own"));
        // With no routes of our own, their route into our cities is the reason when it pays our
        // city enough.
        g.players[p0].trade_routes = -g.player_route_limit(p0) - 10;
        assert_eq!(g.player_route_limit(p0), 0);
        let inbound = g.route_pay_total_x100(p1, f, _a, g.plot_distance(16, 5, 3, 5), false, 0) * g.d.defines.trade_dest_percent / 100;
        assert_eq!(open_borders_why(&g, p0, p1), (inbound >= INBOUND_X100).then_some("inbound"));
        // Small cities: their route would pay our city too little.
        for c in g.players[p0].cities.clone().into_iter().chain([f]) {
            g.city_set_population(c, 1);
        }
        let small = g.route_pay_total_x100(p1, f, _b, g.plot_distance(16, 5, 6, 5), false, 0) * g.d.defines.trade_dest_percent / 100;
        assert!(small < INBOUND_X100, "the test's small cities pay {small}");
        assert_eq!(open_borders_why(&g, p0, p1), None);
        // Never with our worst enemy.
        g.city_set_population(f, 12);
        g.teams[t0].ai_worst_enemy = Some(t1);
        assert_eq!(open_borders_why(&g, p0, p1), None);
    }

    /// A Caravan in a city whose own route would not repay it goes to the city whose route does, and waits
    /// while none does.
    #[test]
    fn a_caravan_leaves_a_city_whose_route_does_not_repay() {
        let (mut g, p, [a, b, c]) = three_cities();
        g.players[p].turn_active = true;
        for (x, n) in [(a, 10), (b, 1), (c, 1)] {
            g.city_set_population(x, n);
        }
        let u = caravan_at(&mut g, p, c);
        let grp = g.units[u].group.unwrap();
        let t = g.caravan_unit_type().unwrap();
        let cost = g.player_get_production_needed_unit(p, t);
        let plan = |origin: CityId, destination: CityId, worth: i32| Plan { worth, ..plans(&Ai::new(), &g, p, &|x| x == origin).into_iter().find(|pl| pl.offer.destination == destination).unwrap_or_else(|| plans(&Ai::new(), &g, p, &|x| x == origin).remove(0)) };
        let least = (1..).find(|&w| repays(&g, w, cost, REPAY_TURNS)).unwrap();
        let (poor, good) = (plan(c, b, least - 1), plan(a, b, least));
        for (list, goes) in [(vec![good, poor.clone()], true), (vec![poor], false)] {
            let mut g = g.scratch_copy();
            let ai = Ai::new();
            let k = key(&g, p);
            ai.caravans.lock().unwrap().plans.insert(p, (k, list));
            let v = View::new(&g, p);
            assert!(caravan(&ai, &mut g, &v, grp, u));
            assert!(!g.unit_in_route(u));
            assert_eq!(g.units[u].x < 16, goes);
        }
    }
}
