//! This game's armies as the human sees them (docs/ARMIES.md): the view's `armies` (the human's
//! armies and fleets), the Military screen (`armies` query: its armies, its fleets,
//! docs/NAVAL.md section 7), the city screen's garrison and the cities' waypoints, and the Muster
//! order (docs/MUSTER.md: each land army's `muster`, the `muster` query of its dialog).

use ffh_core::army::{ArmyDomain, EscortTarget, Station, Waypoint};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::Idx;

use crate::json::Json;
use crate::view::{city_name, Viewer};

/// Why army `a` may not leave its city (docs/SIEGES.md): held in an invested city of its
/// team, it moves only to attack until the siege lifts. `None`: free to move.
pub fn siege_hold_text(g: &Game, a: ArmyId) -> Option<String> {
    let c = g.army_units(a).iter().find_map(|&u| g.unit_siege_hold(u))?;
    Some(format!("Besieged in {}: moves only to attack until the siege lifts.", city_name(g, c)))
}

/// A fleet's standing order (docs/NAVAL.md, 7.2) for the views: `kind` (`none`, `patrol`,
/// `escort`), `sea` and `army` / `group` (its target), and `text`, the order in bare words.
pub fn station_view(v: &Viewer, a: ArmyId) -> Json {
    let g = v.g;
    match g.armies[a].station {
        Station::None => crate::jobj! { "kind" => "none", "text" => "Standing order: none." },
        Station::Patrol(s) => {
            let name = g.map.seas.get(s.idx()).map_or("a sea", |sea| sea.name.as_str());
            crate::jobj! { "kind" => "patrol", "sea" => s.idx(), "text" => format!("Standing order: Patrol of {name}.") }
        }
        Station::Escort(t) => {
            let (army, group) = match t {
                EscortTarget::Army(b) => (Some(b), None),
                EscortTarget::Group(gr) => (None, Some(gr)),
                // A caravan (docs/TRADE.md 4.4): its own line, with why it waits.
                EscortTarget::Caravan(..) => return crate::view::trade::escort_station(v, a),
            };
            crate::jobj! { "kind" => "escort", "army" => army, "group" => group, "text" => format!("Standing order: Escort of {}.", g.escort_target_name(t)) }
        }
        Station::Raid(c) => {
            let name = g.cities.get(c).map_or_else(|| "a city".to_string(), |city| g.d.text.name(&city.name).to_owned());
            crate::jobj! { "kind" => "raid", "city" => c, "text" => format!("Raiding {name}.") }
        }
        Station::Muster(_) => muster_station(v, a),
    }
}

/// The Muster order (docs/MUSTER.md) as a standing order's line: `kind: "muster"`, `city`,
/// `paused` (why a pool muster is paused, or null), `queue_pos` / `queue_len` (when multiple pool
/// musters are active), and `text` (`Mustering in Ithralia: 2 units left.`).
fn muster_station(v: &Viewer, a: ArmyId) -> Json {
    let g = v.g;
    let Station::Muster(c) = g.armies[a].station else { return Json::Null };
    let name = if g.cities.contains(c) { city_name(g, c) } else { "a city".to_string() };
    let left = g.army_muster_picks(a).len();
    let paused = g.army_muster_paused(a);
    let pos = g.army_muster_pool_position(a);
    let mut text = format!("Mustering in {name}: {left} unit{} left", if left == 1 { "" } else { "s" });
    if let Some(why) = paused {
        text.push_str(&format!(" (paused: {why})"));
    } else if let Some((rank, total)) = pos.filter(|&(_, total)| total > 1) {
        text.push_str(&format!(" ({rank} of {total} in pool)"));
    }
    text.push('.');
    let mut j = crate::jobj! { "kind" => "muster", "city" => c, "text" => text, "paused" => paused };
    if let Some((rank, total)) = pos {
        j.set("queue_pos", rank as i32);
        j.set("queue_len", total as i32);
    }
    j
}

/// The city of the human's that army `a` stands in, if any.
fn muster_where(v: &Viewer, a: ArmyId) -> Option<CityId> {
    let g = v.g;
    if let Some(c) = g.army_muster_city(a) {
        return Some(c);
    }
    let plot = g.army_plot(a)?;
    g.map.plots[plot].plot_city.filter(|&c| g.cities.get(c).is_some_and(|city| city.owner == g.armies[a].owner))
}

