//! Unit queries (design §4.6): `group` (unit details and the actions the selection can take,
//! enumerated as the exe's `canHandleAction` does), `path` (a preview through the interface
//! finder), `reach` (the plots the selection reaches this turn, by the same finder) and `combat` (attack odds and the strength breakdown, C++ `setCombatPlotHelp`).
//!
//! A selection is a list of the human's units on one plot (as for commands). The exe checks an
//! action against the selection (a `CvSelectionGroup` of the selected units), so do these, with
//! the ports in [`crate::selection`]. Each action carries the command that performs it (`cmd`,
//! the canonical request form), so a client (or the fuzz test) can send it as is.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::path::PathFinder;
use ffh_core::unit::CombatDetails;
use ffh_data::*;

use crate::command::Command;
use crate::json::Json;
use crate::query::{invalid, QueryErr};
use crate::selection::{self, InterfaceMode};
use crate::view::map::plot_at;
use crate::view::{unit_json, Viewer};

/// A selection of the human's units: non-empty, distinct, its own, on one plot.
pub fn check_selection(v: &Viewer, units: &[UnitId]) -> Result<(), QueryErr> {
    let g = v.g;
    if units.is_empty() {
        return Err(invalid("field `units`: empty selection"));
    }
    for (i, &u) in units.iter().enumerate() {
        match g.units.get(u) {
            None => return Err(QueryErr::Gone),
            Some(unit) if unit.owner != v.h => return Err(QueryErr::NotOwner),
            Some(_) => {}
        }
        if units[..i].contains(&u) {
            return Err(invalid(format!("field `units`: unit {} twice", u.0)));
        }
    }
    let plot = g.unit_plot(units[0]);
    if units.iter().any(|&u| g.unit_plot(u) != plot) {
        return Err(invalid("field `units`: the selected units are on different plots"));
    }
    Ok(())
}

/// The missions whose data is a plot the client picks: the exe sends them from an interface mode
/// ([`selection::InterfaceMode`]), never from a plain mission button.
pub const TARGET_MISSIONS: [MissionType; 8] = [
    MissionType::MISSION_MOVE_TO,
    MissionType::MISSION_ROUTE_TO,
    MissionType::MISSION_AIRLIFT,
    MissionType::MISSION_NUKE,
    MissionType::MISSION_RECON,
    MissionType::MISSION_PARADROP,
    MissionType::MISSION_AIRBOMB,
    MissionType::MISSION_RANGE_ATTACK,
];

fn mission_cmd(units: &[UnitId], m: MissionType, data1: i32, data2: i32) -> Json {
    Command::Mission { units: units.to_vec(), mission: m, data1, data2, flags: 0, append: false, declare_war: None, confirm_end_siege: false }.to_json()
}

fn command_cmd(units: &[UnitId], c: CommandType, data1: i32, data2: i32) -> Json {
    Command::DoCommand { units: units.to_vec(), command: c, data1, data2, alt: false, confirmed: false }.to_json()
}

/// Use the same gate as a single-unit menu, including free picks and commissioned armies.
pub(super) fn can_choose_promotion(g: &Game, u: UnitId) -> bool {
    let unit = &g.units[u];
    if (!unit.promotion_ready && unit.free_promotion_pick <= 0) || g.unit_promotion_is_automatic(u) {
        return false;
    }
    let legal = |p: PromotionType| selection::can_do_command(g, &[u], CommandType::COMMAND_PROMOTION, p.idx() as i32, -1, false);
    if g.unit_uses_training(u) {
        g.unit_promotion_options(u).into_iter().any(legal)
    } else {
        g.d.promotions.keys().any(legal)
    }
}

