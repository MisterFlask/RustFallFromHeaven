//! Naval play: settling other landmasses by ship, sea exploration.
//!
//! When no city site is left on our landmasses (`sites.rs` then also scores coastal plots of
//! other landmasses), a coastal city trains a settler and a transport (C++ `UNITAI_SETTLER_SEA`).
//! The settler walks to a coastal city and boards a transport there (`loadUnit`, with its
//! escort when there is room); the transport sails next to the best overseas site it can
//! reach and the cargo lands on it (a move from the ship onto the plot, as C++
//! `groupAmphibMove` orders); the settler founds the city on its next turn. An empty
//! transport sails to a coastal city where a settler waits (the nearest one that can take it to a
//! site), else waits in port.
//!
//! A sea explorer (`UNITAI_EXPLORE_SEA`) reveals coasts while our landmass is full and nothing
//! overseas is known yet.
//!
//! Warships, and an idle transport that can fight, are `warships.rs`'s: the Patrol of the seas
//! (docs/NAVAL.md, section 8), escorts, guards and blockades. Invasions go only at a coast whose way
//! is in our range and not cut ([`way_in_range`]).

use ffh_core::defs::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::seas::SeaControl;
use ffh_data::*;

use crate::production::{best_unit, Choice, Role};
use crate::sites;
use crate::units::{alive, hold, move_to, skip};
use crate::view::View;
use crate::Ai;

/// Maximum plot distance from one of our coastal cities at which an overseas enemy city is
/// considered a sea-assault target (the transport's own flood decides the real path).
const SEA_RANGE: i32 = 24;

/// The most turns in boats, landing included, an army crosses to attack a city: a strait, not a sea (it
/// moves one plot a turn, at strength 1).
const BOATS_ASSAULT: i32 = 6;

/// A fleet whose staging port could still build it up waits for that while the last ship or soldier it
/// got is at most this many turns old.
const FLEET_PATIENCE: i32 = 15;

/// A force that crosses in boats, short of what the city wants and no longer growing ([`FLEET_PATIENCE`]),
/// goes all the same when the forecast gives it this chance (per mille); with less it has other work.
const LAST_BAR: i32 = 500;

/// Can unit type `info` carry land units (a transport)?
pub fn is_transport_type(info: &UnitInfo) -> bool {
    info.domain_type == Some(DomainType::DOMAIN_SEA) && info.cargo_space > 0 && info.domain_cargo == Some(DomainType::DOMAIN_LAND) && info.special_cargo.is_none()
}

/// The units ship `t` has room for: its own capacity (Expanded Hull adds to its type's) less those aboard.
fn free_room(g: &Game, t: UnitId) -> i32 {
    (g.units[t].cargo_capacity - g.unit_get_cargo_units(t).len() as i32).max(0)
}

/// Our transports (alive), and transports being trained.
pub fn num_transports(g: &Game, p: PlayerId) -> i32 {
    let alive = g.players[p].units.iter().filter(|&&u| is_transport_type(&g.d.units[g.units[u].unit_type]) && g.units[u].ai_type != Some(UnitAIType::UNITAI_EXPLORE_SEA)).count() as i32;
    alive + g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_SETTLER_SEA] + g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_ASSAULT_SEA]
}

pub fn is_coastal_city(g: &Game, c: CityId) -> bool {
    g.city_is_coastal(c, g.d.defines.min_water_size_for_ocean)
}

// ----------------------------------------------------------------------------
// Amphibious invasion targets
// ----------------------------------------------------------------------------

/// An overseas enemy (or barbarian) city we can ship an army to and take: it sits on a
/// landmass where we have no city, is within sea-reach of one of our coastal cities, and its
/// weakest defender our best trainable attacker can beat. Deterministic (no RNG, fixed
/// ordering); not free of side effects: a port's transport production turns read
/// `city_unhappy_level`, which can fill the city's population-rank cache (saved state).
#[derive(Clone, Debug)]
pub struct Amph {
    /// The enemy city to take and its plot.
    pub city: CityId,
    pub plot: PlotIdx,
    /// Its owner (a civ or the barbarians).
    pub owner: PlayerId,
    /// Our coastal city the assault launches from (the nearest to the target whose ships can sail to
    /// the target's coast: [`Waters`]) and its plot.
    pub staging: CityId,
    pub staging_plot: PlotIdx,
    /// Attackers the city wants (rough estimate from what we see of its garrison).
    pub need: i32,
    /// What taking it is worth, and the value-for-cost score (closest/most-valuable first).
    pub value: i64,
    pub dist: i32,
    pub score: i64,
    /// Our army units already on its landmass (a landing in progress): keeps the invasion on
    /// one target instead of flipping between overseas cities each turn.
    pub landed: i32,
    /// Switch `INVASION`: a fleet of ours at sea sails for this city (`fleet_targets`): it keeps
    /// the invasion on it, as `landed` does.
    pub under_way: bool,
    /// The invasion's plan on the forecast (switch `INVASION`, `invasion.rs`; `need` is then its
    /// force). `None` with the switch off, or for a landing in progress we can no longer plan.
    pub plan: Option<crate::invasion::Plan>,
    /// The force crosses in boats ([`boats_assault`]): its ships do not carry it, and the port builds none.
    pub boats: bool,
    /// The force can come across: in boats, in our ships ([`FERRY_TRIPS`]), or once the port has built the
    /// missing ones within `invasion::FLEET_TURNS`. (Switch `INVASION`: its plan says so.) Only a city we
    /// are landing near already is a target without it.
    pub carried: bool,
}

impl Amph {
    /// Is the invasion prepared (switch `INVASION`: its plan is affordable; off: always)?
    pub fn prepared(&self, g: &Game, p: PlayerId) -> bool {
        !crate::invasion::on(g, p) || self.plan.as_ref().is_some_and(|pl| pl.affordable)
    }
}

/// Our army units (able to attack, on land) within two plots of city plot `cp`: a landing in
/// progress against that specific city.
fn army_near_city(g: &Game, p: PlayerId, cp: PlotIdx) -> Vec<UnitId> {
    let (cx, cy) = g.map.xy(cp);
    g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| {
            if !g.units.contains(u) || g.unit_is_cargo(u) || !crate::military::is_army_unit(g, u) {
                return false;
            }
            let q = g.unit_plot(u);
            let (x, y) = g.map.xy(q);
            g.map.plots[q].area == g.map.plots[cp].area && g.plot_distance(x, y, cx, cy) <= 2
        })
        .collect()
}

/// Does group `grp` stand on `to`, or have a way there?
pub(crate) fn has_way(g: &Game, grp: GroupId, to: PlotIdx) -> bool {
    g.group_plot(grp).is_some_and(|q| q == to || g.group_find_path(grp, q, to, 0).is_some())
}

/// The plots ship group `grp` can come to from `here`, however long it takes, as the rules' path finder
/// moves an AI group (`Game::path_valid`; danger aside). The flood ([`crate::reach::Flood`]) takes
/// unrevealed plots, land and ice too, for open water: what it reaches may lie outside these.
pub(crate) fn ship_waters(g: &Game, grp: GroupId, here: PlotIdx) -> Vec<bool> {
    let team = g.players[g.groups[grp].owner].team;
    let mut open = vec![false; g.map.num_plots()];
    let mut asked = open.clone();
    open[here.idx()] = true;
    asked[here.idx()] = true;
    let mut next = vec![here];
    while let Some(q) = next.pop() {
        // (No route runs through a Maelstrom.)
        if q != here && g.plot_is_known_maelstrom(q, team) {
            continue;
        }
        let (x, y) = g.map.xy(q);
        for d in 0..DirectionType::NUM {
            let Some(r) = g.plot_direction(x, y, DirectionType::from_usize(d)) else { continue };
            if asked[r.idx()] {
                continue;
            }
            // No ship cuts the corner between two land plots.
            let (rx, ry) = g.map.xy(r);
            let land = |cx: i32, cy: i32| g.map.plot_xy(cx, cy).is_some_and(|c| !g.plot_is_water(c));
            if g.plot_is_water(q) && g.plot_is_water(r) && land(x, ry) && land(rx, y) {
                continue;
            }
            asked[r.idx()] = true;
            if g.group_can_move_through(grp, r) && !g.path_ai_sea_blocked(grp, r, 0) {
                open[r.idx()] = true;
                next.push(r);
            }
        }
    }
    open
}

/// The first of `ranked` (best first) that ship group `grp` lies on or has a way to (a land group
/// too: `campaign::go`, whose goals lie side by side as a ship's do). The flood that offers the goals
/// crosses unrevealed land, and a goal without a way would be chosen again every turn.
/// All of them are asked, not the best few as on land (`units::first_with_a_way`): the goals behind one
/// strip of unknown land lie side by side. (After the first refusal only those on the ship's own waters
/// get a search.)
pub(crate) fn first_with_a_sea_way<T>(g: &Game, grp: GroupId, ranked: Vec<(PlotIdx, T)>) -> Option<(PlotIdx, T)> {
    let here = g.group_plot(grp)?;
    let mut waters: Option<Vec<bool>> = None;
    ranked.into_iter().find(|&(q, _)| {
        if q == here {
            return true;
        }
        if waters.as_ref().is_some_and(|w| !w[q.idx()]) {
            return false;
        }
        let way = g.group_find_path(grp, here, q, 0).is_some();
        if !way && waters.is_none() {
            waters = Some(ship_waters(g, grp, here));
        }
        way
    })
}

/// Is `t` a transport of `p` an army may board: no explorer, which sails on with whatever it carries,
/// and not on a settler's errand?
pub(crate) fn takes_army(g: &Game, p: PlayerId, t: UnitId) -> bool {
    let unit = &g.units[t];
    unit.owner == p
        && is_transport_type(&g.d.units[unit.unit_type])
        && unit.ai_type != Some(UnitAIType::UNITAI_EXPLORE_SEA)
        && !g.unit_get_cargo_units(t).iter().any(|&c| g.d.units[g.units[c].unit_type].found)
}

/// Is `t` a transport of ours dedicated to the assault (`UNITAI_ASSAULT_SEA`) that lies in the staging
/// port `staging` or can sail there? (One on another sea never carries the army.)
pub(crate) fn assault_ship(g: &Game, t: UnitId, staging: PlotIdx) -> bool {
    is_transport_type(&g.d.units[g.units[t].unit_type]) && g.units[t].ai_type == Some(UnitAIType::UNITAI_ASSAULT_SEA) && g.units[t].group.is_some_and(|gr| has_way(g, gr, staging))
}

/// The transports that serve the assault from `staging` ([`assault_ship`]), alive or in training, that are
/// empty and not on `here`: more room for a fleet that waits there.
fn ships_coming(g: &Game, p: PlayerId, here: PlotIdx, staging: PlotIdx) -> i32 {
    let alive = g.players[p].units.iter().filter(|&&t| is_transport_type(&g.d.units[g.units[t].unit_type]) && g.unit_plot(t) != here && g.unit_get_cargo_units(t).is_empty() && assault_ship(g, t, staging)).count() as i32;
    alive + g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_ASSAULT_SEA]
}

/// Room for soldiers in the transports of ours that serve the assault from `staging` ([`assault_ship`]),
/// alive or in training (one of those counted at `cargo_each`).
fn assault_capacity(g: &Game, p: PlayerId, staging: PlotIdx, cargo_each: i32) -> i32 {
    let alive: i32 = g.players[p].units.iter().filter(|&&t| assault_ship(g, t, staging)).map(|&t| g.d.units[g.units[t].unit_type].cargo_space).sum();
    alive + g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_ASSAULT_SEA] * cargo_each
}

/// The trips in which our ships may bring the force across when no more of them can be built.
const FERRY_TRIPS: i32 = 2;

/// Whether the ships for `need` soldiers are there or the port of `staging` builds them in time
/// ([`Amph::carried`]).
fn ships_in_time(g: &Game, p: PlayerId, staging: CityId, need: i32) -> bool {
    let ship = best_unit(g, staging, Role::Transport);
    let cargo_each = ship.map_or(1, |u| g.d.units[u].cargo_space.max(1));
    let room = assault_capacity(g, p, g.city_plot(staging), cargo_each);
    if room * FERRY_TRIPS >= need {
        return true;
    }
    let Some(ship) = ship else { return false };
    let missing = (need - room + cargo_each - 1) / cargo_each;
    // (Hammers a turn, not `city_production_turns_left_unit`: what the city has begun does not count.)
    let cost = g.city_production_needed_unit(staging, ship);
    let modifier = g.city_production_modifier_unit(staging, ship);
    // (Disorder passes: a change of civics would call off every war plan across the water.)
    let rate = if g.city_is_disorder(staging) {
        g.cities[staging].base_yield_rate[YieldType::YIELD_PRODUCTION.idx()] * g.city_base_yield_rate_modifier(staging, YieldType::YIELD_PRODUCTION, modifier) / 100
    } else {
        g.city_production_difference(staging, cost, 0, modifier, false, false)
    };
    rate > 0 && missing as i64 * cost as i64 <= rate as i64 * crate::invasion::FLEET_TURNS as i64
}

/// Can an army cross in boats (docs/NAVAL.md, 3.2) from our port on `from` to the coast beside the city
/// on `cp` within [`BOATS_ASSAULT`] turns, over water in our range that no enemy closes or patrols
/// ([`boats_way`]), with no enemy warship in sight of either shore?
/// (`open`: whose borders are open to us once at war with its owner, [`crate::diplomacy::open_teams`].)
fn boats_assault(g: &Game, p: PlayerId, from: PlotIdx, cp: PlotIdx, open: &[bool]) -> bool {
    let team = g.players[p].team;
    let ground: Vec<(PlotIdx, i32)> = landing_ground(g, cp).into_iter().map(|l| (l, 0)).collect();
    let mut safe = vec![None; g.map.seas.len()];
    boats_way(g, team, from, &ground, BOATS_ASSAULT, |q| {
        g.plot_get_team(q).is_none_or(|o| open[o.idx()]) && g.map.plots[q].sea.is_none_or(|s| *safe[s.idx()].get_or_insert_with(|| !matches!(g.sea_state_known(s, team).control, SeaControl::HeldBy(_) | SeaControl::Contested(_))))
    }) && !enemy_warship_near(g, team, from, 3)
        && !enemy_warship_near(g, team, cp, 3)
}

/// The city plot the land group `grp` is on its way to attack across the water ([`cross`]), not landed
/// there yet: in boats, or wherever the way runs, over land and islands too. (Its mission is the assault on
/// that city with one of its own units as the mission's unit: the campaign's orders name none.)
fn crossing_to(g: &Game, grp: GroupId) -> Option<PlotIdx> {
    if g.groups[grp].ai_mission_ai_type != Some(MissionAIType::MISSIONAI_ASSAULT) {
        return None;
    }
    let head = g.group_get_head_unit(grp)?;
    let cp = g.group_ai_get_mission_ai_plot(grp)?;
    let marked = g.unit_get_domain_type(head) == DomainType::DOMAIN_LAND && g.group_ai_get_mission_ai_unit(grp).is_some_and(|u| g.units[u].group == Some(grp));
    (!g.unit_is_cargo(head) && g.map.plots[g.unit_plot(head)].area != g.map.plots[cp].area && (marked || any_in_boats(g, grp))).then_some(cp)
}

/// Is a unit of group `grp` in boats? (Its head may walk on water.)
fn any_in_boats(g: &Game, grp: GroupId) -> bool {
    g.groups[grp].units.iter().any(|&u| g.unit_is_in_boats(u))
}

/// Our army units on their way across the water to the city on `cp` ([`crossing_to`]).
fn army_crossing(g: &Game, p: PlayerId, cp: PlotIdx) -> Vec<UnitId> {
    g.players[p].groups.iter().filter(|&&grp| g.groups.contains(grp) && crossing_to(g, grp) == Some(cp)).flat_map(|&grp| g.groups[grp].units.iter().copied()).filter(|&u| crate::military::is_army_unit(g, u)).collect()
}

/// Our army units ashore in the port on `staging`.
fn army_in_port(g: &Game, p: PlayerId, staging: PlotIdx) -> Vec<UnitId> {
    g.map.plots[staging].units.iter().copied().filter(|&u| g.units[u].owner == p && !g.unit_is_cargo(u) && crate::military::is_army_unit(g, u)).collect()
}

/// The plots beside the city on `cp` an army can land on: land, not impassable, no city.
fn landing_ground(g: &Game, cp: PlotIdx) -> Vec<PlotIdx> {
    let (x, y) = g.map.xy(cp);
    (0..DirectionType::NUM)
        .filter_map(|d| g.plot_direction(x, y, DirectionType::from_usize(d)))
        .filter(|&l| !g.plot_is_water(l) && !g.plot_is_impassable(l) && g.map.plots[l].plot_city.is_none())
        .collect()
}

/// What taking city `c` is worth (population, wonders; the caller adds what the ending makes of it).
fn amph_value(g: &Game, c: CityId) -> i64 {
    let city = &g.cities[c];
    400 + city.population as i64 * 100 + city.num_world_wonders as i64 * 300
}

/// Attackers the overseas city `c` wants: twice what we see of its garrison, plus one (the
/// same rough estimate the siege campaigns use; an unseen garrison is assumed by age/population).
fn amph_need(g: &Game, p: PlayerId, c: CityId) -> i32 {
    let team = g.players[p].team;
    let cp = g.city_plot(c);
    let n_def = if crate::view::sees_units(g, team, cp) {
        crate::combat_sim::visible_defenders(g, team, cp).len() as i32
    } else if g.player_is_barbarian(g.cities[c].owner) {
        (1 + (g.game_turn() - g.cities[c].game_turn_acquired) / 25).clamp(1, 6)
    } else {
        (2 + g.cities[c].population / 5).min(5)
    };
    crate::campaign::rough_need(n_def)
}

/// The waters our ships can sail, as we know them: numbered from 1 as they are asked for, so each plot
/// is flooded at most once. Water in our range that is not impassable, no Causeway, and in no borders
/// closed to us (`diplomacy::open_teams`; unrevealed water counts as unowned), joined by our cities,
/// canals, and Carcosa's bridges.
struct Waters<'a> {
    g: &'a Game,
    team: TeamId,
    open: Vec<bool>,
    /// 0: not asked yet, or not sailed.
    number: Vec<u32>,
    count: u32,
}

impl<'a> Waters<'a> {
    fn new(g: &'a Game, team: TeamId, target: TeamId) -> Self {
        Waters { g, team, open: crate::diplomacy::open_teams(g, team, target), number: vec![0; g.map.num_plots()], count: 0 }
    }

    fn sailed(&self, q: PlotIdx) -> bool {
        let g = self.g;
        if !g.plot_is_water(q) {
            return g.map.plots[q].plot_city.is_some_and(|c| g.cities.contains(c) && g.city_team(c) == self.team)
                || g.plot_is_canal(q) && !g.plot_get_team(q).is_some_and(|o| g.at_war(self.team, o))
                || g.plot_is_raised_bridge(q);
        }
        !g.plot_is_impassable(q)
            && !g.plot_is_land_bridge(q)
            && g.plot_in_sea_range(self.team, q)
            && (!g.map.plots[q].revealed[self.team] || g.plot_get_team(q).is_none_or(|o| self.open[o.idx()]))
    }

    /// The number of the water `q` is part of (0: none).
    fn of(&mut self, q: PlotIdx) -> u32 {
        if self.number[q.idx()] != 0 || !self.sailed(q) {
            return self.number[q.idx()];
        }
        let g = self.g;
        self.count += 1;
        self.number[q.idx()] = self.count;
        let mut next = vec![q];
        while let Some(q) = next.pop() {
            let (x, y) = g.map.xy(q);
            for d in 0..DirectionType::NUM {
                let Some(r) = g.plot_direction(x, y, DirectionType::from_usize(d)) else { continue };
                if self.number[r.idx()] != 0 || !self.sailed(r) {
                    continue;
                }
                // No ship cuts the corner between two land plots.
                let (rx, ry) = g.map.xy(r);
                let land = |cx: i32, cy: i32| g.map.plot_xy(cx, cy).is_some_and(|c| !g.plot_is_water(c));
                if g.plot_is_water(q) && g.plot_is_water(r) && land(x, ry) && land(rx, y) {
                    continue;
                }
                self.number[r.idx()] = self.count;
                next.push(r);
            }
        }
        self.count
    }

    /// Can a ship sail from our port on `port` to a water plot beside the city on `cp`?
    fn joins(&mut self, port: PlotIdx, cp: PlotIdx) -> bool {
        let from = self.of(port);
        let g = self.g;
        let (x, y) = g.map.xy(cp);
        from != 0 && (0..DirectionType::NUM).filter_map(|d| g.plot_direction(x, y, DirectionType::from_usize(d))).any(|w| g.plot_is_water(w) && self.of(w) == from)
    }
}

/// The best overseas city of `other` we can ship an army to and take (used both when choosing a
/// war to start and, once at war, to run the assault). Independent of war status so the war
/// trigger can ask "is there a sea-reachable city of theirs we could take?".
pub fn amphibious_city(g: &Game, p: PlayerId, other: PlayerId) -> Option<Amph> {
    amphibious_city_in(g, None, p, other)
}

/// [`amphibious_city`] through the forecast cache `cache` (the view's). With switch `INVASION`
/// (`invasion.rs`) the city is the best of the [`crate::invasion::MAX_TRIED`] best-scoring ones
/// whose invasion is affordable (or one we are landing near already, whatever its plan): an
/// invasion that cannot be afforded is no target, for the war gate either.
pub fn amphibious_city_in(g: &Game, cache: Option<&crate::forecast::Cache>, p: PlayerId, other: PlayerId) -> Option<Amph> {
    if other == p || !g.players[other].alive || g.players[other].cities.is_empty() {
        return None;
    }
    let team = g.players[p].team;
    // Our coastal cities (launch points) and the landmasses we already hold a city on.
    let ports: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| is_coastal_city(g, c)).collect();
    if ports.is_empty() {
        return None;
    }
    // We must be able to carry an army across (a transport now, or one we can build, or boats): no point
    // declaring or preparing an amphibious war we have no ships for (good transports come late).
    if !g.team_has_sailing(team) && num_transports(g, p) == 0 && !ports.iter().any(|&c| best_unit(g, c, Role::Transport).is_some()) {
        return None;
    }
    let our_areas: Vec<Option<AreaId>> = g.players[p].cities.iter().map(|&c| g.map.plots[g.city_plot(c)].area).collect();
    let invasion = crate::invasion::on(g, p);
    let mut waters = Waters::new(g, team, g.players[other].team);
    let mut all: Vec<Amph> = Vec::new();
    let mut best: Option<Amph> = None;
    for &c in &g.players[other].cities {
        let cp = g.city_plot(c);
        if !g.map.plots[cp].revealed[team] {
            continue;
        }
        // A landmass where we have no city, reachable only by sea, and coastal (so a transport
        // can land the army next to it, on ground of its own).
        if our_areas.contains(&g.map.plots[cp].area) || !g.plot_is_adjacent_to_water(cp) {
            continue;
        }
        // (A city alone on its island gives the army no ground to land on.)
        if !landing_ground(g, cp).into_iter().any(|l| g.plot_is_adjacent_to_water(l)) {
            continue;
        }
        // Those landed, and those on their way over in boats: they take the city, whether or not another
        // army could come after them now (an enemy fleet that cut the way behind them made the city no
        // target, and they turned to the field units around it).
        let landed = army_near_city(g, p, cp).len() as i32 + if invasion { 0 } else { army_crossing(g, p, cp).len() as i32 };
        let ashore = !invasion && landed > 0 && g.at_war(team, g.players[other].team);
        let (cx, cy) = (g.cities[c].x, g.cities[c].y);
        let mut near: Vec<(i32, CityId)> = ports.iter().map(|&o| (g.plot_distance(cx, cy, g.cities[o].x, g.cities[o].y), o)).filter(|&(d, _)| ashore || d <= SEA_RANGE).collect();
        near.sort();
        // The way over water must be in our range and not cut (docs/NAVAL.md, section 8).
        let in_range = !near.is_empty() && way_in_range(g, team, cp);
        if !in_range && !ashore {
            continue;
        }
        // Our best trainable attacker must be able to beat its weakest defender.
        if !ashore && !crate::diplomacy::can_take_city(g, p, c) {
            continue;
        }
        // The nearest port may lie on a lake, or on another sea (last: it floods the water).
        let joined = near.iter().copied().find(|&(_, o)| waters.joins(g.city_plot(o), cp));
        let way = in_range && joined.is_some();
        let Some((dist, staging)) = joined.or(near.first().copied().filter(|_| ashore)) else { continue };
        let need = amph_need(g, p, c);
        let value = amph_value(g, c) + crate::ending::city_bonus(g, p, c) as i64;
        let score = value * 1000 / (need as i64 * 100 + dist as i64 * 25 + 200);
        let mut amph = Amph { city: c, plot: cp, owner: other, staging, staging_plot: g.city_plot(staging), need, value, dist, score, landed, under_way: false, plan: None, boats: false, carried: true };
        if invasion {
            all.push(amph);
            continue;
        }
        // In our ships when they carry the whole force; else in boats over a strait; else in ships still to
        // build. A city no fleet is ready for in time is no target: its army would stand in port for the
        // whole war.
        let ready = assault_capacity(g, p, amph.staging_plot, 1) >= need;
        amph.boats = way && !ready && boats_assault(g, p, amph.staging_plot, cp, &waters.open);
        amph.carried = way && (ready || amph.boats || ships_in_time(g, p, staging, need));
        if !amph.carried && !ashore {
            continue;
        }
        // A city we are already landing near outranks a higher-scoring one we have not reached:
        // the invasion stays on one target instead of ferrying troops to a new coast each turn.
        let key = (amph.landed > 0, score, std::cmp::Reverse(c));
        let better = best.as_ref().map_or(true, |b| key > (b.landed > 0, b.score, std::cmp::Reverse(b.city)));
        if better {
            best = Some(amph);
        }
    }
    if !invasion {
        return best;
    }
    all.sort_by_key(|a| std::cmp::Reverse((a.landed > 0, a.score, std::cmp::Reverse(a.city))));
    // A fleet of ours at sea with an army aboard: the invasion is under way, its target kept
    // whatever its plan now says (the fleet lands; the landed stack decides on the city).
    let at_sea = g.players[p].units.iter().any(|&t| {
        g.units.contains(t)
            && is_transport_type(&g.d.units[g.units[t].unit_type])
            && army_aboard(g, t) > 0
            && !g.unit_get_cargo_units(t).iter().any(|&c| g.d.units[g.units[c].unit_type].found)
            && !g.map.plots[g.unit_plot(t)].plot_city.is_some_and(|c| g.cities[c].owner == p)
    });
    // A fleet at sea sailing for one of these cities keeps it, whatever its plan now says.
    let targets = fleet_targets(g, p);
    if let Some(i) = all.iter().position(|a| targets.contains(&a.plot)) {
        let mut a = all.swap_remove(i);
        a.under_way = true;
        a.plan = crate::invasion::plan(g, cache, p, a.city, a.staging);
        if let Some(pl) = &a.plan {
            a.need = pl.force;
        }
        return Some(a);
    }
    for mut a in all.into_iter().take(crate::invasion::MAX_TRIED) {
        a.plan = crate::invasion::plan(g, cache, p, a.city, a.staging);
        if let Some(pl) = &a.plan {
            a.need = pl.force;
            crate::trace!(g, p, "invasion plan {} at {:?} from {:?}: force {} (staging {}, est {}), take {}, room {} +{} ships of {} ({} hammers, {} turns, empire {}/turn): {}", g.cities[a.city].name, g.map.xy(a.plot), g.map.xy(a.staging_plot), pl.force, pl.staging_units, pl.estimated, pl.p_take, pl.capacity, pl.ships_needed, pl.cargo_each, pl.hammers, pl.port_turns, pl.empire_production, pl.why);
        } else {
            crate::trace!(g, p, "invasion plan {} at {:?}: none (garrison unseen, no landing plot or no army)", g.cities[a.city].name, g.map.xy(a.plot));
        }
        if a.landed > 0 || at_sea || a.plan.as_ref().is_some_and(|pl| pl.affordable) {
            return Some(a);
        }
    }
    None
}

