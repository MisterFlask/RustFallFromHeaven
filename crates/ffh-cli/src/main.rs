//! `ffh`: headless runner for the FFH2 Rust port.
//!
//! Commands:
//!   ffh data                         load data, print a summary and any warnings
//!   ffh lookup <TYPE_NAME>           print the class/index of a type name
//!   ffh autoplay [opts]              play an AI-only game, print per-turn stats and a summary
//!   ffh bench [opts]                 like autoplay, print only timings
//!   ffh stats [opts] [--at T1,T2,..] [--every N]
//!                                    play a game, print one JSON line of AI metrics
//!                                    (per-civ snapshots after T1, T2, .. turns, or every N
//!                                    turns, plus the final state; events)
//!   ffh far-shores [opts]            the map's far shores and what moved there (docs/NAVAL.md 9.1)
//!   ffh map-probe [opts]             the map's structure measures, one JSON line (docs/MAPGEN.md)
//!   ffh battles FILE [--runs N]      staged engagements, one JSON line of totals per matchup
//!                                    (battles.rs)
//!   ffh effects [--table T] [--entity E]  what each entity changes, and which of its keys do
//!                                    nothing (effects.rs; docs/AUDIT.md, check 3)
//!   ffh usage [opts] [--out FILE]    play a game, print what each player could have and did take
//!                                    (usage.rs; docs/AUDIT.md, checks 6, 9 and 12)
//!   ffh force SAVE --player P --choice KIND:TYPE --turns N [--reseed K] [--pair] [--summary]
//!                                    resume a save with one option forced for one player
//!                                    (force.rs; docs/AUDIT.md, check 11); --list KIND: the AI's
//!                                    values and its pick
//!   ffh save FILE --to-turn T [opts]  play to the start of turn T and save the game (branch.rs)
//!   ffh resume FILE --turns N [--watch city:X,Y|player:P|area:X,Y,R|unit:ID].. [--reseed K] [--summary]
//!                                    resume a save with the AI and print the watched facts each
//!                                    turn: one branch of `tools/ai-branch.sh` (branch.rs);
//!                                    --reseed K: a reproducible other continuation (the game RNG
//!                                    rehashed with K); --summary: one JSON line of final values
//!                                    (a player's also: its city events since the fork)
//!
//! Options: --seed N  --civs N  --size WORLDSIZE_X  --turns N  --report N (per-player report
//! every N turns)  --option GAMEOPTION_X (repeatable; or --options A,B as ffh-stress)  --until-supremacy (stop at a victory, the
//! last civ standing, or one team holding 1.5x the runner-up's score -- share of the world --
//! for 30 turns, counted from turn 200; `--turns` stays the cap)  --civ CIVILIZATION_X
//! (repeatable: force the first civ slots to these civilizations, leader picked by the seed)
//! --detail (`stats`: per-player counts of unit, building and project types)
//! --speed GAMESPEED_X --handicap HANDICAP_X (the game handicap: the AIs' bonuses)
//! --climate CLIMATE_X --sea-level SEALEVEL_X (or --sea) --max-turns N --no-victory VICTORY_X (repeatable)
//! --leader LEADER_X (the first slot's leader; alone, it forces its civilization): the rest of
//! a custom game, so that a game `ffh-play` builds for an observer plays here too
//! --map NAME (the map type: Fractal, the default, Erebus, ErebusTerra, Marches; `save`/`resume` keep it)
//! --crusade-call T1,T2,.. (a council crusade against the leading civ at these turns, every
//! other civ called; docs/CRUSADE.md)  --free-rider P (player P always pledges the minimum)

mod battles;
mod mapprobe;
mod branch;
mod effects;
mod force;
mod run;
mod stats;
mod threat_cost;
mod usage;

use std::time::Instant;

fn usage() -> ! {
    eprintln!("usage: ffh <data|lookup TYPE|autoplay|bench|stats|effects|usage|force|far-shores|map-probe|save FILE --to-turn T|resume FILE --turns N --watch SPEC> [--seed N] [--civs N] [--size WORLDSIZE_X] [--turns N] [--report N] [--option GAMEOPTION_X] [--until-supremacy] [--civ CIVILIZATION_X] [--detail] [--crusade-call T1,T2,..] [--free-rider P] [--at T1,T2,..] [--every N]");
    eprintln!("       [--speed GAMESPEED_X] [--handicap HANDICAP_X] [--climate CLIMATE_X] [--sea-level SEALEVEL_X] [--max-turns N] [--no-victory VICTORY_X] [--leader LEADER_X] [--map NAME]");
    std::process::exit(2)
}

fn parse_run_config(args: &[String]) -> run::RunConfig {
    parse_run_config_at(args).0
}

