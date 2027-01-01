//! Armies (this game's own rules; docs/ARMIES.md; docs/AI.md "Armies").
//!
//! The AI's groups become armies by themselves (the rules' army sync names every group of army
//! units), so its movement logic drives each army unchanged: a city-attack stack is an army, a
//! city's defenders are its garrison. A trained unit stands in the city that trained it, as any
//! unit; the AI's own movement takes the attackers to the field army (`campaign.rs` commits every
//! stack near the war's target and gathers them; `military::army` sends an idle one to the main
//! army, [`join_main_army`]). What an expert adds is the army's reinforcements:
//!
//! - **Target size.** At war, or preparing one, the main field army (the largest army,
//!   nearest the enemy on ties) is to be the army the war needs (`diplomacy::army_needed_for_war`):
//!   `Army::target_size`, the AI's bookkeeping (the rules do not read it).
//! - **Orders for the army** ([`order_cities`]). While the main army is short of that
//!   ([`shortfall`]), the AI places empire unit orders (ahead of the governor's choice) in the
//!   governed cities an expert would draw on: near the front (a unit that joins within
//!   [`ORDER_HORIZON`] turns, its training and its march by land), not a city that needs its
//!   production for its own defence ([`can_spare`]), not a city with an empire order already
//!   queued (one at a time); as many cities as the army lacks units, the soonest to deliver first.
//!   The unit is [`reinforcement_unit`]: siege up to a third of the army, then the best attacker
//!   against cities. Nothing is withdrawn: an order beyond the need completes, and a city in
//!   danger drops its empire orders for a defender (`governor::yield_to_defense`). Directly ruled
//!   cities get no such orders: they choose by `production.rs`.
//! - **Muster** ([`muster`], docs/MUSTER.md section 9). Before those orders, the main army
//!   standing in one of our cities that may muster has the unit it would order there trained into
//!   it: a muster pick (an empire order naming the army), in a governed city or one run by hand,
//!   one at a time. The army moves as before; a move ends the muster and withdraws the pick. A
//!   city run by hand in danger drops its picks for a defender ([`drop_muster_picks`]).
//! - **Commissions** ([`commissions`], docs/MUSTER.md section 9). Under the military civic the
//!   main army holds a commission first, then the largest other land armies of two or more units
//!   (by places), up to the cap; when the cap is full and the main army has none, the smallest
//!   commissioned army gives its one up. A lone unit, a garrison and a disbanding army get none.
//!   A commissioned main army short of its target musters from the pool where it stands (every
//!   unit it lacks, up to the commission's places, in one command), walks to a city of ours that
//!   can train its reinforcement when it is idle and no enemy is near ([`commissioned_move`]),
//!   and stays while its pool muster has picks left; the picks count as coming ([`shortfall`]).
//!   [`commission_saving`] is the curve's gold the commissions lift (the civic's value,
//!   `empire::civic_value`).
//! - **Defenders in the garrison.** A city defender that walked to another of our cities (an
//!   army of its own on the way) joins that city's garrison when it arrives.
//! - **One garrison overnight** ([`to_garrisons`], [`from_garrisons`]). Squads never mix armies, so
//!   field stacks standing in one of our cities would meet its attackers each by itself, a lone unit
//!   first. At the end of the turn they serve in the city's garrison (all but the main army, a
//!   commissioned one, one with an order of its own and the raiding party), and squads form across
//!   them; at the start of the next each is an army again. Their groups and orders stay as they are.
//! - **Casters and scouts in armies** (the rules made mages and recon units army units,
//!   2026-11-29): an arcane caster that marches with a stack is in its army, but the AI's sizes
//!   count the army's fighters only ([`army_fighters`]: the casters do not fill the war's target
//!   size, as before, when they stood beside the army); a lone explorer or caster is a one-unit
//!   army, never the main army (two units at least) and never sent to it ([`join_main_army`]).

use ffh_core::army::{EscortTarget, Station};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::OrderData;
use ffh_data::*;

use crate::production::{self as prod, Role};

/// The unit roles that go to the field army.
const FIELD_ROLES: [UnitAIType; 4] = [UnitAIType::UNITAI_ATTACK, UnitAIType::UNITAI_ATTACK_CITY, UnitAIType::UNITAI_COLLATERAL, UnitAIType::UNITAI_COUNTER];

/// Whether `o` trains a field unit (an army unit in one of [`FIELD_ROLES`]).
fn is_field_order(g: &Game, o: &OrderData) -> bool {
    o.order_type == OrderType::ORDER_TRAIN && o.data1 >= 0 && opt_from_i32::<UnitAIType>(o.data2).is_some_and(|r| FIELD_ROLES.contains(&r)) && g.unit_type_is_army_unit(UnitType::from_usize(o.data1 as usize))
}

/// Whether `o` is an empire order for a field unit: what [`order_cities`] places for the main
/// army (and the governed empire's ladder orders, `governor::place_empire_orders`). Such a unit
/// is the army's, not its city's.
pub(crate) fn is_army_order(g: &Game, o: &OrderData) -> bool {
    o.empire && is_field_order(g, o)
}

/// The team `p`'s army is for: the one it prepares a war against, else one it is at war with, raid wars
/// left out (they take no city, and send a raiding party, not the army). Of several, the one the
/// campaign's stacks were last sent against, else the one whose cities are nearest ours by land.
pub(crate) fn war_team(g: &Game, p: PlayerId) -> Option<TeamId> {
    let team = g.players[p].team;
    if let Some(t) = crate::diplomacy::preparing_target(g, team) {
        return Some(t);
    }
    let foes: Vec<TeamId> = g.team_ids().filter(|&t| t != team && g.team_is_alive(t) && !g.team_is_barbarian(t) && g.team_at_full_war(team, t)).collect();
    if foes.len() < 2 {
        return foes.first().copied();
    }
    crate::campaign::last_enemy(g, p, &foes).or_else(|| foes.into_iter().min_by_key(|&t| (crate::diplomacy::reach_distance(g, team, t).unwrap_or(i32::MAX), t)))
}

pub fn turn(g: &mut Game, p: PlayerId) {
    prepare(g, p);
    reinforce(g, p, &[]);
}

/// Whether group `grp` of `p` is made only of units that serve in land armies (no hero, settler
/// or summon with them) and stands ashore in a city of ours: it can pass between an army and the
/// city's garrison as it is.
fn garrisonable(g: &Game, p: PlayerId, grp: GroupId) -> bool {
    g.groups.contains(grp)
        && !g.groups[grp].units.is_empty()
        && g.group_plot(grp).and_then(|q| g.map.plots[q].plot_city).is_some_and(|c| g.cities.contains(c) && g.cities[c].owner == p)
        && g.groups[grp].units.iter().all(|&u| g.unit_is_army_unit(u) && !g.unit_is_cargo(u) && g.units[u].waypoint.is_none())
}

/// The end of the turn, after the units have moved and the main army's muster: the armies of `p`
/// that stand in its cities join their garrisons, so that the squads sorted next hold every soldier
/// there and a city is not defended by one army of one unit after another. Not the main army (its
/// target size and musters are its own), a commissioned army (its squads are dealt at each battle),
/// one with muster picks under way (they would go with the army), one with a standing order or one a fleet or a vassal follows, one disbanding or a raiding party.
pub fn to_garrisons(g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) {
        return;
    }
    let main = active_main_army(g, p, war_team(g, p));
    let parties = crate::raid_wars::parties(g, p);
    let followed = |g: &Game, a: ArmyId| {
        g.players[p].armies.iter().any(|&f| g.armies[f].station == Station::Escort(EscortTarget::Army(a)))
            || g.team_ids().any(|t| g.teams[t].vassal_waypoint == ffh_core::vassals::VassalWaypoint::Support(a))
    };
    let mut joined = false;
    for a in g.players[p].armies.clone() {
        let army = &g.armies[a];
        let Some(grp) = army.group else { continue };
        if Some(a) == main || parties.contains(&a) || army.target_size > 0 || army.commissioned || !army.muster_picks.is_empty() || army.disband_to.is_some() || army.station != Station::None || g.army_is_fleet(a) || !garrisonable(g, p, grp) || followed(g, a) {
            continue;
        }
        let units = g.army_units(a);
        if units.iter().any(|&u| g.units[u].group != Some(grp)) {
            continue;
        }
        crate::trace!(g, p, "{} ({} units) serves in the garrison of its city overnight", g.armies[a].name, units.len());
        for u in units {
            g.units[u].army = None;
        }
        joined = true;
    }
    if joined {
        g.player_army_sync(p);
    }
}

/// The start of the turn, before anything reads the armies (a raid war's party, the main army, the
/// commissions): each field stack in a city's garrison is an army again and attacks in squads of its
/// own.
pub fn from_garrisons(g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) {
        return;
    }
    let mut formed = false;
    for grp in g.players[p].groups.clone() {
        if garrisonable(g, p, grp) && g.group_get_head_unit(grp).is_some_and(|h| crate::military::is_army_unit(g, h)) && g.groups[grp].units.iter().all(|&u| g.units[u].army.is_none()) {
            let units = g.groups[grp].units.clone();
            formed |= g.army_form_unsynced(p, &units).is_ok();
        }
    }
    if formed {
        g.player_army_sync(p); // (once for all of them)
    }
}

/// Pre-movement army setup: garrisons, main army target size, and commissions.
pub fn prepare(g: &mut Game, p: PlayerId) {
    if g.player_is_barbarian(p) {
        return;
    }
    // A defender that walked into one of our cities to hold it serves in the city's garrison, not
    // as an army of its own (an expert's garrison: what holds the city, in one place).
    let mut garrisoned = false;
    for a in g.players[p].armies.clone() {
        // (Fleets are not armies here: the AI's navy is `naval.rs`'s, docs/NAVAL.md section 8.)
        if g.army_is_fleet(a) {
            continue;
        }
        let units = g.army_units(a);
        let in_city = g.army_plot(a).and_then(|plot| g.map.plots[plot].plot_city).is_some_and(|c| g.cities.contains(c) && g.cities[c].owner == p);
        if in_city && g.armies[a].disband_to.is_none() && !units.is_empty() && units.iter().all(|&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)) {
            crate::trace!(g, p, "{} ({} units) joins the garrison of its city", g.armies[a].name, units.len());
            for u in units {
                g.units[u].army = None;
            }
            garrisoned = true;
        }
    }
    if garrisoned {
        g.player_army_sync(p);
    }
    let target = war_team(g, p);
    let main = active_main_army(g, p, target);
    if let Some(a) = main {
        g.armies[a].target_size = match target {
            Some(t) => crate::diplomacy::army_needed_for_war(g, p, t),
            None => g.player_vassal_field_target(p),
        };
    }
    // Under the military civic: the main army's commission first (docs/MUSTER.md, section 9).
    commissions(g, p, main);
    // Only the main army has a target size (at peace, none). Through a turn without a main army
    // while the war lasts (at sea), the last one keeps its target: it is the main
    // one again when it lands (`main_army` reads it).
    if main.is_some() || target.is_none() {
        for a in g.players[p].armies.clone() {
            if Some(a) != main && g.armies[a].disband_to.is_none() && !g.army_is_fleet(a) {
                g.armies[a].target_size = 0;
            }
        }
    }
}