/// The best amphibious target for player `p` among the civs (and barbarians) we are at war with
/// or preparing war against. Recomputed each turn from the game state.
pub fn amphibious_target(g: &Game, p: PlayerId) -> Option<Amph> {
    amphibious_target_in(g, None, p)
}

/// [`amphibious_target`] through the forecast cache `cache`.
pub fn amphibious_target_in(g: &Game, cache: Option<&crate::forecast::Cache>, p: PlayerId) -> Option<Amph> {
    if g.player_is_barbarian(p) {
        return None;
    }
    let team = g.players[p].team;
    let preparing = crate::diplomacy::preparing_target(g, team);
    let mut best: Option<Amph> = None;
    for other in g.player_ids() {
        if other == p || !g.players[other].alive {
            continue;
        }
        let ot = g.players[other].team;
        if ot == team {
            continue;
        }
        // Barbarians only when we are at war with them; civs when at war or preparing one (a raid war
        // takes no city, docs/RAIDS.md, 13.6).
        let enemy = if g.player_is_barbarian(other) { g.at_war(team, ot) } else { g.team_at_full_war(team, ot) || preparing == Some(ot) };
        if !enemy {
            continue;
        }
        let Some(amph) = amphibious_city_in(g, cache, p, other) else { continue };
        let key = (amph.landed > 0 || amph.under_way, amph.score, std::cmp::Reverse(amph.city));
        let better = best.as_ref().map_or(true, |b| key > (b.landed > 0 || b.under_way, b.score, std::cmp::Reverse(b.city)));
        if better {
            best = Some(amph);
        }
    }
    best
}

/// Where a settler of ours waits for a ship: not aboard, in a port of ours, its last decision to wait
/// there for one (no site it can walk to: [`settler_overseas`] marks its group
/// `MISSIONAI_LOAD_SETTLER`). Not one that only stands in a coastal city (it waits for an escort, or
/// has no site anywhere).
pub fn settler_waiting(g: &Game, p: PlayerId) -> Option<PlotIdx> {
    g.players[p].units.iter().copied().find_map(|u| {
        let unit = &g.units[u];
        if !g.d.units[unit.unit_type].found || g.unit_is_cargo(u) {
            return None;
        }
        if !unit.group.is_some_and(|grp| g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_LOAD_SETTLER)) {
            return None;
        }
        let q = g.unit_plot(u);
        g.map.plots[q].plot_city.filter(|&c| g.cities[c].owner == p && is_coastal_city(g, c)).map(|_| q)
    })
}

/// Does a settler of ours wait in port for a ship ([`settler_waiting`])?
pub fn settler_waits_for_ship(g: &Game, p: PlayerId) -> bool {
    settler_waiting(g, p).is_some()
}

/// Is our home landmass nearly all owned (under a quarter, or under 20 tiles, of the capital's
/// landmass is nobody's)? It says nothing of what lies across the water: [`anything_overseas`].
pub fn home_is_full(g: &Game, p: PlayerId) -> bool {
    let pl = &g.players[p];
    let Some(cap) = pl.capital_city.filter(|&c| g.cities.contains(c)) else { return false };
    let Some(area) = g.map.plots[g.city_plot(cap)].area else { return false };
    let a = &g.map.areas[area];
    let unowned = a.num_tiles - a.num_owned_tiles;
    unowned * 100 < a.num_tiles * 25 || unowned < 20
}

/// Is more than a fifth of the map unrevealed to `team`?
pub(crate) fn map_unknown(g: &Game, team: TeamId) -> bool {
    let plots = g.map.num_plots() as i32;
    let unknown = plots - g.map.areas.iter().map(|(_, a)| a.num_revealed_tiles[team]).sum::<i32>();
    unknown * 5 > plots
}

/// Is there anything a first transport could go to or bring home: a settler or an army of ours
/// waiting for a ship, a map still unknown ([`map_unknown`]), a coastal city we have seen of another
/// team (not our vassal or master) on a landmass where we have no city, or a city site on one? The
/// cities count at peace too: a war for one is considered only once we can train a transport
/// ([`amphibious_city_in`]). Slow (the sites): research asks once a choice.
pub(crate) fn anything_overseas(g: &Game, p: PlayerId) -> bool {
    let team = g.players[p].team;
    if settler_waits_for_ship(g, p) || !armies_waiting(g, p).is_empty() || map_unknown(g, team) {
        return true;
    }
    let home: Vec<Option<AreaId>> = g.players[p].cities.iter().map(|&c| g.map.plots[g.city_plot(c)].area).collect();
    let foreign_city = g.player_ids().any(|o| {
        let theirs = g.players[o].team;
        theirs != team
            && !g.teams[theirs].vassal[team]
            && !g.teams[team].vassal[theirs]
            && g.players[o].cities.iter().any(|&c| {
                let plot = &g.map.plots[g.city_plot(c)];
                plot.revealed[team] && !home.contains(&plot.area) && is_coastal_city(g, c)
            })
    });
    foreign_city || !sites::overseas_sites_uncached(g, p).is_empty()
}

// ----------------------------------------------------------------------------
// The ship a waiting settler gets
// ----------------------------------------------------------------------------

/// Turns at sea to a settler's site, or to the port a settler waits in, a ship is sent for.
const SETTLER_VOYAGE: i32 = 25;

/// Is `q` a water plot beside `site` that `team` knows (a ship there lands its cargo on the site)?
fn lands_beside(g: &Game, team: TeamId, q: PlotIdx, site: PlotIdx) -> bool {
    let ((x, y), (sx, sy)) = (g.map.xy(q), g.map.xy(site));
    g.plot_is_water(q) && g.map.plots[q].revealed[team] && g.plot_distance(x, y, sx, sy) == 1
}

/// The best site transport `ship` can take a settler to from where it is, of those nobody claimed,
/// and the plot it lands it from: its own when the site is next to it, else the revealed water plot
/// beside the site it reaches soonest, by a way the rules find ([`first_with_a_sea_way`]).
fn ship_site(ai: &Ai, g: &Game, v: &mut View, ship: UnitId) -> Option<(PlotIdx, PlotIdx)> {
    let here = g.unit_plot(ship);
    let (hx, hy) = g.map.xy(here);
    let reach = v.flood.run(g, ship, SETTLER_VOYAGE, false);
    // (Water plot, (site, score)).
    let mut landings: Vec<(PlotIdx, (PlotIdx, i64))> = Vec::new();
    for (site, value) in sites::sites_by_ship(ai, g, v.p) {
        if v.is_claimed(site) {
            continue;
        }
        let (sx, sy) = g.map.xy(site);
        if g.plot_distance(sx, sy, hx, hy) == 1 {
            return Some((site, here));
        }
        let mut beside: Vec<_> = reach.iter().filter(|r| lands_beside(g, v.team, r.plot, site)).collect();
        beside.sort_by_key(|r| (r.turns, r.plot));
        landings.extend(beside.into_iter().map(|r| (r.plot, (site, value as i64 * 10 / (r.turns as i64 + 2)))));
    }
    // Best score first; ties: the sites' order, then the soonest (stable sort).
    landings.sort_by_key(|&(_, (_, score))| std::cmp::Reverse(score));
    first_with_a_sea_way(g, g.units[ship].group?, landings).map(|(water, (site, _))| (site, water))
}

/// The turns transport `t` takes to the port on `q`, if it can come there and take a settler on to
/// one of its sites, by ways the rules find ([`ship_waters`]). `None`: no ship for a settler waiting there.
fn serves_settler(ai: &Ai, g: &Game, flood: &mut crate::reach::Flood, p: PlayerId, t: UnitId, q: PlotIdx) -> Option<i32> {
    let team = g.players[p].team;
    let (qx, qy) = g.map.xy(q);
    let reach = flood.run(g, t, 2 * SETTLER_VOYAGE, false);
    let turns = reach.iter().find(|r| r.plot == q).map(|r| r.turns).filter(|&n| n <= SETTLER_VOYAGE)?;
    let waters = ship_waters(g, g.units[t].group?, g.unit_plot(t));
    if !waters[q.idx()] {
        return None;
    }
    sites::sites_by_ship(ai, g, p)
        .iter()
        .any(|&(site, _)| {
            let (sx, sy) = g.map.xy(site);
            g.plot_distance(sx, sy, qx, qy) == 1 || reach.iter().any(|r| r.turns <= turns + SETTLER_VOYAGE && waters[r.plot.idx()] && lands_beside(g, team, r.plot, site))
        })
        .then_some(turns)
}

/// Is `t` a transport that takes settlers: not one of the invasion's own (`UNITAI_ASSAULT_SEA`), no
/// explorer, and with no army aboard (a settler's escort is none)?
pub(crate) fn takes_settlers(g: &Game, t: UnitId) -> bool {
    let unit = &g.units[t];
    is_transport_type(&g.d.units[unit.unit_type])
        && !matches!(unit.ai_type, Some(UnitAIType::UNITAI_ASSAULT_SEA) | Some(UnitAIType::UNITAI_EXPLORE_SEA))
        && (army_aboard(g, t) == 0 || g.unit_get_cargo_units(t).iter().any(|&c| g.d.units[g.units[c].unit_type].found))
}

/// Is there a ship for the settler that waits in the port on `q`: one in training
/// (`UNITAI_SETTLER_SEA`), or one of ours that takes settlers (also one out with another settler),
/// can come there and reaches a site from there ([`serves_settler`])? Any other ship of ours, one on
/// another sea or the invasion's, is no reason not to build it one.
pub(crate) fn ship_for_settler(ai: &Ai, g: &Game, flood: &mut crate::reach::Flood, p: PlayerId, q: PlotIdx) -> bool {
    g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_SETTLER_SEA] > 0
        || g.players[p].units.iter().any(|&t| takes_settlers(g, t) && serves_settler(ai, g, flood, p, t, q).is_some())
}

/// Does empty transport `t` fetch the settler that waits in the port on `q`: of the empty ships that
/// take settlers and serve that port, the one there soonest (ties: the lowest id)? The others keep
/// their own work. (Of a group's ships only the head, which gives the orders.)
fn fetches_settler(ai: &Ai, g: &Game, flood: &mut crate::reach::Flood, p: PlayerId, t: UnitId, q: PlotIdx) -> bool {
    let free = |o: UnitId| {
        takes_settlers(g, o)
            && g.unit_get_cargo_units(o).is_empty()
            && g.units[o].group.is_some_and(|gr| g.group_get_head_unit(gr) == Some(o) && g.groups[gr].ai_mission_ai_type != Some(MissionAIType::MISSIONAI_PICKUP))
    };
    if !free(t) {
        return false;
    }
    let Some(turns) = serves_settler(ai, g, flood, p, t, q) else { return false };
    !g.players[p].units.iter().any(|&o| {
        o != t
            && free(o)
            && flood.run_until(g, o, turns, false, |r| r.plot == q).last().is_some_and(|r| r.plot == q && (r.turns, o) < (turns, t))
            && serves_settler(ai, g, flood, p, o, q).is_some()
    })
}

/// May a ship of type `ut` of player `p` sail into `q`, as far as `p` knows (what
/// [`crate::reach::Flood`] asks for a ship there is; an unrevealed plot counts as open there too)?
fn type_enters(g: &Game, p: PlayerId, ut: UnitType, q: PlotIdx) -> bool {
    let team = g.players[p].team;
    let plot = &g.map.plots[q];
    if !plot.revealed[team] {
        return true;
    }
    if g.plot_is_visible_enemy_unit(q, p) {
        return false;
    }
    if !g.plot_is_water(q) {
        return plot.plot_city.is_some_and(|c| g.cities[c].owner == p && is_coastal_city(g, c));
    }
    if g.plot_is_impassable(q) || g.plot_is_land_bridge(q) || !g.plot_in_sea_range(team, q) {
        return false;
    }
    let holder = g.plot_get_team(q);
    let info = &g.d.units[ut];
    if let Some(t) = holder {
        if !info.rival_territory && !g.team_is_friendly_territory(team, Some(t)) && !g.at_war(team, t) && !g.team_is_open_borders(team, t) && !g.team_is_barbarian(t) {
            return false;
        }
    }
    // (In its own borders a ship enters any water.)
    holder == Some(team)
        || plot.terrain_type.map_or(true, |t| !info.terrain_impassable[t] || info.terrain_passable_tech[t].is_some_and(|tech| g.team_is_has_tech(team, Some(tech))))
}

/// The plots a ship of type `ut` trained in the port on `from` would reach in [`SETTLER_VOYAGE`]
/// turns, `from` first.
fn type_reach(g: &Game, p: PlayerId, ut: UnitType, from: PlotIdx) -> Vec<PlotIdx> {
    let mut seen = vec![false; g.map.num_plots()];
    seen[from.idx()] = true;
    let mut out = vec![from];
    let mut first = 0; // (the plots of the last step start here)
    for _ in 0..SETTLER_VOYAGE * g.d.units[ut].moves.max(1) {
        let end = out.len();
        for i in first..end {
            let (x, y) = g.map.xy(out[i]);
            for d in 0..DirectionType::NUM {
                let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(d)) else { continue };
                if !seen[q.idx()] {
                    seen[q.idx()] = true;
                    if type_enters(g, p, ut, q) {
                        out.push(q);
                    }
                }
            }
        }
        if out.len() == end {
            break;
        }
        first = end;
    }
    out
}

/// Would a ship of type `ut` trained in the port on `from` come to the settler in the port on `q` and
/// reach one of its sites from there? Not while a ship of that type we have can come to `q` and finds
/// no site: the next one would find none either.
pub(crate) fn new_ship_serves(ai: &Ai, g: &Game, p: PlayerId, ut: UnitType, from: PlotIdx, q: PlotIdx) -> bool {
    let mut flood = crate::reach::Flood::default();
    let fails = g.players[p].units.iter().any(|&t| {
        g.units[t].unit_type == ut
            && flood.run_until(g, t, SETTLER_VOYAGE, false, |r| r.plot == q).last().is_some_and(|r| r.plot == q)
            && g.units[t].group.is_some_and(|gr| has_way(g, gr, q))
            && serves_settler(ai, g, &mut flood, p, t, q).is_none()
    });
    if fails || from != q && !type_reach(g, p, ut, from).contains(&q) {
        return false;
    }
    let team = g.players[p].team;
    let (qx, qy) = g.map.xy(q);
    let reach = type_reach(g, p, ut, q);
    sites::sites_by_ship(ai, g, p).iter().any(|&(site, _)| {
        let (sx, sy) = g.map.xy(site);
        g.plot_distance(sx, sy, qx, qy) == 1 || reach.iter().any(|&w| lands_beside(g, team, w, site))
    })
}

/// The most turns in boats, landing included, a settler crosses to a site.
pub(crate) const BOATS_VOYAGE: i32 = 15;

/// Can a settler trained in the port on `from` cross in boats (docs/NAVAL.md, 3.2) to one of `sites`, as
/// far as its team knows: over water in its range, not closed to it, in [`BOATS_VOYAGE`] turns? An
/// estimate for production, which has no settler yet; the settler asks the path finder.
pub(crate) fn boats_reach(g: &Game, p: PlayerId, from: PlotIdx, sites: &[(PlotIdx, i32)]) -> bool {
    let team = g.players[p].team;
    boats_way(g, team, from, sites, BOATS_VOYAGE, |q| not_closed(g, team, q))
}

/// Is `q` water a team in boats may cross: known to it, in its range, and not impassable?
fn boat_water(g: &Game, team: TeamId, q: PlotIdx) -> bool {
    g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].revealed[team] && g.plot_in_sea_range(team, q)
}

/// Is `q` in no borders closed to `team` now?
fn not_closed(g: &Game, team: TeamId, q: PlotIdx) -> bool {
    let owner = g.plot_get_team(q);
    g.team_is_friendly_territory(team, owner) || owner.is_none_or(|o| g.at_war(team, o) || g.team_is_open_borders(team, o))
}

/// Is `q` water `team` knows, in its range, and not closed to it?
pub(crate) fn open_water(g: &Game, team: TeamId, q: PlotIdx) -> bool {
    boat_water(g, team, q) && not_closed(g, team, q)
}

/// Do boats of `team` come from its port on `from` ashore on one of `sites` in `turns` turns, over water
/// ([`boat_water`]) that `open` accepts?
fn boats_way(g: &Game, team: TeamId, from: PlotIdx, sites: &[(PlotIdx, i32)], turns: i32, mut open: impl FnMut(PlotIdx) -> bool) -> bool {
    if !g.team_has_sailing(team) {
        return false;
    }
    let mut seen = vec![false; g.map.num_plots()];
    let mut edge = vec![from];
    seen[from.idx()] = true;
    // (The last turn is the landing.)
    for _ in 1..turns {
        let mut next = Vec::new();
        for at in edge {
            let (x, y) = g.map.xy(at);
            for i in 0..DirectionType::NUM {
                let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(i)) else { continue };
                if !seen[q.idx()] && boat_water(g, team, q) && open(q) {
                    seen[q.idx()] = true;
                    if sites.iter().any(|&(site, _)| lands_beside(g, team, q, site)) {
                        return true;
                    }
                    next.push(q);
                }
            }
        }
        edge = next;
    }
    false
}

/// The ship in port on settler `u`'s plot it can board now, one that reaches a site ([`ship_site`]).
pub(crate) fn ship_in_port(ai: &Ai, g: &Game, v: &mut View, u: UnitId) -> Option<UnitId> {
    let here = g.unit_plot(u);
    if !g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == v.p) {
        return None;
    }
    let ships: Vec<UnitId> =
        g.map.plots[here].units.iter().copied().filter(|&t| g.units[t].owner == v.p && takes_settlers(g, t) && g.unit_can_load_unit(u, t, here)).collect();
    ships.into_iter().find(|&t| ship_site(ai, g, v, t).is_some())
}

/// A settler with no site it can walk to, while a site lies on the coast of another landmass (one
/// with cities of ours too: the ship lands it beside any site of `sites::sites_by_ship`): walk to a
/// coastal city and board a ship there that takes settlers ([`takes_settlers`]) and reaches a site
/// ([`ship_site`]), else wait for one. False
/// if there is no such site, no port it has a way to, or no ship of ours, nor one its port can train,
/// reaches a site from the port (while the port can train none, it waits: research looks for one).
pub fn settler_overseas(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let here = g.unit_plot(u);
    let landmass = g.map.plots[here].area;
    let min_water = g.d.defines.min_water_size_for_ocean;
    let lands = |all: Vec<(PlotIdx, i32)>| all.iter().any(|&(q, _)| g.map.plots[q].area != landmass && g.plot_is_coastal_land(q, min_water));
    // (The second search only when the first finds none: a site left at home that it has no way to
    // keeps those across the water out of `sites::sites`.)
    if !lands(sites::sites(ai, g, p)) && !lands(sites::sites_by_ship(ai, g, p)) {
        return false;
    }
    let in_port = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p && is_coastal_city(g, c));
    if in_port {
        if let Some(t) = ship_in_port(ai, g, v, u) {
            crate::trace!(g, p, "settler {:?} boards {:?} at {:?}", u, t, g.map.xy(here));
            let others: Vec<UnitId> = g.groups[grp].units.iter().copied().filter(|&o| o != u).collect();
            g.unit_load_unit(u, t);
            // The escort comes along when there is room.
            for o in others {
                if g.units.contains(o) && g.unit_can_load_unit(o, t, here) {
                    g.unit_load_unit(o, t);
                }
            }
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
            return true;
        }
        let trains = g.map.plots[here].plot_city.and_then(|c| best_unit(g, c, Role::Transport));
        if trains.is_some_and(|ut| !new_ship_serves(ai, g, p, ut, here, here)) && !ship_for_settler(ai, g, &mut v.flood, p, here) {
            crate::trace!(g, p, "settler {:?} at {:?}: no ship reaches a site from this port", u, g.map.xy(here));
            return false;
        }
        crate::trace!(g, p, "settler {:?} waits for a ship at {:?}", u, g.map.xy(here));
        // The turn is skipped as a settler waiting for a ship (C++ `MISSIONAI_LOAD_SETTLER`,
        // which production, research and the ships read: `settler_waiting`).
        g.tel_decision(p, "settler", "wait", "ship", 0, String::new);
        let load = Some(MissionAIType::MISSIONAI_LOAD_SETTLER);
        g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, load, Some(here), None);
        return true;
    }
    // Walk to the nearest coastal city the rules give it a way to.
    let reach = v.flood.run(g, u, 12, false);
    let mut ports: Vec<(i32, CityId)> = g.players[p]
        .cities
        .iter()
        .copied()
        .filter(|&c| is_coastal_city(g, c))
        .filter_map(|c| reach.iter().find(|r| r.plot == g.city_plot(c)).map(|r| (r.turns, c)))
        .collect();
    ports.sort();
    let port = ports.into_iter().find_map(|(_, c)| {
        let q = g.city_plot(c);
        crate::units::route_flags(g, grp, q).map(|flags| (q, flags))
    });
    match port {
        Some((q, flags)) => {
            move_to(g, grp, q, flags);
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                // (Danger on the way: it tries again next turn.)
                if g.unit_plot(u) == here && g.unit_moves_left(u) > 0 {
                    g.tel_decision(p, "settler", "wait", "no_path_to_port", 0, String::new);
                }
                skip(g, grp);
            }
        }
        None => {
            crate::trace!(g, p, "settler {:?} at {:?}: overseas sites but no port in reach", u, g.map.xy(here));
            return false;
        }
    }
    true
}

// ----------------------------------------------------------------------------
// Armies stranded overseas (the army's side: `stranded.rs`)
// ----------------------------------------------------------------------------

/// The plots where armies of ours wait in a port, or on an open coast, for a ship (their group's mission AI
/// `MISSIONAI_PICKUP` on the plot they stand on, while they are overseas).
pub(crate) fn armies_waiting(g: &Game, p: PlayerId) -> Vec<PlotIdx> {
    let mut out: Vec<PlotIdx> = Vec::new();
    for &grp in &g.players[p].groups {
        if !g.groups.contains(grp) || g.groups[grp].ai_mission_ai_type != Some(MissionAIType::MISSIONAI_PICKUP) {
            continue;
        }
        let Some(head) = g.group_get_head_unit(grp) else { continue };
        if g.unit_get_domain_type(head) != DomainType::DOMAIN_LAND || g.unit_is_cargo(head) {
            continue;
        }
        let here = g.unit_plot(head);
        if g.group_ai_get_mission_ai_plot(grp) != Some(here) || !crate::stranded::may_wait_overseas(g, grp) || out.contains(&here) {
            continue;
        }
        out.push(here);
    }
    out
}

