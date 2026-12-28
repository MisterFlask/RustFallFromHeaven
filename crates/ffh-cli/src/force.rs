//! Forced choice (`ffh force`; docs/AUDIT.md, check 11): resumes a save with one option forced for
//! one player and measures what came of it. An option the AI values at 0 and never takes is a bug
//! when a game that takes it does better; this plays that game.
//!
//!   ffh force SAVE --player P --choice KIND:TYPE[@PLACE][*N][,..] --turns N [--reseed K]
//!          [--when decision|now] [--direct] [--grant-tech TECH_X].. [--pair]
//!          [--summary [--per-turn]]
//!   ffh force SAVE --player P --list KIND [--turns N] [--reseed K] [--grant-tech ..] [--summary]
//!   ffh force SAVE --player P --status [--choice ..] [--grant-tech ..]
//!
//! P is a player's number or its civilization (`CIVILIZATION_INFERNAL`). Without `--choice` the
//! branch is the unforced one: `ffh resume` of the same save, reseed and grants, turn for turn.
//! `--pair` plays both and compares them.
//!
//! | KIND | the AI's moment (`--when decision`, the default) | then |
//! |---|---|---|
//! | `civic` | a civic review (every 10 turns, or a deficit's) | held; the other categories stay the AI's |
//! | `religion` | any turn it could convert | held |
//! | `tech` | the tech under research at the fork is done, or the AI turns to another | with its prerequisites (`--direct`: only once researchable), then the AI goes on |
//! | `building`, `project`, `unit` | the city asks what to make and the AI answers | once per city (`*N` units), then the AI goes on |
//! | `promotion` | the AI promotes the unit | once per unit (`*N` in all) |
//! | `spell` | the AI casts with the unit | once (`*N` times) |
//! | `improvement` | the AI gives a worker a new job | until it stands |
//! | `specialist` | every time the city's citizens are placed | at least 1 (`*N`, `*max`) while the city has the slots |
//!
//! `--when now` does not wait for that moment: the option is taken at the start of the first turn it
//! is legal, whatever the AI was about to do (needed for what the AI never considers: a spell it
//! never casts). PLACE is `every` (every city, every unit), `capital`, `city:X,Y`, `unit:ID` or
//! `plot:X,Y` (improvements need one); by default the capital for a unit or a project, else every.
//! `KIND:own[@PLACE]` is the AI's own next pick of that kind (by default in any place), found by
//! playing the save on, and then forced like any other. For a city's order it is the first thing a
//! city chooses after the fork, if that is of the kind: a later choice would be forced in place of
//! an earlier one.
//!
//! **Forcing the AI's own pick changes nothing**, checksum for checksum, because an option is put
//! in place only of a pick that differs:
//! - `Forced` wraps the AI's controller of the one player and hands every question on. Where a
//!   question's answer can still be changed once given (a city's order, the research queue, the
//!   citizens), the AI answers, and the option replaces the answer if it differs, through the
//!   rules' call the AI uses.
//! - What cannot be taken back (a revolution, a conversion, a promotion, a cast, a worker's job) is
//!   looked at first: the player's turn is played on a copy of the game (a save loaded on its own
//!   thread, with a fresh AI, which is how a resumed game goes on: save/mod.rs). If the copy's AI
//!   took the option, the AI plays; if not, the option is taken at the start of the turn by the
//!   rules' call the AI uses. For civics and religion the AI's own review is then skipped for that
//!   turn by the timer a deal sets (`Player::ai_civic_timer`, `ai_religion_timer`: 1, which the
//!   review counts down to 0), and what the review wanted in the other civic categories is adopted
//!   with the option, by the review's own rule (values from the decision log, `empire::switch_gain`).
//! - The copies never touch the game or its RNG. They print their own `FFH_AI_TRACE` lines.
//!
//! Every time an option replaced a pick counts as an intervention; up to the first one the branch
//! must equal the unforced one, and `--pair` says whether it did.
//!
//! The report (`--summary`, one JSON object per line): with `--per-turn` first
//! `{"turn", "checksum", "values"}` for the fork and every turn; then `{"turn", "fork_turn",
//! "reseed", "checksum", "game_on", "player", "civ", "when", "choices", "interventions",
//! "first_intervention", "events", "values"}`. `values` are the facts of `ffh resume --watch
//! player:P` (branch.rs): `prod`, `research` (beakers a turn), `beakers` (in all), `pop`, `gold`,
//! `gold_rate`, `army`, `power`, `cities`, `score` ... Each of `choices` says when it was `applied`,
//! by whom (`ai`; `forced`; `held`: in effect already, and the AI would have left it), what of it stands at the end (`in_effect`), and, never applied, why.
//!
//! `--list KIND` plays on until the AI decides something of that kind and prints what it compared:
//! every legal option with the AI's value, and its pick (from the decision log,
//! `ffh_ai::decision_log`). `--status` prints the player, what it runs, and whether each `--choice`
//! is legal now.
//!
//! `tools/ai-force.sh` runs a pair over several reseeds; `tools/audit/force.py` many cases.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use ffh_ai::decision_log;
use ffh_core::controller::{AiHook, ConqueredCityChoice, ConqueredCityQuestion, Controller, ControllerRef, OfferVerdict};
use ffh_core::defs::MOVE_SAFE_TERRITORY;
use ffh_core::game::Game;
use ffh_core::ids::*;
use ffh_core::structs::*;
use ffh_core::telemetry::Telemetry;
use ffh_data::jsonc::{self, Value};
use ffh_data::*;

use crate::branch::{self, fail, json_str, Val, Watch};
use crate::run;

const KINDS: [&str; 10] = ["civic", "tech", "building", "unit", "project", "religion", "promotion", "spell", "improvement", "specialist"];

/// How far `KIND:own` and `--list` play on to find a decision (`--turns` for `--list`).
const LOOK_AHEAD: i32 = 60;

// ---------------------------------------------------------------------------------------------
// What is forced
// ---------------------------------------------------------------------------------------------

#[derive(Copy, Clone, PartialEq, Eq)]
enum What {
    Civic(CivicType),
    Tech(TechType),
    Building(BuildingType),
    Unit(UnitType),
    Project(ProjectType),
    Religion(ReligionType),
    Promotion(PromotionType),
    Spell(SpellType),
    Improvement(ImprovementType),
    Specialist(SpecialistType),
}

impl What {
    /// The option of `kind` named `name`: its type name, the class prefix optional; an improvement
    /// also by the build that makes it.
    fn named(d: &GameData, kind: &str, name: &str) -> Option<What> {
        fn find<T: InfoId>(d: &GameData, prefix: &str, name: &str) -> Option<T> {
            d.ty::<T>(name).or_else(|| d.ty::<T>(&format!("{prefix}{name}")))
        }
        match kind {
            "civic" => find(d, "CIVIC_", name).map(What::Civic),
            "tech" => find(d, "TECH_", name).map(What::Tech),
            "building" => find(d, "BUILDING_", name).map(What::Building),
            "unit" => find(d, "UNIT_", name).map(What::Unit),
            "project" => find(d, "PROJECT_", name).map(What::Project),
            "religion" => find(d, "RELIGION_", name).map(What::Religion),
            "promotion" => find(d, "PROMOTION_", name).map(What::Promotion),
            "spell" => find(d, "SPELL_", name).map(What::Spell),
            "improvement" => find::<ImprovementType>(d, "IMPROVEMENT_", name).or_else(|| d.ty::<BuildType>(name).and_then(|b| d.builds[b].improvement)).map(What::Improvement),
            "specialist" => find(d, "SPECIALIST_", name).map(What::Specialist),
            _ => None,
        }
    }

    /// The order that makes it in a city.
    fn order(self) -> Option<(OrderType, i32)> {
        match self {
            What::Building(b) => Some((OrderType::ORDER_CONSTRUCT, b.i())),
            What::Unit(u) => Some((OrderType::ORDER_TRAIN, u.i())),
            What::Project(j) => Some((OrderType::ORDER_CREATE, j.i())),
            _ => None,
        }
    }
}

/// Where an option is forced.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Place {
    Every,
    Capital,
    City(i32, i32),
    Unit(UnitId),
    Plot(i32, i32),
}

struct Force {
    what: What,
    place: Place,
    /// `*N`: how many units, casts, promotions, specialists.
    count: Option<i32>,
    text: String,
}

/// The choices of `--choice` arguments: lists split at commas, but not at the one of `city:X,Y`.
fn split_choices(args: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in args.iter().flat_map(|a| a.split(',')).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if part.starts_with(|c: char| c.is_ascii_digit()) {
            if let Some(last) = out.last_mut() {
                last.push(',');
                last.push_str(part);
                continue;
            }
        }
        out.push(part.to_string());
    }
    out
}

/// `KIND:NAME[@PLACE][*N]` in its parts.
struct Spec<'a> {
    kind: &'a str,
    name: &'a str,
    place: Place,
    count: Option<i32>,
}

fn parse_spec(text: &str) -> Result<Spec<'_>, String> {
    let (kind, rest) = text.split_once(':').ok_or_else(|| format!("--choice {text}: KIND:TYPE"))?;
    if !KINDS.contains(&kind) {
        return Err(format!("--choice {text}: a kind of {}", KINDS.join(", ")));
    }
    let (rest, count) = match rest.rsplit_once('*') {
        Some((a, "max")) => (a, Some(i32::MAX)),
        Some((a, n)) => (a, Some(n.parse::<i32>().ok().filter(|&n| n > 0).ok_or_else(|| format!("--choice {text}: *N, a number above 0"))?)),
        None => (rest, None),
    };
    let (name, place) = match rest.split_once('@') {
        Some((a, p)) => (a, Some(p)),
        None => (rest, None),
    };
    let default = match kind {
        "unit" | "project" if name != "own" => Place::Capital,
        _ => Place::Every,
    };
    let place = place.map_or(Ok(default), parse_place).map_err(|e| format!("--choice {text}: {e}"))?;
    let fits = match kind {
        "civic" | "tech" | "religion" => place == Place::Every && count.is_none(),
        "building" | "project" => matches!(place, Place::Every | Place::Capital | Place::City(..)) && count.is_none(),
        "unit" | "specialist" => matches!(place, Place::Every | Place::Capital | Place::City(..)),
        "promotion" | "spell" => matches!(place, Place::Every | Place::Unit(_)),
        // (`own` finds its plot.)
        _ => (matches!(place, Place::Plot(..)) || name == "own") && count.is_none(),
    };
    if !fits {
        return Err(format!("--choice {text}: this place or count does not go with the kind {kind}{}", if kind == "improvement" { " (it needs @plot:X,Y)" } else { "" }));
    }
    Ok(Spec { kind, name, place, count })
}