/// The actions of a selection: every action the exe would show (`canHandleAction` with
/// `bTestVisible`), `enabled` when it can be done now. Kinds: `mission` (no data or a typed
/// one: build, spread, join, construct, lead), `target` (an interface mode, `mode`, whose
/// mission needs a plot: `targets` lists the valid plots in range, or `any` for go-to and
/// route-to), `command`, `spell`, `promotion`, `upgrade` (with `price`), `load` (with the
/// `transports`), `army` (this game's armies).
///
/// A `target` action's `cmd` carries its first listed target, or the selection's own plot as a
/// placeholder (with `any`, or when no target is in range): the client puts the picked plot in
/// (`x`, `y` of a `move`, `data1`, `data2` of a `mission`). GO_TO's command is `move`, as the exe
/// moves through `selectionListMove` (the declare-war question).
pub fn actions(v: &Viewer, units: &[UnitId]) -> Vec<Json> {
    let g = v.g;
    let d = g.d;
    // City guards take no orders (docs/SIEGES.md): a selection of guards has no action.
    if !units.is_empty() && units.iter().all(|&u| g.unit_is_city_guard(u)) {
        return Vec::new();
    }
    let plot = selection::plot(g, units);
    let (px, py) = g.map.xy(plot);
    let mut out = Vec::new();
    let mut push = |kind: &str, enabled: bool, cmd: Json, extra: Json| {
        let mut j = crate::jobj! { "kind" => kind, "enabled" => enabled };
        if let Json::Obj(m) = extra {
            for (k, x) in m {
                j.set(&k, x);
            }
        }
        j.set("cmd", cmd);
        out.push(j);
    };
    let can = |m: MissionType, d1: i32, d2: i32, visible: bool| selection::can_start_mission(g, units, m, d1, d2, plot, visible);

    // Missions.
    for i in 0..MissionType::NUM {
        let m = MissionType::from_usize(i);
        if !selection::is_player_mission(m) || m == MissionType::MISSION_ESPIONAGE {
            continue;
        }
        // Civ4's Sea Patrol (a sentry for ships) does nothing for who holds a sea: the human is
        // offered Patrol (`MISSION_PLUNDER`) instead (docs/NAVAL.md, 4.8; the rules keep it).
        if m == MissionType::MISSION_SEAPATROL {
            continue;
        }
        let typed: Option<usize> = match m {
            MissionType::MISSION_BUILD => Some(d.builds.len()),
            MissionType::MISSION_SPREAD => Some(d.religions.len()),
            MissionType::MISSION_SPREAD_CORPORATION => Some(d.corporations.len()),
            MissionType::MISSION_JOIN => Some(d.specialists.len()),
            MissionType::MISSION_CONSTRUCT => Some(d.buildings.len()),
            _ => None,
        };
        if TARGET_MISSIONS.contains(&m) {
            continue; // the interface modes, below
        }
        match (m, typed) {
            (MissionType::MISSION_LEAD, _) => {
                // The LEADUNIT popup: one button per unit the great commander can lead.
                for &t in &g.map.plots[plot].units {
                    if g.units[t].owner == v.h && !units.contains(&t) && can(m, t.0 as i32, -1, false) {
                        push("mission", true, mission_cmd(units, m, t.0 as i32, -1), crate::jobj! { "mission" => Json::idx(m), "data1" => t });
                    }
                }
            }
            (_, Some(n)) => {
                for k in 0..n {
                    let k = k as i32;
                    if !can(m, k, -1, true) {
                        continue;
                    }
                    let enabled = can(m, k, -1, false);
                    let mut extra = crate::jobj! { "mission" => Json::idx(m), "data1" => k };
                    if m == MissionType::MISSION_BUILD {
                        let b = BuildType::from_usize(k as usize);
                        let (mut now, mut then) = (0, 0);
                        for &u in units {
                            if g.unit_get_build_type(u) != Some(b) {
                                now += g.unit_work_rate(u, false);
                                then += g.unit_work_rate(u, true);
                            }
                        }
                        extra.set("turns", g.plot_get_build_turns_left(plot, b, now, then));
                        extra.set("cost", g.player_get_build_cost(v.h, plot, b));
                    }
                    if !enabled {
                        extra.set("why", crate::view::reasons::mission_refusal(g, units, m, k, -1, plot));
                    }
                    push("mission", enabled, mission_cmd(units, m, k, -1), extra);
                }
            }
            (MissionType::MISSION_PLUNDER, _) => {
                // Patrol (docs/NAVAL.md, 4.2 and 10): its rule as the tooltip, and the sea's state
                // after it.
                if can(m, -1, -1, true) {
                    let mut help = crate::view::seas::patrol_rule(g);
                    for line in crate::view::seas::patrol_preview(v, units, plot) {
                        help.push_str("[NEWLINE]");
                        help.push_str(&line);
                    }
                    let enabled = can(m, -1, -1, false);
                    let mut extra = crate::jobj! { "mission" => Json::idx(m), "help" => help };
                    if !enabled {
                        extra.set("why", crate::view::reasons::mission_refusal(g, units, m, -1, -1, plot));
                    }
                    push("mission", enabled, mission_cmd(units, m, -1, -1), extra);
                }
            }
            _ => {
                if can(m, -1, -1, true) {
                    let enabled = can(m, -1, -1, false);
                    let mut extra = crate::jobj! { "mission" => Json::idx(m) };
                    if !enabled {
                        extra.set("why", crate::view::reasons::mission_refusal(g, units, m, -1, -1, plot));
                    }
                    push("mission", enabled, mission_cmd(units, m, -1, -1), extra);
                } else if let Some((t, _)) = crate::view::raid_war::mission_asks_war(g, units, m, plot) {
                    // The raid war (docs/RAIDS.md, 13.14): a Pillage or a Bombard it alone refuses
                    // is offered, saying that it declares war (the order asks first); disabled,
                    // with the reason, when the declaration itself is refused.
                    let us = g.players[v.h].team;
                    let mut extra = crate::jobj! { "mission" => Json::idx(m), "help" => crate::view::raid_war::declares_war_line(g, t), "war" => t };
                    let refusal = g.team_declare_war_refusal(us, t);
                    if let Some(r) = refusal {
                        extra.set("why", crate::view::reasons::war_refusal_text(g, us, t, r));
                    }
                    push("mission", refusal.is_none(), mission_cmd(units, m, -1, -1), extra);
                } else if m == MissionType::MISSION_PILLAGE {
                    // Raids (docs/RAIDS.md, section 7): a pillage the fields rule refuses is shown
                    // disabled, with its reason (refused for any other reason, it is not shown).
                    // So is one the raid war refuses when no question can be asked (13.14): with
                    // no moves left, that is its reason.
                    use ffh_core::unit::order_refusal::MissionRefusal;
                    let why = units.iter().find_map(|&u| match g.unit_pillage_reason(u, plot) {
                        Some(r @ (MissionRefusal::Fields | MissionRefusal::RaidWarPillage)) => Some((u, r)),
                        _ => None,
                    });
                    if let Some((u, r)) = why {
                        let why = crate::view::reasons_orders::mission_refusal_text(g, u, plot, None, crate::view::raid_war::refusal_shown(g, u, r));
                        push("mission", false, mission_cmd(units, m, -1, -1), crate::jobj! { "mission" => Json::idx(m), "why" => why });
                    }
                } else if m == MissionType::MISSION_BOMBARD {
                    // The raid war (docs/RAIDS.md, 13.14): a bombard refused because the only city in
                    // reach is a raid war's, when no question can be asked, is shown disabled: with
                    // no moves left, that is its reason.
                    use ffh_core::unit::order_refusal::MissionRefusal;
                    if let Some(&u) = units.iter().find(|&&u| g.unit_bombard_refusal(u, plot) == Some(MissionRefusal::RaidWarCity)) {
                        let why = crate::view::reasons_orders::mission_refusal_text(g, u, plot, None, crate::view::raid_war::refusal_shown(g, u, MissionRefusal::RaidWarCity));
                        push("mission", false, mission_cmd(units, m, -1, -1), crate::jobj! { "mission" => Json::idx(m), "why" => why });
                    }
                }
            }
        }
        // This game's outposts (docs/NAVAL.md, 9.2): the founder's second action, with the site
        // rule as its reason when it cannot.
        if m == MissionType::MISSION_FOUND {
            if let Some(&f) = units.iter().find(|&&u| g.unit_founds_outposts(u)) {
                let outpost = ffh_core::outposts::FOUND_OUTPOST;
                let enabled = can(m, outpost, -1, false);
                let rule = format!("Founds an outpost: on another landmass than your capital's, next to the ocean. Population {} at most, works the 8 plots around it, builds nothing, pays no maintenance; its resources reach you while its lane to a home port is open.", g.d.defines.outpost_max_pop);
                let help = match (enabled, g.unit_found_outpost_refusal(f, plot, false)) {
                    (false, Some(why)) => format!("{rule}[NEWLINE]{why}"),
                    _ => rule,
                };
                push("mission", enabled, mission_cmd(units, m, outpost, -1), crate::jobj! { "mission" => Json::idx(m), "data1" => outpost, "outpost" => true, "help" => help });
            }
        }
    }

    // Interface modes (the exe's go-to, route-to, range attack, air ... buttons): shown, and so
    // enabled, when `canDoInterfaceMode`; the plot is the client's pick, among those that pass
    // `canDoInterfaceModeAt` and the mission check (any plot for go-to and route-to).
    for mode in InterfaceMode::ALL {
        if !selection::can_do_interface_mode(g, units, mode) {
            continue;
        }
        let m = mode.mission();
        let ok = |t: PlotIdx| {
            let (tx, ty) = g.map.xy(t);
            selection::can_do_interface_mode_at(g, units, mode, t) && can(m, tx, ty, false)
        };
        let targets: Option<Vec<(i32, i32)>> = match mode {
            InterfaceMode::GoTo | InterfaceMode::RouteTo => None,
            InterfaceMode::Airlift => Some(g.players[v.h].cities.iter().map(|&c| g.city_plot(c)).filter(|&t| ok(t)).map(|t| g.map.xy(t)).collect()),
            _ => {
                let range = units.iter().map(|&u| g.unit_air_range(u).max(g.unit_nuke_range(u)).max(g.unit_get_drop_range(u))).max().unwrap_or(0).max(0);
                let mut out = Vec::new();
                for dy in -range..=range {
                    for dx in -range..=range {
                        if let Some(t) = g.plot_xy(px, py, dx, dy) {
                            if v.plot_revealed(t) && ok(t) && !out.contains(&g.map.xy(t)) {
                                out.push(g.map.xy(t));
                            }
                        }
                    }
                }
                Some(out)
            }
        };
        // The raid war (docs/RAIDS.md, 13.14): a strike with no target but a raid war's city in
        // reach is shown disabled, with its reason.
        let raid_only = matches!(mode, InterfaceMode::RangeAttack | InterfaceMode::AirStrike | InterfaceMode::AirBomb)
            && targets.as_ref().is_some_and(|t| t.is_empty())
            && {
                let range = units.iter().map(|&u| g.unit_air_range(u).max(1)).max().unwrap_or(1);
                (-range..=range).flat_map(|dy| (-range..=range).map(move |dx| (dx, dy))).filter_map(|(dx, dy)| g.plot_xy(px, py, dx, dy)).any(|t| v.plot_revealed(t) && units.iter().any(|&u| g.unit_raid_war_city_at(u, t)))
            };
        let (tx, ty) = targets.as_ref().and_then(|t| t.first().copied()).unwrap_or((px, py));
        let cmd = if mode == InterfaceMode::GoTo {
            Command::Move { units: units.to_vec(), x: tx, y: ty, append: false, declare_war: None, confirm_end_siege: false }.to_json()
        } else {
            mission_cmd(units, m, tx, ty)
        };
        let mut extra = crate::jobj! { "mode" => mode.name(), "mission" => Json::idx(m) };
        match targets {
            None => {
                extra.set("any", true);
            }
            Some(t) => {
                extra.set("targets", Json::Arr(t.into_iter().map(|(x, y)| crate::jarr![x, y]).collect()));
            }
        }
        if raid_only {
            extra.set("why", ffh_core::raid_war::RAID_NO_CITY);
        }
        push("target", !raid_only, cmd, extra);
    }

    // The Break ice order (docs/PORTING.md, "Changes from FFH2"): a `target` action of its own
    // mode, listed with the orders only where a selected ship has a target (none: not listed);
    // disabled, with the reason, while the ship is held in place.
    if let Some((enabled, cmd, extra)) = break_ice_action(v, units) {
        push("target", enabled, cmd, extra);
    }

    // Cleanse and Defile (docs/ARMAGEDDON_EVENTS.md), where a selected unit stands on the site of
    // a running event.
    for (enabled, cmd, extra) in doom_actions(v, units) {
        push("doom", enabled, cmd, extra);
    }

    // Commands without data.
    for i in 0..CommandType::NUM {
        let c = CommandType::from_usize(i);
        if matches!(
            c,
            CommandType::COMMAND_PROMOTION
                | CommandType::COMMAND_UPGRADE
                | CommandType::COMMAND_AUTOMATE
                | CommandType::COMMAND_AUTOMATE_SPELL
                | CommandType::COMMAND_HOTKEY
                | CommandType::COMMAND_CAST
                | CommandType::COMMAND_LOAD_UNIT
        ) {
            continue;
        }
        if !selection::can_do_command(g, units, c, -1, -1, true) {
            continue;
        }
        let enabled = selection::can_do_command(g, units, c, -1, -1, false);
        let mut extra = crate::jobj! { "command" => Json::idx(c), "confirm" => d.commands[c].confirm_command, "all" => d.commands[c].all };
        if c == CommandType::COMMAND_LOAD {
            let transports = if enabled { selection::load_targets(g, units) } else { Vec::new() };
            extra.set("transports", transports);
            push("load", enabled, command_cmd(units, c, -1, -1), extra);
        } else {
            push("command", enabled, command_cmd(units, c, -1, -1), extra);
        }
    }

    // Automation (the exe's automate buttons, one per CvAutomateInfo with `bVisible`): shown when
    // `canDoCommand(COMMAND_AUTOMATE, eAutomate, bTestVisible)`. FfH's automatic terraforming
    // (Python `AI_MageTurn`) has no AI here, so it is not offered.
    for a in d.automates.keys() {
        if a == AutomateType::AUTOMATE_TERRAFORMING {
            continue;
        }
        let k = a.idx() as i32;
        if !selection::can_do_command(g, units, CommandType::COMMAND_AUTOMATE, k, -1, true) {
            continue;
        }
        let enabled = selection::can_do_command(g, units, CommandType::COMMAND_AUTOMATE, k, -1, false);
        push("automate", enabled, command_cmd(units, CommandType::COMMAND_AUTOMATE, k, -1), crate::jobj! { "command" => Json::idx(CommandType::COMMAND_AUTOMATE), "automate" => Json::idx(a) });
    }

    // Spells. World spells are the empire's, not the selection's: they are cast from the top
    // bar's world actions ([`world_actions`]).
    for s in d.spells.keys() {
        let k = s.idx() as i32;
        // A card's world spell (`once`) is the empire's too (docs/CARDS.md), unless the unit
        // casting it matters (`cast_from_selection`: Astral Leap; the Khazad's The Delve, a world
        // spell, also stays among the world actions).
        if (d.spells[s].global && !d.spells[s].cast_from_selection) || d.spells[s].world_action || (d.spells[s].once && !d.spells[s].cast_from_selection) {
            continue;
        }
        let info = &d.spells[s];
        let help = crate::names::text(d, &info.base.help);
        let mut extra = crate::jobj! { "spell" => Json::idx(s), "global" => info.global, "once" => info.once, "causes_war" => info.causes_war, "help" => if help == info.base.help { "" } else { help } };
        // A conversion's price for its owner, who may pay less than the help's base cost
        // (Ingenuity): the client shows it in the cost line's place.
        if info.cost != 0 && info.convert_unit_type.is_some() {
            extra.set("price", g.player_spell_gold_cost(v.h, s));
        }
        // The Council of Esus costs more in a foreign city for each other one that has it.
        if let Some(&u) = units.first().filter(|_| info.spread_religion.is_some_and(|r| d.religions[r].betrayal)) {
            extra.set("price", g.unit_spell_gold_cost(u, s));
        }
        // The selected units for which the spell is relevant here ([`spell_relevant_here`]): the
        // spell is listed only for a selection with one, and its reason is one of theirs.
        let relevant: Vec<UnitId> = units.iter().copied().filter(|&u| spell_relevant_here(g, u, s)).collect();
        // A spell cast at a distance (docs/CARDS.md): its targets, for the first selected unit
        // that can cast it; the command is `cast_at` (at its first target, for the client to
        // replace).
        if info.target.is_some() {
            let Some(&first) = relevant.first() else { continue };
            let busy = selection::is_busy(g, units);
            let caster = (!busy).then(|| relevant.iter().copied().find(|&u| g.unit_can_cast_untargeted(u, s, false))).flatten();
            let shown = caster.unwrap_or(first);
            let targets = g.unit_spell_targets(shown, s);
            let (enabled, cmd) = targeted_action(v, shown, s, caster.is_some(), &targets, &mut extra);
            if busy {
                // (The selection's combat, which the caster's own reason does not see.)
                extra.set("why", crate::view::reasons::command_refusal(g, units, CommandType::COMMAND_CAST, k, -1));
            }
            push("spell", enabled, cmd, extra);
            continue;
        }
        // Wheeled City's Pack Up in an outpost of ours that holds its building (docs/NAVAL.md, 9.2):
        // shown disabled, with the reason.
        let pack_why = (info.py_requirement.starts_with("reqPackUp"))
            .then(|| g.map.plots[plot].plot_city.filter(|&c| g.cities.contains(c) && g.cities[c].owner == v.h && g.cities[c].outpost))
            .flatten()
            .filter(|&c| info.building_prereq.is_none_or(|b| g.city_num_building(c, b) > 0))
            .and_then(|c| g.city_pack_up_refusal(c));
        if let Some(why) = pack_why {
            extra.set("why", why);
            push("spell", false, command_cmd(units, CommandType::COMMAND_CAST, k, -1), extra);
            continue;
        }
        if relevant.is_empty() {
            continue;
        }
        let enabled = selection::can_do_command(g, units, CommandType::COMMAND_CAST, k, -1, false);
        // A spell shown but not castable now says why: the refusal of the first selected unit
        // for which it is relevant here (the selection's combat first).
        if !enabled && extra.get("why").is_none() {
            let who: &[UnitId] = match relevant.first() {
                Some(u) if !selection::is_busy(g, units) => std::slice::from_ref(u),
                _ => units,
            };
            let why = crate::view::reasons::command_refusal(g, who, CommandType::COMMAND_CAST, k, -1);
            if !why.is_empty() {
                extra.set("why", why);
            }
        }
        // Explore Lair: the odds for the selected units that can cast it (each explores in turn).
        if info.py_result.starts_with("spellExploreLair") {
            let casters: Vec<UnitId> = relevant.clone();
            if let Some(explore) = crate::view::explore::explore_json(v, plot, &casters) {
                extra.set("explore", explore);
            }
        }
        push("spell", enabled, command_cmd(units, CommandType::COMMAND_CAST, k, -1), extra);
    }

    // Bound summons (docs/ENGAGEMENTS.md, "Summons"): one button per summon the selection's
    // casters know, the strongest first: Release for one bound to every caster that knows it,
    // else Bind. Neither takes a move or the turn's cast.
    for (s, bound) in summon_choices(g, v.h, units) {
        let (label, spell, bind) = if bound {
            ("Release", None, "Your casters lose this [KW=KEYWORD_BOUND_SUMMON]bound summon[\\KW] until you bind one again.")
        } else {
            ("Bind", Some(s), "Your casters' [KW=KEYWORD_BOUND_SUMMON]bound summon[\\KW] becomes this one.")
        };
        // (Named for its unit: "Bind: Air Elemental".)
        let name = d.spells[s].create_unit_type.map_or_else(|| crate::names::display(d, s).to_string(), |t| crate::names::display(d, t).to_string());
        let extra = crate::jobj! { "spell" => Json::idx(s), "label" => format!("{label}: {name}"), "bind" => bind, "bound" => bound };
        push("spell", true, Command::BindSummon { units: units.to_vec(), spell }.to_json(), extra);
    }

    // Combine the eligible units' offers without rerolling or leaking unoffered training.
    let offers = if units.iter().all(|&u| g.unit_uses_training(u)) {
        let mut ids: Vec<_> = units.iter().flat_map(|&u| g.unit_promotion_options(u)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    } else {
        d.promotions.keys().collect()
    };
    for p in offers {
        let k = p.idx() as i32;
        if selection::can_do_command(g, units, CommandType::COMMAND_PROMOTION, k, -1, true) {
            let enabled = selection::can_do_command(g, units, CommandType::COMMAND_PROMOTION, k, -1, false);
            let training = match d.promotions[p].training {
                Some(Training::Primary(_)) => Some("archetype"),
                Some(Training::Sphere(..)) => Some("primary sphere"),
                Some(Training::SecondSphere(..)) => Some("secondary sphere"),
                Some(Training::Specialty(_)) => Some("specialty"),
                _ if d.card_promotions.contains(&p) && units.iter().any(|&u| g.unit_uses_training(u)) => Some("card ability"),
                _ => None,
            };
            push("promotion", enabled, command_cmd(units, CommandType::COMMAND_PROMOTION, k, -1), crate::jobj! { "promotion" => Json::idx(p), "training" => training });
        }
    }

    // Upgrades (with the head's price).
    for t in d.units.keys() {
        let k = t.idx() as i32;
        if selection::can_do_command(g, units, CommandType::COMMAND_UPGRADE, k, -1, true) {
            let enabled = selection::can_do_command(g, units, CommandType::COMMAND_UPGRADE, k, -1, false);
            let price: i32 = units.iter().filter(|&&u| g.unit_can_upgrade(u, Some(t), true)).map(|&u| g.unit_upgrade_price(u, t)).sum();
            let retrain = units.iter().any(|&u| {
                g.unit_can_upgrade(u, Some(t), true) && g.unit_type_role(t).is_none() && g.unit_career(u).primary.is_some_and(|p| !g.training_fits_type(t, p))
            });
            push("upgrade", enabled, command_cmd(units, CommandType::COMMAND_UPGRADE, k, -1), crate::jobj! {
                "unit" => Json::idx(t), "price" => price, "retrain" => retrain,
            });
        }
    }

    // This game's armies (docs/ARMIES.md): form, split, join or merge, garrison, disband,
    // upgrade all. Only for a selection of army units (heroes, summons and animals move on their
    // own), or of ships that serve in fleets (docs/NAVAL.md, section 7).
    if g.army_units_plot(v.h, units).is_ok() {
        for (enabled, cmd, extra) in army_actions(v, units, plot) {
            push("army", enabled, cmd, extra);
        }
    }

    // Trade (docs/TRADE.md, 3.2): a Caravan in no route: Establish route (the dialog), disabled
    // with the rules' reason where it cannot be the origin of one.
    if let Some(a) = crate::view::trade::establish_action(v, units) {
        out.push(a);
    }
    // Refit route (docs/TRADE.md, 5): in the origin of a route of the human's.
    out.extend(crate::view::trade::refit_actions(v, units));

    // A worker under a governed civic (docs/EMPIRE.md, section 6): its orders, its cargo moves and
    // its automation are shown disabled with the rule as the reason (`City States: workers are
    // automated.`); Delete, its spells, promotions and upgrades stay the player's. The rules hide
    // the automations and Stop automation of such a worker: they are listed here.
    if let Some(why) = crate::command::worker_order_refusal(g, units) {
        let stop = CommandType::COMMAND_STOP_AUTOMATION;
        // (A mixed selection may list them already: once each.)
        let listed = |out: &[Json], kind: &str, key: &str, k: usize| out.iter().any(|j| j.get("kind").and_then(Json::as_str) == Some(kind) && j.get(key).and_then(Json::as_i64) == Some(k as i64));
        if units.iter().any(|&u| g.unit_is_automated(u)) && !listed(&out, "command", "command", stop.idx()) {
            out.push(crate::jobj! { "kind" => "command", "enabled" => false, "command" => Json::idx(stop), "confirm" => d.commands[stop].confirm_command, "all" => d.commands[stop].all, "cmd" => command_cmd(units, stop, -1, -1) });
        }
        for a in d.automates.keys() {
            if a == AutomateType::AUTOMATE_TERRAFORMING || listed(&out, "automate", "automate", a.idx()) || !units.iter().any(|&u| g.unit_automate_refusal_unlocked(u, a).is_none()) {
                continue;
            }
            let c = CommandType::COMMAND_AUTOMATE;
            out.push(crate::jobj! { "kind" => "automate", "enabled" => false, "command" => Json::idx(c), "automate" => Json::idx(a), "cmd" => command_cmd(units, c, a.idx() as i32, -1) });
        }
        for j in &mut out {
            let held = match j.get("kind").and_then(Json::as_str) {
                // (Break ice is no work: the player's, as the spells.)
                Some("target") => j.get("mode").and_then(Json::as_str) != Some(BREAK_ICE_MODE),
                Some("mission" | "load" | "automate") => true,
                Some("command") => j.get("command").and_then(Json::as_i64).is_some_and(|c| crate::command::worker_locked_command(CommandType::from_usize(c as usize))),
                _ => false,
            };
            if held {
                j.set("enabled", false);
                j.set("why", why.clone());
            }
        }
    }

    out
}

/// The command and the fields of a spell cast at a distance (docs/CARDS.md): `target_kind`, the
/// `targets` of `caster` ([`crate::view::cards::targets_json`]), `why` when it cannot be cast
/// (`can`: the caster can cast it now, whatever its target), and a `cast_at` command at its first
/// target (the client puts the picked one in). Returns whether it is enabled, and the command.
/// The summons the casters among `units` (player `h`'s) know, the strongest first, each with
/// whether it is bound to every one of them that knows it.
fn summon_choices(g: &Game, h: PlayerId, units: &[UnitId]) -> Vec<(SpellType, bool)> {
    let mut out: Vec<(SpellType, bool)> = Vec::new();
    for &u in units {
        if !g.units.contains(u) || g.units[u].owner != h {
            continue;
        }
        for s in g.unit_known_summons(u) {
            let bound = g.unit_bound_summon(u) == Some(s);
            match out.iter_mut().find(|(t, _)| *t == s) {
                Some(e) => e.1 &= bound,
                None => out.push((s, bound)),
            }
        }
    }
    out.sort_by_key(|&(s, _)| std::cmp::Reverse(g.d.battle_summon_strength(s)));
    out
}

/// Why unit `u` of the human's cannot start to cleanse (or `defile`) the event it stands at, as a
/// sentence; `None` when it can.
pub fn doom_act_refusal(g: &Game, u: UnitId, defile: bool) -> Option<String> {
    if g.unit_in_route(u) || selection::is_busy(g, &[u]) {
        return Some("A selected unit is in combat or on a trade route.".to_string());
    }
    if let Some((_, a)) = g.unit_doom_acting(u).filter(|(_, a)| a.defile == defile) {
        return Some(format!("Under way: {} left.", if a.left == 1 { "1 turn".to_string() } else { format!("{} turns", a.left) }));
    }
    g.unit_doom_act_refusal(u, defile).map(|r| crate::view::reasons::doom_act_refusal_text(g, r))
}

/// The Cleanse and Defile actions of a selection (`doom` action fields: `doom` (`cleanse` or
/// `defile`), `label`, `help`, `reminders`, `why` when disabled), each with whether it is enabled
/// and its `doom_act` command, for the first selected unit that can do it; none when no selected unit
/// that could hold a site stands on a running event's.
fn doom_actions(v: &Viewer, units: &[UnitId]) -> Vec<(bool, Json, Json)> {
    let g = v.g;
    let d = g.d;
    let able: Vec<UnitId> = units.iter().copied().filter(|&u| g.unit_can_hold_site(u) && g.unit_plot_opt(u).is_some_and(|q| g.doom_event_at(q).is_some())).collect();
    let Some(&first) = able.first() else { return Vec::new() };
    let slot = g.unit_plot_opt(first).and_then(|q| g.doom_event_at(q));
    let Some((c, _)) = slot.and_then(|i| g.doom_slot_card(i)) else { return Vec::new() };
    let text = |suffix: &str| crate::names::text(d, &format!("TXT_KEY_{}_{suffix}", c.key)).to_string();
    use ffh_core::deck::doom::DoomState;
    let turns = ffh_core::deck::doom::ACT_TURNS;
    let golden = |end| slot.and_then(|i| crate::view::cards::golden_age_line(g, g.units[first].owner, g.doom.slots[i].threshold, end));
    [false, true]
        .into_iter()
        .map(|defile| {
            // The unit already at it, else the first that can start.
            let acting = able.iter().copied().find(|&u| g.unit_doom_acting(u).is_some_and(|(_, a)| a.defile == defile));
            let u = acting.or_else(|| able.iter().copied().find(|&u| doom_act_refusal(g, u, defile).is_none())).unwrap_or(first);
            let refusal = doom_act_refusal(g, u, defile);
            let keyword = d.t::<KeywordType>(if defile { "KEYWORD_DEFILE" } else { "KEYWORD_CLEANSE" });
            let mut extra = crate::jobj! {
                "doom" => if defile { "defile" } else { "cleanse" },
                "label" => format!("{} ({turns} turns)", if defile { "Break seal" } else { "Restore seal" }),
                "help" => if defile {
                    let reward = [Some(format!("Your reward: {}", text("DEFILED"))), golden(DoomState::Failed), Some(format!("The seal breaks: {}", text("FAILED")))];
                    reward.into_iter().flatten().collect::<Vec<_>>().join("\n")
                } else {
                    [Some(text("CLEANSED")), golden(DoomState::Cleansed)].into_iter().flatten().collect::<Vec<_>>().join("\n")
                },
                "reminders" => crate::view::keywords::reminders(d, [keyword]),
            };
            if let Some(why) = &refusal {
                extra.set("why", why.clone());
            }
            (refusal.is_none(), Command::DoomAct { unit: u, defile }.to_json(), extra)
        })
        .collect()
}

/// The `mode` of the Break ice order's `target` action.
pub const BREAK_ICE_MODE: &str = "BREAK_ICE";

/// The Break ice order of a selection (`target` action fields: `mode` [`BREAK_ICE_MODE`], `label`,
/// `help`, `targets` `[[x, y], ...]`, `why` when disabled), with whether it is enabled and its
/// `break_ice` command (at its first target; the client puts the picked one in). For the first
/// selected ship with a target where it stands, preferring one that can start it now; `None`
/// when no selected ship has a target (a land unit, a ship away from Sea Ice).
fn break_ice_action(v: &Viewer, units: &[UnitId]) -> Option<(bool, Json, Json)> {
    let g = v.g;
    let d = g.d;
    let ships: Vec<(UnitId, Vec<PlotIdx>)> = units.iter().filter(|&&u| !g.unit_in_route(u)).map(|&u| (u, g.unit_break_ice_targets(u))).filter(|(_, t)| !t.is_empty()).collect();
    let (ship, targets) = ships.iter().find(|(u, t)| g.unit_break_ice_refusal(*u, t[0]).is_none()).or(ships.first())?.clone();
    let busy = selection::is_busy(g, units);
    let refusal = g.unit_break_ice_refusal(ship, targets[0]);
    let (x, y) = g.map.xy(targets[0]);
    let mut extra = crate::jobj! {
        "mode" => BREAK_ICE_MODE,
        "label" => crate::names::text(d, "TXT_KEY_ORDER_BREAK_ICE"),
        "help" => crate::names::text(d, "TXT_KEY_ORDER_BREAK_ICE_HELP"),
        "targets" => Json::Arr(targets.iter().map(|&t| { let (tx, ty) = g.map.xy(t); crate::jarr![tx, ty] }).collect()),
    };
    if busy {
        extra.set("why", "A selected unit is in combat.");
    } else if let Some(r) = refusal {
        extra.set("why", crate::view::reasons::break_ice_refusal_text(g, ship, r));
    }
    let cmd = Command::BreakIce { unit: ship, x, y }.to_json();
    Some((!busy && refusal.is_none(), cmd, extra))
}

/// Whether the unit panel lists spell `s` for unit `u` (the owner's request of 2026-12-17: a spell
/// the place makes irrelevant is not shown): `u` could cast it where it stands if it were fresh
/// (`Game::unit_cast_refusal_fresh` passes, or refuses only for the moment:
/// `SpellRefusal::is_momentary`), and it is in no trade route (whose caravans take no orders).
/// The unit panel shows such a spell disabled while a momentary check refuses it.
pub fn spell_relevant_here(g: &Game, u: UnitId, s: SpellType) -> bool {
    !g.unit_in_route(u) && g.unit_cast_refusal_fresh(u, s).is_none_or(|r| r.is_momentary())
}

fn targeted_action(v: &Viewer, caster: UnitId, s: SpellType, can: bool, targets: &[ffh_core::structs::SpellTarget], extra: &mut Json) -> (bool, Json) {
    let g = v.g;
    let kind = g.d.spells[s].target.expect("a targeted spell");
    extra.set("target_kind", crate::view::cards::target_kind_name(kind));
    extra.set("targets", crate::view::cards::targets_json(v, caster, s, targets));
    let enabled = can && !targets.is_empty();
    if !can {
        extra.set("why", crate::view::reasons::cast_refusal(g, caster, s));
    } else if targets.is_empty() {
        extra.set("why", "No valid target now.");
    }
    // A placeholder target of the kind (the client replaces it with the pick).
    let target = targets.first().map(|&t| crate::command::TargetRef::of(g, t)).unwrap_or(match kind {
        SpellTargetKind::Plot => {
            let (x, y) = (g.units[caster].x, g.units[caster].y);
            crate::command::TargetRef::Plot(x, y)
        }
        SpellTargetKind::City => crate::command::TargetRef::City(CityId(0)),
        SpellTargetKind::Unit => crate::command::TargetRef::Unit(caster),
        SpellTargetKind::Player => crate::command::TargetRef::Player(v.h),
        SpellTargetKind::Choice => crate::command::TargetRef::Choice(0),
    });
    (enabled, Command::CastAt { unit: caster, spell: s, target, confirmed: false }.to_json())
}

/// The reason a pending world spell cannot be cast now (docs/CARDS.md, "World rituals").
pub const NO_TARGET_PENDING: &str = "No valid target now. It stays pending.";

/// The actions of the whole empire, offered in the top bar rather than on a selection: its world
/// spell while its cast is pending (docs/CARDS.md, "World rituals": `pending`, `label` `Cast
/// <spell>` or `Place <spell>`; nothing otherwise) and its cards' world spells (`once`, docs/CARDS.md). The rules cast a
/// spell through a unit, so each action names the unit it is cast through (`caster`): one that can
/// cast it now, preferring one that loses no promotion by casting (Hidden, Invisible), then the
/// oldest. The world spells' effects reach the whole empire, whoever casts them. An action is listed
/// while some unit could cast it (`canCast` with `bTestVisible`), `enabled` when one can now (`why`: why not); a card's world spell stays listed
/// once cast (`cast`, never enabled again). A spell cast at a distance carries its targets
/// (`target_kind`, `targets`) and a `cast_at` command.
pub fn world_actions(v: &Viewer) -> Json {
    let g = v.g;
    let d = g.d;
    let cast = CommandType::COMMAND_CAST;
    let mut out = Vec::new();
    for s in d.spells.keys() {
        let info = &d.spells[s];
        // A card's world spell whose caster matters is cast from a selection instead.
        if !info.global && !info.world_action && (!info.once || info.cast_from_selection) {
            continue;
        }
        let k = s.idx() as i32;
        let help = crate::names::text(d, &info.base.help);
        let mut j = crate::jobj! {
            "kind" => "spell",
            "spell" => Json::idx(s),
            "global" => info.global,
            "once" => info.once,
            "causes_war" => info.causes_war,
            "help" => if help == info.base.help { "" } else { help },
            // Placed by the player, no unit casting it (`place`: while its cast is pending).
            "place_on_charge" => info.place_on_charge,
        };
        // A card's world spell cast already: still the empire's, spent.
        if info.once && g.player_cast_once(v.h, s) {
            if !g.team_is_has_tech(v.team, info.tech_prereq) {
                continue;
            }
            j.set("enabled", false);
            j.set("cast", true);
            j.set("why", "Cast already: once a game.");
            j.set("caster", Json::Null);
            j.set("cmd", Json::Null);
            out.push(j);
            continue;
        }
        let busy = |u: UnitId| selection::is_busy(g, &[u]);
        // The targets are listed once, for the caster: not for every unit tried.
        let can = |u: UnitId, visible: bool| if info.target.is_some() { !busy(u) && g.unit_can_cast_untargeted(u, s, visible) } else { selection::can_do_command(g, &[u], cast, k, -1, visible) };
        let visible: Vec<UnitId> = g.players[v.h].units.iter().copied().filter(|&u| can(u, true)).collect();
        // The civilization's world spell (docs/CARDS.md, "World rituals"): listed only while its
        // cast is pending (its ritual completed, the spell not yet cast).
        let ritual = info.ritual_charge.filter(|&r| info.global && g.player_world_ritual(v.h) == Some(r) && !g.is_option(GameOptionType::GAMEOPTION_NO_WORLD_SPELLS));
        if ritual.is_some_and(|r| !g.player_world_ritual_pending(v.h, r)) {
            continue;
        }
        // Its ritual (the page writes no "once a game" line for it).
        j.set("ritual", Json::opt_idx(ritual));
        j.set("pending", ritual.is_some());
        let name = crate::names::display(d, s).into_owned();
        // A world spell the player places (`place_on_charge`: Wellspring), no unit casting it.
        if let Some(r) = ritual.filter(|_| info.place_on_charge) {
            crate::view::place::world_action(v, s, r, &mut j);
            out.push(j);
            continue;
        }
        if ritual.is_some() {
            j.set("label", format!("Cast {name}"));
        }
        // An untargeted world spell pending: it takes effect by itself (no unit yet, or its
        // requirement unmet).
        if ritual.is_some() && info.target.is_none() {
            j.set("enabled", false);
            j.set("cast", false);
            let mut why = "Pending. Takes effect at the end of a turn when it can.".to_string();
            let caster = g.players[v.h].units.iter().copied().find(|&u| g.unit_plot_opt(u).is_some() && !g.unit_is_city_guard(u));
            if let Some((u, unmet)) = caster.and_then(|u| g.py_cast_unmet(u, s).map(|r| (u, r))) {
                why.push(' ');
                why.push_str(&crate::view::reasons_spell::spell_unmet_text(g, u, s, unmet));
            }
            j.set("why", why);
            j.set("caster", Json::Null);
            j.set("cmd", Json::Null);
            out.push(j);
            continue;
        }
        if visible.is_empty() {
            // A pending cast that no unit of the human can make now: the button stays, disabled.
            if ritual.is_some() {
                j.set("enabled", false);
                j.set("cast", false);
                j.set("why", NO_TARGET_PENDING);
                j.set("caster", Json::Null);
                j.set("cmd", Json::Null);
                out.push(j);
            }
            continue;
        }
        let loses = |u: UnitId| d.promotions.keys().filter(|&p| g.units[u].has_promotion[p] && d.promotions[p].removed_by_casting).count();
        let caster = visible.iter().copied().filter(|&u| can(u, false)).min_by_key(|&u| (loses(u), u.0));
        j.set("cast", false);
        j.set("caster", caster);
        // Where the caster stands, by the human's nearest city (`in Prespur`, `near Prespur`;
        // null without a city): the tooltip's "Cast by your Adept near Prespur".
        j.set("caster_where", caster.and_then(|u| crate::view::near_own_city(v, g.units[u].x, g.units[u].y)));
        if info.target.is_some() {
            let targets = caster.map(|u| g.unit_spell_targets(u, s)).unwrap_or_default();
            let (enabled, cmd) = targeted_action(v, caster.unwrap_or(visible[0]), s, caster.is_some(), &targets, &mut j);
            j.set("enabled", enabled);
            j.set("cmd", cmd);
        } else {
            j.set("enabled", caster.is_some());
            if caster.is_none() {
                j.set("why", crate::view::reasons::cast_refusal(g, visible[0], s));
            }
            j.set("cmd", command_cmd(&[caster.unwrap_or(visible[0])], cast, k, -1));
        }
        // A pending cast with no valid target now: the turn may end; it stays pending.
        if ritual.is_some() && j.get("enabled").and_then(Json::as_bool) != Some(true) {
            j.set("why", NO_TARGET_PENDING);
        }
        out.push(j);
    }
    Json::Arr(out)
}

/// The army buttons of a selection of army units on `plot` (`army`: the action, `label`, `help`);
/// for ships, the fleet's (docs/NAVAL.md, section 7: form, split, join or merge, disband, upgrade
/// all; no garrison).
fn army_actions(v: &Viewer, units: &[UnitId], plot: PlotIdx) -> Vec<(bool, Json, Json)> {
    let g = v.g;
    let h = v.h;
    let mut out = Vec::new();
    let add = |out: &mut Vec<(bool, Json, Json)>, enabled: bool, cmd: Command, action: &str, label: String, help: &str| {
        out.push((enabled, cmd.to_json(), crate::jobj! { "army" => action, "label" => label, "help" => help }));
    };
    let fleet = g.unit_army_domain(units[0]) == Some(ffh_core::army::ArmyDomain::Sea);
    let military = !fleet && g.player_commission_civic(h).is_some();
    let noun = if fleet { "fleet" } else { "group" };
    let first = g.units[units[0]].army;
    // The group or army all the selected units are in, if one.
    let one = first.filter(|_| units.iter().all(|&u| g.units[u].army == first));
    let whole = one.is_some_and(|a| g.army_units(a).len() == units.len());
    // The banner selects the soldiers still under direct command. Keep army
    // administration (muster, commission, disband) available on that selection.
    // Movement and transfers still affect only the soldiers actually selected.
    let commands_army = whole || (military && one.is_some_and(|a| {
        let layouts = g.squad_layouts_at(h, plot);
        let crews: Vec<_> = layouts.iter().filter(|l| g.squad_hero(l).is_some()).collect();
        g.army_units(a).into_iter().all(|u| {
            let assigned = crews.iter().any(|l| l.cells.contains(&Some(u)));
            units.contains(&u) != assigned
        })
    }));
    let city = g.map.plots[plot].plot_city.filter(|&c| g.cities[c].owner == h);
    let is_army = one.is_some_and(|a| g.armies[a].commissioned);
    match one {
        Some(_) if !commands_army => add(&mut out,
            true,
            Command::ArmySplit { units: units.to_vec() },
            "split",
            format!("Split into a new {noun}"),
            if fleet {
                "The selected ships leave their fleet and form a new one here."
            } else if is_army {
                "The selected units leave this army and form a new group here."
            } else {
                "The selected units leave their group and form a new one here."
            },
        ),
        Some(_) => {}
        None => add(&mut out,
            true,
            Command::ArmyForm { units: units.to_vec() },
            "form",
            format!("Form a new {noun}"),
            if fleet {
                "The selected ships leave their fleets and form a new fleet, which moves as one."
            } else {
                "The selected units leave their groups or garrison and form a new group, which moves as one."
            },
        ),
    }
    for &b in &g.players[h].armies {
        if !g.armies.contains(b) || Some(b) == one || g.army_plot(b) != Some(plot) || g.army_is_fleet(b) != fleet {
            continue;
        }
        let name = &g.armies[b].name;
        // The whole of a group or army: one Merge button. An army takes in a group whichever of the
        // two is selected, so merging never ends the only army of the two (`Game::army_join`); else
        // the selected one stays.
        if let Some(a) = one.filter(|_| commands_army) {
            let (stays, goes) = if g.armies[b].commissioned && !is_army { (b, a) } else { (a, b) };
            let moved = g.army_units(goes);
            if moved.is_empty() {
                continue;
            }
            let (kept, gone) = (&g.armies[stays].name, &g.armies[goes].name);
            let mut help = format!("The {gone} joins the {kept}. Units on their way to it follow.");
            let mut extra = crate::jobj! { "army" => "merge", "label" => format!("Merge with the {name}") };
            if g.army_muster_city(goes).is_some() {
                help.push_str(&format!(" The muster of the {gone} ends."));
                if g.army_muster_from_pool(goes) {
                    extra.set("pool_progress", g.armies[goes].muster_progress);
                    extra.set("loses", gone.as_str());
                }
            }
            extra.set("help", help);
            out.push((true, Command::ArmyJoin { units: moved, army: stays }.to_json(), extra));
            continue;
        }
        let help = if fleet {
            "The selected ships join that fleet."
        } else if g.armies[b].commissioned {
            "The selected units join that army."
        } else {
            "The selected units join that group."
        };
        add(&mut out, true, Command::ArmyJoin { units: units.to_vec(), army: b }, "join", format!("Join the {name}"), help);
    }
    if let (Some(c), false) = (city, fleet) {
        if units.iter().any(|&u| g.units[u].army.is_some()) {
            add(&mut out,
                true,
                Command::ArmyGarrison { units: units.to_vec() },
                "garrison",
                format!("Join the garrison of {}", crate::view::city_name(g, c)),
                "The selected units stay in the city as its garrison; a garrison unit that leaves the city forms a group again.",
            );
        }
    }
    if let (Some(a), true) = (one, commands_army) {
        if fleet {
            // A fleet in port is disbanded there; at sea it sails to the nearest port it can
            // reach first.
            let to = g.army_disband_city(h, a);
            let label = match (to, city) {
                (Ok(_), Some(_)) => "Disband the fleet".to_string(),
                (Ok(c), None) => format!("Disband: sail to {}", crate::view::city_name(g, c)),
                (Err(_), _) => "Disband".to_string(),
            };
            let mut extra = crate::jobj! {
                "army" => "disband",
                "label" => label,
                "help" => if city.is_some() {
                    "Its ships stay in port, in no fleet."
                } else {
                    "The fleet's ships sail to the nearest of your ports they can reach; there they are ships in no fleet."
                },
            };
            if let Err(why) = to {
                extra.set("why", why);
            }
            out.push((to.is_ok(), Command::ArmyDisband { army: a }.to_json(), extra));
        } else {
            // Muster (docs/MUSTER.md): offered right on the unit panel whenever the group or army
            // stands in one of your cities (or holds an active muster), avoiding a detour to F5.
            let mustering = g.army_muster_city(a).is_some();
            if (city.is_some() || mustering) && g.armies[a].disband_to.is_none() {
                let refusal = g.army_muster_refusal(a);
                let paid = g.army_muster_paid_by(a);
                let mut extra = crate::jobj! {
                    "army" => "muster",
                    "army_id" => a,
                    "label" => "Muster…",
                    "help" => if paid.is_empty() {
                        if g.armies[a].commissioned { "Train units directly into this army.".to_string() } else { "Train units directly into this group.".to_string() }
                    } else {
                        paid
                    },
                };
                if let Some(why) = refusal {
                    extra.set("why", why);
                }
                out.push((refusal.is_none(), Json::Null, extra));
            }
            if mustering {
                let pool = g.army_muster_from_pool(a);
                let mut extra = crate::jobj! {
                    "army" => "end_muster",
                    "label" => "End muster",
                    "help" => if pool {
                        "End the muster. Unfinished orders and invested pool production are dropped."
                    } else {
                        "End the muster. Unfinished orders are withdrawn; their production stays in the city."
                    },
                };
                if pool {
                    extra.set("pool_progress", g.armies[a].muster_progress);
                }
                out.push((true, Command::ArmyStation { army: a, station: ffh_core::army::Station::None }.to_json(), extra));
            }
            // Military State (docs/MUSTER.md, section 5): Form army / Dissolve army directly from
            // the selected group or army.
            if g.armies[a].commissioned || g.player_commission_civic(h).is_some() {
                if g.armies[a].commissioned {
                    let mut extra = crate::jobj! {
                        "army" => "decommission",
                        "label" => "Dissolve army",
                        "help" => if mustering {
                            "The army becomes a group again. Its muster from the pool is dropped."
                        } else {
                            "The army becomes a group again. Its units stay together."
                        },
                    };
                    if mustering {
                        extra.set("pool_progress", g.armies[a].muster_progress);
                        extra.set("active_muster", true);
                    }
                    out.push((true, Command::ArmyDecommission { army: a }.to_json(), extra));
                } else {
                    let refusal = g.army_commission_refusal(a);
                    let mut extra = crate::jobj! {
                        "army" => "commission",
                        "label" => "Form army",
                        "help" => "This group becomes an army. The game forms its squads at each battle, and it musters from the pool.",
                    };
                    if let Some(why) = refusal.as_deref() {
                        extra.set("why", why);
                    }
                    out.push((refusal.is_none(), Command::ArmyCommission { army: a }.to_json(), extra));
                }
            }
            if city.is_none() {
                let to = g.army_disband_city(h, a);
                let mut extra = crate::jobj! {
                    "army" => "disband",
                    "label" => match to {
                        Ok(c) => format!("Disband: march to {}", crate::view::city_name(g, c)),
                        Err(_) => "Disband".to_string(),
                    },
                    "help" => if g.armies[a].commissioned {
                        "The army's units march to the nearest of your cities they can reach and join its garrison there."
                    } else {
                        "The group's units march to the nearest of your cities they can reach and join its garrison there."
                    },
                };
                if let Err(why) = to {
                    extra.set("why", why);
                }
                out.push((to.is_ok(), Command::ArmyDisband { army: a }.to_json(), extra));
            }
        }
        // Upgrade all: the units with an upgrade (with the gold), the most experienced first.
        let plan: Vec<(UnitId, UnitType)> = g.army_upgrade_order(a).into_iter().filter_map(|u| g.unit_best_upgrade(u, true).map(|t| (u, t))).collect();
        if !plan.is_empty() {
            let price: i32 = plan.iter().map(|&(u, t)| g.unit_upgrade_price(u, t)).sum();
            let now = plan.iter().any(|&(u, _)| g.unit_best_upgrade(u, false).is_some());
            add(&mut out,
                now,
                Command::ArmyUpgrade { army: a },
                "upgrade",
                format!("Upgrade all: {} unit{} ({price} gold)", plan.len(), if plan.len() == 1 { "" } else { "s" }),
                "Each unit takes its best upgrade, the most experienced first, while the gold lasts.",
            );
        }
        // Raids (docs/RAIDS.md, section 8): `Raid <city>` on an enemy city's countryside, `Stop
        // raiding` while it holds the order.
        if !fleet {
            out.extend(crate::view::raids::actions(v, a, plot));
        }
        // Trade (docs/TRADE.md 4.4): Escort of a caravan, for an army or a fleet.
        out.extend(crate::view::trade::escort_actions(v, a));
    }
    out
}

/// A unit's attack and defence ratings and its rating (docs/UNIT_STATS.md, "Ratings": the
/// sheet's scale, without percentages or situational modifiers) as `attack`, `defense` and
/// `rating`; for a ship (a type without a stat sheet) its duel strength as `strength` and
/// `defense_strength` too. Land units have no strength.
pub(crate) fn unit_ratings(g: &Game, u: UnitId, j: &mut Json) {
    j.set("attack", g.unit_attack_rating(u));
    j.set("defense", g.unit_defense_rating(u));
    j.set("rating", g.unit_rating(u));
    if g.d.units[g.units[u].unit_type].stats.is_none() {
        j.set("strength", g.unit_attack_rating(u) / 10);
        j.set("defense_strength", g.unit_defense_rating(u) / 10);
    }
}

/// One of the human's units in detail (the unit panel).
pub fn unit_details(v: &Viewer, u: UnitId) -> Json {
    let g = v.g;
    let d = g.d;
    let unit = &g.units[u];
    let info = &d.units[unit.unit_type];
    let mut j = unit_json(v, u);
    unit_ratings(g, u, &mut j);
    j.set("domain", Json::idx(g.unit_get_domain_type(u)));
    j.set("unit_combat", Json::opt_idx(info.unit_combat_type));
    j.set("race", Json::opt_idx(unit.race));
    j.set("religion", Json::opt_idx(unit.religion));
    j.set("promotions", Json::Arr(d.promotions.keys().filter(|&p| unit.has_promotion[p]).map(Json::idx).collect()));
    if g.unit_uses_training(u) {
        let career = g.unit_career(u);
        let growth = career.primary.map(|p| {
            let levels = (unit.level - 1).max(0);
            StatType::ALL.into_iter().filter_map(|s| {
                let c = d.promotions[p].growth[s.idx()];
                if c.percent != 0 { Some(format!("{:+}% {}", c.percent * levels, s.abbr())) }
                else if c.flat != 0 { Some(format!("{:+} {}", c.flat * levels, s.abbr())) }
                else { None }
            }).collect::<Vec<_>>().join(", ")
        });
        j.set("career", crate::jobj! {
            "primary" => Json::opt_idx(career.primary), "secondary" => Json::opt_idx(career.secondary),
            "growth" => growth, "caster" => g.unit_is_training_caster(u),
            "role" => g.unit_type_role(unit.unit_type).is_some(),
        });
    }
    j.set("first_strikes", crate::jarr![g.unit_first_strikes(u), g.unit_chance_first_strikes(u)]);
    j.set("withdrawal", g.unit_withdrawal_probability(u));
    j.set("collateral", g.unit_collateral_damage(u));
    j.set("cargo", Json::Arr(g.map.plots[g.unit_plot(u)].units.iter().filter(|&&c| g.units[c].transport_unit == Some(u)).map(|&c| Json::from(c)).collect()));
    j.set("cargo_space", unit.cargo_capacity);
    j.set("has_casted", unit.has_casted);
    // The sea (docs/NAVAL.md, section 10): range, wear, in boats (null for a land unit on land).
    j.set("sea", crate::view::sea::unit_panel(v, u));
    // Trade (docs/TRADE.md, section 9): a Caravan's route, its state, its plunder (null otherwise).
    j.set("trade", crate::view::trade::unit_panel(v, u));
    // Waypoints (docs/ARMIES.md): a unit of the human's on its way, `{name, eta, text}`
    // (`Waypoint: the 2nd Army (3 turns)`; `eta` null: no way now); null otherwise.
    j.set("waypoint_line", waypoint_line(v, u));
    j
}

/// [`unit_details`]'s `waypoint_line`.
fn waypoint_line(v: &Viewer, u: UnitId) -> Json {
    let g = v.g;
    let Some(wp) = g.units[u].waypoint.filter(|_| g.units[u].owner == v.h) else { return Json::Null };
    let name = g.waypoint_name(wp);
    let eta = g.unit_waypoint_eta(u);
    let when = match eta {
        Some(1) => "1 turn".to_string(),
        Some(n) => format!("{n} turns"),
        None => "no way".to_string(),
    };
    crate::jobj! { "name" => name.as_str(), "eta" => eta, "text" => format!("Waypoint: {name} ({when})") }
}

/// `group {units}`: the selected units in detail and the selection's actions.
pub fn group(v: &Viewer, units: &[UnitId]) -> Result<Json, QueryErr> {
    check_selection(v, units)?;
    let g = v.g;
    let plot = selection::plot(g, units);
    let (x, y) = g.map.xy(plot);
    let mirrored = selection::mirrors_group(g, units);
    Ok(crate::jobj! {
        "units" => Json::Arr(units.iter().map(|&u| unit_details(v, u)).collect()),
        "plot" => crate::jarr![x, y],
        "group" => mirrored,
        // The group waits for orders (`pending.ready_groups`).
        "ready" => mirrored.is_some_and(|grp| crate::decision::is_ready_group(g, grp)),
        "busy" => selection::is_busy(g, units),
        "actions" => Json::Arr(if units.iter().any(|&u| g.unit_in_route(u)) { Vec::new() } else { actions(v, units) }),
        // Trade (docs/TRADE.md, 4.1): a caravan in a route takes no orders.
        "in_route" => units.iter().any(|&u| g.unit_in_route(u)).then_some("A caravan in a route takes no orders."),
        // Squads (docs/ENGAGEMENTS.md, "Squads"): the human's squads on the selection's plot, for
        // the squad board (`view::squads::plot_squads`).
        "squads" => crate::view::squads::plot_squads(v, plot, None),
    })
}

/// `path {units,x,y,flags}`: the interface finder's path for the selection's group (the head's
/// group when the selection is not a whole group: `approximate`), with each node's turn of
/// arrival (1 = this turn) and moves left, the war it would declare and whether the last step
/// attacks.
pub fn path(v: &Viewer, finder: &mut PathFinder, units: &[UnitId], x: i32, y: i32, flags: i32) -> Result<Json, QueryErr> {
    check_selection(v, units)?;
    let to = plot_at(v, x, y)?;
    let g = v.g;
    let mirrored = selection::mirrors_group(g, units);
    let Some(grp) = mirrored.or(g.units[units[0]].group) else { return Err(invalid("the unit has no group")) };
    let from = selection::plot(g, units);
    let (fx, fy) = g.map.xy(from);
    finder.set_group(Some(grp));
    let ok = finder.generate_path(g, fx, fy, x, y, false, flags);
    let mut nodes = Vec::new();
    let mut steps: Vec<(i32, i32, i32)> = Vec::new();
    if ok {
        let mut node = finder.last_node().cloned();
        while let Some(n) = node {
            nodes.push(crate::jobj! { "x" => n.x, "y" => n.y, "turn" => n.data2, "moves" => n.data1 });
            steps.push((n.x, n.y, n.data2));
            node = finder.parent_of(&n).cloned();
        }
        nodes.reverse();
        steps.reverse();
    }
    // The sea (docs/NAVAL.md, section 10): where the path goes in boats or out of range.
    let mut sea = crate::view::sea::path_json(v, units, &steps);
    let war = units.iter().find_map(|&u| g.unit_get_declare_war_move(u, to));
    let attack = moves_to_attack(v, units, grp, to);
    // Named seas (docs/NAVAL.md, 10): the seas it enters where an enemy patrols, and an attack on
    // a coastal city's harbour.
    let mut more = crate::view::seas::interception_lines(v, g.group_get_head_unit(grp).unwrap_or(units[0]), &steps);
    if attack {
        if let Some(c) = g.map.plots[to].plot_city.filter(|&c| v.city_revealed(c)) {
            more.extend(crate::view::seas::attack_harbour_lines(v, c));
        }
    }
    if !more.is_empty() {
        if sea.is_null() {
            sea = crate::jobj! { "lines" => Json::Arr(Vec::new()) };
        }
        let mut lines: Vec<Json> = sea.get("lines").and_then(Json::as_arr).map(|a| a.to_vec()).unwrap_or_default();
        lines.extend(more.into_iter().map(Json::from));
        sea.set("lines", Json::Arr(lines));
    }
    // Only explain a known water tile. An unexplored destination must not give away the coast.
    let needs_sailing = !ok && v.plot_revealed(to) && g.plot_is_water(to) && !g.team_has_sailing(v.team)
        && units.iter().any(|&u| g.unit_needs_boats(u, to) && !g.unit_is_animal(u) && !g.unit_can_load(u, to));
    Ok(crate::jobj! {
        "ok" => ok,
        "needs_sailing" => needs_sailing,
        "turns" => if ok { finder.path_turns().map(Json::from).unwrap_or(Json::Null) } else { Json::Null },
        "nodes" => Json::Arr(nodes),
        "declare_war_team" => war,
        "attack" => attack,
        "approximate" => mirrored.is_none(),
        // An army held in an invested city (docs/SIEGES.md): moves only to attack.
        "held" => if attack { None } else { g.units[units[0]].army.filter(|&a| g.armies.contains(a)).and_then(|a| crate::view::armies::siege_hold_text(g, a)) },
        "ends_sieges" => Json::Arr(if ok { crate::view::sieges::ended_by_move(g, v.h, units, to).iter().map(|s| s.to_json()).collect() } else { Vec::new() }),
        "sea" => sea,
    })
}

/// Whether the selection's move onto `to` (by its group `grp`) is an attack: a defender the human
/// sees there is an enemy's. Card: False Colours (docs/CARDS.md): a move onto units the group's
/// false colours let it attack is an attack (its war is declared at the battle, without a
/// question). `path`'s `attack` and `reach`'s `attacks`.
fn moves_to_attack(v: &Viewer, units: &[UnitId], grp: GroupId, to: PlotIdx) -> bool {
    let g = v.g;
    v.plot_visible(to) && (units.iter().any(|&u| g.plot_is_visible_enemy_defender(to, u)) || g.group_false_colours_team(grp, to).is_some())
}

/// The rings `reach` searches at most.
pub const REACH_MAX_RINGS: i32 = 8;

/// `reach {units}`: the plots the selection's group reaches this turn by the interface finder's
/// rules (`path` to each: found, and `turns` 1), among the plots the human has revealed, and those
/// of them whose move is an attack (`path`'s `attack`). The search goes out ring by ring (step
/// distance with the map's wrap) from the selection's plot and stops at the first ring with no
/// plot reached, at [`REACH_MAX_RINGS`] at most. A selection that cannot move (a unit without
/// moves left, in combat, or a caravan in a route) reaches nothing. Both lists are in ring order,
/// then by `y`, then by `x`.
pub fn reach(v: &Viewer, finder: &mut PathFinder, units: &[UnitId]) -> Result<Json, QueryErr> {
    check_selection(v, units)?;
    let g = v.g;
    let mirrored = selection::mirrors_group(g, units);
    let Some(grp) = mirrored.or(g.units[units[0]].group) else { return Err(invalid("the unit has no group")) };
    let mut plots: Vec<Json> = Vec::new();
    let mut attacks: Vec<Json> = Vec::new();
    let stuck = selection::is_busy(g, units) || units.iter().any(|&u| g.unit_in_route(u) || !g.unit_can_move(u));
    if !stuck {
        let from = selection::plot(g, units);
        let (fx, fy) = g.map.xy(from);
        finder.set_group(Some(grp));
        let mut seen: std::collections::BTreeSet<PlotIdx> = std::collections::BTreeSet::new();
        seen.insert(from);
        for r in 1..=REACH_MAX_RINGS {
            // The ring's plots, each once (on a small map the wrap can bring an offset back to a
            // plot of a nearer ring or of this one), in `y` then `x` order.
            let mut ring: Vec<(i32, i32, PlotIdx)> = Vec::new();
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let Some(p) = g.map.plot_xy(fx + dx, fy + dy) else { continue };
                    if seen.insert(p) {
                        let (x, y) = g.map.xy(p);
                        ring.push((y, x, p));
                    }
                }
            }
            ring.sort();
            let mut any = false;
            for (y, x, p) in ring {
                if !v.plot_revealed(p) {
                    continue;
                }
                if finder.generate_path(g, fx, fy, x, y, false, 0) && finder.path_turns() == Some(1) {
                    any = true;
                    plots.push(crate::jarr![x, y]);
                    if moves_to_attack(v, units, grp, p) {
                        attacks.push(crate::jarr![x, y]);
                    }
                }
            }
            if !any {
                break;
            }
        }
    }
    Ok(crate::jobj! { "plots" => Json::Arr(plots), "attacks" => Json::Arr(attacks) })
}