fn active_main_army(g: &Game, p: PlayerId, target: Option<TeamId>) -> Option<ArmyId> {
    let team = g.players[p].team;
    let mobilized_vassal = g.team_is_a_vassal(team) && g.teams[team].vassal_mandate == ffh_core::vassals::VassalMandate::Mobilize;
    target.and_then(|t| main_army(g, p, t)).or_else(|| {
        if !mobilized_vassal {
            return None;
        }
        g.players[p]
            .armies
            .iter()
            .copied()
            .filter(|&a| g.armies.contains(a) && !g.army_is_fleet(a) && g.armies[a].disband_to.is_none())
            .max_by_key(|&a| (army_fighters(g, a).len(), std::cmp::Reverse(a)))
    })
}

/// Post-movement reinforcements: muster into a main army that stayed in one of our cities this
/// turn (preventing same-turn muster-and-move withdrawals), then place empire orders in nearby
/// governed cities for any remaining shortfall. `leaving`: the groups the war's operations march
/// (`campaign::Plan::marching`): the army among them gets no muster, which its march would end
/// and with it the production of the pool's first pick; the cities get the orders.
pub fn reinforce(g: &mut Game, p: PlayerId, leaving: &[GroupId]) {
    if g.player_is_barbarian(p) {
        return;
    }
    let target = war_team(g, p);
    let Some(a) = active_main_army(g, p, target) else { return };
    if g.armies[a].target_size <= 0 {
        g.armies[a].target_size = match target {
            Some(t) => crate::diplomacy::army_needed_for_war(g, p, t),
            None => g.player_vassal_field_target(p),
        };
    }
    let short = shortfall(g, p, a);
    if crate::trace_on(p) {
        let (units, orders) = coming(g, p, a);
        let home = units.iter().filter(|&&u| g.map.plots[g.unit_plot(u)].plot_city.is_some_and(|c| g.cities[c].owner == p)).count();
        crate::trace!(g, p, "armies: the {} (size {} of {}, short {}): {} field units outside it ({} in our cities), {} orders", g.armies[a].name, army_fighters(g, a).len(), g.armies[a].target_size, short, units.len(), home, orders.len());
    }
    if short <= 0 {
        return;
    }
    // The army in one of our cities: the unit it would order there is a muster pick, trained into
    // the army (docs/MUSTER.md, section 9); a commissioned army's picks are paid by the pool.
    let marches = g.armies[a].group.is_some_and(|grp| leaving.contains(&grp));
    let short = if marches { short } else { short - muster(g, p, a, short) };
    if short <= 0 {
        return;
    }
    let picked = order_cities(g, p, a, short as usize);
    if crate::trace_on(p) {
        let names: Vec<String> = picked.iter().map(|&(c, ..)| g.d.text.name(&g.cities[c].name).to_string()).collect();
        crate::trace!(g, p, "armies: the {} orders units in [{}]", g.armies[a].name, names.join(", "));
    }
    for (c, unit, role) in picked {
        match crate::production_alloc::push_empire(g, crate::production_alloc::Writer::MainArmy, p, c, OrderType::ORDER_TRAIN, unit.i(), role.i()) {
            Ok(()) => g.tel_decision(p, "empire_order", g.d.units[unit].base.type_.as_str(), "main_army", 0, String::new),
            Err(e) => crate::trace!(g, p, "armies: no order in {} for {}: {e}", g.d.text.name(&g.cities[c].name), g.d.units[unit].base.type_),
        }
    }
}

/// Main army `a` of `p`, `short` units short of its target size, standing in one of our cities
/// that may muster: units are trained into it. How many picks were placed.
///
/// - An ordinary army (docs/MUSTER.md, section 3): in a city that can spare its production
///   ([`can_spare`]), with no ritual at the head of its queue and no empire order or muster pick queued there (one
///   at a time, as for empire orders), the unit it would order there ([`reinforcement_unit`])
///   becomes a muster pick, so it joins the army when trained. A governed city and a city run by
///   hand alike.
/// - A commissioned army (the pool, section 6): [`pool_muster`]. Every city pays, so neither
///   [`can_spare`] nor "one at a time" applies.
///
/// Not an army passing through (its group has a mission queued, or walks on next turn: `military::walking_to`). The army's own movement is
/// untouched: its group's activity is what it was (the rules put a mustering army to sleep), and
/// when the campaign moves it, the rules end the muster and withdraw the picks.
fn muster(g: &mut Game, p: PlayerId, a: ArmyId, short: i32) -> i32 {
    let Some(plot) = g.army_plot(a) else { return 0 };
    let Some(c) = g.map.plots[plot].plot_city.filter(|&c| g.cities.contains(c) && g.cities[c].owner == p) else { return 0 };
    if g.army_muster_refusal(a).is_some() && g.army_muster_city(a) != Some(c) {
        return 0;
    }
    let Some(grp) = g.armies[a].group.filter(|&grp| g.groups.contains(grp)) else { return 0 };
    if !g.groups[grp].mission_queue.is_empty() || crate::military::walking_to(g, grp).is_some() {
        return 0;
    }
    if g.armies[a].commissioned {
        return pool_muster(g, p, a, c, grp, short);
    }
    if g.cities[c].order_queue.iter().any(|o| o.empire) || g.city_head_ritual(c).is_some() || !can_spare(g, c) {
        return 0;
    }
    let Some((unit, role)) = reinforcement_unit(g, c, a) else { return 0 };
    if let Some(why) = g.army_muster_pick_refusal(a, unit) {
        crate::trace!(g, p, "armies: no muster of {} in {}: {why}", g.d.units[unit].base.type_, g.d.text.name(&g.cities[c].name));
        return 0;
    }
    i32::from(place_muster(g, p, a, c, grp, &[unit], role))
}

/// Commissioned main army `a` of `p` in its city `c` (group `grp`), `short` units short: the
/// picks the pool pays, each as [`reinforcement_unit`] would choose it with the earlier picks
/// counted, until the shortfall or the commission's places (its units and picks together) run
/// out, or the pool would pay the next one only past [`ORDER_HORIZON`] turns (the first pick apart:
/// the army holds for it); in one command per AI role. How many were placed.
fn pool_muster(g: &mut Game, p: PlayerId, a: ArmyId, c: CityId, grp: GroupId, short: i32) -> i32 {
    let mut left = g.player_commission_places(p) - g.army_muster_places(a);
    let (mut siege, mut total) = siege_count(g, p, a);
    let mut picks: Vec<(UnitType, UnitAIType)> = Vec::new();
    let mut cost = g.army_muster_pool_ahead_cost(a) + g.army_muster_need(a);
    for _ in 0..short.max(0) {
        let Some((unit, role)) = unit_for(g, c, siege * 3 < total) else { break };
        let places = 1 + g.d.units[unit].large as i32;
        if places > left {
            break;
        }
        if let Some(why) = g.army_muster_pick_refusal(a, unit) {
            crate::trace!(g, p, "armies: no muster of {} in {}: {why}", g.d.units[unit].base.type_, g.d.text.name(&g.cities[c].name));
            break;
        }
        cost += g.city_production_needed_unit(c, unit);
        let turns = g.muster_pool_turns(p, cost);
        if !(1..=ORDER_HORIZON).contains(&turns) && !(picks.is_empty() && pool_picks(g, a).is_empty()) {
            break;
        }
        left -= places;
        total += 1;
        siege += i32::from(siege_role(Some(role)));
        picks.push((unit, role));
    }
    let mut placed = 0;
    for role in [UnitAIType::UNITAI_ATTACK_CITY, UnitAIType::UNITAI_ATTACK] {
        let units: Vec<UnitType> = picks.iter().filter(|&&(_, r)| r == role).map(|&(u, _)| u).collect();
        if !units.is_empty() && place_muster(g, p, a, c, grp, &units, role) {
            placed += units.len() as i32;
        }
    }
    placed
}

/// Army `a` of `p` musters `units` (AI role `role`) in city `c`; its group `grp` keeps its
/// activity. Whether the command was taken.
fn place_muster(g: &mut Game, p: PlayerId, a: ArmyId, c: CityId, grp: GroupId, units: &[UnitType], role: UnitAIType) -> bool {
    let activity = g.groups[grp].activity_type;
    let names = units.iter().map(|&u| g.d.units[u].base.type_.as_str()).collect::<Vec<_>>().join(",");
    match crate::production_alloc::muster(g, crate::production_alloc::Writer::MusterPick, c, p, a, units, Some(role)) {
        Ok(()) => {
            if g.groups.contains(grp) {
                g.group_set_activity_type(grp, activity);
            }
            crate::trace!(g, p, "armies: the {} musters [{names}] in {}", g.armies[a].name, g.d.text.name(&g.cities[c].name));
            let why = if g.armies[a].commissioned { "pool" } else { "main_army" };
            for &u in units {
                g.tel_decision(p, "muster", g.d.units[u].base.type_.as_str(), why, 0, String::new);
            }
            true
        }
        Err(e) => {
            crate::trace!(g, p, "armies: no muster of [{names}] in {}: {e}", g.d.text.name(&g.cities[c].name));
            false
        }
    }
}

/// City `c` run by hand, in danger (no defender, or a garrison the threat overwhelms:
/// `production::emergency`): the muster picks leading its queue are taken off by `w` (what was put
/// into them stays with the unit type), so the defender it chooses is trained first. (A governed
/// city drops them with its other empire orders, `governor::yield_to_defense`.) How many were taken
/// off.
pub(crate) fn drop_muster_picks(g: &mut Game, c: CityId, w: crate::production_alloc::Writer) -> usize {
    let p = g.cities[c].owner;
    let mut dropped = 0;
    while let Some((i, a)) = g.cities.contains(c).then(|| g.cities[c].order_queue.iter().enumerate().find_map(|(i, o)| o.muster.map(|a| (i, a)))).flatten() {
        if crate::production_alloc::muster_remove(g, w, c, p, a, i).is_err() {
            // (A pick of an army that no longer musters here: the rules' check withdraws it.)
            crate::production_alloc::pop(g, w, c, i as i32, false, true);
        }
        dropped += 1;
    }
    dropped
}