fn parse_place(text: &str) -> Result<Place, String> {
    match text {
        "every" => return Ok(Place::Every),
        "capital" => return Ok(Place::Capital),
        _ => {}
    }
    let bad = || format!("place {text}: every | capital | city:X,Y | unit:ID | plot:X,Y");
    let (kind, numbers) = text.split_once(':').ok_or_else(bad)?;
    let n: Vec<i32> = numbers.split(',').map(|v| v.trim().parse::<i32>().ok().filter(|&v| v >= 0)).collect::<Option<Vec<i32>>>().ok_or_else(bad)?;
    match (kind, n.as_slice()) {
        ("city", [x, y]) => Ok(Place::City(*x, *y)),
        ("plot", [x, y]) => Ok(Place::Plot(*x, *y)),
        ("unit", [u]) => Ok(Place::Unit(UnitId(*u as u32))),
        _ => Err(bad()),
    }
}

fn parse_force(d: &GameData, text: &str) -> Result<Force, String> {
    let spec = parse_spec(text)?;
    let what = What::named(d, spec.kind, spec.name).ok_or_else(|| format!("--choice {text}: no {} of that name", spec.kind))?;
    Ok(Force { what, place: spec.place, count: spec.count, text: text.to_string() })
}

// ---------------------------------------------------------------------------------------------
// A look at the turn the AI is about to play
// ---------------------------------------------------------------------------------------------

/// Telemetry events kept in memory.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Lines {
    fn take(&self) -> String {
        let bytes = std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()));
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The casts of player `p` among telemetry `lines`: (spell, unit type).
fn casts(lines: &str, p: PlayerId) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for v in lines.lines().filter(|l| l.contains("\"cast\"")).filter_map(|l| jsonc::parse(l).ok()) {
        let text = |k: &str| v.get(k).and_then(Value::as_str);
        if text("e") == Some("cast") && v.get("p").and_then(Value::as_i64) == Some(p.0 as i64) {
            if let (Some(s), Some(u)) = (text("spell"), text("unit")) {
                out.push((s.to_string(), u.to_string()));
            }
        }
    }
    out
}

/// The builds player `p`'s groups are ordered to make: the head unit, the plot, the build.
fn builders(g: &Game, p: PlayerId) -> Vec<(UnitId, PlotIdx, BuildType)> {
    let mut out = Vec::new();
    for &grp in &g.players[p].groups {
        if !g.groups.contains(grp) {
            continue;
        }
        let Some(u) = g.group_get_head_unit(grp) else { continue };
        let mut at = g.unit_plot_opt(u);
        for m in &g.groups[grp].mission_queue {
            if m.mission_type == MissionType::MISSION_MOVE_TO {
                at = g.map.plot_xy(m.data1, m.data2);
            } else if m.mission_type == MissionType::MISSION_BUILD && m.data1 >= 0 {
                if let Some(q) = at {
                    out.push((u, q, BuildType::from_usize(m.data1 as usize)));
                }
            }
        }
    }
    out
}

/// One option of a decision, as the decision log counts it.
struct LogOption {
    name: String,
    legal: i64,
    picked: i64,
    valued: i64,
    min: i64,
    max: i64,
    mean: f64,
    barred: Vec<String>,
}

/// The decisions of one kind and slot of one player in a decision log.
struct LogKind {
    slot: String,
    decisions: i64,
    rules: Vec<(String, i64)>,
    options: Vec<LogOption>,
}

/// The decisions of `kind` in the decision log `json` made by the civilization and leader `who`.
fn logged(json: &str, kind: &str, who: &(String, String)) -> Vec<LogKind> {
    let Ok(doc) = jsonc::parse(json) else { return Vec::new() };
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let int = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    let mut out = Vec::new();
    for k in doc.get("kinds").and_then(Value::as_arr).unwrap_or(&[]) {
        if text(k, "kind") != kind || text(k, "civ") != who.0 || text(k, "leader") != who.1 {
            continue;
        }
        let options = k.get("options").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|o| {
            let valued = int(o, "valued");
            LogOption {
                name: text(o, "name"),
                legal: int(o, "legal"),
                picked: int(o, "picked"),
                valued,
                min: int(o, "min"),
                max: int(o, "max"),
                mean: o.get("sum").and_then(Value::as_f64).unwrap_or(0.0) / valued.max(1) as f64,
                barred: o.get("barred").and_then(Value::as_obj).unwrap_or(&[]).iter().map(|(why, _)| why.clone()).collect(),
            }
        });
        out.push(LogKind {
            slot: text(k, "slot"),
            decisions: int(k, "decisions"),
            rules: k.get("rules").and_then(Value::as_obj).unwrap_or(&[]).iter().map(|(r, n)| (r.clone(), n.as_i64().unwrap_or(0))).collect(),
            options: options.collect(),
        });
    }
    out
}

/// The decision log's name of player `p`: its civilization and leader.
fn log_name(g: &Game, p: PlayerId) -> (String, String) {
    (
        g.player_get_civilization_type(p).map_or("?".to_string(), |c| g.d.civilizations[c].base.type_.clone()),
        g.player_get_leader_type(p).map_or("?".to_string(), |l| g.d.leader_heads[l].base.type_.clone()),
    )
}

/// What the player's turn did on a copy of the game.
struct Seen {
    civics: IdxVec<CivicOptionType, Option<CivicType>>,
    /// The civic review it made: per category, each civic's value. Empty: no review.
    review: BTreeMap<String, BTreeMap<String, i64>>,
    /// The summed gain a review needs for a revolution.
    min_gain: i64,
    religion: Option<ReligionType>,
    /// The player's units afterwards: promotions, whether they have cast.
    units: BTreeMap<UnitId, (IdxVec<PromotionType, bool>, bool)>,
    /// (spell, unit type).
    casts: Vec<(String, String)>,
    builders: Vec<(UnitId, PlotIdx, BuildType)>,
    improvements: Vec<Option<ImprovementType>>,
}

/// Plays player `p`'s turn on a copy of `g`, at the start of that turn, and tells what it did. The
/// copy has its own thread, so that nothing the AI keeps per thread is shared with the game.
fn look_ahead(g: &Game, p: PlayerId) -> Seen {
    let (d, bytes) = (g.d, g.save());
    let seen = std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
        decision_log::enable();
        let mut h = branch::resumed(d, &bytes).unwrap_or_else(|e| panic!("the copy of the game does not load: {e}"));
        let lines = Lines::default();
        h.telemetry = Telemetry::new(Some(Box::new(lines.clone())));
        let ai: ControllerRef = h.controllers[p].clone();
        // (Before the turn: after it the copy may be in anarchy, its output near 0.)
        let min_gain = ffh_ai::ext::civic_cadence(&h, p, (10, ffh_ai::empire::switch_gain(&h, p))).1 as i64;
        ai.play_turn(&mut h, p);
        h.telemetry.flush();
        let log = decision_log::json().unwrap_or_default();
        let review = logged(&log, "civic", &log_name(&h, p))
            .into_iter()
            .map(|k| (k.slot, k.options.into_iter().filter(|o| o.valued > 0).map(|o| (o.name, o.max)).collect()))
            .collect();
        let units = h.players[p].units.iter().filter(|&&u| h.units.contains(u)).map(|&u| (u, (h.units[u].has_promotion.clone(), h.units[u].has_casted))).collect();
        Seen {
            civics: h.players[p].civics.clone(),
            review,
            min_gain,
            religion: h.player_get_state_religion(p),
            units,
            casts: casts(&lines.take(), p),
            builders: builders(&h, p),
            improvements: h.map.plots.iter().map(|q| q.improvement_type).collect(),
        }
    });
    match seen.expect("a thread for the look ahead").join() {
        Ok(s) => s,
        Err(e) => std::panic::resume_unwind(e),
    }
}

// ---------------------------------------------------------------------------------------------
// The controller
// ---------------------------------------------------------------------------------------------

struct Event {
    turn: i32,
    force: usize,
    /// `ai`: the AI's own pick was the option. `forced`: the option took the place of its pick.
    /// `held`: the AI would have left the option. `done`: made. `dropped`: the AI took it off a
    /// city's queue. `refused`: the rules did not take it.
    act: &'static str,
    note: String,
}

impl Event {
    /// The option was in effect from here on, whoever chose it.
    fn applies(&self) -> bool {
        matches!(self.act, "ai" | "forced" | "held")
    }
}

#[derive(Default)]
struct State {
    /// The last turn whose start was seen.
    turn: Option<i32>,
    events: Vec<Event>,
    interventions: u64,
    first: Option<i32>,
    /// The tech under research at the fork.
    head: Option<Option<TechType>>,
    /// Orders for the options in the cities' queues.
    queued: BTreeSet<(usize, CityId)>,
    /// How many were made, cast, promoted: per option and city (`None`: in all).
    made: BTreeMap<(usize, Option<CityId>), i32>,
    /// The worker sent to make an improvement.
    worker: BTreeMap<usize, UnitId>,
    /// The citizens of a city are being placed by us.
    placing: bool,
    /// Events told once.
    told: BTreeSet<(usize, String)>,
    /// `KIND:own`: the AI's picks found, and the cities that have chosen something.
    found: Vec<String>,
    asked: BTreeSet<CityId>,
}

/// The AI's controller of player `p` with `forces` put in place of its picks. With `find` it forces
/// nothing and notes the AI's picks of that kind in that place.
struct Forced {
    inner: ControllerRef,
    p: PlayerId,
    forces: Vec<Force>,
    now: bool,
    direct: bool,
    find: Option<(String, Place)>,
    lines: Lines,
    state: Mutex<State>,
}

/// City `c`'s first order that is not an empire order (docs/GOVERNORS.md).
fn own_order(g: &Game, c: CityId) -> Option<(OrderType, i32)> {
    g.cities[c].order_queue.iter().find(|o| !o.empire).map(|o| (o.order_type, o.data1))
}

fn order_name(g: &Game, o: Option<(OrderType, i32)>) -> String {
    let d = g.d;
    match o {
        Some((_, data)) if data < 0 => "?".to_string(),
        Some((OrderType::ORDER_TRAIN, u)) => d.units[UnitType::from_usize(u as usize)].base.type_.clone(),
        Some((OrderType::ORDER_CONSTRUCT, b)) => d.buildings[BuildingType::from_usize(b as usize)].base.type_.clone(),
        Some((OrderType::ORDER_CREATE, j)) => d.projects[ProjectType::from_usize(j as usize)].base.type_.clone(),
        Some((OrderType::ORDER_MAINTAIN, r)) => d.processes[ProcessType::from_usize(r as usize)].base.type_.clone(),
        Some(_) => "?".to_string(),
        None => "nothing".to_string(),
    }
}

fn city_name(g: &Game, c: CityId) -> String {
    format!("{} (city:{},{})", g.cities[c].name, g.cities[c].x, g.cities[c].y)
}

fn unit_label(g: &Game, u: UnitId) -> String {
    format!("{} (unit:{})", g.d.units[g.units[u].unit_type].base.type_, u.0)
}

fn city_in(g: &Game, place: Place, c: CityId) -> bool {
    match place {
        Place::Every => true,
        Place::Capital => g.city_is_capital(c),
        Place::City(x, y) => (g.cities[c].x, g.cities[c].y) == (x, y),
        Place::Unit(_) | Place::Plot(..) => false,
    }
}

fn unit_in(place: Place, u: UnitId) -> bool {
    match place {
        Place::Every => true,
        Place::Unit(v) => u == v,
        _ => false,
    }
}