/// Who pays army `a`'s muster, a finished line of rules text (`Army::muster_paid_by`: `Paid by:
/// Ithralia.`, `Paid by: the pool. Every city gives 30% of its production.`); null when it stands
/// in no city of the human's.
fn muster_paid_by(v: &Viewer, a: ArmyId, c: Option<CityId>) -> Json {
    if c.is_none() {
        return Json::Null;
    }
    let text = v.g.army_muster_paid_by(a);
    if text.is_empty() { Json::Null } else { Json::from(text) }
}

/// Where plot `plot` is for people, without coordinates (the owner's rule for this build): `in
/// Kwythellar` on a city's tile (anyone's), else `near Kwythellar` (the nearest city whose tile
/// the human has revealed), else `on the map`.
pub fn place_text(v: &Viewer, plot: PlotIdx) -> String {
    let g = v.g;
    if let Some(c) = g.map.plots[plot].plot_city.filter(|&c| g.cities.contains(c)) {
        return format!("in {}", city_name(g, c));
    }
    let (x, y) = g.map.xy(plot);
    let known = g.cities.ids().into_iter().filter(|&c| g.map.plot_idx(g.cities[c].x, g.cities[c].y).is_some_and(|q| v.plot_revealed(q)));
    match crate::view::nearest_city(g, known, x, y) {
        Some((c, _)) => format!("near {}", city_name(g, c)),
        None => "on the map".to_string(),
    }
}

/// Army `a`'s picks in its city's queue: `{index, type, turns, queue_turns}` (`index` in the
/// queue, what `army_muster_remove` takes; `queue_turns` includes older pool musters ahead of `a`
/// when applicable).
fn muster_picks(v: &Viewer, a: ArmyId) -> Json {
    let g = v.g;
    let pool = g.army_muster_from_pool(a);
    let ahead = if pool { g.army_muster_pool_ahead_cost(a) } else { 0 };
    let owner = g.armies[a].owner;
    let mut cum = -g.armies[a].muster_progress + ahead;
    let city = g.army_muster_city(a);
    Json::Arr(
        g.army_muster_picks(a)
            .into_iter()
            .map(|(i, t, turns)| {
                let mut j = crate::jobj! { "index" => i, "type" => Json::idx(t), "turns" => turns };
                if pool && ahead > 0 {
                    if let Some(c) = city {
                        cum += g.city_production_needed_unit(c, t);
                        j.set("queue_turns", g.muster_pool_turns(owner, cum));
                    }
                }
                j
            })
            .collect(),
    )
}

/// A land army's Muster fields (docs/MUSTER.md, section 10): `can` and `refusal` (the rules'
/// `army_muster_refusal`), `city` and `city_name` (the city of the human's it stands in; null in
/// none), `active` (it holds the order), `paid_by`, `picks`. A commissioned army musters from the
/// pool (section 6): `pool` true, `places` (`Places: 14 of 20.`: its units and picks, of the
/// commission's), `places_used`, `places_cap`, `progress`, `need`, `pool_rate`, `ahead_cost`,
/// `paused`, `queue_pos`, `queue_len`, and `pool_calc`; `pool` false otherwise.
fn muster_json(v: &Viewer, a: ArmyId) -> Json {
    let g = v.g;
    let owner = g.armies[a].owner;
    let refusal = g.army_muster_refusal(a);
    let c = muster_where(v, a);
    let pool = g.army_muster_from_pool(a);
    let places_used = g.army_muster_places(a);
    let places_cap = g.player_commission_places(owner);
    let paused = g.army_muster_paused(a);
    let pos = g.army_muster_pool_position(a);
    let mut j = crate::jobj! {
        "can" => refusal.is_none(),
        "refusal" => refusal,
        "city" => c,
        "city_name" => c.map(|c| city_name(g, c)),
        "active" => g.army_muster_city(a).is_some(),
        "paid_by" => muster_paid_by(v, a, c),
        "picks" => muster_picks(v, a),
        "pool" => pool,
        "places" => if pool { Json::from(format!("Places: {places_used} of {places_cap}.")) } else { Json::Null },
        "places_used" => places_used,
        "places_cap" => if pool { Json::from(places_cap) } else { Json::Null },
        "progress" => if pool { g.armies[a].muster_progress } else { 0 },
        "first_cost" => if pool {
            g.armies[a].muster_picks.first().and_then(|&(t, _)| c.map(|city| g.city_production_needed_unit(city, t))).unwrap_or(0)
        } else {
            0
        },
        "need" => if pool { g.army_muster_need(a) } else { 0 },
        "pool_rate" => if pool { g.player_muster_pool_full(owner) } else { 0 },
        "ahead_cost" => if pool { g.army_muster_pool_ahead_cost(a) } else { 0 },
        "paused" => paused,
        "pool_calc" => if pool { Json::from(g.player_muster_pool_calc(owner)) } else { Json::Null },
    };
    if let Some((rank, total)) = pos {
        j.set("queue_pos", rank as i32);
        j.set("queue_len", total as i32);
    }
    j
}

