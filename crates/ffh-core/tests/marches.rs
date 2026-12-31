//! The Marches map script (`ffh_core::mapscript::marches`): what holds on every generated map.

use std::sync::Arc;

use ffh_core::mana::is_mana;
use ffh_core::mapscript::marches::layout::{Biome, Kind};
use ffh_core::mapscript::marches::{MarchesMapScript, StartStop};
use ffh_core::setup::{GameSetup, SetupOptions};
use ffh_core::{Game, PlayerId, PlotIdx};
use ffh_data::*;

/// A Marches game as `ffh-cli`'s `new_game` builds one, `force` civilizations on the first slots.
fn game(world: &str, civs: usize, seed: u32, force: &[&str]) -> (Game, Arc<MarchesMapScript>) {
    let d = ffh_data::global();
    let o = SetupOptions::new(d, civs, world, seed);
    let mut setup = GameSetup::from_options(d, &o);
    for (slot, name) in force.iter().enumerate() {
        let civ = d.t::<CivilizationType>(name);
        let leaders: Vec<LeaderHeadType> = d.leader_heads.keys().filter(|&l| d.civilizations[civ].leaders[l]).collect();
        setup.players[slot].civ = Some(civ);
        setup.players[slot].leader = Some(leaders[seed as usize % leaders.len()]);
    }
    let mut g = Game::new(d, setup);
    g.handicap = o.handicap;
    let ms = Arc::new(MarchesMapScript::default());
    g.setup.map_script = "Marches".into();
    g.map_script = ms.clone();
    g.game_init();
    (g, ms)
}

const CASES: [(&str, usize, u32); 4] =
    [("WORLDSIZE_DUEL", 2, 1), ("WORLDSIZE_TINY", 3, 2), ("WORLDSIZE_SMALL", 5, 3), ("WORLDSIZE_STANDARD", 7, 4)];

/// Steps between two plots (the map wraps east-west).
fn cheb(g: &Game, a: PlotIdx, b: PlotIdx) -> i32 {
    let (ax, ay) = g.map.xy(a);
    let (bx, by) = g.map.xy(b);
    g.step_distance(ax, ay, bx, by)
}

fn fat_cross(g: &Game, p: PlotIdx) -> Vec<PlotIdx> {
    let (x, y) = g.map.xy(p);
    (0..21).filter_map(|k| g.plot_city(x, y, k)).collect()
}

fn habitable(g: &Game, p: PlotIdx) -> bool {
    !g.plot_is_water(p) && !g.plot_is_peak(p)
}

