//! The AI's use of card batch B9, map and movement rules (docs/CARDS.md;
//! `ffh_core::ffh::cards::map_rules`). Ad hoc, as CLAUDE.md asks of a rules change.
//!
//! - **What the movement cards change** (Mountaineering, Ferries, Forest Paths, Causeway, Canal
//!   Locks, the Wall of the Kings, the Harbor Chain) is in the rules' movement and the path
//!   finder, which the AI's moves and reach flood read: nothing to do here.
//! - **Buildings** ([`building_value`]): the Wall of the Kings by our cities near a rival (more at
//!   war), the Hall of Judgment (more in a war of conquest), the Harbor Chain in a coastal city near a rival, the Prize
//!   Courts by the warships we have, the Wheeled City in a city near a rival (more in a war of
//!   conquest).
//! - **Improvements** ([`build_value`]): a Canal on an isthmus between two waters, a Causeway
//!   between two landmasses that none joins yet (each on a plot without an improvement or a resource,
//!   none near another), a Wayside Shrine on an unworked road plot.
//! - **Units** ([`production`]): two Powder Charges while at full war (no raid war) with a guarded neighbour, a Work
//!   Boat for a Causeway between two landmasses at any city of ours ([`causeway_boat`]), a Masker for
//!   an evil holder that prepares a war.
//! - **Each turn** ([`turn`]): a Powder Charge next to a guarded enemy city our stack besieges
//!   kills its guards; a worker builds Siege Lines under a stack that besieges a city; a Masker
//!   in a stack next to the units of the civ we prepare war on raises false colours and the stack
//!   strikes; a city with the Wheeled City that is about to fall packs up, and its caravan walks to
//!   the best safe site within range and refounds it.

use ffh_core::defs::*;
use ffh_core::ffh::cards::map_rules::UNPACK_RANGE;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::production::Choice;
use crate::reach::Flood;
use crate::units::{alive, move_to, push};
use crate::view::View;

fn ty<T: InfoId>(g: &Game, name: &str) -> Option<T> {
    g.d.ty::<T>(name)
}

/// Our land combat units on `plot`.
fn fighters_on(g: &Game, p: PlayerId, plot: PlotIdx) -> Vec<UnitId> {
    g.map.plots[plot]
        .units
        .iter()
        .copied()
        .filter(|&u| g.units[u].owner == p && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND && g.unit_can_attack(u))
        .collect()
}

/// Whether a rival civilization's city is within `range` plots of `plot`.
fn rival_near(g: &Game, p: PlayerId, plot: PlotIdx, range: i32) -> bool {
    let team = g.players[p].team;
    let (x, y) = g.map.xy(plot);
    g.cities.iter().any(|(_, c)| {
        let ct = g.players[c.owner].team;
        ct != team && !g.player_is_barbarian(c.owner) && g.plot_distance(x, y, c.x, c.y) <= range
    })
}

/// Whether `p`'s team is at war with a civilization: a raid war too, or with `full` only a war of
/// conquest (a raid war attacks no city).
fn at_war_with_civ(g: &Game, p: PlayerId, full: bool) -> bool {
    let team = g.players[p].team;
    g.team_ids().into_iter().any(|t| {
        t != team && !g.team_is_barbarian(t) && g.team_is_alive(t) && if full { g.team_at_full_war(team, t) } else { g.teams[team].at_war[t] }
    })
}

// -------------------------------------------------------------------------------------------
// Production.

/// What the batch's buildings are worth in city `c` (`production::generic_building_value`'s
/// scale: a hammer a turn is about 150).
pub fn building_value(g: &Game, c: CityId, b: BuildingType, threat: i32) -> i32 {
    let info = &g.d.buildings[b];
    let wheels = ty::<BuildingType>(g, "BUILDING_WHEELED_CITY") == Some(b);
    if !(info.border_stops_enemies || info.blocks_enemy_ships || info.conquest_keeps_all || info.naval_capture_percent > 0 || wheels) {
        return 0;
    }
    let p = g.cities[c].owner;
    let plot = g.city_plot(c);
    let preparing = crate::diplomacy::preparing_target(g, g.players[p].team).is_some();
    // The borders and the harbours stop a raid's units too; only a war of conquest takes cities.
    let war = preparing || at_war_with_civ(g, p, false);
    let conquest = preparing || at_war_with_civ(g, p, true);
    let n = g.players[p].cities.len() as i32;
    let mut v = 0;
    if info.border_stops_enemies {
        let border = g.players[p].cities.iter().filter(|&&o| rival_near(g, p, g.city_plot(o), 8)).count() as i32;
        v += 150 * border.min(6) + if war { 400 } else { 0 };
    }
    if info.blocks_enemy_ships && rival_near(g, p, plot, 10) {
        v += if threat > 0 || war { 250 } else { 80 };
    }
    if info.conquest_keeps_all {
        v += if conquest { 500 } else { 100 } + 20 * n.min(10);
    }
    if info.naval_capture_percent > 0 {
        let warships = g.players[p].units.iter().filter(|&&u| g.unit_is_ship(u) && g.unit_can_attack(u)).count() as i32;
        v += 40 * warships.min(12) * info.naval_capture_percent / 50;
    }
    if wheels && !g.city_is_capital(c) && g.cities[c].population >= 4 && rival_near(g, p, plot, 6) {
        v += if conquest { 300 } else { 100 };
    }
    v
}

