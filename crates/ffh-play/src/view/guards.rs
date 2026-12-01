//! City guards (docs/SIEGES.md; ffh-core `city/guards.rs`): how a city's guard squad reads in the
//! view. The view's city tiles and the city query send `guards`:
//!
//! `{type, name, alive, of, hp: [percent of each living guard's HP], max_hp, defense,
//!   muster: {percent, per_turn, turns, stopped, text}}`
//!
//! - `type`, `name`: the city's guard type (its walls' guard, else the Town Guard) and its name;
//! - `alive`, `of`: the living guards and the squad's full size (`CITY_GUARDS`);
//! - `hp`: each living guard's HP left, in percent, in plot order;
//! - `max_hp`: a guard's max HP in a battle (its HP grown by the city's defence);
//! - `defense`: the percent the city's defence grows its guards' HP, defence and magic defence;
//! - `muster`: its progress (`percent`, 0..100), the points it adds at the city's turn
//!   (`per_turn`), the turns to the next guard (`turns`, null when it adds none), why it adds none
//!   (`stopped`: null, `"besieged"`, `"occupation"` or `"full"`) and its line for people (`text`,
//!   null when the squad is full).
//!
//! The city query adds `text` (`Wall Guard: 4 of 5.`), `calc` (the growth's calculation:
//! `HP: 60 × 145% = 87.`, docs/PLAY_DESIGN.md 4.9) and `reminders` (the Guard keyword's).

use ffh_core::city::guards::MusterStop;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::names::display;
use crate::view::Viewer;

/// The muster's line for people (null when the squad is full).
pub fn muster_text(m: &ffh_core::city::guards::GuardMuster) -> Option<String> {
    let turns = |t: i32| if t == 1 { "1 turn".to_string() } else { format!("{t} turns") };
    match m.stopped {
        Some(MusterStop::Full) => None,
        Some(MusterStop::Besieged) => Some("No muster while besieged.".to_string()),
        Some(MusterStop::Occupation) => Some("No muster during occupation.".to_string()),
        None => match m.turns {
            None => Some("No muster.".to_string()),
            Some(t) if m.half => Some(format!("Half muster: besieged with an open harbor. Next guard: {}.", turns(t))),
            Some(t) => Some(format!("Next guard: {}.", turns(t))),
        },
    }
}

/// City `c`'s guard squad (module comment); `full`: with the city query's `text`, `calc` and
/// `reminders`.
pub fn city(v: &Viewer, c: CityId, full: bool) -> Json {
    let g = v.g;
    let d = g.d;
    let t = g.city_guard_type(c);
    let units = g.city_guard_units(c);
    let of = d.defines.city_guards;
    let hp: Vec<Json> = units.iter().map(|&u| Json::from(g.unit_curr_hit_points(u) * 100 / g.unit_max_hit_points(u).max(1))).collect();
    let defense = g.city_guard_defense(c);
    let base_hp = ffh_core::engagement::stats::stat_value(d, t, StatType::Hp, 0, 0);
    let m = g.city_guard_muster(c);
    let stopped = m.stopped.map(|s| match s {
        MusterStop::Besieged => "besieged",
        MusterStop::Occupation => "occupation",
        MusterStop::Full => "full",
    });
    let name = display(d, t).into_owned();
    let mut j = crate::jobj! {
        "type" => Json::idx(t),
        "name" => name.as_str(),
        "alive" => units.len(),
        "of" => of,
        "hp" => Json::Arr(hp),
        "max_hp" => base_hp as i64 * (100 + defense) as i64 / 100,
        "defense" => defense,
        "muster" => crate::jobj! {
            "percent" => m.percent,
            "per_turn" => m.per_turn,
            "turns" => m.turns,
            "stopped" => stopped,
            "text" => muster_text(&m),
        },
    };
    if full {
        j.set("text", format!("{name}: {} of {of}.", units.len()));
        j.set("calc", Json::Arr(g.city_guard_calc(c).into_iter().map(Json::from).collect()));
        j.set("reminders", crate::view::keywords::reminders(d, d.ty::<KeywordType>("KEYWORD_GUARD")));
    }
    j
}
