//! The `plan` query (docs/AI.md, "Orders from outside"): the grand plan the AI plays the human's
//! civilization by (`autoplay`), the orders `set_plan` gave it, and what it may be ordered to do.
//! For a script or a language model that sets the strategy and leaves the turns to the AI.

use ffh_ai::grand_plan;

use crate::json::Json;
use crate::view::{player_name, Viewer};

/// `route` and `step` as they stand; `target` (a team), `unit`, `goal` and `until` of a war;
/// `ordered` the parts held for `set_plan`; `ended` the turn the last order ended by itself, and
/// why. Then the choices: `routes` open now (the AI's first choice first), `steps`, `attackers`
/// (`turns` of research to each) and `targets`: the civilizations met, as the human knows them, but
/// for `reachable`, which is the AI's own answer (an army has a way there now).
pub fn plan(v: &Viewer) -> Json {
    let (g, h) = (v.g, v.h);
    let plan = &g.players[h].grand_plan;
    let unit = |u: ffh_data::UnitType| crate::names::name(g.d, u).to_string();
    // (A vassal has no plan of its own: it is offered nothing.)
    let settled = !g.players[h].cities.is_empty() && !g.team_is_a_vassal(v.team);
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
                "cities_known" => g.players[q].cities.iter().filter(|&&c| v.city_revealed(c)).count(),
            }
        })
        .collect();
    let routes = if settled { grand_plan::open_routes(g, h) } else { Vec::new() };
    let attackers = if settled { grand_plan::attackers(g, h) } else { Vec::new() };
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
    }
}