/// The attacker the selection would send against `plot`: the group's (C++
/// `AI_getBestGroupAttacker`, the human's rule: the best odds, the first of equals); for a
/// selection that is not a whole group, the selected unit with the best exact odds.
fn best_attacker(v: &Viewer, units: &[UnitId], plot: PlotIdx, force: bool) -> Option<UnitId> {
    let g = v.g;
    if let Some(grp) = selection::mirrors_group(g, units) {
        return g.group_ai_get_best_group_attacker(grp, plot, false, force, false).0;
    }
    let mut best: Option<(i32, UnitId)> = None;
    for &u in units {
        if g.unit_is_dead(u) {
            continue;
        }
        let can_attack = if g.unit_get_domain_type(u) == DomainType::DOMAIN_AIR { g.unit_can_air_attack(u) } else { g.unit_can_attack(u) };
        if !can_attack || !(force || g.unit_can_move(u)) || !(force || g.unit_can_move_into(u, plot, true, false, false)) {
            continue;
        }
        let odds = g.plot_get_best_defender(plot, None, Some(v.h), Some(u), false, false, false).map_or(1000, |def| g.get_combat_odds(u, def));
        let value = odds.max(1);
        if best.is_none_or(|(b, _)| value > b) {
            best = Some((value, u));
        }
    }
    best.map(|(_, u)| u)
}