/// Can city `c` make `what` now?
fn can_make(g: &Game, c: CityId, what: What) -> bool {
    match what {
        What::Building(b) => g.city_can_construct(c, b, false, false, false),
        What::Unit(u) => g.city_can_train(c, u, false, false, false, false),
        What::Project(j) => g.city_can_create(c, j, false, false),
        _ => false,
    }
}

/// Is `t` in player `p`'s research queue with nothing before it that it does not need?
fn on_the_way(g: &Game, p: PlayerId, t: TechType) -> bool {
    let queue = &g.players[p].research_queue;
    let Some(at) = queue.iter().position(|&q| q == t) else { return false };
    let needed = ancestors(g.d, t);
    queue[..at].iter().all(|q| needed.contains(q))
}

/// The techs that can lead to `t`.
fn ancestors(d: &GameData, t: TechType) -> BTreeSet<TechType> {
    let mut out = BTreeSet::new();
    let mut open = vec![t];
    while let Some(x) = open.pop() {
        for &a in d.techs[x].prereq_and_techs.iter().chain(d.techs[x].prereq_or_techs.iter()) {
            if out.insert(a) {
                open.push(a);
            }
        }
    }
    out
}

/// Can player `p` research its way to `t`? A prerequisite it can never research (another
/// religion's tech) makes `Game::player_push_research` give up half way.
fn in_reach(g: &Game, p: PlayerId, t: TechType) -> bool {
    if g.team_is_has_tech(g.players[p].team, Some(t)) {
        return true;
    }
    let info = &g.d.techs[t];
    g.player_can_ever_research(p, t)
        && info.prereq_and_techs.iter().all(|&a| in_reach(g, p, a))
        && (info.prereq_or_techs.is_empty() || info.prereq_or_techs.iter().any(|&a| in_reach(g, p, a)))
}

/// The promotions unit `u` could take now (as `ffh_ai::units::best_promotion` lists them).
fn promotions_open(g: &Game, u: UnitId) -> Vec<PromotionType> {
    let options: Vec<PromotionType> = if g.unit_uses_training(u) { g.unit_promotion_options(u) } else { g.d.promotions.keys().collect() };
    options.into_iter().filter(|&pr| g.unit_can_promote(u, Some(pr), None)).collect()
}

/// Why `f` cannot be taken now, or `None`.
fn refusal(g: &Game, p: PlayerId, f: &Force) -> Option<String> {
    let team = g.players[p].team;
    let none_of = |any: bool, what: &str| (!any).then(|| what.to_string());
    match f.what {
        What::Civic(c) => {
            let r = g.player_civic_refusals(p, c);
            (!r.is_empty() && !g.player_is_civic(p, c)).then(|| format!("{r:?}"))
        }
        What::Religion(r) => {
            if g.player_get_state_religion(p) == Some(r) {
                None
            } else {
                g.player_convert_refusal(p, Some(r)).map(|r| format!("{r:?}"))
            }
        }
        What::Tech(t) => {
            if g.team_is_has_tech(team, Some(t)) {
                Some("known".to_string())
            } else {
                none_of(in_reach(g, p, t), "it can never research it, or what it needs")
            }
        }
        What::Building(_) | What::Unit(_) | What::Project(_) => none_of(g.players[p].cities.iter().any(|&c| city_in(g, f.place, c) && can_make(g, c, f.what)), "no city of the place can make it"),
        What::Promotion(pr) => none_of(g.players[p].units.iter().any(|&u| unit_in(f.place, u) && g.units[u].promotion_ready && promotions_open(g, u).contains(&pr)), "no unit of the place can take it"),
        What::Spell(s) => none_of(g.players[p].units.iter().any(|&u| unit_in(f.place, u) && g.unit_can_cast(u, s, false)), "no unit of the place can cast it"),
        What::Improvement(imp) => {
            let Place::Plot(x, y) = f.place else { return Some("no plot".to_string()) };
            let Some(q) = g.map.plot_xy(x, y) else { return Some("no such plot".to_string()) };
            none_of(g.players[p].units.iter().any(|&u| build_for(g, u, q, imp).is_some()), "no worker can build it there")
        }
        What::Specialist(s) => none_of(g.players[p].cities.iter().any(|&c| city_in(g, f.place, c) && slots(g, c, s) > 0), "no city of the place has a slot for it"),
    }
}

/// How many specialists `s` city `c` can employ at most.
fn slots(g: &Game, c: CityId, s: SpecialistType) -> i32 {
    let city = &g.cities[c];
    let limit = if g.player_is_specialist_valid(city.owner, s) || s.i() == g.d.defines.default_specialist { i32::MAX } else { city.max_specialist_count[s] };
    limit.min(city.population)
}

/// The build by which unit `u` could make improvement `imp` on plot `q`.
fn build_for(g: &Game, u: UnitId, q: PlotIdx, imp: ImprovementType) -> Option<BuildType> {
    let d = g.d;
    d.builds.keys().find(|&b| d.builds[b].improvement == Some(imp) && g.unit_can_build(u, q, b, false))
}

impl Forced {
    fn new(inner: ControllerRef, p: PlayerId, forces: Vec<Force>, now: bool, direct: bool) -> Forced {
        Forced { inner, p, forces, now, direct, find: None, lines: Lines::default(), state: Mutex::new(State::default()) }
    }

