//! Decision log: what every choice of the AI compared, term by term (docs/AUDIT.md, "Decision
//! log"). An instrument: it reads and counts, never draws from the game RNG, and play is
//! identical with it on or off.
//!
//! Off (one thread-local read per call) unless `FFH_DECISIONS_FILE=path` is set or a tool calls
//! [`enable`]. The counts are kept per thread, like the game that thread plays, and written as
//! one JSON file by [`flush`] at the end of the run.
//!
//! How a chooser records one decision:
//! ```text
//! begin(g, p, kind, slot);                 // the options follow
//! for each option {
//!     open(kind);                          // its value function names its addends: term(..)
//!     let v = value(..);
//!     option(kind, slot, name, v, rate, barred);
//! }
//! pick(g, p, kind, slot, name, rule);      // or close(kind, slot, rule): nothing chosen
//! ```
//! A chooser asked as a query begins a decision that nothing commits: the next `begin` of the
//! kind and slot replaces it, so only real choices are counted.
//!
//! - A **term** is what one named line of the value function adds; a factor is logged as what it
//!   changed. The value less its terms is logged as [`OTHER`]. Terms carry their kind, so a value
//!   function called inside another kind's (a spell's worth of a building) adds nothing to it;
//!   one called for something else of the same kind is wrapped in [`aside`].
//! - The **score** is the value at its [`Rate`] (per turn of research, of building).
//! - A **barred** option is legal, but a rule of the chooser keeps it out of the comparison.
//! - A term is **decisive** when, taken out of every option, another option would have won.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use ffh_core::game::Game;
use ffh_core::governor::{food_value, non_food_value, production_value, Assignment, GovernorInput};
use ffh_core::ids::*;
use ffh_core::telemetry::{push_json_str, Obj};
use ffh_data::*;

/// The term that holds what the named terms leave of a value.
pub const OTHER: &str = "other";
/// The option "do nothing", for a chooser that acts only above a floor. It wins ties.
pub const NOTHING: &str = "(nothing)";
/// A citizen who works a tile, among the specialist jobs.
pub const WORK_TILE: &str = "(work a tile)";

/// Different values kept per option: enough to tell a value that never changes.
const DISTINCT: usize = 8;
/// Whole decisions kept per civilization, leader, and kind (the last ones).
const SAMPLES: usize = 3;
/// Options written of a kept decision (the best ones).
const SAMPLE_OPTIONS: usize = 8;

type Name = &'static str;
type Terms = Vec<(Name, i64)>;

/// How a value becomes the score the chooser compares.
#[derive(Copy, Clone, Debug)]
pub struct Rate {
    square: bool,
    num: i64,
    den: i64,
}

impl Rate {
    /// The score is the value.
    pub const ONE: Rate = Rate { square: false, num: 1, den: 1 };

    /// `value * num / den`.
    pub fn per(num: impl Into<i64>, den: impl Into<i64>) -> Rate {
        Rate { square: false, num: num.into(), den: den.into() }
    }

    /// `value * value / 100 * num / den`.
    pub fn square(num: impl Into<i64>, den: impl Into<i64>) -> Rate {
        Rate { square: true, num: num.into(), den: den.into() }
    }

    fn score(self, value: i64) -> i64 {
        let v = i128::from(value);
        let v = if self.square { v.max(0) * v.max(0) / 100 } else { v };
        let s = v * i128::from(self.num) / i128::from(self.den.max(1));
        s.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
    }
}

/// Names the addends of a running total: each [`Steps::at`] logs what the total gained since the
/// last one.
pub struct Steps {
    kind: Name,
    last: i64,
}

impl Steps {
    /// A total that starts at `start`.
    pub fn new(kind: &'static str, start: impl Into<i64>) -> Steps {
        Steps { kind, last: start.into() }
    }

    pub fn at(&mut self, name: &'static str, total: impl Into<i64>) {
        let total = total.into();
        if total != self.last {
            term(self.kind, name, total - self.last);
            self.last = total;
        }
    }

    /// The total is `total` by addends that were named elsewhere.
    pub fn skip(&mut self, total: impl Into<i64>) {
        self.last = total.into();
    }
}

/// One option being valued.
struct Open {
    kind: Name,
    terms: Terms,
}

/// One option of a decision.
struct Opt {
    name: Name,
    value: i64,
    score: i64,
    rate: Rate,
    /// Why the chooser leaves it out of the comparison (empty: it competes).
    barred: Name,
    /// False: legal, but the chooser put no value on it.
    valued: bool,
    terms: Terms,
}

impl Opt {
    fn competes(&self) -> bool {
        self.valued && self.barred.is_empty()
    }

    fn term(&self, name: Name) -> i64 {
        self.terms.iter().find(|t| t.0 == name).map_or(0, |t| t.1)
    }

