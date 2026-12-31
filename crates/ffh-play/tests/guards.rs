//! City guards in the human's views and commands (docs/SIEGES.md; view/guards.rs): the city
//! entries' and the city query's `guards`, the refusals of the commands a guard is given, the unit
//! panel's actions for a selection of guards, the end-turn gate and the group cycle, the Squads
//! board's guard body, the Military screen's guards entry, and the help lines of the wall buildings
//! and the guard types. Asserts only what holds for any seed: the cities are built by hand.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::command::{self, CmdErr, Command, Ctx, Plan};
use ffh_play::json::Json;
use ffh_play::view::{self, Viewer};

const H: PlayerId = PlayerId(0);

/// A duel after `game_init` with a city of player 0 founded where its first unit stands (its five
/// guards with it), and the city.
fn game() -> (Game, CityId) {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let u = g.players[H].units[0];
    let (x, y) = (g.units[u].x, g.units[u].y);
    let c = g.player_init_city(H, x, y, true, true);
    g.player_army_sync(H);
    g.player_squad_sync(H);
    (g, c)
}

fn int(j: &Json, key: &str) -> i64 {
    j.get(key).and_then(Json::as_i64).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn text<'a>(j: &'a Json, key: &str) -> &'a str {
    j.get(key).and_then(Json::as_str).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

/// The reason `cmd` is refused for the human.
fn refusal(g: &Game, cmd: &Command) -> String {
    match command::validate(g, H, cmd, &Ctx { events: &[] }) {
        Err(CmdErr::Cannot(s)) | Err(CmdErr::Invalid(s)) => s,
        Ok(Plan::Apply(_)) => panic!("{cmd:?} was accepted"),
        other => panic!("{cmd:?}: {other:?}"),
    }
}

/// The city query's `guards` and the view's city entry's.
fn guards_json(g: &Game, c: CityId) -> (Json, Json) {
    let v = Viewer::new(g, H, false);
    let full = view::city::city(&v, c).unwrap().get("guards").cloned().expect("guards in the city query");
    let cities = view::cities(&v);
    let tile = cities.as_arr().unwrap().iter().find(|j| int(j, "id") == c.0 as i64).and_then(|j| j.get("guards")).cloned().expect("guards in the city entry");
    (full, tile)
}

#[test]
fn a_city_sends_its_guard_squad() {
    let d = ffh_data::global();
    let (mut g, c) = game();
    let of = g.city_guard_cap(c) as i64;
    let (full, tile) = guards_json(&g, c);
    for j in [&full, &tile] {
        assert_eq!(int(j, "alive"), of, "{j}");
        assert_eq!(int(j, "of"), of, "{j}");
        assert_eq!(text(j, "name"), "Palace Guard");
        assert_eq!(j.get("hp").and_then(Json::as_arr).unwrap().len() as i64, of);
        assert!(j.get("hp").and_then(Json::as_arr).unwrap().iter().all(|p| p.as_i64() == Some(100)), "{j}");
        let m = j.get("muster").unwrap();
        assert_eq!(text(m, "stopped"), "full");
        assert!(m.get("text").is_some_and(|t| matches!(t, Json::Null)), "{m}");
        assert_eq!(int(j, "defense"), g.city_guard_defense(c) as i64);
    }
    // The city query's own lines: the count, the growth's calculation, the Guard reminder.
    assert_eq!(text(&full, "text"), format!("Palace Guard: {of} of {of}."));
    let calc: Vec<&str> = full.get("calc").and_then(Json::as_arr).unwrap().iter().filter_map(Json::as_str).collect();
    let pct = 100 + g.city_guard_defense(c);
    assert_eq!(calc.len(), 3, "{calc:?}");
    assert!(calc[0].starts_with(&format!("HP: 60 × {pct}% = ")), "{calc:?}");
    assert!(calc[1].starts_with(&format!("Defence: 35 × {pct}% = ")), "{calc:?}");
    assert!(calc[2].starts_with(&format!("Magic defence: 28 × {pct}% = ")), "{calc:?}");
    assert!(calc.iter().all(|l| l.ends_with('.')), "{calc:?}");
    let keys: Vec<&str> = full.get("reminders").and_then(Json::as_arr).unwrap().iter().filter_map(|r| r.get("key").and_then(Json::as_str)).collect();
    assert_eq!(keys, ["KEYWORD_GUARD"]);
    assert!(tile.get("calc").is_none() && tile.get("reminders").is_none(), "{tile}");

    // One guard hurt, one gone: its HP left, the squad 2 of 3, the muster's next guard.
    let units = g.city_guard_units(c);
    g.units[units[0]].damage = 25;
    g.unit_remove_quietly(units[units.len() - 1]);
    let (full, tile) = guards_json(&g, c);
    assert_eq!(int(&tile, "alive"), of - 1);
    assert_eq!(tile.get("hp").and_then(Json::as_arr).unwrap()[0].as_i64(), Some(75));
    assert_eq!(text(&full, "text"), format!("Palace Guard: {} of {of}.", of - 1));
    let m = full.get("muster").unwrap();
    assert!(matches!(m.get("stopped"), Some(Json::Null)), "{m}");
    assert_eq!(int(m, "per_turn"), d.defines.guard_muster_percent as i64);
    let turns = 100 / d.defines.guard_muster_percent;
    assert_eq!(int(m, "turns"), turns as i64);
    assert_eq!(text(m, "text"), format!("Next guard: {turns} turns."));
}