/// What a card unit this city should train now, if any.
pub fn production(g: &Game, c: CityId, threat: i32) -> Option<Choice> {
    let p = g.cities[c].owner;
    if threat > 0 || g.player_is_barbarian(p) {
        return None;
    }
    let top = crate::production::top_production_city(g, c, |_| true);
    let team = g.players[p].team;
    // Powder Charges while at full war with a civilization whose cities have guards (a raid war
    // attacks no city), up to the national limit with those in production.
    if let Some(charge) = ty::<UnitType>(g, "UNIT_POWDER_CHARGE").filter(|&u| top && g.city_can_train(c, u, false, false, false, false)) {
        let walled_enemy = || {
            g.cities.iter().any(|(oc, o)| g.team_at_full_war(team, g.players[o.owner].team) && !g.player_is_barbarian(o.owner) && !g.city_guard_units(oc).is_empty())
        };
        if !crate::production::national_full(g, c, charge) && walled_enemy() {
            return Some(Choice::Train(charge, UnitAIType::UNITAI_ATTACK_CITY));
        }
    }
    if let Some(boat) = causeway_boat(g, c) {
        return Some(boat);
    }
    // One Masker for a war we prepare, counting those in production in other cities.
    if let Some(masker) = ty::<UnitType>(g, "UNIT_MASKER").filter(|&u| top && g.city_can_train(c, u, false, false, false, false)) {
        let own = i32::from(g.city_first_unit_order(c, masker).is_some());
        let have = g.d.units[masker].unit_class_type.map_or(0, |k| g.player_get_unit_class_count_plus_making(p, k)) - own;
        if have < 1 && false_colours_target(g, team).is_some() {
            return Some(Choice::Train(masker, UnitAIType::UNITAI_UNKNOWN));
        }
    }
    None
}

/// A Work Boat for a Causeway between two landmasses, while we have none and no other city trains one:
/// for a site in any city's plots that a boat from `c` can sail to, in the top city by production of
/// those that could send it one.
fn causeway_boat(g: &Game, c: CityId) -> Option<Choice> {
    use crate::production::{best_unit, city_sea_areas, top_production_city, work_boat_waters, Role};
    let p = g.cities[c].owner;
    let build = g.d.builds.keys().find(|&b| g.d.builds[b].improvement.is_some_and(|i| g.d.improvements[i].land_bridge))?;
    let imp = g.d.builds[build].improvement?;
    if !g.team_is_has_tech(g.players[p].team, g.d.builds[build].tech_prereq) {
        return None;
    }
    let builds_it = |ut: UnitType| g.d.units[ut].builds[build];
    let in_training = |o: CityId| {
        g.cities[o].order_queue.iter().any(|r| r.order_type == OrderType::ORDER_TRAIN && builds_it(UnitType::from_usize(r.data1 as usize)))
    };
    if g.players[p].units.iter().any(|&u| builds_it(g.units[u].unit_type)) || g.players[p].cities.iter().any(|&o| o != c && in_training(o)) {
        return None;
    }
    let areas = city_sea_areas(g, c);
    if areas.is_empty() {
        return None;
    }
    let sites: Vec<PlotIdx> = g.players[p]
        .cities
        .iter()
        .flat_map(|&o| (0..NUM_CITY_PLOTS).filter_map(move |i| g.city_index_plot(o, i)))
        .filter(|&q| {
            g.map.plots[q].owner == Some(p)
                && g.map.plots[q].area.is_some_and(|a| areas.contains(&a))
                && g.plot_can_build(q, build, p, false)
                && build_value(g, p, q, imp).unwrap_or(0) > 0
        })
        .collect();
    if sites.is_empty() {
        return None;
    }
    let waters = work_boat_waters(g, c);
    let site = sites.into_iter().find(|q| waters[q.idx()])?;
    if !top_production_city(g, c, |o| !city_sea_areas(g, o).is_empty() && work_boat_waters(g, o)[site.idx()]) {
        return None;
    }
    best_unit(g, c, Role::SeaWorker).filter(|&u| builds_it(u)).map(|boat| Choice::Train(boat, UnitAIType::UNITAI_WORKER_SEA))
}

/// The landmasses next to `plot`.
fn lands_beside(g: &Game, plot: PlotIdx) -> Vec<AreaId> {
    let (x, y) = g.map.xy(plot);
    let mut lands: Vec<AreaId> = Vec::new();
    for i in 0..DirectionType::NUM {
        let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(i)) else { continue };
        if let Some(a) = g.map.plots[q].area.filter(|_| !g.plot_is_water(q)) {
            if !lands.contains(&a) {
                lands.push(a);
            }
        }
    }
    lands
}

/// What a card improvement is worth on `plot` to `p`'s workers (`workers::build_value`'s scale),
/// `None` for an improvement of no card of this batch.
pub fn build_value(g: &Game, p: PlayerId, plot: PlotIdx, imp: ImprovementType) -> Option<i32> {
    let info = &g.d.improvements[imp];
    // Whether one stands within 3 plots already.
    let near_another = || {
        let (x, y) = g.map.xy(plot);
        (-3..=3).any(|dx| (-3..=3).any(|dy| g.plot_xy(x, y, dx, dy).is_some_and(|q| g.map.plots[q].improvement_type == Some(imp))))
    };
    if info.canal || info.land_bridge {
        // One makes the link, and it yields nothing: not over a working improvement or a resource.
        let known = g.plot_get_bonus_type(plot, Some(g.players[p].team));
        if crate::workers::improved(g, plot) || known.is_some() || near_another() {
            return Some(0);
        }
    }
    if info.canal {
        // An isthmus: two different waters next to the plot, one of them with a city of ours.
        let (x, y) = g.map.xy(plot);
        let mut waters: Vec<AreaId> = Vec::new();
        for i in 0..DirectionType::NUM {
            let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(i)) else { continue };
            if let Some(a) = g.map.plots[q].area.filter(|_| g.plot_is_water(q)) {
                if !waters.contains(&a) {
                    waters.push(a);
                }
            }
        }
        let ours = waters.iter().any(|&a| g.players[p].cities.iter().any(|&c| g.plot_is_adjacent_to_area(g.city_plot(c), a)));
        return Some(if waters.len() >= 2 && ours { 300 } else { 0 });
    }
    if info.land_bridge {
        // A link between two landmasses, unless a Causeway joins them already: a second one, however
        // far along the strait, only closes more of it to ships.
        let lands = lands_beside(g, plot);
        let joined = || {
            g.map.plot_ids().filter(|&q| g.plot_is_land_bridge(q)).any(|q| {
                let other = lands_beside(g, q);
                lands.iter().all(|a| other.contains(a))
            })
        };
        return Some(if lands.len() >= 2 && !joined() { 250 } else { 0 });
    }
    if info.requires_route && info.city_heal_tech.is_some() {
        // A roadside shrine on a plot no city works, not near another one.
        let pl = &g.map.plots[plot];
        if pl.route_type.is_none() || crate::workers::improved(g, plot) || g.plot_is_being_worked(plot) || pl.bonus_type.is_some() {
            return Some(0);
        }
        if near_another() {
            return Some(0);
        }
        return Some(if rival_near(g, p, plot, 8) { 120 } else { 60 });
    }
    if info.enemy_city_adjacent {
        // Siege Lines are sent by `turn` to a stack that besieges a city.
        return Some(0);
    }
    None
}