/// Starts, seas and resources on maps of several sizes.
#[test]
fn generated_maps_hold_the_plan() {
    for (world, civs, seed) in CASES {
        let (g, ms) = game(world, civs, seed, &[]);
        let d = g.d;
        let plan = ms.plan().expect("a plan after generation");
        let w = &plan.world;
        let ctx = format!("{world} seed {seed}");
        assert_eq!(plan.civs.len(), civs, "{ctx}");
        assert!(ms.bonus_report().is_some(), "{ctx}");
        assert!(g.map.wrap_x && !g.map.wrap_y, "{ctx}: the map wraps east-west only");
        // No land on the two seam columns but the Shelf's ice: the ocean runs across the seam.
        for y in 0..g.map.grid_height {
            for x in [0, g.map.grid_width - 1] {
                let q = g.map.plot_xy(x, y).unwrap();
                assert!(g.plot_is_water(q) || g.map.plots[q].sea_ice, "{ctx}: land at ({x}, {y}) on the seam");
            }
        }
        // The Shelf: the top row is Sea Ice from end to end, with nothing on it but beasts. The Rim:
        // the bottom row is its current from end to end.
        for x in 0..g.map.grid_width {
            assert!(g.map.plots[g.map.plot_xy(x, g.map.grid_height - 1).unwrap()].sea_ice, "{ctx}: no ice at {x}");
            assert!(g.plot_is_rim(g.map.plot_xy(x, 0).unwrap()), "{ctx}: no current at {x}");
        }
        for q in g.map.plot_ids().filter(|&q| g.map.plots[q].sea_ice) {
            let pl = &g.map.plots[q];
            assert!(pl.bonus_type.is_none() && pl.improvement_type.is_none() && pl.plot_city.is_none() && pl.feature_type.is_none(), "{ctx}: something on the ice at {:?}", g.map.xy(q));
        }

        // Starts: one per civ, habitable, in its homeland, not cramped.
        let mut starts = Vec::new();
        for (k, &p) in plan.civs.iter().enumerate() {
            let s = g.player_get_starting_plot(p).unwrap_or_else(|| panic!("{ctx}: player {p:?} has no start"));
            assert!(habitable(&g, s), "{ctx}: start on water or a peak");
            assert_eq!(w.region[s.idx()], w.homes[k], "{ctx}: start outside its homeland");
            assert_eq!(w.regions[w.homes[k] as usize].kind, Kind::Homeland, "{ctx}");
            let cap = PlotIdx(w.regions[w.homes[k] as usize].capital.expect("a homeland has a capital"));
            assert!(cheb(&g, s, cap) <= 2, "{ctx}: start {} steps from the planned capital", cheb(&g, s, cap));
            assert!(!g.plot_is_river(cap) || g.plot_is_river(s), "{ctx}: start off the planned capital's river");
            let ocean = d.defines.min_water_size_for_ocean;
            assert!(!g.plot_is_coastal_land(cap, ocean) || g.plot_is_coastal_land(s, ocean), "{ctx}: start off the planned capital's coast");
            let land = fat_cross(&g, s).into_iter().filter(|&q| !g.plot_is_water(q)).count();
            assert!(land >= 12 || g.plot_is_coastal_land(s, d.defines.min_water_size_for_ocean), "{ctx}: start with {land} land plots, not coastal");
            assert!(!starts.contains(&s), "{ctx}: two civs share a start");
            starts.push(s);
        }

        // No lair or goody hut within 3 steps of a start (unique features are not lairs), but the
        // start dens: `place_start_dens` puts one near every start after the script's hooks
        // (docs/MAPGEN.md, "Start dens"), a Lion Den or a Bear Den.
        let dens = [d.t::<ImprovementType>("IMPROVEMENT_LION_DEN"), d.t::<ImprovementType>("IMPROVEMENT_BEAR_DEN")];
        let mut near_dens = 0;
        for q in g.map.plot_ids() {
            if let Some(i) = g.map.plots[q].improvement_type.filter(|&i| !d.improvements[i].unique) {
                if starts.iter().any(|&s| cheb(&g, s, q) <= 3) {
                    assert!(dens.contains(&i), "{ctx}: {} within 3 of a start", d.type_name(i));
                    near_dens += 1;
                }
            }
        }
        assert!(near_dens <= starts.len(), "{ctx}: {near_dens} dens within 3 of {} starts", starts.len());

        // Seas: every water body of SEA_MIN_PLOTS+ is cut into named seas.
        for q in g.map.plot_ids() {
            if g.plot_is_water(q) {
                let a = g.map.plots[q].area.expect("water has an area");
                if g.map.areas[a].num_tiles >= d.defines.sea_min_plots {
                    assert!(g.map.plots[q].sea.is_some(), "{ctx}: water plot {q:?} of a {}-plot body in no sea", g.map.areas[a].num_tiles);
                }
            }
        }
        assert!(!g.map.seas.is_empty(), "{ctx}");
        assert!(g.map.seas.iter().all(|s| !s.name.is_empty()), "{ctx}");

        // Far-shore resources: none on a starting landmass, but what the start normalizer put in a
        // start's fat cross (the far-shore pass keeps those).
        for q in g.map.plot_ids() {
            let Some(b) = g.map.plots[q].bonus_type else { continue };
            if d.bonuses[b].far_shore && !g.plot_is_water(q) {
                let a = g.map.plots[q].area.unwrap();
                if g.map.areas[a].num_starting_plots > 0 {
                    assert!(starts.iter().any(|&s| fat_cross(&g, s).contains(&q)), "{ctx}: {} on a starting landmass", d.type_name(b));
                }
            }
            // Iron and mithril: never in a homeland (no normalizer adds them).
            if matches!(d.type_name(b), "BONUS_IRON" | "BONUS_MITHRIL") {
                let r = w.region[q.idx()];
                assert!(r == u16::MAX || w.regions[r as usize].kind != Kind::Homeland, "{ctx}: {} in a homeland", d.type_name(b));
            }
        }

        // Homeland floors.
        let food = |b: BonusType| d.bonuses[b].yield_change[0] > 0;
        for &r in &w.homes {
            let reg = &w.regions[r as usize];
            let plots: Vec<PlotIdx> = (0..w.region.len()).filter(|&i| w.region[i] == r).map(|i| PlotIdx(i as u32)).collect();
            let has = |pred: &dyn Fn(BonusType) -> bool| plots.iter().any(|&q| g.map.plots[q].bonus_type.is_some_and(|b| pred(b)));
            assert!(has(&|b| matches!(d.type_name(b), "BONUS_COPPER" | "BONUS_HORSE")), "{ctx}: homeland {r} without copper or horse");
            assert!(has(&|b| d.bonuses[b].happiness > 0 && !d.bonuses[b].far_shore && !is_mana(d, b)), "{ctx}: homeland {r} without a luxury");
            let cap = PlotIdx(reg.capital.expect("a homeland has a capital"));
            assert!(
                plots.iter().any(|&q| g.map.plots[q].bonus_type.is_some_and(|b| is_mana(d, b)) && (2..=4).contains(&cheb(&g, q, cap))),
                "{ctx}: homeland {r} without mana 2-4 from its capital"
            );
            let cross = fat_cross(&g, cap);
            let n_food = cross.iter().filter(|&&q| g.map.plots[q].bonus_type.is_some_and(food)).count();
            // Exempt: no plot of the fat cross could take one more food resource.
            let could = cross.iter().any(|&q| {
                q != cap
                    && g.map.plots[q].bonus_type.is_none()
                    && g.map.plots[q].improvement_type.is_none()
                    && d.bonuses.keys().any(|b| food(b) && d.bonuses[b].placement_order >= 0 && g.plot_can_have_bonus(q, Some(b), true))
            });
            assert!(n_food >= 2 || !could, "{ctx}: capital of homeland {r} with {n_food} food resources");
        }
    }
}

