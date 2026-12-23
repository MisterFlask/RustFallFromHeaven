//! Plays one game (the minimal construction of `ffh-cli`'s `run::new_game`/`autoplay`, with
//! custom settings) and catches a panic.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ffh_core::controller::ControllerRef;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::mapscript::FractalMapScript;
use ffh_data::*;

use ffh_harness::history::Audit;
use ffh_harness::panic::{self as harness_panic, set_turn};

use crate::settings::Settings;

pub struct Outcome {
    pub turn: i32,
    pub turns_played: i32,
    /// `ON`, `OVER <victory> <winner civs>`, ...
    pub end: String,
    pub panic: Option<(String, String, Vec<String>)>,
    pub secs: f64,
    pub checksum: i32,
}

impl Outcome {
    pub fn to_lines(&self) -> String {
        let mut s = format!("TURN\t{}\nEND\t{} (played {} turns, {:.1} s, checksum {:08x})\n", self.turn, self.end, self.turns_played, self.secs, self.checksum as u32);
        if let Some((msg, loc, bt)) = &self.panic {
            s += &format!("PANIC\t{} at {}\n", msg.replace('\n', " / "), loc);
            for f in bt {
                s += &format!("BT\t{f}\n");
            }
        }
        s
    }
}

/// Name of a team for reports: its members' civilizations.
fn team_name(g: &Game, t: TeamId) -> String {
    let mut names = Vec::new();
    for p in g.player_ids() {
        if g.players[p].team == t {
            let civ = g.player_get_civilization_type(p).map_or("?".to_string(), |c| g.d.civilizations[c].base.type_.clone());
            names.push(format!("{}:{}", p.0, civ.trim_start_matches("CIVILIZATION_")));
        }
    }
    names.join("+")
}

fn end_state(g: &Game) -> String {
    let alive = g.player_ids().filter(|&p| g.players[p].alive && p != g.barbarian_player()).count();
    let eliminated = g.player_ids().filter(|&p| g.players[p].ever_alive && !g.players[p].alive).count();
    let state = match g.game_state {
        GameStateType::GAMESTATE_ON => "ON".to_string(),
        GameStateType::GAMESTATE_OVER => "OVER".to_string(),
        _ => "EXTENDED".to_string(),
    };
    let mut s = state;
    if g.game_state != GameStateType::GAMESTATE_ON {
        let v = g.victory.map_or("NO_VICTORY".to_string(), |v| g.d.victories[v].base.type_.clone());
        let w = g.winner.map_or("NO_TEAM".to_string(), |t| team_name(g, t));
        s += &format!(" {} winner={}", v.trim_start_matches("VICTORY_"), w);
    }
    s + &format!(" alive={alive} eliminated={eliminated} cities={} units={}", g.cities.len(), g.units.len())
}

/// Builds the game for `s`, as `ffh-cli`'s `run::new_game` does (AI on every slot, Fractal
/// map script, autorun) but from `SetupOptions`. `events`: where its telemetry events go (an
/// audit reads the casts, projects and trained units from them).
pub fn new_game(s: &Settings, events: Option<Box<dyn Write + Send>>) -> Result<Game, String> {
    let d = ffh_data::global();
    let o = s.setup_options(d)?;
    let mut g = Game::new_with_options(d, &o);
    g.map_script = Arc::new(FractalMapScript::default());
    let ai: ControllerRef = ffh_ai::ai_controller();
    for p in g.player_ids() {
        g.controllers[p] = ai.clone();
    }
    g.autorun = true;
    // FFH_TELEMETRY=1: record the telemetry aggregates (docs/TELEMETRY.md); `run` prints them
    // at the end, one `TELEMETRY` line. Telemetry only observes: the game plays the same.
    if events.is_some() || std::env::var_os("FFH_TELEMETRY").is_some() {
        g.telemetry = ffh_core::telemetry::Telemetry::new(events);
    }
    // FFH_STRESS_LOG=1: print the game log (messages, events) as it grows.
    g.log.enabled = std::env::var_os("FFH_STRESS_LOG").is_some();
    g.game_init();
    flush_log(&mut g);
    Ok(g)
}

/// Prints and clears the game log entries (only filled with FFH_STRESS_LOG set).
fn flush_log(g: &mut Game) {
    for e in g.log.entries.drain(..) {
        println!("LOG\t{}\t{}\t{}", e.turn, e.player.map_or("-".to_string(), |p| p.to_string()), e.text);
    }
}

