//! Branching a game at a decision (`ffh save` / `ffh resume`): the first step in judging an AI
//! behaviour (CLAUDE.md, "AI changes"; docs/AI.md, "Tools"). A game is played to a turn and saved;
//! the save is resumed twice, the behaviour on and off (its switch), and the local facts it should
//! change are printed turn by turn for both. Up to the fork the two branches are the same game --
//! same map, same opponents, same random-number state -- so the difference is that one decision's
//! (and what follows from it).
//!
//!   ffh save FILE --to-turn T [run options]
//!       play the game the run options describe (as `ffh stats` does) to the turn boundary at
//!       game turn T (every player's moves of turn T made; a resume plays turn T+1 first) and
//!       write it to FILE;
//!   ffh resume FILE --turns N [--watch SPEC]... [--reseed K] [--summary [--per-turn]]
//!          [--save-at T1,T2,.. --save-to PREFIX]
//!       load FILE, give every player the AI (fresh, as after any load), play N turns and print
//!       one line per watch and turn. SPEC is `city:X,Y` (the city there: owner, size, defenders
//!       and their health, defense damage), `player:P` (cities, units, army, power, research,
//!       gold, wars; citizens, the cities' food, food surplus, production and commerce,
//!       improvements worked, gold rate, techs, beakers spent and banked, research share, costs,
//!       culture rate, score as its share of the world in basis points), `area:X,Y,R` (every
//!       player's units within R plots: count, health, types), `unit:ID` (alive?, where, health,
//!       experience) or `plot:X,Y` (its improvement, yields and whether it is worked; the size
//!       and yields of the city whose work area holds it, and that city's owner).
//!       `--reseed K` (an integer) replaces the game RNG's state after loading by a hash of that
//!       state and K, so that K = 0, 1, 2.. play different, reproducible continuations of the
//!       same position: combat and every other die roll part ways at once. Only `soren_rand` is
//!       touched (`map_rand` serves map generation only). Without it the save plays on exactly
//!       as the game it was saved from.
//!       `--summary` prints, instead of the lines, one JSON line at the end: `turn`,
//!       `fork_turn`, `reseed`, `checksum`, `game_on` and `values`, a flat object
//!       `"SPEC FIELD": value` of each watch's final values (numbers, strings, booleans); a
//!       `player:` watch also has `d_FIELD`, the change since the fork, and the player's city
//!       events since the fork, counted turn by turn as `ffh stats` counts them:
//!       `lost_barb` / `taken_barb` (cities lost to the barbarians, captured or razed, and taken
//!       from them) and `lost_civ` / `taken_civ` (the same with civilizations; for the
//!       barbarian player, its cities lost to and taken from civilizations).
//!       With `--per-turn` it first prints one such line (`turn`, `values`) at the fork and after
//!       each turn.
//!       `--save-at` writes the game at each listed turn boundary to `PREFIX<turn>.ffhsave`,
//!       as `ffh save --to-turn` would: one played game gives the saves of many forks, and its
//!       `--per-turn` lines are their off branches (a resumed save plays on as the game it was
//!       saved from). `FFH_TELEMETRY_FILE=PATH` writes the telemetry events from the fork on
//!       (a save holds none).
//!
//! `ffh force` (force.rs) resumes a save the same way with one option forced for one player; it
//! shares this module's loading, reseeding and facts, so that its unforced branch is `ffh resume`.
//!
//! `tools/ai-branch.sh` runs the pair and shows them side by side; with `--rolls N` it resumes
//! each branch N times (`--reseed 1..N --summary`) and tabulates the distributions
//! (`tools/ai-branch-rolls.py`).

use std::sync::Arc;

use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::mapscript::FractalMapScript;
use ffh_core::save::LoadError;
use ffh_data::*;

use crate::run;

pub(crate) fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("{msg}");
    std::process::exit(2)
}

