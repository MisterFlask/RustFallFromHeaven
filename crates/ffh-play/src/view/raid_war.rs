//! The raid war as the human sees it (docs/RAIDS.md, 13.14; the protocol in docs/HUMAN.md, "Raid
//! wars"): the relation and its state line, the declaration's question, the end-turn question
//! when ending the turn would cross the cap, and the question of an order onto a city of the
//! other side. Every text is bare (CLAUDE.md, "Rules text and tooltips"). The rule itself is the
//! keyword `Raid war`'s reminder (`KEYWORD_RAID_WAR`); only the declaration's question spells it
//! out, with the numbers of the defines.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::raid_war::RaidSide;
use ffh_data::*;

use crate::json::Json;

/// The keyword's type name.
pub const KEYWORD: &str = "KEYWORD_RAID_WAR";

/// The keyword's reminders (`[{key, name, text, with}]`).
pub fn reminders(g: &Game) -> Json {
    crate::view::keywords::reminders(g.d, g.d.ty::<KeywordType>(KEYWORD))
}

/// The keyword's name: `Raid war`.
pub fn label(g: &Game) -> String {
    g.d.ty::<KeywordType>(KEYWORD).map_or_else(|| "Raid war".to_string(), |k| crate::view::keywords::name(g.d, k))
}

/// Team `t` as the raid war's texts name it: `the Bannor` (its leader's civilization).
pub fn the(g: &Game, t: TeamId) -> String {
    format!("the {}", g.raid_war_team_name(t))
}

/// The state of the raid war between `us` and `them`, from `us`'s side: `squads on their land 1
/// of 2 · theirs on yours 0 of 2 · quiet turns 3 of 8`. None when there is no raid war.
pub fn state_line(g: &Game, us: TeamId, them: TeamId) -> Option<String> {
    let left = g.team_raid_quiet_turns_left(us, them)?;
    let d = &g.d.defines;
    let (cap, quiet) = (d.raid_war_squads, d.raid_war_quiet_turns);
    let ours = g.team_raid_squads_abroad(us, them);
    let theirs = g.team_raid_squads_abroad(them, us);
    Some(format!("squads on their land {ours} of {cap} · theirs on yours {theirs} of {cap} · quiet turns {} of {quiet}", quiet - left))
}

/// The relation for Foreign affairs' row (null when there is no raid war): `{side: "raider" |
/// "raided", label: "Raid war", state, text: "Raid war · squads on their land 1 of 2 · ...",
/// ours, theirs, cap, quiet, quiet_turns, over, reminders}`; `over`: more of `us`'s squads than
/// the cap stand on their land now (ending the turn makes it a war).
pub fn relation(g: &Game, us: TeamId, them: TeamId) -> Json {
    let Some(state) = state_line(g, us, them) else { return Json::Null };
    let d = &g.d.defines;
    let ours = g.team_raid_squads_abroad(us, them);
    let side = match g.team_raid_side(us, them) {
        RaidSide::Raider => "raider",
        _ => "raided",
    };
    let label = label(g);
    crate::jobj! {
        "side" => side,
        "label" => label.as_str(),
        "state" => state.as_str(),
        "text" => format!("{label} · {state}"),
        "ours" => ours,
        "theirs" => g.team_raid_squads_abroad(them, us),
        "cap" => d.raid_war_squads,
        "quiet" => d.raid_war_quiet_turns - g.team_raid_quiet_turns_left(us, them).unwrap_or(0),
        "quiet_turns" => d.raid_war_quiet_turns,
        "over" => ours > d.raid_war_squads,
        "reminders" => reminders(g),
    }
}

/// The end-turn question's lines for human `h`, one per raid war that ending the turn now turns
/// into a war: `Ending the turn declares war on the Bannor: 3 squads on their land (a raid
/// allows 2).` Empty when none.
pub fn over_cap_lines(g: &Game, h: PlayerId) -> Vec<String> {
    let cap = g.d.defines.raid_war_squads;
    g.player_raid_wars_over_cap(h).into_iter().map(|(t, n)| format!("Ending the turn declares war on {}: {n} squads on their land (a raid allows {cap}).", the(g, t))).collect()
}

/// The rules lines of the declaration's question on team `t` (the one place that spells the
/// rule out, with the defines' numbers).
pub fn declare_lines(g: &Game, t: TeamId) -> Vec<String> {
    let d = &g.d.defines;
    vec![
        format!("Raid war on {}.", the(g, t)),
        "No city is attacked or entered. Nothing is pillaged.".to_string(),
        format!("At most {} squads on their land at the end of your turn. More makes it a war that you declared.", d.raid_war_squads),
        "No war weariness.".to_string(),
        format!("Ends by peace, or after {} turns with no squad on either side's land. Then a truce of {} turns.", d.raid_war_quiet_turns, d.raid_war_truce_turns),
    ]
}