fn fingerprint(g: &Game) -> Vec<String> {
    let mut v: Vec<String> = g
        .map
        .plot_ids()
        .map(|q| {
            let p = &g.map.plots[q];
            format!(
                "{:?} {:?} {:?} {:?} {} {} {:?} {:?} {:?}",
                p.plot_type, p.terrain_type, p.feature_type, p.bonus_type, p.n_of_river, p.w_of_river, p.river_ns_direction, p.river_we_direction, p.sea
            )
        })
        .collect();
    v.extend(g.map.seas.iter().map(|s| s.name.clone()));
    v.extend(g.civ_player_ids().map(|p| format!("{:?}", g.player_get_starting_plot(p))));
    v
}

fn found(g: &Game, p: PlayerId) -> i32 {
    let s = g.player_get_starting_plot(p).unwrap();
    let (x, y) = g.map.xy(s);
    g.player_ai_found_value(p, x, y, -1, false, &[])
}

/// Every start not on another scale (a sprawling civ, the Kuriotates, or more than 4x the lower
/// median) is worth at least 80% of the map's median start by the city-site value
/// (`player_ai_found_value` with `starting_loc` false), the median as the equalizer measured it. Exempt: a start whose equalizer ran out of single changes that raise
/// its value (no change in the list raises it, or it took all 12 steps).
#[test]
fn starts_are_brought_to_a_floor_of_the_median() {
    let mut exempt = 0;
    let mut total = 0;
    for (world, civs, seed) in CASES.iter().copied().chain([("WORLDSIZE_STANDARD", 7, 11), ("WORLDSIZE_LARGE", 9, 12), ("WORLDSIZE_HUGE", 11, 13)]) {
        let (mut g, ms) = game(world, civs, seed, &[]);
        // Measure the start equalizer's score on the same city-free landmass it ran on (before
        // barbarian wonder strongholds change `area.num_cities`).
        let barb = g.barbarian_player();
        g.player_kill_cities(barb);
        let all: Vec<i32> = g.civ_player_ids().map(|p| found(&g, p)).collect();
        let m0 = {
            let mut v = all.clone();
            v.sort();
            v[(v.len() - 1) / 2]
        };
        let civs: Vec<PlayerId> = g.civ_player_ids().collect();
        let other = |i: usize| g.players[civs[i]].sprawling || all[i] > m0 * 4;
        let rep = ms.start_report().expect("a start report");
        assert_eq!(rep.floor, rep.median * 80 / 100);
        for (i, p) in g.civ_player_ids().enumerate() {
            let v = all[i];
            if other(i) {
                continue;
            }
            total += 1;
            // The floor is 80% of the median the equalizer measured before its changes (lifting
            // the low starts moves the median up a little).
            if v < rep.floor {
                let e = rep.civs.iter().find(|e| e.player == p).unwrap();
                assert!(matches!(e.stopped, StartStop::NoGain | StartStop::Steps), "{world} seed {seed}: {p:?} at {v} below the floor {}, stopped {:?}", rep.floor, e.stopped);
                exempt += 1;
            }
        }
    }
    eprintln!("floor: {exempt} of {total} starts exempt");
}

