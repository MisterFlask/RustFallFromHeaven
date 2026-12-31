//! Forced capitulation on screen (docs/VASSALS.md, section 7; ffh_core::capitulation): Foreign
//! affairs' line on an enemy's capital, and `Demand capitulation` with its refusal and question.

use ffh_core::capitulation::{CapitalHold, CapitulationBar};
use ffh_core::game::Game;
use ffh_core::ids::*;

use crate::json::Json;

/// The hold the human's team `us` has, or could have, of `them`'s capital: none where a hold does
/// nothing (but for want of the technology), nor of a capital neither held nor revealed.
fn hold(g: &Game, us: TeamId, them: TeamId) -> Option<CapitalHold> {
    let h = g.team_capital_hold(them, us)?;
    let can = matches!(g.team_capitulation_bar(them, us), None | Some(CapitulationBar::Tech));
    (can && g.map.plots[h.plot].plot_city.is_some() && (h.city.is_some() || g.map.plots[h.plot].revealed[us])).then_some(h)
}

/// `Needs Code of Laws.` while `us` lacks it.
fn needs(g: &Game, us: TeamId, them: TeamId) -> Option<String> {
    (g.team_capitulation_bar(them, us) == Some(CapitulationBar::Tech)).then(|| {
        let tech = g.d.techs.keys().find(|&t| g.d.techs[t].vassal_state_trading);
        format!("Needs {}.", tech.map_or_else(|| "a technology".into(), |t| crate::names::display(g.d, t)))
    })
}

/// `Their capital: Vallus. Hold it 9 turns to demand capitulation.`; held: `Their capital: Vallus.
/// Held: 3 of 9 turns.`, and `Paused while invested.`; without the technology, `Needs Code of
/// Laws.`
pub fn line(g: &Game, us: TeamId, them: TeamId) -> Option<String> {
    let h = hold(g, us, them)?;
    let name = crate::view::city_name(g, g.map.plots[h.plot].plot_city?);
    let mut s = match h.city {
        None => format!("Their capital: {name}. Hold it {} turns to demand capitulation.", h.need),
        Some(_) => format!("Their capital: {name}. Held: {} of {} turns.", h.turns.min(h.need), h.need),
    };
    if h.paused {
        s.push_str(" Paused while invested.");
    }
    if let Some(n) = needs(g, us, them) {
        s.push(' ');
        s.push_str(&n);
    }
    Some(s)
}

/// Why the human's team `us` cannot demand team `t`'s capitulation; `None`: it can.
pub fn refusal(g: &Game, us: TeamId, t: TeamId) -> Option<String> {
    if g.team_capitulation_due(t, us) {
        return None;
    }
    Some(match (hold(g, us, t), needs(g, us, t)) {
        (Some(h), Some(n)) if h.city.is_some() => n,
        (Some(h), _) if h.city.is_some() => format!("Held: {} of {} turns.", h.turns.min(h.need), h.need),
        _ => "You do not hold their capital.".to_string(),
    })
}

/// The question's lines: what the capitulation does.
fn question(g: &Game, h: PlayerId, t: TeamId) -> Vec<String> {
    let Some(p) = g.team_leader_player(t) else { return Vec::new() };
    let mut v = match g.player_capitulation_puppet(p, g.players[h].team) {
        Some(q) => vec![format!("Their cities pass to {} of the {}, your vassal.", g.player_get_name(q), g.player_get_civilization_short_description(q))],
        None => vec![format!("The {} become your vassal.", g.player_get_civilization_short_description(p)), crate::command::VASSAL_PERMANENT.to_string()],
    };
    v.push("The war ends.".to_string());
    v
}

/// Foreign affairs' `capitulation` of the row of team `t`: `{text, calc, demand}`, null when there
/// is nothing to show ([`line`]). `demand`: `{enabled, why, lines}` while the human's side holds the
/// capital, else null.
pub fn relation(g: &Game, h: PlayerId, t: TeamId) -> Json {
    let us = g.players[h].team;
    let (Some(text), Some(hd)) = (line(g, us, t), hold(g, us, t)) else { return Json::Null };
    let demand = if hd.city.is_none() {
        Json::Null
    } else {
        let why = refusal(g, us, t);
        crate::jobj! { "enabled" => why.is_none(), "why" => why, "lines" => Json::Arr(question(g, h, t).into_iter().map(Json::from).collect()) }
    };
    crate::jobj! { "text" => text, "calc" => Json::Arr(g.team_capitulation_need_calc(t).into_iter().map(Json::from).collect()), "demand" => demand }
}
