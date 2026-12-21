//! Squads through the human's command layer and views (docs/ENGAGEMENTS.md, "Squads"; the
//! protocol in docs/HUMAN.md): `squad_move`, `squad_auto` and `squad_sort` on a staged army, and
//! what the unit views, the `group` query and the Military screen show of its squads after each.
//! Asserts only what holds for any arrangement the rules' auto formation makes.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::GameSetup;
use ffh_data::*;
use ffh_play::command::{self, CmdErr, Command, Ctx, Plan};
use ffh_play::json::Json;
use ffh_play::view::{self, Viewer};

const H: PlayerId = PlayerId(0);

/// A duel map after `game_init`, player 0's starting units gone, and an army of player 0 of four
/// warriors and three archers on a land plot of the starting area away from any city.
fn game() -> (Game, ArmyId, Vec<UnitId>) {
    let d = ffh_data::global();
    let setup = GameSetup::standard(d, 2, "WORLDSIZE_DUEL", 5);
    let mut g = Game::new(d, setup);
    g.game_init();
    let u = g.players[H].units[0];
    let (x, y) = (g.units[u].x, g.units[u].y);
    for u in g.players[H].units.clone() {
        g.unit_kill(u, false, None);
    }
    let (ox, oy) = (0..=3)
        .flat_map(|r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (x + dx, y + dy))))
        .find(|&(ox, oy)| g.map.plot_xy(ox, oy).is_some_and(|q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none()))
        .expect("land near the start");
    let (w, a) = (d.t::<UnitType>("UNIT_WARRIOR"), d.t::<UnitType>("UNIT_ARCHER"));
    let units: Vec<UnitId> = [w, w, w, w, a, a, a].into_iter().map(|t| g.player_init_unit(H, t, ox, oy, None, None)).collect();
    let army = g.army_form(H, &units).expect("formed");
    g.player_army_sync(H);
    (g, army, units)
}

/// Validates `cmd` for the human and applies it.
fn run(g: &mut Game, cmd: &Command) -> Result<(), CmdErr> {
    match command::validate(g, H, cmd, &Ctx { events: &[] })? {
        Plan::Apply(a) => {
            command::apply(g, H, &a);
            Ok(())
        }
        other => panic!("{cmd:?}: {other:?}"),
    }
}