// -------------------------------------------------------------------------------------------
// The turn.

/// The batch's turn (`ext::content_turn`).
pub fn turn(g: &mut Game, v: &View) {
    if v.barbarian {
        return;
    }
    powder_charges(g, v);
    siege_lines(g, v);
    false_colours(g, v);
    wheeled_cities(g, v);
}

/// The single unit of `u`'s group, if it is alone in it (a fresh group to move it with).
fn own_group(g: &mut Game, u: UnitId) -> Option<GroupId> {
    let grp = g.units[u].group?;
    if g.groups[grp].units.len() > 1 {
        g.unit_join_group(u, None, true);
    }
    g.units[u].group
}

/// The stack of `p`'s on `plot` that a unit without a part in the battle line marches with: the group with
/// the most of the units `counts` accepts (ties: the lower id), and how many.
fn largest_group(g: &Game, p: PlayerId, plot: PlotIdx, counts: impl Fn(UnitId) -> bool) -> Option<(usize, GroupId)> {
    let mut groups: Vec<GroupId> = g.map.plots[plot].units.iter().filter(|&&u| g.units[u].owner == p && counts(u)).filter_map(|&u| g.units[u].group).collect();
    groups.sort_unstable();
    groups.dedup();
    groups.into_iter().map(|grp| (g.groups[grp].units.iter().filter(|&&o| counts(o)).count(), grp)).max_by_key(|&(n, grp)| (n, std::cmp::Reverse(grp)))
}

/// The stack of `p`'s that stands on `plot`, for a unit to march with: three fighters or more there, and
/// of their groups the one with the most. In a city of ours only a group with three units of the army or more:
/// its garrison never marches, and soldiers waiting there for the army would no longer be taken in with
/// such a unit beside them (`military::merge_here`).
pub(crate) fn stack_on(g: &Game, p: PlayerId, plot: PlotIdx) -> Option<GroupId> {
    if g.map.plots[plot].plot_city.is_some_and(|c| g.cities[c].owner == p) {
        return largest_group(g, p, plot, |u| crate::military::is_army_unit(g, u)).filter(|&(n, _)| n >= 3).map(|(_, grp)| grp);
    }
    if fighters_on(g, p, plot).len() < 3 {
        return None;
    }
    largest_group(g, p, plot, |u| g.unit_can_attack(u)).map(|(_, grp)| grp)
}

/// Joins `u` to the stack on its plot ([`stack_on`]), if there is one and it is not in it already.
/// Whether there is one.
pub(crate) fn join_stack(g: &mut Game, u: UnitId) -> bool {
    let Some(grp) = stack_on(g, g.units[u].owner, g.unit_plot(u)) else { return false };
    if g.units[u].group != Some(grp) {
        g.unit_join_group(u, Some(grp), true);
    }
    true
}

/// `u`, with no stack to go to, waits alone in our city: in the group of a soldier there it would keep him
/// from the army.
fn wait_alone(g: &mut Game, u: UnitId) {
    if g.map.plots[g.unit_plot(u)].plot_city.is_some_and(|c| g.cities[c].owner == g.units[u].owner) {
        own_group(g, u);
    }
}

/// The plot of our largest land stack ([`stack_on`]), nearest to `from`, that `near` takes.
fn nearest_stack(g: &Game, p: PlayerId, from: PlotIdx, near: impl Fn(PlotIdx) -> bool) -> Option<PlotIdx> {
    let (fx, fy) = g.map.xy(from);
    let mut best: Option<(i32, i32, PlotIdx)> = None;
    let mut seen: Vec<PlotIdx> = Vec::new();
    for &u in &g.players[p].units {
        let Some(q) = g.unit_plot_opt(u) else { continue };
        if seen.contains(&q) || g.plot_is_water(q) {
            continue;
        }
        seen.push(q);
        let n = fighters_on(g, p, q).len();
        if n < 3 || stack_on(g, p, q).is_none() || !near(q) {
            continue;
        }
        let (x, y) = g.map.xy(q);
        let key = (g.plot_distance(fx, fy, x, y), -(n as i32), q);
        if best.map_or(true, |b| (key.0, key.1) < (b.0, b.1)) {
            best = Some(key);
        }
    }
    best.map(|b| b.2)
}