    /// (Never held over a call into the game: the rules call controllers back.)
    fn st(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Notes what happened to option `i`; an intervention (`forced`, `held`) is counted. `once`:
    /// a key under which only the first event is kept (all are counted).
    fn note(&self, g: &Game, i: usize, act: &'static str, note: String, once: Option<&str>) {
        let turn = g.game_turn();
        let mut st = self.st();
        if matches!(act, "forced" | "held") {
            st.interventions += 1;
            st.first.get_or_insert(turn);
        }
        if once.is_some_and(|k| !st.told.insert((i, format!("{act} {k}")))) {
            return;
        }
        st.events.push(Event { turn, force: i, act, note });
    }

    fn made(&self, i: usize, c: Option<CityId>) -> i32 {
        self.st().made.get(&(i, c)).copied().unwrap_or(0)
    }

    fn make(&self, i: usize, c: Option<CityId>) {
        *self.st().made.entry((i, c)).or_insert(0) += 1;
    }

    /// Was option `i` ever in effect, by the AI's pick or ours?
    fn applied(&self, i: usize) -> bool {
        self.st().events.iter().any(|e| e.force == i && e.applies())
    }

    // ------------------------------------------------------------------ the start of a turn

    fn before_turn(&self, g: &mut Game) {
        self.settle_orders(g);
        if (0..self.forces.len()).any(|i| self.must_look(g, i)) {
            let seen = look_ahead(g, self.p);
            self.civics(g, &seen);
            for i in 0..self.forces.len() {
                match self.forces[i].what {
                    What::Religion(r) => self.religion(g, i, r, &seen),
                    What::Promotion(pr) => self.promotion(g, i, pr, &seen),
                    What::Spell(s) => self.spell(g, i, s, &seen),
                    What::Improvement(imp) => self.improvement(g, i, imp, &seen),
                    _ => {}
                }
            }
        }
        if self.now {
            self.orders_now(g);
            self.tech(g);
        }
    }

    /// Could this turn's play decide option `i` in a way that cannot be taken back?
    fn must_look(&self, g: &Game, i: usize) -> bool {
        let (p, f) = (self.p, &self.forces[i]);
        let pl = &g.players[p];
        match f.what {
            // (The cases in which `ffh_ai::empire::civics` returns before its review.)
            What::Civic(c) => pl.ai_civic_timer <= 0 && pl.revolution_timer <= 0 && !g.player_is_anarchy(p) && (g.player_is_civic(p, c) || g.player_can_do_civics(p, Some(c))),
            What::Religion(r) => pl.ai_religion_timer <= 0 && g.player_can_change_religion(p) && (g.player_get_state_religion(p) == Some(r) || g.player_can_convert(p, Some(r))),
            What::Promotion(pr) => !self.promotable(g, i, pr).is_empty(),
            What::Spell(s) => !self.casters(g, i, s).is_empty(),
            What::Improvement(imp) => match self.site(g, i) {
                // Neither built nor under way.
                Some(q) => g.map.plots[q].improvement_type != Some(imp) && !builds_at(g, &builders(g, p), q, imp),
                None => false,
            },
            _ => false,
        }
    }

    /// The forced civics, all categories in one revolution (see the module docs).
    fn civics(&self, g: &mut Game, seen: &Seen) {
        let (d, p) = (g.d, self.p);
        let pl = &g.players[p];
        if pl.ai_civic_timer > 0 || pl.revolution_timer > 0 || g.player_is_anarchy(p) {
            return;
        }
        let current = pl.civics.clone();
        let reviewed = !seen.review.is_empty();
        let mut mine: Vec<(usize, CivicOptionType, CivicType)> = Vec::new();
        for (i, f) in self.forces.iter().enumerate() {
            let What::Civic(c) = f.what else { continue };
            let Some(slot) = d.civics[c].civic_option_type else { continue };
            let held = current[slot] == Some(c);
            if held || ((reviewed || self.now) && g.player_can_do_civics(p, Some(c))) {
                mine.push((i, slot, c));
            }
        }
        // The AI's review ends where we want it: it plays.
        let differs = mine.iter().any(|&(_, slot, c)| seen.civics[slot] != Some(c));
        if differs {
            let mut target = current.clone();
            // What the review would change in the other categories, by its own rule
            // (`ffh_ai::empire::civics`).
            let mut others: Vec<(CivicOptionType, CivicType)> = Vec::new();
            let mut gain = 0i64;
            for slot in d.civic_options.keys().filter(|&s| !mine.iter().any(|m| m.1 == s)) {
                let Some(values) = seen.review.get(&d.civic_options[slot].base.type_) else { continue };
                let value = |c: CivicType| values.get(&d.civics[c].base.type_).copied();
                let now = current[slot].and_then(|c| value(c).map(|v| (c, v)));
                let mut best = now;
                for c in d.civics.keys().filter(|&c| d.civics[c].civic_option_type == Some(slot)) {
                    if let Some(v) = value(c) {
                        if best.is_none_or(|(_, b)| v > b) {
                            best = Some((c, v));
                        }
                    }
                }
                if let Some((c, v)) = best.filter(|&(c, _)| Some(c) != current[slot]) {
                    others.push((slot, c));
                    gain += v - now.map_or(0, |(_, b)| b);
                }
            }
            if gain > seen.min_gain {
                for (slot, c) in others {
                    target[slot] = Some(c);
                }
            }
            for &(_, slot, c) in &mine {
                target[slot] = Some(c);
            }
            if target != current {
                if !g.player_can_revolution(p, Some(&target)) {
                    return;
                }
                g.player_revolution(p, &target, false);
            }
            // The AI's review is this one.
            g.players[p].ai_civic_timer = 1;
        }
        for (i, slot, c) in mine {
            let held = current[slot] == Some(c);
            if seen.civics[slot] == Some(c) {
                // (Held from the fork on: the AI's own civic.)
                if !held || !self.applied(i) {
                    self.note(g, i, "ai", if held { "already adopted".to_string() } else { String::new() }, Some("adopted"));
                }
            } else {
                let wanted = seen.civics[slot].map_or("none", |c| d.civics[c].base.type_.as_str());
                self.note(g, i, if held { "held" } else { "forced" }, format!("instead of {wanted}"), None);
            }
        }
    }

    fn religion(&self, g: &mut Game, i: usize, r: ReligionType, seen: &Seen) {
        let (d, p) = (g.d, self.p);
        if g.players[p].ai_religion_timer > 0 {
            return;
        }
        let held = g.player_get_state_religion(p) == Some(r);
        if seen.religion == Some(r) {
            if !held || !self.applied(i) {
                self.note(g, i, "ai", if held { "already adopted".to_string() } else { String::new() }, Some("adopted"));
            }
            return;
        }
        let wanted = seen.religion.map_or("none", |r| d.religions[r].base.type_.as_str());
        if !held {
            if !g.player_can_convert(p, Some(r)) {
                return;
            }
            g.player_convert(p, Some(r));
        }
        g.players[p].ai_religion_timer = 1;
        self.note(g, i, if held { "held" } else { "forced" }, format!("instead of {wanted}"), None);
    }

    /// The units that could take promotion `pr` now.
    fn promotable(&self, g: &Game, i: usize, pr: PromotionType) -> Vec<UnitId> {
        let f = &self.forces[i];
        if f.count.is_some_and(|n| self.made(i, None) >= n) {
            return Vec::new();
        }
        g.players[self.p].units.iter().copied().filter(|&u| unit_in(f.place, u) && g.units.contains(u) && g.units[u].promotion_ready && !g.units[u].has_promotion[pr] && promotions_open(g, u).contains(&pr)).collect()
    }

    fn promotion(&self, g: &mut Game, i: usize, pr: PromotionType, seen: &Seen) {
        let d = g.d;
        for u in self.promotable(g, i, pr) {
            if self.forces[i].count.is_some_and(|n| self.made(i, None) >= n) {
                return;
            }
            let label = unit_label(g, u);
            let after = seen.units.get(&u).map(|s| &s.0);
            if after.is_some_and(|a| a[pr]) {
                self.note(g, i, "ai", label, None);
                self.make(i, None);
                continue;
            }
            let picked: Vec<&str> = after.map_or(Vec::new(), |a| {
                d.promotions.keys().filter(|&x| a[x] && !g.units[u].has_promotion[x]).map(|x| d.promotions[x].base.type_.as_str()).collect()
            });
            if picked.is_empty() && !self.now {
                continue;
            }
            let instead = if picked.is_empty() { "nothing".to_string() } else { picked.join(" and ") };
            g.unit_promote(u, Some(pr), None);
            self.make(i, None);
            self.note(g, i, "forced", format!("{label} instead of {instead}"), None);
        }
    }

    /// The units that could cast `s` now, while casts are left.
    fn casters(&self, g: &Game, i: usize, s: SpellType) -> Vec<UnitId> {
        let f = &self.forces[i];
        if self.made(i, None) >= f.count.unwrap_or(1) {
            return Vec::new();
        }
        g.players[self.p].units.iter().copied().filter(|&u| unit_in(f.place, u) && g.units.contains(u) && g.unit_can_cast(u, s, false)).collect()
    }

    /// (An event names the caster's type, not the caster: two units of one type that cast different
    /// spells on one turn are told apart only by having cast at all.)
    fn spell(&self, g: &mut Game, i: usize, s: SpellType, seen: &Seen) {
        let d = g.d;
        for u in self.casters(g, i, s) {
            if !g.units.contains(u) || self.made(i, None) >= self.forces[i].count.unwrap_or(1) || !g.unit_can_cast(u, s, false) {
                continue;
            }
            let label = unit_label(g, u);
            let ty = d.units[g.units[u].unit_type].base.type_.as_str();
            let name = d.spells[s].base.type_.as_str();
            // Gone: it may have died of its spell.
            let cast = seen.units.get(&u).is_none_or(|x| x.1 && !g.units[u].has_casted);
            let spells: Vec<&str> = seen.casts.iter().filter(|c| cast && c.1 == ty).map(|c| c.0.as_str()).collect();
            if spells.contains(&name) {
                self.note(g, i, "ai", label, None);
                self.make(i, None);
                continue;
            }
            if spells.is_empty() && !self.now {
                continue;
            }
            let instead = spells.first().copied().unwrap_or("nothing");
            let mut note = format!("{label} instead of {instead}");
            if d.spells[s].target.is_some() {
                let Some(&target) = g.unit_spell_targets(u, s).first() else { continue };
                note.push_str(&format!(", at {} (the first valid target)", g.spell_target_label(u, s, target)));
                g.unit_cast_at(u, s, target);
            } else {
                g.unit_cast(u, s);
            }
            self.make(i, None);
            self.note(g, i, "forced", note, None);
        }
    }

    /// The plot of a forced improvement.
    fn site(&self, g: &Game, i: usize) -> Option<PlotIdx> {
        match self.forces[i].place {
            Place::Plot(x, y) => g.map.plot_xy(x, y),
            _ => None,
        }
    }

    fn improvement(&self, g: &mut Game, i: usize, imp: ImprovementType, seen: &Seen) {
        let (d, p) = (g.d, self.p);
        let Some(q) = self.site(g, i) else { return };
        let before = builders(g, p);
        if g.map.plots[q].improvement_type == Some(imp) || builds_at(g, &before, q, imp) {
            return;
        }
        if seen.improvements.get(q.idx()) == Some(&Some(imp)) || builds_at(g, &seen.builders, q, imp) {
            self.note(g, i, "ai", String::new(), Some("sent"));
            return;
        }
        let sent = self.st().worker.get(&i).copied().filter(|&u| g.units.contains(u) && g.units[u].owner == p && build_for(g, u, q, imp).is_some());
        let (x, y) = g.map.xy(q);
        // The jobs the AI hands out this turn.
        let jobs: Vec<(UnitId, PlotIdx, BuildType)> = seen.builders.iter().copied().filter(|j| !before.contains(j)).collect();
        let area = g.map.plots[q].area;
        let u = sent.or_else(|| {
            g.players[p]
                .units
                .iter()
                .copied()
                .filter(|&u| g.units.contains(u) && (self.now || jobs.iter().any(|j| j.0 == u)))
                .filter(|&u| g.unit_plot_opt(u).is_some_and(|at| g.map.plots[at].area == area) && build_for(g, u, q, imp).is_some())
                .min_by_key(|&u| (g.plot_distance(g.units[u].x, g.units[u].y, x, y), u))
        });
        let Some(u) = u else { return };
        let (Some(build), Some(grp)) = (build_for(g, u, q, imp), g.players[p].groups.iter().copied().find(|&grp| g.groups.contains(grp) && g.groups[grp].units.contains(&u))) else { return };
        let label = unit_label(g, u);
        // (The calls of `ffh_ai::workers`.)
        let there = g.unit_plot_opt(u) == Some(q);
        if !there {
            g.group_push_mission(grp, MissionType::MISSION_MOVE_TO, x, y, MOVE_SAFE_TERRITORY, false, false, None, None, None);
        }
        if g.groups.contains(grp) && !g.groups[grp].units.is_empty() {
            g.group_push_mission(grp, MissionType::MISSION_BUILD, build.i(), -1, 0, !there, false, None, None, None);
        }
        self.st().worker.insert(i, u);
        let instead = jobs.iter().find(|j| j.0 == u).map_or("nothing".to_string(), |j| {
            let (jx, jy) = g.map.xy(j.1);
            format!("{} at {jx},{jy}", d.builds[j.2].base.type_)
        });
        self.note(g, i, "forced", format!("{label} instead of {instead}"), Some(&label));
    }

    // ------------------------------------------------------------------ research

    /// The first forced tech not known yet that can be researched.
    fn tech_due(&self, g: &Game) -> Option<(usize, TechType)> {
        let p = self.p;
        self.forces.iter().enumerate().find_map(|(i, f)| match f.what {
            What::Tech(t) if !g.team_is_has_tech(g.players[p].team, Some(t)) && in_reach(g, p, t) && (!self.direct || g.player_can_research(p, t)) => Some((i, t)),
            _ => None,
        })
    }

    /// Research after the AI has set it (`--when now`: also before).
    fn tech(&self, g: &mut Game) {
        let (d, p) = (g.d, self.p);
        let team = g.players[p].team;
        for (i, f) in self.forces.iter().enumerate() {
            if let What::Tech(t) = f.what {
                if g.team_is_has_tech(team, Some(t)) {
                    self.note(g, i, "done", "known".to_string(), Some("known"));
                }
            }
        }
        let Some((i, t)) = self.tech_due(g) else { return };
        if on_the_way(g, p, t) {
            if !self.applied(i) {
                self.note(g, i, "ai", String::new(), None);
            }
            return;
        }
        let front = g.players[p].research_queue.first().copied();
        let boundary = self.now || match self.st().head {
            Some(Some(h)) => g.team_is_has_tech(team, Some(h)) || front != Some(h),
            _ => true,
        };
        if !boundary {
            return;
        }
        let was = g.players[p].research_queue.last().map_or("nothing", |&q| d.techs[q].base.type_.as_str());
        // (A tech queued already is not pushed again: the queue is emptied first.)
        let before = (g.players[p].research_queue.clone(), g.players[p].researching_tech.clone());
        g.player_clear_research_queue(p);
        if g.player_push_research(p, t, true) {
            self.note(g, i, if self.applied(i) { "held" } else { "forced" }, format!("instead of {was}"), None);
        } else {
            // The rules took another way to it than `in_reach`, and it is closed: the AI's queue
            // stays as it was.
            let pl = &mut g.players[p];
            (pl.research_queue, pl.researching_tech) = before;
            self.note(g, i, "refused", "what it needs cannot be researched".to_string(), Some("research"));
        }
    }

    // ------------------------------------------------------------------ cities

    /// Does city `c` still owe option `i`?
    fn owed(&self, g: &Game, i: usize, c: CityId) -> bool {
        let f = &self.forces[i];
        if !city_in(g, f.place, c) || self.st().queued.contains(&(i, c)) {
            return false;
        }
        match f.what {
            What::Building(b) => g.city_num_building(c, b) == 0 && self.made(i, Some(c)) == 0,
            What::Unit(_) => self.made(i, Some(c)) < f.count.unwrap_or(1),
            What::Project(_) => self.made(i, Some(c)) == 0,
            _ => false,
        }
    }

    /// Orders that have left their queues: made, or taken off.
    fn settle_orders(&self, g: &Game) {
        let queued: Vec<(usize, CityId)> = self.st().queued.iter().copied().collect();
        for (i, c) in queued {
            let ours = g.cities.contains(c) && g.cities[c].owner == self.p;
            let order = self.forces[i].what.order();
            if ours && g.cities[c].order_queue.iter().any(|o| Some((o.order_type, o.data1)) == order) {
                continue;
            }
            self.st().queued.remove(&(i, c));
            if !ours {
                continue;
            }
            // (What was put into an order taken off stays with the item.)
            let city = &g.cities[c];
            let made = match self.forces[i].what {
                What::Building(b) => g.city_num_building(c, b) > 0,
                What::Unit(u) => city.unit_production[u] == 0,
                What::Project(j) => city.project_production[j] == 0,
                _ => false,
            };
            if made {
                self.make(i, Some(c));
            }
            self.note(g, i, if made { "done" } else { "dropped" }, city_name(g, c), None);
        }
    }

    /// `--when now`: the orders go in front of the queues at the start of the turn.
    fn orders_now(&self, g: &mut Game) {
        for c in g.players[self.p].cities.clone() {
            for i in 0..self.forces.len() {
                let what = self.forces[i].what;
                let Some((order, data)) = what.order() else { continue };
                if !g.cities.contains(c) || !self.owed(g, i, c) || ffh_ai::ext::city_locked(g, c) {
                    continue;
                }
                let was = own_order(g, c);
                if was == Some((order, data)) {
                    self.st().queued.insert((i, c));
                    self.note(g, i, "ai", city_name(g, c), None);
                } else if can_make(g, c, what) {
                    g.city_push_order(c, order, data, -1, false, false, false, false);
                    self.st().queued.insert((i, c));
                    self.note(g, i, "forced", format!("{} before {}", city_name(g, c), order_name(g, was)), None);
                } else {
                    continue;
                }
                break;
            }
        }
    }

    /// The AI has given city `c` a new order: the option takes its place.
    fn after_production(&self, g: &mut Game, c: CityId, before: Option<(OrderType, i32)>) {
        // With an order of its own queued, a process excepted, the city chose nothing.
        if before.is_some_and(|o| o.0 != OrderType::ORDER_MAINTAIN) || ffh_ai::ext::city_locked(g, c) {
            return;
        }
        let after = own_order(g, c);
        if let Some((kind, place)) = &self.find {
            // A city's first choice only: that is the one a forced option takes the place of.
            if !self.st().asked.insert(c) {
                return;
            }
            let name = order_name(g, after);
            let found = matches!((kind.as_str(), after), ("building", Some((OrderType::ORDER_CONSTRUCT, _))) | ("unit", Some((OrderType::ORDER_TRAIN, _))) | ("project", Some((OrderType::ORDER_CREATE, _))));
            if found && city_in(g, *place, c) {
                let text = format!("{kind}:{name}@city:{},{}", g.cities[c].x, g.cities[c].y);
                self.st().found.push(text);
            }
            return;
        }
        for i in 0..self.forces.len() {
            let what = self.forces[i].what;
            let Some((order, data)) = what.order() else { continue };
            if !self.owed(g, i, c) {
                continue;
            }
            if after == Some((order, data)) {
                self.st().queued.insert((i, c));
                self.note(g, i, "ai", city_name(g, c), None);
                return;
            }
            if can_make(g, c, what) {
                g.city_push_order(c, order, data, -1, false, after.is_some(), false, false);
                self.st().queued.insert((i, c));
                self.note(g, i, "forced", format!("{} instead of {}", city_name(g, c), order_name(g, after)), None);
                return;
            }
        }
    }

    /// The citizens of city `c`, with at least the forced number of specialists: first as the
    /// rules' governor places them, then, if it employs fewer, with the rest forced (the player's
    /// own specialist buttons: `City::force_specialist_count`).
    fn place_citizens(&self, g: &mut Game, c: CityId) -> bool {
        let force = self.forces.iter().enumerate().find_map(|(i, f)| match f.what {
            What::Specialist(s) if g.cities[c].owner == self.p && city_in(g, f.place, c) => Some((i, s, f.count.unwrap_or(1))),
            _ => None,
        });
        let Some((i, s, n)) = force else { return self.inner.assign_working_plots(g, c) };
        if self.st().placing {
            return self.inner.assign_working_plots(g, c);
        }
        self.st().placing = true;
        g.city_set_force_specialist_count(c, s, 0);
        g.city_assign_working_plots(c);
        let want = n.min(slots(g, c, s));
        let have = g.cities[c].specialist_count[s];
        if have < want {
            g.city_set_force_specialist_count(c, s, want);
            g.city_assign_working_plots(c);
            let name = city_name(g, c);
            self.note(g, i, "forced", format!("{name}: {want} instead of {have}"), Some(&name));
        } else if want > 0 {
            let name = city_name(g, c);
            self.note(g, i, "ai", format!("{name}: {have}"), Some(&name));
        }
        self.st().placing = false;
        true
    }

    // ------------------------------------------------------------------ `KIND:own`

    /// The AI's turn, its promotions, casts and new jobs for workers noted.
    fn find_in_turn(&self, g: &mut Game, p: PlayerId, kind: &str, place: Place) {
        let d = g.d;
        let ready: Vec<(UnitId, Vec<PromotionType>)> = if kind == "promotion" {
            g.players[p].units.iter().copied().filter(|&u| unit_in(place, u) && g.units[u].promotion_ready).map(|u| (u, promotions_open(g, u))).collect()
        } else {
            Vec::new()
        };
        let fresh: BTreeSet<UnitId> = g.players[p].units.iter().copied().filter(|&u| !g.units[u].has_casted).collect();
        let jobs = builders(g, p);
        self.lines.take();
        self.inner.play_turn(g, p);
        g.telemetry.flush();
        let mut found = Vec::new();
        for (u, open) in ready {
            if !g.units.contains(u) {
                continue;
            }
            if let Some(pr) = open.into_iter().find(|&pr| g.units[u].has_promotion[pr]) {
                found.push(format!("promotion:{}@unit:{}", d.promotions[pr].base.type_, u.0));
            }
        }
        if kind == "spell" {
            for (spell, ty) in casts(&self.lines.take(), p) {
                let caster = g.players[p].units.iter().copied().find(|&u| unit_in(place, u) && g.units[u].has_casted && fresh.contains(&u) && d.units[g.units[u].unit_type].base.type_ == ty);
                if let Some(u) = caster {
                    found.push(format!("spell:{spell}@unit:{}", u.0));
                }
            }
        }
        if kind == "improvement" {
            for (_, q, b) in builders(g, p).into_iter().filter(|j| !jobs.contains(j)) {
                if let Some(imp) = d.builds[b].improvement {
                    let (x, y) = g.map.xy(q);
                    if place == Place::Every || place == Place::Plot(x, y) {
                        found.push(format!("improvement:{}@plot:{x},{y}", d.improvements[imp].base.type_));
                    }
                }
            }
        }
        self.st().found.extend(found);
    }
}

/// Does one of `jobs` make improvement `imp` on plot `q`?
fn builds_at(g: &Game, jobs: &[(UnitId, PlotIdx, BuildType)], q: PlotIdx, imp: ImprovementType) -> bool {
    jobs.iter().any(|j| j.1 == q && g.d.builds[j.2].improvement == Some(imp))
}

impl Controller for Forced {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn play_turn(&self, g: &mut Game, p: PlayerId) {
        if p != self.p || !g.players[p].alive {
            return self.inner.play_turn(g, p);
        }
        if let Some((kind, place)) = &self.find {
            return self.find_in_turn(g, p, kind, *place);
        }
        // The rules call again within a turn while units still move.
        let turn = g.game_turn();
        let first = {
            let mut st = self.st();
            let head = g.players[p].research_queue.first().copied();
            st.head.get_or_insert(head);
            st.turn.replace(turn) != Some(turn)
        };
        if first {
            self.before_turn(g);
        }
        self.inner.play_turn(g, p);
        if first && g.players[p].alive {
            self.tech(g);
        }
    }
    fn choose_production(&self, g: &mut Game, c: CityId) {
        if g.cities[c].owner != self.p {
            return self.inner.choose_production(g, c);
        }
        self.settle_orders(g);
        let before = own_order(g, c);
        self.inner.choose_production(g, c);
        if g.cities.contains(c) && g.cities[c].owner == self.p {
            self.after_production(g, c, before);
        }
    }
    /// (Asked when research is empty between two of the player's turns.)
    fn ai_choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        let own = self.inner.ai_choose_research(g, p);
        if p != self.p {
            return own;
        }
        let Some((i, t)) = self.tech_due(g) else { return own };
        if own != Some(t) {
            let was = own.map_or("nothing", |q| g.d.techs[q].base.type_.as_str());
            self.note(g, i, if self.applied(i) { "held" } else { "forced" }, format!("instead of {was}"), None);
        }
        Some(t)
    }
    /// The promotions of a commissioned army's soldiers (docs/MUSTER.md, section 8).
    fn choose_promotion(&self, g: &Game, u: UnitId) -> Option<PromotionType> {
        let own = self.inner.choose_promotion(g, u);
        if g.units[u].owner != self.p {
            return own;
        }
        if let (Some((kind, place)), Some(pr)) = (&self.find, own) {
            if kind == "promotion" && unit_in(*place, u) {
                self.st().found.push(format!("promotion:{}@unit:{}", g.d.promotions[pr].base.type_, u.0));
            }
            return own;
        }
        for (i, f) in self.forces.iter().enumerate() {
            let What::Promotion(pr) = f.what else { continue };
            if !self.promotable(g, i, pr).contains(&u) {
                continue;
            }
            self.make(i, None);
            if own == Some(pr) {
                self.note(g, i, "ai", unit_label(g, u), None);
            } else {
                let was = own.map_or("nothing", |x| g.d.promotions[x].base.type_.as_str());
                self.note(g, i, "forced", format!("{} instead of {was}", unit_label(g, u)), None);
            }
            return Some(pr);
        }
        own
    }
    fn assign_working_plots(&self, g: &mut Game, c: CityId) -> bool {
        self.place_citizens(g, c)
    }

