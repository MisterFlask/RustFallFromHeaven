//! Casus belli and a war's standing as the human sees them (`ffh_core::casus_belli`; docs/RAIDS.md,
//! section 14; the protocol in docs/HUMAN.md, "Casus belli"): Foreign affairs' row (the casus
//! belli held either way, the standing in a war of conquest), the lines of every question that
//! declares a war of conquest, the raid declaration's lines, the line of a war declared on the
//! human, the text view's. Every text is bare (CLAUDE.md, "Rules text and tooltips"); the rule
//! itself is the keyword `Casus belli`'s reminder (`KEYWORD_CASUS_BELLI`), and the percents come
//! from the rules (`team_war_weariness_percent`, `WAR_WEARINESS_JUSTIFIED_PERCENT`).

use ffh_core::casus_belli::{CasusBelli, WarStanding};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;

/// The keyword's type name.
pub const KEYWORD: &str = "KEYWORD_CASUS_BELLI";

/// The keyword's reminders (`[{key, name, text, with}]`).
pub fn reminders(g: &Game) -> Json {
    crate::view::keywords::reminders(g.d, g.d.ty::<KeywordType>(KEYWORD))
}

/// The percent of war weariness of a war declared with a casus belli, or on its side:
/// `WAR_WEARINESS_JUSTIFIED_PERCENT`.
fn justified_percent(g: &Game) -> i32 {
    g.d.defines.war_weariness_justified_percent
}

/// How long casus belli `cb` holds: `while the raid war lasts`, `until turn 140`.
fn holds(cb: &CasusBelli) -> String {
    match cb.until {
        None => "while the raid war lasts".to_string(),
        Some(u) => format!("until turn {u}"),
    }
}

/// The line of a casus belli: `Casus belli: raided (until turn 140)` (`ours`), `Their casus
/// belli: raided (while the raid war lasts)`.
pub fn held_text(cb: &CasusBelli, ours: bool) -> String {
    let head = if ours { "Casus belli" } else { "Their casus belli" };
    format!("{head}: {} ({})", cb.cause.name(), holds(cb))
}

fn held_json(cb: Option<CasusBelli>, ours: bool) -> Json {
    match cb {
        None => Json::Null,
        Some(cb) => crate::jobj! { "cause" => cb.cause.name(), "text" => held_text(&cb, ours), "until" => cb.until.map_or(Json::Null, Json::from) },
    }
}

/// Foreign affairs' `casus_belli` of the row of team `them`: `{ours, theirs, reminders}`, each
/// `{cause, text, until}` or null (`until` null: while its cause lasts); null when neither holds
/// one.
pub fn relation(g: &Game, us: TeamId, them: TeamId) -> Json {
    if us == them {
        return Json::Null;
    }
    let (ours, theirs) = (g.team_casus_belli(us, them), g.team_casus_belli(them, us));
    if ours.is_none() && theirs.is_none() {
        return Json::Null;
    }
    crate::jobj! { "ours" => held_json(ours, true), "theirs" => held_json(theirs, false), "reminders" => reminders(g) }
}

/// The text of a standing: `Unprovoked: war weariness 100%`, `Casus belli (raided): war weariness
/// 50%`, `Defending: war weariness 50%`; None for `WarStanding::None`.
pub fn standing_text(st: WarStanding, percent: i32) -> Option<String> {
    match st {
        WarStanding::None => None,
        WarStanding::Unprovoked => Some(format!("Unprovoked: war weariness {percent}%")),
        WarStanding::Justified(c) => Some(format!("Casus belli ({}): war weariness {percent}%", c.name())),
        WarStanding::Defending => Some(format!("Defending: war weariness {percent}%")),
    }
}

/// Foreign affairs' `standing` of the row of team `them`, in a war of conquest with a standing:
/// `{name, percent, text}` (`name`: `unprovoked`, `justified`, `defending`); null otherwise.
pub fn standing(g: &Game, us: TeamId, them: TeamId) -> Json {
    let st = g.team_war_standing(us, them);
    let percent = g.team_war_weariness_percent(us, them);
    match standing_text(st, percent) {
        None => Json::Null,
        Some(text) => crate::jobj! { "name" => st.name(), "percent" => percent, "text" => text },
    }
}