/// Turns within which the unit a city trains for the main army should join it (its production
/// turns there and its march by land): a city farther from the front than that is not drawn on
/// (its unit would come after the fighting it is for).
const ORDER_HORIZON: i32 = 20;

/// The field units on their way to main army `a` of `p`, or to be trained for it: every field unit
/// of ours on the army's landmass outside it with a way to it (`military::is_army_unit`: the campaign
/// commits and gathers them, the idle ones walk to it, [`join_main_army`]), and every field order in the
/// queues of our cities from which it can be walked to over open land (`campaign::open_ground`;
/// the empire orders, [`is_army_order`], and a directly ruled city's own field
/// unit at the head of its queue).
fn coming(g: &Game, p: PlayerId, a: ArmyId) -> (Vec<UnitId>, Vec<(CityId, usize)>) {
    let at = g.army_plot(a);
    let area = at.map(|at| g.map.plots[at].area);
    // (Asked once a group.)
    let mut ways: Vec<(GroupId, bool)> = Vec::new();
    let mut comes = |u: UnitId| {
        let (Some(at), Some(grp)) = (at, g.units[u].group) else { return false };
        if let Some(&(_, way)) = ways.iter().find(|w| w.0 == grp) {
            return way;
        }
        let way = crate::naval::has_way(g, grp, at);
        ways.push((grp, way));
        way
    };
    let units = g.players[p]
        .units
        .iter()
        .copied()
        .filter(|&u| g.units.contains(u) && g.units[u].army != Some(a) && crate::military::is_army_unit(g, u) && !g.unit_is_cargo(u) && g.unit_plot_opt(u).is_some_and(|q| Some(g.map.plots[q].area) == area) && comes(u))
        .collect();
    let open = at.map(|at| crate::campaign::open_ground(g, p, at));
    let mut orders = Vec::new();
    for &c in &g.players[p].cities {
        if open.as_ref().is_some_and(|o| !o[g.city_plot(c).idx()]) {
            continue;
        }
        let governed = g.city_is_governed(c);
        // (A directly ruled city's own order is the first behind its lead orders: a muster pick
        // may lead its queue.)
        let lead = g.city_lead_orders(c);
        for (i, o) in g.cities[c].order_queue.iter().enumerate() {
            if is_army_order(g, o) || i == lead && !governed && !o.empire && is_field_order(g, o) {
                orders.push((c, i));
            }
        }
    }
    (units, orders)
}

/// How many units main army `a` of `p` lacks: its target size less its units, the field units of
/// ours outside it on its landmass with a way to it, the field orders in our queues ([`coming`]) and its own pool
/// muster's picks ([`pool_picks`]).
pub(crate) fn shortfall(g: &Game, p: PlayerId, a: ArmyId) -> i32 {
    let (units, orders) = coming(g, p, a);
    g.armies[a].target_size - army_fighters(g, a).len() as i32 - units.len() as i32 - orders.len() as i32 - pool_picks(g, a).len() as i32
}

/// The picks of army `a`'s muster from the pool while it holds (docs/MUSTER.md, section 6); empty
/// otherwise.
fn pool_picks(g: &Game, a: ArmyId) -> &[(UnitType, i32)] {
    if g.army_muster_from_pool(a) && g.army_muster_city(a).is_some() {
        &g.armies[a].muster_picks
    } else {
        &[]
    }
}

/// The units of army `a` that count toward its size: all but its arcane casters
/// (`magic::arcane`: a caster marching with the army is in it, but is no soldier the war's
/// target size asks for).
pub(crate) fn army_fighters(g: &Game, a: ArmyId) -> Vec<UnitId> {
    g.army_units(a).into_iter().filter(|&u| !crate::magic::arcane(g, u)).collect()
}

/// Whether city `c` can spare its production for an army: it holds against what threatens its
/// owner there (a defender at least, and the defense `production::emergency` would not switch to
/// a defender for), and it is not training a defender for itself.
fn can_spare(g: &Game, c: CityId) -> bool {
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let (defenders, defense, _) = crate::production::garrison(g, p, plot);
    let threat = crate::production::local_threat(g, p, plot, 2);
    if defenders == 0 || defense * 3 / 2 < threat {
        return false;
    }
    !prod::own_order(g, c).is_some_and(|o| o.order_type == OrderType::ORDER_TRAIN && matches!(opt_from_i32::<UnitAIType>(o.data2), Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER)))
}

/// The governed cities of `p` that take an order for main army `a` this turn, at most `slots`,
/// with the unit each trains: cities on the army's landmass whose unit can reach it over land open to
/// us (`campaign::open_ground`: [`coming`] would not count one trained beyond closed borders), that
/// can spare their production ([`can_spare`]) and have no empire order queued (nor a ritual under
/// way), the soonest to
/// deliver first (training plus march, within [`ORDER_HORIZON`]; the march guessed from the
/// distance to rank them, then found along the land).
pub fn order_cities(g: &Game, p: PlayerId, a: ArmyId, slots: usize) -> Vec<(CityId, UnitType, UnitAIType)> {
    let Some(at) = g.army_plot(a) else { return Vec::new() };
    let area = g.map.plots[at].area;
    let open = crate::campaign::open_ground(g, p, at);
    // The candidates by their training time and a quick guess at the march (two plots a move: a
    // road on most of the way), then the march along the land, nearest first, until the slots
    // are filled: the land path is searched for a few cities a turn, not for every one.
    let siege = wants_siege(g, p, a);
    let (ax, ay) = g.map.xy(at);
    let mut cands: Vec<(i32, CityId, UnitType, UnitAIType, i32)> = Vec::new();
    for &c in &g.players[p].cities {
        // (Not a city with a ritual at the head of its queue, begun or not: nothing goes ahead of it.)
        if !g.city_is_governed(c) || g.map.plots[g.city_plot(c)].area != area || !open[g.city_plot(c).idx()] || g.cities[c].order_queue.iter().any(|o| o.empire) || g.city_head_ritual(c).is_some() || !can_spare(g, c) {
            continue;
        }
        let Some((unit, role)) = unit_for(g, c, siege) else { continue };
        let production = g.city_production_turns_left_unit(c, unit, 0);
        let guess = g.plot_distance(g.cities[c].x, g.cities[c].y, ax, ay) / (2 * g.d.units[unit].moves.max(1));
        if production + guess <= ORDER_HORIZON {
            cands.push((production + guess, c, unit, role, production));
        }
    }
    cands.sort_by_key(|&(guess, c, ..)| (guess, c));
    let mut picked: Vec<(i32, CityId, UnitType, UnitAIType)> = Vec::new();
    for (_, c, unit, role, production) in cands {
        if picked.len() >= slots {
            break;
        }
        let Some(march) = g.march_turns(p, unit, g.city_plot(c), at) else { continue };
        if production + march <= ORDER_HORIZON {
            crate::trace!(g, p, "armies: the {} picks {} ({} in {} turns, {} to march)", g.armies[a].name, g.d.text.name(&g.cities[c].name), g.d.units[unit].base.type_, production, march);
            picked.push((production + march, c, unit, role));
        }
    }
    picked.sort_by_key(|&(turns, c, ..)| (turns, c));
    picked.into_iter().map(|(_, c, unit, role)| (c, unit, role)).collect()
}

/// The unit city `c` trains for main army `a` of its owner: siege while it is less than a third
/// of the army ([`wants_siege`]), else the best attacker against cities, else any attacker; only
/// units that serve in armies (a hero would stay in the city, and the army would never fill).
pub fn reinforcement_unit(g: &Game, c: CityId, a: ArmyId) -> Option<(UnitType, UnitAIType)> {
    unit_for(g, c, wants_siege(g, g.cities[c].owner, a))
}

/// Whether main army `a` of `p` wants siege: less than a third of it is siege (city attackers and
/// collateral units by their AI role), the field units and orders coming to it included
/// ([`coming`]).
fn wants_siege(g: &Game, p: PlayerId, a: ArmyId) -> bool {
    let (siege, total) = siege_count(g, p, a);
    siege * 3 < total
}

/// Whether AI role `r` is siege (a city attacker or a collateral unit).
fn siege_role(r: Option<UnitAIType>) -> bool {
    matches!(r, Some(UnitAIType::UNITAI_ATTACK_CITY) | Some(UnitAIType::UNITAI_COLLATERAL))
}

/// Main army `a` of `p`'s siege units and all its units, the field units, orders and pool picks
/// coming to it included ([`coming`], [`pool_picks`]): (siege, total).
fn siege_count(g: &Game, p: PlayerId, a: ArmyId) -> (i32, i32) {
    let (units, orders) = coming(g, p, a);
    let mut siege = 0;
    let mut total = 0;
    for u in army_fighters(g, a).into_iter().chain(units) {
        total += 1;
        siege += i32::from(siege_role(g.units[u].ai_type));
    }
    for (oc, i) in orders {
        total += 1;
        siege += i32::from(siege_role(opt_from_i32::<UnitAIType>(g.cities[oc].order_queue[i].data2)));
    }
    for &(_, role) in pool_picks(g, a) {
        total += 1;
        siege += i32::from(siege_role(opt_from_i32::<UnitAIType>(role)));
    }
    (siege, total)
}

/// The army unit city `c` trains for the main army: siege when `siege` (and it can), else the
/// best attacker against cities, else any attacker.
fn unit_for(g: &Game, c: CityId, siege: bool) -> Option<(UnitType, UnitAIType)> {
    let army_unit = |u: UnitType| g.unit_type_is_army_unit(u);
    if siege {
        if let Some(u) = prod::best_unit_where(g, c, Role::Siege, army_unit) {
            return Some((u, UnitAIType::UNITAI_ATTACK_CITY));
        }
    }
    prod::best_unit_where(g, c, Role::CityAttack, army_unit).or_else(|| prod::best_unit_where(g, c, Role::Attack, army_unit)).map(|u| (u, UnitAIType::UNITAI_ATTACK))
}