#[test]
fn the_same_seed_gives_the_same_map() {
    let (a, _) = game("WORLDSIZE_SMALL", 5, 9, &[]);
    let (b, _) = game("WORLDSIZE_SMALL", 5, 9, &[]);
    assert_eq!(fingerprint(&a), fingerprint(&b));
    let (c, _) = game("WORLDSIZE_SMALL", 5, 10, &[]);
    assert_ne!(fingerprint(&a), fingerprint(&c));
}

#[test]
fn forced_civilizations_get_their_homes() {
    let d = ffh_data::global();
    let desert = d.t::<TerrainType>("TERRAIN_DESERT");
    for seed in [1, 2, 3] {
        let (g, ms) = game("WORLDSIZE_SMALL", 5, seed, &["CIVILIZATION_MALAKIM", "CIVILIZATION_LANUN"]);
        let plan = ms.plan().unwrap();
        let w = &plan.world;
        let start = |k: usize| g.player_get_starting_plot(plan.civs[k]).unwrap();
        let deserts = |s: PlotIdx| fat_cross(&g, s).into_iter().filter(|&q| g.map.plots[q].terrain_type == Some(desert)).count();
        // Malakim (slot 0): a desert homeland, more desert around the capital than the civs with no
        // preference have on average.
        assert_eq!(g.player_get_civilization_type(PlayerId(0)), Some(d.t("CIVILIZATION_MALAKIM")));
        assert_eq!(w.regions[w.region[start(0).idx()] as usize].biome, Biome::Desert, "seed {seed}");
        let free: Vec<usize> = (0..plan.civs.len())
            .filter(|&k| {
                let c = g.player_get_civilization_type(plan.civs[k]).unwrap();
                d.civilizations[c].home_biome.is_empty() && !d.civilizations[c].home_coast
            })
            .collect();
        if !free.is_empty() {
            let mean = free.iter().map(|&k| deserts(start(k))).sum::<usize>() * 10 / free.len();
            assert!(deserts(start(0)) * 10 > mean, "seed {seed}: Malakim desert {} vs mean {}", deserts(start(0)), mean as f64 / 10.0);
        }
        // Lanun (slot 1): a coastal start.
        assert!(g.plot_is_coastal_land(start(1), d.defines.min_water_size_for_ocean), "seed {seed}: Lanun inland");
    }
}

#[test]
fn a_loaded_game_keeps_the_script_and_its_hooks_fall_back() {
    let (mut g, _) = game("WORLDSIZE_DUEL", 2, 5, &[]);
    let bytes = g.save();
    let mut l = Game::load(g.d, &bytes).expect("load");
    assert_eq!(l.setup.map_script, "Marches");
    let ms = l.map_script.clone();
    assert_eq!(ms.name(), "Marches");
    let q = PlotIdx(0);
    assert_eq!(ms.can_place_bonus_at(&l, q), None);
    assert!(ms.generate_terrain_types(&mut l).is_none());
    assert!(!ms.add_rivers(&mut l));
    assert!(!ms.add_features(&mut l));
    assert!(!ms.add_bonuses(&mut l));
    assert!(!ms.generate_seas(&mut l));
    assert!(!ms.assign_starting_plots(&mut l));
    let imp = l.d.t::<ImprovementType>("IMPROVEMENT_MAELSTROM");
    assert!(ms.unique_improvement_plots(&l, imp).is_none());
    assert_eq!(ms.get_top_latitude(&l), Some(85));
    // A new plan replaces the old one.
    g.regenerate_map();
    for p in g.civ_player_ids() {
        let s = g.player_get_starting_plot(p).expect("a start after regenerating");
        assert!(habitable(&g, s));
    }
}

