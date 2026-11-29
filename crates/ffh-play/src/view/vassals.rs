//! Forming a vassal of the human's own cities (docs/VASSALS.md, section 4): the `form_vassal`
//! query (the picker: the human's cities, the ruler, the effect, the refusal) and the texts the
//! `form_vassal` command answers with. Rules text, bare (CLAUDE.md, "Rules text and tooltips").

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::player::turn::FormVassalRefusal;

use crate::json::Json;
use crate::view::{city_name, Viewer};

/// The picker's title and the button's label.
pub const TITLE: &str = "Form a vassal";
pub const BUTTON: &str = "Form vassal";
/// What forming does.
pub const EFFECT: &str = "Effect: these cities and the units in them pass to a new civilization. It is your vassal for the rest of the game.";

/// The player-facing reason for refusal `r`.
pub fn refusal_text(g: &Game, r: FormVassalRefusal) -> String {
    match r {
        FormVassalRefusal::Off => "Vassals are switched off in this game.".to_string(),
        FormVassalRefusal::AVassal => "A vassal cannot form a vassal.".to_string(),
        FormVassalRefusal::TooFew => format!("Needs at least {} cities.", g.d.defines.vassal_min_cities),
        FormVassalRefusal::NoCapital => "Needs a capital.".to_string(),
        FormVassalRefusal::Capital => "The capital cannot be given.".to_string(),
        FormVassalRefusal::NoLeader => "No leader is free to rule it.".to_string(),
    }
}

/// The capitulation item's text (docs/VASSALS.md, 5.4) when `capitulator`'s capitulation to
/// `master`'s team would pass it whole to a puppet of its civilization, as `viewer` reads it: the
/// master's side `Capitulation: their cities pass to Sabathiel of the Bannor, your vassal.`, the
/// capitulator `Capitulation: your cities pass to Sabathiel of the Bannor. Your game ends.`;
/// `None` when it would make a vassal as before (or `viewer` is neither).
pub fn capitulation_text(g: &Game, capitulator: PlayerId, master: PlayerId, viewer: PlayerId) -> Option<String> {
    let mt = g.players[master].team;
    let puppet = g.player_capitulation_puppet(capitulator, mt)?;
    let (name, civ) = (g.player_get_name(puppet), g.player_get_civilization_short_description(puppet));
    if g.players[viewer].team == mt {
        Some(format!("Capitulation: their cities pass to {name} of the {civ}, your vassal."))
    } else if viewer == capitulator {
        Some(format!("Capitulation: your cities pass to {name} of the {civ}. Your game ends."))
    } else {
        None
    }
}

/// Why `cities` is not a list the rule can be asked about for `h` (an invalid request, not a
/// refusal): a city that is gone or not `h`'s, or one listed twice.
pub fn check_cities(g: &Game, h: PlayerId, cities: &[CityId]) -> Result<(), String> {
    for (i, &c) in cities.iter().enumerate() {
        match g.cities.get(c) {
            None => return Err(format!("city {} does not exist", c.0)),
            Some(city) if city.owner != h => return Err(format!("city {} is not yours", c.0)),
            Some(_) => {}
        }
        if cities[..i].contains(&c) {
            return Err(format!("city {} is listed twice", c.0));
        }
    }
    Ok(())
}

/// The confirmation's question for `n` cities.
pub fn confirm_text(n: usize) -> String {
    format!("Form a vassal of {n} cities? This cannot be undone.")
}

/// `form_vassal {cities}`: the picker for the human, with `cities` chosen. `cities`: each of the
/// human's cities (`id`, `name`, `capital`, `chosen`, and `disabled`: why it cannot be chosen, the
/// capital's); `chosen_line` (`Cities chosen: 2. Needs at least 3.`, or `Cities chosen: 3.`);
/// `ruler` (`Ruler: Sabathiel, Bannor.`, null without a free leader); `effect`; `refusal` (the
/// rule's first failing reason, null when it would form); `confirm` (the question asked before
/// it is done); `title` and `button`.
pub fn form_vassal(v: &Viewer, chosen: &[CityId]) -> Result<Json, crate::query::QueryErr> {
    let g = v.g;
    let d = g.d;
    check_cities(g, v.h, chosen).map_err(crate::query::invalid)?;
    let capital = g.player_get_capital_city(v.h);
    let capital_why = refusal_text(g, FormVassalRefusal::Capital);
    let cities: Vec<Json> = g.players[v.h]
        .cities
        .iter()
        .map(|&c| {
            let is_capital = Some(c) == capital;
            crate::jobj! {
                "id" => c,
                "name" => city_name(g, c),
                "capital" => is_capital,
                "chosen" => chosen.contains(&c),
                "disabled" => is_capital.then(|| capital_why.clone()),
            }
        })
        .collect();
    let min = d.defines.vassal_min_cities.max(0) as usize;
    let chosen_line = if chosen.len() < min { format!("Cities chosen: {}. Needs at least {min}.", chosen.len()) } else { format!("Cities chosen: {}.", chosen.len()) };
    let ruler = g.player_preview_vassal_leader(v.h).map(|(civ, leader)| {
        format!("Ruler: {}, {}.", d.text.name(&d.leader_heads[leader].base.description), d.text.name(&d.civilizations[civ].short_description_key))
    });
    let refusal = g.player_form_vassal_refusal(v.h, chosen).map(|r| refusal_text(g, r));
    Ok(crate::jobj! {
        "title" => TITLE,
        "cities" => Json::Arr(cities),
        "chosen_line" => chosen_line,
        "ruler" => ruler,
        "effect" => EFFECT,
        "refusal" => refusal,
        "confirm" => confirm_text(chosen.len()),
        "button" => BUTTON,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every refusal's text, bare, the number from the define.
    #[test]
    fn each_refusal_has_its_text() {
        let d = ffh_data::global();
        let g = Game::new(d, ffh_core::setup::GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 1));
        assert_eq!(d.defines.vassal_min_cities, 3);
        let texts: Vec<String> = [
            FormVassalRefusal::Off,
            FormVassalRefusal::AVassal,
            FormVassalRefusal::TooFew,
            FormVassalRefusal::NoCapital,
            FormVassalRefusal::Capital,
            FormVassalRefusal::NoLeader,
        ]
        .into_iter()
        .map(|r| refusal_text(&g, r))
        .collect();
        assert_eq!(
            texts,
            [
                "Vassals are switched off in this game.",
                "A vassal cannot form a vassal.",
                "Needs at least 3 cities.",
                "Needs a capital.",
                "The capital cannot be given.",
                "No leader is free to rule it.",
            ]
        );
        assert_eq!(confirm_text(3), "Form a vassal of 3 cities? This cannot be undone.");
    }
}