    // Every other question is the AI's.
    fn choose_research(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.choose_research(g, p)
    }
    fn choose_free_tech(&self, g: &Game, p: PlayerId) -> Option<TechType> {
        self.inner.choose_free_tech(g, p)
    }
    fn govern_cities(&self, g: &mut Game, p: PlayerId) {
        self.inner.govern_cities(g, p)
    }
    fn choose_city_governance(&self, g: &mut Game, p: PlayerId) {
        self.inner.choose_city_governance(g, p)
    }
    fn govern_gained_city(&self, g: &Game, c: CityId) -> bool {
        self.inner.govern_gained_city(g, c)
    }
    fn raze_conquered_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.inner.raze_conquered_city(g, p, c)
    }
    fn conquered_city_choice(&self, g: &Game, p: PlayerId, c: CityId, q: &ConqueredCityQuestion) -> ConqueredCityChoice {
        self.inner.conquered_city_choice(g, p, c, q)
    }
    fn disband_acquired_city(&self, g: &Game, p: PlayerId, c: CityId) -> bool {
        self.inner.disband_acquired_city(g, p, c)
    }
    fn choose_event(&self, g: &Game, p: PlayerId, t: &EventTriggeredData, options: &[EventType]) -> Option<EventType> {
        self.inner.choose_event(g, p, t, options)
    }
    fn choose_election(&self, g: &Game, p: PlayerId, vs: &VoteSelectionData) -> Option<usize> {
        self.inner.choose_election(g, p, vs)
    }
    fn diplo_vote(&self, g: &Game, p: PlayerId, vote: &VoteSelectionSubData, source: VoteSourceType) -> PlayerVote {
        self.inner.diplo_vote(g, p, vote, source)
    }
    fn keep_captured_unit(&self, g: &Game, p: PlayerId, unit: UnitType, plot: PlotIdx) -> bool {
        self.inner.keep_captured_unit(g, p, unit, plot)
    }
    fn accept_unit(&self, g: &Game, p: PlayerId, unit: UnitId) -> bool {
        self.inner.accept_unit(g, p, unit)
    }
    fn consider_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> bool {
        self.inner.consider_offer(g, p, from, they_give, we_give)
    }
    fn judge_offer(&self, g: &Game, p: PlayerId, from: PlayerId, they_give: &[TradeData], we_give: &[TradeData]) -> OfferVerdict {
        self.inner.judge_offer(g, p, from, they_give, we_give)
    }
    fn trade_value(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<i32> {
        self.inner.trade_value(g, p, other, item, p_gets)
    }
    fn trade_refusal(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData) -> Option<String> {
        self.inner.trade_refusal(g, p, other, item)
    }
    fn trade_note(&self, g: &Game, p: PlayerId, other: PlayerId, item: &TradeData, p_gets: bool) -> Option<String> {
        self.inner.trade_note(g, p, other, item, p_gets)
    }
    fn attitude(&self, g: &Game, p: PlayerId, towards: PlayerId) -> AttitudeType {
        self.inner.attitude(g, p, towards)
    }
    fn take_control(&self, g: &Game, p: PlayerId, new: PlayerId) -> bool {
        self.inner.take_control(g, p, new)
    }
    fn update_automated_group(&self, g: &mut Game, grp: GroupId) -> bool {
        self.inner.update_automated_group(g, grp)
    }
    fn crusade_pledge(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId) -> Option<ffh_core::crusade::Pledge> {
        self.inner.crusade_pledge(g, p, c)
    }
    fn crusade_draft_pick(&self, g: &Game, p: PlayerId, c: ffh_core::crusade::CrusadeId, budget: i32, offered: &[(CityId, i32)]) -> Option<CityId> {
        self.inner.crusade_draft_pick(g, p, c, budget, offered)
    }
    fn consider_loan(&self, g: &Game, p: PlayerId, proposal: &ffh_core::crusade::loan::LoanProposal) -> ffh_core::crusade::loan::LoanAnswer {
        self.inner.consider_loan(g, p, proposal)
    }
    fn choose_loan_units(&self, g: &Game, p: PlayerId, terms: &ffh_core::crusade::loan::LoanTerms) -> Vec<UnitId> {
        self.inner.choose_loan_units(g, p, terms)
    }
    fn choose_lair_outcome(&self, g: &Game, p: PlayerId, u: UnitId, tier: ffh_core::ffh::lairs::LairTier, options: &[ffh_core::ffh::lairs::LairOutcome]) -> usize {
        self.inner.choose_lair_outcome(g, p, u, tier, options)
    }
    fn choose_free_promotion(&self, g: &Game, p: PlayerId, u: UnitId, options: &[PromotionType]) -> Option<PromotionType> {
        self.inner.choose_free_promotion(g, p, u, options)
    }
    fn choose_free_bonus(&self, g: &Game, p: PlayerId, c: CityId, b: BuildingType, options: &[BonusType]) -> Option<BonusType> {
        self.inner.choose_free_bonus(g, p, c, b, options)
    }
    fn choose_specialty(&self, g: &Game, c: CityId) -> Option<usize> {
        self.inner.choose_specialty(g, c)
    }
    fn hook(&self, g: &mut Game, h: AiHook) {
        self.inner.hook(g, h)
    }
}

