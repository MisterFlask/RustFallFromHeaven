//! The raid war as the human sees it (docs/RAIDS.md, 13.14; the protocol in docs/HUMAN.md, "Raid
//! wars"): the relation and its state line, the declaration's question, the end-turn question
//! when ending the turn would cross the cap, and the question of an order onto a city of the
//! other side. Every text is bare (CLAUDE.md, "Rules text and tooltips"). The rule itself is the
//! keyword `Raid war`'s reminder (`KEYWORD_RAID_WAR`); only the declaration's question spells it
//! out, with the numbers of the defines.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::raid_war::RaidSide;
use ffh_core::unit::order_refusal::MissionRefusal;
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
    let (cap, their_cap, quiet) = (g.team_raid_war_squads(us), g.team_raid_war_squads(them), d.raid_war_quiet_turns);
    let ours = g.team_raid_squads_abroad(us, them);
    let theirs = g.team_raid_squads_abroad(them, us);
    Some(format!("squads on their land {ours} of {cap} · theirs on yours {theirs} of {their_cap} · quiet turns {} of {quiet}", quiet - left))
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
        "cap" => g.team_raid_war_squads(us),
        "quiet" => d.raid_war_quiet_turns - g.team_raid_quiet_turns_left(us, them).unwrap_or(0),
        "quiet_turns" => d.raid_war_quiet_turns,
        "over" => ours > g.team_raid_war_squads(us),
        "reminders" => reminders(g),
    }
}

/// The end-turn question's lines for human `h`, one per raid war that ending the turn now turns
/// into a war: `Ending the turn declares war on the Bannor: 3 squads on their land (a raid
/// allows 2).` Empty when none.
pub fn over_cap_lines(g: &Game, h: PlayerId) -> Vec<String> {
    let cap = g.team_raid_war_squads(g.players[h].team);
    g.player_raid_wars_over_cap(h).into_iter().map(|(t, n)| format!("Ending the turn declares war on {}: {n} squads on their land (a raid allows {cap}).", the(g, t))).collect()
}

/// The lines of human `h`'s declaration's question on team `t`: the head line `Raid war on the
/// Bannor.`, then its casus belli and pacts lines (`view::casus_belli::raid_lines`: `Casus belli:
/// raided.` for a reprisal). The rule itself is the keyword's reminder, shown in its own box
/// (docs/PLAY_DESIGN.md 4.8).
pub fn declare_lines(g: &Game, h: PlayerId, t: TeamId) -> Vec<String> {
    let mut v = vec![format!("Raid war on {}.", the(g, t))];
    v.extend(crate::view::casus_belli::raid_lines(g, h, t));
    v
}

/// The declaration of a raid war on team `t` by the human `h` (Foreign affairs' `Declare a raid`):
/// `{enabled, why, lines, drawn, pacts, memory, reminders}`. `why`: the refusal as a sentence
/// (`team_declare_raid_refusal`); `lines`: [`declare_lines`]; `drawn`: `Drawn in, as raid wars:
/// the Svartalfar, Malakim.` (the teams the vassal rules bring in on both sides, as the war's
/// question names them), null for none; `pacts`: `Their defensive pact partners may join them, as
/// raid wars.` when they answer (`view::casus_belli::raid_pacts_line`), null otherwise; `memory`:
/// the war's memory line ([`crate::view::player::war_memory`]); `reminders`: the Raid war
/// keyword's, then the Casus belli keyword's when a line names it.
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
    let lines = declare_lines(g, h, t);
    let mut keys = reminders(g);
    if g.team_casus_belli(us, t).is_some() {
        if let (Json::Arr(a), Json::Arr(b)) = (&mut keys, crate::view::casus_belli::reminders(g)) {
            a.extend(b);
        }
    }
    crate::jobj! {
        "enabled" => refusal.is_none(),
        "why" => why,
        "lines" => Json::Arr(lines.into_iter().map(Json::from).collect()),
        "drawn" => drawn,
        "pacts" => crate::view::casus_belli::raid_pacts_line(g, h, t),
        "memory" => if refusal.is_none() { crate::view::player::war_memory(g, h, t, &against) } else { None },
        "reminders" => keys,
    }
}

/// The question of an order that `doing` names, which the raid war with team `t` does not allow.
fn escalates(g: &Game, t: TeamId, doing: &str) -> String {
    format!("You are in a raid war with {}. {doing} turns it into a full war.", the(g, t))
}

/// The question of an attack or a move onto city `c` of team `t`, in a raid war with the human:
/// `You are in a raid war with the Bannor. Attacking Vallus turns it into a full war.`
pub fn city_attack_text(g: &Game, c: CityId, t: TeamId) -> String {
    escalates(g, t, &format!("Attacking {}", crate::view::city_name(g, c)))
}

/// The question of a Pillage on the land of team `t`, in a raid war with the human: `You are
/// in a raid war with the Bannor. Pillaging their Trading Post turns it into a full war.`
pub fn pillage_text(g: &Game, t: TeamId) -> String {
    escalates(g, t, "Pillaging their Trading Post")
}

