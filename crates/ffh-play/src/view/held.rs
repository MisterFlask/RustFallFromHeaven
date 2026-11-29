//! Held cities (docs/VASSALS.md, sections 5 and 5.9): what the screens show of a city held for a
//! vassal. The banner's label, the hover's and the panels' lines, the city screen's, the Cities
//! list's mark and Foreign affairs' line per old owner. Rules text, bare (CLAUDE.md, "Rules text
//! and tooltips"); the keyword's reminder (`KEYWORD_HELD`) is sent beside it, never inside it.

use std::collections::BTreeMap;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::view::{city_name, Viewer};

/// The banner's label and the Cities list's mark.
pub const LABEL: &str = "Held";

/// The adjective (`Bannor`) and the short name (`Bannor`) of player `o`'s civilization.
fn civ_names(g: &Game, o: PlayerId) -> (String, String) {
    let d = g.d;
    match g.player_get_civilization_type(o) {
        Some(civ) => (d.text.name(&d.civilizations[civ].adjective_key).to_string(), d.text.name(&d.civilizations[civ].short_description_key).to_string()),
        None => (String::new(), String::new()),
    }
}

/// `Held for a Bannor vassal` (null when `c` is not held).
pub fn held_for(g: &Game, c: CityId) -> Option<String> {
    let (o, _) = g.city_held_for(c)?;
    Some(format!("Held for a {} vassal", civ_names(g, o).0))
}

/// When held city `c` passes: `Passes when the war with the Bannor ends.` while the war is on,
/// `Passes at the end of your turn.` once it is over (the hand-over is the holder's turn step).
/// `n`: the cities the line is about (`Pass` for more than one).
fn passes(g: &Game, c: CityId, n: usize) -> String {
    let verb = if n > 1 { "Pass" } else { "Passes" };
    let Some((o, _)) = g.city_held_for(c) else { return String::new() };
    if g.city_held_war_on(c) {
        format!("{verb} when the war with the {} ends.", civ_names(g, o).1)
    } else {
        format!("{verb} at the end of your turn.")
    }
}

/// The keyword's reminders (`[{key, name, text, with}]`).
pub fn reminders(g: &Game) -> Json {
    crate::view::keywords::reminders(g.d, g.d.ty::<KeywordType>("KEYWORD_HELD"))
}

/// The `held` field of city `c` in the view's `cities` and in the city query: `{label: "Held",
/// text: "Held for a Bannor vassal", passes: "Passes when the war with the Bannor ends.",
/// reminders}`; null when it is not held.
pub fn city(v: &Viewer, c: CityId) -> Json {
    let g = v.g;
    let Some(text) = held_for(g, c) else { return Json::Null };
    crate::jobj! {
        "label" => LABEL,
        "text" => text,
        "passes" => passes(g, c, 1),
        "reminders" => reminders(g),
    }
}

/// Foreign affairs' lines (the place vassals are listed): one per old owner of the human's held
/// cities, in player order: `Held for a Bannor vassal: Vallus, Thariss. Pass when the war with
/// the Bannor ends.`
pub fn lines(v: &Viewer) -> Json {
    let g = v.g;
    let mut by_owner: BTreeMap<PlayerId, Vec<CityId>> = BTreeMap::new();
    for &c in &g.players[v.h].cities {
        if let Some((o, _)) = g.city_held_for(c) {
            by_owner.entry(o).or_default().push(c);
        }
    }
    Json::Arr(
        by_owner
            .values()
            .map(|cities| {
                let names: Vec<String> = cities.iter().map(|&c| city_name(g, c)).collect();
                let head = held_for(g, cities[0]).unwrap_or_default();
                Json::from(format!("{head}: {}. {}", names.join(", "), passes(g, cities[0], cities.len())))
            })
            .collect(),
    )
}
