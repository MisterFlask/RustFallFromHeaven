//! Barbarian bands (docs/BARBARIANS.md; `game/barbarian_bands.rs`): the band's size by turn,
//! handicap and game speed; how many units a turn creates; a band's plot, group, rows, types and
//! squad; smaller bands where the area needs fewer; ships still single; determinism; saves.

use std::collections::BTreeMap;

use ffh_core::game::barbarian_bands::{barbarian_band_rows, barbarian_band_size_of, barbarian_bands_this_turn};
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::{GameSetup, SetupOptions};
use ffh_data::*;

fn game(seed: u32, handicap: &str, speed: &str) -> Game {
    let d = ffh_data::global();
    let mut o = SetupOptions::new(d, 2, "WORLDSIZE_SMALL", seed);
    o.handicap = d.t::<HandicapType>(handicap);
    o.game_speed = d.t::<GameSpeedType>(speed);
    let mut g = Game::new(d, GameSetup::from_options(d, &o));
    // (A Fractal map: land and seas.)
    g.map_script = std::sync::Arc::new(ffh_core::mapscript::FractalMapScript::default());
    g.game_init();
    // (A game of AI players only plays at the standard handicap: the game's, which barbarians
    // read, set here.)
    g.handicap = d.t::<HandicapType>(handicap);
    g
}

fn size_at(g: &mut Game, turn: i32) -> i32 {
    g.elapsed_game_turns = turn;
    g.barbarian_band_size()
}

#[test]
fn the_size_grows_with_the_turn() {
    // Noble, Normal: the first barbarian turn is 35, 3 units (BARBARIAN_BAND_SIZE), one more
    // every 40 turns, at most 5.
    let mut g = game(1, "HANDICAP_NOBLE", "GAMESPEED_NORMAL");
    assert_eq!(g.barbarian_first_turn(), 35);
    assert_eq!(g.d.defines.barbarian_band_size, 3);
    let table = [(0, 3), (35, 3), (74, 3), (75, 4), (114, 4), (115, 5), (155, 5), (195, 5), (400, 5)];
    for (turn, size) in table {
        assert_eq!(size_at(&mut g, turn), size, "turn {turn}");
    }
    // A handicap with later barbarians starts later (Settler: 50).
    let mut g = game(1, "HANDICAP_SETTLER", "GAMESPEED_NORMAL");
    assert_eq!(g.barbarian_first_turn(), 50);
    assert_eq!(size_at(&mut g, 89), 3);
    assert_eq!(size_at(&mut g, 90), 4);
    assert_eq!(size_at(&mut g, 129), 4);
    assert_eq!(size_at(&mut g, 130), 5);
    // Marathon (barb_percent 400): the first turn and the step are four times as long.
    let mut g = game(1, "HANDICAP_NOBLE", "GAMESPEED_MARATHON");
    assert_eq!(g.barbarian_first_turn(), 140);
    assert_eq!(size_at(&mut g, 299), 3);
    assert_eq!(size_at(&mut g, 300), 4);
    assert_eq!(size_at(&mut g, 459), 4);
    assert_eq!(size_at(&mut g, 460), 5);
    assert_eq!(size_at(&mut g, 2000), 5);
}

#[test]
fn the_size_is_clamped_to_the_squad() {
    // (past turns, step, BAND_SIZE, BAND_MAX, squad places)
    assert_eq!(barbarian_band_size_of(-10, 40, 2, 5, 5), 2, "before the first turn: the first size");
    assert_eq!(barbarian_band_size_of(1000, 40, 2, 9, 5), 5, "never above the squad's places");
    assert_eq!(barbarian_band_size_of(1000, 40, 2, 4, 5), 4, "nor above BAND_MAX");
    assert_eq!(barbarian_band_size_of(0, 40, 3, 2, 5), 2, "a first size above the max is the max");
    assert_eq!(barbarian_band_size_of(100, 0, 2, 5, 5), 5, "a step of 0 counts as 1");
    assert_eq!(barbarian_band_size_of(0, 40, 0, 5, 5), 1, "at least 1");
    // The defines as shipped keep a band within a squad.
    let d = ffh_data::global();
    assert!(d.defines.barbarian_band_max <= d.defines.engagement_squad_places);
}