/// A land army's commission (docs/MUSTER.md, section 5), null while its owner holds no military
/// civic and the army no commission: `commissioned`, and `refusal` (why it cannot be given one
/// now: `army_commission_refusal`; null when it can, or when it holds one: it may be taken back).
fn commission_json(v: &Viewer, a: ArmyId) -> Json {
    let g = v.g;
    let army = &g.armies[a];
    if army.domain != ArmyDomain::Land || (!army.commissioned && g.player_commission_civic(army.owner).is_none()) {
        return Json::Null;
    }
    crate::jobj! {
        "commissioned" => army.commissioned,
        "refusal" => if army.commissioned { None } else { g.army_commission_refusal(a) },
    }
}

/// Summary of player `p`'s empire-wide muster pool while any commissioned army holds a pool muster
/// (active or paused); `Json::Null` when none does. Shared by the Military screen head and the HUD.
pub fn pool_summary(v: &Viewer) -> Json {
    let g = v.g;
    let h = v.h;
    let active = g.player_pool_musters(h);
    let paused: Vec<(ArmyId, &'static str)> = g.players[h]
        .armies
        .iter()
        .copied()
        .filter_map(|a| g.army_muster_paused(a).map(|why| (a, why)))
        .collect();
    if active.is_empty() && paused.is_empty() {
        return Json::Null;
    }
    let levy = g.players[h].muster_levy_percent;
    let full_rate = g.player_muster_pool_full(h);
    let mut cum = 0;
    let mut queue: Vec<Json> = active
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let need = g.army_muster_need(a);
            cum += need;
            let city = g.army_muster_city(a).map(|c| city_name(g, c));
            crate::jobj! {
                "army" => a,
                "name" => g.armies[a].name.as_str(),
                "city" => city,
                "picks" => g.armies[a].muster_picks.len() as i32,
                "turns" => g.muster_pool_turns(h, cum),
                "rank" => (i + 1) as i32,
                "paused" => Json::Null,
            }
        })
        .collect();
    for (a, why) in &paused {
        let city = g.army_muster_city(*a).map(|c| city_name(g, c));
        queue.push(crate::jobj! {
            "army" => *a,
            "name" => g.armies[*a].name.as_str(),
            "city" => city,
            "picks" => g.armies[*a].muster_picks.len() as i32,
            "turns" => -1,
            "rank" => Json::Null,
            "paused" => *why,
        });
    }
    let text = if levy > 0 {
        let names: Vec<&str> = active.iter().map(|&a| g.armies[a].name.as_str()).collect();
        format!("Muster pool: {levy}% of each city's production ({full_rate}/turn full) → {}.", names.join(" → "))
    } else {
        "Muster pool: paused (0% levy).".to_string()
    };
    crate::jobj! {
        "levy_percent" => levy,
        "rate" => full_rate,
        "active" => active.len() as i32,
        "paused" => paused.len() as i32,
        "text" => text,
        "calc" => g.player_muster_pool_calc(h),
        "queue" => Json::Arr(queue),
    }
}

/// The Military screen's head (docs/MUSTER.md, section 10): `commissions` (null without the civic:
/// `{used, cap, text: "Commissions: 1 / 3", calc}`), `soldiers` (the upkeep curve, section 4),
/// and `pool` (active/paused empire muster pool summary, or null).
fn head_json(v: &Viewer) -> (Json, Json, Json) {
    let g = v.g;
    let h = v.h;
    let commissions = if g.player_commission_civic(h).is_some() {
        let (used, cap) = (g.player_commissions(h), g.player_commission_cap(h));
        crate::jobj! { "used" => used, "cap" => cap, "text" => format!("Armies: {used} / {cap}"), "calc" => g.player_commission_cap_calc(h) }
    } else {
        Json::Null
    };
    let t = g.player_soldier_tally(h);
    let soldiers = crate::jobj! {
        "soldiers" => t.soldiers,
        "counted" => t.counted,
        "allowance" => t.allowance,
        "over" => t.over,
        "cost" => t.cost,
        "text" => format!("Soldiers: {} counted. Allowance: {}. Upkeep: +{} gold per turn.", t.counted, t.allowance, t.cost),
        "calc" => g.player_soldier_upkeep_calc(h),
    };
    (commissions, soldiers, pool_summary(v))
}