fn details_json(c: &CombatDetails) -> Json {
    let mut j = crate::jobj! {};
    for (k, x) in [
        ("extra_combat_percent", c.extra_combat_percent),
        ("animal_combat_modifier_ta", c.animal_combat_modifier_ta),
        ("animal_combat_modifier_aa", c.animal_combat_modifier_aa),
        ("barbarian_combat_modifier_tb", c.barbarian_combat_modifier_tb),
        ("barbarian_combat_modifier_ab", c.barbarian_combat_modifier_ab),
        ("plot_defense_modifier", c.plot_defense_modifier),
        ("fortify_modifier", c.fortify_modifier),
        ("city_defense_modifier", c.city_defense_modifier),
        ("hills_attack_modifier", c.hills_attack_modifier),
        ("hills_defense_modifier", c.hills_defense_modifier),
        ("feature_attack_modifier", c.feature_attack_modifier),
        ("feature_defense_modifier", c.feature_defense_modifier),
        ("terrain_attack_modifier", c.terrain_attack_modifier),
        ("terrain_defense_modifier", c.terrain_defense_modifier),
        ("city_attack_modifier", c.city_attack_modifier),
        ("domain_defense_modifier", c.domain_defense_modifier),
        ("city_barbarian_defense_modifier", c.city_barbarian_defense_modifier),
        ("class_defense_modifier", c.class_defense_modifier),
        ("class_attack_modifier", c.class_attack_modifier),
        ("combat_modifier_t", c.combat_modifier_t),
        ("combat_modifier_a", c.combat_modifier_a),
        ("domain_modifier_a", c.domain_modifier_a),
        ("domain_modifier_t", c.domain_modifier_t),
        ("animal_combat_modifier_a", c.animal_combat_modifier_a),
        ("animal_combat_modifier_t", c.animal_combat_modifier_t),
        ("river_attack_modifier", c.river_attack_modifier),
        ("amphib_attack_modifier", c.amphib_attack_modifier),
        ("kamikaze_modifier", c.kamikaze_modifier),
        ("modifier_total", c.modifier_total),
        ("base_combat_str", c.base_combat_str),
        ("combat", c.combat),
        ("max_combat_str", c.max_combat_str),
        ("curr_hit_points", c.curr_hit_points),
        ("max_hit_points", c.max_hit_points),
        ("curr_combat_str", c.curr_combat_str),
    ] {
        j.set(k, x);
    }
    j
}

