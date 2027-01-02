//! The title screen's Debug menu (docs/HUMAN.md, "The Debug menu"): a battle between any two
//! squads, watched without a game ([`battle`], session op `debug_battle`), and a game that opens
//! with chosen situations under way ([`scenario`], session op `debug_game`). Nothing here is used
//! in ordinary play.

pub mod battle;
pub mod scenario;

use ffh_data::GameData;

use crate::json::Json;

/// What the Debug menu lists (the setup lists' `debug`): `places` (a side's most), `max_level` (a unit's), `units` (the
/// units of a battle), `grounds`, `situations` and `seals`.
pub fn lists(d: &GameData) -> Json {
    crate::jobj! {
        "places" => d.defines.engagement_squad_places,
        "max_level" => battle::MAX_LEVEL,
        "units" => battle::units_json(d),
        "grounds" => battle::grounds_json(),
        "situations" => scenario::situations_json(),
        "seals" => scenario::seals_json(d),
    }
}