/// A city of a civ at full war with `team` (no raid war), next to `plot`, with guards.
fn walled_enemy_next_to(g: &Game, team: TeamId, plot: PlotIdx) -> bool {
    let (x, y) = g.map.xy(plot);
    (0..DirectionType::NUM).any(|i| {
        g.plot_direction(x, y, DirectionType::from_usize(i)).is_some_and(|q| {
            g.map.plots[q].plot_city.is_some_and(|c| g.cities.contains(c) && g.team_at_full_war(team, g.city_team(c)) && !g.city_guard_units(c).is_empty())
        })
    })
}

/// Powder Charges: blow the walls the stack beside them besieges; else march with the stack they stand
/// with in the field, or go from our city to the nearest stack that is near a walled enemy city, or with
/// none wait with the army there.
fn powder_charges(g: &mut Game, v: &View) {
    let p = v.p;
    let Some(charge) = ty::<UnitType>(g, "UNIT_POWDER_CHARGE") else { return };
    let Some(spell) = ty::<SpellType>(g, "SPELL_POWDER_CHARGE") else { return };
    let team = v.team;
    for u in g.players[p].units.clone() {
        if !g.units.contains(u) || g.units[u].unit_type != charge || g.unit_is_cargo(u) {
            continue;
        }
        let here = g.unit_plot(u);
        if g.unit_can_cast(u, spell, false) && fighters_on(g, p, here).len() >= 3 {
            crate::magic::cast(g, u, spell, "powder_charge", 0);
            continue;
        }
        let home = g.map.plots[here].plot_city.is_some_and(|c| g.cities[c].owner == p);
        if !home && join_stack(g, u) || !g.unit_can_move(u) {
            continue;
        }
        let Some(target) = nearest_stack(g, p, here, |q| {
            let (x, y) = g.map.xy(q);
            (-3..=3).any(|dx| (-3..=3).any(|dy| g.plot_xy(x, y, dx, dy).is_some_and(|r| walled_enemy_next_to(g, team, r))))
                && g.units[u].group.is_some_and(|grp| g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some())
        }) else {
            if !join_stack(g, u) {
                wait_alone(g, u);
            }
            continue;
        };
        if target == here {
            join_stack(g, u);
        } else {
            if let Some(grp) = own_group(g, u) {
                move_to(g, grp, target, MOVE_IGNORE_DANGER);
            }
        }
    }
}

/// Whether worker group `grp` has a Siege Lines job (it keeps it next to the enemy: the stack it
/// works under escorts it).
pub fn escorted_siege_work(g: &Game, grp: GroupId) -> bool {
    g.groups[grp].mission_queue.iter().any(|m| {
        m.mission_type == MissionType::MISSION_BUILD
            && m.data1 >= 0
            && (m.data1 as usize) < g.d.builds.len()
            && g.d.builds[BuildType::from_usize(m.data1 as usize)].improvement.is_some_and(|i| g.d.improvements[i].enemy_city_adjacent)
    })
}

/// Siege Lines: one worker at a time builds them under our largest stack next to an enemy city.
fn siege_lines(g: &mut Game, v: &View) {
    let p = v.p;
    let Some(build) = g.d.builds.keys().find(|&b| g.d.builds[b].improvement.is_some_and(|i| g.d.improvements[i].enemy_city_adjacent)) else { return };
    if !g.team_is_has_tech(v.team, g.d.builds[build].tech_prereq) {
        return;
    }
    // One job at a time.
    if g.players[p].groups.iter().any(|&grp| alive(g, grp) && escorted_siege_work(g, grp)) {
        return;
    }
    let imp = g.d.builds[build].improvement;
    let mut best: Option<(usize, PlotIdx)> = None;
    let mut seen = Vec::new();
    for &u in &g.players[p].units {
        let Some(q) = g.unit_plot_opt(u) else { continue };
        if seen.contains(&q) {
            continue;
        }
        seen.push(q);
        let n = fighters_on(g, p, q).len();
        if n >= 4 && g.map.plots[q].improvement_type != imp && g.plot_can_build(q, build, p, false) && best.map_or(true, |(m, _)| n > m) {
            best = Some((n, q));
        }
    }
    let Some((_, site)) = best else { return };
    let mut flood = Flood::default();
    let mut pick: Option<(i32, UnitId)> = None;
    for &u in &g.players[p].units {
        if g.units[u].ai_type != Some(UnitAIType::UNITAI_WORKER) || !g.d.units[g.units[u].unit_type].builds[build] || g.unit_is_cargo(u) {
            continue;
        }
        let Some(grp) = g.units[u].group else { continue };
        if g.groups[grp].units.len() > 1 {
            continue;
        }
        let reach = flood.run_until(g, u, 6, false, |r| r.plot == site);
        if let Some(r) = reach.iter().find(|r| r.plot == site) {
            // (The flood crosses unknown land the rules may refuse.)
            if pick.map_or(true, |(t, _)| r.turns < t) && (g.unit_plot(u) == site || g.group_find_path(grp, g.unit_plot(u), site, MOVE_IGNORE_DANGER).is_some()) {
                pick = Some((r.turns, u));
            }
        }
    }
    let Some((_, worker)) = pick else { return };
    let Some(grp) = g.units[worker].group else { return };
    g.group_clear_mission_queue(grp);
    if g.unit_plot(worker) != site {
        move_to(g, grp, site, MOVE_IGNORE_DANGER);
        if alive(g, grp) {
            push(g, grp, MissionType::MISSION_BUILD, build.i(), -1, 0, true);
        }
    } else {
        push(g, grp, MissionType::MISSION_BUILD, build.i(), -1, 0, false);
    }
}

/// The team we prepare war on, if false colours may start that war.
fn false_colours_target(g: &Game, team: TeamId) -> Option<TeamId> {
    crate::diplomacy::preparing_target(g, team).filter(|&t| g.team_false_colours_may_strike(team, t))
}

