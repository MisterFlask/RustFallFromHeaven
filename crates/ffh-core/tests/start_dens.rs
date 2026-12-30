//! Start dens (docs/MAPGEN.md, "Start dens"): one den a player near its start, by the placement
//! rules for any seed; none under No Barbarians or No Lairs; the pack's size by handicap; the pack
//! is one squad; clearing a den pays its gold once and removes it, for a human and an AI unit;
//! saves keep the dens and their packs.

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::setup::{GameSetup, SetupOptions};
use ffh_data::*;

fn game(seed: u32, handicap: &str, options: &[&str]) -> Game {
    let d = ffh_data::global();
    let mut o = SetupOptions::new(d, 4, "WORLDSIZE_SMALL", seed);
    o.player_handicap = d.t::<HandicapType>(handicap);
    o.options = options.iter().map(|&n| d.t::<GameOptionType>(n)).collect();
    let mut g = Game::new(d, GameSetup::from_options(d, &o));
    g.game_init();
    g
}

fn is_den(g: &Game, p: PlotIdx) -> bool {
    let d = g.d;
    let dens = [d.t::<ImprovementType>("IMPROVEMENT_LION_DEN"), d.t::<ImprovementType>("IMPROVEMENT_BEAR_DEN")];
    g.map.plots[p].improvement_type.is_some_and(|i| dens.contains(&i))
}

fn dens(g: &Game) -> Vec<PlotIdx> {
    g.map.plot_ids().filter(|&p| is_den(g, p)).collect()
}

/// The players with a start, and their starting plots.
fn starts(g: &Game) -> Vec<(PlayerId, PlotIdx)> {
    let barbarian = g.barbarian_player();
    g.player_ids().filter(|&p| p != barbarian && g.players[p].alive).filter_map(|p| Some((p, g.player_get_starting_plot(p)?))).collect()
}

fn dist(g: &Game, a: PlotIdx, b: PlotIdx) -> i32 {
    let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
    g.plot_distance(ax, ay, bx, by)
}

/// Steps from `start` to `to` over passable land plots of the start's area (8 directions; units,
/// borders and improvements ignored), `None` beyond `max`.
fn walk(g: &Game, start: PlotIdx, to: PlotIdx, max: i32) -> Option<i32> {
    let area = g.map.plots[start].area;
    let mut seen = vec![start];
    let mut frontier = vec![start];
    for step in 0..=max {
        if frontier.contains(&to) {
            return Some(step);
        }
        let mut next = Vec::new();
        for &q in &frontier {
            let (x, y) = g.map.xy(q);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let Some(n) = g.map.plot_xy(x + dx, y + dy) else { continue };
                    if seen.contains(&n) || g.map.plots[n].area != area || g.plot_is_water(n) || g.plot_is_impassable(n) {
                        continue;
                    }
                    seen.push(n);
                    next.push(n);
                }
            }
        }
        frontier = next;
    }
    None
}

/// Whose den `den` is: the player whose start is nearest (ties: the first).
fn den_player(g: &Game, den: PlotIdx) -> (PlayerId, PlotIdx) {
    *starts(g).iter().min_by_key(|&&(_, s)| dist(g, den, s)).expect("a start")
}

#[test]
fn every_den_keeps_the_placement_rules() {
    let mut placed = 0;
    for seed in 1..=4 {
        let g = game(seed, "HANDICAP_NOBLE", &[]);
        let starts = starts(&g);
        let dens = dens(&g);
        assert!(dens.len() <= starts.len(), "seed {seed}: {} dens, {} players", dens.len(), starts.len());
        let mut owners = Vec::new();
        for &den in &dens {
            let (p, start) = den_player(&g, den);
            assert!(!owners.contains(&p), "seed {seed}: two dens for {p:?}");
            owners.push(p);
            let dd = dist(&g, den, start);
            assert!((3..=5).contains(&dd), "seed {seed}: den at distance {dd}");
            let steps = walk(&g, start, den, dd + 2);
            assert!(steps.is_some_and(|s| (3..=dd + 2).contains(&s)), "seed {seed}: den at distance {dd} walks {steps:?} steps, not 3 to {}", dd + 2);
            for &(o, os) in &starts {
                if o != p {
                    assert!(dist(&g, den, os) >= 3.max(dd), "seed {seed}: den too near {o:?}'s start");
                }
            }
            let plot = &g.map.plots[den];
            assert_eq!(plot.area, g.map.plots[start].area, "seed {seed}: den off the start's area");
            assert!(plot.bonus_type.is_none(), "seed {seed}: den on a resource");
            assert!(!g.plot_is_peak(den) && !g.plot_is_impassable(den) && !g.plot_is_water(den));
            assert!(plot.plot_city.is_none());
            let team = g.players[p].team;
            assert!(plot.revealed[team], "seed {seed}: den not revealed to its player");
            assert_eq!(plot.revealed_improvement_type[team], plot.improvement_type, "seed {seed}: the den is not on its player's map");
            // Its pack: units of the Animals (the dens' lions and bears) that hold.
            assert!(!plot.units.is_empty() && plot.units.iter().all(|&u| g.units[u].owner == g.wild_player_for(g.units[u].unit_type)));
            assert!(plot.units.iter().all(|&u| g.units[u].ai_type == Some(UnitAIType::UNITAI_CITY_DEFENSE)));
        }
        for (i, &a) in dens.iter().enumerate() {
            for &b in &dens[i + 1..] {
                let ((ax, ay), (bx, by)) = (g.map.xy(a), g.map.xy(b));
                assert!(g.step_distance(ax, ay, bx, by) > 1, "seed {seed}: two dens side by side");
            }
        }
        placed += dens.len();
    }
    assert!(placed > 0, "no den in four games");
}