/// The declaration of a raid war on team `t` by the human `h` (Foreign affairs' `Declare a raid`):
/// `{enabled, why, lines, drawn, pacts, memory, reminders}`. `why`: the refusal as a sentence
/// (`team_declare_raid_refusal`); `lines`: [`declare_lines`]; `drawn`: `Drawn in, as raid wars:
/// the Svartalfar, Malakim.` (the teams the vassal rules bring in on both sides, as the war's
/// question names them), null for none; `pacts`: the defensive pacts' line; `memory`: the war's
/// memory line ([`crate::view::player::war_memory`]).
pub fn declare(g: &Game, h: PlayerId, t: TeamId) -> Json {
    let us = g.players[h].team;
    let refusal = if t == us { Some(ffh_core::team::diplomacy::WarRefusal::Own) } else { g.team_declare_raid_refusal(us, t) };
    let why = refusal.map(|r| crate::view::reasons::war_refusal_text(g, us, t, r));
    let (against, join) = if refusal.is_none() { crate::view::player::war_parties(g, us, t, None, ffh_core::raid_war::WarKind::Raid) } else { (Vec::new(), Vec::new()) };
    let mut teams = against.clone();
    teams.extend(join.iter().copied());
    let labels = crate::view::player::party_labels(g, &teams);
    let drawn = match labels.as_arr() {
        Some(a) if !a.is_empty() => Json::from(format!("Drawn in, as raid wars: {}.", a.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(", "))),
        _ => Json::Null,
    };
    crate::jobj! {
        "enabled" => refusal.is_none(),
        "why" => why,
        "lines" => Json::Arr(declare_lines(g, t).into_iter().map(Json::from).collect()),
        "drawn" => drawn,
        "pacts" => "Their defensive pact partners may join them, as raid wars.",
        "memory" => if refusal.is_none() { crate::view::player::war_memory(g, h, t, &against) } else { None },
        "reminders" => reminders(g),
    }
}

/// The question of an attack or a move onto city `c` of team `t`, in a raid war with the human:
/// `Attacking Vallus declares war on the Bannor. A raid attacks no city.`
pub fn city_attack_text(g: &Game, c: CityId, t: TeamId) -> String {
    format!("Attacking {} declares war on {}. {}", crate::view::city_name(g, c), the(g, t), ffh_core::raid_war::RAID_NO_CITY)
}

/// The city on `plot` that `units` of human `h` would attack or enter, owned by a team in a raid
/// war with `h`'s, if `h` has revealed it: `(its team, the city)`. Units of hidden nationality and
/// air units are left out (the first fight under no flag; the second never enter).
pub fn city_target(g: &Game, h: PlayerId, units: &[UnitId], plot: PlotIdx) -> Option<(TeamId, CityId)> {
    let us = g.players[h].team;
    let c = g.plot_raid_war_city(plot, us)?;
    if !g.city_is_revealed(c, us, false) {
        return None;
    }
    let moves = units.iter().any(|&u| g.units.contains(u) && g.units[u].owner == h && !g.unit_is_hidden_nationality(u) && g.unit_get_domain_type(u) != DomainType::DOMAIN_AIR);
    moves.then(|| (g.city_team(c), c))
}

/// The confirm of an order onto a raid war's city: `{kind: "raid_city", team, city, name, text,
/// reminders}` (resent with `declare_war: true`: the raid war becomes a war and the order goes on).
pub fn city_confirm_json(g: &Game, team: TeamId, city: CityId) -> Json {
    crate::jobj! {
        "kind" => "raid_city",
        "team" => team,
        "city" => city,
        "name" => crate::view::city_name(g, city),
        "text" => city_attack_text(g, city, team),
        "reminders" => reminders(g),
    }
}

/// The end-turn question's JSON: `{kind: "raid_cap", wars: [{team, squads}], lines, reminders}`
/// (resent with `declare_war: true`: the turn ends and the rules make each of them a war).
pub fn cap_confirm_json(g: &Game, h: PlayerId, wars: &[(TeamId, i32)]) -> Json {
    crate::jobj! {
        "kind" => "raid_cap",
        "wars" => Json::Arr(wars.iter().map(|&(t, n)| crate::jobj! { "team" => t, "squads" => n }).collect()),
        "lines" => Json::Arr(over_cap_lines(g, h).into_iter().map(Json::from).collect()),
        "reminders" => reminders(g),
    }
}
