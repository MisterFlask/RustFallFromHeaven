//! The Armageddon ending in the views (docs/ARMAGEDDON_ENDING.md): the counter tooltip's part
//! ([`ending_json`]: the timer, the Endless Winter, the lifeboats and who holds them, the progress
//! toward the lifeboats civilizations make, how the human can win) and a city's ([`city_json`]: its lifeboat
//! line and the razing of one's own city).

use ffh_core::armageddon::{LifeboatKind, RazeOwnRefusal, ARMAGEDDON_COUNTER, CULTURE_SHOWN_COUNTER, HYBOREM_COUNTER};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_data::*;

use crate::json::Json;
use crate::names;
use crate::view::Viewer;

/// What made a lifeboat, as its label: `Carcosa`, the wonder's name, `Most cultured city`.
fn kind_label(g: &Game, kind: LifeboatKind, building: Option<BuildingType>) -> String {
    match (kind, building) {
        (LifeboatKind::Carcosa, _) => "Carcosa".to_string(),
        (LifeboatKind::Wonder, Some(b)) => names::display(g.d, b).to_string(),
        (LifeboatKind::Wonder, None) => "Wonder".to_string(),
        (LifeboatKind::Culture, _) => "Most cultured city".to_string(),
    }
}

fn turns(n: i32) -> String {
    format!("{n} turn{}", if n == 1 { "" } else { "s" })
}

/// How player `p` can win the ending, one line.
pub fn sides_text(g: &Game, p: PlayerId) -> String {
    let team = g.players[p].team;
    if g.team_is_a_vassal(team) {
        return "You are a vassal: you cannot win.".to_string();
    }
    let s = g.player_sides(p);
    let may_avert = !g.armageddon_began() && !g.doom_locked();
    let usual = match (s.mortal, s.demonic) {
        (true, _) if may_avert && g.player_is_elohim(p) => "You win if Armageddon is averted, or by holding a lifeboat when its timer runs out.",
        (true, _) if may_avert => "You win with the highest score if Armageddon is averted, or by holding a lifeboat when its timer runs out.",
        (true, _) => "You win by holding a lifeboat when the timer runs out.",
        (false, true) if may_avert => "You win if Armageddon is not averted and nobody wins a Mortal victory.",
        (false, true) => "You win if nobody wins a Mortal victory.",
        (false, false) => "You cannot win.",
    };
    match (g.winter_player().map(|q| g.players[q].team), g.winter_turns_left()) {
        (Some(t), Some(_)) if t == team && s.mortal => format!("The Endless Winter wins for you alone. Without it: {usual}"),
        (_, Some(left)) if g.winter_holder().is_some_and(|t| t != team) => format!("{usual} The Endless Winter wins first, in {}, unless it is ended.", turns(left)),
        _ => usual.to_string(),
    }
}

/// Where the Endless Winter stands, one line: who wins alone by it, or what its civilization
/// lacks. None once it is over (or never began).
fn winter_text(v: &Viewer) -> Option<String> {
    let g = v.g;
    let c = g.winter_city()?;
    let p = g.winter_player()?;
    let city = crate::view::city_name(g, c);
    let mine = p == v.h;
    let who = if mine { "You".to_string() } else { crate::view::player_name(g, p) };
    let team = g.players[p].team;
    let left = turns(g.winter_turns_left()?);
    Some(if g.team_is_a_vassal(team) {
        format!("{who} cannot win it as a vassal.")
    } else if !g.player_sides(p).mortal {
        format!("{who} can win only the Demonic victory.")
    } else if g.players[g.cities[c].owner].team != team {
        format!("{who} must retake {city} within {left} to win alone.")
    } else if mine {
        format!("You win alone in {left} if Auric Ascended is alive and you hold {city}.")
    } else {
        format!("{who} wins alone in {left} if Auric Ascended is alive and {who} holds {city}.")
    })
}