/// The reason of a refusal.
fn refused(r: Result<(), CmdErr>) -> String {
    match r {
        Err(CmdErr::Cannot(s)) | Err(CmdErr::Invalid(s)) => s,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn int(j: &Json, key: &str) -> i64 {
    j.get(key).and_then(Json::as_i64).unwrap_or_else(|| panic!("`{key}` in {j}"))
}

fn flag(j: &Json, key: &str) -> bool {
    match j.get(key) {
        Some(Json::Bool(b)) => *b,
        _ => panic!("`{key}` in {j}"),
    }
}

/// The `group` query's squads for `units`.
fn squads(g: &Game, units: &[UnitId]) -> Vec<Json> {
    let grp = view::units::group(&Viewer::new(g, H, false), units).unwrap();
    grp.get("squads").and_then(Json::as_arr).unwrap_or_else(|| panic!("squads in {grp}")).to_vec()
}

/// A squad's cells as unit ids.
fn cells(sq: &Json) -> Vec<Option<u32>> {
    let c = sq.get("cells").and_then(Json::as_arr).expect("cells");
    assert_eq!(c.len(), 9, "{sq}");
    c.iter().map(|x| x.as_i64().map(|v| v as u32)).collect()
}

/// The board as the views show it agrees with itself: every unit stands in exactly one listed
/// squad, in the cell its own view names, with that squad's id, number and Auto flag; numbers run
/// 1, 2, ... in order; each squad's places count its units.
fn check_consistent(g: &Game, units: &[UnitId]) -> Vec<Json> {
    let list = squads(g, units);
    let v = Viewer::new(g, H, false);
    for (i, sq) in list.iter().enumerate() {
        assert_eq!(int(sq, "num"), i as i64 + 1, "numbers in order: {sq}");
        assert_eq!(sq.get("kind").and_then(Json::as_str), Some("army"), "{sq}");
        let n = cells(sq).iter().flatten().count() as i64;
        assert_eq!(int(sq, "places"), n, "{sq}");
        assert!(n >= 1 && n <= int(sq, "max_places"), "{sq}");
    }
    for &u in units {
        let holding: Vec<(usize, usize)> = list.iter().enumerate().flat_map(|(i, sq)| cells(sq).into_iter().enumerate().filter(move |(_, c)| *c == Some(u.0)).map(move |(c, _)| (i, c))).collect();
        assert_eq!(holding.len(), 1, "unit {} stands once: {list:?}", u.0);
        let (i, c) = holding[0];
        let us = view::unit_json(&v, u);
        let s = us.get("squad").unwrap_or_else(|| panic!("squad in {us}"));
        assert_eq!(int(s, "id"), int(&list[i], "id"), "{us}");
        assert_eq!(int(s, "num"), int(&list[i], "num"), "{us}");
        assert_eq!(int(s, "cell"), c as i64, "{us}");
        assert_eq!(flag(s, "auto"), flag(&list[i], "auto"), "{us}");
    }
    list
}

/// The squad (index in `list`) that holds unit `u`, and its cell.
fn where_is(list: &[Json], u: UnitId) -> (usize, usize) {
    list.iter().enumerate().find_map(|(i, sq)| cells(sq).iter().position(|&c| c == Some(u.0)).map(|c| (i, c))).expect("in a squad")
}

/// The view's unit list, by unit id.
fn listed(v: &Viewer) -> Vec<Json> {
    view::units(v).as_arr().expect("units").to_vec()
}

fn listed_unit(list: &[Json], u: UnitId) -> Json {
    list.iter().find(|j| int(j, "id") == u.0 as i64).unwrap_or_else(|| panic!("unit {} listed", u.0)).clone()
}

/// Where the map draws each unit (the view's `stand`): every unit of the staged army stands, the
/// units of one layout share a rank and stand in their layout cells, the plot's ranks run 0..n
/// with rank 0 the strongest squad; a unit in no squad has no `stand`; a foreign unit the human
/// sees has one.
#[test]
fn units_stand_where_their_squad_layouts_put_them() {
    let (mut g, _army, units) = game();
    let (x, y) = (g.units[units[0]].x, g.units[units[0]].y);
    let settler = g.player_init_unit(H, g.d.t::<UnitType>("UNIT_SETTLER"), x, y, None, None);
    assert!(!g.unit_in_squads(settler));
    // A warrior of player 1 next to the army, where the human sees it.
    let other = PlayerId(1);
    let (fx, fy) = (-1..=1)
        .flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
        .filter(|&q| q != (x, y))
        .find(|&(fx, fy)| g.map.plot_xy(fx, fy).is_some_and(|q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].plot_city.is_none() && g.map.plots[q].units.is_empty()))
        .expect("land next to the army");
    let foreign = g.player_init_unit(other, g.d.t::<UnitType>("UNIT_WARRIOR"), fx, fy, None, None);
    g.player_squad_sync(H);

    let v = Viewer::new(&g, H, false);
    assert!(v.unit_visible(foreign), "the human sees the foreign warrior");
    let list = listed(&v);
    let plot = g.map.plot_xy(x, y).unwrap();
    let layouts = g.squad_layouts_at(H, plot);
    assert!(layouts.len() >= 2, "7 units make two squads at least: {layouts:?}");

    let mut ranks: Vec<(i64, i64)> = Vec::new(); // (rank, strength) of each layout
    for l in &layouts {
        let mut rank = None;
        let mut strength = 0i64;
        let mut seen_cells = Vec::new();
        for (u, cell) in l.units() {
            let j = listed_unit(&list, u);
            let s = j.get("stand").unwrap_or_else(|| panic!("stand in {j}"));
            assert_eq!(int(s, "cell"), cell as i64, "{j}");
            assert!(!seen_cells.contains(&cell), "distinct cells: {l:?}");
            seen_cells.push(cell);
            let large = g.unit_engage_large(u);
            assert_eq!(s.get("large").is_some(), large, "{j}");
            let r = int(s, "rank");
            assert!(rank.is_none_or(|x| x == r), "one rank per squad: {l:?}");
            rank = Some(r);
            strength += g.unit_attack_rating(u) as i64 * (1 + large as i64);
        }
        ranks.push((rank.expect("a squad has units"), strength));
    }
    // Every staged unit stands.
    for &u in &units {
        assert!(listed_unit(&list, u).get("stand").is_some(), "unit {} stands", u.0);
    }
    let mut rs: Vec<i64> = ranks.iter().map(|&(r, _)| r).collect();
    rs.sort();
    assert_eq!(rs, (0..layouts.len() as i64).collect::<Vec<_>>(), "ranks without gaps: {ranks:?}");
    let max = ranks.iter().map(|&(_, s)| s).max().unwrap();
    assert_eq!(ranks.iter().find(|&&(r, _)| r == 0).unwrap().1, max, "rank 0 is the strongest: {ranks:?}");

    // A unit in no squad stands nowhere.
    assert!(listed_unit(&list, settler).get("stand").is_none());
    // The foreign warrior is alone on its plot: rank 0.
    let j = listed_unit(&list, foreign);
    let s = j.get("stand").unwrap_or_else(|| panic!("stand in {j}"));
    assert_eq!(int(s, "rank"), 0, "{j}");
    let fplot = g.map.plot_xy(fx, fy).unwrap();
    assert_eq!(Some(int(s, "cell") as u8), g.squad_layouts_at(other, fplot)[0].cell_of(foreign), "{j}");
}

#[test]
fn squad_commands_change_the_board_the_views_show() {
    let (mut g, army, units) = game();
    let list = check_consistent(&g, &units);
    assert!(list.iter().all(|sq| flag(sq, "auto")), "new squads are Auto: {list:?}");
    // The Military screen lists the army's squads, as the group query does.
    let screen = view::armies::screen(&Viewer::new(&g, H, false));
    let e = screen.get("armies").and_then(Json::as_arr).unwrap().iter().find(|j| int(j, "id") == army.0 as i64).unwrap().clone();
    assert_eq!(e.get("squads").and_then(Json::as_arr).map(|a| a.len()), Some(list.len()), "{e}");

    // A unit to a new squad of its own: both squads hand-set.
    let u = units[0];
    let (from, _) = where_is(&list, u);
    let from_id = SquadId(int(&list[from], "id") as u32);
    run(&mut g, &Command::SquadMove { unit: u, squad: None, cell: None }).unwrap();
    let list = check_consistent(&g, &units);
    let (i, _) = where_is(&list, u);
    assert_eq!(cells(&list[i]).iter().flatten().count(), 1, "a squad of one: {list:?}");
    assert!(!flag(&list[i], "auto"), "{list:?}");
    let old = list.iter().find(|sq| int(sq, "id") == from_id.0 as i64).expect("the old squad has units left");
    assert!(!flag(old, "auto"), "{old}");
    // Alone in its squad, it cannot form another one.
    assert!(refused(run(&mut g, &Command::SquadMove { unit: u, squad: None, cell: None })).contains("already a squad of its own"));

    // Back into the old squad, in a free cell named: it stands there.
    let free = cells(old).iter().position(|c| c.is_none()).expect("a free cell");
    run(&mut g, &Command::SquadMove { unit: u, squad: Some(from_id), cell: Some(free as u8) }).unwrap();
    let list = check_consistent(&g, &units);
    let (i, c) = where_is(&list, u);
    assert_eq!((int(&list[i], "id"), c), (from_id.0 as i64, free), "{list:?}");
    // Onto a unit of the same size: the two swap.
    let other = cells(&list[i]).iter().enumerate().find_map(|(c, x)| x.filter(|&x| x != u.0).map(|x| (c, UnitId(x)))).expect("another unit");
    run(&mut g, &Command::SquadMove { unit: u, squad: Some(from_id), cell: Some(other.0 as u8) }).unwrap();
    let list = check_consistent(&g, &units);
    assert_eq!(where_is(&list, u).1, other.0, "{list:?}");
    assert_eq!(where_is(&list, other.1).1, free, "{list:?}");
    // Refusals carry the rules' words and change nothing.
    let before = list.clone();
    assert!(refused(run(&mut g, &Command::SquadMove { unit: u, squad: Some(from_id), cell: Some(9) })).contains("outside the squad"));
    assert!(refused(run(&mut g, &Command::SquadMove { unit: u, squad: Some(SquadId(9999)), cell: None })).contains("no such squad"));
    assert!(matches!(run(&mut g, &Command::SquadAuto { squad: SquadId(9999) }), Err(CmdErr::Cannot(_))));
    assert!(matches!(run(&mut g, &Command::SquadSort { squads: vec![] }), Err(CmdErr::Invalid(_))));
    assert_eq!(squads(&g, &units), before);

    // Auto: the squad is the auto formation's again.
    run(&mut g, &Command::SquadAuto { squad: from_id }).unwrap();
    let list = check_consistent(&g, &units);
    assert!(flag(list.iter().find(|sq| int(sq, "id") == from_id.0 as i64).unwrap(), "auto"), "{list:?}");

    // Auto-sort of every squad: as few squads as hold the units, all Auto.
    let ids: Vec<SquadId> = list.iter().map(|sq| SquadId(int(sq, "id") as u32)).collect();
    run(&mut g, &Command::SquadSort { squads: ids }).unwrap();
    let list = check_consistent(&g, &units);
    let cap = g.player_squad_places(H) as usize;
    assert_eq!(list.len(), units.len().div_ceil(cap), "{list:?}");
    assert!(list.iter().all(|sq| flag(sq, "auto")), "{list:?}");
}

/// Squad `s` in the listing of unit `u`'s plot.
fn listed_squad(g: &Game, u: UnitId, s: SquadId) -> Json {
    squads(g, &[u]).into_iter().find(|q| int(q, "id") == s.0 as i64).expect("the squad is listed")
}

#[test]
fn military_state_orders_and_views_distinguish_gildens_escort_from_the_army() {
    let (mut g, a, units) = game();
    let civic = g.d.t::<CivicType>("CIVIC_MILITARY_STATE");
    let option = g.d.civics[civic].civic_option_type.unwrap();
    g.player_set_civics(H, option, Some(civic));
    let (x, y) = g.map.xy(g.army_plot(a).unwrap());
    let hero = g.player_init_unit(H, g.d.t::<UnitType>("UNIT_GILDEN"), x, y, None, None);
    let worker = g.player_init_unit(H, g.d.t::<UnitType>("UNIT_WORKER"), x, y, None, None);
    g.player_army_sync(H);
    let sid = g.units[hero].squad.unwrap();
    let line = units.iter().copied().find(|&u| g.units[u].squad.is_some()).unwrap();
    let outside = units.iter().copied().find(|&u| g.units[u].squad.is_none()).unwrap();
    let ordinary = g.units[line].squad.unwrap();
    let v = Viewer::new(&g, H, false);
    assert!(flag(&view::me(&v), "military_state"));
    let roster = listed(&v);
    assert!(flag(&listed_unit(&roster, hero), "hero"));
    assert!(flag(&listed_unit(&roster, outside), "can_escort"));
    assert!(listed_unit(&roster, worker).get("can_escort").is_none());
    let layout = squads(&g, &[hero]);
    assert!(layout.iter().any(|s| flag(s, "dealt")));
    let enter = |unit| Command::SquadMove { unit, squad: Some(sid), cell: None };
    let before = g.save();
    refused(run(&mut g, &enter(worker)));
    refused(run(&mut g, &Command::SquadMove { unit: outside, squad: Some(ordinary), cell: None }));
    refused(run(&mut g, &Command::SquadAuto { squad: sid }));
    refused(run(&mut g, &Command::SquadSort { squads: vec![sid, ordinary] }));
    assert_eq!(g.save(), before);
    run(&mut g, &enter(outside)).unwrap();
    run(&mut g, &enter(line)).unwrap();
    let layout = squads(&g, &[hero]);
    let (index, cell) = where_is(&layout, outside);
    assert_eq!(where_is(&layout, hero).0, index);
    assert_eq!(where_is(&layout, line).0, index);
    let fixed = &layout[index];
    assert_eq!(int(fixed, "hero"), hero.0 as i64);
    assert!(!flag(fixed, "auto") && !flag(fixed, "dealt"));
    let v = Viewer::new(&g, H, false);
    let soldier = listed_unit(&listed(&v), outside);
    assert_eq!(int(&soldier, "army"), a.0 as i64);
    assert_eq!(int(soldier.get("squad").unwrap(), "hero"), hero.0 as i64);
    assert_eq!(int(soldier.get("stand").unwrap(), "cell"), cell as i64);
    let dealt = layout.iter().find(|s| flag(s, "dealt")).unwrap();
    assert_eq!(int(dealt, "reserve") + int(dealt, "places"), units.len() as i64 - 2);
    run(&mut g, &Command::SquadMove { unit: outside, squad: None, cell: None }).unwrap();
    assert_ne!(g.units[outside].squad, Some(sid));
    assert_eq!(g.units[outside].army, Some(a));
    g.army_decommission(H, a).unwrap();
    let normal = g.units[outside].squad.unwrap();
    assert!(!g.squad_is_dealt(normal));
    // A group again: its squads can be arranged, though the civic stays.
    let free = (0..9).find(|&c| squads(&g, &[outside]).iter().all(|s| int(s, "id") != normal.0 as i64 || s.get("cells").and_then(Json::as_arr).unwrap()[c as usize].is_null())).unwrap();
    run(&mut g, &Command::SquadMove { unit: outside, squad: Some(normal), cell: Some(free) }).unwrap();
    assert!(!flag(&listed_squad(&g, outside, normal), "auto"));
    run(&mut g, &Command::SquadAuto { squad: normal }).unwrap();
    run(&mut g, &Command::SquadSort { squads: vec![normal] }).unwrap();
    assert!(flag(&listed_squad(&g, outside, normal), "auto"));
    run(&mut g, &enter(outside)).unwrap();
    g.player_set_civics(H, option, None);
    g.player_army_sync(H);
    assert!(!flag(&view::me(&Viewer::new(&g, H, false)), "military_state"));
    assert_eq!(g.units[outside].squad, Some(sid));
    let ordinary = units.iter().find_map(|&u| g.units[u].squad.filter(|&s| s != sid)).unwrap();
    run(&mut g, &Command::SquadAuto { squad: ordinary }).unwrap();
    refused(run(&mut g, &Command::SquadAuto { squad: sid }));
}

#[test]
fn a_legacy_automatic_hero_gets_an_editable_grid_on_load() {
    use ffh_play::{human::AdvisorAnswerer, Session, SessionOptions};
    use std::sync::Arc;

    let (mut g, a, troops) = game();
    g.setup.players[0].human = true;
    g.setup.players[0].slot_status = ffh_core::setup::SlotStatus::Taken;
    g.player_update_human(H);
    let civic = g.d.t::<CivicType>("CIVIC_MILITARY_STATE");
    g.player_set_civics(H, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
    let (x, y) = g.map.xy(g.army_plot(a).unwrap());
    let hero = g.player_init_unit(H, g.d.t::<UnitType>("UNIT_GILDEN"), x, y, None, None);
    g.player_army_sync(H);
    // Old saves gave a hero the same squad id as the soldiers in the deal.
    let old = troops.iter().find_map(|&u| g.units[u].squad).unwrap();
    assert!(g.squads[old].dealt);
    g.units[hero].squad = Some(old);
    let bytes = g.save();
    let session = Session::load(&bytes, None, Arc::new(AdvisorAnswerer), SessionOptions::default()).unwrap();
    session.read(|restored| {
        let id = restored.units[hero].squad.unwrap();
        assert_ne!(id, old);
        assert!(restored.squads[id].hand_set);
        assert!(troops.iter().all(|&u| restored.units[u].squad != Some(id)));
        restored.squad_move_check(H, troops[0], ffh_core::army::SquadDest::Squad(id), None).unwrap();
    });
}

/// Either force can march away. Gilden keeps his companion and the other
/// soldiers keep their army's name, orders and commission.
#[test]
fn a_hero_and_the_parent_army_can_march_separately() {
    for march_hero in [true, false] {
        let (mut g, army, units) = game();
        let civic = g.d.t::<CivicType>("CIVIC_MILITARY_STATE");
        g.player_set_civics(H, g.d.civics[civic].civic_option_type.unwrap(), Some(civic));
        let from = g.army_plot(army).unwrap();
        let (x, y) = g.map.xy(from);
        let hero = g.player_init_unit(H, g.d.t::<UnitType>("UNIT_GILDEN"), x, y, None, None);
        g.player_army_sync(H);
        let sid = g.units[hero].squad.unwrap();
        let companion = units[0];
        run(&mut g, &Command::SquadMove { unit: companion, squad: Some(sid), cell: None }).unwrap();
        let cell = g.units[companion].squad_cell;
        let viewer = Viewer::new(&g, H, false);
        let group = view::units::group(&viewer, &units[1..]).unwrap();
        let orders: Vec<_> = group.get("actions").unwrap().as_arr().unwrap().iter()
            .filter_map(|a| a.get("army").and_then(Json::as_str)).collect();
        assert!(orders.contains(&"decommission"), "{orders:?}");
        assert!(!orders.contains(&"split"));
        let (tx, ty) = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
            .find(|&(tx, ty)| g.map.plot_xy(tx, ty).is_some_and(|q| !g.plot_is_water(q) && !g.plot_is_impassable(q) && g.map.plots[q].units.is_empty()))
            .expect("an adjacent free land plot");
        let to = g.map.plot_xy(tx, ty).unwrap();
        let moving = if march_hero { vec![hero, companion] } else { units[1..].to_vec() };
        run(&mut g, &Command::Move { units: moving, x: tx, y: ty, append: false, declare_war: None, confirm_end_siege: false }).unwrap();
        for u in [hero, companion] {
            assert_eq!(g.unit_plot_opt(u), Some(if march_hero { to } else { from }));
            assert_eq!(g.units[u].squad, Some(sid));
        }
        assert_eq!(g.units[companion].squad_cell, cell);
        assert!(g.armies[army].commissioned);
        for &u in &units[1..] {
            assert_eq!(g.unit_plot_opt(u), Some(if march_hero { from } else { to }));
            assert_eq!(g.units[u].army, Some(army), "which force marched? hero = {march_hero}");
        }
    }
}
