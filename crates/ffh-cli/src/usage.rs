//! `ffh usage [run options] [--sample N] [--out FILE]`: what each player could have, what it had
//! and what lay idle, over one AI game, as one JSON object (docs/AUDIT.md, checks 6, 9 and 12;
//! tools/audit/usage.py runs the batch and reads it).
//!
//! The game is the one `ffh stats` plays with the same options: every reading is between turns,
//! through `&Game` and the rules' own gates (`city_train_refusal`, `city_construct_refusal`, ..),
//! none of which draws from the game's RNG. `checksum` is the last turn's, to compare.
//!
//! - Every `--sample` turns (5): for each player and entity, whether it is legal now, whether the
//!   player has it, and the gate that refuses it.
//! - Every turn: the units, for the stretches of idle turns and what the unit was; the events.
//! - From the telemetry's events (docs/TELEMETRY.md): the casts that did nothing it can see, and
//!   what the settlers were told. Its aggregates are included, not counted again.
//! - At the end, on a copy of the game: each building taken away and put back, for what it
//!   changes in its city, its owner, its team and its area.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ffh_core::army::Station;
use ffh_core::city::refusal::*;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::player::civics_religion::{CivicRefusal, ConvertRefusal};
use ffh_core::player::economy::EverResearchRefusal;
use ffh_core::telemetry::{push_json_str, Obj, Telemetry};
use ffh_core::unit::BuildRefusal;
use ffh_data::*;

use crate::run;

/// A stretch of this many turns without doing anything is reported.
const IDLE_TURNS: i32 = 20;
/// The fighters of a city that stand as its garrison, past its city guards: not idle.
const GARRISON: usize = 2;

pub fn cmd_usage(args: &[String], parse: impl Fn(&[String]) -> run::RunConfig) {
    let mut out: Option<String> = None;
    let mut every = 5i32;
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                out = Some(args.get(i + 1).cloned().unwrap_or_else(|| bad("--out FILE")));
                i += 2;
            }
            "--sample" => {
                every = args.get(i + 1).and_then(|v| v.parse::<i32>().ok()).filter(|&n| n > 0).unwrap_or_else(|| bad("--sample N (turns between samples)"));
                i += 2;
            }
            _ => {
                rest.push(args[i].clone());
                i += 1;
            }
        }
    }
    let cfg = parse(&rest);
    let started = Instant::now();
    let (mut g, _timed) = run::new_game(&cfg);
    let heard = Arc::new(Mutex::new(Heard::default()));
    g.telemetry = Telemetry::new(Some(Box::new(Ear(heard.clone()))));
    let mut log = Log::new(heard, every);
    let played = run::play(&mut g, &cfg, |g: &Game, stat: &run::TurnStat| log.turn(g, stat.turn));
    ffh_ai::decision_log::flush();
    let checksum = played.stats.last().map_or(0, |s| s.checksum) as u32;
    let outcome = run::describe_outcome(&g, &played.outcome);
    let playing = started.elapsed().saturating_sub(log.spent);
    let head = Obj::new()
        .i("version", 1)
        .raw("args", &list(rest.iter().map(|a| text(a))))
        .i("seed", cfg.seed as i64)
        .s("size", &cfg.world)
        .i("turns", g.game_turn() as i64)
        .i("sample", every as i64)
        .s("checksum", &format!("{checksum:08x}"))
        .s("outcome", &outcome)
        .i("counter", g.get_global_counter() as i64)
        .i("play_ms", playing.as_millis() as i64);
    let json = log.json(&g, head);
    match out {
        Some(path) => std::fs::write(&path, json + "\n").unwrap_or_else(|e| {
            eprintln!("ffh usage: {path}: {e}");
            std::process::exit(1);
        }),
        None => println!("{json}"),
    }
}

fn bad<T>(what: &str) -> T {
    eprintln!("ffh usage: {what}");
    std::process::exit(2)
}

// ---------------------------------------------------------------------------------------------
// JSON.