/// Where idle field stack `grp` of `p` (nothing else to do this turn: `military::army`'s last
/// resort) goes to join the main army, at war or preparing one: the main army's plot, on the
/// stack's landmass, when the stack is not part of it. (The campaign gathers the stacks near the
/// war's target; this takes the ones it leaves, such as a unit just trained in a city far from it.)
pub(crate) fn join_main_army(g: &Game, p: PlayerId, grp: GroupId) -> Option<PlotIdx> {
    let head = g.group_get_head_unit(grp)?;
    // (Not an explorer or a caster: their own roles move them, `units::role_of`.)
    if g.units[head].ai_type == Some(UnitAIType::UNITAI_EXPLORE) || crate::magic::arcane(g, head) {
        return None;
    }
    let a = main_army(g, p, war_team(g, p)?)?;
    let at = g.army_plot(a)?;
    let here = g.unit_plot(head);
    if g.units[head].army == Some(a) || at == here || g.map.plots[at].area != g.map.plots[here].area {
        return None;
    }
    Some(at)
}

/// Our main field army against `target`: the largest army (at least two units) not disbanding,
/// the nearest to `target`'s cities on ties -- but the main army so far (the one with a target
/// size: [`turn`] gives it to the main army alone) stays the main one while it is at least two
/// thirds the size of the largest. An expert keeps reinforcing the stack he fights with:
/// switching whenever another stack was a unit larger for a turn (the AI's stacks split for
/// strikes and merge again) withdrew a third of the requisition orders placed in the first games
/// (the rules' requisition, removed 2026-11). An army with a way by land to a city of `target`'s that
/// we have found comes before one without: a stack shut in by a third team's closed borders, or on
/// another landmass, fights nothing, however large.
pub(crate) fn main_army(g: &Game, p: PlayerId, target: TeamId) -> Option<ArmyId> {
    let their_cities: Vec<(i32, i32)> = g.player_ids().filter(|&q| g.players[q].alive && g.players[q].team == target).flat_map(|q| g.players[q].cities.iter().map(|&c| (g.cities[c].x, g.cities[c].y)).collect::<Vec<_>>()).collect();
    let mut armies: Vec<(i32, i32, ArmyId)> = Vec::new();
    let mut current: Option<ArmyId> = None;
    for &a in &g.players[p].armies {
        if !g.armies.contains(a) || g.armies[a].disband_to.is_some() || g.army_is_fleet(a) {
            continue;
        }
        let size = army_fighters(g, a).len() as i32;
        if size < 2 {
            continue;
        }
        if g.armies[a].target_size > 0 && current.is_none() {
            current = Some(a);
        }
        let Some(plot) = g.army_plot(a) else { continue };
        let (x, y) = g.map.xy(plot);
        let dist = their_cities.iter().map(|&(cx, cy)| g.plot_distance(x, y, cx, cy)).min().unwrap_or(i32::MAX / 2);
        armies.push((size, -dist, a));
    }
    armies.sort_by(|a, b| b.cmp(a));
    // The first of `ranked` with a way.
    let leads = |ranked: &mut dyn Iterator<Item = ArmyId>| {
        let ranked: Vec<(GroupId, ArmyId)> = ranked.filter_map(|a| Some((g.armies[a].group.filter(|&grp| g.groups.contains(grp))?, a))).collect();
        let grp = crate::campaign::first_with_a_way_to(g, p, target, ranked.iter().map(|r| r.0))?;
        ranked.iter().find(|r| r.0 == grp).map(|r| r.1)
    };
    let with_way = leads(&mut armies.iter().map(|x| x.2));
    let best = with_way.or(armies.first().map(|x| x.2))?;
    let size = |a: ArmyId| armies.iter().find(|x| x.2 == a).map_or(0, |x| x.0);
    match current.filter(|&c| c != best && size(c) * 3 >= size(best) * 2) {
        Some(c) if with_way.is_none() || leads(&mut std::iter::once(c)).is_some() => Some(c),
        _ => Some(best),
    }
}

// -------------------------------------------------------------------------------------------
// Commissions (docs/MUSTER.md, sections 5 and 9)
// -------------------------------------------------------------------------------------------

/// The places army `a`'s units fill (a large unit 2).
fn army_places(g: &Game, a: ArmyId) -> i32 {
    g.army_units(a).iter().map(|&u| g.unit_squad_places(u)).sum()
}

/// Whether army `a` is one the AI gives a commission: a land army of two or more units, not
/// disbanding, not city defenders only (a garrison on its way).
fn commission_worthy(g: &Game, a: ArmyId) -> bool {
    if !g.armies.contains(a) || g.army_is_fleet(a) || g.armies[a].disband_to.is_some() {
        return false;
    }
    let units = g.army_units(a);
    units.len() >= 2 && !units.iter().all(|&u| matches!(g.units[u].ai_type, Some(UnitAIType::UNITAI_CITY_DEFENSE) | Some(UnitAIType::UNITAI_CITY_COUNTER)))
}

/// Player `p`'s commissions, each turn under the military civic (`player_commission_cap > 0`):
/// a commission held by an army no longer worth one (a lone unit left, a disbanding army) and
/// mustering nothing from the pool goes back; `main` (the main army) holds one, taken from the
/// smallest commissioned army when the cap is full (one mustering nothing first); then the
/// largest other armies worth one, by places, then the older, while commissions are left.
pub(crate) fn commissions(g: &mut Game, p: PlayerId, main: Option<ArmyId>) {
    let cap = g.player_commission_cap(p);
    if cap <= 0 {
        return;
    }
    for a in g.players[p].armies.clone() {
        if g.armies.contains(a) && g.armies[a].commissioned && !commission_worthy(g, a) && pool_picks(g, a).is_empty() && g.army_decommission(p, a).is_ok() {
            crate::trace!(g, p, "armies: the {} gives its commission back", g.armies[a].name);
            g.tel_decision(p, "commission", "taken_back", "unworthy", 0, String::new);
        }
    }
    let main = main.filter(|&a| commission_worthy(g, a));
    if let Some(m) = main.filter(|&m| !g.armies[m].commissioned && g.player_commissions(p) >= cap) {
        let smallest = g.players[p].armies.iter().copied().filter(|&a| a != m && g.armies.contains(a) && g.armies[a].commissioned).min_by_key(|&a| (!pool_picks(g, a).is_empty(), army_places(g, a), a));
        if let Some(s) = smallest {
            if g.army_decommission(p, s).is_ok() {
                crate::trace!(g, p, "armies: the {} gives its commission to the {}", g.armies[s].name, g.armies[m].name);
                g.tel_decision(p, "commission", "taken_back", "main_army", 0, String::new);
            }
        }
    }
    let mut others: Vec<(i32, i32, ArmyId)> = g.players[p].armies.iter().copied().filter(|&a| Some(a) != main && commission_worthy(g, a)).map(|a| (-army_places(g, a), g.armies[a].formed_turn, a)).collect();
    others.sort();
    for a in main.into_iter().chain(others.into_iter().map(|(.., a)| a)) {
        if g.player_commissions(p) >= cap {
            break;
        }
        if g.armies[a].commissioned || g.army_commission_refusal(a).is_some() {
            continue;
        }
        if g.army_commission(p, a).is_ok() {
            crate::trace!(g, p, "armies: the {} is commissioned", g.armies[a].name);
            g.tel_decision(p, "commission", "given", if Some(a) == main { "main_army" } else { "largest" }, 0, String::new);
        }
    }
}

/// The curve's gold per turn (before the handicap's percents) that the commissions lift for `p`
/// (docs/MUSTER.md, section 4): holding the military civic, what its commissioned armies' free
/// soldiers save now; without it, what commissions would save given to its largest land armies of
/// two or more units (as adopting the civic gives them, `player_commission_civic_changed`), up to
/// the cap it would have. 0 when the curve does not bind.
pub(crate) fn commission_saving(g: &Game, p: PlayerId) -> i32 {
    if g.player_is_barbarian(p) {
        return 0;
    }
    let t = g.player_soldier_tally(p);
    if g.player_commission_civic(p).is_some() {
        return g.player_soldier_tally_with(p, &[]).cost - t.cost;
    }
    if t.over <= 0 {
        return 0;
    }
    let mut given = g.player_commission_candidates(p);
    given.truncate(g.player_commissions_on_adoption(p).max(0) as usize);
    t.cost - g.player_soldier_tally_with(p, &given).cost
}

/// What a commissioned main army's group does with its turn when nothing more pressing moved it
/// ([`commissioned_move`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommissionedMove {
    /// Its muster from the pool has picks left: it stays.
    Hold,
    /// It walks to this city's tile to muster there.
    WalkTo(PlotIdx),
}

/// Turns within which a commissioned main army walks to a city to muster (docs/MUSTER.md, 9).
const MUSTER_WALK_TURNS: i32 = 6;
/// Tiles within which an enemy unit keeps a commissioned main army from walking off to muster.
const MUSTER_ENEMY_RANGE: i32 = 3;