#[test]
fn bands_a_turn_and_rows() {
    // (needed, quota, size) -> (bands, n): whole bands of min(size, quota) when one is needed,
    // max(1, (needed / 6 + 1) / n) of them.
    assert_eq!(barbarian_bands_this_turn(0, 20, 3), (0, 3));
    assert_eq!(barbarian_bands_this_turn(2, 20, 3), (0, 3), "short by less than a band: nothing");
    assert_eq!(barbarian_bands_this_turn(3, 20, 3), (1, 3));
    assert_eq!(barbarian_bands_this_turn(17, 20, 3), (1, 3));
    assert_eq!(barbarian_bands_this_turn(29, 40, 3), (1, 3));
    assert_eq!(barbarian_bands_this_turn(30, 40, 3), (2, 3));
    assert_eq!(barbarian_bands_this_turn(40, 50, 2), (3, 2));
    assert_eq!(barbarian_bands_this_turn(30, 50, 5), (1, 5));
    assert_eq!(barbarian_bands_this_turn(1, 1, 4), (1, 1), "a quota of one: a band of one");
    assert_eq!(barbarian_bands_this_turn(2, 2, 4), (1, 2), "a quota below the size: a band of the quota");
    assert_eq!(barbarian_bands_this_turn(1, 2, 4), (0, 2));
    assert_eq!(barbarian_bands_this_turn(5, 0, 4), (0, 0));
    // (front, back): (n - 1) / 2 back units from 3.
    assert_eq!(barbarian_band_rows(1), (1, 0));
    assert_eq!(barbarian_band_rows(2), (2, 0));
    assert_eq!(barbarian_band_rows(3), (2, 1));
    assert_eq!(barbarian_band_rows(4), (3, 1));
    assert_eq!(barbarian_band_rows(5), (3, 2));
}

/// The largest land area.
fn land(g: &Game) -> AreaId {
    g.map.areas.ids().into_iter().filter(|&a| !g.map.areas[a].water).max_by_key(|&a| g.map.areas[a].num_tiles).expect("land")
}

/// What a band must be: on one plot, one group headed by a front unit, `n` units with the
/// front and back counts of `barbarian_band_rows`, at most one type per row, one squad with the
/// front units in the front row.
fn check_band(g: &Game, units: &[UnitId], n: i32) {
    let d = g.d;
    let barbarian = g.barbarian_player();
    assert_eq!(units.len() as i32, n, "{units:?}");
    let plot = g.unit_plot(units[0]);
    assert!(units.iter().all(|&u| g.unit_plot(u) == plot), "one plot");
    let grp = g.units[units[0]].group.expect("a group");
    assert!(units.iter().all(|&u| g.units[u].group == Some(grp)), "one group");
    assert_eq!(g.groups[grp].units.len(), units.len());
    assert!(units.iter().all(|&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_ATTACK)));
    let front = |u: UnitId| d.engage_row_order(g.units[u].unit_type)[0] == 0;
    let fronts: Vec<UnitId> = units.iter().copied().filter(|&u| front(u)).collect();
    let backs: Vec<UnitId> = units.iter().copied().filter(|&u| !front(u)).collect();
    let (f, b) = barbarian_band_rows(n);
    // With no valid type for a row, the band is all of the other.
    assert!((fronts.len() as i32, backs.len() as i32) == (f, b) || fronts.is_empty() || backs.is_empty(), "rows {} / {}", fronts.len(), backs.len());
    let mut types: Vec<UnitType> = fronts.iter().map(|&u| g.units[u].unit_type).collect();
    types.dedup();
    assert!(types.len() <= 1, "one front type: {types:?}");
    let mut types: Vec<UnitType> = backs.iter().map(|&u| g.units[u].unit_type).collect();
    types.dedup();
    assert!(types.len() <= 1, "one back type: {types:?}");
    let head = g.group_get_head_unit(grp).expect("a head");
    if !fronts.is_empty() {
        assert!(front(head), "a front unit heads the band");
    }
    let layouts = g.squad_layouts_at(barbarian, plot);
    assert_eq!(layouts.len(), 1, "one squad: {layouts:?}");
    let cells = layouts[0].units();
    assert_eq!(cells.len(), units.len());
    for (u, c) in cells {
        if front(u) {
            assert_eq!(c / 3, 0, "a front unit in the front row");
        }
    }
}

#[test]
fn a_band_is_one_plot_one_group_one_squad() {
    let mut g = game(2, "HANDICAP_NOBLE", "GAMESPEED_NORMAL");
    let a = land(&g);
    for n in 1..=5 {
        let units = g.create_barbarian_band(a, n);
        assert!(!units.is_empty(), "a band of {n}");
        check_band(&g, &units, n);
    }
}