/// The Endless Winter (`me.doom.ending.winter`), known to everyone since Auric ascended: `{over,
/// city, x, y, owner, text}`; `text` where it stands ([`winter_text`]) or why it is over. Null
/// before he ascends.
fn winter_json(v: &Viewer) -> Json {
    let g = v.g;
    let Some(w) = &g.armageddon.winter else { return Json::Null };
    let city = g.winter_city();
    let (x, y) = g.map.xy(w.plot);
    let text = winter_text(v).unwrap_or_else(|| {
        if !g.units.contains(w.auric) {
            "Auric Ascended is dead."
        } else if g.game_turn() >= w.ends {
            "Its clock ran out."
        } else {
            "The city where Auric ascended was destroyed."
        }
        .to_string()
    });
    crate::jobj! {
        "over" => w.over,
        "city" => city.map(|c| crate::view::city_name(g, c)),
        "x" => x,
        "y" => y,
        "owner" => city.map(|c| if g.player_is_barbarian(g.cities[c].owner) { "Barbarians".to_string() } else { crate::view::player_name(g, g.cities[c].owner) }),
        "text" => text,
    }
}

/// The line of city `c`'s plate mark and tooltip (the view's `winter`), when it is the Endless
/// Winter's city.
pub fn city_winter(v: &Viewer, c: CityId) -> Option<String> {
    (v.g.winter_city() == Some(c)).then(|| winter_text(v)).flatten()
}

/// A civilization as the human may name it: its player's name, or `Unknown civilization` for one
/// the human's team has not met.
fn who(v: &Viewer, p: PlayerId) -> String {
    if v.g.player_is_barbarian(p) {
        "Barbarians".to_string()
    } else if v.player_met(p) {
        crate::view::player_name(v.g, p)
    } else {
        "Unknown civilization".to_string()
    }
}

/// One row of a race: `who` (the civilization), `text` (where it stands), `mine` (the human's),
/// and `x`, `y` of the city to show on the map (null with none to show). `announced`: the row is
/// a lifeboat site's (a completed wonder, the locked city), whose holder everyone knows, as in
/// the lifeboats' list; any other row names only a civilization the human has met ([`who`]).
fn race_row(v: &Viewer, p: PlayerId, text: String, city: Option<CityId>, announced: bool) -> Json {
    let g = v.g;
    crate::jobj! {
        "who" => if announced && !g.player_is_barbarian(p) { crate::view::player_name(g, p) } else { who(v, p) },
        "text" => text,
        "mine" => p == v.h,
        "x" => city.map(|c| g.cities[c].x),
        "y" => city.map(|c| g.cities[c].y),
    }
}

/// The living civilizations (no crusade's Host), the human first, then in player order.
fn race_players(v: &Viewer) -> Vec<PlayerId> {
    let g = v.g;
    let mut out: Vec<PlayerId> = g.civ_player_ids().filter(|&p| g.players[p].alive && !g.player_is_crusade_host(p)).collect();
    out.sort_by_key(|&p| (p != v.h, p));
    out
}

/// The standing cities of the lifeboat sites wonder `b` made (a razed site is in `lifeboats`).
fn wonder_cities(g: &Game, b: Option<BuildingType>) -> Vec<CityId> {
    let sites = g.armageddon.lifeboats.iter().filter(|l| b.is_some() && l.kind == LifeboatKind::Wonder && l.building == b && !l.razed);
    sites.filter_map(|l| g.map.plots[l.plot].plot_city.filter(|&c| g.cities.contains(c))).collect()
}