/// `ffh save FILE --to-turn T [run options]`.
pub fn cmd_save(args: &[String], parse: impl Fn(&[String]) -> run::RunConfig) {
    let file = args.first().unwrap_or_else(|| fail("usage: ffh save FILE --to-turn T [run options]"));
    let mut rest: Vec<String> = Vec::new();
    let mut to_turn = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--to-turn" {
            to_turn = args.get(i + 1).and_then(|v| v.parse::<i32>().ok());
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    let to_turn = to_turn.unwrap_or_else(|| fail("ffh save: --to-turn T is required"));
    let mut cfg = parse(&rest);
    let (mut g, _) = run::new_game(&cfg);
    cfg.turns = to_turn - g.game_turn();
    cfg.until_supremacy = false;
    run::play(&mut g, &cfg, |_, _| {});
    // The safe point: no player's turn active (where `play` stops anyway).
    while g.game_state == GameStateType::GAMESTATE_ON && !g.at_turn_boundary() {
        g.update();
    }
    if g.game_turn() != to_turn {
        fail(format!("ffh save: the game ended at turn {} (before {to_turn})", g.game_turn()));
    }
    std::fs::write(file, g.save()).unwrap_or_else(|e| fail(format!("ffh save {file}: {e}")));
    println!("saved turn {} to {file} (checksum {:08x})", g.game_turn(), g.calculate_sync_checksum() as u32);
}

/// What `--watch` prints.
pub(crate) enum Watch {
    City(i32, i32),
    Player(PlayerId),
    Area(i32, i32, i32),
    Unit(UnitId),
    Plot(i32, i32),
}

fn parse_watch(spec: &str) -> Watch {
    let (kind, rest) = spec.split_once(':').unwrap_or_else(|| fail(format!("--watch {spec}: KIND:ARGS")));
    let n: Vec<i32> = rest.split(',').map(|v| v.trim().parse().unwrap_or_else(|_| fail(format!("--watch {spec}: numbers")))).collect();
    match (kind, n.as_slice()) {
        ("city", [x, y]) => Watch::City(*x, *y),
        ("player", [p]) => Watch::Player(PlayerId(*p as u8)),
        ("area", [x, y, r]) => Watch::Area(*x, *y, *r),
        ("unit", [u]) => Watch::Unit(UnitId(*u as u32)),
        ("plot", [x, y]) => Watch::Plot(*x, *y),
        _ => fail(format!("--watch {spec}: city:X,Y | player:P | area:X,Y,R | unit:ID | plot:X,Y")),
    }
}

fn civ(g: &Game, p: PlayerId) -> String {
    g.player_get_civilization_type(p).map_or_else(|| format!("p{}", p.0), |c| format!("p{} {}", p.0, g.d.civilizations[c].base.type_.trim_start_matches("CIVILIZATION_")))
}

fn hp(g: &Game, u: UnitId) -> i32 {
    let max = g.d.defines.max_hit_points.max(1);
    100 - g.units[u].damage * 100 / max
}

fn unit_name(g: &Game, u: UnitId) -> &str {
    g.d.units[g.units[u].unit_type].base.type_.trim_start_matches("UNIT_")
}