    fn score_without(&self, name: Name) -> i64 {
        self.rate.score(self.value - self.term(name))
    }
}

/// A decision whose options are being compared.
struct Pending {
    who: Who,
    kind: Name,
    slot: Name,
    turn: i32,
    opts: Vec<Opt>,
    /// Terms named before their option was valued: option, term, value ([`ahead`]).
    ahead: Vec<(Name, Name, i64)>,
}

/// Who decides: the civilization and leader types.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Who {
    civ: Name,
    leader: Name,
}

fn who(g: &Game, p: PlayerId) -> Who {
    let d: &'static GameData = g.d;
    Who {
        civ: g.player_get_civilization_type(p).map_or("?", |c| d.civilizations[c].base.type_.as_str()),
        leader: g.player_get_leader_type(p).map_or("?", |l| d.leader_heads[l].base.type_.as_str()),
    }
}

/// Counts of one option.
#[derive(Default)]
struct OptionStats {
    legal: u64,
    picked: u64,
    /// Picked without winning a comparison of values.
    forced: u64,
    unvalued: u64,
    barred: BTreeMap<Name, u64>,
    valued: u64,
    min: i64,
    max: i64,
    sum: i128,
    le0: u64,
    distinct: Vec<i64>,
    /// Decisions it lost to a pick on value, and by how much score in all.
    lost: u64,
    deficit: i128,
    /// Per term: its sum and the times it was not 0.
    terms: BTreeMap<Name, (i128, u64)>,
    /// Per term: the pick's less this option's, over the decisions it lost.
    gaps: BTreeMap<Name, i128>,
}

/// Counts of one kind of decision of one civilization and leader.
#[derive(Default)]
struct KindStats {
    decisions: u64,
    picked: u64,
    /// Picks that won a comparison of two or more options (what `decisive` is counted over).
    contested: u64,
    /// Picks that another option outscored: a rule of the chooser decided.
    not_by_value: u64,
    rules: BTreeMap<Name, u64>,
    decisive: BTreeMap<Name, u64>,
    options: BTreeMap<Name, OptionStats>,
    samples: VecDeque<Sample>,
}

/// A whole decision kept as an example.
struct Sample {
    turn: i32,
    pick: Name,
    rule: Name,
    opts: Vec<Opt>,
}

#[derive(Default)]
struct Log {
    path: Option<PathBuf>,
    /// The number of the file this thread writes (0: the path itself), once it has written.
    file: Option<u32>,
    dirty: bool,
    turn: i32,
    open: Vec<Open>,
    pending: Vec<Pending>,
    stats: BTreeMap<(Who, Name, Name), KindStats>,
    /// The last assignment recorded per city, of its citizens (true) and of its extra specialists
    /// (false: no tiles offered): both are placed again many times a turn.
    assigned: BTreeMap<(CityId, bool), (i32, Assignment)>,
}

/// The files written by this process, so that a second thread does not overwrite the first's.
static FILES: AtomicU32 = AtomicU32::new(0);

const UNREAD: u8 = 0;
const OFF: u8 = 1;
const ON: u8 = 2;

thread_local! {
    static SWITCH: Cell<u8> = const { Cell::new(UNREAD) };
    static LOG: RefCell<Log> = RefCell::new(Log::default());
}

/// Whether this thread records decisions.
#[inline]
pub fn on() -> bool {
    match SWITCH.with(|s| s.get()) {
        OFF => false,
        ON => true,
        _ => read_environment(),
    }
}

#[cold]
fn read_environment() -> bool {
    match std::env::var_os("FFH_DECISIONS_FILE").filter(|v| !v.is_empty()) {
        Some(path) => {
            LOG.with(|l| l.borrow_mut().path = Some(PathBuf::from(path)));
            enable();
            true
        }
        None => {
            SWITCH.with(|s| s.set(OFF));
            false
        }
    }
}

/// Records this thread's decisions from now on (read them with [`json`]).
pub fn enable() {
    SWITCH.with(|s| s.set(ON));
    ffh_core::governor::observe_assignments(Some(citizens_placed));
}

/// Stops recording on this thread; what was counted stays.
pub fn disable() {
    SWITCH.with(|s| s.set(OFF));
    ffh_core::governor::observe_assignments(None);
}

/// Forgets what this thread has counted.
pub fn reset() {
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        l.dirty = false;
        l.open.clear();
        l.pending.clear();
        l.stats.clear();
        l.assigned.clear();
    });
}

/// What this thread has counted, as the JSON a file holds (`None` when it does not record).
pub fn json() -> Option<String> {
    if !on() {
        return None;
    }
    Some(LOG.with(|l| l.borrow().to_json()))
}