// ---------------------------------------------------------------------------------------------
// Playing a branch
// ---------------------------------------------------------------------------------------------

/// The position both branches start from, and how the options are forced.
struct Fork<'a> {
    file: &'a str,
    bytes: Vec<u8>,
    reseed: Option<u64>,
    /// Techs given at the fork, in both branches.
    grants: Vec<TechType>,
    p: PlayerId,
    turns: i32,
    now: bool,
    direct: bool,
}

impl Fork<'_> {
    fn game(&self) -> Game {
        let mut g = branch::resume_save("ffh force", self.file, &self.bytes, self.reseed);
        let team = g.players[self.p].team;
        for &t in &self.grants {
            // (Not the first to discover it: no free unit, tech or religion.)
            g.team_set_has_tech(team, t, true, Some(self.p), false, false);
        }
        g
    }
}

/// The game after a turn.
struct Row {
    turn: i32,
    checksum: u32,
    values: Vec<(String, Val)>,
}

fn row(g: &Game, p: PlayerId) -> Row {
    Row { turn: g.game_turn(), checksum: g.calculate_sync_checksum() as u32, values: branch::facts(g, &Watch::Player(p), &[]) }
}

struct Branch {
    g: Game,
    rows: Vec<Row>,
    forced: Arc<Forced>,
}

/// One turn more; false once the game is over.
fn play_on(g: &mut Game) -> bool {
    if g.game_state != GameStateType::GAMESTATE_ON {
        return false;
    }
    run::play(g, &run::RunConfig { turns: 1, ..run::RunConfig::default() }, |_, _| {});
    true
}

fn play(fork: &Fork, choices: &[String]) -> Branch {
    let mut g = fork.game();
    let forces: Vec<Force> = choices.iter().map(|c| parse_force(g.d, c).unwrap_or_else(|e| fail(e))).collect();
    let forced = Arc::new(Forced::new(g.controllers[fork.p].clone(), fork.p, forces, fork.now, fork.direct));
    // Without a choice the player keeps the AI itself: that branch is `ffh resume`.
    if !choices.is_empty() {
        g.controllers[fork.p] = forced.clone();
    }
    let mut rows = vec![row(&g, fork.p)];
    for _ in 0..fork.turns {
        if !play_on(&mut g) {
            break;
        }
        rows.push(row(&g, fork.p));
    }
    forced.settle_orders(&g);
    g.telemetry.flush();
    Branch { g, rows, forced }
}

/// The AI's decisions of `kind` in the first turn it makes one, at most `turns` ahead: the turn
/// they were made in, and the decisions (empty: none was made).
fn decisions(fork: &Fork, kind: &str, turns: i32) -> (i32, Vec<LogKind>) {
    let mut g = fork.game();
    let who = log_name(&g, fork.p);
    decision_log::enable();
    decision_log::reset();
    let mut out = Vec::new();
    let mut turn = g.game_turn();
    for _ in 0..turns {
        if !play_on(&mut g) {
            break;
        }
        turn = g.game_turn();
        out = logged(&decision_log::json().unwrap_or_default(), kind, &who);
        if !out.is_empty() {
            break;
        }
    }
    decision_log::reset();
    decision_log::disable();
    (turn, out)
}