#[test]
fn the_muster_line_names_why_it_stops() {
    use ffh_core::city::guards::{GuardMuster, MusterStop};
    use ffh_play::view::guards::muster_text;
    let m = |stopped, turns, half| GuardMuster { percent: 0, per_turn: 50, turns, stopped, half };
    assert_eq!(muster_text(&m(Some(MusterStop::Full), None, false)), None);
    assert_eq!(muster_text(&m(Some(MusterStop::Besieged), None, false)).unwrap(), "No muster while besieged.");
    assert_eq!(muster_text(&m(Some(MusterStop::Occupation), None, false)).unwrap(), "No muster during occupation.");
    assert_eq!(muster_text(&m(None, Some(2), false)).unwrap(), "Next guard: 2 turns.");
    assert_eq!(muster_text(&m(None, Some(1), false)).unwrap(), "Next guard: 1 turn.");
    assert_eq!(muster_text(&m(None, Some(4), true)).unwrap(), "Half muster: besieged with an open harbor. Next guard: 4 turns.");
}

#[test]
fn guards_take_no_orders_and_say_why() {
    let (g, c) = game();
    let guards = g.city_guard_units(c);
    let one = vec![guards[0]];
    let (x, y) = (g.cities[c].x, g.cities[c].y);
    assert_eq!(refusal(&g, &Command::Move { units: one.clone(), x: x + 1, y, append: false, declare_war: None, confirm_end_siege: false }), "City guards cannot move.");
    assert_eq!(refusal(&g, &Command::ArmyForm { units: one.clone() }), "City guards cannot join a group.");
    assert_eq!(refusal(&g, &Command::ArmyGarrison { units: one.clone() }), "City guards cannot join a group.");
    assert_eq!(refusal(&g, &Command::SquadMove { unit: guards[0], squad: None, cell: None }), "City guards hold their own squad.");
    let squad = g.units[guards[0]].squad.expect("a guard stands in a squad");
    assert_eq!(refusal(&g, &Command::SquadAuto { squad }), "City guards hold their own squad.");
    let r = |cmd| ffh_play::view::reasons::command_refusal(&g, &one, cmd, -1, -1);
    assert_eq!(r(CommandType::COMMAND_DELETE), "City guards cannot be disbanded.");
    assert_eq!(r(CommandType::COMMAND_UPGRADE), "City guards cannot be upgraded.");
    assert_eq!(r(CommandType::COMMAND_LOAD), "City guards cannot move.");
    assert_eq!(r(CommandType::COMMAND_WAKE), "City guards can't be given orders.");
    let plot = g.city_plot(c);
    let m = |mission| ffh_play::view::reasons::mission_refusal(&g, &one, mission, x + 1, y, plot);
    assert_eq!(m(MissionType::MISSION_MOVE_TO), "City guards cannot move.");
    assert_eq!(m(MissionType::MISSION_FORTIFY), "City guards can't be given orders.");
    // The unit panel offers no order for a selection of guards.
    let v = Viewer::new(&g, H, false);
    assert!(view::units::actions(&v, &guards).is_empty());
    assert!(view::units::actions(&v, &one).is_empty());
}

#[test]
fn a_guard_never_waits_for_orders() {
    let (mut g, c) = game();
    let guards = g.city_guard_units(c);
    let grp = g.units[guards[0]].group.expect("the guards' group");
    // Even awake, a guard waits for no orders: no end-turn question, no stop of the group cycle.
    g.group_set_activity_type(grp, ActivityType::ACTIVITY_AWAKE);
    for &u in &guards {
        let grp = g.units[u].group.unwrap();
        assert!(!ffh_play::decision::is_ready_group(&g, grp), "the end-turn gate counts a guard");
        assert!(!ffh_play::decision::is_selectable_group(&g, grp), "the group cycle stops at a guard");
        assert!(!ffh_play::decision::ready_groups(&g, H).contains(&grp));
    }
    let v = Viewer::new(&g, H, false);
    let groups = view::groups(&v);
    for j in groups.as_arr().unwrap().iter().filter(|j| int(j, "id") == grp.0 as i64) {
        assert!(matches!(j.get("ready"), Some(Json::Bool(false))), "{j}");
        assert!(matches!(j.get("selectable"), Some(Json::Bool(false))), "{j}");
    }
}