/// Writes the file named by `FFH_DECISIONS_FILE`: call it at the end of the run. A no-op without
/// the variable, or with nothing new to write.
pub fn flush() {
    if on() {
        LOG.with(|l| l.borrow_mut().write());
    }
}

/// Starts a decision of `kind` in `slot` (the civic category, the unit's role; empty: none),
/// replacing one of the same kind and slot that nothing committed.
pub fn begin(g: &Game, p: PlayerId, kind: &'static str, slot: &'static str) {
    if !on() {
        return;
    }
    let (who, turn) = (who(g, p), g.game_turn());
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        l.turn = turn;
        l.pending.retain(|d| d.kind != kind || d.slot != slot);
        l.pending.push(Pending { who, kind, slot, turn, opts: Vec::new(), ahead: Vec::new() });
    });
}

/// Starts the value of one option of `kind`: terms of that kind are its own until [`option`].
pub fn open(kind: &'static str) {
    if !on() {
        return;
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        // An option its chooser skipped after opening it.
        if l.open.last().is_some_and(|o| o.kind == kind) {
            l.open.pop();
        }
        l.open.push(Open { kind, terms: Vec::new() });
    });
}

/// Adds `value` to the term `name` of the option of `kind` being valued, if there is one.
pub fn term(kind: &'static str, name: &'static str, value: impl Into<i64>) {
    if !on() {
        return;
    }
    let value = value.into();
    if value == 0 {
        return;
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        if let Some(top) = l.open.last_mut() {
            if top.kind == kind {
                add(&mut top.terms, name, value);
            }
        }
    });
}

fn add(terms: &mut Terms, name: Name, value: i64) {
    match terms.iter_mut().find(|t| t.0 == name) {
        Some(t) => t.1 += value,
        None => terms.push((name, value)),
    }
}

/// `f`'s result, with the terms it names left out: a value of the same kind asked for something
/// else than the option being valued.
pub fn aside<T>(f: impl FnOnce() -> T) -> T {
    if !on() {
        return f();
    }
    LOG.with(|l| l.borrow_mut().open.push(Open { kind: "", terms: Vec::new() }));
    let r = f();
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        while let Some(o) = l.open.pop() {
            if o.kind.is_empty() {
                break;
            }
        }
    });
    r
}

/// A term of option `name`, known before the option is valued (what a goal adds to the techs on
/// its path).
pub fn ahead(kind: &'static str, slot: &'static str, name: &'static str, term: &'static str, value: impl Into<i64>) {
    if !on() {
        return;
    }
    let value = value.into();
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        if let Some(d) = l.pending.iter_mut().find(|d| d.kind == kind && d.slot == slot) {
            d.ahead.push((name, term, value));
        }
    });
}

/// Ends the value of option `name`: `value`, compared at `rate`. `barred` says why it does not
/// compete (empty: it does). An option valued twice in a decision (a build on two tiles) keeps
/// its better score.
pub fn option(kind: &'static str, slot: &'static str, name: &'static str, value: impl Into<i64>, rate: Rate, barred: &'static str) {
    if !on() {
        return;
    }
    let value = value.into();
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let mut terms = if l.open.last().is_some_and(|o| o.kind == kind) { l.open.pop().map_or(Vec::new(), |o| o.terms) } else { Vec::new() };
        let Some(d) = l.pending.iter_mut().find(|d| d.kind == kind && d.slot == slot) else { return };
        for &(_, term, v) in d.ahead.iter().filter(|a| a.0 == name) {
            add(&mut terms, term, v);
        }
        let new = Opt { name, value, score: rate.score(value), rate, barred, valued: true, terms };
        match d.opts.iter_mut().find(|o| o.name == name) {
            Some(old) => {
                if (new.competes(), new.score) > (old.competes(), old.score) || !old.valued {
                    *old = new;
                }
            }
            None => d.opts.push(new),
        }
    });
}

/// Doing nothing, worth `value`: what an option must beat.
pub fn nothing(kind: &'static str, slot: &'static str, value: impl Into<i64>) {
    if !on() {
        return;
    }
    open(kind);
    option(kind, slot, NOTHING, value, Rate::ONE, "");
}

/// Option `name` is legal in this decision, but the chooser put no value on it. Ignored when it
/// is already listed.
pub fn unvalued(kind: &'static str, slot: &'static str, name: &'static str) {
    refused(kind, slot, name, "");
}

/// [`unvalued`], for the reason `why`: a rule of the chooser refuses it whatever it is worth.
pub fn refused(kind: &'static str, slot: &'static str, name: &'static str, why: &'static str) {
    if !on() {
        return;
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        // An option refused after its value was asked for.
        if l.open.last().is_some_and(|o| o.kind == kind) {
            l.open.pop();
        }
        let Some(d) = l.pending.iter_mut().find(|d| d.kind == kind && d.slot == slot) else { return };
        if !d.opts.iter().any(|o| o.name == name) {
            d.opts.push(Opt { name, value: 0, score: 0, rate: Rate::ONE, barred: why, valued: false, terms: Vec::new() });
        }
    });
}