/// `KIND:own[@PLACE]`: the AI's own next pick, as choices.
fn own_choices(fork: &Fork, text: &str) -> Vec<String> {
    let spec = parse_spec(text).unwrap_or_else(|e| fail(e));
    let (kind, place) = (spec.kind, spec.place);
    let picks = |ks: Vec<LogKind>| -> Vec<String> { ks.into_iter().flat_map(|k| k.options).filter(|o| o.picked > 0).map(|o| format!("{kind}:{}", o.name)).collect() };
    match kind {
        "civic" | "religion" => picks(decisions(fork, kind, LOOK_AHEAD).1),
        "tech" => {
            // The goal it is heading for, else the first it chooses.
            let g = fork.game();
            match g.players[fork.p].research_queue.last() {
                Some(&t) => vec![format!("tech:{}", g.d.techs[t].base.type_)],
                None => picks(decisions(fork, kind, LOOK_AHEAD).1).into_iter().take(1).collect(),
            }
        }
        "specialist" => {
            // The type a city of the place employs most of once its citizens are placed.
            let mut g = fork.game();
            play_on(&mut g);
            let best = g.players[fork.p]
                .cities
                .iter()
                .filter(|&&c| city_in(&g, place, c))
                .flat_map(|&c| g.d.specialists.keys().map(move |s| (c, s)))
                .map(|(c, s)| (g.cities[c].specialist_count[s], std::cmp::Reverse(c), std::cmp::Reverse(s)))
                .filter(|x| x.0 > 0)
                .max();
            best.map(|(_, c, s)| format!("specialist:{}@city:{},{}", g.d.specialists[s.0].base.type_, g.cities[c.0].x, g.cities[c.0].y)).into_iter().collect()
        }
        _ => {
            let mut g = fork.game();
            let mut finder = Forced::new(g.controllers[fork.p].clone(), fork.p, Vec::new(), false, false);
            // (Improvements have no default place: every plot.)
            finder.find = Some((kind.to_string(), place));
            let finder = Arc::new(finder);
            if kind == "spell" {
                g.telemetry = Telemetry::new(Some(Box::new(finder.lines.clone())));
            }
            g.controllers[fork.p] = finder.clone();
            for _ in 0..LOOK_AHEAD {
                if !play_on(&mut g) || !finder.st().found.is_empty() {
                    break;
                }
            }
            let first = finder.st().found.first().cloned();
            first.into_iter().collect()
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The report
// ---------------------------------------------------------------------------------------------

fn values_json(values: &[(String, Val)]) -> String {
    let v: Vec<String> = values.iter().map(|(k, v)| format!("{}: {}", json_str(k), v.json())).collect();
    format!("{{{}}}", v.join(", "))
}

fn opt_json(t: Option<i32>) -> String {
    t.map_or_else(|| "null".to_string(), |t| t.to_string())
}

/// What of `f` stands now, as a number: held or known (1), or how many.
fn in_effect(g: &Game, p: PlayerId, f: &Force, cast: i32) -> i32 {
    let pl = &g.players[p];
    let cities = || pl.cities.iter().copied().filter(move |&c| city_in(g, f.place, c));
    match f.what {
        What::Civic(c) => i32::from(g.player_is_civic(p, c)),
        What::Religion(r) => i32::from(g.player_get_state_religion(p) == Some(r)),
        What::Tech(t) => i32::from(g.team_is_has_tech(pl.team, Some(t))),
        What::Building(b) => cities().filter(|&c| g.city_num_building(c, b) > 0).count() as i32,
        What::Unit(u) => pl.units.iter().filter(|&&x| g.units[x].unit_type == u).count() as i32,
        What::Project(j) => g.teams[pl.team].project_count[j],
        What::Promotion(pr) => pl.units.iter().filter(|&&u| unit_in(f.place, u) && g.units[u].has_promotion[pr]).count() as i32,
        What::Spell(_) => cast,
        What::Improvement(imp) => match f.place {
            Place::Plot(x, y) => i32::from(g.map.plot_xy(x, y).is_some_and(|q| g.map.plots[q].improvement_type == Some(imp))),
            _ => 0,
        },
        What::Specialist(s) => cities().map(|c| g.cities[c].specialist_count[s]).sum(),
    }
}

/// One line per option: when it was applied, by whom, what stands, or why it never was.
struct Outcome {
    choice: String,
    applied: Option<i32>,
    by: &'static str,
    in_effect: i32,
    reason: Option<String>,
}

fn outcomes(b: &Branch, p: PlayerId) -> Vec<Outcome> {
    let st = b.forced.st();
    b.forced
        .forces
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let first = st.events.iter().find(|e| e.force == i && e.applies());
            let cast = st.made.get(&(i, None)).copied().unwrap_or(0);
            let reason = first.is_none().then(|| {
                if let Some(e) = st.events.iter().find(|e| e.force == i && e.act == "refused") {
                    return format!("the rules refused it: {}", e.note);
                }
                refusal(&b.g, p, f).map_or_else(
                    || "legal at the end, but the AI came to no decision of this kind that it could replace (--when now does not wait for one)".to_string(),
                    |r| format!("not legal at the end: {r}"),
                )
            });
            Outcome { choice: f.text.clone(), applied: first.map(|e| e.turn), by: first.map_or("", |e| e.act), in_effect: in_effect(&b.g, p, f, cast), reason }
        })
        .collect()
}

/// The branch as JSON lines: its turns (`--per-turn`) and its summary.
fn print_json(fork: &Fork, b: &Branch, per_turn: bool, side: Option<&str>) {
    let side = side.map_or(String::new(), |s| format!("\"branch\": {}, ", json_str(s)));
    if per_turn {
        for r in &b.rows {
            println!("{{{side}\"turn\": {}, \"checksum\": \"{:08x}\", \"values\": {}}}", r.turn, r.checksum, values_json(&r.values));
        }
    }
    let choices: Vec<String> = outcomes(b, fork.p)
        .iter()
        .map(|o| {
            format!(
                "{{\"choice\": {}, \"applied\": {}, \"by\": {}, \"in_effect\": {}, \"reason\": {}}}",
                json_str(&o.choice),
                opt_json(o.applied),
                json_str(o.by),
                o.in_effect,
                o.reason.as_ref().map_or_else(|| "null".to_string(), |r| json_str(r))
            )
        })
        .collect();
    let st = b.forced.st();
    let events: Vec<String> = st.events.iter().map(|e| format!("{{\"turn\": {}, \"choice\": {}, \"act\": {}, \"note\": {}}}", e.turn, json_str(&b.forced.forces[e.force].text), json_str(e.act), json_str(&e.note))).collect();
    let (first, last) = (&b.rows[0], &b.rows[b.rows.len() - 1]);
    println!(
        "{{{side}\"turn\": {}, \"fork_turn\": {}, \"reseed\": {}, \"checksum\": \"{:08x}\", \"game_on\": {}, \"player\": {}, \"civ\": {}, \"when\": {}, \"choices\": [{}], \"interventions\": {}, \"first_intervention\": {}, \"events\": [{}], \"values\": {}}}",
        last.turn,
        first.turn,
        fork.reseed.map_or_else(|| "null".to_string(), |k| k.to_string()),
        last.checksum,
        b.g.game_state == GameStateType::GAMESTATE_ON,
        fork.p.0,
        json_str(&branch::civ_name(&b.g, fork.p)),
        json_str(if fork.now { "now" } else { "decision" }),
        choices.join(", "),
        st.interventions,
        opt_json(st.first),
        events.join(", "),
        values_json(&last.values)
    );
}

fn print_choices(fork: &Fork, b: &Branch) {
    for o in outcomes(b, fork.p) {
        let by = match o.by {
            "ai" => "the AI's own pick",
            "held" => "in effect already, held against the AI's pick",
            _ => "forced",
        };
        match (o.applied, o.reason) {
            (Some(t), _) => println!("{}: turn {t}, {by}; stands at the end: {}", o.choice, o.in_effect),
            (None, Some(r)) => println!("{}: never applied; {r}", o.choice),
            (None, None) => println!("{}: never applied", o.choice),
        }
    }
    let st = b.forced.st();
    for e in &st.events {
        println!("  t{} {} {}{}", e.turn, b.forced.forces[e.force].text, e.act, if e.note.is_empty() { String::new() } else { format!(": {}", e.note) });
    }
    println!("{} interventions{}", st.interventions, st.first.map_or(String::new(), |t| format!(", the first on turn {t}")));
}

/// The first turn whose checksum differs between two branches (one that ended early differs there).
fn first_difference(a: &[Row], b: &[Row]) -> Option<i32> {
    let n = a.len().min(b.len());
    if let Some(k) = (0..n).find(|&k| a[k].checksum != b[k].checksum) {
        return Some(a[k].turn);
    }
    (a.len() != b.len()).then(|| a.get(n).or(b.get(n)).map_or(0, |r| r.turn))
}

fn print_pair(own: &Branch, forced: &Branch, summary: bool) {
    let differs = first_difference(&own.rows, &forced.rows);
    let first = forced.forced.st().first;
    // (The row of turn T is taken once turn T is under way or played, so an intervention on turn T
    // shows in the row of turn T at the earliest.)
    let sound = differs.is_none_or(|t| first.is_some_and(|f| t >= f));
    if summary {
        println!("{{\"pair\": true, \"first_difference\": {}, \"first_intervention\": {}, \"sound\": {sound}}}", opt_json(differs), opt_json(first));
        return;
    }
    let (a, b) = (&own.rows[own.rows.len() - 1], &forced.rows[forced.rows.len() - 1]);
    println!("\n{:<14} {:>10} {:>10} {:>10}", "", "unforced", "forced", "difference");
    for ((k, x), (_, y)) in a.values.iter().zip(&b.values) {
        match (x, y) {
            (Val::Num(x), Val::Num(y)) => println!("{k:<14} {x:>10} {y:>10} {:>+10}", y - x),
            _ => println!("{k:<14} {:>10} {:>10}", x.json(), y.json()),
        }
    }
    match differs {
        None => println!("the branches are the same game, checksum for checksum"),
        Some(t) => println!("the branches part on turn {t}"),
    }
    if !sound {
        println!("WRONG: they part before anything was forced");
    }
}

fn print_decisions(kind: &str, turn: i32, ks: &[LogKind], summary: bool) {
    for k in ks {
        let mut options: Vec<&LogOption> = k.options.iter().collect();
        options.sort_by(|a, b| (b.valued > 0).cmp(&(a.valued > 0)).then(b.mean.total_cmp(&a.mean)).then(a.name.cmp(&b.name)));
        if summary {
            let list: Vec<String> = options
                .iter()
                .map(|o| {
                    let (value, min, max) = if o.valued > 0 { (format!("{:.1}", o.mean), o.min.to_string(), o.max.to_string()) } else { ("null".to_string(), "null".to_string(), "null".to_string()) };
                    let barred: Vec<String> = o.barred.iter().map(|b| json_str(b)).collect();
                    format!("{{\"name\": {}, \"value\": {value}, \"min\": {min}, \"max\": {max}, \"legal\": {}, \"picked\": {}, \"barred\": [{}]}}", json_str(&o.name), o.legal, o.picked, barred.join(", "))
                })
                .collect();
            let rules: Vec<String> = k.rules.iter().map(|(r, n)| format!("{}: {n}", json_str(r))).collect();
            println!("{{\"turn\": {turn}, \"kind\": {}, \"slot\": {}, \"decisions\": {}, \"rules\": {{{}}}, \"options\": [{}]}}", json_str(kind), json_str(&k.slot), k.decisions, rules.join(", "), list.join(", "));
            continue;
        }
        let rules: Vec<String> = k.rules.iter().map(|(r, n)| if *n > 1 { format!("{r} x{n}") } else { r.clone() }).collect();
        println!("{kind}{}{}: {} decision{} on turn {turn} ({})", if k.slot.is_empty() { "" } else { "/" }, k.slot, k.decisions, if k.decisions == 1 { "" } else { "s" }, rules.join(", "));
        for o in options {
            let value = if o.valued == 0 {
                "no value".to_string()
            } else if o.min == o.max {
                o.min.to_string()
            } else {
                format!("{}..{}", o.min, o.max)
            };
            let picked = if o.picked > 0 { format!("  <- the AI's pick{}", if o.picked > 1 { format!(" x{}", o.picked) } else { String::new() }) } else { String::new() };
            let barred = if o.barred.is_empty() { String::new() } else { format!("  (kept out: {})", o.barred.join(", ")) };
            println!("  {value:>12}  {}{barred}{picked}", o.name);
        }
    }
}

/// `--status`: one JSON line about the player, for scripts looking for a fork.
fn print_status(g: &Game, p: Option<PlayerId>, choices: &[String]) {
    let Some(p) = p else {
        println!("{{\"turn\": {}, \"player\": null, \"alive\": false, \"choices\": []}}", g.game_turn());
        return;
    };
    let pl = &g.players[p];
    let civics: Vec<String> = pl.civics.iter().flatten().map(|&c| json_str(&g.d.civics[c].base.type_)).collect();
    let list: Vec<String> = choices
        .iter()
        .map(|c| {
            let f = parse_force(g.d, c).unwrap_or_else(|e| fail(e));
            let no = if pl.alive { refusal(g, p, &f) } else { Some("dead".to_string()) };
            format!("{{\"choice\": {}, \"legal\": {}, \"in_effect\": {}, \"reason\": {}}}", json_str(c), no.is_none(), in_effect(g, p, &f, 0), no.map_or_else(|| "null".to_string(), |r| json_str(&r)))
        })
        .collect();
    println!(
        "{{\"turn\": {}, \"player\": {}, \"civ\": {}, \"alive\": {}, \"cities\": {}, \"civics\": [{}], \"religion\": {}, \"choices\": [{}]}}",
        g.game_turn(),
        p.0,
        json_str(&branch::civ_name(g, p)),
        pl.alive,
        pl.cities.len(),
        civics.join(", "),
        g.player_get_state_religion(p).map_or_else(|| "null".to_string(), |r| json_str(&g.d.religions[r].base.type_)),
        list.join(", ")
    );
}

const USAGE: &str = "usage: ffh force SAVE --player P|CIVILIZATION_X --choice KIND:TYPE[@PLACE][*N][,..] --turns N [--reseed K] [--when decision|now] [--direct] [--grant-tech TECH_X].. [--pair] [--summary [--per-turn]]
       ffh force SAVE --player P --list KIND [--turns N] [--reseed K] [--grant-tech TECH_X].. [--summary]
       ffh force SAVE --player P --status [--choice ..] [--grant-tech TECH_X]..
KIND: civic tech building unit project religion promotion spell improvement specialist; TYPE `own`: the AI's own next pick
PLACE: every capital city:X,Y unit:ID plot:X,Y";

/// The player `--player` names: a number, or a civilization (the first alive that is one).
fn find_player(g: &Game, name: &str) -> Option<PlayerId> {
    if let Ok(n) = name.parse::<usize>() {
        return (n < g.players.len()).then(|| PlayerId(n as u8));
    }
    let civ = g.d.ty::<CivilizationType>(name).or_else(|| g.d.ty::<CivilizationType>(&format!("CIVILIZATION_{name}"))).unwrap_or_else(|| fail(format!("--player {name}: a player's number or a civilization")));
    let theirs: Vec<PlayerId> = g.player_ids().filter(|&p| g.player_get_civilization_type(p) == Some(civ) && !g.player_is_crusade_host(p)).collect();
    theirs.iter().copied().find(|&p| g.players[p].alive).or(theirs.first().copied())
}

/// `ffh force SAVE ..` (see the module docs).
pub fn cmd_force(args: &[String]) {
    let file = args.first().filter(|a| !a.starts_with("--")).unwrap_or_else(|| fail(USAGE));
    let mut player: Option<String> = None;
    let mut choices: Vec<String> = Vec::new();
    let mut turns: Option<i32> = None;
    let mut reseed: Option<u64> = None;
    let mut list: Option<String> = None;
    let mut grants: Vec<TechType> = Vec::new();
    let (mut now, mut direct, mut pair, mut summary, mut per_turn, mut status) = (false, false, false, false, false, false);
    let d = ffh_data::global();
    let mut i = 1;
    while i < args.len() {
        let flag = match args[i].as_str() {
            "--direct" => Some(&mut direct),
            "--pair" => Some(&mut pair),
            "--summary" => Some(&mut summary),
            "--per-turn" => Some(&mut per_turn),
            "--status" => Some(&mut status),
            _ => None,
        };
        if let Some(f) = flag {
            *f = true;
            i += 1;
            continue;
        }
        let val = args.get(i + 1).cloned().unwrap_or_else(|| fail(format!("{}: a value\n{USAGE}", args[i])));
        match args[i].as_str() {
            "--player" => player = Some(val),
            "--choice" => choices.push(val),
            "--turns" => turns = Some(val.parse().ok().filter(|&n: &i32| n > 0).unwrap_or_else(|| fail("--turns N"))),
            "--reseed" => reseed = Some(val.parse().unwrap_or_else(|_| fail("--reseed K: a non-negative integer"))),
            "--list" => list = Some(val).filter(|k| KINDS.contains(&k.as_str())).or_else(|| fail(format!("--list KIND: one of {}", KINDS.join(", ")))),
            "--grant-tech" => grants.extend(val.split(',').map(|t| d.ty::<TechType>(t).or_else(|| d.ty::<TechType>(&format!("TECH_{t}"))).unwrap_or_else(|| fail(format!("--grant-tech {t}: no such tech"))))),
            "--when" => {
                now = match val.as_str() {
                    "now" => true,
                    "decision" => false,
                    _ => fail("--when decision|now"),
                }
            }
            o => fail(format!("ffh force: unknown option {o}\n{USAGE}")),
        }
        i += 2;
    }
    let player = player.unwrap_or_else(|| fail(format!("ffh force: --player P is required\n{USAGE}")));
    let choices = split_choices(&choices);
    let bytes = branch::read_save("ffh force", file);
    let p = find_player(&branch::resume_save("ffh force", file, &bytes, reseed), &player);
    let mut fork = Fork { file, bytes, reseed, grants, p: p.unwrap_or(PlayerId(0)), turns: turns.unwrap_or(30), now, direct };
    if status {
        // (Without the player there is nobody to grant a tech to.)
        if p.is_none() {
            fork.grants.clear();
        }
        print_status(&fork.game(), p, &choices);
        return;
    }
    let p = p.unwrap_or_else(|| fail(format!("ffh force {file}: --player {player} is not in the game")));
    if !fork.game().players[p].alive {
        fail(format!("ffh force {file}: --player {player} is dead"));
    }
    if let Some(kind) = list {
        let (turn, ks) = decisions(&fork, &kind, turns.unwrap_or(LOOK_AHEAD));
        if ks.is_empty() {
            fail(format!("ffh force {file}: the AI made no {kind} decision up to turn {turn}"));
        }
        print_decisions(&kind, turn, &ks, summary);
        return;
    }
    // `own` becomes what the AI picks; every option is checked before anything is played.
    let choices: Vec<String> = choices
        .iter()
        .flat_map(|c| {
            if parse_spec(c).unwrap_or_else(|e| fail(e)).name != "own" {
                return vec![c.clone()];
            }
            let own = own_choices(&fork, c);
            if own.is_empty() {
                fail(format!("ffh force {file}: {c}: the AI made no such pick in {LOOK_AHEAD} turns"));
            }
            own
        })
        .collect();
    for c in &choices {
        parse_force(d, c).unwrap_or_else(|e| fail(e));
    }
    let own = (pair || choices.is_empty()).then(|| play(&fork, &[]));
    let forced = (!choices.is_empty()).then(|| play(&fork, &choices));
    let side = |s: &'static str| pair.then_some(s);
    if summary {
        if let Some(b) = &own {
            print_json(&fork, b, per_turn, side("unforced"));
        }
        if let Some(b) = &forced {
            print_json(&fork, b, per_turn, side("forced"));
        }
    } else {
        // Turn by turn: the forced branch (the unforced one when it is alone).
        if let Some(b) = forced.as_ref().or(own.as_ref()) {
            let value = |r: &Row, k: &str| r.values.iter().find(|v| v.0 == k).map_or("-".to_string(), |v| v.1.json());
            const SHOWN: [&str; 9] = ["prod", "research", "beakers", "pop", "gold_rate", "gold", "power", "cities", "score"];
            println!("{:>5}  {}", "turn", SHOWN.map(|k| format!("{k:>9}")).join(" "));
            for r in &b.rows {
                println!("{:>5}  {}", r.turn, SHOWN.map(|k| format!("{:>9}", value(r, k))).join(" "));
            }
        }
        if let Some(b) = &forced {
            print_choices(&fork, b);
        }
    }
    if let (Some(a), Some(b), true) = (&own, &forced, pair) {
        print_pair(a, b, summary);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn choices_split_at_commas_but_not_inside_coordinates() {
        let got = split_choices(&strings(&["building:FORGE@city:5,7, civic:GUILDS", "improvement:MINE@plot:1,2"]));
        assert_eq!(got, strings(&["building:FORGE@city:5,7", "civic:GUILDS", "improvement:MINE@plot:1,2"]));
    }

    #[test]
    fn specs_name_an_option_a_place_and_a_count() {
        let d = ffh_data::global();
        let f = |t: &str| parse_force(d, t);
        assert!(f("civic:CIVIC_GUILDS").is_ok_and(|x| x.what == What::Civic(d.t("CIVIC_GUILDS")) && x.place == Place::Every));
        assert!(f("civic:GUILDS").is_ok_and(|x| x.what == What::Civic(d.t("CIVIC_GUILDS"))));
        assert!(f("unit:UNIT_WARRIOR*3").is_ok_and(|x| x.place == Place::Capital && x.count == Some(3)));
        assert!(f("specialist:SPECIALIST_PRIEST@city:4,9*max").is_ok_and(|x| x.place == Place::City(4, 9) && x.count == Some(i32::MAX)));
        assert!(f("improvement:BUILD_FARM@plot:4,9").is_ok_and(|x| x.what == What::Improvement(d.t("IMPROVEMENT_FARM"))));
        for bad in ["civic", "civics:CIVIC_GUILDS", "civic:TECH_MINING", "civic:CIVIC_GUILDS@capital", "improvement:IMPROVEMENT_FARM", "unit:UNIT_WARRIOR*0", "spell:SPELL_HASTE@capital", "tech:TECH_MINING@every*2"] {
            assert!(f(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_tech_is_on_the_way_behind_its_prerequisites_only() {
        let d = ffh_data::global();
        let (t, a) = d.techs.keys().find_map(|t| d.techs[t].prereq_and_techs.first().map(|&a| (t, a))).expect("a tech with a prerequisite");
        assert!(ancestors(d, t).contains(&a));
        assert!(!ancestors(d, a).contains(&t));
        assert!(!ancestors(d, t).contains(&t));
    }

    /// A small game some turns in, as a fork for player 0.
    fn fork(turns: i32) -> Fork<'static> {
        let cfg = run::RunConfig { seed: 7, turns: 30, ..run::RunConfig::default() };
        let (mut g, _) = run::new_game(&cfg);
        run::play(&mut g, &cfg, |_, _| {});
        while !g.at_turn_boundary() {
            g.update();
        }
        let p = g.civ_player_ids().find(|&p| g.players[p].alive && !g.players[p].cities.is_empty()).expect("a civilization with a city");
        Fork { file: "test", bytes: g.save(), reseed: Some(1), grants: Vec::new(), p, turns, now: false, direct: false }
    }

    /// Forcing what the AI picks itself plays the same game, whatever the seed: up to the first
    /// time the AI would have left the option, every checksum is the unforced game's. And it is the
    /// AI that takes the option first: an instrument that took every pick for another one, and put
    /// it in place by itself, would part from the game only after an intervention and pass the
    /// first test. (Not asked of the kinds whose `own` pick can be forced before the AI comes to it:
    /// the citizens of a city are placed several times a turn, a worker may get a road first.)
    #[test]
    fn the_ais_own_pick_changes_nothing() {
        let fork = fork(12);
        let own = play(&fork, &[]);
        let mut checked = Vec::new();
        for kind in KINDS {
            let choices = own_choices(&fork, &format!("{kind}:own"));
            if choices.is_empty() {
                continue; // it made no pick of this kind
            }
            let forced = play(&fork, &choices);
            let first = forced.forced.st().first;
            let differs = first_difference(&own.rows, &forced.rows);
            assert!(differs.is_none_or(|t| first.is_some_and(|f| t >= f)), "{choices:?}: the games part on turn {differs:?}, the first intervention is on {first:?}");
            if ["civic", "religion", "building", "unit", "project"].contains(&kind) {
                for o in outcomes(&forced, fork.p) {
                    // (`own` looks further ahead than the branch is played: it may not have come up.)
                    assert!(o.applied.is_none() || o.by == "ai", "{}: {} on turn {:?}", o.choice, o.by, o.applied);
                }
            }
            checked.push(kind);
        }
        for kind in ["civic", "tech"] {
            assert!(checked.contains(&kind), "checked only {checked:?}");
        }
    }

    /// `--when now`: another tech than the AI's is researched from the first turn on.
    #[test]
    fn a_tech_forced_now_is_researched() {
        let mut fork = fork(1);
        fork.now = true;
        let g = fork.game();
        let p = fork.p;
        let t = g.d.techs.keys().find(|&t| g.player_can_research(p, t) && !g.players[p].research_queue.contains(&t)).expect("a tech it does not research");
        let b = play(&fork, &[format!("tech:{}", g.d.techs[t].base.type_)]);
        assert!(on_the_way(&b.g, p, t) || b.g.team_is_has_tech(b.g.players[p].team, Some(t)));
        // (The save is the end of its turn: the next one is the first played.)
        assert_eq!(b.forced.st().first, Some(b.rows[1].turn));
    }
}