/// Run options plus the `--at` list of `ffh stats` (`--every N` adds N, 2N, .. up to `--turns`).
fn parse_run_config_at(args: &[String]) -> (run::RunConfig, Vec<i32>) {
    let mut cfg = run::RunConfig::default();
    let mut at = Vec::new();
    let mut every = 0i32;
    let mut i = 0;
    while i < args.len() {
        let val = |i: usize| args.get(i + 1).cloned().unwrap_or_else(|| usage());
        match args[i].as_str() {
            "--seed" => cfg.seed = val(i).parse().unwrap_or_else(|_| usage()),
            "--civs" => cfg.civs = val(i).parse().unwrap_or_else(|_| usage()),
            "--size" => cfg.world = val(i),
            "--turns" => cfg.turns = val(i).parse().unwrap_or_else(|_| usage()),
            "--option" => cfg.options.push(val(i)),
            // ffh-stress's spelling: a comma-separated list.
            "--options" => cfg.options.extend(val(i).split(',').filter(|o| !o.is_empty()).map(String::from)),
            "--civ" => cfg.force_civs.push(val(i)),
            "--speed" => cfg.speed = Some(val(i)),
            "--handicap" => cfg.handicap = Some(val(i)),
            "--climate" => cfg.climate = Some(val(i)),
            "--sea-level" | "--sea" => cfg.sea_level = Some(val(i)),
            "--max-turns" => cfg.max_turns = val(i).parse().unwrap_or_else(|_| usage()),
            "--no-victory" => cfg.disabled_victories.push(val(i)),
            "--leader" => cfg.leader = Some(val(i)),
            "--map" => {
                let name = val(i);
                if ffh_core::mapscript::map_script_named(&name).is_none() {
                    eprintln!("ffh: unknown map type {name} (--map: {})", ffh_core::mapscript::MAP_SCRIPT_NAMES.join(", "));
                    usage();
                }
                cfg.map = Some(name);
            }
            "--detail" => {
                cfg.detail = true;
                i += 1;
                continue;
            }
            "--until-supremacy" => {
                cfg.until_supremacy = true;
                i += 1;
                continue;
            }
            "--report" => cfg.report_every = val(i).parse().unwrap_or_else(|_| usage()),
            "--at" => at = val(i).split(',').map(|t| t.parse().unwrap_or_else(|_| usage())).collect(),
            "--crusade-call" => cfg.crusade_calls = val(i).split(',').map(|t| t.parse().unwrap_or_else(|_| usage())).collect(),
            "--free-rider" => cfg.free_rider = Some(val(i).parse().unwrap_or_else(|_| usage())),
            "--every" => every = val(i).parse().unwrap_or_else(|_| usage()),
            _ => usage(),
        }
        i += 2;
    }
    if every > 0 {
        at.extend((1..=cfg.turns / every).map(|k| k * every));
        at.sort_unstable();
        at.dedup();
    }
    (cfg, at)
}

fn cmd_autoplay(args: &[String], verbose: bool) {
    let mut cfg = parse_run_config(args);
    cfg.verbose = verbose;
    let t = Instant::now();
    let (mut g, timed) = run::new_game(&cfg);
    let setup_time = t.elapsed();
    let ai_at_setup = timed.total();
    // FFH_THREAT_COST=1: time the incoming-attack estimate before each civilization's turn, with
    // telemetry off (an instrument: threat_cost.rs, docs/CALIBRATION.md "P3"); =oracle: Layer 1's
    // estimate of every city instead.
    let threat_cost = std::env::var("FFH_THREAT_COST").ok().map(|v| std::sync::Arc::new(threat_cost::ThreatCost::new(&v)));
    if let Some(tc) = &threat_cost {
        let tc = tc.clone();
        *timed.before_turn.lock().unwrap() = Some(std::sync::Arc::new(move |g: &ffh_core::game::Game, p| tc.measure(g, p)));
    }
    let t = Instant::now();
    // FFH_ROUTE_PATHS=A,B: the route searches a game turn, turns A to B (an instrument).
    let window: Option<(i32, i32)> = std::env::var("FFH_ROUTE_PATHS").ok().and_then(|v| {
        let (a, b) = v.split_once(',')?;
        Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
    });
    let mut paths: (u64, u64, i32) = (0, 0, 0);
    let mut last = (ffh_core::trade::route_path_calls(), ffh_core::trade::route_search_calls());
    let played = run::play(&mut g, &cfg, |_, stat| {
        let now = (ffh_core::trade::route_path_calls(), ffh_core::trade::route_search_calls());
        if window.is_some_and(|(a, b)| stat.turn >= a && stat.turn <= b) {
            paths.0 += now.0 - last.0;
            paths.1 += now.1 - last.1;
            paths.2 += 1;
        }
        last = now;
    });
    if let Some((a, b)) = window {
        let n = paths.2.max(1) as f64;
        println!("route searches, turns {a}-{b} ({} turns): route_path {} ({:.1} a turn), all {} ({:.1} a turn)", paths.2, paths.0, paths.0 as f64 / n, paths.1, paths.1 as f64 / n);
    }
    ffh_ai::decision_log::flush();
    let stats = played.stats;
    let play_time = t.elapsed();
    let ai_time = timed.total() - ai_at_setup;
    let n = stats.len().max(1) as f64;
    println!(
        "seed {} civs {} {}: setup {:.1} ms, {} turns in {:.2} s ({:.2} ms/turn, slowest {:.2} ms; CPU {:.2} ms/turn, slowest {:.2} ms, turns over 1 s {}, over 5 s {}; {:.0}% inside the AI controller, incl. the moves it orders)",
        cfg.seed,
        cfg.civs,
        cfg.world,
        setup_time.as_secs_f64() * 1000.0,
        stats.len(),
        play_time.as_secs_f64(),
        play_time.as_secs_f64() * 1000.0 / n,
        stats.iter().map(|s| s.elapsed.as_secs_f64() * 1000.0).fold(0.0, f64::max),
        stats.iter().map(|s| s.cpu.as_secs_f64() * 1000.0).sum::<f64>() / n,
        stats.iter().map(|s| s.cpu.as_secs_f64() * 1000.0).fold(0.0, f64::max),
        stats.iter().filter(|s| s.cpu.as_millis() > 1000).count(),
        stats.iter().filter(|s| s.cpu.as_millis() > 5000).count(),
        100.0 * ai_time.as_secs_f64() / play_time.as_secs_f64().max(1e-9)
    );
    if let Some(tc) = &threat_cost {
        for line in tc.report(play_time.saturating_sub(tc.total())) {
            println!("{line}");
        }
    }
    if let Some(last) = stats.last() {
        println!("final checksum {:08x} at turn {}", last.checksum as u32, last.turn);
    }
    println!("outcome: {}", run::describe_outcome(&g, &played.outcome));
    for r in &g.crusade_reports {
        println!("{}", run::crusade_report_json(r));
    }
    if verbose {
        print!("{}", run::summary(&g));
    }
}