/// `p` chose `name`, by the chooser's rule `rule`: commits the decision begun, or counts a choice
/// made without a comparison when none was.
pub fn pick(g: &Game, p: PlayerId, kind: &'static str, slot: &'static str, name: &'static str, rule: &'static str) {
    if !on() {
        return;
    }
    let (who, turn) = (who(g, p), g.game_turn());
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        l.turn = turn;
        let d = l.take(kind, slot).unwrap_or_else(|| Pending { who, kind, slot, turn, opts: Vec::new(), ahead: Vec::new() });
        l.finish(d, Some(name), rule);
    });
}

/// `p` chose `name` without comparing values (a rule that comes before the comparison): a
/// decision begun and not committed is dropped.
pub fn forced(g: &Game, p: PlayerId, kind: &'static str, slot: &'static str, name: &'static str, rule: &'static str) {
    if !on() {
        return;
    }
    begin(g, p, kind, slot);
    pick(g, p, kind, slot, name, rule);
}

/// Commits the decision begun with nothing chosen, for the reason `rule` (one without options is
/// no decision).
pub fn close(kind: &'static str, slot: &'static str, rule: &'static str) {
    if !on() {
        return;
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        if let Some(d) = l.take(kind, slot).filter(|d| !d.opts.is_empty()) {
            // "Nothing" is the choice only where nothing was worth more; a comparison another
            // rule came before chose nothing at all.
            let none = best_is(&d, NOTHING).then_some(NOTHING);
            l.finish(d, none, rule);
        }
    });
}

impl Log {
    fn take(&mut self, kind: Name, slot: Name) -> Option<Pending> {
        let i = self.pending.iter().position(|d| d.kind == kind && d.slot == slot)?;
        Some(self.pending.remove(i))
    }

    fn finish(&mut self, mut d: Pending, pick: Option<Name>, rule: Name) {
        self.dirty = true;
        for o in d.opts.iter_mut().filter(|o| o.valued) {
            let named: i64 = o.terms.iter().map(|t| t.1).sum();
            if o.value != named {
                add(&mut o.terms, OTHER, o.value - named);
            }
        }
        if let Some(name) = pick {
            if !d.opts.iter().any(|o| o.name == name) {
                d.opts.push(Opt { name, value: 0, score: 0, rate: Rate::ONE, barred: "", valued: false, terms: Vec::new() });
            }
        }
        let picked = pick.and_then(|name| d.opts.iter().position(|o| o.name == name));
        // The pick, when its value was compared with another option's.
        let compared = picked.filter(|&i| d.opts[i].competes() && d.opts.iter().filter(|o| o.competes()).count() >= 2);
        let won = compared.filter(|&i| !d.opts.iter().any(|o| o.competes() && o.score > d.opts[i].score));

        let st = self.stats.entry((d.who, d.kind, d.slot)).or_default();
        st.decisions += 1;
        *st.rules.entry(rule).or_insert(0) += 1;
        st.picked += u64::from(picked.is_some());
        st.contested += u64::from(won.is_some());
        st.not_by_value += u64::from(compared.is_some() && won.is_none());
        if let Some(i) = won {
            let mut names: Vec<Name> = Vec::new();
            for t in d.opts.iter().filter(|o| o.competes()).flat_map(|o| o.terms.iter()) {
                if !names.contains(&t.0) {
                    names.push(t.0);
                }
            }
            for name in names {
                let mine = d.opts[i].score_without(name);
                let other_wins = d.opts.iter().enumerate().any(|(k, o)| {
                    let s = if k == i || !o.competes() { return false } else { o.score_without(name) };
                    s > mine || (s == mine && o.name == NOTHING)
                });
                if other_wins {
                    *st.decisive.entry(name).or_insert(0) += 1;
                }
            }
        }
        for (k, o) in d.opts.iter().enumerate() {
            let os = st.options.entry(o.name).or_default();
            os.legal += 1;
            os.unvalued += u64::from(!o.valued);
            if !o.barred.is_empty() {
                *os.barred.entry(o.barred).or_insert(0) += 1;
            }
            if o.valued {
                os.min = if os.valued == 0 { o.value } else { os.min.min(o.value) };
                os.max = if os.valued == 0 { o.value } else { os.max.max(o.value) };
                os.valued += 1;
                os.sum += i128::from(o.value);
                os.le0 += u64::from(o.value <= 0);
                if os.distinct.len() < DISTINCT && !os.distinct.contains(&o.value) {
                    os.distinct.push(o.value);
                }
                for &(name, v) in &o.terms {
                    let t = os.terms.entry(name).or_insert((0, 0));
                    t.0 += i128::from(v);
                    t.1 += u64::from(v != 0);
                }
            }
            if picked == Some(k) {
                os.picked += 1;
                os.forced += u64::from(won.is_none());
            } else if let Some(i) = won.filter(|_| o.competes()) {
                let best = &d.opts[i];
                os.lost += 1;
                os.deficit += i128::from(best.score) - i128::from(o.score);
                for &(name, v) in &best.terms {
                    *os.gaps.entry(name).or_insert(0) += i128::from(v - o.term(name));
                }
                for &(name, v) in o.terms.iter().filter(|t| !best.terms.iter().any(|b| b.0 == t.0)) {
                    *os.gaps.entry(name).or_insert(0) -= i128::from(v);
                }
            }
        }
        if st.samples.len() == SAMPLES {
            st.samples.pop_front();
        }
        let pick = pick.unwrap_or("");
        let mut opts = d.opts;
        // The best first (the pick before any), so that a sample shows what was close.
        opts.sort_by_key(|o| (o.name != pick, !o.competes(), std::cmp::Reverse(o.score)));
        opts.truncate(SAMPLE_OPTIONS);
        st.samples.push_back(Sample { turn: d.turn, pick, rule, opts });
    }