/// `combat {units,x,y}`: the attack preview of C++ `setCombatPlotHelp` on a plot the human sees:
/// the attacker the selection would send, the defender it would meet, the odds of winning (per
/// mille), of retreating (per mille), both current strengths (x100), and each side's strength
/// breakdown (`CombatDetails` from `maxCombatStr`). Under engagements, an attack of land units
/// on land adds `engagement: true` and decides `valid` by the pool and the defenders
/// (`battles::combat_fields`); the duel's odds stay beside it (a battle's forecast is the plan's).
pub fn combat(v: &Viewer, units: &[UnitId], x: i32, y: i32) -> Result<Json, QueryErr> {
    let j = duel_combat(v, units, x, y)?;
    let g = v.g;
    let plot = plot_at(v, x, y)?;
    if g.engage_applies(units[0], plot) {
        return Ok(crate::view::battles::combat_fields(v, units, plot, j));
    }
    Ok(j)
}

/// The duel's `combat` preview (C++ `setCombatPlotHelp`).
fn duel_combat(v: &Viewer, units: &[UnitId], x: i32, y: i32) -> Result<Json, QueryErr> {
    check_selection(v, units)?;
    let plot = plot_at(v, x, y)?;
    let g = v.g;
    let none = || crate::jobj! { "valid" => false };
    if !v.plot_visible(plot) {
        return Ok(none());
    }
    let first = best_attacker(v, units, plot, false);
    // The selection's domain (its head's) decides where it can fight.
    let valid = match g.unit_get_domain_type(units[0]) {
        DomainType::DOMAIN_SEA => g.plot_is_water(plot),
        DomainType::DOMAIN_AIR => true,
        // (Card: Causeway, Ferries (docs/CARDS.md): water walked on as land.)
        DomainType::DOMAIN_LAND => !g.plot_is_water(plot) || first.is_some_and(|a| g.unit_can_move_all_terrain(a) || g.unit_is_boarding(a) || g.unit_walks_on_water(a, plot)),
        _ => false,
    };
    if !valid {
        return Ok(none());
    }
    let Some(att) = first.or_else(|| best_attacker(v, units, plot, true)) else { return Ok(none()) };
    let def = if g.unit_is_always_hostile(att, Some(plot)) {
        g.plot_get_best_defender(plot, None, Some(v.h), Some(att), false, false, false)
    } else {
        g.plot_get_best_defender(plot, None, Some(v.h), Some(att), false, g.unit_get_declare_war_move(att, plot).is_none(), false)
    };
    let Some(def) = def.filter(|&d| d != att && v.unit_visible(d) && g.unit_can_defend(d, Some(plot)) && g.unit_can_attack_unit(att, d)) else {
        return Ok(none());
    };
    let air = g.unit_get_domain_type(att) == DomainType::DOMAIN_AIR;
    let odds = (!air).then(|| g.get_combat_odds(att, def));
    let max_hp = g.d.defines.max_hit_points;
    let withdraw = odds.map(|o| {
        let mut w = 0;
        if g.units[att].combat_limit < max_hp {
            w += 100 * o;
        }
        w += g.unit_withdrawal_probability(att).min(100) * (1000 - o);
        w / 100
    });
    let mut ad = CombatDetails::default();
    let mut dd = CombatDetails::default();
    let att_str = if air { g.unit_air_curr_combat_str(att, Some(def)) } else { g.unit_curr_combat_str(att, None, Some(def), Some(&mut ad)) };
    let def_str = g.unit_curr_combat_str(def, Some(plot), Some(att), Some(&mut dd));
    Ok(crate::jobj! {
        "valid" => true,
        "attacker" => att,
        "defender" => def,
        "defender_owner" => g.units[def].owner,
        "defender_type" => Json::idx(g.units[def].unit_type),
        "odds" => odds,
        "withdraw" => withdraw,
        "attacker_strength" => att_str,
        "defender_strength" => def_str,
        "attacker_first_strikes" => crate::jarr![g.unit_first_strikes(att), g.unit_chance_first_strikes(att)],
        "defender_first_strikes" => crate::jarr![g.unit_first_strikes(def), g.unit_chance_first_strikes(def)],
        "collateral" => g.unit_collateral_damage(att),
        // The sea (docs/NAVAL.md, 3.2 and 3.4): a warship's wear as one more term of its
        // strength (`sea_wear`, negative), and a defender in boats (strength 1, no modifier).
        "attacker_details" => details_json(&ad).with("sea_wear", -g.unit_sea_wear_percent(att)),
        "defender_details" => details_json(&dd).with("sea_wear", -g.unit_sea_wear_percent(def)),
        "defender_in_boats" => g.unit_in_boats_at(def, plot),
        "embarked_strength" => g.d.defines.embarked_strength,
        "declare_war_team" => g.unit_get_declare_war_move(att, plot),
        // Trade (docs/TRADE.md, section 9): what killing each caravan there would bring.
        "plunder" => crate::view::trade::attack_plunder(v, plot),
    })
}