/// The question of a Bombard of city `c` of team `t`, in a raid war with the human: `You are
/// in a raid war with the Bannor. Bombarding Vallus turns it into a full war.`
pub fn bombard_text(g: &Game, c: CityId, t: TeamId) -> String {
    escalates(g, t, &format!("Bombarding {}", crate::view::city_name(g, c)))
}

/// The unit action's line when the order declares war on team `t`: `Declares war on the Bannor.`
pub fn declares_war_line(g: &Game, t: TeamId) -> String {
    format!("Declares war on {}.", the(g, t))
}

/// Whether the raid war alone refuses `mission` (a Pillage or a Bombard) to one of `units` from
/// `plot`, so that a declaration of war would let it through: `(the team to declare war on, the
/// bombard's city)`. The units the mission check skips (in boats) are skipped, and a busy
/// selection asks nothing (it takes no order).
pub fn mission_asks_war(g: &Game, units: &[UnitId], mission: MissionType, plot: PlotIdx) -> Option<(TeamId, Option<CityId>)> {
    if !matches!(mission, MissionType::MISSION_PILLAGE | MissionType::MISSION_BOMBARD) || crate::selection::is_busy(g, units) {
        return None;
    }
    units.iter().filter(|&&u| g.units.contains(u) && !(g.unit_in_boats_at(u, plot) && !ffh_core::naval::mission_allowed_in_boats(mission))).find_map(|&u| {
        if mission == MissionType::MISSION_PILLAGE {
            g.unit_pillage_asks_war(u, plot).map(|t| (t, None))
        } else {
            g.unit_bombard_asks_war(u, plot).map(|c| (g.city_team(c), Some(c)))
        }
    })
}

/// The reason shown for refusal `r` of a Pillage or a Bombard of unit `u`: where the raid war
/// refuses it and no question is asked because the unit has no moves left, the moves (`has no
/// moves left.`), which is what stands between the player and the question; `r` otherwise.
pub fn refusal_shown(g: &Game, u: UnitId, r: MissionRefusal) -> MissionRefusal {
    if matches!(r, MissionRefusal::RaidWarPillage | MissionRefusal::RaidWarCity) && !g.unit_can_move(u) {
        MissionRefusal::NoMoves
    } else {
        r
    }
}

/// The city on `plot` that `units` of human `h` would attack or enter, owned by a team in a raid
/// war with `h`'s, if `h` has revealed it: `(its team, the city)`. Air units are left out
/// (they never enter).
pub fn city_target(g: &Game, h: PlayerId, units: &[UnitId], plot: PlotIdx) -> Option<(TeamId, CityId)> {
    let us = g.players[h].team;
    let c = g.plot_raid_war_city(plot, us)?;
    if !g.city_is_revealed(c, us, false) {
        return None;
    }
    let moves = units.iter().any(|&u| g.units.contains(u) && g.units[u].owner == h && g.unit_get_domain_type(u) != DomainType::DOMAIN_AIR);
    moves.then(|| (g.city_team(c), c))
}

/// The confirm of an order of human `h` onto a raid war's city: `{kind: "raid_city", team, city,
/// name, text, standing, reminders}` (`standing`: `view::casus_belli::declare_lines`; resent with
/// `declare_war: true`: the raid war becomes a war and the order goes on).
pub fn city_confirm_json(g: &Game, h: PlayerId, team: TeamId, city: CityId) -> Json {
    crate::jobj! {
        "kind" => "raid_city",
        "team" => team,
        "city" => city,
        "name" => crate::view::city_name(g, city),
        "text" => city_attack_text(g, city, team),
        "standing" => crate::view::casus_belli::declare_json(g, h, team),
        "reminders" => reminders(g),
    }
}

/// The casus belli lines of the cap's question for human `h` on `wars`
/// (`view::casus_belli::declare_lines` of each), each prefixed with the team (`the Bannor: ..`)
/// when there are several.
pub fn cap_standing_lines(g: &Game, h: PlayerId, wars: &[(TeamId, i32)]) -> Vec<String> {
    let many = wars.len() > 1;
    wars.iter()
        .flat_map(|&(t, _)| crate::view::casus_belli::declare_lines(g, h, t).into_iter().map(move |l| if many { format!("{}: {l}", the(g, t)) } else { l }))
        .collect()
}

/// The end-turn question's JSON: `{kind: "raid_cap", wars: [{team, squads}], lines, standing,
/// reminders}` (resent with `declare_war: true`: the turn ends and the rules make each of them a
/// war).
pub fn cap_confirm_json(g: &Game, h: PlayerId, wars: &[(TeamId, i32)]) -> Json {
    crate::jobj! {
        "kind" => "raid_cap",
        "wars" => Json::Arr(wars.iter().map(|&(t, n)| crate::jobj! { "team" => t, "squads" => n }).collect()),
        "lines" => Json::Arr(over_cap_lines(g, h).into_iter().map(Json::from).collect()),
        "standing" => Json::Arr(cap_standing_lines(g, h, wars).into_iter().map(Json::from).collect()),
        "reminders" => reminders(g),
    }
}