/// The most cultured city's race, of the civilizations that can win by it: before the ending the city it would lock now (its name and the Show
/// button only when it is on the human's map, as it is from [`CULTURE_SHOWN_COUNTER`] on, its holder named to all) or, with none, the culture a city needs to count
/// (the level `CULTURE_LIFEBOAT_LEVEL`); after, the city locked (announced to everyone), razed,
/// or that none was.
fn culture_race(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let floor = d.ty::<CultureLevelType>(ffh_core::armageddon::CULTURE_LIFEBOAT_LEVEL);
    let level = floor.map_or("Influential".into(), |l| names::display(d, l));
    let mut rows = Vec::new();
    let mut none = String::new();
    let mut note = String::new();
    if g.armageddon_began() {
        match g.armageddon.lifeboats.iter().find(|l| l.kind == LifeboatKind::Culture) {
            Some(l) => match g.map.plots[l.plot].plot_city.filter(|&c| g.cities.contains(c) && !l.razed) {
                Some(c) => rows.push(race_row(v, g.cities[c].owner, format!("{} · locked", crate::view::city_name(g, c)), Some(c), true)),
                None => none = "Razed.".to_string(),
            },
            None => none = format!("No eligible city was {level} when Armageddon began."),
        }
    } else {
        match g.most_cultured_city() {
            Some(c) => {
                let owner = g.cities[c].owner;
                let culture = format!("{} culture", g.city_culture(c, owner));
                let seen = v.city_revealed(c);
                let text = if seen { format!("{} · {culture}", crate::view::city_name(g, c)) } else { culture };
                rows.push(race_row(v, owner, text, seen.then_some(c), seen && g.get_global_counter() >= CULTURE_SHOWN_COUNTER));
                note = format!("Shown to everyone from {CULTURE_SHOWN_COUNTER}. Locks when Armageddon begins.");
            }
            None => {
                none = match floor.map(|l| g.culture_threshold(l)) {
                    Some(n) => format!("No eligible city is {level}. A city is {level} at {n} culture."),
                    None => format!("No eligible city is {level}."),
                };
            }
        }
    }
    crate::jobj! { "key" => "culture", "label" => "Most cultured city", "rows" => Json::Arr(rows), "none" => none, "note" => note }
}

/// A tower's name without its `Tower of`: `Alteration`, `the Elements`.
fn tower_short(d: &GameData, bc: BuildingClassType) -> String {
    let name = names::display(d, bc);
    name.strip_prefix("Tower of ").unwrap_or(&name).to_string()
}

/// The Tower of Mastery's race: each standing Tower of Mastery's city and holder, then every
/// other civilization with a lesser tower that could build it, against the two the Tower of Mastery needs
/// (`1 of 2 towers: Divination`), most towers first.
fn tower_race(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let mastery = ffh_core::armageddon::mastery_building(d);
    let needed = ffh_core::armageddon::mastery_towers_needed(d);
    let built = wonder_cities(g, mastery);
    let mut rows: Vec<Json> = built.iter().map(|&c| race_row(v, g.cities[c].owner, format!("Built · {}", crate::view::city_name(g, c)), Some(c), true)).collect();
    let mut partial: Vec<(usize, PlayerId, String)> = Vec::new();
    for p in race_players(v) {
        // (A civilization that wins only the demonic way cannot build it.)
        if g.player_demonic_only(p) || built.iter().any(|&c| g.cities[c].owner == p) {
            continue;
        }
        let have = g.player_mastery_towers(p);
        if !have.is_empty() {
            let list: Vec<String> = have.iter().map(|&bc| tower_short(d, bc)).collect();
            partial.push((have.len(), p, format!("{} of {needed} towers: {}", have.len().min(needed), list.join(", "))));
        }
    }
    partial.sort_by_key(|&(n, ..)| std::cmp::Reverse(n));
    rows.extend(partial.into_iter().map(|(_, p, text)| race_row(v, p, text, None, false)));
    let label = mastery.map_or("Tower of Mastery".into(), |b| names::display(d, b));
    crate::jobj! { "key" => "tower", "label" => label.to_string(), "rows" => Json::Arr(rows), "none" => "No eligible civilization has a tower.", "note" => "" }
}