/// A game where barbarians (not animals) spawn: three civilization cities, past the first turn.
fn spawning(seed: u32) -> Game {
    let mut g = game(seed, "HANDICAP_NOBLE", "GAMESPEED_NORMAL");
    let barbarian = g.barbarian_player();
    let a = land(&g);
    let mut founded = 0;
    for p in [PlayerId(0), PlayerId(1), PlayerId(0)] {
        let site = g.map.plot_ids().find(|&q| g.map.plots[q].area == Some(a) && g.map.plots[q].owner.is_none() && g.map.plots[q].units.is_empty() && !g.plot_is_peak(q) && {
            let (x, y) = g.map.xy(q);
            g.player_can_found(p, x, y, false)
        });
        let Some(q) = site else { continue };
        let (x, y) = g.map.xy(q);
        g.player_init_city(p, x, y, true, true);
        founded += 1;
    }
    assert_eq!(founded, 3);
    g.elapsed_game_turns = 40; // bands of 4 (the first barbarian turn is 35)
    // The barbarians may train a ship.
    let d = g.d;
    let trireme = d.t::<UnitType>("UNIT_TRIREME");
    let bt = g.barbarian_team();
    if let Some(t) = d.units[trireme].prereq_and_tech {
        g.team_set_has_tech(bt, t, true, Some(barbarian), false, false);
    }
    g
}

/// The barbarian units `create_barbarian_units` makes, by area.
fn spawn(g: &mut Game) -> BTreeMap<AreaId, Vec<UnitId>> {
    let barbarian = g.barbarian_player();
    let before = g.players[barbarian].units.clone();
    g.create_barbarian_units();
    let mut out: BTreeMap<AreaId, Vec<UnitId>> = BTreeMap::new();
    for &u in &g.players[barbarian].units {
        if !before.contains(&u) {
            out.entry(g.unit_area(u)).or_default().push(u);
        }
    }
    out
}

#[test]
fn a_turn_creates_the_needed_units_in_bands() {
    let mut g = spawning(3);
    let d = g.d;
    // Deity and Raging Barbarians: enough water for ships (one in 300 unowned water plots).
    g.handicap = d.t::<HandicapType>("HANDICAP_DEITY");
    g.setup.options[GameOptionType::GAMEOPTION_RAGING_BARBARIANS] = true;
    let barbarian = g.barbarian_player();
    let handicap = &d.handicaps[g.handicap];
    let size = g.barbarian_band_size();
    assert_eq!(size, 3);
    let mut needed: BTreeMap<AreaId, i32> = BTreeMap::new();
    for a in g.map.areas.ids() {
        let area = &g.map.areas[a];
        let divisor = if area.water { handicap.unowned_water_tiles_per_barbarian_unit } else { handicap.unowned_tiles_per_barbarian_unit } / 2;
        if divisor > 0 {
            let have = area.units_per_player[barbarian] - area.animals_per_player[barbarian] - g.area_city_guards(a, barbarian);
            needed.insert(a, g.area_get_num_unowned_tiles(a) / divisor - have);
        }
    }
    let made = spawn(&mut g);
    let mut ships = 0;
    let mut bands = 0;
    for (a, units) in &made {
        let need = needed[a];
        assert!(need > 0, "nothing beyond needed");
        if g.map.areas[*a].water {
            // One at a time, needed / 6 + 1 at most, each alone.
            assert!(units.len() as i32 <= need / 6 + 1);
            for &u in units {
                let grp = g.units[u].group.expect("a group");
                assert_eq!(g.groups[grp].units.len(), 1, "a ship alone");
            }
            ships += units.len();
            continue;
        }
        let quota = g.area_get_num_unowned_tiles(*a) / (handicap.unowned_tiles_per_barbarian_unit / 2);
        let (n_bands, n) = barbarian_bands_this_turn(need, quota, size);
        assert!(units.len() as i32 <= n_bands * n, "area {a:?}: {} made, {n_bands} bands of {n} allowed", units.len());
        // Whole bands of `n`.
        let mut by_group: BTreeMap<GroupId, Vec<UnitId>> = BTreeMap::new();
        for &u in units {
            by_group.entry(g.units[u].group.expect("a group")).or_default().push(u);
        }
        for us in by_group.values() {
            assert_eq!(us.len() as i32, n, "a whole band");
            check_band(&g, us, n);
            bands += 1;
        }
        if a == &land(&g) {
            assert_eq!(units.len() as i32, n_bands * n, "the main land area gets all its bands");
            assert_eq!(n, size);
        }
    }
    assert!(bands > 0, "bands made");
    assert!(ships > 0, "ships made");
}

/// The land area's quota and need.
fn need(g: &Game, a: AreaId) -> (i32, i32) {
    let barbarian = g.barbarian_player();
    let divisor = g.d.handicaps[g.handicap].unowned_tiles_per_barbarian_unit;
    let area = &g.map.areas[a];
    let quota = g.area_get_num_unowned_tiles(a) / divisor;
    (quota, quota - (area.units_per_player[barbarian] - area.animals_per_player[barbarian]))
}