fn cmd_data() {
    let t = Instant::now();
    let d = ffh_data::global();
    println!(
        "loaded data in {:?}: {} units, {} promotions, {} spells, {} buildings, {} techs, {} civs, {} leaders; {} warnings",
        t.elapsed(),
        d.units.len(),
        d.promotions.len(),
        d.spells.len(),
        d.buildings.len(),
        d.techs.len(),
        d.civilizations.len(),
        d.leader_heads.len(),
        d.warnings.len()
    );
    for w in d.warnings.iter().take(50) {
        println!("  warn: {w}");
    }
}

fn cmd_lookup(name: &str) {
    let d = ffh_data::global();
    match d.reg.entry(name) {
        Some(e) => println!("{name}: {}[{}]", e.class, e.index),
        None => println!("{name}: unknown"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        None | Some("data") => cmd_data(),
        Some("lookup") => cmd_lookup(args.get(1).map(|s| s.as_str()).unwrap_or_else(|| usage())),
        Some("autoplay") => cmd_autoplay(&args[1..], true),
        Some("bench") => cmd_autoplay(&args[1..], false),
        Some("inspect") => {
            // ffh inspect <player> [run options]: play, then print that player's cities.
            let player: u8 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or_else(|| usage());
            let cfg = parse_run_config(&args[2..]);
            let (mut g, _) = run::new_game(&cfg);
            run::autoplay(&mut g, &cfg);
            print!("{}", run::report(&g));
            print!("{}", run::inspect(&g, ffh_core::ids::PlayerId(player)));
        }
        Some("battles") => battles::cmd_battles(&args[1..]),
        // The audit's instruments (docs/AUDIT.md).
        Some("effects") => effects::cmd_effects(&args[1..]),
        Some("usage") => usage::cmd_usage(&args[1..], parse_run_config),
        Some("force") => force::cmd_force(&args[1..]),
        Some("save") => branch::cmd_save(&args[1..], parse_run_config),
        Some("resume") => branch::cmd_resume(&args[1..]),
        Some("stats") => {
            let (cfg, at) = parse_run_config_at(&args[1..]);
            stats::cmd_stats(&cfg, &at);
        }
        Some("map-probe") => {
            // ffh map-probe [run options]: make the map, print its structure measures as one JSON
            // line (docs/MAPGEN.md, "Measures").
            let cfg = parse_run_config(&args[1..]);
            let (g, _) = run::new_game(&cfg);
            println!("{}", mapprobe::map_probe_json(&g));
        }
        Some("far-shores") => {
            // ffh far-shores [run options]: make the map, print what the far-shore pass did
            // (docs/NAVAL.md, 9.1) as one JSON line.
            let cfg = parse_run_config(&args[1..]);
            let (g, _) = run::new_game(&cfg);
            println!("{}", run::far_shores_json(&g));
        }
        Some(_) => usage(),
    }
}