/// False Colours: a Masker in a stack next to units of the civ we prepare war on strikes first, with the
/// largest group there after it took in the others it may (one battle has the surprise); else it joins our
/// largest stack.
fn false_colours(g: &mut Game, v: &View) {
    let p = v.p;
    let Some(masker) = ty::<UnitType>(g, "UNIT_MASKER") else { return };
    let Some(spell) = ty::<SpellType>(g, "SPELL_FALSE_COLOURS") else { return };
    let target_team = false_colours_target(g, v.team);
    for u in g.players[p].units.clone() {
        if !g.units.contains(u) || g.units[u].unit_type != masker || g.unit_is_cargo(u) {
            continue;
        }
        let here = g.unit_plot(u);
        let ours = fighters_on(g, p, here);
        let ready = |g: &Game, u: UnitId| g.unit_can_attack(u) && g.unit_can_move(u) && g.unit_get_domain_type(u) == DomainType::DOMAIN_LAND;
        if let Some(t) = target_team {
            // The weakest plot of theirs next to us that our stack outnumbers twice.
            let (x, y) = g.map.xy(here);
            let mut best: Option<(usize, PlotIdx)> = None;
            for i in 0..DirectionType::NUM {
                let Some(q) = g.plot_direction(x, y, DirectionType::from_usize(i)) else { continue };
                if g.plot_is_water(q) {
                    continue;
                }
                let theirs = g.map.plots[q].units.iter().filter(|&&d| g.unit_get_team(d) == t && g.unit_can_defend(d, Some(q)) && !g.unit_is_invisible(d, v.team, false)).count();
                if theirs > 0 && ours.len() >= 3 && ours.len() >= 2 * theirs && best.map_or(true, |(m, _)| theirs < m) {
                    best = Some((theirs, q));
                }
            }
            // The one group that attacks is strong enough by itself.
            if best.is_some() {
                if let Some((_, grp)) = largest_group(g, p, here, |a| ready(g, a)) {
                    crate::military::merge_here(g, v, grp, here);
                }
            }
            let launcher = largest_group(g, p, here, |a| ready(g, a));
            if let Some(((_, q), (_, grp))) = best.zip(launcher).filter(|&((theirs, _), (n, _))| n >= 3 && n >= 2 * theirs) {
                if g.unit_can_cast(u, spell, false) {
                    crate::magic::cast(g, u, spell, "false_colours", 0);
                }
                let strikes = |a: UnitId| ready(g, a) && g.unit_can_move_or_attack_into(a, q, false);
                if alive(g, grp) && g.group_false_colours_team(grp, q) == Some(t) && g.groups[grp].units.iter().any(|&a| strikes(a)) {
                    let (qx, qy) = g.map.xy(q);
                    crate::trace!(g, p, "False Colours: strikes team {:?} at ({qx},{qy})", t);
                    let _ = g.group_attack_force(grp, qx, qy, MOVE_DIRECT_ATTACK, None);
                }
                continue;
            }
        }
        // Keep with the army: our largest stack.
        if !g.units.contains(u) {
            continue;
        }
        if join_stack(g, u) || !g.unit_can_move(u) {
            continue;
        }
        if let Some(target) = nearest_stack(g, p, here, |q| {
            // (It cannot fight: without the flag the rules refuse it a plot an enemy can strike.)
            q == here || g.units[u].group.is_some_and(|grp| g.group_find_path(grp, here, q, MOVE_IGNORE_DANGER).is_some())
        }) {
            if target != here {
                if let Some(grp) = own_group(g, u) {
                    move_to(g, grp, target, MOVE_IGNORE_DANGER);
                }
            }
        } else {
            wait_alone(g, u);
        }
    }
}

/// Wheeled City: a city with it that is about to fall packs up; a caravan walks to the best safe
/// site within range of its origin and refounds the city there.
fn wheeled_cities(g: &mut Game, v: &View) {
    let p = v.p;
    let pack = ty::<SpellType>(g, "SPELL_PACK_UP");
    let unpack = ty::<SpellType>(g, "SPELL_UNPACK");
    let (Some(pack), Some(unpack)) = (pack, unpack) else { return };
    if let Some(wheels) = ty::<BuildingType>(g, "BUILDING_WHEELED_CITY") {
        for c in g.players[p].cities.clone() {
            if !g.cities.contains(c) || g.city_num_building(c, wheels) == 0 || !g.city_can_pack_up(c) || !g.city_is_besieged(c) {
                continue;
            }
            let plot = g.city_plot(c);
            let (_, defense, _) = crate::production::garrison(g, p, plot);
            let threat = crate::production::local_threat(g, p, plot, 2);
            if g.cities[c].population < 3 || threat <= 3 * defense.max(1) {
                continue;
            }
            if let Some(&caster) = g.map.plots[plot].units.iter().find(|&&u| g.units[u].owner == p && g.unit_can_cast(u, pack, false)) {
                crate::magic::cast(g, caster, pack, "wheeled_city", threat);
            }
        }
    }
    let mut flood = Flood::default();
    for u in g.players[p].units.clone() {
        if !g.units.contains(u) || g.units[u].packed_city.is_none() || g.unit_is_cargo(u) {
            continue;
        }
        let here = g.unit_plot(u);
        if v.danger_at(here) == 0 && g.unit_can_cast(u, unpack, false) && site_value(g, p, here) > 0 {
            crate::magic::cast(g, u, unpack, "wheeled_city", 0);
            continue;
        }
        if !g.unit_can_move(u) {
            continue;
        }
        let origin = g.units[u].packed_city.as_ref().map(|pc| pc.origin).unwrap_or(here);
        let (ox, oy) = g.map.xy(origin);
        let reach = flood.run(g, u, 8, false);
        let mut sites: Vec<(i32, std::cmp::Reverse<PlotIdx>)> = reach
            .iter()
            .filter(|r| {
                let (x, y) = g.map.xy(r.plot);
                g.plot_distance(x, y, ox, oy) <= UNPACK_RANGE && v.danger_at(r.plot) == 0 && g.player_can_found(p, x, y, false)
            })
            .map(|r| (site_value(g, p, r.plot) - 200 * r.turns, std::cmp::Reverse(r.plot)))
            .filter(|&(val, _)| val > 0)
            .collect();
        sites.sort_by_key(|&s| std::cmp::Reverse(s));
        // (All of them are asked: the best lie side by side, often all behind one barrier.)
        let ranked: Vec<(PlotIdx, ())> = sites.into_iter().map(|(_, std::cmp::Reverse(q))| (q, ())).collect();
        if let Some((site, ())) = g.units[u].group.and_then(|grp| crate::naval::first_with_a_sea_way(g, grp, ranked)) {
            if site != here {
                if let Some(grp) = own_group(g, u) {
                    move_to(g, grp, site, 0);
                }
            }
        }
    }
}