/// The Altar of the Luonnotar's race: each standing final altar's city and holder, then every
/// other civilization with an altar by its stage (`Stage 2 of 3 (consecrated)`), highest first.
fn altar_race(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let stages = ffh_core::armageddon::altar_stages(d);
    let total = stages.len();
    let stage_building = |i: usize| stages.get(i).and_then(|&bc| d.building_classes[bc].default_building_index);
    let stage_text = |n: usize| {
        // The stage's word is the parenthesis of its building's name; the first stage has none.
        let name = stage_building(n - 1).map(|b| names::display(d, b).to_string()).unwrap_or_default();
        let word = name.rsplit_once('(').and_then(|(_, w)| w.strip_suffix(')')).map(|w| format!(" ({w})")).unwrap_or_default();
        format!("Stage {n} of {total}{word}")
    };
    let built = wonder_cities(g, total.checked_sub(1).and_then(stage_building));
    let mut rows: Vec<Json> = built.iter().map(|&c| race_row(v, g.cities[c].owner, format!("{} · {}", stage_text(total), crate::view::city_name(g, c)), Some(c), true)).collect();
    let mut partial: Vec<(usize, PlayerId)> = Vec::new();
    for p in race_players(v) {
        // (A civilization that wins only the demonic way cannot build it.)
        if g.player_demonic_only(p) || built.iter().any(|&c| g.cities[c].owner == p) {
            continue;
        }
        if let Some(n) = g.player_altar_stage(p) {
            partial.push((n, p));
        }
    }
    partial.sort_by_key(|&(n, _)| std::cmp::Reverse(n));
    rows.extend(partial.into_iter().map(|(n, p)| race_row(v, p, stage_text(n), None, false)));
    let label = stage_building(0).map_or("Altar of the Luonnotar".into(), |b| names::display(d, b));
    crate::jobj! { "key" => "altar", "label" => label.to_string(), "rows" => Json::Arr(rows), "none" => "No eligible civilization has an altar.", "note" => "" }
}

/// The Raising of Carcosa's race, until Carcosa has risen: the corrupted seals in the world against those the
/// ritual needs, once one is corrupted or the human follows the religion that corrupts them.
fn carcosa_race(v: &Viewer) -> Option<Json> {
    let g = v.g;
    let d = g.d;
    let ritual = g.carcosa_ritual()?;
    let have = g.doom_corrupted();
    let follower = g.player_get_state_religion(v.h).is_some_and(|r| d.type_name(r) == ffh_core::deck::doom::CORRUPTION_RELIGION);
    if g.carcosa_risen() || g.armageddon_began() || have == 0 && !follower {
        return None;
    }
    Some(crate::jobj! {
        "key" => "carcosa",
        "label" => names::display(d, ritual).to_string(),
        "rows" => Json::Arr(Vec::new()),
        "none" => format!("Corrupted seals in the world: {have} of {}.", ffh_core::armageddon::CORRUPTED_SEALS_NEEDED),
        "note" => "",
    })
}

/// The progress toward the lifeboats civilizations make (`me.doom.ending.races`), in order the
/// most cultured city, the Tower of Mastery, the Altar of the Luonnotar and the Raising of Carcosa: each `{key, label,
/// rows, none, note}`, with `rows` of `{who, text, mine, x, y}` ([`race_row`]), `none` the line
/// shown with no row and `note` a rule about the race (or empty).
pub fn races_json(v: &Viewer) -> Json {
    Json::Arr([culture_race(v), tower_race(v), altar_race(v)].into_iter().chain(carcosa_race(v)).collect())
}