    fn write(&mut self) {
        if !self.dirty {
            return;
        }
        let Some(base) = self.path.clone() else { return };
        let n = *self.file.get_or_insert_with(|| FILES.fetch_add(1, Ordering::Relaxed));
        let path = if n == 0 {
            base
        } else {
            let mut name = base.into_os_string();
            name.push(format!(".{n}"));
            PathBuf::from(name)
        };
        match std::fs::write(&path, self.to_json()) {
            Ok(()) => self.dirty = false,
            Err(e) => eprintln!("FFH_DECISIONS_FILE: {}: {e}", path.display()),
        }
    }

    fn to_json(&self) -> String {
        let kinds = self.stats.iter().map(|((who, kind, slot), st)| st.to_json(who, kind, slot));
        Obj::new().i("version", 1).i("last_turn", i64::from(self.turn)).raw("kinds", &format!("[\n{}\n]", kinds.collect::<Vec<_>>().join(",\n"))).end()
    }
}

/// The counts of a thread that ends without [`flush`] (a panic, an early exit).
impl Drop for Log {
    fn drop(&mut self) {
        self.write();
    }
}

impl KindStats {
    fn to_json(&self, who: &Who, kind: &str, slot: &str) -> String {
        let options = self.options.iter().map(|(name, o)| o.to_json(name));
        let samples = self.samples.iter().map(|s| s.to_json());
        Obj::new()
            .s("civ", who.civ)
            .s("leader", who.leader)
            .s("kind", kind)
            .s("slot", slot)
            .i("decisions", self.decisions as i64)
            .i("picked", self.picked as i64)
            .i("contested", self.contested as i64)
            .i("not_by_value", self.not_by_value as i64)
            .raw("rules", &counts(&self.rules))
            .raw("decisive", &counts(&self.decisive))
            .raw("options", &format!("[{}]", options.collect::<Vec<_>>().join(",")))
            .raw("samples", &format!("[{}]", samples.collect::<Vec<_>>().join(",")))
            .end()
    }
}