/// Whether team `t` holds a defensive pact with a team other than `except`.
fn has_pact(g: &Game, t: TeamId, except: TeamId) -> bool {
    g.team_ids().any(|o| o != t && o != except && g.team_is_alive(o) && g.teams[t].defensive_pact[o])
}

/// The lines of a question whose answer declares a war of conquest on team `t` by human `h`
/// (Foreign affairs' `Declare war`, a move's or an attack's, the raid war's orders and its cap):
/// - without a casus belli: `No casus belli: war weariness 100%.`, and `Your defensive pacts end.`
///   when the human's team holds one;
/// - with one: `Casus belli (raided): war weariness 50%.`, and `Their defensive pacts do not
///   apply.` when `t` holds one.
pub fn declare_lines(g: &Game, h: PlayerId, t: TeamId) -> Vec<String> {
    let us = g.players[h].team;
    if us == t || g.team_is_barbarian(t) {
        return Vec::new();
    }
    match g.team_declare_war_standing(us, t) {
        WarStanding::Justified(c) => {
            let mut v = vec![format!("Casus belli ({}): war weariness {}%.", c.name(), justified_percent(g))];
            if has_pact(g, t, us) {
                v.push("Their defensive pacts do not apply.".to_string());
            }
            v
        }
        _ => {
            let mut v = vec!["No casus belli: war weariness 100%.".to_string()];
            if has_pact(g, us, t) {
                v.push("Your defensive pacts end.".to_string());
            }
            v
        }
    }
}

/// [`declare_lines`] as JSON.
pub fn declare_json(g: &Game, h: PlayerId, t: TeamId) -> Json {
    Json::Arr(declare_lines(g, h, t).into_iter().map(Json::from).collect())
}

/// The lines of the raid declaration on team `t` by human `h` about its casus belli and the
/// pacts: with one (a reprisal), `Casus belli: raided.`, and `Their defensive pacts do not
/// apply.` when `t` holds one; without, `Your defensive pacts end.` when the human's team holds
/// one.
pub fn raid_lines(g: &Game, h: PlayerId, t: TeamId) -> Vec<String> {
    let us = g.players[h].team;
    if us == t {
        return Vec::new();
    }
    match g.team_casus_belli(us, t) {
        Some(cb) => {
            let mut v = vec![format!("Casus belli: {}.", cb.cause.name())];
            if has_pact(g, t, us) {
                v.push("Their defensive pacts do not apply.".to_string());
            }
            v
        }
        None if has_pact(g, us, t) => vec!["Your defensive pacts end.".to_string()],
        None => Vec::new(),
    }
}

/// The raid declaration's pacts line: `Their defensive pact partners may join them, as raid
/// wars.` when `t` holds a pact and its partners answer (the human holds no casus belli); None
/// otherwise (with a casus belli, [`raid_lines`] says the pacts do not apply).
pub fn raid_pacts_line(g: &Game, h: PlayerId, t: TeamId) -> Option<String> {
    let us = g.players[h].team;
    (us != t && has_pact(g, t, us) && g.team_pacts_answer(us, t)).then(|| "Their defensive pact partners may join them, as raid wars.".to_string())
}

/// The line under the leader's words when team `them` declared a war of conquest on team `us`:
/// `Declared with a casus belli (raided). You are defending: war weariness 50%.`, `Declared
/// without a casus belli. You are defending: war weariness 50%.`; None when `us` is not
/// `Defending` against it.
pub fn declared_on_us(g: &Game, us: TeamId, them: TeamId) -> Option<String> {
    if us == them || g.team_war_standing(us, them) != WarStanding::Defending {
        return None;
    }
    let how = match g.team_war_standing(them, us) {
        WarStanding::Justified(c) => format!("Declared with a casus belli ({}).", c.name()),
        WarStanding::Unprovoked => "Declared without a casus belli.".to_string(),
        _ => return None,
    };
    Some(format!("{how} You are defending: war weariness {}%.", g.team_war_weariness_percent(us, them)))
}

/// The text view's word for the standing of team `us` in its war with `them`: `unprovoked`,
/// `casus belli`, `defending`; None without one.
pub fn text_word(g: &Game, us: TeamId, them: TeamId) -> Option<&'static str> {
    match g.team_war_standing(us, them) {
        WarStanding::None => None,
        WarStanding::Unprovoked => Some("unprovoked"),
        WarStanding::Justified(_) => Some("casus belli"),
        WarStanding::Defending => Some("defending"),
    }
}