pub(crate) fn show(g: &Game, w: &Watch) -> String {
    match *w {
        Watch::City(x, y) => {
            let Some(c) = g.map.plot_xy(x, y).and_then(|q| g.map.plots[q].plot_city) else { return format!("city {x},{y}: none") };
            let city = &g.cities[c];
            let plot = g.city_plot(c);
            let def: Vec<UnitId> = g.map.plots[plot].units.iter().copied().filter(|&u| g.units[u].owner == city.owner && g.d.units[g.units[u].unit_type].attack_rating() > 0).collect();
            let health = if def.is_empty() { 0 } else { def.iter().map(|&u| hp(g, u)).sum::<i32>() / def.len() as i32 };
            format!("city {x},{y}: {} size {} defenders {} (health {}%) defense damage {}", civ(g, city.owner), city.population, def.len(), health, city.defense_damage)
        }
        Watch::Player(p) => {
            if p.idx() >= g.players.len() {
                return format!("player {}: none", p.0);
            }
            let pl = &g.players[p];
            if !pl.alive {
                return format!("{}: dead", civ(g, p));
            }
            let army = pl.units.iter().filter(|&&u| g.d.units[g.units[u].unit_type].attack_rating() > 0).count();
            let team = pl.team;
            let wars: Vec<String> = g.team_ids().into_iter().filter(|&t| t != team && g.team_is_alive(t) && !g.team_is_barbarian(t) && g.at_war(team, t)).map(|t| format!("t{}", t.0)).collect();
            format!(
                "{}: cities {} units {} army {} power {} research {} gold {} wars [{}]",
                civ(g, p),
                pl.cities.len(),
                pl.units.len(),
                army,
                pl.power,
                g.player_calculate_research_rate(p, None),
                pl.gold,
                wars.join(" ")
            )
        }
        Watch::Area(x, y, r) => {
            let mut by: std::collections::BTreeMap<PlayerId, Vec<UnitId>> = std::collections::BTreeMap::new();
            for dx in -r..=r {
                for dy in -r..=r {
                    let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
                    for &u in &g.map.plots[q].units {
                        by.entry(g.units[u].owner).or_default().push(u);
                    }
                }
            }
            let parts: Vec<String> = by
                .iter()
                .map(|(&p, us)| {
                    let health = us.iter().map(|&u| hp(g, u)).sum::<i32>() / us.len().max(1) as i32;
                    let mut kinds: std::collections::BTreeMap<&str, i32> = std::collections::BTreeMap::new();
                    for &u in us {
                        *kinds.entry(unit_name(g, u)).or_insert(0) += 1;
                    }
                    let kinds: Vec<String> = kinds.iter().map(|(k, n)| if *n > 1 { format!("{k} x{n}") } else { k.to_string() }).collect();
                    format!("{} {}u {}% [{}]", civ(g, p), us.len(), health, kinds.join(", "))
                })
                .collect();
            format!("area {x},{y},{r}: {}", if parts.is_empty() { "empty".to_string() } else { parts.join("; ") })
        }
        Watch::Plot(x, y) => {
            let vals: Vec<String> = facts(g, w, &[]).into_iter().map(|(k, v)| format!("{k} {}", v.json())).collect();
            format!("plot {x},{y}: {}", vals.join(" "))
        }
        Watch::Unit(u) => {
            if !g.units.contains(u) {
                return format!("unit {}: gone", u.0);
            }
            let unit = &g.units[u];
            format!("unit {} {} of {}: at {},{} health {}% xp {} level {}", u.0, unit_name(g, u), civ(g, unit.owner), unit.x, unit.y, hp(g, u), unit.experience, unit.level)
        }
    }
}

/// A watched value in `--summary`.
pub(crate) enum Val {
    Num(i64),
    Str(String),
    Bool(bool),
}

impl Val {
    pub(crate) fn json(&self) -> String {
        match self {
            Val::Num(n) => n.to_string(),
            Val::Bool(b) => b.to_string(),
            Val::Str(s) => json_str(s),
        }
    }
}

pub(crate) fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub(crate) fn civ_name(g: &Game, p: PlayerId) -> String {
    g.player_get_civilization_type(p).map_or_else(String::new, |c| g.d.civilizations[c].base.type_.trim_start_matches("CIVILIZATION_").to_string())
}

/// The players with units in an `area:` watch now (none for other watches).
fn area_owners(g: &Game, w: &Watch) -> Vec<PlayerId> {
    let Watch::Area(x, y, r) = *w else { return Vec::new() };
    let mut ps: Vec<PlayerId> = Vec::new();
    for dx in -r..=r {
        for dy in -r..=r {
            let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
            for &u in &g.map.plots[q].units {
                let o = g.units[u].owner;
                if !ps.contains(&o) {
                    ps.push(o);
                }
            }
        }
    }
    ps.sort();
    ps
}