fn site_value(g: &Game, p: PlayerId, plot: PlotIdx) -> i32 {
    let (x, y) = g.map.xy(plot);
    g.player_ai_found_value(p, x, y, -1, false, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    const US: PlayerId = PlayerId(0);
    const THEM: PlayerId = PlayerId(1);

    /// One Canal or Causeway makes the link: the plots near it, a plot with an improvement, and one
    /// with a resource are worth none.
    #[test]
    fn a_link_is_dug_once_and_over_nothing_that_works() {
        let mut g = crate::testkit::one_landmass_game(48);
        let d = g.d;
        g.player_init_city(US, 4, 3, true, true);
        // A lake one plot inland: (6, 3) lies between it and the ocean.
        let lake = g.map.plot_xy(6, 4).unwrap();
        g.plot_set_plot_type(lake, PlotType::PLOT_OCEAN, false);
        g.plot_set_terrain_type(lake, d.t("TERRAIN_COAST"), false);
        g.map_recalculate_areas();
        let isthmus = g.map.plot_xy(6, 3).unwrap();
        let next = g.map.plot_xy(7, 3).unwrap();
        links(&mut g, "IMPROVEMENT_CANAL", isthmus, next);

        let mut g = crate::testkit::two_landmass_game_with(48, &[]);
        let strait = g.map.plot_xy(10, 5).unwrap();
        let next = g.map.plot_xy(10, 6).unwrap();
        links(&mut g, "IMPROVEMENT_CAUSEWAY", strait, next);
    }

    fn links(g: &mut Game, name: &str, plot: PlotIdx, next: PlotIdx) {
        let d = g.d;
        let imp = d.t::<ImprovementType>(name);
        let value = |g: &Game| build_value(g, US, plot, imp).unwrap();
        assert!(value(g) > 0, "{name}: a link to make");
        g.map.plots[plot].improvement_type = Some(d.t("IMPROVEMENT_PASTURE"));
        assert_eq!(value(g), 0, "{name}: over an improvement");
        g.map.plots[plot].improvement_type = None;
        g.map.plots[plot].bonus_type = Some(d.t("BONUS_COW"));
        assert_eq!(value(g), 0, "{name}: over a resource");
        g.map.plots[plot].bonus_type = None;
        g.map.plots[next].improvement_type = Some(imp);
        assert_eq!(value(g), 0, "{name}: the link is made");
    }

    /// The coastal city by the strait trains the Work Boat for its Causeway though an inland city makes
    /// more, and no other once the two landmasses are joined.
    #[test]
    fn a_coastal_city_trains_the_boat_for_a_causeway() {
        let mut g = crate::testkit::two_landmass_game_with(48, &["CIVILIZATION_BANNOR"]);
        let d = g.d;
        let inland = g.player_init_city(US, 5, 5, true, true);
        let coastal = g.player_init_city(US, 9, 5, true, true);
        let team = g.players[US].team;
        for t in ["TECH_FISHING", "TECH_CARD_CAUSEWAY"] {
            g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(US), false, false);
        }
        let (site, far) = (g.map.plot_xy(10, 5).unwrap(), g.map.plot_xy(10, 9).unwrap());
        g.plot_set_owner(site, Some(US), false, false);
        // (A city trains Work Boats only with a resource in its waters.)
        let fish = g.map.plot_xy(10, 7).unwrap();
        g.plot_set_owner(fish, Some(US), false, false);
        g.plot_set_bonus_type(fish, Some(d.t::<BonusType>("BONUS_FISH")));
        assert!(!crate::production::top_production_city(&g, coastal, |_| true), "the inland city makes more");
        let causeway = d.t::<ImprovementType>("IMPROVEMENT_CAUSEWAY");
        let boat = Choice::Train(d.t::<UnitType>("UNIT_WORKBOAT"), UnitAIType::UNITAI_WORKER_SEA);
        assert!(build_value(&g, US, far, causeway) > Some(0));
        assert!(production(&g, coastal, 0) == Some(boat));
        assert!(production(&g, inland, 0).is_none());

        g.plot_set_improvement_type(site, Some(causeway));
        assert_eq!(build_value(&g, US, far, causeway), Some(0), "the landmasses are joined");
        assert!(production(&g, coastal, 0).is_none());
    }

    /// Powder Charges are for a war of conquest, and no more than two with those in production.
    #[test]
    fn powder_charges_are_trained_for_a_full_war_up_to_the_limit() {
        let mut g = crate::testkit::one_landmass_game(49);
        let d = g.d;
        let c = g.player_init_city(US, 4, 5, true, true);
        let theirs = g.player_init_city(THEM, 14, 5, true, true);
        assert!(!g.city_guard_units(theirs).is_empty());
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_CARD_POWDER_CHARGE"), true, Some(US), false, false);
        g.team_meet(t0, t1, false);
        let charge = d.t::<UnitType>("UNIT_POWDER_CHARGE");
        assert!(g.city_can_train(c, charge, false, false, false, false));
        let trains = |g: &Game| production(g, c, 0) == Some(Choice::Train(charge, UnitAIType::UNITAI_ATTACK_CITY));

        g.team_declare_raid(t0, t1, false);
        let next_to_theirs = g.map.plot_xy(13, 5).unwrap();
        assert!(!trains(&g), "a raid attacks no city");
        assert!(!walled_enemy_next_to(&g, t0, next_to_theirs));
        g.team_make_peace(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        assert!(g.team_at_full_war(t0, t1));
        assert!(walled_enemy_next_to(&g, t0, next_to_theirs));
        assert!(trains(&g));
        // Two others in production fill the limit.
        g.players[US].unit_class_making[d.units[charge].unit_class_type.unwrap()] = 2;
        assert!(!trains(&g));
    }

    /// One Masker for the war we prepare: none more while another city trains it.
    #[test]
    fn one_masker_is_trained_for_a_war_we_prepare() {
        let mut g = crate::testkit::one_landmass_game(49);
        let d = g.d;
        let c = g.player_init_city(US, 4, 5, true, true);
        g.player_init_city(THEM, 14, 5, true, true);
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_CARD_FALSE_COLOURS"), true, Some(US), false, false);
        g.team_meet(t0, t1, false);
        let masker = d.t::<UnitType>("UNIT_MASKER");
        assert!(g.city_can_train(c, masker, false, false, false, false));
        let train = Some(Choice::Train(masker, UnitAIType::UNITAI_UNKNOWN));
        assert!(production(&g, c, 0).is_none(), "no war is prepared");
        g.teams[t0].ai_war_plan[t1] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        assert_eq!(crate::diplomacy::preparing_target(&g, t0), Some(t1));
        assert!(production(&g, c, 0) == train);
        // Another city trains one.
        g.players[US].unit_class_making[d.units[masker].unit_class_type.unwrap()] = 1;
        assert!(production(&g, c, 0).is_none());
        g.players[US].unit_class_making[d.units[masker].unit_class_type.unwrap()] = 0;
        // This city's own order does not refuse itself.
        g.city_push_order(c, OrderType::ORDER_TRAIN, masker.i(), UnitAIType::UNITAI_UNKNOWN.i(), false, false, true, true);
        assert!(g.city_first_unit_order(c, masker).is_some());
        assert!(production(&g, c, 0) == train);
    }

    /// No Masker for a war that false colours cannot start (a peace treaty): none is trained, and one
    /// next to their units raises no colours.
    #[test]
    fn a_masker_waits_while_a_treaty_holds() {
        let mut g = crate::testkit::one_landmass_game(49);
        let d = g.d;
        let c = g.player_init_city(US, 4, 5, true, true);
        g.player_init_city(THEM, 14, 5, true, true);
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.team_set_has_tech(t0, d.t::<TechType>("TECH_CARD_FALSE_COLOURS"), true, Some(US), false, false);
        g.team_meet(t0, t1, false);
        g.team_set_force_peace(t0, t1, true);
        g.team_set_force_peace(t1, t0, true);
        g.teams[t0].ai_war_plan[t1] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        assert_eq!(crate::diplomacy::preparing_target(&g, t0), Some(t1));
        assert!(production(&g, c, 0).is_none(), "none is trained");

        let (axe, masker) = (d.t::<UnitType>("UNIT_AXEMAN"), d.t::<UnitType>("UNIT_MASKER"));
        g.player_init_unit(THEM, d.t::<UnitType>("UNIT_WARRIOR"), 10, 5, None, None);
        for _ in 0..3 {
            g.player_init_unit(US, axe, 9, 5, None, None);
        }
        g.player_init_unit(US, masker, 9, 5, None, None);
        let raised = |g: &Game| g.teams[t0].at_war[t1] || g.players[US].units.iter().any(|&u| g.unit_has_false_colours(u));
        let v = View::new(&g, US);
        false_colours(&mut g, &v);
        assert!(!raised(&g), "a treaty");
        g.team_set_force_peace(t0, t1, false);
        g.team_set_force_peace(t1, t0, false);
        g.teams[t0].ai_war_plan[t1] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        let v = View::new(&g, US);
        false_colours(&mut g, &v);
        assert!(raised(&g), "no treaty");
    }

    /// The Masker, who cannot fight, joins the stack also where an enemy can strike it.
    #[test]
    fn a_masker_joins_a_stack_near_the_enemy() {
        let mut g = crate::testkit::one_landmass_game(49);
        let d = g.d;
        g.player_init_city(US, 4, 5, true, true);
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        g.players[US].turn_active = true;
        for _ in 0..3 {
            g.player_init_unit(US, d.t::<UnitType>("UNIT_AXEMAN"), 11, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        }
        g.player_init_unit(THEM, d.t::<UnitType>("UNIT_WARRIOR"), 12, 5, Some(UnitAIType::UNITAI_ATTACK), None);
        let masker = g.player_init_unit(US, d.t::<UnitType>("UNIT_MASKER"), 7, 5, None, None);
        let stack = g.map.plot_xy(11, 5).unwrap();
        assert!(!crate::naval::has_way(&g, g.units[masker].group.unwrap(), stack), "refused for the danger");
        let v = View::new(&g, US);
        false_colours(&mut g, &v);
        assert!(g.units[masker].x > 7);
    }

    /// A raid war takes no city: it adds nothing to the Hall of Judgment and the Wheeled City, but
    /// does to the Wall of the Kings, whose borders stop raiders too. A war of conquest adds to all.
    #[test]
    fn a_raid_war_adds_nothing_to_what_a_conquest_needs() {
        let mut g = crate::testkit::one_landmass_game(49);
        let d = g.d;
        g.player_init_city(US, 4, 5, true, true);
        let c = g.player_init_city(US, 9, 5, true, true);
        g.player_init_city(THEM, 14, 5, true, true);
        g.city_set_population(c, 4);
        assert!(!g.city_is_capital(c) && rival_near(&g, US, g.city_plot(c), 6));
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(t0, t1, false);
        let worth = |g: &Game| ["BUILDING_HALL_OF_JUDGMENT", "BUILDING_WHEELED_CITY", "BUILDING_WALL_OF_THE_KINGS"].map(|b| building_value(g, c, d.t::<BuildingType>(b), 0));
        let peace = worth(&g);
        assert!(peace.iter().all(|&v| v > 0), "{peace:?}");
        g.team_declare_raid(t0, t1, false);
        assert!(g.team_in_raid_war(t0, t1));
        assert_eq!(crate::diplomacy::preparing_target(&g, t0), None);
        let raid = worth(&g);
        assert_eq!(raid[..2], peace[..2], "no city changes hands in a raid war");
        assert!(raid[2] > peace[2], "the Wall stops raiders");
        g.team_make_peace(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        assert!(g.team_at_full_war(t0, t1));
        let war = worth(&g);
        assert!(war[0] > peace[0] && war[1] > peace[1] && war[2] == raid[2], "{peace:?} {war:?}");
    }

    /// The largest group strikes under false colours, not the one of the first unit on the tile.
    #[test]
    fn false_colours_are_for_the_largest_group() {
        for archer_first in [false, true] {
            strike_under_false_colours(archer_first);
        }
    }

    fn strike_under_false_colours(archer_first: bool) {
        let mut g = crate::testkit::one_landmass_game(49);
        let d = g.d;
        g.player_init_city(US, 4, 5, true, true);
        g.player_init_city(THEM, 14, 5, true, true);
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.players[US].turn_active = true;
        g.team_meet(t0, t1, false);
        g.teams[t0].ai_war_plan[t1] = Some(WarPlanType::WARPLAN_PREPARING_LIMITED);
        let archer = |g: &mut Game| g.player_init_unit(US, d.t::<UnitType>("UNIT_ARCHER"), 9, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None);
        let first = archer_first.then(|| archer(&mut g));
        let axes: Vec<UnitId> = (0..5).map(|_| g.player_init_unit(US, d.t::<UnitType>("UNIT_AXEMAN"), 9, 5, Some(UnitAIType::UNITAI_ATTACK), None)).collect();
        let grp = g.units[axes[0]].group;
        for &u in &axes[1..] {
            g.unit_join_group(u, grp, false);
        }
        let lone = first.unwrap_or_else(|| archer(&mut g));
        g.player_squad_sync(US);
        g.player_init_unit(US, d.t::<UnitType>("UNIT_MASKER"), 9, 5, None, None);
        g.player_init_unit(THEM, d.t::<UnitType>("UNIT_WARRIOR"), 10, 5, None, None);
        let before = g.battle_report_next;
        let v = View::new(&g, US);
        false_colours(&mut g, &v);
        assert!(g.at_war(t0, t1) && g.battle_report_next > before);
        assert!(g.units.contains(lone) && !g.units[lone].made_attack, "the lone archer");
        assert!(axes.iter().any(|&u| !g.units.contains(u) || g.units[u].made_attack), "the five");
    }

    /// Three Axemen of our garrison, each alone, in our city at (4, 5), at war.
    fn garrisoned() -> (Game, Vec<UnitId>) {
        let mut g = crate::testkit::one_landmass_game(49);
        let d = g.d;
        g.player_init_city(US, 4, 5, true, true);
        g.player_init_city(THEM, 14, 5, true, true);
        let (t0, t1) = (g.players[US].team, g.players[THEM].team);
        g.team_meet(t0, t1, false);
        g.team_declare_war(t0, t1, false, None);
        g.players[US].turn_active = true;
        let axes = (0..3).map(|_| g.player_init_unit(US, d.t::<UnitType>("UNIT_AXEMAN"), 4, 5, Some(UnitAIType::UNITAI_CITY_DEFENSE), None)).collect();
        (g, axes)
    }

    /// A Powder Charge leaves the garrison it was trained beside for the stack at the enemy's walls; with
    /// none there it waits alone.
    #[test]
    fn a_powder_charge_goes_from_its_city_to_the_siege() {
        for siege in [false, true] {
            let (mut g, axes) = garrisoned();
            let d = g.d;
            let u = g.player_init_unit(US, d.t::<UnitType>("UNIT_POWDER_CHARGE"), 4, 5, None, None);
            if siege {
                for _ in 0..3 {
                    g.player_init_unit(US, d.t::<UnitType>("UNIT_AXEMAN"), 12, 5, Some(UnitAIType::UNITAI_ATTACK), None);
                }
            }
            let v = View::new(&g, US);
            powder_charges(&mut g, &v);
            assert_eq!(g.units[u].x > 4, siege);
            assert!(axes.iter().all(|&a| g.units[a].group != g.units[u].group));
        }
    }

    /// A Masker waits in no defender's group.
    #[test]
    fn a_masker_joins_no_garrison() {
        let (mut g, axes) = garrisoned();
        let u = g.player_init_unit(US, g.d.t::<UnitType>("UNIT_MASKER"), 4, 5, None, None);
        let v = View::new(&g, US);
        false_colours(&mut g, &v);
        assert!(axes.iter().all(|&a| g.units[a].group != g.units[u].group));
    }
}