/// Where a ship takes the army on `q` aboard: in the port there, else on the water beside it (the army
/// steps aboard from the shore, `stranded::board`).
fn takes_aboard_at(g: &Game, ship: PlotIdx, q: PlotIdx) -> bool {
    if g.map.plots[q].plot_city.is_some() {
        return ship == q;
    }
    let ((x, y), (qx, qy)) = (g.map.xy(ship), g.map.xy(q));
    g.plot_is_water(ship) && g.plot_distance(x, y, qx, qy) == 1
}

/// A transport of ours on its way to (or waiting beside) an army on `q`, other than `except`.
fn pickup_by(g: &Game, p: PlayerId, q: PlotIdx, except: Option<GroupId>) -> bool {
    g.players[p].groups.iter().any(|&grp| {
        Some(grp) != except
            && g.groups.contains(grp)
            && g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_PICKUP)
            && g.group_ai_get_mission_ai_plot(grp) == Some(q)
            && g.group_get_head_unit(grp).is_some_and(|h| g.unit_get_domain_type(h) == DomainType::DOMAIN_SEA)
    })
}

fn push_pickup(g: &mut Game, grp: GroupId, mission: MissionType, to: PlotIdx, army: PlotIdx) {
    let (x, y) = if mission == MissionType::MISSION_MOVE_TO { g.map.xy(to) } else { (-1, -1) };
    g.group_push_mission(grp, mission, x, y, 0, false, false, Some(MissionAIType::MISSIONAI_PICKUP), Some(army), None);
}

/// Turns at sea to the port where an army of ours waits, for the ship sent for it.
const PICKUP_VOYAGE: i32 = 25;

/// Is a ship of type `ut` trained in the port on `from` wanted for an army of ours that waits overseas
/// ([`armies_waiting`]): one it would come to ([`type_reach`]) and no ship of ours can? None while one is
/// in training (`UNITAI_SETTLER_SEA`), nor while a ship of the same type is on the water it would sail:
/// that one fetches the army, or cannot, and then the next could not either. A ship on another sea is
/// no reason not to build one.
pub(crate) fn new_ship_for_army(g: &Game, p: PlayerId, ut: UnitType, from: PlotIdx) -> bool {
    if g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_SETTLER_SEA] > 0 {
        return false;
    }
    let mut open = armies_waiting(g, p);
    if open.is_empty() {
        return false;
    }
    // (The army's port is another team's: `type_reach` ends on the water beside it.)
    let sails = type_reach(g, p, ut, from);
    open.retain(|&q| {
        let (qx, qy) = g.map.xy(q);
        sails.iter().any(|&w| {
            let (x, y) = g.map.xy(w);
            g.plot_is_water(w) && g.plot_distance(x, y, qx, qy) == 1
        })
    });
    if open.is_empty() {
        return false;
    }
    let ships: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&t| is_transport_type(&g.d.units[g.units[t].unit_type]) && g.units[t].ai_type != Some(UnitAIType::UNITAI_EXPLORE_SEA)).collect();
    if ships.iter().any(|&t| g.units[t].unit_type == ut && sails.contains(&g.unit_plot(t))) {
        return false;
    }
    let mut flood = crate::reach::Flood::default();
    for t in ships {
        let mut left = open.clone();
        let reach = flood.run_until(g, t, PICKUP_VOYAGE, false, |r| {
            left.retain(|&q| !takes_aboard_at(g, r.plot, q));
            left.is_empty()
        });
        open.retain(|&q| !(reach.iter().any(|r| takes_aboard_at(g, r.plot, q) && g.units[t].group.is_some_and(|gr| has_way(g, gr, r.plot)))));
        if open.is_empty() {
            return false;
        }
    }
    true
}

/// An empty transport and our stranded armies (`stranded.rs`): it waits where an army of ours waits
/// for a ship (in a port of another team that both may enter; on an open coast, on the water beside it), or beside an army of ours that has
/// nothing left to fight on its landmass and may step aboard from the shore (`stranded::stranded_at`;
/// `stranded::board` orders that step with `MOVE_BOATS`); else it sails to the waiting army
/// it reaches soonest that no other transport of ours is on its way to. True if it took one of
/// these orders.
pub(crate) fn pickup(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, here: PlotIdx) -> bool {
    let p = v.p;
    let waiting = armies_waiting(g, p);
    let (x, y) = g.map.xy(here);
    let beside = (waiting.contains(&here) && !pickup_by(g, p, here, Some(grp))).then_some(here).or_else(|| {
        if !g.plot_is_water(here) {
            return None;
        }
        (0..DirectionType::NUM).filter_map(|d| g.plot_direction(x, y, DirectionType::from_usize(d))).find(|&q| {
            crate::stranded::stranded_at(g, v, q) && g.map.plots[q].units.iter().any(|&o| g.units[o].owner == p && g.units[o].army.is_some() && g.unit_can_move_into(o, here, false, false, false))
        })
    });
    if let Some(q) = beside {
        crate::trace!(g, p, "transport {:?} at {:?} waits for the army on {:?}", u, g.map.xy(here), g.map.xy(q));
        push_pickup(g, grp, MissionType::MISSION_SKIP, here, q);
        return true;
    }
    let open: Vec<PlotIdx> = waiting.into_iter().filter(|&q| !pickup_by(g, p, q, Some(grp))).collect();
    if open.is_empty() {
        return false;
    }
    let reach = v.flood.run(g, u, PICKUP_VOYAGE, false);
    let mut goals: Vec<(i32, PlotIdx, PlotIdx)> = reach.iter().filter_map(|r| open.iter().copied().find(|&q| takes_aboard_at(g, r.plot, q)).map(|q| (r.turns, r.plot, q))).collect();
    goals.sort();
    let Some((to, army)) = first_with_a_sea_way(g, grp, goals.into_iter().map(|(_, to, q)| (to, q)).collect()) else { return false };
    crate::trace!(g, p, "transport {:?} sails from {:?} for the army waiting at {:?}", u, g.map.xy(here), g.map.xy(army));
    g.tel_decision(p, "stranded", "pickup_sail", if g.map.plots[army].plot_city.is_some() { "overseas" } else { "coast" }, 1, String::new);
    push_pickup(g, grp, MissionType::MISSION_MOVE_TO, to, army);
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        push_pickup(g, grp, MissionType::MISSION_SKIP, to, army);
    }
    true
}

// ----------------------------------------------------------------------------
// Amphibious invasion: army side (one decision, from `military::army`)
// ----------------------------------------------------------------------------

/// End the group's turn if it is still waiting for orders.
fn finish(g: &mut Game, grp: GroupId) {
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
}

/// Does army group `grp` stand in the staging port on `staging`, or have a way there
/// ([`crate::units::route_flags`])?
fn comes_to_port(g: &Game, grp: GroupId, staging: PlotIdx) -> bool {
    g.group_plot(grp) == Some(staging) || crate::units::route_flags(g, grp, staging).is_some()
}

/// Is this army group one of the stacks committed to the amphibious assault? The army units on
/// the staging landmass with a way to the staging port, nearest it first, are committed up to the force the
/// target wants, with those landed (so the whole army is not shipped off for one small city). Deterministic.
fn committed(g: &Game, v: &View, amph: &Amph, grp: GroupId) -> bool {
    // (Without a way it is none of them: no need to ask the others.)
    (crate::invasion::on(g, v.p) || comes_to_port(g, grp, amph.staging_plot)) && committed_groups(g, v, amph).contains(&grp)
}

/// The army groups committed to the amphibious assault (see [`committed`]). None when the whole force we
/// can gather has no use ([`gives_up`]).
fn committed_groups(g: &Game, v: &View, amph: &Amph) -> Vec<GroupId> {
    let p = v.p;
    if crate::invasion::on(g, p) {
        // The plan's units on the staging side (nothing for an invasion not prepared).
        let Some(pl) = amph.plan.as_ref().filter(|pl| pl.affordable) else { return Vec::new() };
        let mut out: Vec<GroupId> = Vec::new();
        for &u in &pl.committed {
            if let Some(gr) = g.units.get(u).and_then(|x| x.group) {
                if !out.contains(&gr) && g.group_get_head_unit(gr).is_some_and(|h| !g.unit_is_cargo(h)) {
                    out.push(gr);
                }
            }
        }
        return out;
    }
    if !amph.carried {
        return Vec::new(); // (Nobody can follow those landed.)
    }
    let staging_area = g.map.plots[amph.staging_plot].area;
    let (sx, sy) = g.map.xy(amph.staging_plot);
    // Army groups on the staging landmass, not already aboard a ship.
    let mut groups: Vec<(i32, GroupId, i32)> = Vec::new(); // (dist to port, group, unit count)
    for &gr in &g.players[p].groups {
        let Some(head) = g.group_get_head_unit(gr) else { continue };
        if g.unit_is_cargo(head) || !crate::military::is_army_unit(g, head) || crossing_to(g, gr) == Some(amph.plot) {
            continue;
        }
        let hp = g.unit_plot(head);
        if g.map.plots[hp].area != staging_area {
            continue;
        }
        let (hx, hy) = g.map.xy(hp);
        groups.push((g.plot_distance(hx, hy, sx, sy), gr, g.groups[gr].units.len() as i32));
    }
    groups.sort_by_key(|&(d, gr, _)| (d, gr));
    let mut out = Vec::new();
    // (Those landed, on their way over, or aboard are part of the force: counted from none, the next stacks
    // took the place of each that left, until the whole army was across. Counted now: some left this turn.)
    let landed = amph.landed.max((army_near_city(g, p, amph.plot).len() + army_crossing(g, p, amph.plot).len()) as i32);
    let aboard = assault_cargo(g, p, amph);
    let mut n = landed + aboard.len() as i32;
    for &(_, gr, count) in &groups {
        if n >= amph.need {
            break;
        }
        if !comes_to_port(g, gr, amph.staging_plot) {
            continue;
        }
        out.push(gr);
        n += count;
    }
    if gives_up(g, v, amph, landed, n, &aboard, &out) {
        return Vec::new();
    }
    out
}

/// Our soldiers aboard the ships of the assault on `amph`: those loaded in the staging port, and those
/// sailing for the city ([`transport`]). (Not a ship that carries a stranded army home.)
fn assault_cargo(g: &Game, p: PlayerId, amph: &Amph) -> Vec<UnitId> {
    let serves = |t: UnitId| {
        takes_army(g, p, t) && (g.unit_plot(t) == amph.staging_plot || g.units[t].group.is_some_and(|gr| sails_for(g, gr, amph)))
    };
    g.players[p].units.iter().filter(|&&t| serves(t)).flat_map(|&t| g.unit_get_cargo_units(t)).filter(|&u| crate::military::is_army_unit(g, u)).collect()
}

/// Is the fleet `grp` on its way to the assault on `amph` (its mission)?
fn sails_for(g: &Game, grp: GroupId, amph: &Amph) -> bool {
    g.groups[grp].ai_mission_ai_type == Some(MissionAIType::MISSIONAI_ASSAULT) && g.group_ai_get_mission_ai_plot(grp) == Some(amph.plot)
}

/// Is one of `units` at most [`FLEET_PATIENCE`] turns old: a force that still grows?
fn any_young(g: &Game, units: &[UnitId]) -> bool {
    units.iter().any(|&u| g.game_turn() - g.units[u].game_turn_created <= FLEET_PATIENCE)
}

/// The whole force for the assault on `amph`: those beside the city and on their way there, `aboard`, and
/// the stacks `groups`.
fn whole_force(g: &Game, p: PlayerId, amph: &Amph, aboard: &[UnitId], groups: &[GroupId]) -> Vec<UnitId> {
    let mut force = army_near_city(g, p, amph.plot);
    force.extend(army_crossing(g, p, amph.plot));
    force.extend(aboard);
    force.extend(groups.iter().flat_map(|&gr| g.groups[gr].units.iter().copied()).filter(|&u| crate::military::is_army_unit(g, u)));
    force
}

/// At war, is the force for the assault on `amph`, all of it that can come (`n` units: `landed`, or on their
/// way, `aboard`, and the stacks `groups`), no longer growing ([`FLEET_PATIENCE`]) and of no use? In boats: short of the force
/// required, with nobody across and a forecast under [`LAST_BAR`]. In ships: too few, or with too little room, to
/// make the force in [`FERRY_TRIPS`] (`fleet_waits` puts them ashore again), or without any chance. Its
/// stacks then do other work until a new soldier or ship comes. (Asked of all that can come, wherever they
/// stand: of those in port, the stacks would leave and be called back by turns.)
fn gives_up(g: &Game, v: &View, amph: &Amph, landed: i32, n: i32, aboard: &[UnitId], groups: &[GroupId]) -> bool {
    let p = v.p;
    if groups.is_empty() || !g.at_war(v.team, g.players[amph.owner].team) {
        return false;
    }
    let required = force_required(g, v.team, amph);
    if amph.boats && (landed > 0 || n >= required) || any_young(g, aboard) || groups.iter().any(|&gr| any_young(g, &g.groups[gr].units)) {
        return false;
    }
    let take = || chance(g, v, amph, whole_force(g, p, amph, aboard, groups));
    if amph.boats {
        return take().is_none_or(|t| t < LAST_BAR);
    }
    let ships: Vec<UnitId> = g.players[p].units.iter().copied().filter(|&t| takes_army(g, p, t) && g.units[t].group.is_some_and(|gr| has_way(g, gr, amph.staging_plot))).collect();
    if g.players[p].ai_num_train_ai_units[UnitAIType::UNITAI_ASSAULT_SEA] > 0 || ships.iter().any(|&t| g.units[t].ai_type == Some(UnitAIType::UNITAI_ASSAULT_SEA) && any_young(g, &[t])) {
        return false;
    }
    let room: i32 = ships.iter().map(|&t| g.units[t].cargo_capacity).sum();
    (landed + (n - landed).min(room)) * FERRY_TRIPS < required || take() == Some(0)
}

/// Army units aboard transport `t`.
fn army_aboard(g: &Game, t: UnitId) -> i32 {
    g.unit_get_cargo_units(t)
        .iter()
        .filter(|&&c| {
            let info = &g.d.units[g.units[c].unit_type];
            !info.found && info.attack_rating() > 0 && g.unit_get_domain_type(c) == DomainType::DOMAIN_LAND
        })
        .count() as i32
}

/// The assault fleet in port (C++ `AI_assaultSeaMove`: a loaded transport waits
/// in port until its cargo reaches the invasion size, and sails with the force, escorted). A
/// transport with an army aboard, in one of our cities, waits while what the transports in port
/// carry, with what has already landed next to the target, falls short of the force the target
/// needs (at most four against a garrison we have not seen) and more can still come (committed
/// units that have a way to the staging port with room for them, or that port training for the
/// assault, or still to: production builds the transports and the attackers one by one,
/// `assault_production`, [`fleet_grows`]); with nothing more able to board, it ferries what it carries
/// when that is a good part of the force ([`FERRY_TRIPS`]), and else puts it ashore. The army and the empty ships gather in the staging
/// port: loaded in another one (the target, and with it the staging port, has changed), the transport
/// goes there to wait, or sails with what it has if it cannot reach it. A fleet for a war still being
/// prepared waits there, loaded, for the declaration ([`invasion_ready`] is its call for it). Then the
/// loaded transports in port and our idle warships there sail as one stack. Before, each transport sailed
/// as soon as one fighter was aboard (a Trireme carries one), alone, and the army landed one unit at a time next to a defended city. True if the fleet waits this turn.
fn fleet_waits(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, amph: &Amph) -> bool {
    let p = v.p;
    let here = g.unit_plot(u);
    if !g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) {
        return false;
    }
    if crate::invasion::on(g, p) {
        return invasion_fleet_waits(g, v, grp, here, amph);
    }
    let ships = invasion_ships(g, p, here);
    let aboard: i32 = ships.iter().map(|&t| army_aboard(g, t)).sum();
    // What has landed next to the target already counts: the trips after the first reinforce it.
    let required = force_required(g, v.team, amph);
    let have = aboard + amph.landed;
    if amph.boats {
        // The whole force crosses the strait in boats, together (`amphibious`): these with it.
        stand_down(g, p, grp, here, "boats");
        return true;
    }
    if have < required {
        // More can still come: committed units (in the staging port or with a way to it), with room for them here or in transports with a way there or in
        // training; or the staging port training for the assault (a unit of an army role: no other boards).
        let staging = amph.staging_plot;
        let room: i32 = ships.iter().map(|&t| free_room(g, t)).sum();
        let ships_coming = ships_coming(g, p, here, staging);
        let walking: i32 = committed_groups(g, v, amph).iter().map(|&gr| g.groups[gr].units.iter().filter(|&&o| !g.unit_is_cargo(o)).count() as i32).sum();
        let training = g.map.plots[staging].plot_city.is_some_and(|c| g.city_production_unit(c).is_some_and(|ut| g.d.units[ut].attack_rating() > 0 && g.d.units[ut].domain_type == Some(DomainType::DOMAIN_LAND)) && g.city_production_unit_ai(c).is_some_and(crate::military::is_army_ai));
        // The staging port trains one ship and one soldier at a time, between other things: what it is
        // still to train of them (`assault_production`) comes too, unless the fleet has long stopped growing.
        let city = g.map.plots[staging].plot_city;
        let (more_ships, more_army) = if fleet_grows(g, p, &ships, amph) { (city.is_some_and(|c| ship_wanted(g, p, c, amph).is_some()), staging_army(g, p, amph) < amph.need && city.and_then(|c| attacker(g, c)).is_some()) } else { (false, false) };
        let mut more = (walking > 0 || training || more_army) && (room > 0 || ships_coming > 0 || more_ships);
        if more && here != staging {
            // None of them comes here: to the staging port.
            if to_staging(g, v, grp, u, staging, aboard) {
                return true;
            }
            more = false;
        }
        // Nothing more can board (no room, no ship coming): waiting cannot grow the load, so the
        // transports ferry what they carry and the landings pile up beside the target
        // (`transport_assault`), if a few trips make the force ([`FERRY_TRIPS`]); else the army goes
        // ashore again (below): landed, it would stand beside a city it cannot take until it dies.
        if more {
            crate::trace!(g, p, "assault fleet at {:?} waits: {} aboard and {} landed of {} needed (room {}, {} ships, {} units walking, training {})", g.map.xy(here), aboard, amph.landed, required, room, ships_coming, walking, training);
            // What holds it: units walking or in training, and room here or a ship still to come.
            let why = match (walking > 0, room > 0) {
                (true, true) => "units_coming",
                (true, false) => "units_need_ship",
                (false, true) => "training",
                (false, false) => "training_needs_ship",
            };
            g.tel_decision(p, "military", "fleet_wait", why, aboard as i64, || {
                ffh_core::telemetry::Obj::new()
                    .i("landed", amph.landed as i64)
                    .i("required", required as i64)
                    .i("room", room as i64)
                    .i("ships_coming", ships_coming as i64)
                    .i("walking", walking as i64)
                    .b("training", training)
                    .b("more_ships", more_ships)
                    .b("more_army", more_army)
                    .end()
            });
            skip(g, grp);
            return true;
        }
        if have * FERRY_TRIPS < required {
            stand_down(g, p, grp, here, "too_few");
            return true;
        }
    }
    // The war is still being prepared: the army could not land. The fleet waits, loaded, in the staging
    // port, where it counts as the army at the border (`invasion_ready`).
    if !g.at_war(v.team, g.players[amph.owner].team) {
        if here != amph.staging_plot && to_staging(g, v, grp, u, amph.staging_plot, aboard) {
            return true;
        }
        crate::trace!(g, p, "assault fleet at {:?} waits for the war: {} aboard and {} landed of {} needed", g.map.xy(here), aboard, amph.landed, required);
        g.tel_decision(p, "military", "fleet_wait", "war", aboard as i64, || ffh_core::telemetry::Obj::new().i("landed", amph.landed as i64).i("required", required as i64).end());
        skip(g, grp);
        return true;
    }
    let cargo: Vec<UnitId> = ships.iter().flat_map(|&t| g.unit_get_cargo_units(t)).collect();
    if landing_hopeless(g, v, amph, &cargo) {
        stand_down(g, p, grp, here, "hopeless");
        return true;
    }
    // Sail as one stack: the other loaded transports here, and our idle warships as escorts.
    let (joined, escorts) = fleet_sail(g, p, grp, here, &ships);
    crate::trace!(g, p, "assault fleet at {:?} sails: {} aboard of {} needed, {} more transports, {} escorts", g.map.xy(here), aboard, amph.need, joined, escorts);
    g.tel_decision(p, "military", "fleet_sail", "fleet", aboard as i64, String::new);
    if escorts > 0 {
        g.tel_decision(p, "military", "fleet_escorted", "fleet", escorts as i64, String::new);
    }
    false
}

/// Would the army `cargo` land beside the target for nothing: the forecast gives it, with those of ours
/// there already, no chance to take the city, and nobody is left to follow? (The rule by which a landed
/// stack goes home, `assault_landed`: without it here the ship that took it aboard landed it again.)
fn landing_hopeless(g: &Game, v: &View, amph: &Amph, cargo: &[UnitId]) -> bool {
    if crate::invasion::on(g, v.p) || amph.carried && !committed_groups(g, v, amph).is_empty() {
        return false;
    }
    let mut force: Vec<UnitId> = cargo.iter().copied().filter(|&u| crate::military::is_army_unit(g, u)).collect();
    force.extend(army_near_city(g, v.p, amph.plot));
    chance(g, v, amph, force) == Some(0)
}

/// The forecast's chance (per mille) that `force`, landed beside the city of `amph`, takes it on its next
/// turn (`invasion::take`). `None` when we do not know the garrison, or there is no ground or no battle.
fn chance(g: &Game, v: &View, amph: &Amph, mut force: Vec<UnitId>) -> Option<i32> {
    // (Another stack may have taken the city this turn.)
    if !crate::view::sees_units(g, v.team, amph.plot) || !g.map.plots[amph.plot].plot_city.is_some_and(|c| g.cities[c].owner == amph.owner) {
        return None;
    }
    force.sort();
    let landing = crate::invasion::landing_plot(g, v.p, amph.plot, amph.staging_plot)?;
    let extras = crate::invasion::enemy_support(g, v.p, amph.plot);
    let war = crate::invasion::war_test(g, v.p, amph.owner);
    crate::invasion::take(g, Some(&v.forecasts), &force, landing, amph.plot, &extras, war).map(|e| e.p_take)
}

/// Is the fleet in port (`ships`) still growing: a ship of the assault, or a soldier in the staging port
/// or aboard, is at most [`FLEET_PATIENCE`] turns old? (A port that has built nothing for the assault for
/// so long, though it could, builds other things.)
fn fleet_grows(g: &Game, p: PlayerId, ships: &[UnitId], amph: &Amph) -> bool {
    let young = |u: UnitId| g.game_turn() - g.units[u].game_turn_created <= FLEET_PATIENCE;
    g.players[p].units.iter().any(|&t| young(t) && assault_ship(g, t, amph.staging_plot))
        || g.map.plots[amph.staging_plot].units.iter().any(|&u| g.units[u].owner == p && young(u) && crate::military::is_army_unit(g, u))
        || ships.iter().any(|&t| g.unit_get_cargo_units(t).into_iter().any(young))
}

/// The force the assault on `amph` sails with, of the `need` its city wants: an unseen garrison is a
/// guess, and a scouting-sized force goes to look (as on land, campaign.rs).
fn force_required(g: &Game, team: TeamId, amph: &Amph) -> i32 {
    if crate::view::sees_units(g, team, amph.plot) {
        amph.need
    } else {
        amph.need.min(4)
    }
}

/// The loaded fleet `grp` (led by `u`, `aboard` army units in port with it) leaves its port for the
/// staging port, if it reaches it within 25 turns. True if its turn is over.
fn to_staging(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, staging: PlotIdx, aboard: i32) -> bool {
    let here = g.unit_plot(u);
    if !v.flood.run(g, u, 25, false).iter().any(|r| r.plot == staging) {
        return false;
    }
    move_to(g, grp, staging, 0);
    if alive(g, grp) && g.units.contains(u) && g.unit_plot(u) == here && g.group_ready_to_move(grp, false) {
        return false;
    }
    g.tel_decision(v.p, "military", "fleet_wait", "to_staging", aboard as i64, String::new);
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
    true
}

/// Unload every transport of ours on `here` carrying an army (in port), and end the group's turn:
/// the invasion stands down.
fn stand_down(g: &mut Game, p: PlayerId, grp: GroupId, here: PlotIdx, why: &'static str) {
    crate::trace!(g, p, "assault fleet at {:?} stands down: {}", g.map.xy(here), why);
    g.tel_decision(p, "invasion", "stand_down", why, 1, String::new);
    for t in g.map.plots[here].units.clone() {
        if g.units.contains(t) && g.units[t].owner == p && is_transport_type(&g.d.units[g.units[t].unit_type]) && army_aboard(g, t) > 0 {
            g.unit_unload_all(t);
        }
    }
    if alive(g, grp) {
        hold(g, grp);
    }
}

/// The transports of ours in port on `here` that may carry the invasion ([`takes_army`]).
fn invasion_ships(g: &Game, p: PlayerId, here: PlotIdx) -> Vec<UnitId> {
    g.map.plots[here].units.iter().copied().filter(|&t| takes_army(g, p, t)).collect()
}