#[test]
fn an_area_short_by_less_than_a_band_gets_nothing() {
    // A map whose land is short of its quota.
    let mut g = (4..20).map(spawning).find(|g| need(g, land(g)).1 > 1).expect("land for the barbarians");
    let a = land(&g);
    let size = g.barbarian_band_size();
    // Fill the area to one short of its quota.
    loop {
        let (_, need) = need(&g, a);
        if need <= 1 {
            assert_eq!(need, 1);
            break;
        }
        assert!(!g.create_barbarian_band(a, (need - 1).min(5)).is_empty());
    }
    assert!(size > 1);
    let made = spawn(&mut g);
    assert!(made.get(&a).is_none_or(|u| u.is_empty()), "no partial band: {made:?}");
}

#[test]
fn a_lair_spawns_a_band_of_its_unit() {
    let mut g = spawning(6);
    let d = g.d;
    let barbarian = g.barbarian_player();
    let size = g.barbarian_band_size();
    let lair = d.improvements.keys().find(|&i| d.improvements[i].spawn_unit_type.is_some_and(|u| !d.units[u].animal)).expect("a lair of non-animals");
    let unit = d.improvements[lair].spawn_unit_type.unwrap();
    let plot = g.map.plot_ids().find(|&q| g.map.plots[q].area == Some(land(&g)) && g.map.plots[q].units.is_empty() && g.map.plots[q].owner.is_none() && !g.plot_is_peak(q) && !g.plot_is_water(q)).unwrap();
    g.plot_set_improvement_type(plot, Some(lair));
    let band = g.plot_spawn_lair_band(plot, unit, size);
    assert_eq!(band.len() as i32, size);
    assert!(band.iter().all(|&u| g.units[u].unit_type == unit && g.unit_plot(u) == plot && g.units[u].ai_type == Some(UnitAIType::UNITAI_ATTACK)));
    let grp = g.units[band[0]].group.unwrap();
    assert!(band.iter().all(|&u| g.units[u].group == Some(grp)));
    assert_eq!(g.groups[grp].units.len(), band.len());
    assert_eq!(g.squad_layouts_at(barbarian, plot).len(), 1, "one squad");
    // An animal lair still gives one animal.
    let den = d.improvements.keys().find(|&i| d.improvements[i].spawn_unit_type.is_some_and(|u| d.units[u].animal)).expect("an animal den");
    let animal = d.improvements[den].spawn_unit_type.unwrap();
    let q = g.map.plot_ids().find(|&q| q != plot && g.map.plots[q].area == Some(land(&g)) && g.map.plots[q].units.is_empty() && g.map.plots[q].owner.is_none() && !g.plot_is_peak(q) && !g.plot_is_water(q)).unwrap();
    g.plot_set_improvement_type(q, Some(den));
    let animals = g.animal_player();
    let before = g.players[animals].units.len();
    // plot_do_turn's roll: run the den's turns until it spawns (its chance is the handicap's).
    for _ in 0..2000 {
        g.plot_do_turn(q);
        if g.players[animals].units.len() > before {
            break;
        }
    }
    let new: Vec<UnitId> = g.map.plots[q].units.iter().copied().filter(|&u| g.units[u].owner == animals).collect();
    assert_eq!(new.len(), 1, "one animal");
    assert_eq!(g.units[new[0]].unit_type, animal);
}

#[test]
fn bands_are_deterministic_and_saved() {
    let mut g1 = spawning(5);
    let mut g2 = spawning(5);
    let m1 = spawn(&mut g1);
    let m2 = spawn(&mut g2);
    let key = |g: &Game, m: &BTreeMap<AreaId, Vec<UnitId>>| -> Vec<(UnitId, UnitType, PlotIdx, Option<GroupId>)> { m.values().flatten().map(|&u| (u, g.units[u].unit_type, g.unit_plot(u), g.units[u].group)).collect() };
    assert_eq!(key(&g1, &m1), key(&g2, &m2), "the same seed, the same bands");
    let g3 = Game::load(g1.d, &g1.save()).expect("a save of this build");
    let barbarian = g1.barbarian_player();
    for &u in m1.values().flatten() {
        assert_eq!(g3.units[u].group, g1.units[u].group);
        assert_eq!(g3.units[u].squad, g1.units[u].squad);
        assert_eq!(g3.units[u].squad_cell, g1.units[u].squad_cell);
        let plot = g1.unit_plot(u);
        assert_eq!(g3.squad_layouts_at(barbarian, plot).len(), g1.squad_layouts_at(barbarian, plot).len());
    }
}