/// The values of a watch for `--summary` (the facts `show` prints, as values). `area_players`:
/// the players an `area:` watch reports even with no unit there (those present at the fork).
pub(crate) fn facts(g: &Game, w: &Watch, area_players: &[PlayerId]) -> Vec<(String, Val)> {
    use Val::*;
    let mut v: Vec<(String, Val)> = Vec::new();
    match *w {
        Watch::City(x, y) => {
            let c = g.map.plot_xy(x, y).and_then(|q| g.map.plots[q].plot_city);
            v.push(("exists".into(), Bool(c.is_some())));
            if let Some(c) = c {
                let city = &g.cities[c];
                let plot = g.city_plot(c);
                let def: Vec<UnitId> = g.map.plots[plot].units.iter().copied().filter(|&u| g.units[u].owner == city.owner && g.d.units[g.units[u].unit_type].attack_rating() > 0).collect();
                v.push(("owner".into(), Str(format!("p{}", city.owner.0))));
                v.push(("owner_civ".into(), Str(civ_name(g, city.owner))));
                v.push(("size".into(), Num(city.population as i64)));
                v.push(("defenders".into(), Num(def.len() as i64)));
                v.push(("defender_health".into(), Num(def.iter().map(|&u| hp(g, u) as i64).sum())));
            } else {
                v.push(("owner".into(), Str("none".into())));
                v.push(("owner_civ".into(), Str("none".into())));
                v.push(("size".into(), Num(0)));
                v.push(("defenders".into(), Num(0)));
                v.push(("defender_health".into(), Num(0)));
            }
        }
        Watch::Player(p) => {
            if p.idx() >= g.players.len() {
                return v;
            }
            let pl = &g.players[p];
            let alive = pl.alive;
            let army = pl.units.iter().filter(|&&u| g.d.units[g.units[u].unit_type].attack_rating() > 0).count();
            let team = pl.team;
            let wars = if alive { g.team_ids().filter(|&t| t != team && g.team_is_alive(t) && !g.team_is_barbarian(t) && g.at_war(team, t)).count() } else { 0 };
            v.push(("alive".into(), Bool(alive)));
            v.push(("cities".into(), Num(pl.cities.len() as i64)));
            v.push(("units".into(), Num(pl.units.len() as i64)));
            v.push(("army".into(), Num(army as i64)));
            v.push(("power".into(), Num(if alive { pl.power as i64 } else { 0 })));
            v.push(("research".into(), Num(if alive { g.player_calculate_research_rate(p, None) as i64 } else { 0 })));
            v.push(("gold".into(), Num(if alive { pl.gold as i64 } else { 0 })));
            v.push(("wars".into(), Num(wars as i64)));
            // The economy: citizens, the cities' yields, improvements worked, gold.
            let (mut food, mut surplus, mut prod, mut commerce, mut impr) = (0i64, 0i64, 0i64, 0i64, 0i64);
            for &c in &pl.cities {
                food += g.city_yield_rate(c, YieldType::YIELD_FOOD) as i64;
                surplus += g.city_food_difference(c, true) as i64;
                prod += g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) as i64;
                commerce += g.city_yield_rate(c, YieldType::YIELD_COMMERCE) as i64;
                for i in 0..ffh_core::defs::NUM_CITY_PLOTS {
                    if let Some(q) = g.city_index_plot(c, i) {
                        let plot = &g.map.plots[q];
                        if plot.working_city == Some(c) && plot.improvement_type.is_some() && plot.owner == Some(p) && g.plot_is_being_worked(q) {
                            impr += 1;
                        }
                    }
                }
            }
            v.push(("pop".into(), Num(if alive { pl.total_population as i64 } else { 0 })));
            v.push(("food".into(), Num(food)));
            v.push(("food_surplus".into(), Num(surplus)));
            v.push(("prod".into(), Num(prod)));
            v.push(("commerce".into(), Num(commerce)));
            v.push(("impr_worked".into(), Num(impr)));
            v.push(("gold_rate".into(), Num(if alive { g.player_calculate_gold_rate(p) as i64 } else { 0 })));
            // Research: techs known, beakers spent on them and banked, the slider; costs; culture.
            let known: Vec<TechType> = g.d.techs.keys().filter(|&t| g.teams[team].has_tech[t]).collect();
            let spent: i64 = known.iter().map(|&t| g.team_get_research_cost(team, t) as i64).sum::<i64>() + g.d.techs.keys().filter(|&t| !g.teams[team].has_tech[t]).map(|t| g.teams[team].research_progress[t] as i64).sum::<i64>();
            v.push(("techs".into(), Num(known.len() as i64)));
            v.push(("beakers".into(), Num(spent)));
            v.push(("research_pct".into(), Num(pl.commerce_percent[CommerceType::COMMERCE_RESEARCH.idx()] as i64)));
            v.push(("costs".into(), Num(if alive { g.player_calculate_inflated_costs(p) as i64 } else { 0 })));
            v.push(("culture".into(), Num(if alive { g.player_get_commerce_rate(p, CommerceType::COMMERCE_CULTURE) as i64 } else { 0 })));
            v.push(("score".into(), Num(if alive { g.world_scores()[p.idx()] as i64 } else { 0 })));
        }
        Watch::Area(x, y, r) => {
            let mut by: std::collections::BTreeMap<PlayerId, (i64, i64)> = area_players.iter().map(|&p| (p, (0, 0))).collect();
            for dx in -r..=r {
                for dy in -r..=r {
                    let Some(q) = g.plot_xy(x, y, dx, dy) else { continue };
                    for &u in &g.map.plots[q].units {
                        let e = by.entry(g.units[u].owner).or_default();
                        e.0 += 1;
                        e.1 += hp(g, u) as i64;
                    }
                }
            }
            for (p, (n, h)) in by {
                v.push((format!("p{} units", p.0), Num(n)));
                v.push((format!("p{} health", p.0), Num(h)));
            }
        }
        Watch::Plot(x, y) => {
            // The plot (its improvement, yields, worked) and the city whose work area holds it.
            let Some(q) = g.map.plot_xy(x, y) else { return v };
            let plot = &g.map.plots[q];
            v.push(("improvement".into(), Str(plot.improvement_type.map_or_else(|| "none".to_string(), |i| g.d.improvements[i].base.type_.trim_start_matches("IMPROVEMENT_").to_string()))));
            for (i, k) in ["food", "prod", "commerce"].iter().enumerate() {
                v.push((format!("plot_{k}"), Num(plot.yields[i] as i64)));
            }
            v.push(("worked".into(), Bool(g.plot_is_being_worked(q))));
            let c = plot.working_city.filter(|&c| g.cities.contains(c));
            v.push(("city_size".into(), Num(c.map_or(0, |c| g.cities[c].population as i64))));
            v.push(("city_food".into(), Num(c.map_or(0, |c| g.city_yield_rate(c, YieldType::YIELD_FOOD) as i64))));
            v.push(("city_food_surplus".into(), Num(c.map_or(0, |c| g.city_food_difference(c, true) as i64))));
            v.push(("city_prod".into(), Num(c.map_or(0, |c| g.city_yield_rate(c, YieldType::YIELD_PRODUCTION) as i64))));
            v.push(("city_commerce".into(), Num(c.map_or(0, |c| g.city_yield_rate(c, YieldType::YIELD_COMMERCE) as i64))));
            v.push(("city_owner".into(), Str(c.map_or_else(|| "none".to_string(), |c| format!("p{}", g.cities[c].owner.0)))));
        }
        Watch::Unit(u) => {
            let alive = g.units.contains(u);
            v.push(("alive".into(), Bool(alive)));
            if alive {
                let unit = &g.units[u];
                v.push(("plot".into(), Str(format!("{},{}", unit.x, unit.y))));
                v.push(("health".into(), Num(hp(g, u) as i64)));
                v.push(("experience".into(), Num(unit.experience as i64)));
            } else {
                v.push(("plot".into(), Str("gone".into())));
                v.push(("health".into(), Num(0)));
            }
        }
    }
    v
}