/// The assault fleet in port under switch `INVASION` (`invasion.rs`): it sails only complete --
/// when the forecast of the army aboard, landed on the plan's landing plot and attacking on its
/// next turn, takes the city with [`crate::invasion::BAR`] -- with the escorts present in port.
/// It waits while the plan's units are still coming aboard; it unloads and stands down when a city
/// of ours on the staging landmass is in peril, when the invasion is no longer prepared, or when
/// nothing more can come aboard (a transport lost, the force needed elsewhere): it never sails a
/// remnant. True if it does not sail this turn.
fn invasion_fleet_waits(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx, amph: &Amph) -> bool {
    let p = v.p;
    if crate::invasion::home_in_peril(g, v, here) {
        stand_down(g, p, grp, here, "peril");
        return true;
    }
    let Some(plan) = amph.plan.clone().filter(|pl| pl.affordable) else {
        stand_down(g, p, grp, here, "not_prepared");
        return true;
    };
    // The ships that sail together: those that go where this one goes (the group moves only where
    // every ship can: a Trireme beside ocean ships held the fleet on the coast, going to and fro).
    let Some(lead) = g.group_get_head_unit(grp).map(|h| g.units[h].unit_type) else { return true };
    let blocked = |a: UnitType, b: UnitType| g.d.units[b].terrain_impassable.iter_enumerated().any(|(t, &imp)| imp && g.d.terrains[t].water && !g.d.units[a].terrain_impassable[t]);
    let ships: Vec<UnitId> = invasion_ships(g, p, here).into_iter().filter(|&t| !blocked(lead, g.units[t].unit_type) && !blocked(g.units[t].unit_type, lead)).collect();
    let aboard: Vec<UnitId> = ships.iter().flat_map(|&t| g.unit_get_cargo_units(t)).filter(|&c| crate::military::is_army_unit(g, c)).collect();
    let extras = crate::invasion::enemy_support(g, p, amph.plot);
    let war = crate::invasion::war_test(g, p, amph.owner);
    let est = crate::invasion::take(g, Some(&v.forecasts), &aboard, plan.landing, amph.plot, &extras, war);
    let p_take = est.map_or(0, |e| e.p_take);
    // A war still being prepared: the fleet, loaded, waits for the declaration (the army in port
    // is the army at the border that declares it: `diplomacy::manage`, WAR_STAGING).
    // (The force with its margin aboard, `invasion::FORCE_MARGIN_PCT`, and the forecast at the bar.)
    let complete = aboard.len() as i32 >= plan.force && p_take >= crate::invasion::BAR;
    if complete && !g.at_war(v.team, g.players[amph.owner].team) {
        crate::trace!(g, p, "assault fleet at {:?} ready for {:?} ({} aboard, take {} per mille): waits for the war", g.map.xy(here), g.map.xy(amph.plot), aboard.len(), p_take);
        g.tel_decision(p, "invasion", "fleet_wait", "war", aboard.len() as i64, String::new);
        skip(g, grp);
        return true;
    }
    if complete {
        let (joined, escorts) = fleet_sail(g, p, grp, here, &ships);
        crate::trace!(g, p, "assault fleet at {:?} sails complete for {:?}: {} aboard (plan {}), take {} per mille, {} more transports, {} escorts; ships {:?}", g.map.xy(here), g.map.xy(amph.plot), aboard.len(), plan.force, p_take, joined, escorts, g.groups[grp].units.iter().map(|&o| (o, g.d.units[g.units[o].unit_type].base.type_.clone(), g.unit_moves_left(o))).collect::<Vec<_>>());
        g.tel_decision(p, "invasion", "sail", "complete", aboard.len() as i64, String::new);
        if escorts > 0 {
            g.tel_decision(p, "military", "fleet_escorted", "fleet", escorts as i64, String::new);
        }
        if g.telemetry.on() {
            if let Some(e) = est {
                let team = v.team;
                let pr = ffh_core::telemetry::Prediction::new("invasion", ffh_core::telemetry::Outcome::CityCapturedBy { city: amph.city, team }, INVASION_HORIZON, e.p_take / 10);
                let (force, ships_n, extras_n, barb) = (plan.force as i64, joined as i64 + 1, extras.len() as i64, g.player_is_barbarian(amph.owner));
                let (cx, cy) = g.map.xy(amph.plot);
                g.tel_prediction(p, pr.score(e.p_take as i64).acted(true), || {
                    ffh_core::telemetry::Obj::new()
                        .i("x", cx as i64)
                        .i("y", cy as i64)
                        .i("aboard", aboard.len() as i64)
                        .i("force", force)
                        .i("ships", ships_n)
                        .i("escorts", escorts as i64)
                        .i("support", extras_n)
                        .i("n_def", e.n_def as i64)
                        .i("own_lost_x100", e.own_lost_x100 as i64)
                        .b("barbarian", barb)
                        .end()
                });
            }
        }
        return false;
    }
    // Still coming aboard: the plan's units walking to the port or in it, with room for them.
    let room: i32 = ships.iter().map(|&t| free_room(g, t)).sum();
    let coming: i32 = plan.committed.iter().filter(|&&o| g.units.contains(o) && !g.unit_is_cargo(o)).count() as i32;
    let ships_coming = ships_coming(g, p, here, amph.staging_plot);
    if coming > 0 && (room > 0 || ships_coming > 0) {
        crate::trace!(g, p, "assault fleet at {:?} waits: {} aboard of {} (take {} per mille), {} coming, room {}, {} ships coming", g.map.xy(here), aboard.len(), plan.force, p_take, coming, room, ships_coming);
        g.tel_decision(p, "invasion", "fleet_wait", "", aboard.len() as i64, String::new);
        skip(g, grp);
        return true;
    }
    stand_down(g, p, grp, here, "incomplete");
    true
}

/// The loaded transports in port on `here` (of `ships`) and our idle warships there join the
/// fleet `grp`: (transports joined, escorts).
fn fleet_sail(g: &mut Game, p: PlayerId, grp: GroupId, here: PlotIdx, ships: &[UnitId]) -> (i32, i32) {
    let mut joined = 0;
    let mut escorts = 0;
    for &o in &g.map.plots[here].units.clone() {
        if g.units[o].owner != p || g.units[o].group == Some(grp) || g.unit_get_domain_type(o) != DomainType::DOMAIN_SEA || g.unit_is_cargo(o) {
            continue;
        }
        let info = &g.d.units[g.units[o].unit_type];
        let loaded = ships.contains(&o) && army_aboard(g, o) > 0;
        let warship = !is_transport_type(info) && info.attack_rating() > 0 && g.units[o].ai_type != Some(UnitAIType::UNITAI_EXPLORE_SEA) && g.unit_moves_left(o) == g.unit_max_moves(o);
        if !(loaded || warship) || !g.unit_can_join_group(o, here, grp) {
            continue;
        }
        g.unit_join_group(o, Some(grp), true);
        if g.units[o].group == Some(grp) {
            joined += i32::from(loaded);
            escorts += i32::from(warship);
        }
    }
    (joined, escorts)
}

/// `invasion`: the fleet that sails takes the city within this many turns of sailing (the
/// prediction ledger, docs/CALIBRATION.md).
pub const INVASION_HORIZON: i32 = 10;

/// Under switch `INVASION`, a committed stack in the staging port boards only once the plan's
/// whole force is in port (on the plot or aboard) and the transports there have room for it, so
/// the force goes aboard in one turn and the fleet sails complete; until then it waits in port.
fn invasion_boards(g: &mut Game, p: PlayerId, grp: GroupId, u: UnitId, here: PlotIdx, amph: &Amph) {
    let Some(plan) = amph.plan.as_ref() else { return skip(g, grp) };
    let in_port = plan.committed.iter().filter(|&&o| g.units.contains(o) && g.unit_plot(o) == here).count() as i32;
    let to_board = plan.committed.iter().filter(|&&o| g.units.contains(o) && g.unit_plot(o) == here && !g.unit_is_cargo(o)).count() as i32;
    let room: i32 = invasion_ships(g, p, here).iter().map(|&t| free_room(g, t)).sum();
    if in_port >= plan.force && room >= to_board {
        // The plan's units, all of them at once (not the rest of their stacks: the forecast is of
        // these units).
        // (The ships that go everywhere first: a fleet sails as ships of one reach.)
        let mut ships = invasion_ships(g, p, here);
        ships.sort_by_key(|&t| (g.d.units[g.units[t].unit_type].terrain_impassable.iter_enumerated().filter(|&(tt, &imp)| imp && g.d.terrains[tt].water).count(), t));
        for &o in &plan.committed {
            if !g.units.contains(o) || g.unit_plot(o) != here || g.unit_is_cargo(o) {
                continue;
            }
            if let Some(&t) = ships.iter().find(|&&t| g.unit_can_load_unit(o, t, here)) {
                crate::trace!(g, p, "assault unit {:?} boards {:?} at {:?}", o, t, g.map.xy(here));
                g.unit_load_unit(o, t);
            }
        }
        g.tel_decision(p, "invasion", "board", "", to_board as i64, String::new);
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        let _ = u;
        return;
    }
    crate::trace!(g, p, "assault stack {:?} waits in port at {:?}: {} of {} in port, room {} for {}", grp, g.map.xy(here), in_port, plan.force, room, to_board);
    g.tel_decision(p, "invasion", "port_wait", "", in_port as i64, String::new);
    skip(g, grp);
}

/// A committed army group boards the transport waiting in the staging port (the whole stack,
/// like a settler's escort), else waits for one to be built or to arrive.
fn board(g: &mut Game, p: PlayerId, grp: GroupId, u: UnitId, here: PlotIdx) {
    let ship = g.map.plots[here].units.iter().copied().find(|&t| takes_army(g, p, t) && g.unit_can_load_unit(u, t, here));
    if let Some(t) = ship {
        crate::trace!(g, p, "assault unit {:?} boards {:?} at {:?}", u, t, g.map.xy(here));
        let others: Vec<UnitId> = g.groups[grp].units.iter().copied().filter(|&o| o != u).collect();
        g.unit_load_unit(u, t);
        for o in others {
            if g.units.contains(o) && g.unit_can_load_unit(o, t, here) {
                g.unit_load_unit(o, t);
            }
        }
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
    } else {
        crate::trace!(g, p, "assault unit {:?} waits for a ship at {:?}", u, g.map.xy(here));
        skip(g, grp);
    }
}

/// Is a second wave on its way to the landed stack: an army aboard a transport of ours or in boats, or the
/// invasion prepared (switch `INVASION` off: with a way across, [`Amph::carried`]) with units of its force
/// still on the staging side?
fn second_wave(g: &Game, v: &View, amph: &Amph) -> bool {
    let p = v.p;
    let at_sea = g.players[p].units.iter().any(|&t| g.units.contains(t) && is_transport_type(&g.d.units[g.units[t].unit_type]) && army_aboard(g, t) > 0);
    at_sea || !army_crossing(g, p, amph.plot).is_empty() || amph.prepared(g, p) && amph.carried && !committed_groups(g, v, amph).is_empty()
}

/// A stack landed on the target's landmass takes the city. Successive trips land only the
/// ship's cargo, so a lone stack rarely covers a city; the landed units therefore concentrate on
/// one rally plot next to the city (`military::army` merges army units sharing a plot) and the
/// massed stack strikes once it can take the city -- or holds, rather than throwing itself away,
/// when the revealed defenders are too strong (reusing `military::field_sim`/`field_go`/`assault`).
fn assault_landed(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, amph: &Amph) -> bool {
    let here = g.unit_plot(u);
    let tp = amph.plot;
    let (tx, ty) = g.map.xy(tp);
    // Land plots beside the city we can stand on, and how many of our army units each holds.
    let mut adj: Vec<(PlotIdx, i32)> = Vec::new();
    for dir in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(tx, ty, DirectionType::from_usize(dir)) else { continue };
        if g.plot_is_water(q) || g.plot_is_impassable(q) || g.map.plots[q].plot_city.is_some() {
            continue;
        }
        if q != here && !g.unit_can_move_into(u, q, false, false, false) {
            continue;
        }
        let ours = g.map.plots[q].units.iter().filter(|&&o| g.units[o].owner == v.p && crate::military::is_army_unit(g, o)).count() as i32;
        adj.push((q, ours));
    }
    // Rally on the adjacent plot already holding the most of our army (ties: best defence, then
    // lowest index) that this stack has a way to, so the trickle of landings piles onto one plot and
    // merges.
    adj.sort_by_key(|&(q, n)| std::cmp::Reverse((n, g.plot_defense_modifier(q, Some(v.team), true), std::cmp::Reverse(q))));
    let rally = adj.iter().map(|&(q, _)| q).find(|&q| has_way(g, grp, q));
    let dist = {
        let (hx, hy) = g.map.xy(here);
        g.plot_distance(hx, hy, tx, ty)
    };
    if dist <= 1 {
        // Beside the city: strike if this (merged) stack can take it, else gather on the rally
        // plot for the next landings (a lone unit beside a strong city must not be thrown away).
        let mut hopeless = false;
        let can_strike = if crate::military::forecast_on(g, v.p) {
            let rule = crate::military::Rule::Field { city: true, capture: true, fought: false, hurt: false };
            let attacks = crate::military::pool_attack(g, v.p, here, tp);
            !attacks.is_empty() && {
                let call = crate::military::field_call(g, v, v.p, &attacks, tp, rule, Some("landing"), || crate::military::field_sim(g, grp, tp).map(|s| (crate::military::field_go(&s, true, true, false, false), s)));
                crate::trace!(g, v.p, "landed stack {:?} on {:?}: {:?}", grp, g.map.xy(tp), call);
                // (`why` first: a hopeless attack has an estimate only while telemetry records.)
                hopeless = call.why == "hopeless" || call.est.is_some_and(|e| e.p_take == 0);
                call.go
            }
        } else {
            crate::military::field_sim(g, grp, tp).is_some_and(|s| crate::military::field_go(&s, true, true, false, false))
        };
        if can_strike {
            let name = g.cities[amph.city].name.clone();
            crate::trace!(g, v.p, "landed stack {:?} ({} units) assaults {} at {:?}", grp, g.groups[grp].units.len(), name, g.map.xy(tp));
            crate::military::assault(g, v, grp, tp);
            let taken = !g.cities.contains(amph.city) || g.cities[amph.city].owner == v.p;
            crate::trace!(g, v.p, "landed assault on {}: {}", name, if taken { "taken" } else { "holds" });
        } else if rally.is_some_and(|r| r != here) {
            move_to(g, grp, rally.unwrap(), 0);
        } else if crate::invasion::on(g, v.p) && !second_wave(g, v, amph) {
            // Switch `INVASION`: the forecast fell under the bar (the garrison grew) and no second
            // wave is being prepared: dig in on the best ground beside the city. (It does not
            // re-embark, though the rules let it step from the shore onto a ship with `MOVE_BOATS`.)
            crate::trace!(g, v.p, "landed stack {:?} digs in next to {:?}: no second wave", grp, g.map.xy(tp));
            g.tel_decision(v.p, "invasion", "landed", "dig_in", 1, String::new);
            hold(g, grp);
        } else if !crate::invasion::on(g, v.p) && !second_wave(g, v, amph) && !g.city_siege_counts(amph.city) {
            // Nobody comes to help, and the siege does not wear the garrison down: a stack that cannot take
            // the city goes home, aboard a ship beside it or in boats; one that may yet, or has no way home,
            // digs in and heals.
            if hopeless && crate::stranded::withdraw(g, grp, u, here) {
                return true;
            }
            crate::trace!(g, v.p, "landed stack {:?} digs in next to {:?}: no second wave", grp, g.map.xy(tp));
            g.tel_decision(v.p, "military", "landed", "dig_in", 1, String::new);
            hold(g, grp);
        } else {
            if crate::invasion::on(g, v.p) {
                g.tel_decision(v.p, "invasion", "landed", "wait_wave", 1, String::new);
            }
            // Wait awake for the next landings to pile on (fortifying would stop re-evaluation).
            skip(g, grp);
        }
        finish(g, grp);
        return true;
    }
    // Inland (or landed a step away): move to the rally plot next to the city, else to the city.
    if let Some(q) = rally {
        move_to(g, grp, q, 0);
    } else if g.group_find_path(grp, here, tp, MOVE_IGNORE_DANGER).is_some() {
        move_to(g, grp, tp, MOVE_IGNORE_DANGER);
    } else {
        // No way to the city from here (a peak, closed land): the stack has other work.
        return false;
    }
    finish(g, grp);
    true
}

/// Is the invasion of team `target` ready to sail: the force the fleet sails with (`fleet_waits`,
/// [`force_required`]) aboard the transports in the staging port (in it, when it crosses in boats) or landed? Not for a team we can reach by
/// land (`by_land`; against it the army stages on land, `diplomacy::staged_army`). With switch
/// `INVASION`: its plan affordable and the plan's force aboard. For a war across the water this is the
/// army at the border (`diplomacy::manage`, WAR_STAGING): the war is declared and the fleet sails.
pub fn invasion_ready(g: &Game, p: PlayerId, target: TeamId, by_land: bool) -> bool {
    let team = g.players[p].team;
    let invasion = crate::invasion::on(g, p);
    if !invasion && by_land {
        return false;
    }
    let Some(other) = crate::diplomacy::team_leader(g, target) else { return false };
    let Some(amph) = amphibious_city(g, p, other) else { return false };
    let mut aboard: i32 = invasion_ships(g, p, amph.staging_plot).iter().map(|&t| army_aboard(g, t)).sum();
    if !invasion {
        if amph.boats {
            // (Those who cross in boats wait ashore.)
            aboard += army_in_port(g, p, amph.staging_plot).len() as i32;
        }
        return aboard + amph.landed >= force_required(g, team, &amph);
    }
    let Some(plan) = amph.plan.as_ref().filter(|pl| pl.affordable) else { return false };
    aboard >= plan.force
}

/// Switch `INVASION`: is unit `u` (an army stack's head) on the invasion target's landmass, next
/// to the target city? Such a stack decides on the city first (`military::army`).
pub fn landed_beside(g: &Game, v: &View, u: UnitId) -> bool {
    let Some(amph) = v.amphibious.as_ref() else { return false };
    if !crate::invasion::on(g, v.p) || !g.cities.contains(amph.city) || g.cities[amph.city].owner == v.p {
        return false;
    }
    let here = g.unit_plot(u);
    let ((x, y), (tx, ty)) = (g.map.xy(here), g.map.xy(amph.plot));
    g.map.plots[here].area == g.map.plots[amph.plot].area && g.plot_distance(x, y, tx, ty) <= 1
}

/// A committed stack in the staging port of an assault in boats ([`Amph::boats`]): it leaves once the
/// force the target needs is in port, on its way or landed, so all of it crosses together, unless the
/// forecast gives that force no chance; or once those here take the city by the forecast
/// (`invasion::BAR`; [`LAST_BAR`] once all that can come are in port and nobody has for long): the need counts
/// twice the garrison we see, however weak it is. Until then, and while the war is still being prepared, it
/// waits; a force that gives up is not asked ([`gives_up`]). False when the force is across without it: it
/// has other work.
fn boats_board(g: &mut Game, v: &View, grp: GroupId, here: PlotIdx, amph: &Amph) -> bool {
    let p = v.p;
    // (Counted now: the stacks before this one have left this turn.)
    let mut force = army_crossing(g, p, amph.plot);
    force.extend(army_near_city(g, p, amph.plot));
    if force.len() as i32 >= amph.need {
        return false;
    }
    force.extend(army_in_port(g, p, here));
    let have = force.len() as i32;
    let required = force_required(g, v.team, amph);
    let at_war = g.at_war(v.team, g.players[amph.owner].team);
    let all_here = || committed_groups(g, v, amph).iter().all(|&gr| g.group_plot(gr) == Some(here) && !any_young(g, &g.groups[gr].units));
    let go = at_war
        && match chance(g, v, amph, force) {
            Some(take) => take >= crate::invasion::BAR || have >= required && take > 0 || take >= LAST_BAR && all_here(),
            None => have >= required,
        };
    if go && cross(g, grp, here, amph.plot, BOATS_ASSAULT) {
        crate::trace!(g, p, "assault stack {:?} leaves {:?} in boats for {:?}: {} of {} needed", grp, g.map.xy(here), g.map.xy(amph.plot), have, required);
        g.tel_decision(p, "military", "boats_assault", "leave", have as i64, String::new);
        return true;
    }
    crate::trace!(g, p, "assault stack {:?} waits at {:?} to cross in boats: {} of {} needed", grp, g.map.xy(here), have, required);
    g.tel_decision(p, "military", "boats_assault", "wait", have as i64, String::new);
    skip(g, grp);
    true
}

/// Land group `grp` goes in boats to the coast beside the city on `cp`, if a way of at most `turns` turns
/// leads there: to the plot where most of our army is or goes, then the nearest, then the best ground. Its
/// mission is the assault on the city, which it keeps until it lands ([`crossing_to`]). True if its turn is over.
fn cross(g: &mut Game, grp: GroupId, here: PlotIdx, cp: PlotIdx, turns: i32) -> bool {
    let Some(head) = g.group_get_head_unit(grp) else { return false };
    if !g.groups[grp].units.iter().all(|&o| g.unit_can_use_boats(o)) {
        return false;
    }
    let (p, team) = (g.units[head].owner, g.unit_get_team(head));
    let bound = |l: PlotIdx| {
        let to = g.map.xy(l);
        let ashore = g.map.plots[l].units.iter().filter(|&&o| g.units[o].owner == p && crate::military::is_army_unit(g, o)).count();
        let coming: usize = g.players[p]
            .groups
            .iter()
            .filter(|&&gr| gr != grp && g.groups.contains(gr) && crossing_to(g, gr) == Some(cp) && g.groups[gr].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_MOVE_TO && (m.data1, m.data2) == to))
            .map(|&gr| g.groups[gr].units.len())
            .sum();
        ashore + coming
    };
    let best = landing_ground(g, cp)
        .into_iter()
        .filter_map(|l| {
            let path = g.group_find_path(grp, here, l, MOVE_BOATS | MOVE_IGNORE_DANGER).filter(|path| path.turns <= turns)?;
            Some(((bound(l), std::cmp::Reverse(path.turns), g.plot_defense_modifier(l, Some(team), true), std::cmp::Reverse(l)), l))
        })
        .max();
    let Some((_, site)) = best else { return false };
    let (x, y) = g.map.xy(site);
    let assault = Some(MissionAIType::MISSIONAI_ASSAULT);
    g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, x, y, MOVE_BOATS | MOVE_IGNORE_DANGER, false, false, assault, Some(cp), Some(head));
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        if g.group_plot(grp) == Some(here) && !g.plot_is_water(here) {
            g.group_ai_set_mission_ai(grp, None, None, None);
            return false; // (It did not leave.)
        }
        let unit = g.group_get_head_unit(grp);
        g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, assault, Some(cp), unit);
    }
    true
}

/// One decision for an army stack when an amphibious invasion is on. True if it was handled
/// (board for the crossing, or take the city once landed); false to leave the stack to the
/// normal land logic (`military::army`).
pub fn amphibious(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let p = v.p;
    let Some(amph) = v.amphibious.clone() else { return false };
    if !g.cities.contains(amph.city) || g.cities[amph.city].owner == p {
        return false;
    }
    let here = g.unit_plot(u);
    // Landed on the target's landmass: take the city.
    if g.map.plots[here].area == g.map.plots[amph.plot].area {
        return assault_landed(g, v, grp, u, &amph);
    }
    // On the staging side: only the committed stacks march to the port and board.
    if !committed(g, v, &amph, grp) {
        return false;
    }
    if here == amph.staging_plot {
        if crate::invasion::on(g, p) {
            invasion_boards(g, p, grp, u, here, &amph);
        } else if amph.boats {
            return boats_board(g, v, grp, here, &amph);
        } else if g.at_war(v.team, g.players[amph.owner].team) && chance(g, v, &amph, whole_force(g, p, &amph, &assault_cargo(g, p, &amph), &committed_groups(g, v, &amph))) == Some(0) {
            // (The fleet would put it ashore again, `landing_hopeless`: it waits for more to come.)
            skip(g, grp);
        } else {
            board(g, p, grp, u, here);
        }
    } else {
        // (A plan's unit without a way is left to the land logic.)
        let Some(flags) = crate::units::route_flags(g, grp, amph.staging_plot) else { return false };
        move_to(g, grp, amph.staging_plot, flags);
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
    }
    true
}

// ----------------------------------------------------------------------------
// Production: an assault fleet for the invasion
// ----------------------------------------------------------------------------

/// The army that can board in the staging port or has boarded: our army units on its landmass with a
/// way to it ([`committed_groups`] takes no others), those aboard our ships, and those landed next to the
/// target (without these two the port would train a new force after every sailing). Counted only until
/// the assault's `need` is there.
fn staging_army(g: &Game, p: PlayerId, amph: &Amph) -> i32 {
    let area = g.map.plots[amph.staging_plot].area;
    let mut n = amph.landed;
    for &gr in &g.players[p].groups {
        if n >= amph.need {
            break;
        }
        // (Those on their way over the staging landmass count among the landed.)
        if !g.groups.contains(gr) || crossing_to(g, gr) == Some(amph.plot) {
            continue;
        }
        let army = move || g.groups[gr].units.iter().copied().filter(move |&u| crate::military::is_army_unit(g, u));
        let ashore = army().filter(|&u| !g.unit_is_cargo(u) && g.map.plots[g.unit_plot(u)].area == area).count() as i32;
        n += army().filter(|&u| g.unit_is_cargo(u)).count() as i32;
        if ashore > 0 && comes_to_port(g, gr, amph.staging_plot) {
            n += ashore;
        }
    }
    n
}