impl OptionStats {
    fn to_json(&self, name: &str) -> String {
        let terms = map(self.terms.iter().map(|(n, t)| (*n, format!("[{},{}]", t.0, t.1))));
        let gaps = map(self.gaps.iter().map(|(n, v)| (*n, v.to_string())));
        Obj::new()
            .s("name", name)
            .i("legal", self.legal as i64)
            .i("picked", self.picked as i64)
            .i("forced", self.forced as i64)
            .i("unvalued", self.unvalued as i64)
            .raw("barred", &counts(&self.barred))
            .i("valued", self.valued as i64)
            .i("min", self.min)
            .i("max", self.max)
            .raw("sum", &self.sum.to_string())
            .i("le0", self.le0 as i64)
            .raw("distinct", &format!("[{}]", self.distinct.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")))
            .i("lost", self.lost as i64)
            .raw("deficit", &self.deficit.to_string())
            .raw("terms", &terms)
            .raw("gaps", &gaps)
            .end()
    }
}

impl Sample {
    fn to_json(&self) -> String {
        let opts = self.opts.iter().map(|o| {
            let terms = map(o.terms.iter().map(|t| (t.0, t.1.to_string())));
            let j = Obj::new().s("name", o.name);
            if !o.valued {
                return j.b("valued", false).end();
            }
            let j = j.i("value", o.value).i("score", o.score);
            let j = if o.barred.is_empty() { j } else { j.s("barred", o.barred) };
            j.raw("terms", &terms).end()
        });
        Obj::new()
            .i("turn", i64::from(self.turn))
            .s("pick", self.pick)
            .s("rule", self.rule)
            .raw("options", &format!("[{}]", opts.collect::<Vec<_>>().join(",")))
            .end()
    }
}

/// A JSON object of already written values.
fn map(items: impl Iterator<Item = (Name, String)>) -> String {
    let mut out = String::from("{");
    for (i, (name, v)) in items.enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_str(&mut out, name);
        out.push(':');
        out.push_str(&v);
    }
    out.push('}');
    out
}

fn counts(m: &BTreeMap<Name, u64>) -> String {
    map(m.iter().map(|(n, v)| (*n, v.to_string())))
}

// -------------------------------------------------------------------------------------------
// Production: the options a ladder step never compared
// -------------------------------------------------------------------------------------------

/// A city is asked what to make: comparisons left over from earlier questions are dropped.
pub fn production_starts() {
    if !on() {
        return;
    }
    LOG.with(|l| l.borrow_mut().pending.retain(|d| !matches!(d.kind, "unit" | "building" | "project")));
}

/// City `c` (of `p`) was given `choice` by step `why` of the production ladder. The ladder takes the
/// first step that wants something, so three things are kept: the step (kind `production`), the
/// comparison the step made if it made one (kind `building`, `project`, `unit`), and every other
/// legal building and project as not valued.
pub fn production(g: &Game, p: PlayerId, c: CityId, choice: crate::production::Choice, why: &'static str) {
    if !on() {
        return;
    }
    use crate::production::Choice;
    let d: &'static GameData = g.d;
    let (kind, name): (Name, Name) = match choice {
        Choice::Train(u, _) => ("unit", d.units[u].base.type_.as_str()),
        Choice::Construct(b) => ("building", d.buildings[b].base.type_.as_str()),
        Choice::Create(j) => ("project", d.projects[j].base.type_.as_str()),
        Choice::Maintain(r) => ("process", d.processes[r].base.type_.as_str()),
    };
    forced(g, p, "production", "", name, why);
    if !g.cities.contains(c) {
        return;
    }
    // The wonder slot's own comparison, when the ladder got that far.
    let wonder = LOG.with(|l| l.borrow().pending.iter().find(|x| x.kind == "building" && x.slot == "wonder").map(|x| best_is(x, name)));
    match wonder {
        Some(true) => pick(g, p, "building", "wonder", name, why),
        Some(false) => close("building", "wonder", "no wonder worth it, or another step came first"),
        None => {}
    }
    // Buildings and projects: one decision per production choice, so that `legal` counts every
    // choice at which the city could have made one.
    for k in ["building", "project"] {
        let begun = LOG.with(|l| l.borrow().pending.iter().any(|x| x.kind == k && x.slot.is_empty()));
        if !begun {
            begin(g, p, k, "");
        }
        if k == "building" {
            for b in d.buildings.keys().filter(|&b| g.city_can_construct(c, b, false, false, false)) {
                unvalued(k, "", &d.buildings[b].base.type_);
            }
        } else {
            for j in d.projects.keys().filter(|&j| g.city_can_create(c, j, false, false)) {
                unvalued(k, "", &d.projects[j].base.type_);
            }
        }
        if k == kind {
            pick(g, p, k, "", name, why);
        } else {
            close(k, "", "another step came first");
        }
    }
    if kind == "unit" {
        unit_made(g, p, c, name, why);
    }
}

/// The unit `name` was ordered: the comparison of the last role whose options hold it is the one
/// that chose it, and every unit the city could train is listed in the decision.
fn unit_made(g: &Game, p: PlayerId, c: CityId, name: Name, why: Name) {
    let d: &'static GameData = g.d;
    let slot = LOG.with(|l| {
        let mut l = l.borrow_mut();
        let slot = l.pending.iter().rev().find(|x| x.kind == "unit" && best_is(x, name)).map(|x| x.slot);
        // The other roles' comparisons were questions.
        l.pending.retain(|x| x.kind != "unit" || Some(x.slot) == slot);
        slot
    });
    let slot = slot.unwrap_or("");
    if slot.is_empty() {
        begin(g, p, "unit", slot);
    }
    for u in d.units.keys().filter(|&u| g.city_can_train(c, u, false, false, false, false)) {
        unvalued("unit", slot, &d.units[u].base.type_);
    }
    pick(g, p, "unit", slot, name, why);
}

/// Whether `name` is the best option of `d`.
fn best_is(d: &Pending, name: Name) -> bool {
    let best = d.opts.iter().filter(|o| o.competes()).map(|o| o.score).max();
    d.opts.iter().any(|o| o.name == name && o.competes() && Some(o.score) == best)
}

// -------------------------------------------------------------------------------------------
// Citizens (`ffh_core::governor::assign`)
// -------------------------------------------------------------------------------------------

/// A tile or specialist job of an assignment.
struct Job {
    name: Name,
    food: i32,
    production: i32,
    commerce: i32,
    great_people: i32,
}

impl Job {
    /// Its value when the city has `surplus` food and `production` hammers without it.
    fn value(&self, input: &GovernorInput, surplus: i32, production: i32) -> i32 {
        food_value(&input.weights, &input.food, surplus, self.food)
            + production_value(&input.weights, &input.food, production, self.production)
            + self.commerce
            + self.great_people
    }
}

/// Citizens were placed in city `c`: one decision per specialist type employed, and one for the
/// least valuable tile worked. Each asks what else the citizen could do, with every other citizen
/// where they are (the state the governor's swap pass ends in). The same assignment made again in
/// a turn is not counted again.
fn citizens_placed(g: &Game, c: CityId, input: &GovernorInput, a: &Assignment) {
    if !on() || input.citizens <= 0 {
        return;
    }
    let turn = g.game_turn();
    let again = LOG.with(|l| {
        let mut l = l.borrow_mut();
        if l.assigned.get(&(c, input.allow_tiles)).is_some_and(|(t, old)| *t == turn && old == a) {
            return true;
        }
        l.assigned.insert((c, input.allow_tiles), (turn, a.clone()));
        false
    });
    if again {
        return;
    }
    let d: &'static GameData = g.d;
    let w = &input.weights;
    let job = |name: Name, yields: &[i32; YieldType::NUM], commerce: &[i32; CommerceType::NUM], great_people: i32| Job {
        name,
        food: yields[YieldType::YIELD_FOOD.idx()],
        production: yields[YieldType::YIELD_PRODUCTION.idx()],
        commerce: non_food_value(w, yields, commerce, 0) - yields[YieldType::YIELD_PRODUCTION.idx()] * w.production,
        great_people: great_people * w.great_people,
    };
    let mut worked: Vec<Job> = Vec::new();
    let mut free: Vec<Job> = Vec::new();
    for t in &input.tiles {
        let j = job(WORK_TILE, &t.yields, &t.commerce, 0);
        if a.tiles.contains(&t.city_plot) {
            worked.push(j);
        } else {
            free.push(j);
        }
    }
    let mut surplus = input.base_surplus + worked.iter().map(|j| j.food).sum::<i32>();
    let mut production = input.base_production + worked.iter().map(|j| j.production).sum::<i32>();
    // Each specialist type: its job, how many are employed, whether one more could be.
    let mut specialists: Vec<(Job, i32, bool)> = Vec::new();
    for s in &input.specialists {
        let n = a.specialists.iter().find(|x| x.0 == s.specialist).map_or(0, |x| x.1);
        let j = job(d.specialists[s.specialist].base.type_.as_str(), &s.yields, &s.commerce, s.great_people);
        surplus += j.food * n;
        production += j.production * n;
        specialists.push((j, n, s.max_more > n));
    }
    let p = g.cities[c].owner;
    let least = worked.iter().min_by_key(|j| j.value(input, surplus - j.food, production - j.production));
    let choices: Vec<&Job> = least.into_iter().chain(specialists.iter().filter(|s| s.1 > 0).map(|s| &s.0)).collect();
    for chosen in choices {
        let (without, without_production) = (surplus - chosen.food, production - chosen.production);
        begin(g, p, "specialist", "");
        let list = |j: &Job| {
            open("specialist");
            term("specialist", "food", food_value(w, &input.food, without, j.food));
            term("specialist", "production", production_value(w, &input.food, without_production, j.production));
            term("specialist", "commerce", j.commerce);
            term("specialist", "great_people", j.great_people);
            option("specialist", "", j.name, j.value(input, without, without_production), Rate::ONE, "");
        };
        list(chosen);
        if chosen.name != WORK_TILE {
            if let Some(best) = free.iter().max_by_key(|j| j.value(input, without, without_production)) {
                list(best);
            }
        }
        for (j, _, _) in specialists.iter().filter(|s| s.2 && s.0.name != chosen.name) {
            list(j);
        }
        pick(g, p, "specialist", "", chosen.name, "assign");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        crate::testkit::one_landmass_game(1)
    }

    fn list(name: Name, terms: &[(Name, i64)], extra: i64) {
        open("test");
        for &(n, v) in terms {
            term("test", n, v);
        }
        option("test", "", name, terms.iter().map(|t| t.1).sum::<i64>() + extra, Rate::ONE, "");
    }

    /// Reads one kind's counts.
    fn stats<T>(kind: &str, f: impl Fn(&KindStats) -> T) -> Vec<T> {
        LOG.with(|l| l.borrow().stats.iter().filter(|(k, _)| k.1 == kind).map(|(_, s)| f(s)).collect())
    }

    #[test]
    fn off_records_nothing() {
        let g = game();
        reset(); // (the tests share a thread when run one at a time)
        disable();
        begin(&g, PlayerId(0), "test", "");
        list("A", &[("x", 5)], 0);
        pick(&g, PlayerId(0), "test", "", "A", "best");
        assert!(json().is_none());
        assert!(stats("test", |s| s.decisions).is_empty());
    }

    /// A term decides when the pick loses without it; the rest of the value is `other`.
    #[test]
    fn decisive_terms() {
        let g = game();
        enable();
        reset();
        begin(&g, PlayerId(0), "test", "");
        list("A", &[("favourite", 400), ("worth", 9)], 0);
        list("B", &[("worth", 60)], 3);
        pick(&g, PlayerId(0), "test", "", "A", "best");
        let seen = stats("test", |s| {
            let b = &s.options["B"];
            (s.contested, s.decisive.clone(), b.lost, b.deficit, b.gaps["favourite"], b.terms[OTHER].0)
        });
        assert_eq!(seen, vec![(1, BTreeMap::from([("favourite", 1)]), 1, 346, 400, 3)]);
        disable();
    }

    /// Doing nothing wins a tie, so the only term of a lone option decides.
    #[test]
    fn nothing_is_an_option() {
        let g = game();
        enable();
        reset();
        begin(&g, PlayerId(0), "test", "");
        nothing("test", "", 0);
        list("A", &[("x", 5)], 0);
        pick(&g, PlayerId(0), "test", "", "A", "best");
        begin(&g, PlayerId(0), "test", "");
        nothing("test", "", 0);
        list("A", &[("x", -5)], 0);
        close("test", "", "nothing worth it");
        assert_eq!(stats("test", |s| (s.decisions, s.contested, s.decisive["x"], s.options["A"].le0, s.options[NOTHING].picked)), vec![(2, 2, 1, 1, 1)]);
        disable();
    }

    /// Terms of another kind, and of a value asked aside, stay out; a forced pick is counted as
    /// one and compares nothing.
    #[test]
    fn terms_stay_with_their_option() {
        let g = game();
        enable();
        reset();
        begin(&g, PlayerId(0), "test", "");
        open("test");
        term("test", "own", 7);
        term("building", "nested", 100);
        aside(|| term("test", "aside", 50));
        option("test", "", "A", 7, Rate::per(100, 7), "");
        pick(&g, PlayerId(0), "test", "", "A", "best");
        forced(&g, PlayerId(0), "test", "", "B", "rule");
        let seen = stats("test", |s| (s.contested, s.options["A"].terms.keys().copied().collect::<Vec<_>>(), s.options["B"].forced));
        assert_eq!(seen, vec![(0, vec!["own"], 1)]);
        disable();
    }

    /// Every civic's value is the same with the log on, and its named terms leave nothing over; the
    /// leader's favourite civic holds the term of that name (Hyborem, with a city of size 5).
    #[test]
    fn civic_values_do_not_change() {
        const P0: PlayerId = PlayerId(0);
        let mut g = crate::testkit::one_landmass_game_with(1, &["CIVILIZATION_INFERNAL"]);
        let c = g.player_init_city(P0, 5, 5, true, true);
        g.city_change_population(c, 4);
        let d: &'static GameData = g.d;
        let civics: Vec<CivicType> = d.civics.keys().collect();
        let favourite = g.players[P0].personality_type.and_then(|l| d.leader_heads[l].favorite_civic).expect("a favourite civic");
        disable();
        let off: Vec<i32> = civics.iter().map(|&c| crate::empire::civic_value(&g, P0, c)).collect();
        enable();
        reset();
        begin(&g, P0, "civic", "test");
        for (&c, &v) in civics.iter().zip(&off) {
            open("civic");
            let value = crate::empire::civic_value(&g, P0, c);
            assert_eq!(value, v, "{}", d.civics[c].base.type_);
            option("civic", "test", &d.civics[c].base.type_, value, Rate::ONE, "");
        }
        close("civic", "test", "test");
        let with = |term: Name| -> Vec<Name> {
            let holders = stats("civic", |s| s.options.iter().filter(|(_, o)| o.terms.contains_key(term)).map(|(n, _)| *n).collect::<Vec<_>>());
            holders.into_iter().flatten().collect()
        };
        assert!(with(OTHER).is_empty(), "civics whose terms do not add up: {:?}", with(OTHER));
        assert_eq!(with("favourite_civic"), vec![d.civics[favourite].base.type_.as_str()]);
        disable();
    }
}