/// A player's city events since the fork (`--summary`), as `ffh stats` counts them.
#[derive(Copy, Clone, Default)]
struct CityEvents {
    /// Cities lost to the barbarians: captured, or razed with a barbarian unit on the ruins.
    lost_barb: i64,
    /// Cities captured from the barbarians.
    taken_barb: i64,
    /// Cities lost to a civilization: captured, or razed with its unit on the ruins.
    lost_civ: i64,
    /// Cities captured from a civilization.
    taken_civ: i64,
}

/// Count the city events between two looks at the owners, as `ffh stats` does
/// (`stats::city_changes`; a hand-over to a vassal is no event).
fn count_city_events(g: &Game, before: &std::collections::BTreeMap<PlotIdx, PlayerId>, now: &std::collections::BTreeMap<PlotIdx, PlayerId>, events: &mut std::collections::BTreeMap<PlayerId, CityEvents>) {
    use crate::stats::CityChange;
    let barb = g.barbarian_player();
    for change in crate::stats::city_changes(g, before, now) {
        // The new owner (a razer takes nothing), and who it was taken by.
        let (old, by, new) = match change {
            CityChange::Razed { old, razer: Some(r) } => (old, r, None),
            CityChange::Captured { old, new } => (old, new, Some(new)),
            CityChange::Razed { razer: None, .. } | CityChange::HandedOver => continue,
        };
        let lost = events.entry(old).or_default();
        if by == barb {
            lost.lost_barb += 1;
        } else {
            lost.lost_civ += 1;
        }
        if let Some(new) = new {
            let taken = events.entry(new).or_default();
            if old == barb {
                taken.taken_barb += 1;
            } else {
                taken.taken_civ += 1;
            }
        }
    }
}

/// `--reseed K`: the game RNG's new state, a hash (splitmix64's finalizer) of its state and K.
/// Deterministic; different K give different states.
fn reseeded(seed: u32, k: u64) -> u32 {
    let mut z = ((seed as u64) << 32 | 0x5eed).wrapping_add(k.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 32) as u32
}