/// Commissioned army group `grp` of `v.p`, not committed by the campaign this turn
/// (`military::army` asks after the war's operations): it holds while its muster from the pool
/// has picks left; as the main army short of its target size, standing where it cannot muster,
/// with no enemy unit within [`MUSTER_ENEMY_RANGE`] tiles, it walks to the nearest of our cities
/// that can train its reinforcement within [`MUSTER_WALK_TURNS`] turns and that it has a way to
/// (`march_turns` ignores borders). `None`: neither.
pub(crate) fn commissioned_move(g: &Game, v: &crate::view::View, grp: GroupId) -> Option<CommissionedMove> {
    let p = v.p;
    let head = g.group_get_head_unit(grp)?;
    let a = g.units[head].army.filter(|&a| g.armies.contains(a) && g.armies[a].commissioned && g.armies[a].group == Some(grp))?;
    if v.campaign.op_of(grp).is_some() {
        return None;
    }
    if !pool_picks(g, a).is_empty() {
        return Some(CommissionedMove::Hold);
    }
    if main_army(g, p, war_team(g, p)?) != Some(a) || shortfall(g, p, a) <= 0 {
        return None;
    }
    let here = g.unit_plot(head);
    // (Asked once: [`coming`] searches a way for every group.)
    let siege = wants_siege(g, p, a);
    let can_muster_at = |c: CityId| !g.cities[c].outpost && !g.city_is_besieged(c) && !g.city_is_occupation(c) && unit_for(g, c, siege).is_some();
    if g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p && can_muster_at(c)) {
        // Hold in place so post-movement `reinforce` places the pool muster without a move ending it.
        return (g.player_commission_places(p) > g.army_muster_places(a)).then_some(CommissionedMove::Hold);
    }
    let (x, y) = g.map.xy(here);
    let near = g.player_ids().filter(|&q| g.players[q].alive && v.enemies.contains(&g.players[q].team)).any(|q| {
        g.players[q].units.iter().any(|&e| {
            g.units.contains(e) && g.plot_distance(g.units[e].x, g.units[e].y, x, y) <= MUSTER_ENEMY_RANGE && g.unit_plot_opt(e).is_some_and(|q| g.plot_is_visible(q, v.team)) && crate::view::attack_power(g, e) > 0
        })
    });
    if near {
        return None;
    }
    let area = g.map.plots[here].area;
    let mut cities: Vec<(i32, CityId)> = g.players[p]
        .cities
        .iter()
        .copied()
        .filter(|&c| g.map.plots[g.city_plot(c)].area == area && can_muster_at(c))
        .map(|c| (g.plot_distance(x, y, g.cities[c].x, g.cities[c].y), c))
        .filter(|&(dist, _)| dist <= MUSTER_WALK_TURNS * 3)
        .collect();
    cities.sort();
    let unit = g.units[head].unit_type;
    let mut near: Vec<(i32, CityId)> = cities.into_iter().take(4).filter_map(|(_, c)| g.march_turns(p, unit, here, g.city_plot(c)).filter(|&t| t <= MUSTER_WALK_TURNS).map(|t| (t, c))).collect();
    near.sort();
    near.into_iter().map(|(_, c)| g.city_plot(c)).find(|&q| crate::naval::has_way(g, grp, q)).map(CommissionedMove::WalkTo)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At war, the main field army's target size is the war's; a city's attack unit is trained
    /// in its city as any (no destination), and the target size goes back to 0 at peace.
    #[test]
    fn at_war_the_main_army_has_the_war_s_target_size() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        g.player_init_city(p0, 4, 5, true, true);
        g.player_init_city(p1, 14, 5, true, true);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        let army: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p0, w, 7, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let a = g.army_form(p0, &army).unwrap();
        turn(&mut g, p0);
        assert_eq!(g.armies[a].target_size, 0, "no target at peace");
        g.team_declare_war(t0, t1, false, None);
        turn(&mut g, p0);
        assert_eq!(g.armies[a].target_size, crate::diplomacy::army_needed_for_war(&g, p0, t1));
        g.team_make_peace(t0, t1, false);
        turn(&mut g, p0);
        assert_eq!(g.armies[a].target_size, 0);
    }

    /// A raid war is no reason for a main army; of two wars, the army is for the one the campaign's
    /// stacks go against, else the nearer enemy, whatever the teams' numbers.
    #[test]
    fn the_army_is_for_the_war_of_conquest_at_hand() {
        let mut g = crate::testkit::one_landmass_game_of(4, 3);
        let (us, far, near) = (PlayerId(0), PlayerId(1), PlayerId(2));
        g.player_init_city(us, 4, 5, true, true);
        let their_city = g.player_init_city(far, 16, 5, true, true);
        g.player_init_city(near, 10, 5, true, true);
        let team = |p: PlayerId| g.players[p].team;
        let (t, tf, tn) = (team(us), team(far), team(near));
        for o in [tf, tn] {
            g.team_meet(t, o, false);
        }
        g.team_declare_war(t, tf, false, None);
        g.teams[t].raid_war[tf] = ffh_core::raid_war::RaidSide::Raider;
        g.teams[tf].raid_war[t] = ffh_core::raid_war::RaidSide::Raided;
        assert_eq!(war_team(&g, us), None, "a raid war");
        g.teams[t].raid_war[tf] = ffh_core::raid_war::RaidSide::None;
        g.teams[tf].raid_war[t] = ffh_core::raid_war::RaidSide::None;
        assert_eq!(war_team(&g, us), Some(tf));
        g.team_declare_war(t, tn, false, None);
        assert_eq!(war_team(&g, us), Some(tn), "the nearer enemy");
        let u = g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), 7, 3, Some(UnitAIType::UNITAI_ATTACK), None);
        let (grp, to) = (g.units[u].group.unwrap(), g.city_plot(their_city));
        g.group_ai_set_mission_ai(grp, Some(MissionAIType::MISSIONAI_ASSAULT), Some(to), None);
        assert_eq!(war_team(&g, us), Some(tf), "the campaign's enemy");
    }

    /// The larger army behind a stranger's closed borders is not the main army while a smaller one has a
    /// way to the enemy; with open borders it is. The closed borders are a reason to ask for open ones.
    #[test]
    fn the_main_army_has_a_way_to_the_enemy() {
        let (us, them, stranger) = (PlayerId(0), PlayerId(1), PlayerId(2));
        for open in [true, false] {
            let mut g = crate::testkit::one_landmass_game_of(41, 3);
            g.player_init_city(us, 4, 5, true, true);
            g.player_init_city(them, 16, 5, true, true);
            crate::testkit::foreign_strip(&mut g, us, stranger, 10, open);
            let mut army = |n: usize, x: i32| {
                let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(us, g.d.t::<UnitType>("UNIT_AXEMAN"), x, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
                g.army_form(us, &units).unwrap()
            };
            let (big, small) = (army(5, 7), army(2, 13));
            let (t, tt) = (g.players[us].team, g.players[them].team);
            g.team_meet(t, tt, false);
            g.team_declare_war(t, tt, false, None);
            assert_eq!(main_army(&g, us, tt), Some(if open { big } else { small }), "open borders: {open}");
            g.armies[big].target_size = 10;
            assert_eq!(main_army(&g, us, tt), Some(if open { big } else { small }), "nor does the one so far stay it");
            assert!(crate::campaign::passage_wanted(&g, us, stranger), "a reason to ask for open borders, and to keep them");
        }
    }

    /// The AI's unit for the main army: siege while it is short of a third, then attackers; only
    /// army units.
    #[test]
    fn reinforcement_takes_siege_then_attackers() {
        let mut g = crate::testkit::one_landmass_game(4);
        let p0 = PlayerId(0);
        let c = g.player_init_city(p0, 5, 5, true, true);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        let units: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p0, w, 8, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let a = g.army_form(p0, &units).unwrap();
        let (u, role) = reinforcement_unit(&g, c, a).expect("a unit");
        assert!(g.unit_type_is_army_unit(u));
        // No siege the city can train at the start: an attacker.
        if !g.unit_type_is_siege(u) {
            assert_eq!(role, UnitAIType::UNITAI_ATTACK);
        }
    }

    /// Seven cities of player 0 west of player 1's one (the first four ruled directly, the other
    /// three governed: set by hand, as no government mixes the two), a defender in each, and a
    /// main army of two warriors between them; the cities' queues empty, and whatever they would
    /// train for the army one turn from done (so every city is near enough to the front).
    fn army_game() -> (Game, Vec<CityId>, ArmyId) {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let cities: Vec<CityId> = [(3, 4), (3, 7), (6, 4), (6, 7), (9, 4), (9, 7), (12, 4)].iter().map(|&(x, y)| g.player_init_city(p0, x, y, true, true)).collect();
        g.player_init_city(p1, 16, 6, true, true);
        crate::testkit::remove_guards(&mut g);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        for &c in &cities[4..] {
            g.cities[c].direct_rule = false;
            g.cities[c].production_automated = true;
        }
        for &c in &cities {
            g.player_init_unit(p0, w, g.cities[c].x, g.cities[c].y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            g.city_clear_order_queue(c);
        }
        let army: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p0, w, 13, 6, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let a = g.army_form(p0, &army).unwrap();
        for &c in &cities {
            let (u, _) = reinforcement_unit(&g, c, a).expect("a unit to train");
            g.cities[c].unit_production[u] = g.city_production_needed_unit(c, u) - 1;
        }
        assert_eq!(cities.iter().map(|&c| g.city_is_governed(c)).collect::<Vec<_>>(), [false, false, false, false, true, true, true]);
        (g, cities, a)
    }

    /// The empire orders of city `c` that train a field unit for the army.
    fn army_orders(g: &Game, c: CityId) -> usize {
        g.cities[c].order_queue.iter().filter(|o| is_army_order(g, o)).count()
    }

    /// At war, while the main army is short, the AI places one empire unit order in each governed
    /// city that can spare its production (not the threatened one), none in the directly ruled
    /// cities; the orders count against the shortfall, and a city with one gets no second.
    #[test]
    fn a_short_main_army_orders_units_in_governed_cities() {
        let (mut g, c, a) = army_game();
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        // An enemy stack next to the last governed city: it keeps its production.
        for _ in 0..3 {
            g.player_init_unit(p1, w, 13, 3, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        // At peace: no orders.
        turn(&mut g, p0);
        assert!(c.iter().all(|&x| g.cities[x].order_queue.iter().all(|o| !o.empire)), "no orders at peace");
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_declare_war(t0, t1, false, None);
        assert!(!can_spare(&g, c[6]), "threatened");
        turn(&mut g, p0);
        let need = crate::diplomacy::army_needed_for_war(&g, p0, t1);
        assert_eq!(g.armies[a].target_size, need);
        assert!(need - 2 >= 3, "short of more than the two cities can give: {need}");
        for &x in &c[4..6] {
            assert_eq!(army_orders(&g, x), 1, "one order in {x:?}");
            let o = &g.cities[x].order_queue[0];
            assert!(o.empire && o.order_type == OrderType::ORDER_TRAIN, "at the head of the queue");
        }
        assert!(c[..4].iter().chain([&c[6]]).all(|&x| g.cities[x].order_queue.iter().all(|o| !o.empire)), "none in the directly ruled cities or the threatened one");
        assert_eq!(shortfall(&g, p0, a), need - 2 - 2, "the army's two units and the two orders counted");
        // Still short, but every city that can spare its production has its order.
        turn(&mut g, p0);
        for &x in &c[4..6] {
            assert_eq!(army_orders(&g, x), 1, "no second order in {x:?}");
        }
        // An attacker of ours outside the army counts toward it.
        g.player_init_unit(p0, w, 6, 4, Some(UnitAIType::UNITAI_ATTACK), None);
        assert_eq!(shortfall(&g, p0, a), need - 2 - 2 - 1);
    }

    /// What cannot come to the main army is not counted as coming: units and orders beyond a stranger's
    /// closed borders. The cities there get no orders for it either.
    #[test]
    fn what_has_no_way_to_the_main_army_is_not_coming() {
        for open in [true, false] {
            let mut g = crate::testkit::one_landmass_game_of(4, 3);
            let (p0, p1) = (PlayerId(0), PlayerId(1));
            let c = g.player_init_city(p0, 5, 5, true, true);
            g.player_init_city(p1, 17, 8, true, true);
            let (t0, t1) = (g.players[p0].team, g.players[p1].team);
            g.team_meet(t0, t1, false);
            g.team_declare_war(t0, t1, false, None);
            let w = g.d.t::<UnitType>("UNIT_WARRIOR");
            g.player_init_unit(p0, w, 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            let army: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p0, w, 13, 3, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
            let a = g.army_form(p0, &army).unwrap();
            let u = g.player_init_unit(p0, w, 8, 5, Some(UnitAIType::UNITAI_ATTACK), None);
            crate::testkit::foreign_strip(&mut g, p0, PlayerId(2), 10, open);
            g.armies[a].target_size = 8;
            g.city_clear_order_queue(c);
            g.city_push_order(c, OrderType::ORDER_TRAIN, w.i(), UnitAIType::UNITAI_ATTACK.i(), false, false, false, false);
            assert!(!g.city_is_governed(c));
            let (units, orders) = coming(&g, p0, a);
            assert_eq!(units, if open { vec![u] } else { Vec::new() }, "open borders: {open}");
            assert_eq!(orders.len(), usize::from(open), "the city's own field order, open borders: {open}");
            assert_eq!(shortfall(&g, p0, a), if open { 4 } else { 6 });

            g.city_clear_order_queue(c);
            g.cities[c].direct_rule = false;
            g.cities[c].production_automated = true;
            let (unit, _) = reinforcement_unit(&g, c, a).expect("a unit to train");
            g.cities[c].unit_production[unit] = g.city_production_needed_unit(c, unit) - 1;
            assert_eq!(order_cities(&g, p0, a, 4).len(), usize::from(open), "an order in the city, open borders: {open}");
        }
    }

    /// At war, a field unit trained in a home city far from the main army (no operation this
    /// turn: the enemy city is unseen) walks to the army; the city's defender stays.
    #[test]
    fn an_idle_attacker_at_home_walks_to_the_main_army() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let home = g.player_init_city(p0, 3, 5, true, true);
        g.player_init_city(p0, 10, 7, true, true);
        let theirs = g.player_init_city(p1, 17, 8, true, true);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        g.plot_set_revealed(g.city_plot(theirs), t0, false, false, None, false);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        for (x, y) in [(3, 5), (10, 7)] {
            g.player_init_unit(p0, w, x, y, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        }
        let army: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p0, w, 11, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let a = g.army_form(p0, &army).unwrap();
        let recruit = g.player_init_unit(p0, w, 3, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        g.player_army_sync(p0);
        assert_eq!(main_army(&g, p0, t1), Some(a));
        assert_eq!(join_main_army(&g, p0, g.units[recruit].group.unwrap()), g.army_plot(a));
        assert_eq!(join_main_army(&g, p0, g.units[army[0]].group.unwrap()), None, "the army itself");
        // An explorer and a lone adept are one-unit armies (2026-11-29): not sent to it.
        let scout = g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_SCOUT"), 3, 5, Some(UnitAIType::UNITAI_EXPLORE), None);
        let adept = g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_ADEPT"), 6, 5, Some(UnitAIType::UNITAI_MAGE), None);
        g.player_army_sync(p0);
        assert!(g.units[adept].army.is_some(), "the lone adept is a one-unit army");
        assert_eq!(join_main_army(&g, p0, g.units[scout].group.unwrap()), None);
        assert_eq!(join_main_army(&g, p0, g.units[adept].group.unwrap()), None);
        // A caster in the main army is in it, but no fighter: the army's size stays 2.
        let mage = g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_ADEPT"), 11, 5, Some(UnitAIType::UNITAI_WARWIZARD), None);
        g.army_join(p0, &[mage], a).unwrap();
        assert_eq!(g.army_units(a).len(), 3);
        assert_eq!(army_fighters(&g, a).len(), 2);
        assert_eq!(main_army(&g, p0, t1), Some(a));
        let defender = g.map.plots[g.city_plot(home)].units.iter().copied().find(|&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)).unwrap();
        let ai = crate::Ai::new();
        let mut v = crate::view::View::new(&g, p0);
        v.analyze(&g);
        crate::units::play(&ai, &mut g, &mut v);
        assert!(g.units[recruit].x > 3, "on its way to the army: {:?}", (g.units[recruit].x, g.units[recruit].y));
        assert_eq!(g.unit_plot(defender), g.city_plot(home), "the defender stays");
    }

    /// Player 0's city at (5, 5) with a defender, at war with player 1 (a city far east), and its
    /// main army of two warriors standing in the city; the city governed when `governed`, else
    /// run by hand with an order of its own (a Worker).
    fn muster_game(governed: bool) -> (Game, CityId, ArmyId) {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let c = g.player_init_city(p0, 5, 5, true, true);
        g.player_init_city(p1, 16, 6, true, true);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        if governed {
            g.cities[c].direct_rule = false;
            g.cities[c].production_automated = true;
        }
        g.player_init_unit(p0, w, 5, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        g.city_clear_order_queue(c);
        if !governed {
            let worker = g.d.t::<UnitType>("UNIT_WORKER");
            g.city_push_order(c, OrderType::ORDER_TRAIN, worker.i(), UnitAIType::UNITAI_WORKER.i(), false, false, false, false);
            assert_eq!(g.cities[c].order_queue.len(), 1);
        }
        let army: Vec<UnitId> = (0..2).map(|_| g.player_init_unit(p0, w, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let a = g.army_form(p0, &army).unwrap();
        g.player_army_sync(p0);
        assert_eq!(g.city_is_governed(c), governed);
        assert_eq!(g.army_plot(a), Some(g.city_plot(c)));
        (g, c, a)
    }

    /// The muster picks of army `a` in city `c`'s queue.
    fn picks(g: &Game, c: CityId, a: ArmyId) -> usize {
        g.cities[c].order_queue.iter().filter(|o| o.muster == Some(a)).count()
    }

    /// The main army in its own city, short of its target size, musters there: the pick leads the
    /// queue, names the army and carries the role; a second turn adds no second pick; the army's
    /// group is not put to sleep (it moves as before). In a governed city and in one run by hand
    /// (whose own order stays behind the pick).
    #[test]
    fn a_short_main_army_in_its_city_musters_there() {
        for governed in [false, true] {
            let (mut g, c, a) = muster_game(governed);
            let p0 = PlayerId(0);
            let (unit, role) = reinforcement_unit(&g, c, a).expect("a unit");
            let grp = g.armies[a].group.unwrap();
            let activity = g.groups[grp].activity_type;
            turn(&mut g, p0);
            assert!(g.armies[a].target_size > 2, "short of its target");
            let o = &g.cities[c].order_queue[0];
            assert_eq!((o.muster, o.empire, o.order_type, o.data1, o.data2), (Some(a), true, OrderType::ORDER_TRAIN, unit.i(), role.i()), "governed {governed}");
            assert_eq!(g.army_muster_city(a), Some(c));
            assert_eq!(picks(&g, c, a), 1);
            assert_eq!(g.groups[grp].activity_type, activity, "the army moves as before");
            if !governed {
                let own = &g.cities[c].order_queue[1];
                assert!(!own.empire && own.muster.is_none(), "the city's own order behind the pick");
            }
            turn(&mut g, p0);
            assert_eq!(picks(&g, c, a), 1, "one pick at a time");
            assert_eq!(g.cities[c].order_queue.iter().filter(|o| o.empire).count(), 1, "no empire order besides");
        }
    }

    /// The main army in the field: empire orders in the governed cities as before, no muster.
    #[test]
    fn a_main_army_in_the_field_does_not_muster() {
        let (mut g, c, a) = army_game();
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_declare_war(t0, t1, false, None);
        turn(&mut g, p0);
        assert_eq!(g.army_muster_city(a), None);
        assert!(c.iter().all(|&x| g.cities[x].order_queue.iter().all(|o| o.muster.is_none())), "no muster pick");
        assert!(c[4..].iter().any(|&x| army_orders(&g, x) == 1), "empire orders as before");
    }

    /// A pick the city trains (its production played forward by the rules) joins the main army.
    #[test]
    fn a_mustered_unit_joins_the_main_army() {
        let (mut g, c, a) = muster_game(false);
        let p0 = PlayerId(0);
        turn(&mut g, p0);
        let unit = UnitType::from_usize(g.cities[c].order_queue[0].data1 as usize);
        assert_eq!(g.cities[c].order_queue[0].muster, Some(a));
        g.cities[c].unit_production[unit] = g.city_production_needed_unit(c, unit) - 1;
        let before = g.army_units(a).len();
        let units: Vec<UnitId> = g.players[p0].units.clone();
        g.city_do_production(c, false);
        let new: Vec<UnitId> = g.players[p0].units.iter().copied().filter(|u| !units.contains(u)).collect();
        assert_eq!(new.len(), 1, "one unit trained");
        assert_eq!(g.units[new[0]].unit_type, unit);
        assert_eq!(g.units[new[0]].army, Some(a), "in the army");
        assert_eq!(g.army_units(a).len(), before + 1);
        assert_eq!(picks(&g, c, a), 0);
        assert!(g.cities[c].order_queue.first().is_some_and(|o| !o.empire), "the city's own order next");
    }

    /// Five Axemen in five groups in our city, one of them hurt, end the turn in its garrison, in one
    /// squad with no army left; the next turn each group is an army again, its orders kept. The main
    /// army of the war, in the same city, stays itself throughout.
    #[test]
    fn stacks_in_a_city_share_its_garrison_overnight() {
        let (mut g, c, main) = muster_game(true);
        let p0 = PlayerId(0);
        prepare(&mut g, p0);
        assert!(g.armies[main].target_size > 0);
        let axe = g.d.t::<UnitType>("UNIT_AXEMAN");
        let units: Vec<UnitId> = (0..5).map(|_| g.player_init_unit(p0, axe, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        for &u in &units {
            g.army_form(p0, &[u]).unwrap();
        }
        let groups: Vec<Option<GroupId>> = units.iter().map(|&u| g.units[u].group).collect();
        g.group_set_activity_type(groups[4].unwrap(), ActivityType::ACTIVITY_HEAL);
        to_garrisons(&mut g, p0);
        crate::squads::turn(&mut g, p0);
        assert!(units.iter().all(|&u| g.units[u].army.is_none() && g.unit_garrison_city(u) == Some(c)));
        assert_eq!(units.iter().map(|&u| g.units[u].group).collect::<Vec<_>>(), groups, "the groups stay as they are");
        assert_eq!(g.groups[groups[4].unwrap()].activity_type, ActivityType::ACTIVITY_HEAL, "and their orders");
        let alone = g.squad_layouts_at(p0, g.city_plot(c)).iter().filter(|l| l.units().len() == 1 && units.contains(&l.units()[0].0)).count();
        assert_eq!(alone, 0, "none stands alone");
        assert_eq!(g.army_units(main).len(), 2, "the main army stays an army");
        from_garrisons(&mut g, p0);
        let armies: std::collections::BTreeSet<ArmyId> = units.iter().map(|&u| g.units[u].army.expect("an army again")).collect();
        assert_eq!(armies.len(), 5);
        assert_eq!(units.iter().map(|&u| g.units[u].group).collect::<Vec<_>>(), groups);
    }

    /// An army the war's operations march places no muster in the city it is leaving: the cities get
    /// its orders instead.
    #[test]
    fn a_marching_army_does_not_muster() {
        let (mut g, _, a) = muster_game(true);
        let p0 = PlayerId(0);
        adopt_military_state(&mut g, p0);
        prepare(&mut g, p0);
        let grp = g.armies[a].group.unwrap();
        reinforce(&mut g, p0, &[grp]);
        assert_eq!(g.army_muster_city(a), None);
        assert!(g.armies[a].muster_picks.is_empty());
        reinforce(&mut g, p0, &[]);
        assert!(!g.armies[a].muster_picks.is_empty(), "gathering, it musters");
        // No more than the poor pool pays within the horizon; the first pick in any case.
        assert!(g.armies[a].muster_picks.len() == 1 || g.muster_pool_turns(p0, g.army_muster_need(a)) <= ORDER_HORIZON);
    }

    /// Military State (the civic with `commissions`).
    fn military_state(g: &Game) -> CivicType {
        g.d.civics.keys().find(|&c| g.d.civics[c].commissions).expect("a civic with commissions")
    }

    /// Player `p` learns the military civic's tech.
    fn learn_military_state(g: &mut Game, p: PlayerId) {
        if let Some(tech) = g.d.civics[military_state(g)].tech_prereq {
            let t = g.players[p].team;
            g.team_set_has_tech(t, tech, true, Some(p), false, false);
        }
    }

    /// Player `p` adopts the military civic (its tech known).
    fn adopt_military_state(g: &mut Game, p: PlayerId) {
        learn_military_state(g, p);
        let ms = military_state(g);
        g.player_set_civics(p, g.d.civics[ms].civic_option_type.expect("an option"), Some(ms));
        assert_eq!(g.player_commission_civic(p), Some(ms));
    }

    /// An army of `n` warriors of `p` at (`x`, `y`) with AI role `role`.
    fn warriors(g: &mut Game, p: PlayerId, n: usize, x: i32, y: i32, role: UnitAIType) -> ArmyId {
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(p, w, x, y, Some(role), None)).collect();
        g.army_form(p, &units).unwrap()
    }

    /// Past the allowance, with the tech, the military civic outvalues every other civic of its
    /// option: the commissions would lift the curve's cost. Under the allowance it gets nothing
    /// for them.
    #[test]
    fn past_the_allowance_the_military_civic_wins_its_option() {
        let mut g = crate::testkit::one_landmass_game(4);
        let p0 = PlayerId(0);
        g.player_init_city(p0, 4, 5, true, true);
        learn_military_state(&mut g, p0);
        let ms = military_state(&g);
        assert!(g.player_can_do_civics(p0, Some(ms)));
        let option = g.d.civics[ms].civic_option_type.unwrap();
        let best_other = |g: &Game| g.d.civics.keys().filter(|&c| c != ms && g.d.civics[c].civic_option_type == Some(option) && g.player_can_do_civics(p0, Some(c))).map(|c| crate::empire::civic_value(g, p0, c)).max().unwrap_or(i32::MIN);
        // Ten soldiers: no curve.
        warriors(&mut g, p0, 10, 8, 4, UnitAIType::UNITAI_ATTACK);
        assert_eq!(g.player_soldier_tally(p0).over, 0);
        assert_eq!(commission_saving(&g, p0), 0);
        assert!(crate::empire::civic_value(&g, p0, ms) < 100_000, "valued by its other terms");
        // Forty: five past the allowance; two commissions (one city) would leave twenty out.
        for (x, y) in [(10, 4), (12, 4), (14, 4)] {
            warriors(&mut g, p0, 10, x, y, UnitAIType::UNITAI_ATTACK);
        }
        let t = g.player_soldier_tally(p0);
        assert_eq!((t.counted, t.over), (40, 5));
        assert_eq!(commission_saving(&g, p0), 15, "1 + 2 + 3 + 4 + 5 gold");
        assert!(crate::empire::civic_value(&g, p0, ms) > best_other(&g), "the civic wins its option");
        // Held: the commissions keep it ahead (no switching back once the curve is lifted).
        adopt_military_state(&mut g, p0);
        assert_eq!(g.player_commissions(p0), 2);
        assert_eq!(g.player_soldier_tally(p0).over, 0);
        assert_eq!(commission_saving(&g, p0), 15);
        assert!(crate::empire::civic_value(&g, p0, ms) > best_other(&g));
    }

    /// What commissions save counts as the rules count: a goblin for half a soldier. Ten of them,
    /// commissioned beside thirty soldiers, save nothing under an allowance of 35; and before the
    /// civic the saving is what its adoption then takes off the curve.
    #[test]
    fn commissioned_goblins_save_half_a_soldier_each() {
        let game = || {
            let mut g = crate::testkit::one_landmass_game_with(4, &["CIVILIZATION_CLAN_OF_EMBERS"]);
            g.player_init_city(PlayerId(0), 4, 5, true, true);
            g
        };
        let p0 = PlayerId(0);
        let goblins = |g: &mut Game, n: usize, x: i32| {
            let goblin = g.d.t::<UnitType>("UNIT_GOBLIN_BRAWLER");
            let units: Vec<UnitId> = (0..n).map(|_| g.player_init_unit(p0, goblin, x, 4, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
            assert_eq!(g.unit_soldier_percent(units[0]), 50);
            g.army_form(p0, &units).unwrap()
        };
        let mut g = game();
        adopt_military_state(&mut g, p0);
        let a = goblins(&mut g, 10, 8);
        g.army_commission(p0, a).unwrap();
        let (x, y) = (12, 4);
        let soldiers: Vec<UnitId> = (0..30).map(|_| g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_WARRIOR"), x, y, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        g.army_form(p0, &soldiers).unwrap();
        let t = g.player_soldier_tally(p0);
        assert_eq!((t.counted, t.commissioned_free, t.allowance), (30, 10, 35));
        assert_eq!(commission_saving(&g, p0), 0);

        let mut g = game();
        learn_military_state(&mut g, p0);
        goblins(&mut g, 14, 8);
        warriors(&mut g, p0, 16, 12, 4, UnitAIType::UNITAI_ATTACK);
        for x in [13, 14, 15] {
            warriors(&mut g, p0, 10, x, 6, UnitAIType::UNITAI_ATTACK);
        }
        let before = g.player_soldier_tally(p0);
        assert!(before.over > 0);
        let saving = commission_saving(&g, p0);
        adopt_military_state(&mut g, p0);
        assert!(g.player_commissions(p0) > 0 && saving > 0);
        assert_eq!(saving, before.cost - g.player_soldier_tally(p0).cost);
    }

    /// Under the civic the main army is commissioned first: with the cap full (the rules gave the
    /// two largest armies one on adoption), the smallest gives its one up; a lone unit gets none;
    /// the cap holds.
    #[test]
    fn under_the_civic_the_main_army_is_commissioned_first() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        g.player_init_city(p0, 4, 5, true, true);
        g.player_init_city(p1, 16, 6, true, true);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        let main = warriors(&mut g, p0, 4, 8, 5, UnitAIType::UNITAI_ATTACK);
        turn(&mut g, p0);
        assert!(g.armies[main].target_size > 0, "the main army");
        let b = warriors(&mut g, p0, 5, 10, 4, UnitAIType::UNITAI_ATTACK);
        let c = warriors(&mut g, p0, 5, 10, 7, UnitAIType::UNITAI_ATTACK);
        let lone = warriors(&mut g, p0, 1, 6, 7, UnitAIType::UNITAI_ATTACK);
        adopt_military_state(&mut g, p0);
        assert_eq!(g.player_commission_cap(p0), 2);
        assert!(g.armies[b].commissioned && g.armies[c].commissioned && !g.armies[main].commissioned, "the rules' choice: the largest");
        assert_eq!(main_army(&g, p0, t1), Some(main), "still the main army (two thirds of the largest)");
        turn(&mut g, p0);
        assert!(g.armies[main].commissioned, "the main army first");
        assert!(!g.armies[b].commissioned && g.armies[c].commissioned, "the smallest (then the lower id) gave its one up");
        assert!(!g.armies[lone].commissioned);
        assert_eq!(g.player_commissions(p0), 2);
        // A turn more changes nothing.
        turn(&mut g, p0);
        assert!(g.armies[main].commissioned && g.armies[c].commissioned && !g.armies[b].commissioned);
        // A commission freed (a third city raises the cap) goes to the largest other army, never
        // to the lone unit.
        g.player_init_city(p0, 4, 8, true, true);
        g.player_init_city(p0, 7, 3, true, true);
        assert_eq!(g.player_commission_cap(p0), 3);
        turn(&mut g, p0);
        assert!(g.armies[b].commissioned && !g.armies[lone].commissioned);
        assert_eq!(g.player_commissions(p0), 3);
    }

    /// A lone unit is never commissioned, even with commissions to spare.
    #[test]
    fn a_lone_unit_is_never_commissioned() {
        let mut g = crate::testkit::one_landmass_game(4);
        let p0 = PlayerId(0);
        g.player_init_city(p0, 4, 5, true, true);
        let lone = warriors(&mut g, p0, 1, 8, 5, UnitAIType::UNITAI_ATTACK);
        let pair = warriors(&mut g, p0, 2, 10, 5, UnitAIType::UNITAI_ATTACK);
        adopt_military_state(&mut g, p0);
        turn(&mut g, p0);
        assert!(g.armies[pair].commissioned && !g.armies[lone].commissioned);
        assert_eq!(g.player_commissions(p0), 1);
    }

    /// A commissioned main army in its own city, short of its target size, musters from the pool:
    /// every unit it lacks in one turn (within the commission's 20 places), not in the city's
    /// queue; the picks count as coming, so no empire order is placed, and a second turn adds
    /// nothing. In a governed city and in one run by hand.
    #[test]
    fn a_commissioned_main_army_in_its_city_musters_from_the_pool() {
        for governed in [false, true] {
            let (mut g, c, a) = muster_game(governed);
            let p0 = PlayerId(0);
            adopt_military_state(&mut g, p0);
            assert!(g.armies[a].commissioned, "adopting commissioned it");
            // (A pool that pays for them all within the horizon.)
            g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 100);
            let queue = g.cities[c].order_queue.len();
            turn(&mut g, p0);
            let need = g.armies[a].target_size - 2;
            assert!((1..=18).contains(&need), "short, within the commission: {need}");
            assert_eq!(g.army_muster_city(a), Some(c));
            let picks = g.armies[a].muster_picks.clone();
            assert!(picks.iter().all(|&(t, _)| !g.d.units[t].large), "no large unit to count");
            assert_eq!(picks.len() as i32, need, "every unit it lacks, governed {governed}");
            assert!(g.army_muster_places(a) <= g.player_commission_places(p0));
            assert_eq!(shortfall(&g, p0, a), 0, "the picks count as coming");
            assert_eq!(g.cities[c].order_queue.len(), queue, "nothing in the city's queue");
            assert!(g.cities[c].order_queue.iter().all(|o| !o.empire && o.muster.is_none()));
            turn(&mut g, p0);
            assert_eq!(g.armies[a].muster_picks.len(), picks.len(), "nothing added");
            assert!(g.cities[c].order_queue.iter().all(|o| !o.empire && o.muster.is_none()), "no empire order");
            // Not committed by the campaign (the enemy city unseen): it holds while the picks last.
            let theirs = g.players[PlayerId(1)].cities[0];
            g.plot_set_revealed(g.city_plot(theirs), g.players[p0].team, false, false, None, false);
            let mut v = crate::view::View::new(&g, p0);
            v.analyze(&g);
            crate::campaign::plan(&g, &mut v);
            let grp = g.armies[a].group.unwrap();
            assert!(v.campaign.op_of(grp).is_none());
            assert_eq!(commissioned_move(&g, &v, grp), Some(CommissionedMove::Hold));
        }
    }

    /// A commissioned main army short of its size, idle in the field (the enemy city unseen: no
    /// operation) with no enemy near, walks to our city that can train its reinforcement; with an
    /// enemy unit beside it, it does not.
    #[test]
    fn a_commissioned_main_army_idle_in_the_field_walks_to_a_city_to_muster() {
        let mut g = crate::testkit::one_landmass_game(4);
        let (p0, p1) = (PlayerId(0), PlayerId(1));
        let home = g.player_init_city(p0, 3, 5, true, true);
        let theirs = g.player_init_city(p1, 17, 8, true, true);
        let (t0, t1) = (g.players[p0].team, g.players[p1].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        g.plot_set_revealed(g.city_plot(theirs), t0, false, false, None, false);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        g.player_init_unit(p0, w, 3, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let a = warriors(&mut g, p0, 2, 8, 5, UnitAIType::UNITAI_ATTACK);
        adopt_military_state(&mut g, p0);
        turn(&mut g, p0);
        assert!(g.armies[a].commissioned && shortfall(&g, p0, a) > 0);
        let view = |g: &Game| {
            let mut v = crate::view::View::new(g, p0);
            v.analyze(g);
            crate::campaign::plan(g, &mut v);
            v
        };
        let grp = g.armies[a].group.unwrap();
        let v = view(&g);
        assert!(v.campaign.op_of(grp).is_none());
        assert_eq!(commissioned_move(&g, &v, grp), Some(CommissionedMove::WalkTo(g.city_plot(home))));
        g.player_init_unit(p1, w, 9, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let v = view(&g);
        assert_eq!(commissioned_move(&g, &v, grp), None, "an enemy beside it");
    }

    /// It walks to no city behind a stranger's closed borders: it has its other work.
    #[test]
    fn a_commissioned_main_army_walks_to_no_city_without_a_way() {
        for open in [true, false] {
            let mut g = crate::testkit::one_landmass_game_of(4, 3);
            let (p0, p1) = (PlayerId(0), PlayerId(1));
            let home = g.player_init_city(p0, 3, 5, true, true);
            let theirs = g.player_init_city(p1, 17, 8, true, true);
            let (t0, t1) = (g.players[p0].team, g.players[p1].team);
            g.team_meet(t0, t1, false);
            g.team_declare_war(t0, t1, false, None);
            g.plot_set_revealed(g.city_plot(theirs), t0, false, false, None, false);
            g.player_init_unit(p0, g.d.t::<UnitType>("UNIT_WARRIOR"), 3, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
            let a = warriors(&mut g, p0, 2, 8, 5, UnitAIType::UNITAI_ATTACK);
            adopt_military_state(&mut g, p0);
            turn(&mut g, p0);
            crate::testkit::foreign_strip(&mut g, p0, PlayerId(2), 6, open);
            let grp = g.armies[a].group.unwrap();
            let mut v = crate::view::View::new(&g, p0);
            v.analyze(&g);
            let to = commissioned_move(&g, &v, grp);
            assert_eq!(to, open.then(|| CommissionedMove::WalkTo(g.city_plot(home))), "open borders: {open}");
        }
    }

    /// The commission's places bound a pool muster: an army 2 places short of the cap musters 2.
    #[test]
    fn a_pool_muster_stops_at_the_commission_s_places() {
        let (mut g, c, a) = muster_game(true);
        let p0 = PlayerId(0);
        adopt_military_state(&mut g, p0);
        assert!(g.armies[a].commissioned);
        g.city_change_base_yield_rate(c, YieldType::YIELD_PRODUCTION, 100);
        let w = g.d.t::<UnitType>("UNIT_WARRIOR");
        let add = (g.player_commission_places(p0) - g.army_muster_places(a) - 2).max(0);
        let more: Vec<UnitId> = (0..add).map(|_| g.player_init_unit(p0, w, 5, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        g.army_join(p0, &more, a).unwrap();
        assert_eq!(muster(&mut g, p0, a, 12), 2);
        assert_eq!(g.army_muster_city(a), Some(c));
        assert_eq!(g.army_muster_places(a), g.player_commission_places(p0), "fills up to the commission's places");
    }

    /// A city run by hand that loses its defender (its guards gone too: with them it has
    /// defenders, docs/SIEGES.md) drops the muster pick for one: the muster ends.
    #[test]
    fn a_hand_run_city_in_danger_drops_its_pick() {
        let (mut g, c, a) = muster_game(false);
        let p0 = PlayerId(0);
        turn(&mut g, p0);
        assert_eq!(picks(&g, c, a), 1);
        crate::testkit::remove_guards(&mut g);
        let defender = g.map.plots[g.city_plot(c)].units.iter().copied().find(|&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)).unwrap();
        g.units[defender].ai_type = Some(UnitAIType::UNITAI_ATTACK);
        crate::production::emergency(&crate::Ai::new(), &mut g, p0);
        assert_eq!(picks(&g, c, a), 0);
        assert_eq!(g.army_muster_city(a), None);
        assert!(!g.cities[c].order_queue.is_empty(), "it trains for itself");
    }

    /// Splitting `prepare` (before movement) from `reinforce` (after movement) stops an army that
    /// leaves its city on the same turn from placing and immediately withdrawing a muster pick,
    /// while a commissioned army in a muster-capable city still holds so `reinforce` can muster it.
    #[test]
    fn prepare_and_reinforce_do_not_place_muster_picks_for_a_leaving_army() {
        let (mut g, c, a) = muster_game(false);
        let p0 = PlayerId(0);
        prepare(&mut g, p0);
        assert!(g.armies[a].target_size > 2, "target set before movement");
        assert_eq!(picks(&g, c, a), 0, "no muster pick placed before movement");
        // Simulate units::play marching the army out of the city on this turn.
        let grp = g.armies[a].group.unwrap();
        let dest = g.map.plot_xy(6, 5).unwrap();
        g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, 6, 5, 0, false, false, None, None, None);
        assert_eq!(g.army_plot(a), Some(dest));
        reinforce(&mut g, p0, &[]);
        assert_eq!(picks(&g, c, a), 0, "leaving army places no muster pick");
        assert_eq!(g.army_muster_city(a), None);

        // Under Military State, a commissioned army standing in a city holds during movement even
        // before `reinforce` places its pool picks.
        let (mut g, c, a) = muster_game(true);
        adopt_military_state(&mut g, p0);
        let theirs = g.players[PlayerId(1)].cities[0];
        g.plot_set_revealed(g.city_plot(theirs), g.players[p0].team, false, false, None, false);
        prepare(&mut g, p0);
        assert!(g.armies[a].muster_picks.is_empty(), "pool picks not placed yet");
        let mut v = crate::view::View::new(&g, p0);
        v.analyze(&g);
        crate::campaign::plan(&g, &mut v);
        let grp = g.armies[a].group.unwrap();
        assert_eq!(commissioned_move(&g, &v, grp), Some(CommissionedMove::Hold));
        reinforce(&mut g, p0, &[]);
        assert_eq!(g.army_muster_city(a), Some(c));
        assert!(!g.armies[a].muster_picks.is_empty(), "pool muster placed after movement");
    }

    /// A ritual ordered this turn, with no production in it yet, is not put behind the army's unit: no
    /// muster pick, no empire order.
    #[test]
    fn a_ritual_ordered_this_turn_stays_first() {
        let order = |g: &mut Game, c: CityId| {
            let ritual = g.d.t::<ProjectType>("PROJECT_RITUAL_SANCTUARY");
            g.city_clear_order_queue(c);
            g.city_push_order(c, OrderType::ORDER_CREATE, ritual.i(), -1, false, false, false, true);
            assert!(g.city_head_ritual(c).is_some() && g.city_ritual_in_progress(c).is_none());
        };
        for governed in [false, true] {
            let (mut g, c, a) = muster_game(governed);
            order(&mut g, c);
            turn(&mut g, PlayerId(0));
            assert!(g.armies[a].target_size > 2, "short of its target");
            assert_eq!(g.cities[c].order_queue.len(), 1, "governed {governed}");
            assert!(g.city_head_ritual(c).is_some());
        }
        let (mut g, cities, a) = army_game();
        let picked = |g: &Game| order_cities(g, PlayerId(0), a, 9).iter().map(|&(c, ..)| c).collect::<Vec<_>>();
        let c = picked(&g)[0];
        assert!(cities.contains(&c));
        order(&mut g, c);
        assert!(!picked(&g).contains(&c));
    }
}