/// `--grant-victory VICTORY_X@T`: (victory, turn).
fn parse_grant(g: &Game, s: &Settings) -> Option<(VictoryType, i32)> {
    let spec = s.grant_victory.as_ref()?;
    let (v, t) = spec.split_once('@').expect("--grant-victory VICTORY_X@TURN");
    Some((g.d.t::<VictoryType>(v), t.parse().expect("--grant-victory turn")))
}

/// Gives the capital of the first alive civ every building whose class counts towards `v`.
fn grant_victory_buildings(g: &mut Game, v: VictoryType) {
    let d = g.d;
    let barbarian = g.barbarian_player();
    let Some(p) = g.player_ids().find(|&p| p != barbarian && g.players[p].alive && g.player_get_capital_city(p).is_some()) else {
        return;
    };
    let capital = g.player_get_capital_city(p).unwrap();
    for class in d.building_classes.keys() {
        if d.building_classes[class].victory_threshold[v] > 0 {
            if let Some(b) = d.building_classes[class].default_building_index {
                g.city_set_num_real_building(capital, b, 1);
            }
        }
    }
    println!("GRANT\t{}\t{}", g.game_turn(), team_name(g, g.players[p].team));
}

/// The audit FFH_AUDIT asks for (docs/AUDIT.md, "Invariants over many games"): unset, none, and
/// the game is checked as it always was; `panic`: the history's invariants every turn too, a
/// panic at the first broken one; `collect`: every violation of the game listed, none a panic.
fn audit_of(s: &Settings) -> Result<Option<Audit>, String> {
    let game = s.to_args().join(" ");
    match std::env::var("FFH_AUDIT").ok().as_deref() {
        None | Some("") => Ok(None),
        Some("collect") => Ok(Some(Audit::new(&game, false))),
        Some("panic") => Ok(Some(Audit::new(&game, true))),
        Some(other) => Err(format!("FFH_AUDIT is collect or panic, not {other}")),
    }
}

/// The file a collecting audit writes: `<game's arguments>.jsonl` in FFH_AUDIT_DIR, if that is
/// set. (`batch` keeps only the result lines of its games' output, so a batch needs the files.)
fn audit_file(s: &Settings) -> Option<PathBuf> {
    let dir = std::env::var_os("FFH_AUDIT_DIR").filter(|d| !d.is_empty())?;
    let mut name = String::new();
    for ch in s.to_args().join("_").chars() {
        if ch.is_ascii_alphanumeric() {
            name.push(ch);
        } else if !name.ends_with('_') {
            name.push('_');
        }
    }
    // (File names have a limit of 255 bytes; the process id keeps two cut names apart.)
    name.truncate(180);
    Some(PathBuf::from(dir).join(format!("{}-{}.jsonl", name.trim_matches('_'), std::process::id())))
}

/// Writes the audit's file as it stands: its violations and its coverage, one JSON object a line.
fn save_audit(a: &Audit, file: &Option<PathBuf>) {
    let Some(file) = file else { return };
    let mut out = a.violation_lines().join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out += &a.coverage_line();
    out.push('\n');
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(file, out) {
        println!("NOTE\tthe audit's file {} was not written: {e}", file.display());
    }
}

/// How often a game's audit file is written while it plays, in turns: a game stopped by its
/// timeout leaves what it had found.
const AUDIT_SAVE_TURNS: i32 = 25;