/// The save `file`, for the command `cmd`.
pub(crate) fn read_save(cmd: &str, file: &str) -> Vec<u8> {
    std::fs::read(file).unwrap_or_else(|e| fail(format!("{cmd} {file}: {e}")))
}

/// The game of the save `bytes`, ready to play on: its map script, and the AI (fresh, as after
/// any load) for every player.
pub(crate) fn resumed(d: &'static GameData, bytes: &[u8]) -> Result<Game, LoadError> {
    let mut g = Game::load(d, bytes)?;
    // The load restored the script of the save's map type (`--map`); a Fractal game (the
    // default script on load) plays on with Fractal's hooks, as `ffh save` made it.
    if g.map_script.name() == "default" {
        g.map_script = Arc::new(FractalMapScript::default());
    }
    let ai = ffh_ai::ai_controller();
    for p in g.player_ids() {
        g.controllers[p] = ai.clone();
    }
    g.autorun = true;
    Ok(g)
}

/// [`resumed`] for a command: a save it cannot load ends it, `FFH_LOG` and
/// `FFH_TELEMETRY_FILE` are honoured, and the game RNG is reseeded (`--reseed`).
pub(crate) fn resume_save(cmd: &str, file: &str, bytes: &[u8], reseed: Option<u64>) -> Game {
    let mut g = resumed(ffh_data::global(), bytes).unwrap_or_else(|e| fail(format!("{cmd} {file}: cannot load: {e} (a save loads only with builds of its save::FORMAT_VERSION)")));
    if std::env::var("FFH_LOG").is_ok() {
        g.log.enabled = true;
    }
    // FFH_TELEMETRY_FILE=<path>: every event from the fork on, one JSON object per line (a save
    // holds no telemetry; docs/TELEMETRY.md).
    if let Ok(f) = std::env::var("FFH_TELEMETRY_FILE") {
        let file = std::fs::File::create(&f).unwrap_or_else(|e| fail(format!("FFH_TELEMETRY_FILE {f}: {e}")));
        g.telemetry = ffh_core::telemetry::Telemetry::new(Some(Box::new(std::io::BufWriter::new(file))));
    }
    if let Some(k) = reseed {
        let s = reseeded(g.soren_rand.seed(), k);
        g.soren_rand.reseed(s);
    }
    g
}