/// Turns run on a Marches map (ffh-core has no AI: each player's turn is ended as it starts; the
/// AI's games on Marches are `ffh stats --map Marches`).
#[test]
fn a_marches_game_plays_turns() {
    let (mut g, _) = game("WORLDSIZE_TINY", 3, 6, &[]);
    g.autorun = true;
    let end = g.game_turn() + 20;
    let mut updates = 0;
    while g.game_turn() < end && updates < 20_000 {
        g.update();
        updates += 1;
        for p in g.player_ids().collect::<Vec<_>>() {
            if g.players[p].turn_active {
                g.player_set_turn_active(p, false, false);
            }
        }
    }
    assert_eq!(g.game_turn(), end, "20 turns in {updates} updates");
}

/// Card: The Falling of the Wings. The Republic of Ash raises an island from empty sea, joined to a major
/// landmass by a bridge alone, with its four cities; Carcosa still finds water after it.
#[test]
fn the_republic_of_ash_raises_an_island() {
    use ffh_core::ffh::cards::new_civs_2 as nc;
    // (The small and large worlds have islands of 20 tiles or more nearer than the mainland.)
    let worlds = [("WORLDSIZE_STANDARD", 7, 1), ("WORLDSIZE_STANDARD", 7, 2), ("WORLDSIZE_SMALL", 4, 4), ("WORLDSIZE_SMALL", 4, 8), ("WORLDSIZE_LARGE", 4, 5), ("WORLDSIZE_TINY", 4, 3)];
    for (world, civs, seed) in worlds {
        let (mut g, _) = game(world, civs, seed, &[]);
        let largest = g.map.areas.iter().filter(|(_, a)| !a.water).map(|(_, a)| a.num_tiles).max().unwrap();
        let before: Vec<bool> = g.map.plot_ids().map(|q| g.plot_is_water(q)).collect();
        let used: Vec<bool> = g.map.plot_ids().map(|q| g.map.plots[q].owner.is_some() || g.map.plots[q].bonus_type.is_some()).collect();
        let at = g.map.plot_ids().filter(|&q| !g.plot_is_water(q)).nth(300).unwrap();
        let sariel = nc::fire_scorched_host(&mut g, at).expect("it descends");
        let bridges = g.armageddon.bridges.clone();
        let island: Vec<PlotIdx> = g.map.plot_ids().filter(|&q| before[q.idx()] && !g.plot_is_water(q) && !bridges.contains(&q)).collect();
        let host = g.units[sariel].owner;
        let capital = g.city_plot(g.players[host].cities[0]);
        assert!(island.len() >= nc::ASH_ISLAND_MIN && island.contains(&capital), "seed {seed}: {}", island.len());
        assert!(island.iter().all(|q| !used[q.idx()]), "seed {seed}: empty sea");
        // Land beside it is its own or the bridge's.
        for &q in &island {
            let (x, y) = g.map.xy(q);
            for n in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))).filter_map(|(dx, dy)| g.plot_xy(x, y, dx, dy)) {
                assert!(before[n.idx()], "seed {seed}: it touches land");
            }
        }
        let area = g.map.plots[capital].area.unwrap();
        assert!(!bridges.is_empty() && g.map.areas[area].num_tiles - (island.len() + bridges.len()) as i32 >= largest / 4, "{world} seed {seed}: joined to the mainland");
        // Its Settlers' cities stand on it.
        assert_eq!(g.players[host].cities.len(), 4, "seed {seed}");
        assert!(g.players[host].cities.iter().all(|&c| island.contains(&g.city_plot(c))), "seed {seed}");
        g.carcosa_rise();
        assert!(g.armageddon.bridges.len() > bridges.len(), "seed {seed}: Carcosa rises from the sea, joined by its own bridges");
        assert!(bridges.iter().all(|&b| g.plot_is_raised_bridge(b)));
    }
}
