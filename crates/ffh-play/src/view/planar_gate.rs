//! The Planar Gate of the city screen (the rules: ffh-core's `ffh::planar_gate`).

use ffh_core::ffh::planar_gate::{GateRefusal, PLANAR_GATE_SUMMONS};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::view::Viewer;

/// Why a gate cannot call a creature, as the player reads it.
pub fn refusal_text(g: &Game, why: GateRefusal) -> String {
    match why {
        GateRefusal::NoGate => "This city has no Planar Gate.".to_string(),
        GateRefusal::NotACreature => "Planar Gates do not call this unit.".to_string(),
        GateRefusal::Building(b) => format!("Requires {}", g.d.text.name(&g.d.buildings[b].base.description)),
    }
}

/// City `c`'s gate, for its owner: `creature` (what it calls), `charge`, `cost`, `rate`, `turns`
/// (0: full, waiting for room), `creatures` and `limit` (the owner's, over all its gates), `calc`,
/// and `options`: every creature with its cost, turns, and `why` it is locked. Null without a gate.
pub fn city(v: &Viewer, c: CityId) -> Json {
    let g = v.g;
    let owner = g.cities[c].owner;
    if (owner != v.h && !v.reveal) || !g.city_has_planar_gate(c) {
        return Json::Null;
    }
    let creature = g.city_gate_creature(c);
    let (charge, cost) = (g.cities[c].planar_gate.charge, g.d.units[creature].gate_charge);
    let (creatures, limit) = (g.player_gate_creatures(owner), g.player_gate_creature_limit(owner));
    let options: Vec<Json> = PLANAR_GATE_SUMMONS
        .iter()
        .map(|&(_, _, name)| {
            let unit = g.d.t::<UnitType>(name);
            crate::jobj! {
                "unit" => Json::idx(unit),
                "cost" => g.d.units[unit].gate_charge,
                "turns" => g.city_gate_turns(c, unit),
                "why" => g.city_gate_creature_refusal(c, unit).map(|r| refusal_text(g, r)),
            }
        })
        .collect();
    crate::jobj! {
        "creature" => Json::idx(creature),
        "charge" => charge.min(cost),
        "cost" => cost,
        "rate" => g.planar_gate_rate(owner),
        "turns" => if charge >= cost && creatures >= limit { 0 } else { g.city_gate_turns(c, creature) },
        "creatures" => creatures,
        "limit" => limit,
        "calc" => Json::Arr(g.city_gate_calc(c).into_iter().map(Json::from).collect()),
        "options" => Json::Arr(options),
    }
}