/// `ffh resume FILE --turns N [--watch SPEC]... [--reseed K] [--summary]`.
pub fn cmd_resume(args: &[String]) {
    let file = args.first().unwrap_or_else(|| fail("usage: ffh resume FILE --turns N [--watch SPEC]... [--reseed K] [--summary]"));
    let mut turns = 10;
    let mut specs: Vec<String> = Vec::new();
    let mut watches = Vec::new();
    let mut reseed: Option<u64> = None;
    let mut summary = false;
    let mut per_turn = false;
    let mut save_at: Vec<i32> = Vec::new();
    let mut save_to: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--summary" {
            summary = true;
            i += 1;
            continue;
        }
        if args[i] == "--per-turn" {
            per_turn = true;
            i += 1;
            continue;
        }
        let val = args.get(i + 1).cloned().unwrap_or_else(|| fail(format!("{}: a value", args[i])));
        match args[i].as_str() {
            "--turns" => turns = val.parse().unwrap_or_else(|_| fail("--turns N")),
            "--watch" => {
                watches.push(parse_watch(&val));
                specs.push(val);
            }
            "--reseed" => reseed = Some(val.parse().unwrap_or_else(|_| fail("--reseed K: a non-negative integer"))),
            "--save-at" => save_at = val.split(',').map(|t| t.trim().parse().unwrap_or_else(|_| fail("--save-at T1,T2,..: turns"))).collect(),
            "--save-to" => save_to = Some(val),
            o => fail(format!("ffh resume: unknown option {o}")),
        }
        i += 2;
    }
    let bytes = read_save("ffh resume", file);
    let mut g = resume_save("ffh resume", file, &bytes, reseed);
    let fork_turn = g.game_turn();
    let area_players: Vec<Vec<PlayerId>> = watches.iter().map(|w| area_owners(&g, w)).collect();
    let at_fork: Vec<Vec<(String, Val)>> = watches.iter().zip(&area_players).map(|(w, ap)| facts(&g, w, ap)).collect();
    let print = |g: &Game| {
        if summary {
            if per_turn {
                let vals: Vec<String> = specs
                    .iter()
                    .zip(&watches)
                    .zip(&area_players)
                    .flat_map(|((spec, w), ap)| facts(g, w, ap).into_iter().map(move |(k, v)| format!("{}: {}", json_str(&format!("{spec} {k}")), v.json())))
                    .collect();
                println!("{{\"turn\": {}, \"values\": {{{}}}}}", g.game_turn(), vals.join(", "));
            }
            return;
        }
        for w in &watches {
            println!("t{} {}", g.game_turn(), show(g, w));
        }
    };
    if !save_at.is_empty() && save_to.is_none() {
        fail("--save-at needs --save-to PREFIX");
    }
    // `--save-at`: the game at each listed turn boundary, written to PREFIX<turn>.ffhsave as
    // `ffh save --to-turn` would write it (many fork points from one played game).
    let save_here = |g: &Game| {
        if let Some(prefix) = &save_to {
            if save_at.contains(&g.game_turn()) {
                let f = format!("{prefix}{}.ffhsave", g.game_turn());
                std::fs::write(&f, g.save()).unwrap_or_else(|e| fail(format!("ffh resume --save-to {f}: {e}")));
            }
        }
    };
    print(&g);
    save_here(&g);
    let cfg = run::RunConfig { turns: 1, ..run::RunConfig::default() };
    // The city events since the fork, per player (`--summary`'s `lost_barb` .. `taken_civ`).
    let mut owners = crate::stats::city_owners(&g);
    let mut events: std::collections::BTreeMap<PlayerId, CityEvents> = std::collections::BTreeMap::new();
    for _ in 0..turns {
        if g.game_state != GameStateType::GAMESTATE_ON {
            break;
        }
        run::play(&mut g, &cfg, |_, _| {});
        print(&g);
        save_here(&g);
        if summary {
            let now = crate::stats::city_owners(&g);
            count_city_events(&g, &owners, &now, &mut events);
            owners = now;
        }
    }
    g.telemetry.flush();
    ffh_ai::decision_log::flush();
    if !summary {
        println!("t{} checksum {:08x}", g.game_turn(), g.calculate_sync_checksum() as u32);
        return;
    }
    let mut vals: Vec<String> = Vec::new();
    for (((spec, w), ap), fork) in specs.iter().zip(&watches).zip(&area_players).zip(&at_fork) {
        let now = facts(&g, w, ap);
        for (k, v) in &now {
            vals.push(format!("{}: {}", json_str(&format!("{spec} {k}")), v.json()));
        }
        if let Watch::Player(p) = *w {
            for (k, v) in &now {
                if let (Val::Num(a), Some((_, Val::Num(b)))) = (v, fork.iter().find(|(fk, _)| fk == k)) {
                    vals.push(format!("{}: {}", json_str(&format!("{spec} d_{k}")), a - b));
                }
            }
            if p.idx() < g.players.len() {
                let e = events.get(&p).copied().unwrap_or_default();
                for (k, n) in [("lost_barb", e.lost_barb), ("taken_barb", e.taken_barb), ("lost_civ", e.lost_civ), ("taken_civ", e.taken_civ)] {
                    vals.push(format!("{}: {n}", json_str(&format!("{spec} {k}"))));
                }
            }
        }
    }
    println!(
        "{{\"turn\": {}, \"fork_turn\": {fork_turn}, \"reseed\": {}, \"checksum\": \"{:08x}\", \"game_on\": {}, \"values\": {{{}}}}}",
        g.game_turn(),
        reseed.map_or_else(|| "null".to_string(), |k| k.to_string()),
        g.calculate_sync_checksum() as u32,
        g.game_state == GameStateType::GAMESTATE_ON,
        vals.join(", ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reseed_is_a_function_of_state_and_k() {
        assert_eq!(reseeded(12345, 3), reseeded(12345, 3));
        let mut seen: Vec<u32> = (0..64).map(|k| reseeded(12345, k)).collect();
        seen.push(reseeded(12346, 0));
        seen.push(12345);
        let n = seen.len();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), n);
    }

    #[test]
    fn json_strings_escape() {
        assert_eq!(json_str("a\"b\\c\n"), "\"a\\\"b\\\\c\\u000a\"");
    }
}
