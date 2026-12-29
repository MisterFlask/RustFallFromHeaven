//! The `plan` query (docs/AI.md, "Orders from outside"): the grand plan the AI plays the human's
//! civilization by (`autoplay`), the orders `set_plan` gave it, and what it may be ordered to do.
//! For a script or a language model that sets the strategy and leaves the turns to the AI.

use ffh_ai::{grand_plan, situation};

use crate::json::Json;
use crate::view::{city_name, player_name, Viewer};

/// `route` and `step` as they stand; `target` (a team), `unit`, `goal` and `until` of a war;
/// `ordered` the parts held for `set_plan`; `ended` the turn the last order ended by itself, and
/// why. Then the choices: `routes` open now (the AI's first choice first), `steps`, `attackers`
/// (`turns` of research to each), `targets` (the civilizations met) and `cities` (the human's own).
///
/// The AI's own answers, with its own sight (`situation.rs`; it sees more than the human does), are a
/// target's `reachable` (an army has a way there now), `edge` (our strength in percent of its defence)
/// and `prizes` (its nearest cities the human knows: `take`, the percent chance that our whole army
/// next to it takes it in a turn), and a city's `lost` (the percent chance to lose it within 10 turns)
/// and `eta` (the turns to the nearest hostile stack). A city has its own `guards`, a `garrison` of
/// soldiers that stay, and an `army` that comes and goes; `ordered` is the garrison `set_plan` holds.
///
/// `units` are the human's own that fight (no guards), by type, with how many stand in its cities; a
/// target's `seen` are its units in sight now.
pub fn plan(v: &Viewer) -> Json {
    let (g, h) = (v.g, v.h);
    let plan = &g.players[h].grand_plan;
    let unit = |u: ffh_data::UnitType| crate::names::name(g.d, u).to_string();
    // (A vassal has no plan of its own: it is offered nothing.)
    let settled = !g.players[h].cities.is_empty() && !g.team_is_a_vassal(v.team);
    // The fighting units among `ids`, by type: how many, and how many of them in our cities.
    let by_type = |ids: &mut dyn Iterator<Item = ffh_core::ids::UnitId>| {
        let mut n = std::collections::BTreeMap::<ffh_data::UnitType, (i64, i64)>::new();
        for u in ids.filter(|&u| g.d.units[g.units[u].unit_type].fights() && !g.unit_is_city_guard(u)) {
            let e = n.entry(g.units[u].unit_type).or_default();
            e.0 += 1;
            e.1 += i64::from(g.unit_plot_opt(u).and_then(|q| g.map.plots[q].plot_city).is_some_and(|c| g.cities[c].owner == h));
        }
        n
    };
    let targets = g
        .civ_player_ids()
        .filter(|&q| g.players[q].alive && g.players[q].team != v.team && v.player_met(q))
        .map(|q| {
            let t = g.players[q].team;
            crate::jobj! {
                "team" => t,
                "player" => q,
                "name" => player_name(g, q),
                "at_war" => g.at_war(v.team, t),
                "reachable" => settled && ffh_ai::diplomacy::can_reach(g, h, t),
                "can_declare" => g.team_can_declare_war(v.team, t),
                "edge" => settled.then(|| situation::edge(g, h, t)),
                "prizes" => Json::Arr(if settled { situation::prizes(g, h, t) } else { Vec::new() }.into_iter().filter(|x| v.city_revealed(x.city)).map(|x| crate::jobj! { "name" => city_name(g, x.city), "defenders" => x.defenders, "take" => x.take }).collect()),
                "seen" => Json::Arr(by_type(&mut g.players[q].units.iter().copied().filter(|&u| v.unit_visible(u))).into_iter().map(|(u, (n, _))| crate::jobj! { "unit" => unit(u), "count" => n }).collect()),
                "cities_known" => g.players[q].cities.iter().filter(|&&c| v.city_revealed(c)).count(),
            }
        })
        .collect();
    let routes = if settled { grand_plan::open_routes(g, h) } else { Vec::new() };
    let attackers = if settled { grand_plan::attackers(g, h) } else { Vec::new() };
    let ordered = |c| plan.order.garrison.iter().find(|x| x.0 == c).map(|x| x.1);
    let cities = if settled { situation::cities(g, h) } else { Vec::new() };
    let cities = cities
        .into_iter()
        .map(|x| {
            let city = &g.cities[x.city];
            crate::jobj! {
                "id" => x.city,
                "name" => city_name(g, x.city),
                "population" => city.population,
                "guards" => x.guards,
                "garrison" => x.garrison,
                "army" => x.army,
                "ordered" => ordered(x.city),
                "lost" => x.lost,
                "eta" => x.eta,
            }
        })
        .collect();
    crate::jobj! {
        "turn" => g.game_turn(),
        "route" => grand_plan::route_name(plan.route),
        "step" => grand_plan::step_name(plan.step),
        "target" => plan.target,
        "unit" => plan.unit.map(unit),
        "goal" => plan.goal,
        "until" => plan.until,
        "at_war" => plan.at_war,
        "ordered" => crate::jobj! {
            "route" => plan.order.route.map(grand_plan::route_name),
            "step" => plan.order.step.map(grand_plan::step_name),
        },
        "ended" => plan.order_ended.as_ref().map(|(turn, why)| crate::jobj! { "turn" => *turn, "why" => why.clone() }),
        "routes" => Json::Arr(routes.into_iter().map(|r| Json::from(grand_plan::route_name(r))).collect()),
        "steps" => if settled { crate::jarr!["build_up", "expand", "spike", "secure"] } else { Json::Arr(Vec::new()) },
        "attackers" => Json::Arr(attackers.into_iter().map(|(u, turns)| crate::jobj! { "unit" => unit(u), "turns" => turns }).collect()),
        "targets" => Json::Arr(targets),
        "cities" => Json::Arr(cities),
        "units" => Json::Arr(by_type(&mut g.players[h].units.iter().copied()).into_iter().map(|(u, (n, home))| crate::jobj! { "unit" => unit(u), "count" => n, "in_cities" => home }).collect()),
    }
}