#[test]
fn the_guard_squad_is_its_citys_and_the_garrisons_list_it_apart() {
    let (g, c) = game();
    let guards = g.city_guard_units(c);
    let v = Viewer::new(&g, H, false);
    // The unit view: a guard says so; it is in no garrison.
    let u = view::unit_json(&v, guards[0]);
    assert!(matches!(u.get("guard"), Some(Json::Bool(true))), "{u}");
    assert!(matches!(u.get("garrison"), Some(Json::Null)), "{u}");
    // The squads of the plot: the guard squad's body is "<city> guards".
    let grp = view::units::group(&v, &guards).unwrap();
    let squads = grp.get("squads").and_then(Json::as_arr).unwrap();
    let gs = squads.iter().find(|s| text(s, "kind") == "guard").unwrap_or_else(|| panic!("{grp}"));
    assert_eq!(text(gs, "body"), format!("{} guards", view::city_name(&g, c)));
    // The Military screen: the city's guards beside its garrison.
    let screen = view::armies::screen(&v);
    let row = screen.get("garrisons").and_then(Json::as_arr).unwrap().iter().find(|r| int(r, "city") == c.0 as i64).unwrap().clone();
    let ids: Vec<i64> = row.get("guards").and_then(Json::as_arr).unwrap().iter().filter_map(Json::as_i64).collect();
    assert_eq!(ids.len(), g.city_guard_cap(c) as usize);
    assert!(row.get("units").and_then(Json::as_arr).unwrap().iter().all(|u| !ids.contains(&u.as_i64().unwrap())), "{row}");
}

#[test]
fn the_wall_buildings_and_the_guard_types_name_the_keyword() {
    let d = ffh_data::global();
    let data = ffh_play::view::data::data(d);
    let row = |kind: &str, ty: &str| -> Json {
        data.get("tables").and_then(|t| t.get(kind)).and_then(Json::as_arr).unwrap().iter().find(|e| e.get("type").and_then(Json::as_str) == Some(ty)).cloned().unwrap_or_else(|| panic!("{ty}"))
    };
    let keys = |e: &Json| -> Vec<String> { e.get("reminders").and_then(Json::as_arr).map(|a| a.iter().filter_map(|r| r.get("key").and_then(Json::as_str).map(String::from)).collect()).unwrap_or_default() };
    let walls = row("BuildingType", "BUILDING_WALLS");
    let effects = text(&walls, "effects");
    assert!(effects.contains("[ICON_BULLET][KW=KEYWORD_GUARD]Guards[\\KW]: Wall Guard (HP 60, attack 30, defence 30)"), "{effects}");
    assert!(keys(&walls).contains(&"KEYWORD_GUARD".to_string()), "{walls}");
    let palisade = row("BuildingType", "BUILDING_PALISADE");
    assert!(text(&palisade, "effects").contains("[KW=KEYWORD_GUARD]Guards[\\KW]: Palisade Guard (HP 60, attack 30, defence 30)"), "{palisade}");
    let palace = row("BuildingType", "BUILDING_PALACE_BANNOR");
    assert!(text(&palace, "effects").contains("[KW=KEYWORD_GUARD]Guards[\\KW]: Palace Guard (HP 60, attack 35, defence 35)"), "{palace}");
    for (ty, of) in [
        ("UNIT_TOWN_GUARD", "of a city with no Palace or wall building"),
        ("UNIT_PALISADE_GUARD", "of a city with a Palisade"),
        ("UNIT_PALACE_GUARD", "of a city with a Palace"),
        ("UNIT_WALL_GUARD", "of a city with a Wall of Stone, Walls, or a Free City Charter"),
        ("UNIT_TREANT_GUARD", "of a city with Living Walls"),
    ] {
        let e = row("UnitType", ty);
        let effects = text(&e, "effects");
        assert!(effects.contains(&format!("[ICON_BULLET][KW=KEYWORD_GUARD]Guard[\\KW] {of}")), "{ty}: {effects}");
        assert!(!effects.contains("never trained"), "{ty}: {effects}");
        assert!(keys(&e).contains(&"KEYWORD_GUARD".to_string()), "{ty}: {e}");
    }
    // Squad size techs report their squad place bonus in tech help.
    let (g, _) = game();
    for tech_name in ["TECH_WARFARE", "TECH_MILITARY_STRATEGY"] {
        let help = ffh_play::view::help::tech::tech_help(&g, H, d.t::<TechType>(tech_name));
        assert!(help.contains("[ICON_BULLET]+1 squad place"), "{tech_name}: {help}");
    }
}
