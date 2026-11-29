//! Workers as the human sees and commands them (docs/WORKS.md; docs/EMPIRE.md, sections 5 and 6):
//! a worker's builds and automations in the unit panel; under a governed civic its orders shown
//! disabled with the rule, refused with the rule's text, while Disband and its spells stay the
//! player's, and it never waits for orders; the civics' line; the city screen without crews. Each
//! situation is built by hand in a game that cannot end (`common::STEADY`); nothing here depends
//! on how a seed's game goes.

mod common;

use std::sync::Arc;

use ffh_core::ids::*;
use ffh_data::*;
use ffh_play::command::{CmdErr, CmdOk, Command};
use ffh_play::human::AdvisorAnswerer;
use ffh_play::query::Query;
use ffh_play::view::{self, Viewer};
use ffh_play::{Json, Phase, Session, SessionOptions, Stop};

const LOCKED: &str = "City States: workers are automated.";

/// A steady duel as `civ` at the human's first control point, its capital founded, with the
/// techs for roads, farms and mines.
fn duel_as(seed: u32, civ: &str) -> Session {
    let d = ffh_data::global();
    let mut ng = common::steady_duel(seed);
    ng.civ = Some(d.t::<CivilizationType>(civ));
    let mut s = Session::new_game(&ng, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    let h = s.human;
    let settler = s.g.players[h].units.iter().copied().find(|&u| s.g.d.units[s.g.units[u].unit_type].found).unwrap();
    let r = s.execute(&Command::Mission { units: vec![settler], mission: MissionType::MISSION_FOUND, data1: -1, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    let team = s.g.players[h].team;
    for t in ["TECH_EXPLORATION", "TECH_AGRICULTURE", "TECH_MINING"] {
        s.g.team_set_has_tech(team, d.t::<TechType>(t), true, Some(h), false, false);
    }
    s
}

/// A new worker of the human's civilization on a land plot of its own next to its capital,
/// without a city, unit or improvement.
fn worker(s: &mut Session) -> UnitId {
    let h = s.human;
    let g = &mut s.g;
    let c = g.players[h].cities[0];
    let (cx, cy) = (g.cities[c].x, g.cities[c].y);
    let plot = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)]
        .into_iter()
        .filter_map(|(dx, dy)| g.plot_xy(cx, cy, dx, dy))
        .find(|&p| {
            let q = &g.map.plots[p];
            !g.plot_is_water(p) && !g.plot_is_impassable(p) && q.units.is_empty() && q.plot_city.is_none() && q.improvement_type.is_none() && q.owner == Some(h)
        })
        .expect("a free plot of the human's next to its capital");
    let civ = g.player_get_civilization_type(h).expect("a civilization");
    let t = g.d.civ_unit(civ, g.d.t::<UnitClassType>("UNITCLASS_WORKER")).expect("the civilization's worker");
    let (x, y) = g.map.xy(plot);
    g.player_init_unit(h, t, x, y, None, None)
}

/// The human adopts City States (at once, as the rules' civics change does).
fn adopt_city_states(s: &mut Session) {
    let d = s.g.d;
    let c = d.t::<CivicType>("CIVIC_CITY_STATES");
    let option = d.civics[c].civic_option_type.expect("a civic option");
    // (Its tech, or the turn's check of the civics takes it back.)
    if let Some(t) = d.civics[c].tech_prereq {
        let team = s.g.players[s.human].team;
        s.g.team_set_has_tech(team, t, true, Some(s.human), false, false);
    }
    s.g.player_set_civics(s.human, option, Some(c));
    assert_eq!(s.g.player_workers_automated(s.human), Some(c));
    // (After a rules call outside a command: the AI moves the automated groups first.)
    if s.phase() != Phase::Human(s.human) {
        assert_eq!(s.advance(&mut |_| {}), Stop::Human);
    }
}

fn actions(s: &Session, units: &[UnitId]) -> Vec<Json> {
    let j = view::units::group(&Viewer::new(&s.g, s.human, false), units).unwrap();
    j.get("actions").and_then(Json::as_arr).expect("actions").to_vec()
}

fn kind(a: &Json) -> &str {
    a.get("kind").and_then(Json::as_str).unwrap_or("")
}

fn enabled(a: &Json) -> bool {
    a.get("enabled").and_then(Json::as_bool).expect("enabled")
}

fn why(a: &Json) -> Option<&str> {
    a.get("why").and_then(Json::as_str)
}

fn int(a: &Json, key: &str) -> Option<i64> {
    a.get(key).and_then(Json::as_i64)
}

/// The automations listed for the selection, by name, with whether each is enabled.
fn automations(s: &Session, units: &[UnitId]) -> Vec<(String, bool)> {
    let d = s.g.d;
    actions(s, units).iter().filter(|a| kind(a) == "automate").map(|a| (d.type_name(AutomateType::from_usize(int(a, "automate").unwrap() as usize)).to_string(), enabled(a))).collect()
}

fn is_command(a: &Json, c: CommandType) -> bool {
    kind(a) == "command" && int(a, "command") == Some(c.idx() as i64)
}

fn cannot(r: Result<CmdOk, CmdErr>) -> String {
    match r {
        Err(CmdErr::Cannot(why)) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn do_command(units: &[UnitId], c: CommandType, data1: i32) -> Command {
    Command::DoCommand { units: units.to_vec(), command: c, data1, data2: -1, alt: false, confirmed: true }
}

/// A worker the player commands lists its builds, each with its turns and cost, the three
/// automations of a land worker, and Route To.
#[test]
fn a_worker_lists_its_builds_and_its_automations() {
    let mut s = duel_as(51, "CIVILIZATION_BANNOR");
    let w = worker(&mut s);
    let all = actions(&s, &[w]);
    let builds: Vec<&Json> = all.iter().filter(|a| kind(a) == "mission" && int(a, "mission") == Some(MissionType::MISSION_BUILD.idx() as i64)).collect();
    assert!(!builds.is_empty(), "no build listed: {all:?}");
    assert!(builds.iter().any(|a| enabled(a)), "no build can be started: {builds:?}");
    for b in &builds {
        assert!(b.get("turns").is_some() && int(b, "cost").is_some(), "a build without its turns or cost: {b}");
    }
    let road = s.g.d.t::<BuildType>("BUILD_ROAD");
    assert!(builds.iter().any(|a| int(a, "data1") == Some(road.idx() as i64)), "no road: {builds:?}");
    let autos = automations(&s, &[w]);
    for a in ["AUTOMATE_BUILD", "AUTOMATE_NETWORK", "AUTOMATE_CITY"] {
        assert!(autos.contains(&(a.to_string(), true)), "{a} not offered: {autos:?}");
    }
    assert!(!autos.iter().any(|(a, _)| *a == "AUTOMATE_EXPLORE" || *a == "AUTOMATE_TERRAFORMING"), "{autos:?}");
    assert!(all.iter().any(|a| kind(a) == "target" && a.get("mode").and_then(Json::as_str) == Some("INTERFACEMODE_ROUTE_TO")), "no Route To: {all:?}");
    // Not held: no reason on its orders, and its group carries no lock.
    assert!(builds.iter().filter(|a| enabled(a)).all(|a| why(a).is_none()));
    assert_eq!(ffh_play::command::worker_order_refusal(&s.g, &[w]), None);
}

/// Under City States the worker is automated: its orders, Route To, its automations and Stop
/// automation are shown disabled with the rule, first in the tooltip; Delete stays enabled; its
/// group says why it cannot be taken off.
#[test]
fn a_locked_workers_orders_are_shown_disabled_with_the_rule() {
    let mut s = duel_as(52, "CIVILIZATION_BANNOR");
    let w = worker(&mut s);
    adopt_city_states(&mut s);
    let grp = s.g.units[w].group.unwrap();
    assert_eq!(s.g.groups[grp].automate_type, Some(AutomateType::AUTOMATE_BUILD));
    let all = actions(&s, &[w]);
    let held: Vec<&Json> = all.iter().filter(|a| matches!(kind(a), "mission" | "target" | "automate" | "load")).collect();
    assert!(held.iter().any(|a| int(a, "mission") == Some(MissionType::MISSION_BUILD.idx() as i64)), "the builds are still listed: {all:?}");
    for a in &held {
        assert!(!enabled(a), "an order of a locked worker is enabled: {a}");
        assert_eq!(why(a), Some(LOCKED), "{a}");
    }
    let stop = all.iter().find(|a| is_command(a, CommandType::COMMAND_STOP_AUTOMATION)).expect("Stop automation listed");
    assert!(!enabled(stop));
    assert_eq!(why(stop), Some(LOCKED));
    let autos = automations(&s, &[w]);
    for a in ["AUTOMATE_BUILD", "AUTOMATE_NETWORK", "AUTOMATE_CITY"] {
        assert!(autos.contains(&(a.to_string(), false)), "{a} not listed disabled: {autos:?}");
    }
    let delete = all.iter().find(|a| is_command(a, CommandType::COMMAND_DELETE)).expect("Delete listed");
    assert!(enabled(delete) && why(delete).is_none(), "{delete}");
    // The group's line for the badge.
    let groups = view::groups(&Viewer::new(&s.g, s.human, false));
    let line = groups.as_arr().unwrap().iter().find(|j| int(j, "id") == Some(grp.0 as i64)).expect("the worker's group");
    assert_eq!(line.get("automation_locked").and_then(Json::as_str), Some(LOCKED));
}

/// Under City States a move, a build, a sleep, a regrouping and every change of its automation
/// are refused with the rule's text, and change nothing; a spell and a disband are accepted.
#[test]
fn a_locked_worker_refuses_orders_and_takes_disband_and_spells() {
    let mut s = duel_as(53, "CIVILIZATION_DOVIELLO");
    let w = worker(&mut s);
    let w2 = worker(&mut s);
    adopt_city_states(&mut s);
    let h = s.human;
    let (x, y) = (s.g.units[w].x, s.g.units[w].y);
    let c = s.g.players[h].cities[0];
    let (cx, cy) = (s.g.cities[c].x, s.g.cities[c].y);
    let before = s.g.save();
    assert_eq!(cannot(s.execute(&Command::Move { units: vec![w], x: cx, y: cy, append: false, declare_war: None, confirm_end_siege: false })), LOCKED);
    let road = s.g.d.t::<BuildType>("BUILD_ROAD").idx() as i32;
    for (m, d1, d2) in [(MissionType::MISSION_BUILD, road, -1), (MissionType::MISSION_SLEEP, -1, -1), (MissionType::MISSION_SKIP, -1, -1), (MissionType::MISSION_ROUTE_TO, cx, cy)] {
        let r = s.execute(&Command::Mission { units: vec![w], mission: m, data1: d1, data2: d2, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
        assert_eq!(cannot(r), LOCKED, "{m:?}");
    }
    assert_eq!(cannot(s.execute(&do_command(&[w], CommandType::COMMAND_STOP_AUTOMATION, -1))), LOCKED);
    assert_eq!(cannot(s.execute(&do_command(&[w], CommandType::COMMAND_AUTOMATE, AutomateType::AUTOMATE_NETWORK.idx() as i32))), LOCKED);
    assert_eq!(cannot(s.execute(&Command::JoinGroup { unit: w, head: Some(w2) })), LOCKED);
    assert!(before == s.g.save(), "a refused order changed the game");
    // The group's queued missions continued (`auto_mission`) are no order of the player's.
    let r = s.execute(&Command::AutoMission { unit: w });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    assert_eq!((s.g.units[w].x, s.g.units[w].y), (x, y));

    // The Doviello's Worker -> Beastman cast (a spell of the worker's).
    s.g.players[h].gold = 500;
    let spell = s.g.d.t::<SpellType>("SPELL_UPGRADE_DOVIELLO_WARRIOR");
    let cast = actions(&s, &[w]).into_iter().find(|a| kind(a) == "spell" && int(a, "spell") == Some(spell.idx() as i64)).expect("the Beastman cast listed");
    assert!(enabled(&cast), "{cast}");
    let beastman = s.g.d.t::<UnitType>("UNIT_BEASTMAN");
    let beastmen = |s: &Session| s.g.players[h].units.iter().filter(|&&u| s.g.units[u].unit_type == beastman).count();
    let had = beastmen(&s);
    let r = s.execute(&do_command(&[w], CommandType::COMMAND_CAST, spell.idx() as i32));
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    assert!(!s.g.units.contains(w), "the worker was converted");
    assert_eq!(beastmen(&s), had + 1);
    common::check::check(&s.g);

    // Disband.
    let r = s.execute(&do_command(&[w2], CommandType::COMMAND_DELETE, -1));
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
    assert!(!s.g.units.contains(w2), "the worker was disbanded");
    common::check::check(&s.g);
}

/// A locked worker never waits for orders: the group cycle and the end-turn gate pass it by, at
/// once and in the turns after.
#[test]
fn a_locked_worker_never_waits_for_orders() {
    let mut s = duel_as(54, "CIVILIZATION_BANNOR");
    let w = worker(&mut s);
    adopt_city_states(&mut s);
    let h = s.human;
    for turn in 0..3 {
        if !s.g.units.contains(w) {
            break;
        }
        let grp = s.g.units[w].group.unwrap();
        assert!(!s.pending().ready_groups.contains(&grp), "turn {turn}: the locked worker waits for orders");
        assert!(!ffh_play::decision::is_selectable_group(&s.g, grp), "turn {turn}: the cycle selects it");
        assert!(s.g.group_is_automated(grp), "turn {turn}: no longer automated");
        let r = s.execute(&Command::EndTurn { force: true, declare_war: false });
        assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
        assert_eq!(s.advance(&mut |_| {}), Stop::Human);
        assert_eq!(s.g.player_workers_automated(h), Some(s.g.d.t::<CivicType>("CIVIC_CITY_STATES")));
    }
}

/// The civics screen says it under City States and Aristocracy, not under Despotism.
#[test]
fn the_governed_civics_say_workers_are_automated() {
    let s = duel_as(55, "CIVILIZATION_BANNOR");
    let d = s.g.d;
    let screen = s.query(&Query::Civics { with: Vec::new() }).unwrap();
    let help = |name: &str| -> String {
        let c = d.t::<CivicType>(name).idx() as i64;
        let options = screen.get("options").and_then(Json::as_arr).unwrap();
        let civic = options.iter().flat_map(|o| o.get("civics").and_then(Json::as_arr).unwrap().iter()).find(|x| int(x, "civic") == Some(c)).unwrap();
        civic.get("help").and_then(Json::as_str).unwrap().to_string()
    };
    for name in ["CIVIC_CITY_STATES", "CIVIC_ARISTOCRACY"] {
        assert!(help(name).contains("[ICON_BULLET]Workers are automated."), "{name}: {}", help(name));
    }
    assert!(!help("CIVIC_DESPOTISM").contains("Workers are automated."));
}

/// The rule's message when City States is adopted with a worker not yet automated.
#[test]
fn adopting_city_states_says_so() {
    let mut s = duel_as(56, "CIVILIZATION_BANNOR");
    worker(&mut s);
    s.g.log.enabled = true;
    let said = |s: &Session| s.g.log.entries.iter().filter(|e| e.text == LOCKED && e.player == Some(s.human.0)).count();
    assert_eq!(said(&s), 0);
    // (The rules' change alone: the session's next step hands the messages to the client.)
    let d = s.g.d;
    let c = d.t::<CivicType>("CIVIC_CITY_STATES");
    s.g.player_set_civics(s.human, d.civics[c].civic_option_type.unwrap(), Some(c));
    assert_eq!(said(&s), 1);
}

/// The city screen has no work crews (docs/WORKS.md, "History").
#[test]
fn the_city_view_has_no_crews() {
    let s = duel_as(57, "CIVILIZATION_BANNOR");
    let c = s.g.players[s.human].cities[0];
    let city = s.query(&Query::City { city: c }).unwrap();
    assert!(city.get("crews").is_none(), "{city}");
}

/// In a governed city the Worker is an empire order the player places, as any unit.
#[test]
fn a_governed_city_offers_the_worker_as_an_empire_order() {
    let mut s = duel_as(58, "CIVILIZATION_BANNOR");
    adopt_city_states(&mut s);
    let c = s.g.players[s.human].cities[0];
    assert!(s.g.city_is_governed(c));
    let worker = s.g.d.civ_unit(s.g.player_get_civilization_type(s.human).unwrap(), s.g.d.t::<UnitClassType>("UNITCLASS_WORKER")).unwrap();
    let items = s.query(&Query::EmpireItems).unwrap();
    let train = OrderType::ORDER_TRAIN.idx() as i64;
    let item = items.get("items").and_then(Json::as_arr).unwrap().iter().find(|i| int(i, "order") == Some(train) && int(i, "type") == Some(worker.idx() as i64)).cloned();
    let item = item.unwrap_or_else(|| panic!("no Worker among the empire orders: {items}"));
    assert_eq!(int(&item, "cities"), Some(1), "{item}");
    let r = s.execute(&Command::EmpireOrder { city: c, order: OrderType::ORDER_TRAIN, data: worker.idx() as i32 });
    assert!(matches!(r, Ok(CmdOk::Applied { .. })), "{r:?}");
}

/// A plot with mana takes no improvement (docs/PORTING.md, "Mana needs no node"): on an owned
/// plot of Fire Mana a worker's improvements are shown disabled with `No improvement on Fire
/// Mana.`, an improvement order is refused with it, and its road stays enabled.
#[test]
fn a_mana_plot_takes_no_improvement_but_a_road() {
    let mut s = duel_as(59, "CIVILIZATION_BANNOR");
    let w = worker(&mut s);
    let d = s.g.d;
    let fire = d.t::<BonusType>("BONUS_MANA_FIRE");
    let plot = s.g.unit_plot(w);
    s.g.plot_set_route_type(plot, None, true);
    s.g.plot_set_feature_type(plot, None);
    s.g.plot_set_bonus_type(plot, Some(fire));
    let all = actions(&s, &[w]);
    let builds: Vec<&Json> = all.iter().filter(|a| kind(a) == "mission" && int(a, "mission") == Some(MissionType::MISSION_BUILD.idx() as i64)).collect();
    let road = d.t::<BuildType>("BUILD_ROAD");
    let listed = |b: BuildType| builds.iter().find(|a| int(a, "data1") == Some(b.idx() as i64)).copied();
    assert!(listed(road).is_some_and(enabled), "the road: {builds:?}");
    // (Those of a tech the human knows: another is refused for the tech first.)
    let team = s.g.players[s.human].team;
    let unit_builds: Vec<BuildType> = d.builds.keys().filter(|&b| d.units[s.g.units[w].unit_type].builds[b] && d.builds[b].improvement.is_some() && s.g.team_is_has_tech(team, d.builds[b].tech_prereq)).collect();
    assert!(!unit_builds.is_empty());
    // None is offered, as on any plot that cannot take an improvement (the plot's tooltip says
    // the rule: the Mana keyword's reminder); an order for one is refused with the rule.
    for &b in &unit_builds {
        assert!(listed(b).is_none(), "{} offered on Fire Mana: {builds:?}", d.type_name(b));
    }
    let farm = d.t::<BuildType>("BUILD_FARM");
    assert!(unit_builds.contains(&farm));
    let r = s.execute(&Command::Mission { units: vec![w], mission: MissionType::MISSION_BUILD, data1: farm.idx() as i32, data2: -1, flags: 0, append: false, declare_war: None, confirm_end_siege: false });
    assert_eq!(cannot(r), "No improvement on Fire Mana.");
}
