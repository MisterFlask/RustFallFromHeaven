//! The resources that speed a building up, as the production list and the tech inspector show them:
//! which are connected, and which are in the player's borders and not connected yet.

use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::view::Viewer;

/// The rows of building `b`: `[{bonus, percent, state}]`, `state` one of `connected`, `borders`,
/// `none`; empty when no resource speeds it up. For city `c` a resource counts as connected when
/// that city has it, else when any city of the player does.
pub fn building(v: &Viewer, b: BuildingType, c: Option<CityId>) -> Json {
    let g = v.g;
    let rows = g.d.buildings[b].bonus_production_modifier.iter_enumerated().filter(|&(_, &n)| n != 0).map(|(x, &n)| {
        let connected = c.map_or_else(|| g.player_has_bonus(v.h, x), |c| g.city_has_bonus(c, x));
        let state = if connected {
            "connected"
        } else if g.player_has_bonus_in_borders(v.h, x) {
            "borders"
        } else {
            "none"
        };
        crate::jobj! { "bonus" => Json::idx(x), "percent" => n, "state" => state }
    });
    Json::Arr(rows.collect())
}