/// `muster {army}`: the Muster dialog of the human's land army `army` (docs/MUSTER.md, section
/// 10): its `name`, the `muster` fields ([`muster_json`]), `station` (its line while it musters,
/// else null), `by_type` (its units by type, `{type, count}`, in the order its units have) and
/// `options`: every soldier the city it stands in could train (the city screen's unit list, army
/// units only), `{type, turns, unit_turns, cost, places, class, class_room, refusal}`.
pub fn muster(v: &Viewer, a: ArmyId) -> Result<Json, crate::query::QueryErr> {
    use crate::query::QueryErr;
    let g = v.g;
    let army = g.armies.get(a).ok_or(QueryErr::Gone)?;
    if army.owner != v.h {
        return Err(QueryErr::NotOwner);
    }
    let mut by_type: Vec<(ffh_data::UnitType, i32)> = Vec::new();
    for u in g.army_units(a) {
        let t = g.units[u].unit_type;
        match by_type.iter_mut().find(|(k, _)| *k == t) {
            Some((_, n)) => *n += 1,
            None => by_type.push((t, 1)),
        }
    }
    let c = muster_where(v, a);
    let options: Vec<Json> = match c {
        Some(c) if army.domain == ArmyDomain::Land => g
            .d
            .units
            .keys()
            .filter(|&t| g.unit_type_is_army_unit(t) && g.city_offers_unit(c, t) && g.city_can_train(c, t, false, true, false, false))
            .map(|t| {
                let class = g.d.units[t].unit_class_type.map(Json::idx).unwrap_or(Json::Null);
                let refusal = g.army_muster_pick_refusal(a, t);
                crate::jobj! {
                    "type" => Json::idx(t),
                    "turns" => g.army_muster_turns(a, t),
                    "unit_turns" => g.army_muster_unit_turns(a, t),
                    "cost" => g.army_muster_unit_cost(a, t),
                    "places" => 1 + g.d.units[t].large as i32,
                    "class" => class,
                    "class_room" => g.army_muster_unit_class_room(a, t),
                    "training_source" => if refusal.is_none() { super::city::shared_training(v, c, t) } else { None },
                    "refusal" => refusal,
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut j = muster_json(v, a);
    j.set("army", a);
    j.set("name", army.name.as_str());
    j.set("station", if g.army_muster_city(a).is_some() { muster_station(v, a) } else { Json::Null });
    j.set("by_type", Json::Arr(by_type.into_iter().map(|(t, n)| crate::jobj! { "type" => Json::idx(t), "count" => n }).collect()));
    j.set("options", Json::Arr(options));
    Ok(j)
}

/// A fleet's wear (docs/NAVAL.md, 3.4): its ships' highest, in percent of strength lost.
fn fleet_wear(v: &Viewer, units: &[UnitId]) -> i32 {
    units.iter().map(|&u| v.g.unit_sea_wear_percent(u)).max().unwrap_or(0)
}

/// One army or fleet of the human's: name, units, where, whether it marches to a garrison
/// (disbanded), Upgrade all; `domain` (`land`, `sea`). A fleet has its standing order (`station`, [`station_view`]) and its `wear`. The Armies
/// screen's (`screen`) adds the army's squads.
fn army_json(v: &Viewer, a: ArmyId, screen: bool) -> Json {
    let g = v.g;
    let army = &g.armies[a];
    if army.domain == ArmyDomain::Sea {
        let mut j = fleet_json(v, a);
        if screen {
            disband_fields(v, a, &mut j);
        }
        return j;
    }
    let plot = g.army_plot(a);
    let units = g.army_units(a);
    let places = g.army_places(a);
    // Upgrade all: the units with an upgrade (given the gold) and its total price.
    let upgrades: Vec<(UnitId, ffh_data::UnitType)> = units.iter().filter_map(|&u| g.unit_best_upgrade(u, true).map(|t| (u, t))).collect();
    let mut j = crate::jobj! {
        "id" => a,
        "name" => army.name.as_str(),
        "group" => army.group,
        "units" => units,
        "places" => places,
        // Held in an invested city (docs/SIEGES.md): why it moves only to attack.
        "held" => siege_hold_text(g, a),
        "x" => plot.map(|p| g.map.xy(p).0),
        "y" => plot.map(|p| g.map.xy(p).1),
        "disband_to" => army.disband_to.filter(|&c| g.cities.contains(c)).map(|c| city_name(g, c)),
        "upgrades" => upgrades.len(),
        "upgrade_price" => upgrades.iter().map(|&(u, t)| g.unit_upgrade_price(u, t)).sum::<i32>(),
    };
    j.set("domain", "land");
    j.set("place", plot.map(|p| place_text(v, p)));
    // Military State (docs/MUSTER.md, section 5).
    j.set("commissioned", army.commissioned);
    if army.commissioned {
        j.set("commission_places", g.player_commission_places(army.owner));
        // The places the upkeep curve counts in it: not those of its units without upkeep.
        j.set("upkeep_places", g.army_units(a).into_iter().filter(|&u| !g.unit_has_no_upkeep(u)).map(|u| g.unit_squad_places(u)).sum::<i32>());
    }
    j.set("commission", commission_json(v, a));
    army_waypoint_fields(v, a, &mut j);
    // Its Raid order (docs/RAIDS.md, section 8): `kind` none or raid, its `text`.
    // Or its Escort of a caravan (docs/TRADE.md 4.4): `kind` escort, `route`, `slot`, `text`, `wait`.
    // Or its Muster order (docs/MUSTER.md): `kind` muster, `city`, `text`.
    let escort = crate::view::trade::escort_station(v, a);
    let station = if !escort.is_null() {
        escort
    } else if let Station::Muster(_) = army.station {
        muster_station(v, a)
    } else {
        crate::view::raids::station(v, a)
    };
    j.set("station", station);
    j.set("muster", muster_json(v, a));
    j.set("escort_caravans", crate::view::trade::escort_choices(v, a));
    if screen {
        disband_fields(v, a, &mut j);
        // Squads (docs/ENGAGEMENTS.md, "Squads"): the army's squads, for the squad board. A
        // commissioned army's is the one squad dealt now (`dealt`: its next battle's, read only;
        // docs/MUSTER.md, section 7).
        j.set("squads", plot.map_or(Json::Arr(Vec::new()), |p| crate::view::squads::plot_squads(v, p, Some(ffh_core::army::SquadBody::Army(a)))));
    }
    j
}

/// The Disband button of army or fleet `a` not yet disbanding: `disband_city`, the name of the city
/// its units would go to, or `disband_refusal`, why it cannot be disbanded.
fn disband_fields(v: &Viewer, a: ArmyId, j: &mut Json) {
    let g = v.g;
    if g.armies[a].disband_to.is_some() {
        return;
    }
    match g.army_disband_city(v.h, a) {
        Ok(c) => {
            j.set("disband_city", city_name(g, c));
        }
        Err(why) => {
            j.set("disband_refusal", why);
        }
    }
}

/// One fleet of the human's (docs/NAVAL.md, section 7): as [`army_json`], with its standing order
/// and wear.
fn fleet_json(v: &Viewer, a: ArmyId) -> Json {
    let g = v.g;
    let army = &g.armies[a];
    let plot = g.army_plot(a);
    let units = g.army_units(a);
    let upgrades: Vec<(UnitId, ffh_data::UnitType)> = units.iter().filter_map(|&u| g.unit_best_upgrade(u, true).map(|t| (u, t))).collect();
    let wear = fleet_wear(v, &units);
    let mut j = crate::jobj! {
        "id" => a,
        "name" => army.name.as_str(),
        "domain" => "sea",
        "group" => army.group,
        "units" => units,
        "x" => plot.map(|p| g.map.xy(p).0),
        "y" => plot.map(|p| g.map.xy(p).1),
        "station" => station_view(v, a),
        "escort_caravans" => crate::view::trade::escort_choices(v, a),
        "wear" => wear,
        "wear_text" => if wear > 0 { format!("Wear: -{wear}% strength. Enter a port to clear.") } else { "Wear: none.".to_string() },
        "sea" => plot.and_then(|q| g.map.plots[q].sea).map(|s| g.map.seas[s.idx()].name.clone()),
        "place" => plot.map(|p| place_text(v, p)),
        "disband_to" => army.disband_to.filter(|&c| g.cities.contains(c)).map(|c| city_name(g, c)),
        "upgrades" => upgrades.len(),
        "upgrade_price" => upgrades.iter().map(|&(u, t)| g.unit_upgrade_price(u, t)).sum::<i32>(),
    };
    army_waypoint_fields(v, a, &mut j);
    j
}

/// Waypoints (docs/ARMIES.md): army `a`'s `waypoint_cities` (the cities whose waypoint it is:
/// `{city, name}`), `waypoint_units` (the units on their way to it: ids) and `waypoint_places`
/// (where each of them is, in the same order: `near Kwythellar`, [`place_text`]).
fn army_waypoint_fields(v: &Viewer, a: ArmyId, j: &mut Json) {
    let g = v.g;
    let cities: Vec<Json> = g.army_waypoint_cities(a).into_iter().map(|c| crate::jobj! { "city" => c, "name" => city_name(g, c) }).collect();
    j.set("waypoint_cities", Json::Arr(cities));
    let units = g.army_waypoint_units(a);
    let places: Vec<Json> = units.iter().map(|&u| g.unit_plot_opt(u).map_or(Json::Null, |p| Json::from(place_text(v, p)))).collect();
    j.set("waypoint_units", Json::from(units));
    j.set("waypoint_places", Json::Arr(places));
}

/// A waypoint for the views: `kind` (`none`, `army`, `plot`), `army` (its id) or `x`, `y`, and
/// `name` ("the 2nd Army", "plot 14, 9"; null for none).
pub fn waypoint_json(g: &Game, wp: Option<Waypoint>) -> Json {
    match wp {
        None => crate::jobj! { "kind" => "none", "name" => Json::Null },
        Some(Waypoint::Army(a)) => crate::jobj! { "kind" => "army", "army" => a, "name" => g.waypoint_name(Waypoint::Army(a)) },
        Some(Waypoint::Plot(q)) => {
            let (x, y) = g.map.xy(q);
            crate::jobj! { "kind" => "plot", "x" => x, "y" => y, "name" => g.waypoint_name(Waypoint::Plot(q)) }
        }
    }
}

/// The city screen's waypoint of city `c` (null for another's city): the waypoint
/// ([`waypoint_json`]), `governed` (only the units of empire orders follow it) and `choices`, the
/// armies and fleets it may name now (`{army, name, fleet}`; a fleet for a coastal city only).
pub fn city_waypoint(v: &Viewer, c: CityId) -> Json {
    let g = v.g;
    if g.cities[c].owner != v.h {
        return Json::Null;
    }
    let choices: Vec<Json> = g.players[v.h]
        .armies
        .iter()
        .copied()
        .filter(|&a| g.armies.contains(a) && g.city_check_waypoint(v.h, c, Some(Waypoint::Army(a))).is_ok())
        .map(|a| crate::jobj! { "army" => a, "name" => g.armies[a].name.as_str(), "fleet" => g.army_is_fleet(a) })
        .collect();
    let mut j = waypoint_json(g, g.cities[c].waypoint);
    j.set("governed", g.city_is_governed(c));
    j.set("choices", Json::Arr(choices));
    j
}

/// The human's armies and fleets (formation order; each with its `domain`), as the view has them.
pub fn armies(v: &Viewer) -> Json {
    let g = v.g;
    Json::Arr(g.players[v.h].armies.iter().filter(|&&a| g.armies.contains(a)).map(|&a| army_json(v, a, false)).collect())
}

/// `armies`: the Military screen. The armies (as the view's, with their squads), each city's
/// garrison. Its Fleets section (docs/NAVAL.md, section 7): `fleets` (as the
/// armies, with their standing orders and wear), `seas` (the seas a fleet may be sent to patrol:
/// `{id, name}`, those in the human's range) and `escort_targets` (the armies and fleets a fleet
/// may escort: `{army, name, fleet}`).
pub fn screen(v: &Viewer) -> Json {
    let g = v.g;
    let h = v.h;
    let garrisons = g.players[h].cities.iter().map(|&c| {
        crate::jobj! {
            "city" => c,
            "name" => city_name(g, c),
            "governed" => g.city_is_governed(c),
            "units" => g.city_garrison_units(c),
            // Its guards (docs/SIEGES.md), their own entry beside the garrison.
            "guards" => g.city_guard_units(c),
            // Waypoints: the city's waypoint, and whether a fleet may be it (a coastal city).
            "waypoint" => waypoint_json(g, g.cities[c].waypoint),
            "port" => g.city_is_port(c),
        }
    });
    let live: Vec<ArmyId> = g.players[h].armies.iter().copied().filter(|&a| g.armies.contains(a)).collect();
    let seas: Vec<Json> = g.fleet_patrol_seas(h).into_iter().map(|s| crate::jobj! { "id" => s.idx(), "name" => g.map.seas[s.idx()].name.as_str() }).collect();
    let targets: Vec<Json> = live.iter().map(|&a| crate::jobj! { "army" => a, "name" => g.armies[a].name.as_str(), "fleet" => g.army_is_fleet(a) }).collect();
    let (commissions, soldiers, pool) = head_json(v);
    let mut land: Vec<ArmyId> = live.iter().copied().filter(|&a| !g.army_is_fleet(a)).collect();
    land.sort_by_key(|&a| (!g.armies[a].commissioned, std::cmp::Reverse(g.army_places(a)), a));
    crate::jobj! {
        "commissions" => commissions,
        "soldiers" => soldiers,
        "pool" => pool,
        "armies" => Json::Arr(land.into_iter().map(|a| army_json(v, a, true)).collect()),
        "fleets" => Json::Arr(live.iter().filter(|&&a| g.army_is_fleet(a)).map(|&a| army_json(v, a, true)).collect()),
        "seas" => Json::Arr(seas),
        "escort_targets" => Json::Arr(targets),
        "garrisons" => Json::Arr(garrisons.collect()),
        "recovering" => recovering_json(v),
        "fallen" => fallen_json(v),
    }
}

/// The human's heroes that died and will return (ffh_core::unit::fallen), the soonest first: the
/// name, the unit type, the turns left, the Wounds it will have, where it returns (`null`: no
/// city, for a ship no coastal one; it waits for one).
pub fn recovering_json(v: &Viewer) -> Json {
    let g = v.g;
    let turn = g.game_turn();
    let mut list: Vec<&ffh_core::unit::fallen::FallenUnit> = g.players[v.h].recovering.iter().collect();
    list.sort_by_key(|r| (r.returns, r.id));
    Json::Arr(
        list.into_iter()
            .map(|r| {
                crate::jobj! {
                    "name" => { let n = r.display_name(g.d); crate::names::text(g.d, &n).to_string() },
                    "type" => Json::idx(r.unit_type),
                    "level" => r.level,
                    "turns" => (r.returns - turn).max(0),
                    "wounds" => r.wounds + 1,
                    "ship" => g.d.units[r.unit_type].domain_type == Some(ffh_data::DomainType::DOMAIN_SEA),
                    "city" => g.player_hero_return_city(v.h, r.unit_type).map(|c| city_name(g, c)),
                }
            })
            .collect(),
    )
}

/// The human's other dead within Resurrection's reach (ffh_core::unit::fallen), the latest first:
/// the name, the unit type, its level, the turn it died and the turns it stays in reach.
pub fn fallen_json(v: &Viewer) -> Json {
    let g = v.g;
    let turn = g.game_turn();
    let reach = ffh_core::crusade::speed_turns(g, ffh_core::unit::fallen::RESURRECTION_TURNS);
    Json::Arr(
        g.players[v.h]
            .fallen
            .iter()
            .rev()
            // (One out of reach is kept only while a caster is already resurrecting it.)
            .filter(|r| turn - r.died <= reach)
            .map(|r| {
                crate::jobj! {
                    "name" => { let n = r.display_name(g.d); crate::names::text(g.d, &n).to_string() },
                    "type" => Json::idx(r.unit_type),
                    "level" => r.level,
                    "died" => r.died,
                    "turns" => (r.died + reach - turn).max(0),
                }
            })
            .collect(),
    )
}

/// The city screen's garrison: the units of city `c`'s garrison (unit ids).
pub fn garrison(v: &Viewer, c: CityId) -> Json {
    Json::from(v.g.city_garrison_units(c))
}
