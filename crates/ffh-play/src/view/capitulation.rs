//! Forced capitulation on screen (docs/VASSALS.md, section 7; ffh_core::capitulation): Foreign
//! affairs' line on an enemy's capital, `Demand capitulation` with its refusal and question, the map's
//! mark on that capital ([`city`]), and the prompt once the demand is due ([`due`]).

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
    (g.team_capitulation_bar(them, us) == Some(CapitulationBar::Tech)).then(|| needs_tech(g))
}

fn needs_tech(g: &Game) -> String {
    let tech = g.d.techs.keys().find(|&t| g.d.techs[t].vassal_state_trading);
    format!("Needs {}.", tech.map_or_else(|| "a technology".into(), |t| crate::names::display(g.d, t)))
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

/// The view's `hold` of city `c` (docs/VASSALS.md, section 7), for the map's marks: `{team, state,
/// turns, need, title, lines, calc}`, null for a city no hold of which makes anyone capitulate.
/// `state`: `held`, `paused` (held, and invested) or `due` for an enemy's capital the human's side
/// holds; `target` for one it does not, and for the capital of a civilization it is not in a war of
/// conquest with.
pub fn city(g: &Game, h: PlayerId, c: CityId) -> Json {
    let us = g.players[h].team;
    let plot = g.city_plot(c);
    // (One city may be two enemies' capital of the war: the hold nearest its end.)
    let war = g
        .civ_team_ids()
        .filter_map(|t| hold(g, us, t).filter(|x| x.plot == plot).map(|x| (t, x)))
        .min_by_key(|&(t, x)| (!g.team_capitulation_due(t, us), x.need - x.turns));
    let owner = g.city_team(c);
    let (t, state, turns, need, mut lines) = match war {
        Some((t, hd)) => {
            let turns = hd.turns.min(hd.need);
            let held = format!("Held: {turns} of {} turns.", hd.need);
            let (state, lines) = match hd.city {
                None => ("target", vec![format!("Hold it {} turns to force their capitulation.", hd.need)]),
                Some(_) if g.team_capitulation_due(t, us) => ("due", vec![held, "They must capitulate if you demand it.".into()]),
                Some(_) if hd.paused => ("paused", vec![held, "Paused while invested.".into()]),
                Some(_) => ("held", vec![held, format!("At {} turns you can force their capitulation.", hd.need)]),
            };
            (t, state, turns, hd.need, lines)
        }
        None => {
            let capital = g.team_leader_player(owner).and_then(|p| g.player_get_capital_city(p)) == Some(c);
            let can = matches!(g.team_capitulation_bar_in_war(owner, us), None | Some(CapitulationBar::Tech));
            if owner == us || !capital || g.team_at_full_war(owner, us) || !can {
                return Json::Null;
            }
            let need = g.team_capitulation_need(owner);
            (owner, "target", 0, need, vec![format!("In a war of conquest, hold it {need} turns to force their capitulation.")])
        }
    };
    if g.team_capitulation_bar_in_war(t, us) == Some(CapitulationBar::Tech) {
        lines.push(needs_tech(g));
    }
    if !g.is_option(ffh_data::GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER) {
        lines.push("Only before the Armageddon Counter reaches 100.".into());
    }
    let when = if owner == t && g.city_is_capital(c) { "" } else { " when the war began" };
    let title = g.team_leader_player(t).map(|p| format!("Capital of the {}{when}", g.player_get_civilization_short_description(p)));
    crate::jobj! {
        "team" => t, "state" => state, "turns" => turns, "need" => need, "title" => title,
        "lines" => Json::Arr(lines.into_iter().map(Json::from).collect()),
        "calc" => Json::Arr(g.team_capitulation_need_calc(t).into_iter().map(Json::from).collect()),
    }
}

/// A capitulation the human can demand now ([`crate::decision::Pending::capitulations`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub team: TeamId,
    /// The capital held.
    pub city: CityId,
    /// `You hold Vallus, the capital of the Bannor. They must capitulate if you demand it.`
    pub text: String,
    /// What the capitulation does ([`question`]).
    pub lines: Vec<String>,
}

/// The capitulations `h` can demand now, by team.
pub fn due(g: &Game, h: PlayerId) -> Vec<Due> {
    let us = g.players[h].team;
    g.civ_team_ids()
        .filter(|&t| g.team_capitulation_due(t, us))
        .filter_map(|t| {
            let city = g.team_capital_hold(t, us)?.city?;
            let civ = g.player_get_civilization_short_description(g.team_leader_player(t)?);
            let text = format!("You hold {}, the capital of the {civ}. They must capitulate if you demand it.", crate::view::city_name(g, city));
            Some(Due { team: t, city, text, lines: question(g, h, t) })
        })
        .collect()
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