/// Production hook for the staging port: with no army there at all ([`staging_army`]) an attacker
/// first; then the transports to carry the force the assault needs in one wave ([`ship_wanted`]), then attackers up to that force (capped, so the port does not build endlessly).
pub fn assault_production(g: &Game, c: CityId) -> Option<Choice> {
    let p = g.cities[c].owner;
    if g.player_is_barbarian(p) {
        return None;
    }
    let amph = amphibious_target(g, p)?;
    // Only the staging port (`Amph::staging`) builds the fleet.
    if c != amph.staging {
        return None;
    }
    if crate::invasion::on(g, p) {
        // The plan (invasion.rs): nothing for an invasion that is not affordable; else the
        // transports for the whole force in one wave, then the attackers the staging side lacks.
        let plan = amph.plan.as_ref().filter(|pl| pl.affordable)?;
        if plan.ships_needed > 0 {
            if let Some(u) = best_unit(g, c, Role::Transport) {
                return Some(Choice::Train(u, UnitAIType::UNITAI_ASSAULT_SEA));
            }
        }
        if plan.staging_units < plan.force {
            if let Some(u) = best_unit(g, c, Role::CityAttack).or_else(|| best_unit(g, c, Role::Attack)) {
                return Some(Choice::Train(u, UnitAIType::UNITAI_ATTACK));
            }
        }
        return None;
    }
    if !amph.carried {
        return None;
    }
    // No fleet for an army that is not there (it may stand on another landmass, from which it
    // never boards here).
    let army = staging_army(g, p, &amph);
    if army == 0 {
        if let Some(choice) = attacker(g, c) {
            return Some(choice);
        }
    }
    if let Some(u) = ship_wanted(g, p, c, &amph) {
        return Some(Choice::Train(u, UnitAIType::UNITAI_ASSAULT_SEA));
    }
    // Enough attackers for one assault (defenders x2, from `need`), of those that can board here.
    if army < amph.need {
        return attacker(g, c);
    }
    None
}

/// The soldier the staging port `c` trains for the assault.
fn attacker(g: &Game, c: CityId) -> Option<Choice> {
    best_unit(g, c, Role::CityAttack).or_else(|| best_unit(g, c, Role::Attack)).map(|u| Choice::Train(u, UnitAIType::UNITAI_ATTACK))
}

/// The transport the staging port `c` should train now for the assault on `amph`, if one is missing (one in
/// training counts).
/// Transports dedicated to the assault (settlers' transports are often busy ferrying settlers
/// and never free to carry the army, so the assault wants its own). Enough to carry the
/// whole assault force in one wave -- a single transport only trickles a few units per trip,
/// which rarely masses enough on the beach to take a defended city; a fleet lands the force
/// fast enough to strike. None for a force that crosses in boats, and none for one that can never be carried
/// ([`Amph::carried`]).
fn ship_wanted(g: &Game, p: PlayerId, c: CityId, amph: &Amph) -> Option<UnitType> {
    if amph.boats || !amph.carried {
        return None;
    }
    let u = best_unit(g, c, Role::Transport)?;
    (assault_capacity(g, p, amph.staging_plot, g.d.units[u].cargo_space.max(1)) < amph.need).then_some(u)
}

/// One decision for a transport led by `u`.
pub fn transport(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let p = v.p;
    let here = g.unit_plot(u);
    if g.groups[grp].units.len() > 1 && g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) && g.groups[grp].units.iter().all(|&t| g.unit_get_cargo_units(t).is_empty()) {
        // An assault fleet back in port, empty: each ship on its own again.
        for o in g.groups[grp].units.clone() {
            if o != u {
                g.unit_join_group(o, None, true);
            }
        }
    }
    // (A fleet's cargo is what all its transports carry.)
    let cargo: Vec<UnitId> = g.groups[grp].units.iter().flat_map(|&t| g.unit_get_cargo_units(t)).collect();
    let carries_settler = cargo.iter().any(|&c| g.d.units[g.units[c].unit_type].found);
    // A land fighter aboard (not a settler): an assault to land on an enemy coast.
    let carries_army = !carries_settler
        && cargo.iter().any(|&c| {
            let info = &g.d.units[g.units[c].unit_type];
            !info.found && info.attack_rating() > 0 && g.unit_get_domain_type(c) == DomainType::DOMAIN_LAND
        });
    crate::trace!(g, p, "transport {:?} at {:?}: cargo {} (settler {}, army {}), moves {}", u, g.map.xy(here), cargo.len(), carries_settler, carries_army, g.unit_moves_left(u));
    if carries_army {
        if let Some(amph) = v.amphibious.clone() {
            if fleet_waits(g, v, grp, u, &amph) {
                return;
            }
            // At sea it lands only as the assault's fleet, or with the whole force: an army picked up
            // overseas goes home.
            let in_port = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
            let assault = in_port || crate::invasion::on(g, p) || sails_for(g, grp, &amph) || {
                let aboard: i32 = g.groups[grp].units.iter().map(|&t| army_aboard(g, t)).sum();
                !amph.boats && aboard + amph.landed >= force_required(g, v.team, &amph)
            };
            if !assault || !g.at_war(v.team, g.players[amph.owner].team) {
                // Or with no war to land in (the target has changed, or peace was made): to the
                // staging port, to wait there for the war, or to the nearest port.
                if has_way(g, grp, amph.staging_plot) {
                    sail(g, grp, amph.staging_plot);
                } else {
                    port(g, p, grp, here);
                }
                return;
            }
            // (A fleet that sails now has gathered more ships: their cargo lands too.)
            let cargo: Vec<UnitId> = g.groups[grp].units.iter().flat_map(|&t| g.unit_get_cargo_units(t)).collect();
            if landing_hopeless(g, v, &amph, &cargo) {
                crate::trace!(g, p, "assault fleet at {:?} turns back: no chance to take {:?}", g.map.xy(here), g.map.xy(amph.plot));
                g.tel_decision(p, "military", "fleet_turns_back", "hopeless", cargo.len() as i64, String::new);
                port(g, p, grp, here);
                return;
            }
            transport_assault(g, v, grp, u, &amph, &cargo);
            if alive(g, grp) && !crate::invasion::on(g, p) {
                // (The fleet keeps its target while it carries its army, as `sail_to` does under the switch:
                // an empty one may take a stranded army aboard.)
                let loaded = g.groups[grp].units.iter().any(|&t| army_aboard(g, t) > 0);
                let (kind, to) = if loaded { (Some(MissionAIType::MISSIONAI_ASSAULT), Some(amph.plot)) } else { (None, None) };
                g.group_ai_set_mission_ai(grp, kind, to, None);
            }
            return;
        }
        // The target is gone: carry the army back to port and unload (below).
    }
    if carries_settler {
        // The best site we can sail next to, of those the settler boarded for.
        if let Some((site, water)) = ship_site(ai, g, v, u) {
            v.claimed.push(site);
            if water == here {
                // Land: settler first, then the escort.
                crate::trace!(g, p, "transport {:?} lands its cargo on {:?}", u, g.map.xy(site));
                let mut cargo = cargo;
                cargo.sort_by_key(|&c| (!g.d.units[g.units[c].unit_type].found, c));
                for c in cargo {
                    if !g.units.contains(c) {
                        continue;
                    }
                    let Some(cg) = g.units[c].group else { continue };
                    g.group_clear_mission_queue(cg);
                    g.group_set_activity_type(cg, ActivityType::ACTIVITY_AWAKE);
                    move_to(g, cg, site, MOVE_IGNORE_DANGER);
                }
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    skip(g, grp);
                }
                return;
            }
            crate::trace!(g, p, "transport {:?} sails toward {:?}", u, g.map.xy(site));
            move_to(g, grp, water, 0);
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
            return;
        }
    }
    if !cargo.is_empty() {
        // Cargo we have no plan for (a settler no site of which this ship reaches, too): back to
        // port, unload there.
        if g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) {
            for t in g.groups[grp].units.clone() {
                if g.units.contains(t) && !g.unit_get_cargo_units(t).is_empty() {
                    g.unit_unload_all(t);
                }
            }
            hold(g, grp);
            return;
        }
    }
    if cargo.is_empty() {
        // An army of ours stranded overseas (stranded.rs): first.
        if pickup(g, v, grp, u, here) {
            return;
        }
        // A settler waits for a ship: the one that is there soonest fetches it, before the assault
        // (which has its own ships) takes it.
        if let Some(q) = settler_waiting(g, p) {
            if fetches_settler(ai, g, &mut v.flood, p, u, q) {
                if q == here {
                    skip(g, grp);
                } else {
                    move_to(g, grp, q, 0);
                    if alive(g, grp) && g.group_ready_to_move(grp, false) {
                        skip(g, grp);
                    }
                }
                return;
            }
        }
        // An assault is on: wait in the staging port for the army to board (it boards the ship
        // itself, like a settler and its escort). (A ship with no way there waits in its own port.)
        if let Some(staging) = v.amphibious.as_ref().map(|a| a.staging_plot) {
            if here != staging && has_way(g, grp, staging) {
                sail(g, grp, staging);
                return;
            }
        }
    }
    // Wait in port.
    port(g, p, grp, here);
}

/// The target cities' plots of our fleets at sea (switch `INVASION`): groups led by a transport
/// with an army aboard, outside our cities, whose mission is the assault on a plot (`sail_to`).
fn fleet_targets(g: &Game, p: PlayerId) -> Vec<PlotIdx> {
    let mut out = Vec::new();
    for &grp in &g.players[p].groups {
        if !g.groups.contains(grp) || g.groups[grp].ai_mission_ai_type != Some(MissionAIType::MISSIONAI_ASSAULT) {
            continue;
        }
        let Some(h) = g.group_get_head_unit(grp) else { continue };
        if g.unit_get_domain_type(h) != DomainType::DOMAIN_SEA || !g.groups[grp].units.iter().any(|&t| army_aboard(g, t) > 0) {
            continue;
        }
        if g.map.plots[g.unit_plot(h)].plot_city.is_some_and(|c| g.cities[c].owner == p) {
            continue;
        }
        if let Some(q) = g.group_ai_get_mission_ai_plot(grp) {
            if !out.contains(&q) {
                out.push(q);
            }
        }
    }
    out
}

/// The fleet `grp` sails toward `water` for the city on `target` (switch `INVASION`: the group's
/// mission is the assault on that plot, which keeps its target while it sails, `fleet_targets`).
fn sail_to(g: &mut Game, grp: GroupId, water: PlotIdx, target: PlotIdx) {
    let (x, y) = g.map.xy(water);
    let assault = Some(MissionAIType::MISSIONAI_ASSAULT);
    g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, x, y, 0, false, false, assault, Some(target), None);
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, assault, Some(target), None);
    }
}

/// The plots the fleet `grp` (led by `u`) reaches within 25 turns: with switch `INVASION`, those
/// every ship type in it reaches (a Trireme that cannot enter the ocean holds back a fleet of
/// ocean ships: the group moves only where all of them can), each at the slowest's turns; else
/// the head's. Only plots on the fleet's own waters ([`ship_waters`]).
fn fleet_reach(g: &Game, v: &mut View, grp: GroupId, u: UnitId) -> Vec<crate::reach::Reached> {
    let mut reach = v.flood.run(g, u, 25, false);
    let all = crate::invasion::on(g, v.p);
    let mut seen = vec![g.units[u].unit_type];
    for &o in g.groups[grp].units.iter().filter(|_| all) {
        let t = g.units[o].unit_type;
        if seen.contains(&t) {
            continue;
        }
        seen.push(t);
        let other = v.flood.run(g, o, 25, false);
        reach.retain_mut(|r| match other.iter().find(|x| x.plot == r.plot) {
            Some(x) => {
                r.turns = r.turns.max(x.turns);
                true
            }
            None => false,
        });
    }
    // (The flood crosses unknown land and ice: a coast behind them would be sailed for in vain, every turn.)
    let waters = ship_waters(g, grp, g.unit_plot(u));
    reach.retain(|r| waters[r.plot.idx()]);
    reach
}

/// A transport carrying an assault army sails to a water plot next to the target enemy city and
/// lands the army on a land plot beside it (the sail/land of `transport`'s settler branch, with
/// the landing sites being the land plots around the enemy city rather than a settle site).
fn transport_assault(g: &mut Game, v: &mut View, grp: GroupId, u: UnitId, amph: &Amph, cargo: &[UnitId]) {
    let p = v.p;
    let here = g.unit_plot(u);
    let (hx, hy) = g.map.xy(here);
    let tp = amph.plot;
    let (tx, ty) = g.map.xy(tp);
    // The target city's name for tracing: another of our stacks may capture or raze it earlier this
    // turn, leaving `amph.city` a stale slab index, so guard the read (only ever hit under tracing).
    let city_name = |g: &Game| if g.cities.contains(amph.city) { g.cities[amph.city].name.clone() } else { "a lost city".to_string() };
    // Land plots beside the city a land unit can disembark onto.
    let sample = cargo.iter().copied().find(|&c| g.unit_get_domain_type(c) == DomainType::DOMAIN_LAND);
    let army_on = |l: PlotIdx| g.map.plots[l].units.iter().filter(|&&o| g.units[o].owner == p && crate::military::is_army_unit(g, o)).count() as i32;
    let reach = fleet_reach(g, v, grp, u);
    // The landing site to disembark onto: whichever reachable land plot beside the city already
    // holds the most of our army (so successive landings pile onto one plot and merge into a stack
    // that can strike, the way `assault_landed` already rallies them), then the soonest reachable,
    // then the strongest ground. We still land whenever any plot is reachable -- only if none is do
    // we sail on toward the city -- so a trickle concentrates without ever failing to get ashore.
    let mut best: Option<(PlotIdx, PlotIdx, i32, i32)> = None; // (land site, water plot, our army, turns)
    for l in landing_ground(g, tp) {
        if sample.is_some_and(|c| !g.unit_can_move_into(c, l, false, false, false)) {
            continue;
        }
        let (lx, ly) = g.map.xy(l);
        let (water, turns) = if g.plot_is_water(here) && g.plot_distance(hx, hy, lx, ly) == 1 {
            (here, -1)
        } else {
            match reach
                .iter()
                .filter(|r| g.plot_is_water(r.plot) && g.map.plots[r.plot].revealed[v.team] && {
                    let (rx, ry) = g.map.xy(r.plot);
                    g.plot_distance(rx, ry, lx, ly) == 1
                })
                .min_by_key(|r| (r.turns, r.plot))
            {
                Some(r) => (r.plot, r.turns),
                None => continue,
            }
        };
        let a = army_on(l);
        let def = g.plot_defense_modifier(l, Some(v.team), true);
        // (Switch `INVASION`: the plan's landing plot first, the one its forecast attacks from.)
        let planned = |l: PlotIdx| amph.plan.as_ref().is_some_and(|pl| pl.landing == l);
        let key = (planned(l), a, std::cmp::Reverse(turns), def, std::cmp::Reverse(l));
        let better = best.map_or(true, |(bl, _, ba, bt)| key > (planned(bl), ba, std::cmp::Reverse(bt), g.plot_defense_modifier(bl, Some(v.team), true), std::cmp::Reverse(bl)));
        if better {
            best = Some((l, water, a, turns));
        }
    }
    let Some((site, water, _, _)) = best else {
        // No reachable coast yet: sail toward the city (the reached water plot nearest it).
        if let Some(r) = reach.iter().filter(|r| g.plot_is_water(r.plot) && r.turns > 0).min_by_key(|r| {
            let (rx, ry) = g.map.xy(r.plot);
            (g.plot_distance(rx, ry, tx, ty), r.turns, r.plot)
        }) {
            let (rx, ry) = g.map.xy(r.plot);
            if crate::invasion::on(g, p) && g.plot_distance(rx, ry, tx, ty) >= g.plot_distance(hx, hy, tx, ty) {
                // Switch `INVASION`: no nearer water to sail to (the coast beside the city is out of
                // these ships' reach): home, where the fleet stands down.
                crate::trace!(g, p, "assault fleet {:?} cannot reach the coast of {}: home", grp, city_name(g));
                g.tel_decision(p, "invasion", "abort", "no_coast", cargo.len() as i64, String::new);
                port(g, p, grp, here);
                if alive(g, grp) && g.group_ready_to_move(grp, false) {
                    skip(g, grp);
                }
                return;
            }
            crate::trace!(g, p, "assault transport {:?} sails toward {} at {:?}", u, city_name(g), g.map.xy(tp));
            if crate::invasion::on(g, p) {
                sail_to(g, grp, r.plot, tp);
            } else {
                move_to(g, grp, r.plot, 0);
            }
        }
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return;
    };
    if crate::invasion::on(g, p) && g.cities.contains(amph.city) {
        // Switch `INVASION`: a look every turn at sea, the last one before landing. The army
        // aboard, with ours already next to the city, against the garrison and its support as
        // they are now: under `ABORT_BAR` (the enemy massed while we sailed), the fleet does not
        // land; it sails home, where it stands down (`invasion_fleet_waits`).
        let (tx, ty) = g.map.xy(tp);
        let mut force: Vec<UnitId> = cargo.iter().copied().filter(|&c| g.units.contains(c) && crate::military::is_army_unit(g, c)).collect();
        for &o in &g.players[p].units {
            if !force.contains(&o) && !g.unit_is_cargo(o) && crate::military::is_army_unit(g, o) {
                let q = g.unit_plot(o);
                let (ox, oy) = g.map.xy(q);
                if g.map.plots[q].area == g.map.plots[tp].area && g.plot_distance(ox, oy, tx, ty) <= 1 {
                    force.push(o);
                }
            }
        }
        let extras = crate::invasion::enemy_support(g, p, tp);
        let war = crate::invasion::war_test(g, p, amph.owner);
        // (From the plan's landing plot, as the fleet's sailing was decided.)
        let from = amph.plan.as_ref().map_or(site, |pl| pl.landing);
        let est = crate::invasion::take(g, Some(&v.forecasts), &force, from, tp, &extras, war);
        let p_take = est.map_or(0, |e| e.p_take);
        if p_take < crate::invasion::ABORT_BAR {
            crate::trace!(g, p, "assault fleet {:?} does not land next to {}: take {} per mille with {} units ({} support); home", grp, city_name(g), p_take, force.len(), extras.len());
            g.tel_decision(p, "invasion", "abort", "at_sea", force.len() as i64, String::new);
            port(g, p, grp, here);
            if alive(g, grp) && g.group_ready_to_move(grp, false) {
                skip(g, grp);
            }
            return;
        }
    }
    if water == here {
        crate::trace!(g, p, "assault transport {:?} lands its army on {:?} next to {}", u, g.map.xy(site), city_name(g));
        if crate::invasion::on(g, p) {
            g.tel_decision(p, "invasion", "land", "", cargo.len() as i64, String::new);
        }
        for c in cargo.iter().copied() {
            if !g.units.contains(c) {
                continue;
            }
            let Some(cg) = g.units[c].group else { continue };
            g.group_clear_mission_queue(cg);
            g.group_set_activity_type(cg, ActivityType::ACTIVITY_AWAKE);
            move_to(g, cg, site, MOVE_IGNORE_DANGER);
        }
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return;
    }
    crate::trace!(g, p, "assault transport {:?} sails toward the coast of {} ({:?})", u, city_name(g), g.map.xy(site));
    if crate::invasion::on(g, p) {
        sail_to(g, grp, water, tp);
        return;
    }
    move_to(g, grp, water, 0);
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
}

/// The group moves toward `to`, or ends its turn if it does not.
fn sail(g: &mut Game, grp: GroupId, to: PlotIdx) {
    move_to(g, grp, to, 0);
    if alive(g, grp) && g.group_ready_to_move(grp, false) {
        skip(g, grp);
    }
}

/// The ship group waits in port: in the city of ours it lies in, else it sails to the nearest coastal
/// city of ours it has a way to (without one it stays).
pub(crate) fn port(g: &mut Game, p: PlayerId, grp: GroupId, here: PlotIdx) {
    if g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p) {
        hold(g, grp);
        return;
    }
    let (x, y) = g.map.xy(here);
    let mut ports: Vec<CityId> = g.players[p].cities.iter().copied().filter(|&c| is_coastal_city(g, c)).collect();
    ports.sort_by_key(|&c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c));
    let target = ports.into_iter().map(|c| g.city_plot(c)).find(|&q| has_way(g, grp, q));
    match target {
        Some(q) => sail(g, grp, q),
        None => skip(g, grp),
    }
}

/// A sea explorer: the reachable water plot that reveals the most, else it becomes a
/// transport (if it can carry) or waits in port. With cargo aboard (put there before explorers were
/// closed to it) it is a transport at once.
pub fn sea_explore(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) {
    let transports = is_transport_type(&g.d.units[g.units[u].unit_type]);
    let goal = if transports && g.unit_has_cargo(u) { None } else { sea_explore_target(g, v, u) };
    if let Some(q) = goal {
        v.claimed.push(q);
        move_to(g, grp, q, 0);
        if alive(g, grp) && g.group_ready_to_move(grp, false) {
            skip(g, grp);
        }
        return;
    }
    if transports {
        g.unit_ai_set_unit_ai_type(u, UnitAIType::UNITAI_SETTLER_SEA);
        // (A new AI type puts the unit in a group of its own.)
        if let Some(own) = g.units[u].group {
            transport(ai, g, v, own, u);
        }
        return;
    }
    // Nothing left to reveal: `units::play` gives a warship to `warships::play` (`explorer_done`).
    let here = g.unit_plot(u);
    port(g, v.p, grp, here);
}

/// Turns at sea to a sea explorer's goal.
const EXPLORE_VOYAGE: i32 = 10;

/// The sea explorer's next goal: the revealed water plot it has a way to (10 turns) that reveals the
/// most, per turn of travel, away from danger, the Maelstrom and other explorers' goals.
pub(crate) fn sea_explore_target(g: &Game, v: &mut View, u: UnitId) -> Option<PlotIdx> {
    let (flood, claimed, danger) = (&mut v.flood, &v.claimed, &v.danger);
    explore_goal(g, flood, u, |q| claimed.contains(&q) || danger[q.idx()] > 0)
}

/// Would one more sea explorer of type `ut` from the port on `from` find nothing to do: a ship of that
/// type we have near that port (it can come there within [`EXPLORE_VOYAGE`] turns) has no goal? Without
/// this a port would train one after another, each a transport as soon as it looks for a goal.
pub(crate) fn no_goal_for_explorer(g: &Game, p: PlayerId, ut: UnitType, from: PlotIdx) -> bool {
    let mut flood = crate::reach::Flood::default();
    g.players[p].units.iter().any(|&t| {
        g.units[t].unit_type == ut
            && flood.run_until(g, t, EXPLORE_VOYAGE, false, |r| r.plot == from).last().is_some_and(|r| r.plot == from)
            && g.units[t].group.is_some_and(|gr| has_way(g, gr, from))
            && explore_goal(g, &mut flood, t, |_| false).is_none()
    })
}

/// [`sea_explore_target`], leaving out the plots `skip` accepts.
fn explore_goal(g: &Game, flood: &mut crate::reach::Flood, u: UnitId, skip: impl Fn(PlotIdx) -> bool) -> Option<PlotIdx> {
    let team = g.unit_get_team(u);
    let mut goals: Vec<(PlotIdx, i32)> = Vec::new();
    for r in flood.run(g, u, EXPLORE_VOYAGE, false) {
        if r.turns == 0 || !g.plot_is_water(r.plot) || !g.map.plots[r.plot].revealed[team] || skip(r.plot) || g.plot_is_known_maelstrom(r.plot, team) {
            continue;
        }
        let (x, y) = g.map.xy(r.plot);
        let mut unrevealed = 0;
        for dx in -2..=2 {
            for dy in -2..=2 {
                if let Some(q) = g.plot_xy(x, y, dx, dy) {
                    if !g.map.plots[q].revealed[team] {
                        unrevealed += 1;
                    }
                }
            }
        }
        if unrevealed == 0 {
            continue;
        }
        goals.push((r.plot, unrevealed * 100 / (r.turns + 1)));
    }
    // Best score first; ties: the reach order (stable sort).
    goals.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
    first_with_a_sea_way(g, g.units[u].group?, goals).map(|(q, _)| q)
}

// ----------------------------------------------------------------------------
// Range and boats (docs/NAVAL.md, sections 3 and 8; a ship out of range or worn: `warships::to_port`)
// ----------------------------------------------------------------------------

/// Whether the AI keeps unit `u` off plot `q` at sea (docs/NAVAL.md, section 8; the rules' path
/// finder does the same for AI groups, `Game::path_ai_sea_blocked`): a land unit does not step
/// into boats (or aboard at sea) on its own; a ship in range does not leave its team's range.
pub(crate) fn sea_blocked(g: &Game, u: UnitId, q: PlotIdx) -> bool {
    if !g.plot_is_water(q) {
        return false;
    }
    match g.unit_get_domain_type(u) {
        DomainType::DOMAIN_LAND => g.unit_needs_boats(u, q),
        DomainType::DOMAIN_SEA => {
            let team = g.unit_get_team(u);
            !g.plot_in_sea_range(team, q) && g.unit_plot_opt(u).is_some_and(|at| g.plot_in_sea_range(team, at))
        }
        _ => false,
    }
}