#[test]
fn no_dens_without_barbarians_or_lairs() {
    for option in ["GAMEOPTION_NO_BARBARIANS", "GAMEOPTION_NO_LAIRS"] {
        let g = game(1, "HANDICAP_NOBLE", &[option]);
        assert!(dens(&g).is_empty(), "{option}");
    }
}

#[test]
fn the_pack_size_follows_the_handicap() {
    for (handicap, n) in [("HANDICAP_SETTLER", 2), ("HANDICAP_NOBLE", 2), ("HANDICAP_PRINCE", 3), ("HANDICAP_DEITY", 3)] {
        let g = game(2, handicap, &[]);
        let dens = dens(&g);
        assert!(!dens.is_empty(), "{handicap}");
        for den in dens {
            let info = &g.d.improvements[g.map.plots[den].improvement_type.unwrap()];
            let types: Vec<UnitType> = g.map.plots[den].units.iter().map(|&u| g.units[u].unit_type).collect();
            assert_eq!(types, info.den_guards[..n].to_vec(), "{handicap}");
        }
    }
}

#[test]
fn the_pack_is_one_squad_and_survives_a_save() {
    let g = game(3, "HANDICAP_PRINCE", &[]);
    let animals = g.animal_player();
    let lion = g.d.t::<UnitType>("UNIT_LION");
    for den in dens(&g) {
        let layouts = g.squad_layouts_at(animals, den);
        assert_eq!(layouts.len(), 1, "one squad: {layouts:?}");
        let units = layouts[0].units();
        assert_eq!(units.len(), 3);
        if g.units[units[0].0].unit_type == lion {
            let mut cells: Vec<u8> = units.iter().map(|&(_, c)| c).collect();
            cells.sort();
            cells.dedup();
            assert!(cells.len() == 3 && cells.iter().all(|c| c / 3 == 0), "three Lions in the front row: {cells:?}");
        }
    }
    let g2 = Game::load(g.d, &g.save()).expect("a save of this build");
    assert_eq!(dens(&g2), dens(&g));
    for den in dens(&g) {
        assert_eq!(g2.map.plots[den].units, g.map.plots[den].units);
    }
}

#[test]
fn clearing_a_den_pays_its_gold_once() {
    for human in [false, true] {
        clear_den_by_move(human);
    }
}

/// A unit of the den's player steps onto the emptied den from next to it.
fn clear_den_by_move(human: bool) {
    let mut g = game(4, "HANDICAP_NOBLE", &[]);
    let den = dens(&g)[0];
    let (p, _) = den_player(&g, den);
    let gold = g.d.improvements[g.map.plots[den].improvement_type.unwrap()].clear_gold;
    assert!(gold > 0);
    for u in g.map.plots[den].units.clone() {
        g.unit_kill(u, false, None);
    }
    g.players[p].human = human;
    let (team, barbarian_team) = (g.players[p].team, g.players[g.barbarian_player()].team);
    if !g.at_war(team, barbarian_team) {
        g.team_declare_war(team, barbarian_team, false, None);
    }
    let (x, y) = g.map.xy(den);
    let next = g.map.plot_xy(x + 1, y).filter(|&q| !g.plot_is_water(q)).or_else(|| g.map.plot_xy(x - 1, y)).expect("a plot next to the den");
    let (nx, ny) = g.map.xy(next);
    let warrior = g.player_init_unit(p, g.d.t::<UnitType>("UNIT_WARRIOR"), nx, ny, None, None);
    let before = g.players[p].gold;
    g.unit_set_xy(warrior, x, y, false);
    assert!(g.map.plots[den].improvement_type.is_none(), "human {human}: the den is cleared");
    assert_eq!(g.players[p].gold, before + gold, "human {human}");
    g.unit_set_xy(warrior, nx, ny, false);
    g.unit_set_xy(warrior, x, y, false);
    assert_eq!(g.players[p].gold, before + gold, "human {human}: paid once");
}