/// The ending for the counter's tooltip (`me.doom.ending`): `began`, `turns_left` and `timer`
/// (null before it), `lines` (the state in order: the timer or what is to come), `lifeboats`
/// (each `{kind, city, x, y, holder, razed, note}`: every site made so far; before the ending they
/// are sites, not lifeboats yet), `winter` ([`winter_json`]), `races` ([`races_json`]), `you` (how the human wins), `reminders`
/// (Armageddon, Lifeboat, and the Endless Winter once it began).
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
            let timer = turns(g.armageddon_timer_turns());
            if g.doom_averted() {
                lines.push("Armageddon is averted.".to_string());
            } else if a.reached {
                lines.push(format!("Once no seal is still failing: Armageddon begins, for {timer}, unless it is averted."));
            } else {
                lines.push(format!("At {ARMAGEDDON_COUNTER}, once no seal is still failing: Armageddon begins, for {timer}, unless it is averted."));
            }
            if !a.hyborem_done {
                lines.push(format!("At {HYBOREM_COUNTER}: Hyborem and the Infernals enter the game."));
            }
            let rises = !g.is_option(GameOptionType::GAMEOPTION_NO_GLOBAL_COUNTER);
            // (The counter reaches 100 first, but in a game where it does not rise, or one with a shorter limit.)
            if g.max_turns() > 0 && !a.reached && !(rises && g.elapsed_game_turns + g.doom_turns_until(ARMAGEDDON_COUNTER) <= g.max_turns()) {
                let limit = g.game_turn() - g.elapsed_game_turns + g.max_turns();
                lines.push(format!("Turn limit: turn {limit}. If the counter is still below {ARMAGEDDON_COUNTER}, the highest score wins (not the demonic side)."));
            }
        }
    }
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
        let note = if l.kind == LifeboatKind::Carcosa && !l.razed { "Cannot be razed.".to_string() } else { String::new() };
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
    let mut keywords = vec!["KEYWORD_ARMAGEDDON", "KEYWORD_LIFEBOAT"];
    if a.winter.is_some() {
        keywords.push("KEYWORD_ENDLESS_WINTER");
    }
    let reminders = crate::view::keywords::reminders(d, keywords.into_iter().map(|k| d.t::<KeywordType>(k)));
    crate::jobj! {
        "began" => g.armageddon_began(),
        "turns_left" => g.armageddon_turns_left(),
        "timer" => a.began.map(|_| a.timer),
        "lines" => Json::Arr(lines.into_iter().map(Json::from).collect()),
        "lifeboats" => Json::Arr(lifeboats.collect()),
        "winter" => winter_json(v),
        "races" => races_json(v),
        "you" => sides_text(g, v.h),
        "reminders" => reminders,
    }
}

/// Why the human cannot raze its own city, as the button's tooltip says it.
pub fn raze_own_refusal_text(r: RazeOwnRefusal) -> String {
    match r {
        RazeOwnRefusal::NotOwner => "Not your city.".to_string(),
        RazeOwnRefusal::NotDemonic => "Only Hell, the Republic of Ash, Sheaim, and a civilization of Hyborem's Contract raze their own cities.".to_string(),
        RazeOwnRefusal::NoCityRazing => "City razing is off in this game.".to_string(),
        RazeOwnRefusal::LastCity => "Your last city cannot be razed.".to_string(),
        RazeOwnRefusal::Carcosa => "Carcosa cannot be razed.".to_string(),
    }
}

/// A city's part of the ending (the city query's `ending`): `lifeboat` (its line when it is a
/// lifeboat or a lifeboat site, else null), `winter` ([`city_winter`]) and, for a city of the human's whose civilization
/// razes its own, `raze` (`{enabled, why}`); null when it has neither.
pub fn city_json(v: &Viewer, c: CityId) -> Json {
    let g = v.g;
    let plot = g.city_plot(c);
    let site = g.armageddon.lifeboats.iter().find(|l| !l.razed && l.plot == plot);
    let lifeboat = site.map(|l| {
        let label = kind_label(g, l.kind, l.building);
        if g.armageddon_began() {
            let protected = if l.kind == LifeboatKind::Carcosa { " Cannot be razed.".to_string() } else { String::new() };
            format!("Lifeboat ({label}).{protected}")
        } else {
            format!("Lifeboat if Armageddon comes ({label}).")
        }
    });
    let owner = g.cities[c].owner;
    let raze = (owner == v.h && g.player_sides(v.h).demonic).then(|| {
        let refusal = g.player_raze_own_refusal(v.h, c);
        crate::jobj! { "enabled" => refusal.is_none(), "why" => refusal.map(raze_own_refusal_text) }
    });
    let winter = city_winter(v, c);
    if lifeboat.is_none() && raze.is_none() && winter.is_none() {
        return Json::Null;
    }
    crate::jobj! { "lifeboat" => lifeboat, "winter" => winter, "raze" => raze }
}