/// Plays `s.turns` turns (or until the game ends), as `ffh-cli`'s `run::autoplay`.
fn play(s: &Settings, g: &mut Game, mut audit: Option<&mut Audit>, audit_file: &Option<PathBuf>) {
    let end_turn = g.game_turn() + s.turns;
    let mut turn = g.game_turn();
    set_turn(turn);
    let mut updates_this_turn = 0u64;
    // After a victory under autorun the game goes on (`GAMESTATE_EXTENDED`, as in C++): play
    // up to `EXTENDED_TURNS` more turns of it.
    const EXTENDED_TURNS: i32 = 50;
    let mut stop_turn = end_turn;
    let mut ended = false;
    let mut grant = parse_grant(g, s);
    let check_every: i32 = std::env::var("FFH_STRESS_CHECK").ok().and_then(|v| v.parse().ok()).unwrap_or(5);
    while g.game_state != GameStateType::GAMESTATE_OVER && g.game_turn() < stop_turn {
        if g.game_state != GameStateType::GAMESTATE_ON && !ended {
            ended = true;
            check_end(g);
            println!("VICTORY\t{}\t{}", g.game_turn(), end_state(g));
            stop_turn = end_turn.min(g.game_turn() + EXTENDED_TURNS);
            continue;
        }
        if let Some((v, t)) = grant {
            if g.game_turn() >= t {
                grant_victory_buildings(g, v);
                grant = None;
            }
        }
        g.update();
        updates_this_turn += 1;
        if g.game_turn() != turn {
            turn = g.game_turn();
            set_turn(turn);
            println!("PROGRESS\t{turn}");
            flush_log(g);
            let due = check_every > 0 && turn % check_every == 0;
            if let Some(a) = audit.as_deref_mut() {
                a.look(g, due);
                if !a.strict() && turn % AUDIT_SAVE_TURNS == 0 {
                    save_audit(a, audit_file);
                }
            }
            // (A collecting audit has listed the cross-checks' disagreements itself.)
            if due && audit.as_deref().is_none_or(|a| a.strict()) {
                ffh_harness::check::check(g);
            }
            updates_this_turn = 0;
        } else if updates_this_turn > 100_000 {
            panic!("turn {turn} did not finish after {updates_this_turn} updates (a player never ends its turn)");
        }
    }
    // The state the game ended in, whatever the turn.
    if let Some(a) = audit {
        a.look(g, check_every > 0);
    }
    // A game that ended straight in GAMESTATE_OVER (never extended).
    if !ended {
        check_end(g);
    }
}

/// Consistency of a finished game: a game that is over has a victory, and its first winner is
/// `winner`. The ending's victories and the turn limit's may have no winner at all
/// (docs/ARMAGEDDON_ENDING.md: no lifeboat holder, no demonic civilization alive); the others
/// always have one. With the turn limit's victory off, the game ends at the limit with neither.
fn check_end(g: &Game) {
    if g.game_state == GameStateType::GAMESTATE_ON {
        return;
    }
    let Some(v) = g.victory else {
        assert!(g.max_turns() > 0 && g.elapsed_game_turns >= g.max_turns(), "game over without a victory: {}", end_state(g));
        assert!(g.winner.is_none() && g.winners.is_empty(), "a winner without a victory: {}", end_state(g));
        return;
    };
    assert_eq!(g.winner, g.winners.first().copied(), "winner and winners disagree: {}", end_state(g));
    let info = &g.d.victories[v];
    if g.winners.is_empty() {
        assert!(info.mortal || info.demonic || info.end_score, "a victory without a winner: {}", end_state(g));
        println!("NOTE\tthe game ended with no winner: {}", end_state(g));
    }
}

pub fn run_caught(s: &Settings) -> Outcome {
    let t = Instant::now();
    let mut start_turn = 0;
    // Outside the caught game, so that a game that panics still lists what was found before.
    let mut audit: Option<Audit> = None;
    let file = audit_file(s);
    let r = harness_panic::catch("ffh_stress::play::run_caught", || -> Result<(String, i32), String> {
        audit = audit_of(s)?;
        let mut g = new_game(s, audit.as_ref().map(|a| a.sink()))?;
        if let Some(a) = audit.as_mut() {
            a.begin(&g);
        }
        start_turn = g.game_turn();
        set_turn(start_turn);
        play(s, &mut g, audit.as_mut(), &file);
        if let Some(j) = g.telemetry_json().filter(|_| std::env::var_os("FFH_TELEMETRY").is_some()) {
            println!("TELEMETRY\t{}", j.replace('\n', " "));
            // Player slots at the end (a card's new civilization is a player of its own).
            println!("SLOTS\t{}", g.player_ids().count());
        }
        Ok((end_state(&g), g.calculate_sync_checksum()))
    });
    let turn = harness_panic::turn();
    // FFH_AUDIT=collect: one VIOLATION line of JSON each and an AUDIT line with what was judged
    // and what was passed over.
    if let Some(a) = audit.as_mut().filter(|a| !a.strict()) {
        if let Err(c) = &r {
            a.add_panic(turn, &c.message, &c.location);
        }
        for line in a.violation_lines() {
            println!("VIOLATION\t{line}");
        }
        println!("AUDIT\t{}", a.coverage_line());
        save_audit(a, &file);
    }
    let (end, checksum, panic) = match r {
        Ok(Ok((end, cs))) => (end, cs, None),
        Ok(Err(e)) => ("SETTINGS-ERROR".to_string(), 0, Some((e, "settings".to_string(), Vec::new()))),
        Err(c) => ("PANIC".to_string(), 0, Some((c.message, c.location, c.frames))),
    };
    Outcome { turn, turns_played: (turn - start_turn).max(0), end, panic, secs: t.elapsed().as_secs_f64(), checksum }
}