/// The cities of ours a land group reaches in boats (`MOVE_BOATS`: over water in our range),
/// nearest first: the best of the 4 nearest by plot distance, by path turns; with a way to none of these,
/// the next nearest with one ([`crate::units::REFUSED_GOALS`] asked in all). `None` if none.
fn boats_home(g: &Game, p: PlayerId, grp: GroupId, here: PlotIdx) -> Option<PlotIdx> {
    let (x, y) = g.map.xy(here);
    let mut cities: Vec<(i32, CityId)> = g.players[p].cities.iter().map(|&c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c)).collect();
    cities.sort();
    let way = |&(_, c): &(i32, CityId)| {
        let cp = g.city_plot(c);
        g.group_find_path(grp, here, cp, MOVE_BOATS | MOVE_IGNORE_DANGER).map(|path| (path.turns, c, cp))
    };
    cities.iter().take(4).filter_map(way).min().or_else(|| cities.iter().take(crate::units::REFUSED_GOALS).skip(4).find_map(way)).map(|(_, _, cp)| cp)
}

/// How far (plots) a group in boats without a way home looks for land to step onto.
const SHORE_PLOTS: i32 = 8;

/// Land that group `grp`, in boats at `here` without a way home, can step onto: of the nearest plots it may
/// enter with no enemy on or near them, ours or nobody's before another team's, the soonest reached.
fn nearest_shore(g: &Game, v: &View, grp: GroupId, here: PlotIdx) -> Option<PlotIdx> {
    let (x, y) = g.map.xy(here);
    let mut shores: Vec<(bool, i32, PlotIdx)> = Vec::new();
    for dx in -SHORE_PLOTS..=SHORE_PLOTS {
        for dy in -SHORE_PLOTS..=SHORE_PLOTS {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            if g.plot_is_water(q) || g.plot_is_impassable(q) || !g.map.plots[q].revealed[v.team] || g.map.plots[q].plot_city.is_some() || v.danger_at(q) > 0 {
                continue;
            }
            if g.groups[grp].units.iter().all(|&u| g.unit_can_move_into(u, q, false, false, false)) {
                let (qx, qy) = g.map.xy(q);
                shores.push((g.plot_get_team(q).is_some_and(|o| o != v.team), g.plot_distance(x, y, qx, qy), q));
            }
        }
    }
    shores.sort();
    let way = |(foreign, _, q): (bool, i32, PlotIdx)| g.group_find_path(grp, here, q, MOVE_BOATS | MOVE_IGNORE_DANGER).map(|path| (foreign, path.turns, q));
    shores.into_iter().take(crate::units::REFUSED_GOALS).filter_map(way).min().map(|(_, _, q)| q)
}

/// Whether team `team` sees an enemy warship within `range` plots of `here`.
pub(crate) fn enemy_warship_near(g: &Game, team: TeamId, here: PlotIdx, range: i32) -> bool {
    let (x, y) = g.map.xy(here);
    for dx in -range..=range {
        for dy in -range..=range {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            if !g.plot_is_visible(q, team) {
                continue;
            }
            if g.map.plots[q].units.iter().any(|&o| g.unit_is_warship(o) && g.unit_is_enemy(o, Some(team), Some(q)) && !g.unit_is_invisible(o, team, false)) {
                return true;
            }
        }
    }
    false
}

/// The stranded army's way home in boats (section 8): where it would ask for a ship, it walks
/// home over water instead when a path in boats over water in our range reaches a city of ours and
/// no enemy warship we see is within 3 plots of it. True if it set out.
pub(crate) fn walk_home_in_boats(g: &mut Game, grp: GroupId, here: PlotIdx) -> bool {
    let Some(head) = g.group_get_head_unit(grp) else { return false };
    let p = g.units[head].owner;
    let team = g.unit_get_team(head);
    if enemy_warship_near(g, team, here, 3) {
        return false;
    }
    let Some(home) = boats_home(g, p, grp, here) else { return false };
    crate::trace!(g, p, "army {:?} ({} units) at {:?} goes home in boats to {:?}", grp, g.groups[grp].units.len(), g.map.xy(here), g.map.xy(home));
    g.tel_decision(p, "stranded", "boats_home", "overseas", 1, String::new);
    move_to(g, grp, home, MOVE_BOATS | MOVE_IGNORE_DANGER);
    if alive(g, grp) && g.group_ready_to_move(grp, true) {
        skip(g, grp);
    }
    // (It keeps to that city on its way, over islands too and when it walks on water: `reserves::at_sea`.)
    if alive(g, grp) && g.group_plot(grp) != Some(home) {
        g.group_ai_set_mission_ai(grp, Some(MissionAIType::MISSIONAI_GUARD_CITY), Some(home), None);
    }
    true
}

/// A land group of ours in boats (section 8): a settler's goes on to its site
/// (`expansion::settler_in_boats`), an army on its way to attack a city ([`cross`]) to its coast, also from
/// land on its way or walking on water ([`crossing_to`]); any other, and one with no site left, goes on to the nearest city of
/// ours it reaches in boats (`MOVE_BOATS`), else to land near ([`nearest_shore`]), else waits. True: its turn is over.
pub(crate) fn in_boats(ai: &Ai, g: &mut Game, v: &mut View, grp: GroupId, u: UnitId) -> bool {
    let boats = any_in_boats(g, grp);
    if v.barbarian || !boats && crossing_to(g, grp).is_none() {
        return false;
    }
    let settler = g.groups[grp].units.iter().copied().find(|&o| g.d.units[g.units[o].unit_type].found);
    if settler.is_some_and(|s| crate::expansion::settler_in_boats(ai, g, v, grp, s)) {
        return true;
    }
    let here = g.unit_plot(u);
    if let Some(cp) = crossing_to(g, grp) {
        let enemy = g.map.plots[cp].plot_city.is_some_and(|c| g.team_at_full_war(v.team, g.city_team(c)));
        // (On land it may still turn aside: for its wounds, a city of ours in danger, an enemy warship. From the staging
        // port it leaves with the others, `boats_board`.)
        let free = || {
            v.amphibious.as_ref().is_some_and(|amph| amph.plot == cp && amph.staging_plot != here)
                && !crate::military::badly_hurt(g, grp)
                && v.alloc.job_of(g, grp).is_none()
                && !enemy_warship_near(g, v.team, here, 3)
        };
        if enemy && (g.plot_is_water(here) || free()) && cross(g, grp, here, cp, BOATS_ASSAULT) {
            crate::trace!(g, v.p, "assault stack {:?} at {:?} goes on to {:?}", grp, g.map.xy(here), g.map.xy(cp));
            return true;
        }
        crate::trace!(g, v.p, "assault stack {:?} at {:?} turns aside from {:?} (city in danger: {}, hurt: {})", grp, g.map.xy(here), g.map.xy(cp), v.alloc.job_of(g, grp).is_some(), crate::military::badly_hurt(g, grp));
        g.group_ai_set_mission_ai(grp, None, None, None);
    }
    if !boats {
        return false;
    }
    crate::trace!(g, v.p, "group {:?} ({} units) in boats at {:?}", grp, g.groups[grp].units.len(), g.map.xy(here));
    match boats_home(g, v.p, grp, here).or_else(|| nearest_shore(g, v, grp, here)) {
        Some(to) => {
            move_to(g, grp, to, MOVE_BOATS | MOVE_IGNORE_DANGER);
            if alive(g, grp) && g.group_ready_to_move(grp, true) {
                skip(g, grp);
            }
        }
        None => skip(g, grp),
    }
    true
}

// ----------------------------------------------------------------------------
// Lanes (docs/NAVAL.md, sections 5 and 8)
// ----------------------------------------------------------------------------

