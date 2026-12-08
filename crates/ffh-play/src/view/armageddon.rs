//! The Armageddon ending in the views (docs/ARMAGEDDON_ENDING.md): the counter tooltip's part
//! ([`ending_json`]: the timer, the lifeboats and who holds them, how the human can win) and a
//! city's ([`city_json`]: its lifeboat line and the razing of one's own city).

use ffh_core::armageddon::{LifeboatKind, RazeOwnRefusal, ARMAGEDDON_COUNTER, HYBOREM_COUNTER};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::names;
use crate::view::Viewer;

/// What made a lifeboat, as its label: `Carcosa`, the wonder's name, `Most legendary city`.
fn kind_label(g: &Game, kind: LifeboatKind, building: Option<BuildingType>) -> String {
    match (kind, building) {
        (LifeboatKind::Carcosa, _) => "Carcosa".to_string(),
        (LifeboatKind::Wonder, Some(b)) => names::display(g.d, b).to_string(),
        (LifeboatKind::Wonder, None) => "Wonder".to_string(),
        (LifeboatKind::Legendary, _) => "Most legendary city".to_string(),
    }
}

fn turns(n: i32) -> String {
    format!("{n} turn{}", if n == 1 { "" } else { "s" })
}

/// How player `p` can win the ending, one line.
pub fn sides_text(g: &Game, p: PlayerId) -> String {
    if g.team_is_a_vassal(g.players[p].team) {
        return "You are a vassal: you cannot win.".to_string();
    }
    let s = g.player_sides(p);
    match (s.mortal, s.demonic) {
        (true, true) => "You win by holding a lifeboat when the timer runs out, or when every lifeboat is razed.",
        (true, false) => "You win by holding a lifeboat when the timer runs out.",
        (false, true) => "You win when every lifeboat is razed. Holding one does not win.",
        (false, false) => "You cannot win.",
    }
    .to_string()
}

/// The ending for the counter's tooltip (`me.doom.ending`): `began`, `turns_left` and `timer`
/// (null before 100), `lines` (the state in order: the timer or what is to come), `lifeboats`
/// (each `{kind, city, x, y, holder, razed, note}`: every site made so far; before 100 they are
/// sites, not lifeboats yet), `you` (how the human wins), `reminders` (Armageddon, Lifeboat).
pub fn ending_json(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let a = &g.armageddon;
    let mut lines: Vec<String> = Vec::new();
    match g.armageddon_turns_left() {
        Some(left) => {
            lines.push(format!("Armageddon: the world ends in {}.", turns(left)));
            let standing = g.lifeboats_standing().len();
            lines.push(format!("Lifeboats standing: {standing}."));
        }
        None => {
            lines.push(format!("At {ARMAGEDDON_COUNTER}: Armageddon begins, for {}.", turns(g.armageddon_timer_turns())));
            if !a.hyborem_done && !g.is_option(GameOptionType::GAMEOPTION_NO_HYBOREM_OR_BASIUM) {
                lines.push(format!("At {HYBOREM_COUNTER}: Hyborem is summoned, if nobody has summoned him."));
            }
            if g.max_turns() > 0 {
                let limit = g.game_turn() - g.elapsed_game_turns + g.max_turns();
                lines.push(format!("Turn limit: turn {limit}. Without Armageddon, the Elohim win; with no Elohim, the highest score."));
            }
        }
    }
    let protected = g.carcosa_protected_turns();
    let lifeboats = a.lifeboats.iter().map(|l| {
        let (x, y) = g.map.xy(l.plot);
        let city = g.map.plots[l.plot].plot_city.filter(|&c| g.cities.contains(c) && !l.razed);
        let holder = match city {
            Some(c) if g.player_is_barbarian(g.cities[c].owner) => "Neutral garrison".to_string(),
            Some(c) => {
                let owner = g.cities[c].owner;
                let team = g.players[owner].team;
                match g.team_master(team) {
                    Some(m) => format!("{} (vassal of {})", crate::view::player_name(g, owner), crate::view::reasons::team_name(g, m)),
                    None => crate::view::player_name(g, owner),
                }
            }
            None => String::new(),
        };
        let note = if l.kind == LifeboatKind::Carcosa && !l.razed && protected > 0 { format!("Cannot be razed for {}.", turns(protected)) } else { String::new() };
        crate::jobj! {
            "kind" => kind_label(g, l.kind, l.building),
            "city" => city.map(|c| crate::view::city_name(g, c)),
            "x" => x,
            "y" => y,
            "holder" => holder,
            "razed" => l.razed,
            "note" => note,
        }
    });
    let reminders = crate::view::keywords::reminders(d, ["KEYWORD_ARMAGEDDON", "KEYWORD_LIFEBOAT"].map(|k| d.t::<KeywordType>(k)));
    crate::jobj! {
        "began" => g.armageddon_began(),
        "turns_left" => g.armageddon_turns_left(),
        "timer" => a.began.map(|_| a.timer),
        "lines" => Json::Arr(lines.into_iter().map(Json::from).collect()),
        "lifeboats" => Json::Arr(lifeboats.collect()),
        "you" => sides_text(g, v.h),
        "reminders" => reminders,
    }
}

/// Why the human cannot raze its own city, as the button's tooltip says it.
pub fn raze_own_refusal_text(r: RazeOwnRefusal) -> String {
    match r {
        RazeOwnRefusal::NotOwner => "Not your city.".to_string(),
        RazeOwnRefusal::NotDemonic => "Only the Infernals, the Scorched Host, the Sheaim, and a civilization of Hyborem's Contract raze their own cities.".to_string(),
        RazeOwnRefusal::NoCityRazing => "City razing is off in this game.".to_string(),
        RazeOwnRefusal::LastCity => "Your last city cannot be razed.".to_string(),
        RazeOwnRefusal::CarcosaProtected(n) => format!("Carcosa cannot be razed for {}.", turns(n)),
    }
}

/// A city's part of the ending (the city query's `ending`): `lifeboat` (its line when it is a
/// lifeboat or a lifeboat site, else null) and, for a city of the human's whose civilization
/// razes its own, `raze` (`{enabled, why}`); null when it has neither.
pub fn city_json(v: &Viewer, c: CityId) -> Json {
    let g = v.g;
    let plot = g.city_plot(c);
    let site = g.armageddon.lifeboats.iter().find(|l| !l.razed && l.plot == plot);
    let lifeboat = site.map(|l| {
        let label = kind_label(g, l.kind, l.building);
        if g.armageddon_began() {
            let protected = if l.kind == LifeboatKind::Carcosa && g.carcosa_protected_turns() > 0 { format!(" Cannot be razed for {}.", turns(g.carcosa_protected_turns())) } else { String::new() };
            format!("Lifeboat ({label}).{protected}")
        } else {
            format!("Lifeboat at {ARMAGEDDON_COUNTER} ({label}).")
        }
    });
    let owner = g.cities[c].owner;
    let raze = (owner == v.h && g.player_sides(v.h).demonic).then(|| {
        let refusal = g.player_raze_own_refusal(v.h, c);
        crate::jobj! { "enabled" => refusal.is_none(), "why" => refusal.map(raze_own_refusal_text) }
    });
    if lifeboat.is_none() && raze.is_none() {
        return Json::Null;
    }
    crate::jobj! { "lifeboat" => lifeboat, "raze" => raze }
}