fn text(s: &str) -> String {
    let mut out = String::new();
    push_json_str(&mut out, s);
    out
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn map<K: AsRef<str>>(items: impl IntoIterator<Item = (K, String)>) -> String {
    let v: Vec<String> = items.into_iter().map(|(k, v)| format!("{}:{}", text(k.as_ref()), v)).collect();
    format!("{{{}}}", v.join(","))
}

/// The index after the string that opens at `i` (JSON's and `Debug`'s escapes are both `\`).
fn past_string(b: &[u8], i: usize) -> usize {
    let mut j = i + 1;
    while j < b.len() && b[j] != b'"' {
        j += if b[j] == b'\\' { 2 } else { 1 };
    }
    (j + 1).min(b.len())
}

/// `s` cut at the commas outside every bracket and string.
fn split_top(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let (mut from, mut i, mut depth) = (0, 0, 0i32);
    while i < b.len() {
        match b[i] {
            b'"' => {
                i = past_string(b, i);
                continue;
            }
            b'{' | b'[' | b'(' => depth += 1,
            b'}' | b']' | b')' => depth -= 1,
            b',' if depth == 0 => {
                out.push(&s[from..i]);
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if from < s.len() {
        out.push(&s[from..]);
    }
    out
}

/// The members of a JSON object the engine wrote: (key, value as it stands).
fn members(obj: &str) -> Vec<(&str, &str)> {
    let inner = obj.trim().strip_prefix('{').and_then(|s| s.strip_suffix('}')).unwrap_or("");
    split_top(inner)
        .into_iter()
        .filter_map(|m| {
            let end = past_string(m.as_bytes(), 0);
            Some((m.get(1..end - 1)?, m.get(end + 1..)?))
        })
        .collect()
}

/// The fields of a struct from its `Debug` text (`Name { a: 1, b: [..] }`): (name, value).
fn debug_fields(debug: &str) -> Vec<(&str, &str)> {
    let Some((_, body)) = debug.split_once(" { ") else { return Vec::new() };
    let body = body.strip_suffix(" }").unwrap_or(body);
    split_top(body).into_iter().filter_map(|f| f.trim_start().split_once(": ")).collect()
}

// ---------------------------------------------------------------------------------------------
// The telemetry's events.

#[derive(Default)]
struct Heard {
    buf: Vec<u8>,
    /// This turn's casters: owner, unit type, plot.
    casters: BTreeSet<(u8, String, i32, i32)>,
    /// Per player, the cast whose result line may still come: spell, reason.
    open: BTreeMap<u8, (String, String)>,
    /// Player, spell, reason -> casts, casts without a result line.
    casts: BTreeMap<(u8, String, String), [i64; 2]>,
    /// The telemetry also reports the casts that changed something else (`cast_state`): a cast
    /// without either line then changed nothing that the telemetry compares.
    state: bool,
    /// What this turn's settlers were told (`choice:why`), per player.
    settlers: BTreeMap<u8, BTreeSet<String>>,
}

/// The telemetry's event writer: keeps the casts and the settlers' decisions, drops the rest.
struct Ear(Arc<Mutex<Heard>>);

impl Write for Ear {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut h = self.0.lock().unwrap();
        h.buf.extend_from_slice(bytes);
        while let Some(end) = h.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = h.buf.drain(..=end).collect();
            h.line(&String::from_utf8_lossy(&line));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The value of `"key":` in an event line (a string without its quotes; the names and reasons
/// read here hold no escapes).
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let at = line.find(&format!("\"{key}\":"))? + key.len() + 3;
    let rest = &line[at..];
    match rest.strip_prefix('"') {
        Some(s) => s.split('"').next(),
        None => rest.split([',', '}']).next(),
    }
}

impl Heard {
    fn line(&mut self, line: &str) {
        let Some(kind) = value(line, "e") else { return };
        if !matches!(kind, "cast" | "cast_result" | "cast_state" | "decision") {
            return;
        }
        let Some(p) = value(line, "p").and_then(|v| v.parse::<u8>().ok()) else { return };
        let get = |key: &str| value(line, key).unwrap_or("").to_string();
        match kind {
            "cast" => {
                let reason = get("reason");
                // (A cast within a cast: its result is the outer one's.)
                if reason == "nested" {
                    return;
                }
                self.close_cast(p);
                let at = |key: &str| value(line, key).and_then(|v| v.parse::<i32>().ok()).unwrap_or(-1);
                // (A world spell the player places has no caster.)
                if value(line, "unit").is_some() {
                    self.casters.insert((p, get("unit"), at("x"), at("y")));
                }
                self.casts.entry((p, get("spell"), reason.clone())).or_default()[0] += 1;
                self.open.insert(p, (get("spell"), reason));
            }
            "cast_result" | "cast_state" => {
                self.state |= kind == "cast_state";
                if self.open.get(&p).is_some_and(|(s, _)| *s == get("spell")) {
                    self.open.remove(&p);
                }
            }
            _ => {
                if value(line, "kind") == Some("settler") {
                    self.settlers.entry(p).or_default().insert(format!("{}:{}", get("choice"), get("why")));
                }
            }
        }
    }

    /// The player's last cast had no result line: it changed nothing the telemetry sees.
    fn close_cast(&mut self, p: u8) {
        if let Some((spell, reason)) = self.open.remove(&p) {
            self.casts.entry((p, spell, reason)).or_default()[1] += 1;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The record.

/// One entity for one player.
#[derive(Default)]
struct Row {
    /// Samples it was legal at: some city could make it, the player could adopt or research it.
    legal: i32,
    first_legal: Option<i32>,
    /// Samples the player had it at: a unit alive, a building standing, a civic adopted.
    had: i32,
    first_had: Option<i32>,
    /// Units: the units of the type that joined the player, however they came.
    got: i64,
    /// At the last sample: `""` legal, `"have"`, else the gate that refused it.
    now: String,
    /// The gates that refused it: samples.
    why: BTreeMap<String, i32>,
    /// Techs: [samples researched]. Civics legal and not adopted: [samples, its value to the AI,
    /// the adopted civic's, samples it was worth more]. Buildings legal and not built: [samples,
    /// value to the AI in the first city that could build it, the highest]. (Values summed.)
    extra: Vec<i64>,
}

impl Row {
    fn add(&mut self, extra: &[i64]) {
        self.extra.resize(extra.len().max(self.extra.len()), 0);
        for (have, more) in self.extra.iter_mut().zip(extra) {
            *have += more;
        }
    }

    fn json(&self) -> String {
        let mut o = Obj::new();
        if self.legal > 0 {
            o = o.raw("legal", &format!("[{},{}]", self.legal, self.first_legal.unwrap_or(0)));
        }
        if self.had > 0 {
            o = o.raw("had", &format!("[{},{}]", self.had, self.first_had.unwrap_or(0)));
        }
        if self.got > 0 {
            o = o.i("got", self.got);
        }
        if !self.now.is_empty() {
            o = o.s("now", &self.now);
        }
        // (A single reason that still holds is `now`'s, for every sample not legal and not had.)
        if self.why.len() > 1 || self.why.keys().any(|w| *w != self.now) {
            o = o.raw("why", &map(self.why.iter().map(|(w, n)| (w, n.to_string()))));
        }
        if !self.extra.is_empty() {
            o = o.raw("x", &list(self.extra.iter().map(|v| v.to_string())));
        }
        o.end()
    }
}

/// One player.
struct Seat {
    civ: &'static str,
    leader: &'static str,
    team: TeamId,
    /// The first and last turns it was seen alive at.
    first: i32,
    last: i32,
    samples: i32,
    /// (table, type) -> its row.
    rows: BTreeMap<(&'static str, &'static str), Row>,
    triggers: BTreeMap<&'static str, i32>,
    events: BTreeMap<&'static str, i32>,
}

impl Seat {
    /// Records a sample: `refusal` is the gate that refuses it, `None` when it is legal.
    fn note(&mut self, table: &'static str, name: &'static str, turn: i32, had: bool, refusal: Option<String>) -> &mut Row {
        let row = self.rows.entry((table, name)).or_default();
        if had {
            row.had += 1;
            row.first_had.get_or_insert(turn);
        }
        match refusal {
            None => {
                row.legal += 1;
                row.first_legal.get_or_insert(turn);
                row.now.clear();
            }
            Some(_) if had => row.now = "have".to_string(),
            Some(why) => {
                *row.why.entry(why.clone()).or_insert(0) += 1;
                row.now = why;
            }
        }
        row
    }
}

/// A unit under watch.
struct Watch {
    owner: PlayerId,
    kind: UnitType,
    /// The game turn it was made, the turns it was first and last seen, and whether it came with
    /// its player (a starting unit).
    born: i32,
    first: i32,
    last: i32,
    starting: bool,
    x: i32,
    y: i32,
    damage: i32,
    /// The current stretch: idle turns, those at war, the turns of each reason.
    idle: i32,
    war: i32,
    why: BTreeMap<String, i32>,
    total: i32,
    longest: i32,
    /// A settler's whole life: turns by what it was told (`moving`: it did something).
    life: BTreeMap<String, i32>,
}

/// The idle stretches of one player's units of a type, for one reason.
#[derive(Default)]
struct Idle {
    stretches: i64,
    turns: i64,
    war: i64,
    longest: i32,
    example: String,
}

struct Log {
    heard: Arc<Mutex<Heard>>,
    every: i32,
    seats: BTreeMap<PlayerId, Seat>,
    units: BTreeMap<UnitId, Watch>,
    idle: BTreeMap<(PlayerId, &'static str, String), Idle>,
    /// Idle stretches shorter than `IDLE_TURNS`, and unit-turns not judged, by why.
    short: i64,
    excused: BTreeMap<&'static str, i64>,
    settlers: Vec<String>,
    last_turn: i32,
    sampled: i32,
    /// The time this record took.
    spent: Duration,
}

/// The players followed: every civilization alive, without the barbarians and the crusade Hosts.
fn followed(g: &Game) -> Vec<PlayerId> {
    g.civ_player_ids()
        .filter(|&p| g.players[p].alive && !g.player_is_crusade_host(p) && !g.player_is_host_slot(p) && g.player_get_civilization_type(p).is_some())
        .collect()
}

impl Log {
    fn new(heard: Arc<Mutex<Heard>>, every: i32) -> Log {
        Log {
            heard,
            every,
            seats: BTreeMap::new(),
            units: BTreeMap::new(),
            idle: BTreeMap::new(),
            short: 0,
            excused: BTreeMap::new(),
            settlers: Vec::new(),
            last_turn: 0,
            sampled: -1,
            spent: Duration::ZERO,
        }
    }

    /// After game turn `turn`.
    fn turn(&mut self, g: &Game, turn: i32) {
        let t = Instant::now();
        let d = g.d;
        self.last_turn = turn;
        for p in followed(g) {
            let seat = self.seats.entry(p).or_insert_with(|| Seat {
                civ: g.player_get_civilization_type(p).map_or("?", |c| d.type_name(c)),
                leader: g.player_get_leader_type(p).map_or("?", |l| d.type_name(l)),
                team: g.players[p].team,
                first: turn,
                last: turn,
                samples: 0,
                rows: BTreeMap::new(),
                triggers: BTreeMap::new(),
                events: BTreeMap::new(),
            });
            seat.last = turn;
            for &t in &g.players[p].triggers_fired {
                seat.triggers.entry(d.type_name(t)).or_insert(turn);
            }
            for &e in g.players[p].events_occured.keys() {
                seat.events.entry(d.type_name(e)).or_insert(turn);
            }
        }
        self.watch_units(g, turn);
        if turn % self.every == 0 {
            self.sample(g, turn);
        }
        self.spent += t.elapsed();
    }

    // ---- what is legal, what is had ----

    fn sample(&mut self, g: &Game, turn: i32) {
        self.sampled = turn;
        for p in followed(g) {
            let Some(seat) = self.seats.get_mut(&p) else { continue };
            seat.samples += 1;
            sample_units(g, p, turn, seat);
            sample_buildings(g, p, turn, seat);
            sample_choices(g, p, turn, seat);
            sample_land(g, p, turn, seat);
            sample_promotions(g, p, turn, seat);
        }
    }

    // ---- idle units ----

    fn watch_units(&mut self, g: &Game, turn: i32) {
        let d = g.d;
        let (casters, told) = {
            let mut h = self.heard.lock().unwrap();
            (std::mem::take(&mut h.casters), std::mem::take(&mut h.settlers))
        };
        // The armies around enemy cities: a siege is standing still (docs/SIEGES.md).
        let besieging: BTreeSet<UnitId> = g.cities.iter().filter(|&(c, _)| g.city_is_besieged(c)).flat_map(|(c, _)| g.city_besiegers(c)).collect();
        for p in followed(g) {
            let arrived = self.seats.get(&p).map_or(turn, |s| s.first);
            let at_war = g.team_get_at_war_count(g.players[p].team, true) > 0;
            let garrison = garrisons(g, p);
            for &u in &g.players[p].units {
                if !g.units.contains(u) || g.unit_is_dead(u) {
                    continue;
                }
                let unit = &g.units[u];
                let name = d.type_name(unit.unit_type);
                let w = self.units.entry(u).or_insert_with(|| Watch {
                    owner: p,
                    kind: unit.unit_type,
                    born: unit.game_turn_created,
                    first: turn,
                    last: turn,
                    starting: turn == arrived,
                    x: -1,
                    y: -1,
                    damage: 0,
                    idle: 0,
                    war: 0,
                    why: BTreeMap::new(),
                    total: 0,
                    longest: 0,
                    life: BTreeMap::new(),
                });
                // New to the player as this type: made, given, captured, upgraded or converted.
                if w.first == turn || w.kind != unit.unit_type || w.owner != p {
                    if let Some(seat) = self.seats.get_mut(&p) {
                        seat.rows.entry(("units", name)).or_default().got += 1;
                    }
                }
                let acted = w.first == turn
                    || w.owner != p
                    || w.kind != unit.unit_type
                    || (w.x, w.y) != (unit.x, unit.y)
                    || unit.damage < w.damage
                    || unit.fought_turn >= turn
                    || unit.has_casted
                    || casters.contains(&(p.0, name.to_string(), unit.x, unit.y))
                    || at_work(g, u);
                let excuse = if acted { None } else { excuse(g, u, &garrison, &besieging) };
                if let Some(e) = excuse {
                    *self.excused.entry(e).or_insert(0) += 1;
                }
                let idle = !acted && excuse.is_none();
                let settler = d.units[unit.unit_type].found;
                let why = if idle { why_idle(g, p, u, told.get(&p.0)) } else { String::new() };
                if settler {
                    let turn_was = if idle { why.clone() } else { excuse.unwrap_or("moving").to_string() };
                    *w.life.entry(turn_was).or_insert(0) += 1;
                }
                if idle {
                    w.idle += 1;
                    w.war += i32::from(at_war);
                    w.total += 1;
                    w.longest = w.longest.max(w.idle);
                    *w.why.entry(why).or_insert(0) += 1;
                } else {
                    end_stretch(g, u, w, &mut self.idle, &mut self.short);
                }
                w.owner = p;
                w.kind = unit.unit_type;
                w.x = unit.x;
                w.y = unit.y;
                w.damage = unit.damage;
                w.last = turn;
            }
        }
        // The units gone (dead, joined to a city, handed to a player not followed).
        let gone: Vec<UnitId> = self.units.iter().filter(|(_, w)| w.last != turn).map(|(&u, _)| u).collect();
        for u in gone {
            self.drop_unit(g, u, false);
        }
    }

    fn drop_unit(&mut self, g: &Game, u: UnitId, alive: bool) {
        let Some(mut w) = self.units.remove(&u) else { return };
        end_stretch(g, u, &mut w, &mut self.idle, &mut self.short);
        if !w.life.is_empty() {
            self.settlers.push(
                Obj::new()
                    .i("p", w.owner.0 as i64)
                    .s("unit", g.d.type_name(w.kind))
                    .i("id", u.0 as i64)
                    .i("born", w.born as i64)
                    .i("first", w.first as i64)
                    .i("last", w.last as i64)
                    .b("starting", w.starting)
                    .b("alive", alive)
                    .i("idle", w.total as i64)
                    .i("longest", w.longest as i64)
                    .raw("life", &map(w.life.iter().map(|(k, n)| (k, n.to_string()))))
                    .end(),
            );
        }
    }

    // ---- the output ----

    fn json(mut self, g: &Game, head: Obj) -> String {
        let t = Instant::now();
        let d = g.d;
        if self.sampled != self.last_turn && !self.seats.is_empty() {
            let turn = self.last_turn;
            self.sample(g, turn);
        }
        let living: Vec<UnitId> = self.units.keys().copied().collect();
        for u in living {
            self.drop_unit(g, u, true);
        }
        let (casts, cast_state) = {
            let mut h = self.heard.lock().unwrap();
            for p in h.open.keys().copied().collect::<Vec<u8>>() {
                h.close_cast(p);
            }
            (std::mem::take(&mut h.casts), h.state)
        };
        // (It changes a copy of the game in ways no game does: a rule that panics there costs this
        // table, not the game's record.)
        let waste = catch_unwind(AssertUnwindSafe(|| building_waste(g))).unwrap_or_else(|_| Obj::new().s("error", "panicked (see stderr)").end());

        let players = map(self.seats.iter().map(|(&p, seat)| {
            let pl = &g.players[p];
            let mut tables: BTreeMap<&'static str, Vec<(&'static str, String)>> = BTreeMap::new();
            for (&(table, name), row) in &seat.rows {
                // (What no city can ever train, build or make, and the player never had: no row.)
                if row.legal == 0 && row.had == 0 && row.got == 0 && row.why.len() == 1 && row.now == "not_made" {
                    continue;
                }
                tables.entry(table).or_default().push((name, row.json()));
            }
            let mut o = Obj::new()
                .s("civ", seat.civ)
                .s("leader", seat.leader)
                .i("team", seat.team.0 as i64)
                .b("alive", pl.alive)
                .i("first", seat.first as i64)
                .i("last", seat.last as i64)
                .i("samples", seat.samples as i64)
                .i("cities", pl.cities.len() as i64)
                .i("units_alive", pl.units.len() as i64);
            for (table, rows) in tables {
                o = o.raw(table, &map(rows));
            }
            o = o.raw("triggers", &map(seat.triggers.iter().map(|(k, t)| (*k, t.to_string()))));
            o = o.raw("events", &map(seat.events.iter().map(|(k, t)| (*k, t.to_string()))));
            (p.0.to_string(), o.end())
        }));
        let idle = list(self.idle.iter().map(|((p, unit, why), i)| {
            Obj::new()
                .i("p", p.0 as i64)
                .s("unit", unit)
                .s("why", why)
                .i("stretches", i.stretches)
                .i("turns", i.turns)
                .i("war", i.war)
                .i("longest", i.longest as i64)
                .s("example", &i.example)
                .end()
        }));
        let casts = list(
            casts
                .iter()
                .map(|((p, spell, reason), n)| format!("[{},{},{},{},{}]", p, text(spell), text(reason), n[0], n[1])),
        );
        // The telemetry's aggregates, without the timelines, the wars and the predictions.
        let telemetry = g.telemetry_json().map_or("{}".to_string(), |json| {
            let all = members(&json);
            let of = all.iter().find(|(k, _)| *k == "players").map_or("{}", |&(_, v)| v);
            map(members(of).into_iter().map(|(p, v)| {
                let kept = members(v).into_iter().filter(|(k, _)| matches!(*k, "counts" | "spells" | "decisions" | "whys"));
                (p, map(kept.map(|(k, v)| (k, v.to_string()))))
            }))
        });
        self.spent += t.elapsed();
        head.i("usage_ms", self.spent.as_millis() as i64)
            .i("idle_turns", IDLE_TURNS as i64)
            .raw("players", &players)
            .raw("idle", &idle)
            .i("idle_short", self.short)
            .raw("excused", &map(self.excused.iter().map(|(k, n)| (*k, n.to_string()))))
            .raw("settlers", &list(self.settlers))
            .raw("casts", &casts)
            .b("cast_state", cast_state)
            .raw("buildings_removed", &waste)
            .raw("telemetry", &telemetry)
            .s("table_sizes", &format!("units {} buildings {} spells {}", d.units.len(), d.buildings.len(), d.spells.len()))
            .end()
    }
}

// ---------------------------------------------------------------------------------------------
// The gates.

/// `kind:TYPE`.
fn named<T: InfoId>(d: &'static GameData, kind: &str, t: T) -> String {
    format!("{kind}:{}", d.type_name(t))
}

/// The name of an enum's value from its `Debug` text, without its payload, in small letters.
fn word(x: impl Debug) -> String {
    let s = format!("{x:?}");
    s.split([' ', '(', '{']).next().unwrap_or("").to_lowercase()
}

/// The reason nearest to a yes among several cities', `None` when one of them says yes.
fn nearest(refusals: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let rank = |r: &str| match r.split(':').next().unwrap_or("") {
        "building" | "building_class" => 4,
        "bonus" | "population" => 3,
        "tech" | "religion" | "state_religion" | "civic" | "counter" => 2,
        "place" | "outpost" | "wonders_full" => 0,
        _ => 1,
    };
    let mut best: Option<String> = None;
    for r in refusals {
        let r = r?;
        if best.as_ref().is_none_or(|b| rank(&r) > rank(b)) {
            best = Some(r);
        }
    }
    Some(best.unwrap_or_else(|| "no_city".to_string()))
}

fn limit(l: Limit) -> String {
    format!("limit:{}", word(l.scope))
}

fn train_reason(d: &'static GameData, r: TrainRefusal) -> Option<String> {
    use PlayerTrainRefusal as P;
    use PlotTrainRefusal as L;
    use TrainRefusal as T;
    Some(match r {
        // Being trained: it was legal.
        T::Player(P::Limit(l)) if l.in_production => return None,
        T::Player(p) => player_train_reason(d, p),
        T::Bonus(b) | T::Plot(L::Bonus(b)) => named(d, "bonus", b),
        T::Plot(L::AnyBonus) => "bonus:any".to_string(),
        T::Plot(L::Building(b)) => named(d, "building", b),
        T::Plot(L::BuildingClass(c)) => named(d, "building_class", c),
        T::Plot(L::Religion(r)) => named(d, "religion", r),
        T::Plot(L::HolyCity(r)) => named(d, "holy_city", r),
        T::Plot(p) => format!("place:{}", word(p)),
        T::Upgrade(u) => named(d, "outclassed", u),
        T::MinLevel(_) => "upgrade_only".to_string(),
        T::PrereqCiv(_) | T::WorldUnitNotOwnCiv | T::NotCivUnit | T::NotUpgradeCivUnit | T::UpgradeCivUnit => "civ".to_string(),
        T::GameOption(o) => named(d, "option", o),
        T::Py(PyTrainRefusal::UnderCivic(c)) => named(d, "not_under_civic", c),
        T::Py(p) => word(p),
        T::Outpost => "outpost".to_string(),
    })
}

fn player_train_reason(d: &'static GameData, r: PlayerTrainRefusal) -> String {
    use PlayerTrainRefusal as P;
    match r {
        P::NoProductionCost => "not_made".to_string(),
        P::Tech(t) => named(d, "tech", t),
        P::StateReligion(r) => named(d, "state_religion", r),
        P::Civic(c) => named(d, "civic", c),
        P::Project(pr) => named(d, "project", pr),
        P::GlobalCounter { need, .. } => format!("counter:{need}"),
        P::Limit(l) => limit(l),
        other => word(other),
    }
}

fn construct_reason(d: &'static GameData, r: ConstructRefusal) -> Option<String> {
    use ConstructRefusal as C;
    use PlayerConstructRefusal as P;
    Some(match r {
        // Being built: it was legal.
        C::InQueue => return None,
        C::Player(P::Limit(l)) if l.in_production => return None,
        C::Player(p) => match p {
            P::NoProductionCost => "not_made".to_string(),
            P::Tech(t) | P::SpecialBuildingTech(t) => named(d, "tech", t),
            P::StateReligion(r) => named(d, "state_religion", r),
            P::Limit(l) => limit(l),
            P::BuildingCount { class, .. } | P::ObsoletePrereq { class, .. } => named(d, "building_count", class),
            P::Cities { need, .. } => format!("cities:{need}"),
            P::UnitLevel { need, .. } => format!("unit_level:{need}"),
            other => word(other),
        },
        C::Built { .. } => "built".to_string(),
        C::StateReligion(Some(r)) => named(d, "state_religion", r),
        C::Religion(r) => named(d, "religion", r),
        C::HolyCity(r) => named(d, "holy_city", r),
        C::Bonus(b) => named(d, "bonus", b),
        C::OrBonus { .. } => "bonus:any".to_string(),
        C::Building(b) => named(d, "building", b),
        C::Exclusive(c) => named(d, "exclusive", c),
        C::Trait(t) => named(d, "trait", t),
        C::PrereqCiv(_) | C::NotCivBuilding => "civ".to_string(),
        C::WorldWonders { .. } | C::TeamWonders { .. } | C::NationalWonders { .. } | C::Buildings { .. } => "wonders_full".to_string(),
        C::Location(l) => format!("place:{}", word(l)),
        C::MaxLatitude { .. } | C::MinLatitude { .. } => "place:latitude".to_string(),
        C::Py(PyConstructRefusal::UnderCivic(c)) => named(d, "not_under_civic", c),
        C::Py(PyConstructRefusal::HeroNotCreated(c)) => named(d, "hero_not_created", c),
        C::Py(PyConstructRefusal::HeroAlive(c)) => named(d, "hero_alive", c),
        C::Py(p) => word(p),
        other => word(other),
    })
}

fn create_reason(d: &'static GameData, r: CreateRefusal) -> Option<String> {
    use CreateRefusal as C;
    use PlayerCreateRefusal as P;
    Some(match r {
        C::Player(P::Limit(l)) if l.in_production => return None,
        C::Player(P::NoProductionCost) => "not_made".to_string(),
        C::Player(P::Tech(t)) => named(d, "tech", t),
        C::Player(P::Limit(l)) => limit(l),
        C::Player(P::AnyoneProject(p)) => named(d, "project_first", p),
        C::Player(P::ProjectsNeeded { project, .. }) => named(d, "project", project),
        C::Player(p) => word(p),
        C::PrereqCiv(_) | C::Py(PyCreateRefusal::Civilization(_)) => "civ".to_string(),
        C::GlobalCounter { need, .. } => format!("counter:{need}"),
        C::Py(PyCreateRefusal::StateReligion(r)) => named(d, "state_religion", r),
        // Being made in another city: it was legal.
        C::Py(PyCreateRefusal::InQueueElsewhere(_)) => return None,
        C::Py(p) => word(p),
        C::Outpost => "outpost".to_string(),
    })
}

// ---------------------------------------------------------------------------------------------
// The samples.

/// The player's cities by the civilization they build as (the player's own first in every case,
/// also without a city).
fn cities_by_civ(g: &Game, p: PlayerId) -> BTreeMap<CivilizationType, Vec<CityId>> {
    let mut out: BTreeMap<CivilizationType, Vec<CityId>> = BTreeMap::new();
    if let Some(civ) = g.player_get_civilization_type(p) {
        out.entry(civ).or_default();
    }
    for &c in &g.players[p].cities {
        out.entry(g.city_civilization_type(c)).or_default().push(c);
    }
    out
}

fn sample_units(g: &Game, p: PlayerId, turn: i32, seat: &mut Seat) {
    let d = g.d;
    let alive: BTreeSet<UnitType> = g.players[p].units.iter().filter(|&&u| g.units.contains(u)).map(|&u| g.units[u].unit_type).collect();
    let mut roster: BTreeMap<UnitType, Vec<CityId>> = BTreeMap::new();
    for (civ, cities) in cities_by_civ(g, p) {
        for class in d.unit_classes.keys() {
            if let Some(u) = d.civ_unit(civ, class) {
                roster.entry(u).or_default().extend(&cities);
            }
        }
    }
    // The units a building trains (`train_units`), whatever the civilization.
    for &c in &g.players[p].cities {
        for &b in &d.train_unit_buildings {
            if g.city_num_active_building(c, b) > 0 {
                for t in &d.buildings[b].train_units {
                    let cities = roster.entry(t.unit).or_default();
                    if !cities.contains(&c) {
                        cities.push(c);
                    }
                }
            }
        }
    }
    for u in &alive {
        roster.entry(*u).or_default();
    }
    for (u, cities) in roster {
        // The player's own check first: it refuses most types, once for all the cities. (A type
        // only a building trains has no cost of its own: its cities are asked.)
        let refusal = match g.player_train_refusal(p, u, false, false, false) {
            Some(r) if r != PlayerTrainRefusal::NoProductionCost => train_reason(d, TrainRefusal::Player(r)),
            Some(_) if cities.is_empty() => Some("not_made".to_string()),
            _ => nearest(cities.iter().map(|&c| g.city_train_refusal(c, u, false, false, false, false).and_then(|r| train_reason(d, r)))),
        };
        seat.note("units", d.type_name(u), turn, alive.contains(&u), refusal);
    }
}

fn sample_buildings(g: &Game, p: PlayerId, turn: i32, seat: &mut Seat) {
    let d = g.d;
    let mut roster: BTreeMap<BuildingType, Vec<CityId>> = BTreeMap::new();
    for (civ, cities) in cities_by_civ(g, p) {
        for class in d.building_classes.keys() {
            if let Some(b) = d.civ_building(civ, class) {
                roster.entry(b).or_default().extend(&cities);
            }
        }
    }
    for b in d.buildings.keys() {
        if g.players[p].cities.iter().any(|&c| g.city_num_building(c, b) > 0) {
            roster.entry(b).or_default();
        }
    }
    for (b, cities) in roster {
        let had = g.players[p].cities.iter().any(|&c| g.city_num_building(c, b) > 0);
        let without: Vec<CityId> = cities.into_iter().filter(|&c| g.city_num_building(c, b) == 0).collect();
        let refusal = nearest(without.iter().map(|&c| g.city_construct_refusal(c, b, false, false, false).and_then(|r| construct_reason(d, r))));
        let legal = refusal.is_none();
        let row = seat.note("buildings", d.type_name(b), turn, had, refusal);
        if legal && !had {
            // What the AI thinks of it in the first city that can build it, at no threat.
            if let Some(c) = without.iter().copied().find(|&c| g.city_construct_refusal(c, b, false, false, false).is_none()) {
                let v = ffh_ai::production::building_value(g, c, b, 0) as i64;
                let highest = row.extra.get(2).copied().unwrap_or(i64::MIN).max(v);
                row.add(&[1, v]);
                row.extra.resize(3, 0);
                row.extra[2] = highest;
            }
        }
    }
}

/// Projects, techs, civics, religions and specialists.
fn sample_choices(g: &Game, p: PlayerId, turn: i32, seat: &mut Seat) {
    let d = g.d;
    let pl = &g.players[p];
    let team = pl.team;
    for pr in d.projects.keys() {
        let had = g.teams[team].project_count[pr] > 0;
        let refusal = nearest(pl.cities.iter().map(|&c| g.city_create_refusal(c, pr, false, false).and_then(|r| create_reason(d, r))));
        seat.note("projects", d.type_name(pr), turn, had, refusal);
    }
    let researched = pl.research_queue.first().copied();
    for t in d.techs.keys() {
        let had = g.teams[team].has_tech[t];
        let refusal = if had {
            Some("have".to_string())
        } else if g.player_can_research(p, t) {
            None
        } else {
            Some(match g.player_ever_research_refusal(p, t) {
                Some(EverResearchRefusal::Civilization(_)) => "civ".to_string(),
                Some(EverResearchRefusal::StateReligion(r)) => named(d, "state_religion", r),
                Some(other) => word(other),
                None => "prereq".to_string(),
            })
        };
        let row = seat.note("techs", d.type_name(t), turn, had, refusal);
        if researched == Some(t) {
            row.add(&[1]);
        }
    }
    // What the AI thinks of the civic it holds, by option (asked once).
    let mut held_worth: BTreeMap<CivicOptionType, i64> = BTreeMap::new();
    for c in d.civics.keys() {
        let had = g.player_is_civic(p, c);
        let refusals = g.player_civic_refusals(p, c);
        // (The tech first: the other requirements may change with it.)
        let first = refusals.iter().copied().find(|r| matches!(r, CivicRefusal::Tech(_))).or_else(|| refusals.first().copied());
        let refusal = first.map(|r| match r {
            CivicRefusal::Tech(t) => named(d, "tech", t),
            CivicRefusal::Religion(r) => named(d, "state_religion", r),
            CivicRefusal::Civilization(_) => "civ".to_string(),
            CivicRefusal::Forced(o) => named(d, "forced", o),
            other => word(other),
        });
        let legal = refusal.is_none();
        let row = seat.note("civics", d.type_name(c), turn, had, refusal);
        if legal && !had && !pl.cities.is_empty() {
            let ours = ffh_ai::empire::civic_value(g, p, c) as i64;
            let held = d.civics[c].civic_option_type.map_or(0, |o| *held_worth.entry(o).or_insert_with(|| pl.civics[o].map_or(0, |h| ffh_ai::empire::civic_value(g, p, h) as i64)));
            row.add(&[1, ours, held, i64::from(ours > held)]);
        }
    }
    let state = g.player_get_state_religion(p);
    for r in d.religions.keys() {
        let refusal = match g.player_convert_refusal(p, Some(r)) {
            // (It may convert, though not this very turn.)
            None | Some(ConvertRefusal::Timer(_) | ConvertRefusal::Anarchy(_) | ConvertRefusal::Already(_)) => None,
            Some(other) => Some(word(other)),
        };
        seat.note("religions", d.type_name(r), turn, state == Some(r), refusal);
    }
    for s in d.specialists.keys() {
        let had = pl.cities.iter().any(|&c| g.cities[c].specialist_count[s] + g.cities[c].free_specialist_count[s] > 0);
        let legal = pl.cities.iter().any(|&c| !g.cities[c].outpost && g.city_is_specialist_valid(c, s, 1));
        seat.note("specialists", d.type_name(s), turn, had, if legal { None } else { Some("no_slot".to_string()) });
    }
}

/// Builds and improvements.
fn sample_land(g: &Game, p: PlayerId, turn: i32, seat: &mut Seat) {
    let d = g.d;
    let owned: Vec<PlotIdx> = g.map.plots.iter().enumerate().filter(|(_, plot)| plot.owner == Some(p)).map(|(i, _)| PlotIdx::from_usize(i)).collect();
    let count = &g.players[p].improvement_count;
    for b in d.builds.keys() {
        let info = &d.builds[b];
        let had = info.improvement.is_some_and(|i| count[i] > 0);
        let refusal = match info.tech_prereq.filter(|&t| !g.teams[g.players[p].team].has_tech[t]) {
            Some(t) => Some(named(d, "tech", t)),
            // The gold is short for a turn, the plot can take it.
            None if owned.iter().any(|&q| matches!(g.player_build_refusal(p, q, b, false), None | Some(BuildRefusal::Gold { .. }))) => None,
            None => Some("no_plot".to_string()),
        };
        seat.note("builds", d.type_name(b), turn, had, refusal);
    }
    for i in d.improvements.keys() {
        if count[i] > 0 {
            seat.note("improvements", d.type_name(i), turn, true, Some("have".to_string()));
        }
    }
}

/// The promotions the player's units have, and those one of them could take: by its career
/// (`unit/training.rs`: what its class may be offered, not this unit's own draw), by a card, or
/// by the ordinary rules for the units without careers. A promotion never legal and never had
/// has no row.
fn sample_promotions(g: &Game, p: PlayerId, turn: i32, seat: &mut Seat) {
    let d = g.d;
    let pl = &g.players[p];
    let mut had: BTreeSet<PromotionType> = BTreeSet::new();
    let mut legal: BTreeSet<PromotionType> = BTreeSet::new();
    let mut careers: BTreeSet<UnitType> = BTreeSet::new();
    for &u in &pl.units {
        if !g.units.contains(u) || g.unit_is_dead(u) {
            continue;
        }
        let unit = &g.units[u];
        had.extend(d.promotions.keys().filter(|&q| unit.has_promotion[q]));
        if g.unit_uses_training(u) {
            if careers.insert(unit.unit_type) {
                legal.extend(d.training_promotions.iter().copied().filter(|&q| {
                    let mana = match d.promotions[q].training {
                        Some(Training::Sphere(_, rank) | Training::SecondSphere(_, rank)) => d.promotions[rank].bonus_prereq,
                        Some(Training::Mutation(_)) | None => return false,
                        Some(_) => None,
                    };
                    g.training_fits_type(unit.unit_type, q) && mana.is_none_or(|b| g.player_has_bonus(p, b))
                }));
            }
            let class = d.units[unit.unit_type].unit_combat_type;
            for &q in &d.card_promotions {
                let info = &d.promotions[q];
                if !legal.contains(&q)
                    && class.is_some_and(|c| info.unit_combat[c])
                    && info.tech_prereq.is_none_or(|t| g.teams[pl.team].has_tech[t])
                    && g.unit_can_acquire_promotion(u, q)
                {
                    legal.insert(q);
                }
            }
        } else {
            for q in d.promotions.keys() {
                if !legal.contains(&q) && d.promotions[q].training.is_none() && g.unit_can_acquire_promotion(u, q) {
                    legal.insert(q);
                }
            }
        }
    }
    for q in d.promotions.keys() {
        let (has, can) = (had.contains(&q), legal.contains(&q));
        if has || can {
            seat.note("promotions", d.type_name(q), turn, has, if can { None } else { Some("have".to_string()) });
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Idle units.

/// The fighters that hold the player's cities: the first `GARRISON` of each, past its guards.
fn garrisons(g: &Game, p: PlayerId) -> BTreeSet<UnitId> {
    let d = g.d;
    let mut out = BTreeSet::new();
    for &c in &g.players[p].cities {
        let on = &g.map.plots[g.city_plot(c)].units;
        out.extend(
            on.iter()
                .copied()
                .filter(|&u| {
                    if !g.units.contains(u) {
                        return false;
                    }
                    let unit = &g.units[u];
                    let info = &d.units[unit.unit_type];
                    unit.owner == p && info.fights() && info.city_guard == 0 && !info.found && info.domain_type == Some(DomainType::DOMAIN_LAND)
                })
                .take(GARRISON),
        );
    }
    out
}

/// The head mission of the unit's group.
fn mission(g: &Game, u: UnitId) -> Option<MissionType> {
    let group = g.units[u].group?;
    g.groups.get(group)?.mission_queue.first().map(|m| m.mission_type)
}

fn travels(m: MissionType) -> bool {
    matches!(m, MissionType::MISSION_MOVE_TO | MissionType::MISSION_ROUTE_TO | MissionType::MISSION_MOVE_TO_UNIT)
}

/// Its group works: a build, a blockade, a patrol; not a wait, and not a march that stands still.
fn at_work(g: &Game, u: UnitId) -> bool {
    let waits = |m: MissionType| {
        matches!(
            m,
            MissionType::MISSION_SKIP
                | MissionType::MISSION_SLEEP
                | MissionType::MISSION_FORTIFY
                | MissionType::MISSION_HEAL
                | MissionType::MISSION_SENTRY
                | MissionType::MISSION_IDLE
        )
    };
    if mission(g, u).is_some_and(|m| !waits(m) && !travels(m)) {
        return true;
    }
    let activity = g.units[u].group.and_then(|grp| g.groups.get(grp)).map(|grp| grp.activity_type);
    matches!(activity, Some(ActivityType::ACTIVITY_PATROL | ActivityType::ACTIVITY_PLUNDER | ActivityType::ACTIVITY_INTERCEPT))
}

/// Why a unit that did nothing is no waste, `None` when it is judged.
fn excuse(g: &Game, u: UnitId, garrison: &BTreeSet<UnitId>, besieging: &BTreeSet<UnitId>) -> Option<&'static str> {
    let unit = &g.units[u];
    let info = &g.d.units[unit.unit_type];
    if info.city_guard > 0 {
        Some("city_guard")
    } else if garrison.contains(&u) {
        Some("garrison")
    } else if unit.duration > 0 || unit.battle_summon {
        Some("summon")
    } else if unit.route.is_some() {
        Some("caravan")
    } else if unit.lent.is_some() {
        Some("lent")
    } else if unit.transport_unit.is_some() {
        Some("aboard")
    } else if unit.held > 0 || unit.immobile_timer > 0 {
        Some("held")
    } else if info.moves == 0 && info.equipment_promotion.is_none() {
        Some("immobile_type")
    } else if besieging.contains(&u) {
        Some("besieging")
    } else if g.unit_siege_hold(u).is_some() {
        Some("held_in_siege")
    } else {
        match station(g, u) {
            Some(Station::Raid(_)) => Some("raiding"),
            Some(Station::Patrol(_) | Station::Escort(_)) => Some("patrol_or_escort"),
            Some(Station::Muster(_) | Station::None) | None => None,
        }
    }
}

/// The standing order of the unit's army or fleet.
fn station(g: &Game, u: UnitId) -> Option<Station> {
    g.units[u].army.and_then(|a| g.armies.get(a)).map(|a| a.station)
}

/// What an idle unit is and where it stands.
fn why_idle(g: &Game, p: PlayerId, u: UnitId, told: Option<&BTreeSet<String>>) -> String {
    let d = g.d;
    let unit = &g.units[u];
    let info = &d.units[unit.unit_type];
    let plot = g.unit_plot_opt(u).map(|q| &g.map.plots[q]);
    let in_city = plot.and_then(|q| q.plot_city).is_some_and(|c| g.cities[c].owner == p);
    let mut why = if info.found {
        // (The record is the player's: with several settlers, all it said this turn.)
        match told {
            Some(s) => format!("settler:{}", s.iter().cloned().collect::<Vec<_>>().join("|")),
            None => "settler:no_decision".to_string(),
        }
    } else if info.equipment_promotion.is_some() {
        "equipment_unclaimed".to_string()
    } else if info.worker {
        "worker".to_string()
    } else if info.golden_age || info.great_peoples.iter().any(|&b| b) {
        "great_person".to_string()
    } else if info.religion_spreads.iter().any(|&n| n > 0) {
        "disciple".to_string()
    } else if g.unit_is_training_caster(u) {
        "caster".to_string()
    } else if info.domain_type == Some(DomainType::DOMAIN_SEA) {
        let place = if in_city { "ship_in_port" } else { "ship_at_sea" };
        place.to_string()
    } else if !info.fights() {
        "no_fighter".to_string()
    } else {
        let place = if in_city {
            "city"
        } else if plot.is_some_and(|q| q.owner == Some(p)) {
            "home"
        } else {
            "abroad"
        };
        format!("{}_{place}", if unit.army.is_some() { "army" } else { "fighter" })
    };
    if mission(g, u).is_some_and(travels) {
        why.push_str("+stuck_march");
    }
    if matches!(station(g, u), Some(Station::Muster(_))) {
        why.push_str("+muster");
    }
    if unit.damage > 0 {
        why.push_str("+wounded");
    }
    if unit.promotion_ready {
        why.push_str("+promotion_unspent");
    }
    why
}

/// The unit's idle stretch is over: reported when long, under the reason it had most.
fn end_stretch(g: &Game, u: UnitId, w: &mut Watch, idle: &mut BTreeMap<(PlayerId, &'static str, String), Idle>, short: &mut i64) {
    let n = std::mem::take(&mut w.idle);
    let war = std::mem::take(&mut w.war);
    let why = std::mem::take(&mut w.why);
    if n == 0 {
        return;
    }
    if n < IDLE_TURNS {
        *short += 1;
        return;
    }
    let Some((why, _)) = why.into_iter().max_by_key(|&(_, turns)| turns) else { return };
    let row = idle.entry((w.owner, g.d.type_name(w.kind), why)).or_default();
    row.stretches += 1;
    row.turns += n as i64;
    row.war += war as i64;
    if n > row.longest {
        row.longest = n;
        row.example = format!("unit {} at {},{} turns {}-{}{}", u.0, w.x, w.y, w.last - n + 1, w.last, if w.starting { " (starting unit)" } else { "" });
    }
}

// ---------------------------------------------------------------------------------------------
// Buildings: what each changes where it stands.

/// Bookkeeping every building moves: no effect.
const BOOKS: [&str; 14] = [
    "city.num_real_building",
    "city.building_original_owner",
    "city.building_original_time",
    "city.num_world_wonders",
    "city.num_team_wonders",
    "city.num_national_wonders",
    "city.num_buildings",
    "city.ai_assign_work_dirty",
    "player.assets",
    "player.power",
    "player.building_class_count",
    "player.wonders_score",
    "team.building_class_count",
    "area.power",
];

/// Percentages and conditions of the city: worth something only through what they multiply or
/// allow, which [`state`]'s `now.` lines hold. A building that moves nothing but these does
/// nothing in this city as it is (a Library's percentage where there is no research).
const PASSIVE: [&str; 13] = [
    "city.commerce_rate_modifier",
    "city.yield_rate_modifier",
    "city.power_yield_rate_modifier",
    "city.bonus_yield_rate_modifier",
    "city.great_people_rate_modifier",
    "city.maintenance_modifier",
    "city.commerce_happiness_per",
    "city.state_religion_happiness",
    "city.sea_plot_yield",
    "city.river_plot_yield",
    "city.no_unhappiness_count",
    "city.no_unhealthy_population_count",
    "city.building_only_healthy_count",
];

/// City `c`, its owner, its team and its area, field by field, and what the city makes now.
fn state(g: &Game, c: CityId) -> Vec<(String, String)> {
    let p = g.cities[c].owner;
    let team = g.players[p].team;
    let mut out = Vec::new();
    for (scope, debug) in [
        ("city", format!("{:?}", g.cities[c])),
        ("player", format!("{:?}", g.players[p])),
        ("team", format!("{:?}", g.teams[team])),
        ("area", format!("{:?}", g.map.areas[g.city_area(c)])),
    ] {
        for (field, value) in debug_fields(&debug) {
            let name = format!("{scope}.{field}");
            if !BOOKS.contains(&name.as_str()) {
                out.push((name, value.to_string()));
            }
        }
    }
    out.push(("game.global_counter".to_string(), g.global_counter.to_string()));
    out.push(("city.guard_type".to_string(), format!("{:?}", g.city_guard_type(c))));
    let yields: Vec<i32> = (0..YieldType::NUM).map(|i| g.city_yield_rate(c, YieldType::from_usize(i))).collect();
    let commerce: Vec<i32> = (0..CommerceType::NUM).map(|i| g.city_commerce_rate_times100(c, CommerceType::from_usize(i))).collect();
    out.push(("now.yields".to_string(), format!("{yields:?}")));
    out.push(("now.commerce".to_string(), format!("{commerce:?}")));
    out.push(("now.happiness".to_string(), format!("{} {}", g.city_happy_level(c), g.city_unhappy_level(c, 0))));
    out.push(("now.health".to_string(), format!("{} {}", g.city_good_health(c), g.city_bad_health(c, false, 0))));
    out.push(("now.great_people".to_string(), g.city_great_people_rate(c).to_string()));
    out
}

/// Per player and building: in how many cities it stands, in how many taking it away changes
/// nothing (and which), in how many it changes only [`PASSIVE`] numbers (and the first), and the
/// fields it changes. An effect the rules read from the building
/// itself at the moment of use (a unit it unlocks, a promotion it offers) is in no field:
/// tools/audit/usage.py reads those from the building's row.
fn building_waste(g: &Game) -> String {
    #[derive(Default)]
    struct Stands {
        cities: i64,
        nothing: Vec<String>,
        passive: Vec<String>,
        fields: BTreeMap<String, i64>,
    }
    let d = g.d;
    let mut copies = 0i64;
    let mut found: BTreeMap<PlayerId, BTreeMap<&'static str, Stands>> = BTreeMap::new();
    for p in followed(g) {
        for &c in &g.players[p].cities {
            // (A copy for each city: `state` would not show what an earlier city's left behind.)
            let mut copy = g.scratch_copy();
            copies += 1;
            let before = state(&copy, c);
            // (A city in disorder makes nothing: no judgment of its percentages.)
            let judged = !g.city_is_disorder(c);
            for b in d.buildings.keys() {
                if g.cities[c].num_real_building[b] != 1 {
                    continue;
                }
                let owner = g.cities[c].building_original_owner[b];
                let since = g.cities[c].building_original_time[b];
                copy.city_set_num_real_building_timed(c, b, 0, false, None, 0);
                let after = state(&copy, c);
                let row = found.entry(p).or_default().entry(d.type_name(b)).or_default();
                row.cities += 1;
                let changed: Vec<&String> = before.iter().zip(&after).filter(|(x, y)| x.1 != y.1).map(|(x, _)| &x.0).collect();
                if changed.is_empty() {
                    row.nothing.push(g.cities[c].name.clone());
                } else if judged && changed.iter().all(|f| PASSIVE.contains(&f.as_str())) {
                    row.passive.push(g.cities[c].name.clone());
                }
                for f in changed {
                    *row.fields.entry(f.clone()).or_insert(0) += 1;
                }
                // Put back; a new copy when that does not restore the position (a specialist
                // who lost his slot stays out of it).
                copy.city_set_num_real_building_timed(c, b, 1, false, owner, since);
                if state(&copy, c) != before {
                    copy = g.scratch_copy();
                    copies += 1;
                }
            }
        }
    }
    let players = map(found.iter().map(|(p, rows)| {
        let rows = map(rows.iter().map(|(b, s)| {
            let o = Obj::new().i("cities", s.cities).raw("changes", &map(s.fields.iter().map(|(f, n)| (f, n.to_string()))));
            let o = if s.nothing.is_empty() { o } else { o.raw("nothing", &list(s.nothing.iter().map(|n| text(n)))) };
            let o = if s.passive.is_empty() { o } else { o.raw("passive", &list(s.passive.iter().map(|n| text(n)))) };
            (*b, o.end())
        }));
        (p.0.to_string(), rows)
    }));
    Obj::new().i("copies", copies).raw("players", &players).end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_engine_s_own_text() {
        let json = r#"{"version":1,"players":{"0":{"counts":{"a,b":[1,2]},"wars":"x}\"y"}},"wars":[]}"#;
        let top = members(json);
        assert_eq!(top.iter().map(|m| m.0).collect::<Vec<_>>(), ["version", "players", "wars"]);
        let seat = members(members(top[1].1)[0].1);
        assert_eq!(seat, [("counts", r#"{"a,b":[1,2]}"#), ("wars", r#""x}\"y""#)]);
        assert!(members("{}").is_empty());

        let debug = r#"City { id: CityId(3), name: "A, { b", counts: [1, 2], at: Some((1, 2)) }"#;
        assert_eq!(debug_fields(debug), [("id", "CityId(3)"), ("name", r#""A, { b""#), ("counts", "[1, 2]"), ("at", "Some((1, 2))")]);

        let line = r#"{"t":4,"e":"decision","p":1,"kind":"settler","choice":"hold","why":"no_site","value":0}"#;
        assert_eq!(value(line, "p"), Some("1"));
        assert_eq!(value(line, "why"), Some("no_site"));
        assert_eq!(value(line, "value"), Some("0"));
        assert_eq!(value(line, "reason"), None);
    }

    #[test]
    fn a_cast_without_a_result_did_nothing() {
        let mut h = Heard::default();
        let cast = |spell: &str, reason: &str| format!(r#"{{"t":1,"e":"cast","p":0,"spell":"{spell}","unit":"UNIT_ADEPT","lvl":1,"x":2,"y":3,"reason":"{reason}","value":0}}"#);
        let result = |spell: &str| format!(r#"{{"t":1,"e":"cast_result","p":0,"spell":"{spell}","kills":0}}"#);
        h.line(&cast("SPELL_BLUR", "why"));
        h.line(&cast("SPELL_HASTE", "nested"));
        h.line(&result("SPELL_BLUR"));
        h.line(&cast("SPELL_BLUR", "why"));
        h.line(&cast("SPELL_CHARM_PERSON", "why"));
        h.close_cast(0);
        let of = |spell: &str| h.casts[&(0, spell.to_string(), "why".to_string())];
        assert_eq!(of("SPELL_BLUR"), [2, 1]);
        assert_eq!(of("SPELL_CHARM_PERSON"), [1, 1]);
        assert_eq!(h.casts.len(), 2);
        assert!(h.casters.contains(&(0, "UNIT_ADEPT".to_string(), 2, 3)));
    }
}