/// Whether the way over water to the coast of the city on `cp` is in our range and not cut, as we
/// can work it out: a water plot next to it has a lane of `team` (`Game::sea_lane_known`) that is
/// not cut.
pub(crate) fn way_in_range(g: &Game, team: TeamId, cp: PlotIdx) -> bool {
    let (x, y) = g.map.xy(cp);
    (0..DirectionType::NUM)
        .filter_map(|i| g.plot_direction(x, y, DirectionType::from_usize(i)))
        .filter(|&w| g.plot_is_water(w))
        .any(|w| g.sea_lane_known(team, w, team).is_some_and(|l| !l.is_cut()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{cities_only_where, cut_sea, foreign_strip, plains_are_sites, two_landmass_game_with};

    /// A settler on a full landmass goes by ship to a site on another where we already have a city.
    #[test]
    fn a_settler_sails_to_a_landmass_where_we_have_a_city() {
        let p = PlayerId(0);
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        plains_are_sites(&mut g, p);
        g.player_init_city(p, 9, 5, true, true);
        g.player_init_city(p, 11, 5, true, true);
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 9, 5, Some(UnitAIType::UNITAI_SETTLE), None);
        let (here, grp) = (g.unit_plot(u), g.units[u].group.unwrap());

        // No site anywhere: nothing to wait for.
        cities_only_where(&mut g, |_, _| false);
        let mut v = View::new(&g, p);
        assert!(!settler_overseas(&Ai::new(), &mut g, &mut v, grp, u));
        assert_eq!(settler_waiting(&g, p), None);

        // Sites on the eastern landmass only.
        cities_only_where(&mut g, |x, _| x >= 11);
        let ai = Ai::new();
        let found = sites::sites(&ai, &g, p);
        assert!(!found.is_empty() && found.iter().all(|&(q, _)| g.map.xy(q).0 >= 11));
        assert!(sites::overseas_sites(&ai, &g, p).is_empty(), "we have a city there");
        assert!(settler_overseas(&ai, &mut g, &mut v, grp, u));
        assert_eq!(settler_waiting(&g, p), Some(here), "it waits in port for a ship");
    }

    /// A settler shut in at home by mountains, with a site left behind them, goes by ship to a coast
    /// across the water; the ship and, once ashore, the settler know that site too.
    #[test]
    fn a_site_at_home_without_a_way_does_not_hide_those_overseas() {
        let p = PlayerId(0);
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        plains_are_sites(&mut g, p);
        g.player_init_city(p, 9, 5, true, true);
        for y in 3..=8 {
            let q = g.map.plot_xy(8, y).unwrap();
            g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
        }
        // At home only inland (no ship lands there), overseas on the far coast, farther than 7 plots from the city.
        let overseas = |x: i32| x == 17;
        cities_only_where(&mut g, |x, y| overseas(x) || x == 5 && (5..=6).contains(&y));
        // (Luxuries make up for the distance.)
        for (k, b) in ["BONUS_GOLD", "BONUS_GEMS", "BONUS_SILK", "BONUS_DYE", "BONUS_INCENSE", "BONUS_WINE"].iter().enumerate() {
            let q = g.map.plot_xy(15 + k as i32 % 2, 4 + k as i32 / 2).unwrap();
            g.plot_set_bonus_type(q, Some(g.d.t(b)));
        }
        g.players[p].turn_active = true;
        g.telemetry = ffh_core::telemetry::Telemetry::new(None);
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 9, 5, Some(UnitAIType::UNITAI_SETTLE), None);
        let (here, grp) = (g.unit_plot(u), g.units[u].group.unwrap());
        let ai = Ai::new();
        let found = sites::sites(&ai, &g, p);
        assert!(!found.is_empty() && found.iter().all(|&(q, _)| g.map.xy(q).0 == 5), "the site at home alone: {found:?}");

        let mut v = View::new(&g, p);
        crate::expansion::settler(&ai, &mut g, &mut v, grp, u);
        assert_eq!(settler_waiting(&g, p), Some(here), "it waits in port for a ship");
        let told = g.telemetry_json().unwrap();
        assert!(told.contains("\"settler\":{\"ship\":1}"), "and says so: {told}");

        // (Only now Sailing, with which it would cross in boats.)
        let team = g.players[p].team;
        for tech in ["TECH_SAILING", "TECH_OPTICS"] {
            g.team_set_has_tech(team, g.d.t::<TechType>(tech), true, Some(p), false, false);
        }

        let ship = g.player_init_unit(p, g.d.t("UNIT_TRIREME"), 9, 5, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
        assert!(g.unit_can_load_unit(u, ship, here));
        g.unit_load_unit(u, ship);
        let mut v = View::new(&g, p);
        let fleet = g.units[ship].group.unwrap();
        transport(&ai, &mut g, &mut v, fleet, ship);
        assert!(!v.claimed.is_empty() && v.claimed.iter().all(|&q| overseas(g.map.xy(q).0)), "the ship sails for {:?}", v.claimed);

        let (x, y) = g.map.xy(v.claimed[0]);
        let ashore = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), x, y, Some(UnitAIType::UNITAI_SETTLE), None);
        let mut v = View::new(&g, p);
        let grp = g.units[ashore].group.unwrap();
        crate::expansion::settler(&ai, &mut g, &mut v, grp, ashore);
        assert!(!v.claimed.is_empty() && v.claimed.iter().all(|&q| overseas(g.map.xy(q).0)), "ashore: {:?}", v.claimed);
    }

    /// With Sailing and no ship, a settler waits in port for an escort, not for a ship; with one both
    /// cross in boats and go on to the site, not home.
    #[test]
    fn a_settler_crosses_in_boats_with_its_escort() {
        let (mut g, p) = settler_game();
        g.player_init_city(p, 9, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 9, 5, Some(UnitAIType::UNITAI_SETTLE), None);
        let (here, grp) = (g.unit_plot(u), g.units[u].group.unwrap());
        for o in g.map.plots[here].units.clone() {
            if o != u {
                g.unit_kill(o, false, None);
            }
        }
        let ai = Ai::new();
        let mut v = View::new(&g, p);
        crate::expansion::settler(&ai, &mut g, &mut v, grp, u);
        assert_eq!(g.unit_plot(u), here, "no escort: it stays");
        assert_eq!(settler_waiting(&g, p), None, "and calls no ship");
        assert_eq!(g.groups[grp].ai_mission_ai_type, Some(MissionAIType::MISSIONAI_FOUND), "but an escort");

        // (Ships of ours all along the strait take neither aboard.)
        for y in 3..=8 {
            g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 10, y, Some(UnitAIType::UNITAI_EXPLORE_SEA), None);
        }
        let e = g.player_init_unit(p, g.d.t("UNIT_WARRIOR"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.units[u].moves = 0;
        let mut v = View::new(&g, p);
        crate::expansion::settler(&ai, &mut g, &mut v, grp, u);
        assert!(g.unit_is_in_boats(u) && g.unit_is_in_boats(e), "both cross");
        assert_eq!(g.units[e].group, g.units[u].group);

        for _ in 0..BOATS_VOYAGE {
            if !g.plot_is_water(g.unit_plot(u)) {
                break;
            }
            g.group_clear_mission_queue(grp);
            for o in [u, e] {
                g.units[o].moves = 0;
            }
            let mut v = View::new(&g, p);
            assert!(in_boats(&ai, &mut g, &mut v, grp, u));
        }
        assert!(g.map.xy(g.unit_plot(u)).0 >= 11, "ashore on the far side: {:?}", g.map.xy(g.unit_plot(u)));
        assert_eq!(g.unit_plot(e), g.unit_plot(u), "with its escort");
    }

    /// Production counts on boats only with Sailing.
    #[test]
    fn boats_reach_a_site_with_sailing_only() {
        let (mut g, p) = settler_game();
        let c = g.player_init_city(p, 9, 5, true, true);
        let from = g.city_plot(c);
        let sites = sites::overseas_sites_uncached(&g, p);
        assert!(!sites.is_empty() && boats_reach(&g, p, from, &sites));
        assert!(!boats_reach(&g, p, from, &[]));
        let team = g.players[p].team;
        g.team_set_has_tech(team, g.d.t::<TechType>("TECH_SAILING"), false, Some(p), false, false);
        assert!(!boats_reach(&g, p, from, &sites));
    }

    /// A Bannor player on the western landmass that can train Caravels, sites on the eastern one.
    fn settler_game() -> (Game, PlayerId) {
        let p = PlayerId(0);
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        plains_are_sites(&mut g, p);
        let team = g.players[p].team;
        for tech in ["TECH_SAILING", "TECH_OPTICS"] {
            g.team_set_has_tech(team, g.d.t::<TechType>(tech), true, Some(p), false, false);
        }
        cities_only_where(&mut g, |x, _| (12..=15).contains(&x));
        g.players[p].turn_active = true;
        (g, p)
    }

    /// The invasion of (14, 5) from the city `staging`, wanting `need` attackers.
    fn invasion_from(g: &Game, staging: CityId, need: i32) -> Amph {
        let plot = g.map.plot_xy(14, 5).unwrap();
        Amph { city: staging, plot, owner: PlayerId(1), staging, staging_plot: g.city_plot(staging), need, value: 0, dist: 0, score: 0, landed: 0, under_way: false, plan: None, boats: false, carried: true }
    }

    /// City `c` makes hammers enough for a fleet in time ([`ships_in_time`]).
    fn industrious(g: &mut Game, c: CityId) {
        g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 100);
    }

    /// Nothing for the assault has come for long: the port's next ship or soldier is not waited for
    /// ([`fleet_grows`]).
    fn long_since(g: &mut Game) {
        g.set_game_turn(g.game_turn() + FLEET_PATIENCE + 1);
    }

    /// The two players are at war (else a loaded fleet waits for the war).
    fn declare(g: &mut Game) {
        let (ours, theirs) = (g.players[PlayerId(0)].team, g.players[PlayerId(1)].team);
        g.team_meet(ours, theirs, false);
        g.team_declare_war(ours, theirs, false, None);
        assert!(g.at_war(ours, theirs));
    }

    /// Is ship `u` on `to`, or under orders to go there?
    fn bound_for(g: &Game, u: UnitId, to: PlotIdx) -> bool {
        g.unit_plot(u) == to || g.groups[g.units[u].group.unwrap()].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_MOVE_TO && (m.data1, m.data2) == g.map.xy(to))
    }

    /// Has ship `u` left `from`, or orders to?
    fn leaves(g: &Game, u: UnitId, from: PlotIdx) -> bool {
        g.unit_plot(u) != from || g.groups[g.units[u].group.unwrap()].mission_queue.iter().any(|m| m.mission_type == MissionType::MISSION_MOVE_TO)
    }

    /// A settler boards only a ship that reaches one of its sites; with no ship that could, the one
    /// its port would train included, it does not wait for one; one already aboard is put ashore.
    #[test]
    fn a_settler_refuses_a_ship_that_reaches_no_site() {
        let (mut g, p) = settler_game();
        let port = g.player_init_city(p, 9, 3, true, true);
        let here = g.city_plot(port);
        cut_sea(&mut g, true);
        assert!(best_unit(&g, port, Role::Transport).is_some(), "a transport to train");
        assert!(!sites::sites_by_ship(&Ai::new(), &g, p).is_empty(), "sites across the ice");
        let ship = g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 9, 3, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 9, 3, Some(UnitAIType::UNITAI_SETTLE), None);
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, p);
        assert!(!settler_overseas(&Ai::new(), &mut g, &mut v, grp, u));
        assert!(!g.unit_is_cargo(u), "it does not board");
        assert_eq!(settler_waiting(&g, p), None, "nor wait for another like it");

        // Old and idle it stays all the same: its city would train another one in its place.
        assert!(!sites::overseas_sites(&Ai::new(), &g, p).is_empty());
        g.units[u].game_turn_created -= 30;
        g.units[u].fortify_turns = g.d.defines.max_fortify_turns;
        let mut v = View::new(&g, p);
        crate::expansion::settler(&Ai::new(), &mut g, &mut v, grp, u);
        assert!(g.units.contains(u) && !g.units[u].death_delay, "not disbanded");

        // Aboard all the same (its site was lost since): put ashore in port.
        g.unit_load_unit(u, ship);
        assert!(g.unit_is_cargo(u));
        let mut v = View::new(&g, p);
        let fleet = g.units[ship].group.unwrap();
        transport(&Ai::new(), &mut g, &mut v, fleet, ship);
        assert!(!g.unit_is_cargo(u), "put ashore");

        // The way opens: it boards.
        cut_sea(&mut g, false);
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, p);
        assert!(settler_overseas(&Ai::new(), &mut g, &mut v, grp, u));
        assert!(g.unit_is_cargo(u) && g.unit_plot(u) == here);
    }

    /// The nearest free ship fetches a waiting settler though an invasion gathers elsewhere; the
    /// invasion's own ships and the others stay with it.
    #[test]
    fn one_ship_fetches_a_waiting_settler_during_an_invasion() {
        let (mut g, p) = settler_game();
        let staging = g.player_init_city(p, 9, 5, true, true);
        let port = g.player_init_city(p, 2, 5, true, true);
        let (from, q) = (g.city_plot(staging), g.city_plot(port));
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 2, 5, Some(UnitAIType::UNITAI_SETTLE), None);
        let grp = g.units[u].group.unwrap();
        g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_LOAD_SETTLER), Some(q), None);
        assert_eq!(settler_waiting(&g, p), Some(q));
        let caravel = g.d.t::<UnitType>("UNIT_CARAVEL");
        let assault = g.player_init_unit(p, caravel, 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        let ai = Ai::new();
        let mut flood = crate::reach::Flood::default();
        assert!(!ship_for_settler(&ai, &g, &mut flood, p, q), "the invasion's ship is none for the settler");
        let free = [0; 2].map(|_| g.player_init_unit(p, caravel, 9, 5, Some(UnitAIType::UNITAI_SETTLER_SEA), None));
        assert!(ship_for_settler(&ai, &g, &mut flood, p, q));

        let mut v = View::new(&g, p);
        v.amphibious = Some(invasion_from(&g, staging, 4));
        for t in [assault, free[1], free[0]] {
            let fleet = g.units[t].group.unwrap();
            transport(&ai, &mut g, &mut v, fleet, t);
        }
        assert_eq!([assault, free[0], free[1]].map(|t| leaves(&g, t, from)), [false, true, false]);
    }

    /// A loaded transport in another port than the staging one goes there to meet the army that
    /// gathers there, instead of waiting where it never comes.
    #[test]
    fn a_loaded_ship_goes_to_the_staging_port() {
        let (mut g, p) = settler_game();
        let staging = g.player_init_city(p, 9, 5, true, true);
        g.player_init_city(p, 2, 5, true, true);
        let there = g.map.plot_xy(2, 5).unwrap();
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        let ship = g.player_init_unit(p, g.d.t("UNIT_GALLEON"), 2, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        let aboard = g.player_init_unit(p, axe, 2, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.unit_load_unit(aboard, ship);
        assert_eq!(army_aboard(&g, ship), 1);
        g.player_init_unit(p, axe, 7, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let mut v = View::new(&g, p);
        v.amphibious = Some(invasion_from(&g, staging, 4));
        let fleet = g.units[ship].group.unwrap();
        transport(&Ai::new(), &mut g, &mut v, fleet, ship);
        assert!(leaves(&g, ship, there), "it sails for the staging port");
        assert!(g.unit_is_cargo(aboard));
    }

    /// The fleet waits in the staging port for units with a way to it, not for those without one.
    #[test]
    fn a_fleet_does_not_wait_for_units_without_a_way() {
        for (shut_in, waits) in [(false, true), (true, false)] {
            let (mut g, p) = settler_game();
            let staging = g.player_init_city(p, 9, 5, true, true);
            assert!(g.cities[staging].order_queue.is_empty(), "it trains nothing");
            declare(&mut g);
            if shut_in {
                for y in 3..=8 {
                    let q = g.map.plot_xy(6, y).unwrap();
                    g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
                }
            }
            let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
            let ship = g.player_init_unit(p, g.d.t("UNIT_GALLEON"), 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
            let aboard = g.player_init_unit(p, axe, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.unit_load_unit(aboard, ship);
            g.player_init_unit(p, axe, 4, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            long_since(&mut g);
            let mut amph = invasion_from(&g, staging, 4);
            amph.landed = 1; // (With the one aboard half of the force: it sails if it does not wait.)
            assert_eq!(committed_groups(&g, &View::new(&g, p), &amph).len(), usize::from(!shut_in));
            let mut v = View::new(&g, p);
            let fleet = g.units[ship].group.unwrap();
            assert_eq!(fleet_waits(&mut g, &mut v, fleet, ship, &amph), waits, "shut in: {shut_in}");
        }
    }

    /// With nothing in its queue, a port that can still train the missing ships and soldiers holds the fleet:
    /// they come one by one. Long after the last one came, a fraction of the force goes ashore again.
    #[test]
    fn a_fleet_waits_for_ships_still_to_train() {
        let (mut g, p) = settler_game();
        let staging = g.player_init_city(p, 9, 5, true, true);
        declare(&mut g);
        assert!(g.cities[staging].order_queue.is_empty() && best_unit(&g, staging, Role::Transport).is_some());
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        let ship = g.player_init_unit(p, g.d.t("UNIT_TRIREME"), 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        let aboard = g.player_init_unit(p, axe, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.unit_load_unit(aboard, ship);
        for _ in 0..4 {
            g.player_init_unit(p, axe, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let mut amph = invasion_from(&g, staging, 5);
        amph.landed = 1; // (Whatever we see of the garrison, the force required is at least 4.)
        let fleet = g.units[ship].group.unwrap();
        let mut v = View::new(&g, p);
        assert!(fleet_waits(&mut g, &mut v, fleet, ship, &amph));
        assert!(g.unit_is_cargo(aboard), "it waits, loaded");
        amph.landed = 0;
        long_since(&mut g);
        assert!(fleet_waits(&mut g, &mut v, fleet, ship, &amph), "one of at least four does not sail");
        assert!(!g.unit_is_cargo(aboard), "it goes ashore");
    }

    /// A city whose garrison wants more than our ships carry, and more ships than the port builds in time,
    /// is no target; with the ships it is one.
    #[test]
    fn a_city_no_fleet_can_be_ready_for_is_no_target() {
        let (p, enemy) = (PlayerId(0), PlayerId(1));
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        g.player_init_city(p, 9, 3, true, true);
        let target = g.player_init_city(enemy, 12, 3, true, true);
        crate::testkit::remove_guards(&mut g);
        for _ in 0..12 {
            g.player_init_unit(enemy, g.d.t("UNIT_SCOUT"), 12, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        let (ours, d) = (g.players[p].team, g.d);
        for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
            g.team_set_has_tech(ours, tech, true, Some(p), false, false);
        }
        // (No Sailing: the force needs ships.)
        g.team_set_has_tech(ours, d.t::<TechType>("TECH_SAILING"), false, Some(p), false, false);
        assert_eq!(amphibious_city(&g, p, enemy).map(|a| a.city), None, "a village builds no such fleet");
        let need = amph_need(&g, p, target);
        let each = d.units[d.t::<UnitType>("UNIT_GALLEON")].cargo_space;
        for _ in 0..(need + each - 1) / each {
            g.player_init_unit(p, d.t("UNIT_GALLEON"), 9, 3, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        }
        assert_eq!(amphibious_city(&g, p, enemy).map(|a| a.city), Some(target));
    }

    /// Over a strait the whole force crosses in boats, once it is in port: no ships are built for it, and at
    /// sea it goes on to the enemy coast. With an enemy warship in sight it stays.
    #[test]
    fn an_army_crosses_a_strait_in_boats() {
        for warship in [false, true] {
            let (p, enemy) = (PlayerId(0), PlayerId(1));
            let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let port = g.player_init_city(p, 9, 3, true, true);
            let target = g.player_init_city(enemy, 12, 3, true, true);
            crate::testkit::remove_guards(&mut g);
            for _ in 0..3 {
                g.player_init_unit(enemy, g.d.t("UNIT_AXEMAN"), 12, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            }
            let (ours, d) = (g.players[p].team, g.d);
            for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
                g.team_set_has_tech(ours, tech, true, Some(p), false, false);
            }
            declare(&mut g);
            g.players[p].turn_active = true;
            if warship {
                g.player_init_unit(enemy, d.t("UNIT_GALLEY"), 10, 2, None, None);
            }
            industrious(&mut g, port);
            let amph = amphibious_target(&g, p).expect("a target across the water");
            assert_eq!((amph.city, amph.boats), (target, !warship));
            if warship {
                continue; // (It takes ships.)
            }
            let from = g.city_plot(port);
            let axe = d.t::<UnitType>("UNIT_AXEMAN");
            let mut army = vec![g.player_init_unit(p, axe, 9, 3, Some(UnitAIType::UNITAI_ATTACK), None)];
            let ai = Ai::new();
            let order = |g: &mut Game, u: UnitId| {
                let mut v = View::new(g, p);
                let grp = g.units[u].group.unwrap();
                in_boats(&ai, g, &mut v, grp, u) || amphibious(g, &mut v, grp, u)
            };
            assert!(amph.need > 1);
            assert!(order(&mut g, army[0]));
            assert_eq!(g.unit_plot(army[0]), from, "it waits for the rest");
            assert!(!matches!(assault_production(&g, port), Some(Choice::Train(_, UnitAIType::UNITAI_ASSAULT_SEA))), "no ships");
            // (Two more than the city needs: they stay at home.)
            while (army.len() as i32) < amph.need + 2 {
                army.push(g.player_init_unit(p, axe, 9, 3, Some(UnitAIType::UNITAI_ATTACK), None));
            }
            for _ in 0..BOATS_ASSAULT {
                for &u in &army {
                    g.units[u].moves = 0;
                    let grp = g.units[u].group.unwrap();
                    g.group_clear_mission_queue(grp);
                    if g.unit_plot(u) == from || g.unit_is_in_boats(u) {
                        order(&mut g, u);
                    }
                }
            }
            let beside = |g: &Game, u: UnitId| landing_ground(g, amph.plot).contains(&g.unit_plot(u));
            let count = |on: &dyn Fn(UnitId) -> bool| army.iter().filter(|&&u| on(u)).count() as i32;
            assert_eq!((count(&|u| beside(&g, u)), count(&|u| g.unit_plot(u) == from)), (amph.need, 2), "{:?}", army.iter().map(|&u| g.map.xy(g.unit_plot(u))).collect::<Vec<_>>());
        }
    }

    /// The assault on the enemy city at (13, 5) from our city at (7, 5), inland of a strait with an island in
    /// it: in boats over land, water and the island. At war.
    fn assault_over_an_island() -> (Game, PlayerId, Amph) {
        let (p, enemy) = (PlayerId(0), PlayerId(1));
        let mut g = crate::testkit::island_in_the_strait(5);
        let staging = g.player_init_city(p, 7, 5, true, true);
        g.player_init_city(p, 8, 8, true, true); // (A port: its ships' range.)
        let target = g.player_init_city(enemy, 13, 5, true, true);
        crate::testkit::remove_guards(&mut g);
        declare(&mut g);
        let mut amph = invasion_from(&g, staging, 3);
        (amph.city, amph.plot, amph.boats) = (target, g.city_plot(target), true);
        (g, p, amph)
    }

    /// `n` soldiers of `types` in turn at (x, y), one group.
    fn soldiers(g: &mut Game, p: PlayerId, types: &[&str], n: usize, x: i32, y: i32) -> GroupId {
        let units: Vec<UnitId> = (0..n).map(|i| g.player_init_unit(p, g.d.t::<UnitType>(types[i % types.len()]), x, y, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[units[0]].group.unwrap();
        for &u in &units[1..] {
            g.unit_join_group(u, Some(grp), true);
        }
        assert_eq!(g.groups[grp].units.len(), n);
        grp
    }

    /// A fresh turn of group `grp` in the assault `amph`: as `units::play` asks it. True: its turn is over.
    fn assault_turn(g: &mut Game, p: PlayerId, amph: &Amph, grp: GroupId) -> bool {
        let mut v = View::new(g, p);
        let mut amph = amph.clone();
        amph.landed = (army_near_city(g, p, amph.plot).len() + army_crossing(g, p, amph.plot).len()) as i32;
        v.amphibious = Some(amph);
        for u in g.groups[grp].units.clone() {
            g.units[u].moves = 0;
        }
        g.group_clear_mission_queue(grp);
        let u = g.group_get_head_unit(grp).unwrap();
        in_boats(&Ai::new(), g, &mut v, grp, u) || amphibious(g, &mut v, grp, u)
    }

    /// A stack on its way to an assault across a strait is part of the force and goes on, over the land and the
    /// island on its way too, and when units that walk on water lead it; the next stack stays.
    #[test]
    fn a_crossing_goes_on_over_land() {
        for types in [&["UNIT_AXEMAN"][..], &["UNIT_STYGIAN_GUARD", "UNIT_AXEMAN"], &["UNIT_STYGIAN_GUARD"]] {
            let (mut g, p, amph) = assault_over_an_island();
            let first = soldiers(&mut g, p, types, 3, 7, 5);
            let second = soldiers(&mut g, p, &["UNIT_AXEMAN"], 3, 7, 5);
            for x in [8, 9, 10, 11, 12] {
                assert!(assault_turn(&mut g, p, &amph, first), "{types:?}");
                assert_eq!(g.map.xy(g.group_plot(first).unwrap()).0, x, "{types:?}");
                assert_eq!(crossing_to(&g, first), (x < 12).then_some(amph.plot));
                assert!(!assault_turn(&mut g, p, &amph, second), "{types:?}: the force is on its way");
                let v = View::new(&g, p);
                assert!(committed_groups(&g, &v, &amph).is_empty());
                let mut more = amph.clone();
                (more.need, more.landed) = (20, army_crossing(&g, p, amph.plot).len() as i32);
                assert_eq!(staging_army(&g, p, &more), if x < 12 { 6 } else { 3 }, "each counted once");
            }
        }
    }

    /// A crossing stack of which a unit cannot move this turn keeps its goal through the turn.
    #[test]
    fn a_crossing_waits_for_a_unit_without_moves() {
        let (mut g, p, amph) = assault_over_an_island();
        let grp = soldiers(&mut g, p, &["UNIT_AXEMAN"], 3, 7, 5);
        assert!(assault_turn(&mut g, p, &amph, grp));
        g.group_clear_mission_queue(grp);
        g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
        for (i, u) in g.groups[grp].units.clone().into_iter().enumerate() {
            g.units[u].moves = if i == 0 { g.unit_max_moves(u) } else { 0 };
        }
        crate::units::finalize(&mut g, p);
        assert!(!g.group_ready_to_move(grp, true), "its turn is over");
        assert_eq!(crossing_to(&g, grp), Some(amph.plot));
    }

    /// A force in boats short of its need that has not grown for long, with a poor forecast, is released, and
    /// stays so; a new soldier calls it back.
    #[test]
    fn a_force_that_stopped_growing_does_not_wait_in_port() {
        let (mut g, p, mut amph) = assault_over_an_island();
        for _ in 0..9 {
            g.player_init_unit(amph.owner, g.d.t("UNIT_AXEMAN"), 13, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        // (A scout of ours beside the city sees its garrison.)
        g.player_init_unit(p, g.d.t("UNIT_SCOUT"), 14, 5, Some(UnitAIType::UNITAI_EXPLORE), None);
        amph.need = 9;
        let team = g.players[p].team;
        assert!(crate::view::sees_units(&g, team, amph.plot));
        let stack = soldiers(&mut g, p, &["UNIT_AXEMAN"], 3, 7, 5);
        let other = soldiers(&mut g, p, &["UNIT_AXEMAN"], 3, 7, 5);
        assert!(assault_turn(&mut g, p, &amph, stack), "it waits for the rest");
        assert_eq!(g.group_plot(stack), Some(amph.staging_plot));
        long_since(&mut g);
        for _ in 0..2 {
            assert!(!assault_turn(&mut g, p, &amph, stack) && !assault_turn(&mut g, p, &amph, other), "nobody else comes");
        }
        // Gone for other work it is not called back.
        for u in g.groups[other].units.clone() {
            g.unit_set_xy(u, 5, 5, true);
        }
        assert!(!assault_turn(&mut g, p, &amph, other));
        soldiers(&mut g, p, &["UNIT_AXEMAN"], 1, 7, 5);
        let other = g.units[g.map.plots[g.map.plot_xy(5, 5).unwrap()].units[0]].group.unwrap();
        assert!(assault_turn(&mut g, p, &amph, stack) && assault_turn(&mut g, p, &amph, other), "one more came");
    }

    /// Those aboard the assault's ships are part of its force.
    #[test]
    fn soldiers_aboard_count_for_the_force() {
        let (mut g, p) = settler_game();
        let staging = g.player_init_city(p, 9, 5, true, true);
        let ship = g.player_init_unit(p, g.d.t("UNIT_GALLEON"), 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        for i in 0..7 {
            let u = g.player_init_unit(p, g.d.t("UNIT_AXEMAN"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            if i < 2 {
                g.unit_load_unit(u, ship);
            }
        }
        assert_eq!(army_aboard(&g, ship), 2);
        let amph = invasion_from(&g, staging, 4);
        assert_eq!(committed_groups(&g, &View::new(&g, p), &amph).len(), 2);
        // (At sea only as the fleet of this assault.)
        g.unit_set_xy(ship, 10, 6, true);
        assert_eq!(committed_groups(&g, &View::new(&g, p), &amph).len(), 4);
        g.group_ai_set_mission_ai(g.units[ship].group.unwrap(), Some(MissionAIType::MISSIONAI_ASSAULT), Some(amph.plot), None);
        assert_eq!(committed_groups(&g, &View::new(&g, p), &amph).len(), 2);
    }

    /// An army put ashore because its ships cannot bring the force across does not board again.
    #[test]
    fn an_army_put_ashore_stays_ashore() {
        let (mut g, p) = settler_game();
        let staging = g.player_init_city(p, 9, 5, true, true);
        declare(&mut g);
        let ship = g.player_init_unit(p, g.d.t("UNIT_TRIREME"), 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        let army = soldiers(&mut g, p, &["UNIT_AXEMAN"], 1, 9, 5);
        soldiers(&mut g, p, &["UNIT_AXEMAN"], 3, 9, 5);
        let u = g.groups[army].units[0];
        let mut amph = invasion_from(&g, staging, 4);
        amph.city = g.player_init_city(amph.owner, 14, 5, true, true);
        assert!(assault_turn(&mut g, p, &amph, army) && g.unit_is_cargo(u), "a ship just built, more may come");
        long_since(&mut g);
        for _ in 0..2 {
            let fleet = g.units[ship].group.unwrap();
            let mut v = View::new(&g, p);
            v.amphibious = Some(amph.clone());
            transport(&Ai::new(), &mut g, &mut v, fleet, ship);
            assert!(!g.unit_is_cargo(u), "one of four");
            let army = g.units[u].group.unwrap();
            assert!(!assault_turn(&mut g, p, &amph, army));
            assert!(!g.unit_is_cargo(u), "it does not board again");
        }
    }

    /// A ship at sea with an army that is not the assault's fleet takes it home; the fleet sails on.
    #[test]
    fn an_army_picked_up_is_not_landed_at_the_target() {
        for fleet_of_it in [false, true] {
            let (mut g, p) = settler_game();
            let staging = g.player_init_city(p, 9, 5, true, true);
            let target = g.player_init_city(PlayerId(1), 14, 4, true, true);
            declare(&mut g);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                g.plot_set_revealed(q, g.players[p].team, true, false, None, false);
            }
            let ship = g.player_init_unit(p, g.d.t("UNIT_GALLEON"), 9, 5, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
            for _ in 0..2 {
                let u = g.player_init_unit(p, g.d.t("UNIT_AXEMAN"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
                g.unit_load_unit(u, ship);
            }
            for _ in 0..2 {
                soldiers(&mut g, p, &["UNIT_AXEMAN"], 3, 9, 5);
            }
            g.unit_set_xy(ship, 10, 2, true);
            let mut amph = invasion_from(&g, staging, 11);
            (amph.city, amph.plot) = (target, g.city_plot(target));
            let fleet = g.units[ship].group.unwrap();
            g.group_clear_mission_queue(fleet);
            if fleet_of_it {
                g.group_ai_set_mission_ai(fleet, Some(MissionAIType::MISSIONAI_ASSAULT), Some(amph.plot), None);
            }
            let mut v = View::new(&g, p);
            v.amphibious = Some(amph.clone());
            transport(&Ai::new(), &mut g, &mut v, fleet, ship);
            assert_eq!(bound_for(&g, ship, amph.staging_plot), !fleet_of_it);
            assert_eq!(sails_for(&g, fleet, &amph), fleet_of_it, "the fleet keeps its target");
            if fleet_of_it {
                // Once it has landed its army it has no target: one it then takes aboard goes home.
                let beside = |q: PlotIdx, to: PlotIdx| g.plot_distance(g.map.xy(q).0, g.map.xy(q).1, g.map.xy(to).0, g.map.xy(to).1) == 1;
                let shore = g.map.plot_ids().find(|&q| g.plot_is_water(q) && landing_ground(&g, amph.plot).iter().any(|&l| beside(q, l))).unwrap();
                let (x, y) = g.map.xy(shore);
                g.group_clear_mission_queue(fleet);
                g.unit_set_xy(ship, x, y, true);
                g.group_ai_set_mission_ai(fleet, Some(MissionAIType::MISSIONAI_ASSAULT), Some(amph.plot), None);
                for u in g.unit_get_cargo_units(ship) {
                    g.units[u].moves = 0; // (A new turn: the sailing took them.)
                }
                transport(&Ai::new(), &mut g, &mut v, fleet, ship);
                assert_eq!(army_aboard(&g, ship), 0, "landed");
                assert!(!sails_for(&g, fleet, &amph));
            }
        }
    }

    /// A unit in boats whose way home is closed steps onto land near, also over water out of our range; with
    /// none it may enter it stays.
    #[test]
    fn boats_without_a_way_home_go_ashore() {
        for open in [true, false] {
            let (mut g, p) = settler_game();
            let them = PlayerId(1);
            g.player_init_city(p, 5, 5, true, true);
            g.team_meet(g.players[p].team, g.players[them].team, false);
            cut_sea(&mut g, true);
            if !open {
                for x in 11..=17 {
                    foreign_strip(&mut g, p, them, x, false);
                }
            }
            let u = g.player_init_unit(p, g.d.t("UNIT_AXEMAN"), 14, 1, Some(UnitAIType::UNITAI_ATTACK), None);
            let grp = g.units[u].group.unwrap();
            assert!(g.unit_is_in_boats(u) && g.unit_is_out_of_sea_range(u));
            for _ in 0..2 {
                g.units[u].moves = 0;
                g.group_clear_mission_queue(grp);
                let mut v = View::new(&g, p);
                assert!(in_boats(&Ai::new(), &mut g, &mut v, grp, u));
            }
            assert_eq!(!g.plot_is_water(g.unit_plot(u)), open);
        }
    }

    /// The city stays the target of those landed beside it when no army can follow them (here the port is
    /// cut off from its sea).
    #[test]
    fn a_landed_army_keeps_its_target() {
        for landed in [false, true] {
            let (p, enemy) = (PlayerId(0), PlayerId(1));
            let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let port = g.player_init_city(p, 9, 3, true, true);
            industrious(&mut g, port);
            let target = g.player_init_city(enemy, 12, 3, true, true);
            crate::testkit::remove_guards(&mut g);
            let (ours, d) = (g.players[p].team, g.d);
            for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
                g.team_set_has_tech(ours, tech, true, Some(p), false, false);
            }
            declare(&mut g);
            let axe = d.t::<UnitType>("UNIT_AXEMAN");
            if landed {
                let l = landing_ground(&g, g.city_plot(target))[0];
                let (x, y) = g.map.xy(l);
                g.player_init_unit(p, axe, x, y, Some(UnitAIType::UNITAI_ATTACK), None);
            }
            assert_eq!(amphibious_target(&g, p).map(|a| (a.city, a.carried)), Some((target, true)));
            cut_sea(&mut g, true);
            assert_eq!(amphibious_target(&g, p).map(|a| (a.city, a.carried)), landed.then_some((target, false)), "landed: {landed}");
        }
    }

    /// A fleet does not land, nor sail with, an army the forecast gives no chance, when nobody is left to
    /// follow it.
    #[test]
    fn no_army_is_landed_without_a_chance() {
        for (guards, more) in [(12, false), (12, true), (0, false)] {
            let (p, enemy) = (PlayerId(0), PlayerId(1));
            let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let port = g.player_init_city(p, 9, 3, true, true);
            let target = g.player_init_city(enemy, 12, 3, true, true);
            crate::testkit::remove_guards(&mut g);
            for u in g.players[p].units.clone() {
                g.unit_kill(u, false, None);
            }
            let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
            for _ in 0..guards {
                g.player_init_unit(enemy, axe, 12, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            }
            declare(&mut g);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                g.plot_set_revealed(q, g.players[p].team, true, false, None, false);
            }
            let ship = g.player_init_unit(p, g.d.t("UNIT_TRIREME"), 9, 3, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
            let aboard = g.player_init_unit(p, axe, 9, 3, Some(UnitAIType::UNITAI_ATTACK), None);
            g.unit_load_unit(aboard, ship);
            if more {
                g.player_init_unit(p, axe, 9, 3, Some(UnitAIType::UNITAI_ATTACK), None);
            }
            let mut amph = invasion_from(&g, port, 2);
            (amph.city, amph.plot) = (target, g.city_plot(target));
            let v = View::new(&g, p);
            assert_eq!(landing_hopeless(&g, &v, &amph, &[aboard]), guards > 0 && !more, "{guards} guards, more to come: {more}");
        }
    }

    /// A ship sails for an army that waits on an open coast, to the water beside it.
    #[test]
    fn a_ship_fetches_an_army_from_an_open_coast() {
        let (mut g, p) = settler_game();
        g.player_init_city(p, 9, 5, true, true);
        let u = g.player_init_unit(p, g.d.t("UNIT_AXEMAN"), 14, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.army_form(p, &[u]).unwrap();
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            g.plot_set_revealed(q, g.players[p].team, true, false, None, false);
        }
        // (No Sailing: no way home in boats.)
        g.team_set_has_tech(g.players[p].team, g.d.t::<TechType>("TECH_SAILING"), false, Some(p), false, false);
        for _ in 0..6 {
            let mut v = View::new(&g, p);
            let grp = g.units[u].group.unwrap();
            g.units[u].moves = 0;
            g.group_clear_mission_queue(grp);
            assert!(crate::stranded::go_home(&mut g, &mut v, grp, u));
            if !armies_waiting(&g, p).is_empty() {
                break;
            }
        }
        let at = g.unit_plot(u);
        assert_eq!(armies_waiting(&g, p), vec![at], "it waits on the coast");
        assert!(new_ship_for_army(&g, p, g.d.t("UNIT_CARAVEL"), g.map.plot_xy(9, 5).unwrap()), "no ship yet");
        let ship = g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 9, 5, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
        let (grp, from) = (g.units[ship].group.unwrap(), g.unit_plot(ship));
        let mut v = View::new(&g, p);
        assert!(pickup(&mut g, &mut v, grp, ship, from));
        let water: Vec<PlotIdx> = (0..g.map.num_plots()).map(PlotIdx::from_usize).filter(|&q| takes_aboard_at(&g, q, at)).collect();
        assert!(water.iter().any(|&q| bound_for(&g, ship, q)), "it sails to the water beside the army");
    }

    /// A fleet for a war still being prepared stays in the staging port, loaded, until the war; at sea in
    /// peace it goes there, not to a coast it cannot land on.
    #[test]
    fn a_loaded_fleet_waits_for_the_war() {
        let (mut g, p) = settler_game();
        let staging = g.player_init_city(p, 9, 5, true, true);
        let there = g.city_plot(staging);
        let ship = g.player_init_unit(p, g.d.t("UNIT_GALLEON"), 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
        let aboard = g.player_init_unit(p, g.d.t("UNIT_AXEMAN"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.unit_load_unit(aboard, ship);
        assert_eq!(army_aboard(&g, ship), 1);
        let amph = invasion_from(&g, staging, 1);
        assert!(!g.at_war(g.players[p].team, g.players[amph.owner].team));
        let fleet = g.units[ship].group.unwrap();
        let mut v = View::new(&g, p);
        assert!(fleet_waits(&mut g, &mut v, fleet, ship, &amph), "the force is aboard, the war is not declared");
        assert!(!leaves(&g, ship, there));

        // At sea (its target was another, or that war ended).
        g.unit_set_xy(ship, 10, 6, true);
        assert!(g.unit_is_cargo(aboard) && g.unit_plot(ship) != there);
        let fleet = g.units[ship].group.unwrap();
        g.group_clear_mission_queue(fleet);
        let mut v = View::new(&g, p);
        v.amphibious = Some(amph.clone());
        transport(&Ai::new(), &mut g, &mut v, fleet, ship);
        assert!(bound_for(&g, ship, there), "it goes back to the staging port");

        g.unit_set_xy(ship, 9, 5, true);
        declare(&mut g);
        let fleet = g.units[ship].group.unwrap();
        let mut v = View::new(&g, p);
        assert!(!fleet_waits(&mut g, &mut v, fleet, ship, &amph), "at war it sails");
    }

    /// The loaded fleet in the staging port is the army at the border of an overseas war; an army still
    /// ashore is not, nor a fleet against a team we reach by land.
    #[test]
    fn a_loaded_fleet_is_ready_for_its_war() {
        let (p, enemy) = (PlayerId(0), PlayerId(1));
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        let port = g.player_init_city(p, 9, 3, true, true);
        industrious(&mut g, port);
        g.player_init_city(enemy, 12, 3, true, true);
        crate::testkit::remove_guards(&mut g);
        g.player_init_unit(enemy, g.d.t("UNIT_SCOUT"), 12, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let (ours, theirs) = (g.players[p].team, g.players[enemy].team);
        let d = g.d;
        for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
            g.team_set_has_tech(ours, tech, true, Some(p), false, false);
        }
        // (No Sailing: the force needs ships.)
        g.team_set_has_tech(ours, d.t::<TechType>("TECH_SAILING"), false, Some(p), false, false);
        g.team_meet(ours, theirs, false);
        assert!(!g.at_war(ours, theirs));
        let amph = amphibious_city(&g, p, enemy).expect("a target across the water");
        let required = force_required(&g, ours, &amph);
        assert!(required > 0 && amph.landed == 0);
        let pairs: Vec<(UnitId, UnitId)> = (0..required)
            .map(|_| {
                let ship = g.player_init_unit(p, d.t("UNIT_GALLEON"), 9, 3, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
                (g.player_init_unit(p, d.t("UNIT_AXEMAN"), 9, 3, Some(UnitAIType::UNITAI_ATTACK), None), ship)
            })
            .collect();
        for &(u, ship) in &pairs {
            assert!(!invasion_ready(&g, p, theirs, false), "not all of {required} aboard");
            g.unit_load_unit(u, ship);
        }
        assert!(invasion_ready(&g, p, theirs, false), "{required} aboard");
        assert!(!invasion_ready(&g, p, theirs, true), "a neighbour by land");
    }

    /// The assault stages in a port whose ships can sail to the target's coast, not in a nearer one on
    /// another sea; without such a port there is no assault.
    #[test]
    fn the_staging_port_lies_on_the_targets_sea() {
        let (p, enemy) = (PlayerId(0), PlayerId(1));
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        // An island in the eastern sea.
        let island = g.map.plot_xy(18, 10).unwrap();
        g.plot_set_plot_type(island, PlotType::PLOT_LAND, false);
        g.plot_set_terrain_type(island, g.d.t("TERRAIN_GRASS"), false);
        g.map_recalculate_areas();
        g.update_plot_groups();
        let near = g.player_init_city(p, 9, 3, true, true);
        industrious(&mut g, near);
        let target = g.player_init_city(enemy, 12, 3, true, true);
        crate::testkit::remove_guards(&mut g);
        g.player_init_unit(enemy, g.d.t("UNIT_SCOUT"), 12, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let (ours, theirs) = (g.players[p].team, g.players[enemy].team);
        let d = g.d;
        for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
            g.team_set_has_tech(ours, tech, true, Some(p), false, false);
        }
        g.team_meet(ours, theirs, false);
        let staging = |g: &Game| amphibious_city(g, p, enemy).map(|a| (a.city, a.staging));
        cut_sea(&mut g, true);
        assert_eq!(staging(&g), None, "no port on the target's sea");
        let far = g.player_init_city(p, 18, 10, true, true);
        industrious(&mut g, far);
        assert!(is_coastal_city(&g, near) && is_coastal_city(&g, far));
        assert_eq!(staging(&g), Some((target, far)), "the nearer port is cut off");
        cut_sea(&mut g, false);
        assert_eq!(staging(&g), Some((target, near)), "one sea: the nearer port");
    }

    /// A full ship waits for an empty one that can come to the staging port, not for one on another sea;
    /// nor does the port count that one among the ships of the assault.
    #[test]
    fn a_fleet_does_not_wait_for_a_ship_without_a_way() {
        for cut in [false, true] {
            let (mut g, p) = settler_game();
            let staging = g.player_init_city(p, 9, 5, true, true);
            let there = g.city_plot(staging);
            declare(&mut g);
            cut_sea(&mut g, cut);
            let (axe, trireme) = (g.d.t::<UnitType>("UNIT_AXEMAN"), g.d.t::<UnitType>("UNIT_TRIREME"));
            assert_eq!(g.d.units[trireme].cargo_space, 1);
            let ship = g.player_init_unit(p, trireme, 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
            let aboard = g.player_init_unit(p, axe, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.unit_load_unit(aboard, ship);
            g.player_init_unit(p, axe, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.player_init_unit(p, trireme, 5, 1, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
            assert_eq!(assault_capacity(&g, p, there, 1), if cut { 1 } else { 2 });
            long_since(&mut g);
            let mut amph = invasion_from(&g, staging, 4);
            amph.landed = 1; // (With the one aboard half of the force: it sails if it does not wait.)
            assert_eq!(committed_groups(&g, &View::new(&g, p), &amph).len(), 1, "one more ashore");
            let fleet = g.units[ship].group.unwrap();
            let mut v = View::new(&g, p);
            assert_eq!(fleet_waits(&mut g, &mut v, fleet, ship, &amph), !cut, "cut off: {cut}");
        }
    }

    /// The fleet waits for an attacker the staging port trains, not for a defender, who never boards.
    #[test]
    fn a_fleet_does_not_wait_for_a_city_defender() {
        for (role, waits) in [(UnitAIType::UNITAI_ATTACK, true), (UnitAIType::UNITAI_CITY_DEFENSE, false)] {
            let (mut g, p) = settler_game();
            let staging = g.player_init_city(p, 9, 5, true, true);
            declare(&mut g);
            let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
            let ship = g.player_init_unit(p, g.d.t("UNIT_GALLEON"), 9, 5, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
            let aboard = g.player_init_unit(p, axe, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            g.unit_load_unit(aboard, ship);
            g.city_push_order(staging, OrderType::ORDER_TRAIN, axe.i(), role.i(), false, false, true, true);
            assert_eq!(g.city_production_unit_ai(staging), Some(role));
            long_since(&mut g);
            let mut amph = invasion_from(&g, staging, 4);
            amph.landed = 1; // (With the one aboard half of the force: it sails if it does not wait.)
            let fleet = g.units[ship].group.unwrap();
            let mut v = View::new(&g, p);
            assert_eq!(fleet_waits(&mut g, &mut v, fleet, ship, &amph), waits, "training for {role:?}");
        }
    }

    /// A ship makes for the nearest port it has a way to, not the nearest on the map; so does an empty
    /// one with no way to the staging port.
    #[test]
    fn a_ship_makes_for_a_port_it_can_reach() {
        for assault in [false, true] {
            let (mut g, p) = settler_game();
            let near = g.player_init_city(p, 9, 3, true, true);
            let far = g.player_init_city(p, 17, 5, true, true);
            cut_sea(&mut g, true);
            let ship = g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 11, 1, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
            let (from, grp) = (g.unit_plot(ship), g.units[ship].group.unwrap());
            if assault {
                let mut v = View::new(&g, p);
                v.amphibious = Some(invasion_from(&g, near, 4));
                transport(&Ai::new(), &mut g, &mut v, grp, ship);
            } else {
                port(&mut g, p, grp, from);
            }
            assert!(leaves(&g, ship, from) && bound_for(&g, ship, g.city_plot(far)), "assault: {assault}");
        }
    }

    /// A city alone on its island is no target: the army could not land beside it.
    #[test]
    fn a_city_without_ground_to_land_on_is_no_target() {
        let (p, enemy) = (PlayerId(0), PlayerId(1));
        for ground in [false, true] {
            let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            // Water round (12, 3), but for (12, 4).
            for (x, y) in [(11, 3), (13, 3), (11, 4), (12, 4), (13, 4)] {
                if ground && (x, y) == (12, 4) {
                    continue;
                }
                let q = g.map.plot_xy(x, y).unwrap();
                g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
                g.plot_set_terrain_type(q, g.d.t("TERRAIN_COAST"), false);
            }
            g.map_recalculate_areas();
            g.update_plot_groups();
            let port = g.player_init_city(p, 9, 3, true, true);
            industrious(&mut g, port);
            let target = g.player_init_city(enemy, 12, 3, true, true);
            crate::testkit::remove_guards(&mut g);
            g.player_init_unit(enemy, g.d.t("UNIT_SCOUT"), 12, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            let ours = g.players[p].team;
            let d = g.d;
            for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
                g.team_set_has_tech(ours, tech, true, Some(p), false, false);
            }
            assert_eq!(landing_ground(&g, g.city_plot(target)).len(), usize::from(ground));
            assert_eq!(amphibious_city(&g, p, enemy).map(|a| a.city), ground.then_some(target), "ground: {ground}");
        }
    }

    /// The staging port counts the army that can board there: with all of ours on another landmass it
    /// trains attackers, one before the ships and the rest after them.
    #[test]
    fn the_staging_port_trains_the_army_that_can_board_there() {
        let (p, enemy) = (PlayerId(0), PlayerId(1));
        let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
        // The eastern landmass in two: ours x 11..=13, theirs x 15..=17.
        for y in 3..=8 {
            let q = g.map.plot_xy(14, y).unwrap();
            g.plot_set_plot_type(q, PlotType::PLOT_OCEAN, false);
            g.plot_set_terrain_type(q, g.d.t("TERRAIN_COAST"), false);
        }
        g.map_recalculate_areas();
        g.update_plot_groups();
        g.player_init_city(p, 3, 5, true, true);
        let colony = g.player_init_city(p, 12, 3, true, true);
        industrious(&mut g, colony);
        let target = g.player_init_city(enemy, 16, 3, true, true);
        crate::testkit::remove_guards(&mut g);
        g.player_init_unit(enemy, g.d.t("UNIT_SCOUT"), 16, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let (ours, theirs) = (g.players[p].team, g.players[enemy].team);
        let d = g.d;
        for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
            g.team_set_has_tech(ours, tech, true, Some(p), false, false);
        }
        // (No Sailing: the force needs ships.)
        g.team_set_has_tech(ours, d.t::<TechType>("TECH_SAILING"), false, Some(p), false, false);
        g.team_meet(ours, theirs, false);
        g.team_declare_war(ours, theirs, false, None);
        let amph = amphibious_target(&g, p).expect("a target across the water");
        assert_eq!((amph.city, amph.staging), (target, colony));

        let axe = d.t::<UnitType>("UNIT_AXEMAN");
        for _ in 0..amph.need + 2 {
            g.player_init_unit(p, axe, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        let trains = |g: &Game| match assault_production(g, colony) {
            Some(Choice::Train(_, ai)) => Some(ai),
            None => None,
            other => panic!("{other:?}"),
        };
        assert_eq!(trains(&g), Some(UnitAIType::UNITAI_ATTACK), "no army here: an attacker before the ships");
        // One here, but shut in by mountains.
        for x in 11..=13 {
            let q = g.map.plot_xy(x, 6).unwrap();
            g.plot_set_plot_type(q, PlotType::PLOT_PEAK, false);
        }
        g.player_init_unit(p, axe, 12, 8, Some(UnitAIType::UNITAI_ATTACK), None);
        assert_eq!(trains(&g), Some(UnitAIType::UNITAI_ATTACK), "the one here has no way to the port");
        g.player_init_unit(p, axe, 12, 3, Some(UnitAIType::UNITAI_ATTACK), None);
        assert_eq!(trains(&g), Some(UnitAIType::UNITAI_ASSAULT_SEA));
        let ships: Vec<UnitId> = (0..amph.need).map(|_| g.player_init_unit(p, d.t("UNIT_GALLEON"), 12, 3, Some(UnitAIType::UNITAI_ASSAULT_SEA), None)).collect();
        assert_eq!(trains(&g), Some(UnitAIType::UNITAI_ATTACK), "one of {} is here", amph.need);
        // The rest of the force, a part of it aboard.
        for i in 1..amph.need {
            let u = g.player_init_unit(p, axe, 12, 3, Some(UnitAIType::UNITAI_ATTACK), None);
            if i == 1 {
                g.unit_load_unit(u, ships[0]);
            }
        }
        assert_eq!(trains(&g), None, "the force is here");
    }

    /// A raid war takes no city: its enemy's city overseas is no target of an invasion and nothing to
    /// fight there for a stranded army; in a war of conquest it is both.
    #[test]
    fn a_raid_enemys_city_overseas_is_no_target() {
        let (p, enemy) = (PlayerId(0), PlayerId(1));
        for raid in [true, false] {
            let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            g.player_init_city(p, 9, 3, true, true);
            let target = g.player_init_city(enemy, 12, 3, true, true);
            crate::testkit::remove_guards(&mut g);
            g.player_init_unit(enemy, g.d.t("UNIT_SCOUT"), 12, 3, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            let (ours, theirs) = (g.players[p].team, g.players[enemy].team);
            let d = g.d;
            for tech in d.techs.keys().filter(|&t| d.techs[t].card.is_none()) {
                g.team_set_has_tech(ours, tech, true, Some(p), false, false);
            }
            g.team_meet(ours, theirs, false);
            if raid {
                g.team_declare_raid(ours, theirs, false);
            } else {
                g.team_declare_war(ours, theirs, false, None);
            }
            assert!(g.at_war(ours, theirs));
            assert_eq!(g.team_in_raid_war(ours, theirs), raid);
            assert_eq!(amphibious_target(&g, p).map(|a| a.city), (!raid).then_some(target), "raid war: {raid}");
            let mut v = View::new(&g, p);
            v.amphibious = None;
            let area = g.map.plots[g.city_plot(target)].area;
            assert_eq!(crate::stranded::war_target_on(&g, &v, area), !raid, "raid war: {raid}");
        }
    }

    /// An army waiting in a port overseas gets a new ship though we have one on another sea; not while
    /// one of ours can come, nor from a port whose ships cannot.
    #[test]
    fn a_ship_on_another_sea_is_none_for_a_waiting_army() {
        // Ice: none, round our ship alone, or between the two ports. (The Galleon is of another type than
        // the ship the port trains: its own reach decides.)
        let (caravel, galleon) = (("UNIT_CARAVEL", 5, 1), ("UNIT_GALLEON", 10, 4));
        for (ice, ship, wanted) in [("none", Some(caravel), false), ("none", Some(galleon), false), ("none", None, true), ("ship", Some(caravel), true), ("ports", None, false)] {
            let (p, them) = (PlayerId(0), PlayerId(1));
            let mut g = two_landmass_game_with(5, &["CIVILIZATION_BANNOR", "CIVILIZATION_ELOHIM"]);
            let (ours, theirs) = (g.players[p].team, g.players[them].team);
            for tech in ["TECH_SAILING", "TECH_OPTICS"] {
                g.team_set_has_tech(ours, g.d.t::<TechType>(tech), true, Some(p), false, false);
            }
            let c = g.player_init_city(p, 9, 3, true, true);
            g.player_init_city(them, 11, 7, true, true);
            g.teams[ours].open_borders[theirs] = true;
            g.teams[theirs].open_borders[ours] = true;
            cut_sea(&mut g, ice == "ports");
            if ice == "ship" {
                let feature = g.d.t::<FeatureType>("FEATURE_ICE");
                for (x, y) in (4..=6).flat_map(|x| (0..=2).map(move |y| (x, y))).filter(|&at| at != (5, 1)) {
                    let w = g.map.plot_xy(x, y).unwrap();
                    g.plot_set_feature_type(w, Some(feature));
                }
            }
            if let Some((unit, x, y)) = ship {
                g.player_init_unit(p, g.d.t(unit), x, y, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
            }
            let ut = best_unit(&g, c, Role::Transport).expect("a transport to train");
            assert_ne!(ut, g.d.t::<UnitType>("UNIT_GALLEON"));
            let from = g.city_plot(c);
            assert!(!new_ship_for_army(&g, p, ut, from), "no army waits");

            let u = g.player_init_unit(p, g.d.t("UNIT_ARCHER"), 11, 7, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            g.player_army_sync(p);
            g.players[p].turn_active = true;
            let (grp, q) = (g.units[u].group.unwrap(), g.unit_plot(u));
            g.group_push_mission(grp, MissionType::MISSION_SKIP, -1, -1, 0, false, false, Some(MissionAIType::MISSIONAI_PICKUP), Some(q), None);
            assert_eq!(armies_waiting(&g, p), [q]);
            assert_eq!(new_ship_for_army(&g, p, ut, from), wanted, "ice: {ice}, a ship of ours: {ship:?}");
        }
    }

    /// An exploring ship does not choose the Maelstrom itself as its goal: with one on the plot it
    /// would have gone to, it goes to another.
    #[test]
    fn a_sea_explorer_does_not_sail_into_the_maelstrom() {
        let p = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game(5);
        let team = g.players[p].team;
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if (8..=14).contains(&g.map.xy(q).0) {
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
        let ship = g.player_init_unit(p, g.d.t("UNIT_TRIREME"), 1, 5, Some(UnitAIType::UNITAI_EXPLORE_SEA), None);
        let goal = sea_explore_target(&g, &mut View::new(&g, p), ship).expect("something to reveal");
        let maelstrom = g.d.t::<ImprovementType>("IMPROVEMENT_MAELSTROM");
        g.plot_set_improvement_type(goal, Some(maelstrom));
        assert!(g.plot_is_known_maelstrom(goal, team));
        let other = sea_explore_target(&g, &mut View::new(&g, p), ship);
        assert!(other.is_some_and(|q| q != goal), "{other:?}");
    }

    /// Neither a settler nor a soldier boards a ship that explores; one that has cargo aboard all the
    /// same becomes a transport and takes it where it is going.
    #[test]
    fn nobody_boards_a_sea_explorer() {
        let (mut g, p) = settler_game();
        let team = g.players[p].team;
        let port = g.player_init_city(p, 9, 3, true, true);
        let here = g.city_plot(port);
        let ship = g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 9, 3, Some(UnitAIType::UNITAI_EXPLORE_SEA), None);
        let axe = g.player_init_unit(p, g.d.t("UNIT_AXEMAN"), 9, 3, Some(UnitAIType::UNITAI_ATTACK), None);
        let u = g.player_init_unit(p, g.d.t("UNIT_SETTLER"), 9, 3, Some(UnitAIType::UNITAI_SETTLE), None);
        assert!(g.unit_can_load_unit(u, ship, here) && g.unit_can_load_unit(axe, ship, here));
        let grp = g.units[axe].group.unwrap();
        board(&mut g, p, grp, axe, here);
        assert!(!g.unit_is_cargo(axe), "the soldier stays ashore");
        let grp = g.units[u].group.unwrap();
        let mut v = View::new(&g, p);
        assert!(settler_overseas(&Ai::new(), &mut g, &mut v, grp, u));
        assert!(!g.unit_is_cargo(u), "the settler stays ashore");
        assert_eq!(settler_waiting(&g, p), Some(here), "and waits for a ship");

        // Aboard all the same, with something left to explore.
        g.unit_load_unit(u, ship);
        assert!(g.unit_is_cargo(u));
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.map.xy(q).0 <= 3 {
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
        assert!(sea_explore_target(&g, &mut View::new(&g, p), ship).is_some());
        let fleet = g.units[ship].group.unwrap();
        let mut v = View::new(&g, p);
        sea_explore(&Ai::new(), &mut g, &mut v, fleet, ship);
        assert_eq!(g.units[ship].ai_type, Some(UnitAIType::UNITAI_SETTLER_SEA));
        assert!(leaves(&g, ship, here), "it sails");
        assert!(!v.claimed.is_empty() && v.claimed.iter().all(|&q| (12..=15).contains(&g.map.xy(q).0)), "for a site: {:?}", v.claimed);
    }

    /// Only a stack with a way to the staging port is committed to the assault and counted for it: one
    /// behind closed borders, though nearer, leaves its place to the next and does other work.
    #[test]
    fn a_stack_without_a_way_to_the_port_is_not_committed() {
        let them = PlayerId(1);
        for open in [true, false] {
            let (mut g, p) = settler_game();
            let staging = g.player_init_city(p, 9, 5, true, true);
            let target = g.player_init_city(them, 14, 5, true, true);
            foreign_strip(&mut g, p, them, 8, open);
            let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
            let near = g.player_init_unit(p, axe, 7, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            let far = g.player_init_unit(p, axe, 9, 8, Some(UnitAIType::UNITAI_ATTACK), None);
            let groups = [near, far].map(|u| g.units[u].group.unwrap());
            let mut amph = invasion_from(&g, staging, 1);
            amph.city = target;
            assert_eq!(amph.plot, g.city_plot(target));
            let goes = if open { 0 } else { 1 };
            assert_eq!(committed_groups(&g, &View::new(&g, p), &amph), [groups[goes]], "open borders: {open}");
            let (u, from) = ([near, far][goes], g.unit_plot([near, far][goes]));
            let mut v = View::new(&g, p);
            v.amphibious = Some(amph.clone());
            assert!(!amphibious(&mut g, &mut v, groups[1 - goes], [near, far][1 - goes]), "open borders: {open}: the other has its own work");
            assert!(amphibious(&mut g, &mut v, groups[goes], u));
            assert!(leaves(&g, u, from), "open borders: {open}");
            amph.need = 4;
            assert_eq!(staging_army(&g, p, &amph), if open { 2 } else { 1 }, "open borders: {open}");
        }
    }

    /// A sea explorer's goal is one it has a way to: not the unknown water behind unknown ice, of which
    /// more would be revealed.
    #[test]
    fn a_sea_explorer_chooses_a_goal_it_has_a_way_to() {
        for ice in [false, true] {
            let (mut g, p) = settler_game();
            let team = g.players[p].team;
            cut_sea(&mut g, ice);
            let ship = g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 4, 1, Some(UnitAIType::UNITAI_EXPLORE_SEA), None);
            // The ice (or the water in its place), and the east but for the water behind it.
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                let x = g.map.xy(q).0;
                if x == 0 || x == 10 || x >= 12 {
                    g.plot_set_revealed(q, team, false, false, None, false);
                }
            }
            let goal = sea_explore_target(&g, &mut View::new(&g, p), ship).expect("something to reveal");
            let x = g.map.xy(goal).0;
            assert_eq!(x, if ice { x.clamp(1, 9) } else { 11 }, "ice: {ice}");
            assert!(has_way(&g, g.units[ship].group.unwrap(), goal));
        }
    }

    /// The coasts an assault fleet sails for lie on its own waters, not behind ice it has not seen.
    #[test]
    fn a_fleet_reaches_only_its_own_waters() {
        for ice in [false, true] {
            let (mut g, p) = settler_game();
            let team = g.players[p].team;
            // (A port on each landmass: both coasts are in range.)
            g.player_init_city(p, 9, 3, true, true);
            g.player_init_city(p, 11, 3, true, true);
            cut_sea(&mut g, ice);
            for q in g.map.plot_ids().collect::<Vec<_>>() {
                if g.plot_is_water(q) && matches!(g.map.xy(q).0, 0 | 10) {
                    g.plot_set_revealed(q, team, false, false, None, false);
                }
            }
            let ship = g.player_init_unit(p, g.d.t("UNIT_TRIREME"), 5, 1, Some(UnitAIType::UNITAI_ASSAULT_SEA), None);
            let grp = g.units[ship].group.unwrap();
            let mut v = View::new(&g, p);
            let reach = fleet_reach(&g, &mut v, grp, ship);
            assert_eq!(reach.iter().any(|r| g.map.xy(r.plot).0 >= 10), !ice, "ice: {ice}");
            assert!(reach.iter().any(|r| g.map.xy(r.plot) == (9, 1)));
        }
    }

    /// A sea explorer that can carry becomes a transport when it has no way to anything unknown, and no
    /// other is trained beside a ship that finds nothing to explore.
    #[test]
    fn a_sea_explorer_without_a_way_becomes_a_transport() {
        let (mut g, p) = settler_game();
        let team = g.players[p].team;
        let caravel = g.d.t::<UnitType>("UNIT_CARAVEL");
        let ship = g.player_init_unit(p, caravel, 5, 1, Some(UnitAIType::UNITAI_EXPLORE_SEA), None);
        // Shut in by ice its team has not seen, with known water beyond it.
        let ice = g.d.t::<FeatureType>("FEATURE_ICE");
        for (x, y) in (4..=6).flat_map(|x| (0..=2).map(move |y| (x, y))).filter(|&at| at != (5, 1)) {
            let q = g.map.plot_xy(x, y).unwrap();
            g.plot_set_feature_type(q, Some(ice));
            g.plot_set_revealed(q, team, false, false, None, false);
        }
        assert_eq!(sea_explore_target(&g, &mut View::new(&g, p), ship), None);
        let fleet = g.units[ship].group.unwrap();
        let mut v = View::new(&g, p);
        sea_explore(&Ai::new(), &mut g, &mut v, fleet, ship);
        assert_eq!(g.units[ship].ai_type, Some(UnitAIType::UNITAI_SETTLER_SEA));

        // The port beside open water.
        let (mut g, p) = settler_game();
        let port = g.player_init_city(p, 9, 3, true, true);
        let from = g.city_plot(port);
        assert!(!no_goal_for_explorer(&g, p, caravel, from), "no ship to judge by");
        g.player_init_unit(p, caravel, 9, 3, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
        assert!(no_goal_for_explorer(&g, p, caravel, from), "all is known");
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.map.xy(q).0 <= 3 {
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
        assert!(!no_goal_for_explorer(&g, p, caravel, from), "the west is not");
    }

    /// A settler does not board a ship whose way to every site only seems open (unknown ice), and that
    /// ship is none for it.
    #[test]
    fn a_ship_without_a_way_to_a_site_takes_no_settler() {
        let (mut g, p) = settler_game();
        let team = g.players[p].team;
        let port = g.player_init_city(p, 9, 3, true, true);
        let here = g.city_plot(port);
        let ship = g.player_init_unit(p, g.d.t("UNIT_CARAVEL"), 9, 3, Some(UnitAIType::UNITAI_SETTLER_SEA), None);
        let ai = Ai::new();
        assert!(ship_site(&ai, &g, &mut View::new(&g, p), ship).is_some());
        assert!(ship_for_settler(&ai, &g, &mut crate::reach::Flood::default(), p, here));
        cut_sea(&mut g, true);
        for q in g.map.plot_ids().collect::<Vec<_>>() {
            if g.plot_is_water(q) && matches!(g.map.xy(q).0, 0 | 10) {
                g.plot_set_revealed(q, team, false, false, None, false);
            }
        }
        assert_eq!(ship_site(&ai, &g, &mut View::new(&g, p), ship), None);
        assert!(!ship_for_settler(&ai, &g, &mut crate::reach::Flood::default(), p, here));
    }
}
