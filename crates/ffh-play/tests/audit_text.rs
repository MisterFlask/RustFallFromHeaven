//! The written texts against the data (docs/AUDIT.md, check 1). The strategy, help and pedia texts
//! of `data/text/en.tsv` and the card files are prose: nothing in the engine reads them, so nothing
//! else notices when a rule moves on and its text does not. This test reads the sentences that state
//! a rule in a form it knows ("unlimited <specialist>", "+N% <yield>", "requires <tech>", "starts
//! with <promotion>", "N hammers", "upgrades to <unit>", a link to an entry) and asks the entry's
//! data row, or the help the client generates from it, whether that is so.
//!
//! A sentence it cannot read is skipped and counted, never guessed at. So is a claim whose subject
//! it cannot find. A claim that does not hold
//! fails the test unless `audit_text_allow.txt` lists it with a reason; a listed claim that no
//! longer fails is an error too, so the list only shrinks. `--nocapture` prints the coverage;
//! `AUDIT_TEXT_ALL=1` also prints the sentences with a number that no rule here read, and the
//! failures on the pages nothing shows.
//!
//! Names are matched as words, longest first, in the singular and without case. The entry a claim
//! is about is the text's own, or the one its sentence opens with.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use ffh_data::jsonc::Value;
use ffh_play::Json;

/// The known failures: `kind`, text key, claim, reason, separated by tabs.
const ALLOWED: &str = include_str!("audit_text_allow.txt");

/// The spells whose rule is partly in code: type, what was judged, reason, separated by tabs.
const JUDGED_SPELLS: &str = include_str!("audit_spell_help.txt");

/// An entry: its table (the name of its file) and its type.
type Entry = (&'static str, String);

/// The tables whose entries have texts, and what the client's data calls them.
const TABLES: &[(&str, &str)] = &[
    ("units", "UnitType"),
    ("buildings", "BuildingType"),
    ("spells", "SpellType"),
    ("projects", "ProjectType"),
    ("techs", "TechType"),
    ("civics", "CivicType"),
    ("promotions", "PromotionType"),
    ("traits", "TraitType"),
    ("civilizations", "CivilizationType"),
    ("leader_heads", "LeaderHeadType"),
    ("improvements", "ImprovementType"),
    ("bonuses", "BonusType"),
    ("religions", "ReligionType"),
    ("specialists", "SpecialistType"),
    ("processes", "ProcessType"),
    ("features", "FeatureType"),
    ("terrains", "TerrainType"),
    ("routes", "RouteType"),
];

/// The tables whose names a sentence can use (a trait's or a terrain's is too common a word).
const NAMED: &[&str] = &[
    "units", "buildings", "spells", "projects", "techs", "civics", "promotions", "civilizations", "improvements", "bonuses", "religions",
    "specialists", "features",
];

/// Names of entries that prose uses as plain words.
const COMMON: &[&str] = &[
    "war", "religion", "never", "test", "stack", "combat", "large", "strong", "weak", "heal", "hope", "trust", "peace", "rage", "steal",
    "escape", "sing", "spring", "feast", "feed", "hide", "raid",
];

/// Other names the texts give an entry.
const ALIASES: &[(&str, &str, &str)] = &[
    ("specialists", "SPECIALIST_ARTIST", "artist"),
    ("specialists", "SPECIALIST_SCIENTIST", "scientist"),
    ("specialists", "SPECIALIST_MERCHANT", "merchant"),
    ("specialists", "SPECIALIST_ENGINEER", "engineer"),
    ("specialists", "SPECIALIST_PRIEST", "priest"),
    ("specialists", "SPECIALIST_SCIENTIST", "sage"),
    ("specialists", "SPECIALIST_ARTIST", "bard"),
    ("religions", "RELIGION_THE_ORDER", "The Order"),
    ("religions", "RELIGION_THE_ASHEN_VEIL", "The Ashen Veil"),
    ("religions", "RELIGION_FELLOWSHIP_OF_LEAVES", "Fellowship of the Leaves"),
    ("religions", "RELIGION_OCTOPUS_OVERLORDS", "Overlords"),
];

/// What a number can count, longest wording first. A leading `-` turns the number's sign: one
/// unhappiness is one happiness less.
const CONCEPTS: &[(&str, &str)] = &[
    ("maintenance cost from distance", "distance maintenance"),
    ("maintenance cost from number", "number maintenance"),
    ("military unit production", "military production"),
    ("great person birth rate", "great people"),
    ("great people rate", "great people"),
    ("great person generation", "great people"),
    ("great person point", "great people"),
    ("great people point", "great people"),
    ("military production", "military production"),
    ("war weariness", "war weariness"),
    ("war unhappiness", "war weariness"),
    ("birth rate", "great people"),
    ("great people", "great people"),
    ("great person", "great people"),
    ("sage gpp", "great people"),
    ("experience point", "experience"),
    ("distance cost", "distance maintenance"),
    ("city attack", "city attack"),
    ("attacking city", "city attack"),
    ("city defense", "city defence"),
    ("city defence", "city defence"),
    ("maximum hp", "max hp"),
    ("max hp", "max hp"),
    ("armageddon counter", "armageddon"),
    ("armageddon count", "armageddon"),
    ("sea range", "sea range"),
    ("experience", "experience"),
    ("xp", "experience"),
    ("maintenance", "maintenance"),
    ("hammer", "production"),
    ("production", "production"),
    ("gold", "gold"),
    ("research", "research"),
    ("beaker", "research"),
    ("culture", "culture"),
    ("commerce", "commerce"),
    ("food", "food"),
    ("happiness", "happiness"),
    ("happy", "happiness"),
    ("unhappiness", "-happiness"),
    ("unhappy", "-happiness"),
    ("health", "health"),
    ("healthy", "health"),
    ("unhealthiness", "-health"),
    ("unhealthy", "-health"),
    ("withdraw", "withdrawal"),
    ("withdrawal", "withdrawal"),
    ("move", "moves"),
    ("movement", "moves"),
    ("visibility", "sight"),
    ("sight", "sight"),
    ("strength", "strength"),
    ("attack", "attack"),
    ("defense", "defence"),
    ("defence", "defence"),
    ("hp", "hp"),
    ("damage", "damage"),
    ("attitude", "attitude"),
    ("route", "route"),
    ("vote", "vote"),
];

/// What a "requires" names, and what can require it.
const NEEDED: &[&str] = &["techs", "buildings", "bonuses", "civics", "religions"];
const NEEDING: &[&str] = &["units", "buildings", "projects", "civics", "promotions", "spells"];

const NUMBER_WORDS: &[&str] = &["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
const NEGATIONS: &[&str] =
    &["dont", "not", "no", "without", "neither", "nor", "cannot", "never", "cant", "doesnt", "except", "unlike"];
const IMMUNITIES: &[&str] =
    &["disease", "plague", "fire", "cold", "magic", "poison", "fear", "lightning", "death", "holy", "unholy"];
const ABILITIES: &[&[&str]] = &[
    &["collateral", "damage"],
    &["withdrawal"],
    &["first", "strike"],
    &["see", "invisible"],
    &["bombard"],
    &["defensive", "strike"],
];

/// The fewest claims of each kind today's texts must yield: about half of what they do, so that a
/// change to the words the client generates or to this parser cannot quietly switch a kind off.
const FLOORS: &[(&str, usize)] = &[
    ("link", 60),
    ("stat", 35),
    // (The civics' strategies no longer repeat their help, F1354: they were most of these, and all of
    // the specialists and rushing a civic allows, whose reading `a_civic_that_lifts_no_limit_is_caught`
    // and `a_civic_that_rushes_nothing_is_caught` test.)
    ("value", 8),
    ("state religion gives", 18),
    ("requires", 15),
    ("allows", 13),
    ("ability", 14),
    ("limit", 10),
    ("cost", 9),
    ("ritual", 9),
    ("starts with", 7),
    ("upgrades", 7),
    ("immune", 4),
    ("level", 4),
    ("joins only", 3),
    ("replaces", 2),
    ("affinity", 1),
];

// ---------------------------------------------------------------------------------------------
// Words
// ---------------------------------------------------------------------------------------------

/// A word as written and as compared.
struct Tok {
    raw: String,
    w: String,
}

impl Tok {
    fn capital(&self) -> bool {
        self.raw.chars().next().is_some_and(char::is_uppercase)
    }
}

/// A word in lowercase and the singular ("Axemen's" -> "axeman").
fn norm(word: &str) -> String {
    let lower = word.to_lowercase();
    let w = lower.strip_suffix("'s").unwrap_or(&lower).replace('\'', "");
    let n = w.chars().count();
    if n > 4 {
        if let Some(stem) = w.strip_suffix("men") {
            return format!("{stem}man");
        }
        if let Some(stem) = w.strip_suffix("ies") {
            return format!("{stem}y");
        }
    }
    if ["sses", "ches", "shes", "xes"].iter().any(|s| w.ends_with(*s)) {
        return w[..w.len() - 2].to_string();
    }
    if n > 3 && w.ends_with('s') && !["ss", "us", "is"].iter().any(|s| w.ends_with(*s)) {
        return w[..w.len() - 1].to_string();
    }
    w
}

/// A sentence's words; a number keeps its sign and its `%` ("+25%"), and `,:;()/*` all become a
/// comma, the end of a phrase.
fn tokenize(s: &str) -> Vec<Tok> {
    let c: Vec<char> = s.chars().map(|c| if c == '\u{2019}' { '\'' } else if c == '\u{2013}' { '-' } else { c }).collect();
    let n = c.len();
    let digit = |i: usize| i < n && c[i].is_ascii_digit();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if c[i].is_alphabetic() {
            let mut j = i;
            while j < n && (c[j].is_alphanumeric() || (c[j] == '\'' && j + 1 < n && c[j + 1].is_alphabetic())) {
                j += 1;
            }
            let raw: String = c[i..j].iter().collect();
            out.push(Tok { w: norm(&raw), raw });
            i = j;
        } else if digit(i) || ((c[i] == '+' || c[i] == '-') && digit(i + 1) && (i == 0 || !c[i - 1].is_alphanumeric())) {
            let mut j = i + 1;
            while digit(j) {
                j += 1;
            }
            let mut raw: String = c[i..j].iter().collect();
            if j < n && c[j] == '%' {
                raw.push('%');
                j += 1;
            } else {
                // ("6th" is 6)
                let mut k = j;
                while k < n && c[k].is_alphabetic() {
                    k += 1;
                }
                let suffix: String = c[j..k].iter().collect();
                if ["st", "nd", "rd", "th"].contains(&suffix.as_str()) {
                    j = k;
                }
            }
            out.push(Tok { w: raw.clone(), raw });
            i = j;
        } else {
            if ",:;()/*".contains(c[i]) {
                out.push(Tok { raw: c[i].to_string(), w: ",".to_string() });
            } else if c[i] == '&' {
                out.push(Tok { raw: "&".to_string(), w: "and".to_string() });
            }
            i += 1;
        }
    }
    out
}

fn words(s: &str) -> Vec<String> {
    tokenize(s).into_iter().map(|t| t.w).collect()
}

/// A text without its markup: line breaks and bullets are new lines, an icon is its word.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        out.push_str(&rest[..i]);
        let Some(len) = rest[i..].find(']') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let tag = &rest[i + 1..i + len];
        if tag == "NEWLINE" || tag == "ICON_BULLET" || tag == "TAB" || tag.starts_with("PARAGRAPH") || tag.starts_with("\\H") {
            out.push('\n');
        } else if tag == "SPACE" {
            out.push(' ');
        } else if let Some(icon) = tag.strip_prefix("ICON_") {
            out.push(' ');
            out.push_str(match icon {
                "PRODUCTION" => "hammers",
                "GOLD" => "gold",
                "RESEARCH" => "research",
                "CULTURE" => "culture",
                "COMMERCE" => "commerce",
                "FOOD" => "food",
                "HAPPY" => "happiness",
                "UNHAPPY" | "ANGRY_POP" => "unhappiness",
                "HEALTHY" => "health",
                "UNHEALTHY" => "unhealthiness",
                "GREATPEOPLE" => "great person",
                "MOVES" => "moves",
                "STRENGTH" => "strength",
                "DEFENSE" => "defense",
                "TRADE" => "route",
                "RELIGION" => "religion",
                _ => "",
            });
            out.push(' ');
        }
        rest = &rest[i + len + 1..];
    }
    out.push_str(rest);
    out
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in plain(text).split('\n') {
        let c: Vec<char> = line.chars().collect();
        let mut cur = String::new();
        for (i, &ch) in c.iter().enumerate() {
            cur.push(ch);
            if matches!(ch, '.' | '!' | '?') && (i + 1 == c.len() || c[i + 1] == ' ' || c[i + 1] == '"') {
                out.push(std::mem::take(&mut cur));
            }
        }
        out.push(cur);
    }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// Whether `ws` reads `phrase` at `i`.
fn reads(ws: &[String], i: usize, phrase: &[&str]) -> bool {
    i + phrase.len() <= ws.len() && ws[i..i + phrase.len()].iter().zip(phrase).all(|(a, b)| a == b)
}

/// Whether `name` stands anywhere in `ws`.
fn has(ws: &[String], name: &[String]) -> bool {
    !name.is_empty() && ws.windows(name.len()).any(|w| w == name)
}

fn has_word(ws: &[String], word: &str) -> bool {
    ws.iter().any(|w| w == word)
}

/// A number token.
#[derive(Clone, Copy, PartialEq)]
struct Num {
    signed: bool,
    value: i64,
    percent: bool,
}

fn number(w: &str) -> Option<Num> {
    let body = w.strip_suffix('%').unwrap_or(w);
    let digits = body.trim_start_matches(['+', '-']);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: i64 = digits.parse().ok()?;
    let value = if body.starts_with('-') { -value } else { value };
    Some(Num { signed: body.len() != digits.len(), value, percent: body.len() != w.len() })
}

// ---------------------------------------------------------------------------------------------
// The data
// ---------------------------------------------------------------------------------------------

/// What the client's data says of an entry.
struct Shown {
    name: String,
    /// The lines generated from its row, as words (its written help, which some kinds repeat among
    /// them, left out: a text is no evidence for itself).
    lines: Vec<Vec<String>>,
}

type Names = Vec<(Vec<String>, Entry)>;

struct World {
    /// Every table's rows as the files write them, the cards' appended.
    rows: BTreeMap<String, Vec<Value>>,
    /// Where an entry's row is.
    at: BTreeMap<String, BTreeMap<String, usize>>,
    shown: BTreeMap<&'static str, BTreeMap<String, Shown>>,
    /// The entries' names by their first word, the longest first. The rolled perks are filed under
    /// `perks`: only a claim about promotions looks for them.
    names: BTreeMap<String, Names>,
    concepts: Vec<(Vec<&'static str>, &'static str)>,
    texts: BTreeMap<String, String>,
    /// Names a text table still has for entries no row is called by, by their first word.
    gone: BTreeMap<String, Vec<(Vec<String>, String)>>,
    promotion_names: BTreeSet<String>,
    civic_names: BTreeSet<String>,
    types: BTreeSet<String>,
}

static NULL: Value = Value::Null;

fn world() -> &'static World {
    static WORLD: OnceLock<World> = OnceLock::new();
    WORLD.get_or_init(World::load)
}

/// The rows of `data/json` before the typed loader: a missing key stays missing, and every string
/// is there to look for.
fn load_rows() -> BTreeMap<String, Vec<Value>> {
    let read = |path: &std::path::Path| -> Value {
        let src = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        ffh_data::jsonc::parse(&src).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let files = |dir: &std::path::Path| -> Vec<std::path::PathBuf> {
        let mut out: Vec<_> = std::fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
            .map(|e| e.expect("a directory entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonc"))
            .collect();
        out.sort();
        out
    };
    let json = ffh_data::default_data_dir().join("json");
    let mut rows = BTreeMap::new();
    for path in files(&json) {
        if let Value::Arr(list) = read(&path) {
            let table = path.file_stem().expect("a file name").to_string_lossy().into_owned();
            rows.insert(table, list);
        }
    }
    for path in files(&json.join(ffh_data::CARDS_DIR)) {
        if let Value::Obj(tables) = read(&path) {
            for (table, value) in tables {
                if let (Some(list), Value::Arr(more)) = (rows.get_mut(&table), value) {
                    list.extend(more);
                }
            }
        }
    }
    rows
}

fn strings<'a>(v: &'a Value, out: &mut BTreeSet<&'a str>) {
    match v {
        Value::Str(s) => {
            out.insert(s.as_str());
        }
        Value::Arr(a) => a.iter().for_each(|x| strings(x, out)),
        Value::Obj(m) => m.iter().for_each(|(_, x)| strings(x, out)),
        _ => {}
    }
}

/// A whole number of a row, 0 if it has none.
fn num(row: &Value, key: &str) -> i64 {
    row.get(key).and_then(Value::as_i64).unwrap_or(0)
}

fn string<'a>(row: &'a Value, key: &str) -> &'a str {
    row.get(key).and_then(Value::as_str).unwrap_or("")
}

fn is_true(row: &Value, key: &str) -> bool {
    row.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// The keys of an object of a row (`{"PROMOTION_ORC": true}`).
fn keys(row: &Value, key: &str) -> Vec<String> {
    row.get(key).and_then(Value::as_obj).unwrap_or(&[]).iter().map(|(k, _)| k.clone()).collect()
}

fn list(mut names: Vec<String>) -> String {
    names.sort();
    names.dedup();
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    }
}

impl World {
    fn load() -> World {
        let rows = load_rows();
        let mut at: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
        let mut types = BTreeSet::new();
        for (table, list) in &rows {
            let of = at.entry(table.clone()).or_default();
            for (i, row) in list.iter().enumerate() {
                if let Some(ty) = row.get("type").and_then(Value::as_str) {
                    of.insert(ty.to_string(), i);
                    types.insert(ty.to_string());
                }
            }
        }
        let texts: BTreeMap<String, String> =
            ffh_data::global().text.entries().map(|(k, v)| (k.to_string(), v.replace("\\n", "\n"))).collect();
        let tables = ffh_play::view::data::data(ffh_data::global()).get("tables").expect("the data's tables");
        let mut shown = BTreeMap::new();
        for &(table, kind) in TABLES {
            let list = tables.get(kind).and_then(Json::as_arr).unwrap_or_else(|| panic!("the data has no {kind}"));
            let of: BTreeMap<String, Shown> = list
                .iter()
                .map(|e| {
                    let s = |key: &str| e.get(key).and_then(Json::as_str).unwrap_or("").to_string();
                    let help = plain(&s("help"));
                    let own: Vec<&str> = help.split('\n').map(str::trim).collect();
                    let effects = plain(&s("effects"));
                    let lines = effects
                        .split('\n')
                        .filter(|l| !l.trim().is_empty() && !own.contains(&l.trim()))
                        .map(words)
                        .collect();
                    (s("type"), Shown { name: s("name"), lines })
                })
                .collect();
            shown.insert(table, of);
        }
        let mut living = BTreeSet::new();
        for (_, list) in tables.as_obj().unwrap_or(&[]) {
            for e in list.as_arr().unwrap_or(&[]) {
                if let Some(name) = e.get("name").and_then(Json::as_str) {
                    living.insert(words(name).join(" "));
                }
            }
        }
        let mut w = World {
            rows,
            at,
            shown,
            names: BTreeMap::new(),
            concepts: CONCEPTS.iter().map(|&(a, b)| (a.split(' ').collect(), b)).collect(),
            texts,
            gone: BTreeMap::new(),
            promotion_names: ["i", "ii", "iii", "some", "with", "all", "the", "these", "two"].iter().map(|s| s.to_string()).collect(),
            civic_names: ["some", "the", "global"].iter().map(|s| s.to_string()).collect(),
            types,
        };
        w.index_names();
        w.index_gone(&living);
        w
    }

    fn table(&self, table: &str) -> &[Value] {
        self.rows.get(table).map(|v| v.as_slice()).unwrap_or_default()
    }

    fn row(&self, e: &Entry) -> &Value {
        self.at.get(e.0).and_then(|t| t.get(&e.1)).map_or(&NULL, |&i| &self.rows[e.0][i])
    }

    fn promotion(&self, ty: &str) -> &Value {
        self.row(&("promotions", ty.to_string()))
    }

    fn name(&self, e: &Entry) -> &str {
        self.shown.get(e.0).and_then(|t| t.get(&e.1)).map_or("", |s| s.name.as_str())
    }

    /// The generated help's lines, as words.
    fn lines(&self, e: &Entry) -> &[Vec<String>] {
        self.shown.get(e.0).and_then(|t| t.get(&e.1)).map(|s| s.lines.as_slice()).unwrap_or_default()
    }

    fn requirements(&self, e: &Entry) -> Vec<&Vec<String>> {
        self.lines(e).iter().filter(|l| l.first().is_some_and(|w| w == "req" || w == "require" || w == "must")).collect()
    }

    /// Whether a requirement line of an entry has `name`, or the name of one of `es`.
    fn needs(&self, c: &Entry, name: &[String], es: &[Entry]) -> bool {
        self.requirements(c).iter().any(|l| has(l, name) || es.iter().any(|e| has(l, &words(self.name(e)))))
    }

    fn add_name(&mut self, table: &'static str, ty: &str, name: &str) {
        let w = words(name);
        if let Some(first) = w.first().cloned() {
            let item = (w, (table, ty.to_string()));
            let list = self.names.entry(first).or_default();
            if !list.contains(&item) {
                list.push(item);
            }
        }
    }

    fn index_names(&mut self) {
        let mut found: Vec<(&'static str, String, String)> = Vec::new();
        let mut promotion_names = Vec::new();
        for &table in NAMED {
            for row in self.table(table) {
                let ty = string(row, "type").to_string();
                let name = self.name(&(table, ty.clone())).to_string();
                if name.starts_with("TXT_KEY") {
                    continue;
                }
                if table == "promotions" {
                    promotion_names.push(words(&name).join(" "));
                    if row.get("training").is_some() {
                        found.push(("perks", ty, name));
                        continue;
                    }
                }
                let toks = tokenize(&name);
                if toks.len() == 1 && COMMON.contains(&toks[0].w.as_str()) {
                    continue;
                }
                // ("Fire" names the promotions Fire I, II and III)
                if table == "promotions" && toks.len() > 1 && ["i", "ii", "iii", "iv", "v"].contains(&toks[toks.len() - 1].w.as_str()) {
                    let family: Vec<&str> = toks[..toks.len() - 1].iter().map(|t| t.raw.as_str()).collect();
                    found.push((table, ty.clone(), name.clone()));
                    found.push((table, ty, family.join(" ")));
                } else {
                    found.push((table, ty, name));
                }
            }
        }
        for row in self.table("civilizations") {
            for key in ["short_description", "adjective"] {
                if let Some(text) = self.texts.get(string(row, key)) {
                    found.push(("civilizations", string(row, "type").to_string(), text.clone()));
                }
            }
        }
        found.extend(ALIASES.iter().map(|&(table, ty, name)| (table, ty.to_string(), name.to_string())));
        for (table, ty, name) in found {
            self.add_name(table, &ty, &name);
        }
        self.promotion_names.extend(promotion_names);
        for list in self.names.values_mut() {
            list.sort_by_key(|(w, _)| Reverse(w.len()));
        }
        for list in self.names.values() {
            for (w, e) in list {
                match e.0 {
                    "promotions" | "perks" => {
                        self.promotion_names.insert(w.join(" "));
                    }
                    "civics" => {
                        self.civic_names.insert(w.join(" "));
                    }
                    _ => {}
                }
            }
        }
        for row in self.rows.get("civic_options").map(|v| v.as_slice()).unwrap_or_default() {
            if let Some(text) = self.texts.get(string(row, "description")) {
                self.civic_names.insert(words(text).join(" "));
            }
        }
    }

    /// The names that were an entry's and are no row's: texts of a `TXT_KEY_<table>_<name>` key that
    /// no row uses.
    fn index_gone(&mut self, living: &BTreeSet<String>) {
        const OF: &[&str] = &["BUILDING", "UNIT", "TECH", "CIVIC", "PROMOTION", "PROJECT", "IMPROVEMENT", "BONUS", "SPELL"];
        const NOT_NAMES: &[&str] =
            &["_PEDIA", "_STRATEGY", "_HELP", "_DESC", "_TEXT", "_ADJECTIVE", "_QUOTE", "_MOD", "_SHORT"];
        let mut used = BTreeSet::new();
        for list in self.rows.values() {
            list.iter().for_each(|row| strings(row, &mut used));
        }
        let mut gone: BTreeMap<String, Vec<(Vec<String>, String)>> = BTreeMap::new();
        for (key, text) in &self.texts {
            let part: Vec<&str> = key.split('_').collect();
            if part.len() < 4
                || !OF.contains(&part[2])
                || used.contains(key.as_str())
                || NOT_NAMES.iter().any(|s| key.ends_with(*s))
                || text.contains(['[', '%', ':'])
                || text.chars().count() > 40
                || !text.chars().next().is_some_and(char::is_uppercase)
            {
                continue;
            }
            let w = words(text);
            let Some(first) = w.first().cloned() else { continue };
            if living.contains(&w.join(" ")) || (w.len() == 1 && (COMMON.contains(&first.as_str()) || self.names.contains_key(&first))) {
                continue;
            }
            let of = gone.entry(first).or_default();
            if !of.iter().any(|(x, _)| *x == w) {
                of.push((w, key.clone()));
            }
        }
        for list in gone.values_mut() {
            list.sort_by_key(|(w, _)| Reverse(w.len()));
        }
        self.gone = gone;
    }

    /// The longest name at `ws[i]` and the entries called so; `tables` limits what counts.
    fn names_at(&self, ws: &[String], i: usize, tables: Option<&[&str]>) -> (usize, Vec<Entry>) {
        let mut best = 0;
        let mut out = Vec::new();
        for (name, e) in self.names.get(&ws[i]).map(|v| v.as_slice()).unwrap_or_default() {
            if name.len() < best {
                break;
            }
            if !tables.map_or(e.0 != "perks", |t| t.contains(&e.0)) {
                continue;
            }
            if i + name.len() <= ws.len() && ws[i..i + name.len()] == name[..] {
                best = name.len();
                out.push(e.clone());
            }
        }
        (best, out)
    }

    fn concept_at(&self, ws: &[String], i: usize) -> Option<&'static str> {
        self.concepts.iter().find(|(phrase, _)| reads(ws, i, phrase)).map(|&(_, c)| c)
    }

    /// Every number of a phrase with what it counts: the concept that follows it before the next
    /// number or comma, else the one before it (the other way round after "by").
    fn values(&self, ws: &[String]) -> Vec<Counted> {
        let at: Vec<usize> = (0..ws.len()).filter(|&i| number(&ws[i]).is_some()).collect();
        let mut out = Vec::new();
        for (n, &i) in at.iter().enumerate() {
            let Some(mut num) = number(&ws[i]) else { continue };
            let end = at.get(n + 1).copied().unwrap_or(ws.len());
            let low = if n > 0 { at[n - 1] + 1 } else { 0 };
            let find = |places: &mut dyn Iterator<Item = usize>| -> Option<&'static str> {
                for j in places {
                    if ws[j] == "," {
                        return None;
                    }
                    if let Some(c) = self.concept_at(ws, j) {
                        return Some(c);
                    }
                }
                None
            };
            let ahead = find(&mut (i + 1..end.min(i + 8)));
            let back = find(&mut (low.max(i.saturating_sub(6))..i).rev());
            let concept = if i > 0 && ws[i - 1] == "by" { back.or(ahead) } else { ahead.or(back) };
            let concept = concept.map(|c| match c.strip_prefix('-') {
                Some(opposite) => {
                    num.value = -num.value;
                    opposite
                }
                None => c,
            });
            out.push(Counted { at: i, end, num, concept });
        }
        out
    }

    /// The unit classes a unit becomes in any number of upgrades.
    fn upgrades(&self, unit: &Entry) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![unit.clone()];
        while let Some(u) = todo.pop() {
            for class in keys(self.row(&u), "unit_class_upgrades") {
                if seen.insert(class.clone()) {
                    for row in self.table("units").iter().filter(|r| string(r, "class") == class) {
                        todo.push(("units", string(row, "type").to_string()));
                    }
                }
            }
        }
        seen
    }

    /// The promotions a unit starts with: its row's and those its help says it gets.
    fn free_promotions(&self, unit: &Entry) -> Vec<String> {
        let mut out = keys(self.row(unit), "free_promotions");
        for l in self.lines(unit).iter().filter(|l| reads(l, 0, &["start", "with"])) {
            for i in 2..l.len() {
                let (n, es) = self.names_at(l, i, Some(&["promotions"]));
                // (the whole name: "Combat" of "Combat II" would be all five)
                out.extend(es.into_iter().filter(|e| words(self.name(e)).as_slice() == &l[i..i + n]).map(|e| e.1));
            }
        }
        out
    }

    /// Whether a promotion the unit starts with (or the promotion itself) passes `test`.
    fn any_promotion(&self, e: &Entry, test: &dyn Fn(&Value) -> bool) -> bool {
        if e.0 == "units" {
            self.free_promotions(e).iter().any(|p| test(self.promotion(p)))
        } else {
            test(self.row(e))
        }
    }

    fn immune(&self, e: &Entry, what: &str) -> bool {
        let damage = format!("DAMAGE_{}", what.to_uppercase());
        let against = match what {
            "disease" => "PROMOTION_DISEASED",
            "plague" => "PROMOTION_PLAGUED",
            _ => "",
        };
        // (a promotion only the living can have is no danger to a unit that is not alive)
        let only_living = is_true(self.promotion(against), "prereq_alive");
        self.any_promotion(e, &|p| {
            p.get("damage_type_resists").is_some_and(|r| num(r, &damage) >= 100)
                || (what == "magic" && is_true(p, "immune_to_magic"))
                || (what == "fear" && is_true(p, "immune_to_fear"))
                || (!against.is_empty()
                    && (string(p, "promotion_immune1") == against
                        || string(p, "promotion_immune2") == against
                        || (only_living && is_true(p, "not_alive"))))
        }) || self.lines(e).iter().any(|l| has_word(l, "immune") && has_word(l, what))
    }

    fn has_ability(&self, unit: &Entry, ability: &str) -> bool {
        let row = self.row(unit);
        let promotion = |keys: &[&str]| self.any_promotion(unit, &|p| keys.iter().any(|k| num(p, k) > 0));
        match ability {
            "collateral damage" => num(row, "collateral_damage") > 0 || promotion(&["collateral_damage_change"]),
            "withdrawal" => num(row, "withdrawal_prob") > 0 || promotion(&["withdrawal_change"]),
            "see invisible" => {
                row.get("see_invisible").and_then(Value::as_arr).is_some_and(|a| !a.is_empty())
                    || self.any_promotion(unit, &|p| is_true(p, "see_invisible"))
            }
            "bombard" => num(row, "bombard_rate") > 0 || self.lines(unit).iter().any(|l| has_word(l, "bombard")),
            _ => panic!("no such ability: {ability}"),
        }
    }

    /// A unit's numbers under a stat's name: the moves are right without and with the promotions it
    /// starts with.
    fn stat(&self, unit: &Entry, stat: &str) -> Vec<i64> {
        let row = self.row(unit);
        match stat {
            "tier" => vec![num(row, stat)],
            "moves" => {
                let own = num(row, "moves");
                let more: i64 = keys(row, "free_promotions").iter().map(|p| num(self.promotion(p), "moves_change")).sum();
                vec![own, own + more]
            }
            // (A land unit's points in battle.)
            "attack" | "defense" | "magic" if row.get("battle_stats").is_some() => vec![row.get("battle_stats").map_or(0, |s| num(s, stat))],
            _ => vec![row.get("stats").map_or(0, |s| num(s, stat))],
        }
    }

    /// What an entry costs: its row's cost, and for a unit what the buildings that train it ask.
    fn costs(&self, e: &Entry) -> Vec<i64> {
        let mut out = vec![num(self.row(e), "cost")];
        if e.0 == "units" {
            for b in self.table("buildings") {
                for t in b.get("train_units").and_then(Value::as_arr).unwrap_or(&[]) {
                    if string(t, "unit") == e.1 {
                        out.push(num(t, "cost"));
                    }
                }
            }
        }
        out
    }

    /// How many of a unit or building a player may have (-1: any number).
    fn per_player(&self, e: &Entry) -> i64 {
        let (table, key) = if e.0 == "units" { ("unit_classes", "class") } else { ("building_classes", "building_class") };
        let class = self.row(&(table, string(self.row(e), key).to_string()));
        class.get("max_player_instances").and_then(Value::as_i64).unwrap_or(-1)
    }
}

/// A number and what it counts.
struct Counted {
    at: usize,
    /// Where the next number is.
    end: usize,
    num: Num,
    concept: Option<&'static str>,
}

impl Counted {
    fn is(&self, concept: &str, n: Num) -> bool {
        self.concept == Some(concept) && self.num.value == n.value && self.num.percent == n.percent
    }
}

// ---------------------------------------------------------------------------------------------
// Claims
// ---------------------------------------------------------------------------------------------

struct Claim {
    kind: &'static str,
    key: String,
    claim: String,
    holds: bool,
    /// What the data says.
    data: String,
    sentence: String,
}

/// What was read so far.
#[derive(Default)]
struct Found {
    claims: Vec<Claim>,
    /// Claims read and not judged, by the reason.
    skipped: BTreeMap<&'static str, usize>,
    /// Claims of each kind dropped because the entry they are about was not found: the sentences
    /// count as unread.
    lost: BTreeMap<&'static str, usize>,
    /// Sentences of rules texts, those with a number, and those no rule here read (whether it has
    /// a number, key, sentence).
    rules: usize,
    numbers: usize,
    unread: Vec<(bool, String, String)>,
    key: String,
    sentence: String,
}

impl Found {
    fn add(&mut self, kind: &'static str, claim: String, holds: bool, data: String) {
        self.claims.push(Claim { kind, key: self.key.clone(), claim, holds, data, sentence: self.sentence.clone() });
    }

    fn skip(&mut self, why: &'static str) {
        *self.skipped.entry(why).or_default() += 1;
    }

    /// A claim about any of `about`: of a text several entries share it is enough that it is right
    /// for one.
    fn judge(&mut self, kind: &'static str, about: &[Entry], claim: &str, holds: impl Fn(&Entry) -> bool, data: impl Fn(&Entry) -> String) {
        let Some(first) = about.first() else {
            *self.lost.entry(kind).or_default() += 1;
            return;
        };
        let said: Vec<String> = about.iter().take(3).map(|e| format!("{}: {}", e.1, data(e))).collect();
        self.add(kind, format!("{}: {claim}", first.1), about.iter().any(holds), said.join(" / "));
    }

    fn read(&self) -> usize {
        self.claims.len() + self.skipped.values().sum::<usize>()
    }
}

/// A text and the entries that show it.
struct Page<'w> {
    w: &'w World,
    key: &'w str,
    owners: Vec<Entry>,
    /// Only a pedia text: a story, whose lowercase words name no rule.
    lore: bool,
    /// Whether a story still states rules (civics', religions' and specialists' pages do).
    names_rules: bool,
    /// What a tech's text can be about besides the tech: the entries it makes available.
    unlocks: Vec<Entry>,
}

impl<'w> Page<'w> {
    fn new(w: &'w World, key: &'w str, shown: &[(Entry, &'static str)]) -> Page<'w> {
        let owners: Vec<Entry> = shown.iter().map(|(e, _)| e.clone()).collect();
        let lore = !shown.is_empty() && shown.iter().all(|(_, field)| *field == "civilopedia");
        let mut unlocks = Vec::new();
        for tech in owners.iter().filter(|e| e.0 == "techs") {
            for table in ["units", "buildings", "promotions", "projects"] {
                for row in w.table(table) {
                    if string(row, "prereq_tech") == tech.1 || string(row, "tech_prereq") == tech.1 {
                        unlocks.push((table, string(row, "type").to_string()));
                        for t in row.get("train_units").and_then(Value::as_arr).unwrap_or(&[]) {
                            unlocks.push(("units", string(t, "unit").to_string()));
                        }
                    }
                }
            }
        }
        let names_rules = !lore || owners.iter().any(|e| ["civics", "religions", "specialists"].contains(&e.0));
        Page { w, key, owners, lore, names_rules, unlocks }
    }

    fn own(&self, tables: &[&str]) -> Vec<Entry> {
        of_tables(&self.owners, tables)
    }

    /// Reads the text into `found`.
    fn read(&self, text: &str, found: &mut Found) {
        found.key = self.key.to_string();
        let mut before: Vec<Entry> = Vec::new();
        for sentence in sentences(text) {
            let toks = tokenize(&sentence);
            let known = found.read();
            found.sentence = sentence;
            let s = Sentence::new(self, &toks, &before, found);
            s.rules(found);
            s.numbers(found);
            s.list_line(found);
            let named = s.named;
            before.extend(named.into_iter().flat_map(|(_, _, es)| es));
            if !self.lore {
                let numbered = toks.iter().any(|t| number(&t.w).is_some());
                found.rules += 1;
                found.numbers += usize::from(numbered);
                if found.read() == known {
                    found.unread.push((numbered, self.key.to_string(), found.sentence.clone()));
                }
            }
        }
        for link in text.split("[LINK=").skip(1) {
            let ty = link.split(']').next().unwrap_or("");
            if ty != "literal" {
                found.sentence = format!("[LINK={ty}]");
                found.add("link", ty.to_string(), self.w.types.contains(ty), "no entry of that type".to_string());
            }
        }
    }
}

fn of_tables(es: &[Entry], tables: &[&str]) -> Vec<Entry> {
    es.iter().filter(|e| tables.contains(&e.0)).cloned().collect()
}

struct Sentence<'a> {
    w: &'a World,
    page: &'a Page<'a>,
    toks: &'a [Tok],
    ws: Vec<String>,
    /// The names in it: where, how many words, whose.
    named: Vec<(usize, usize, Vec<Entry>)>,
    /// Where it names an entry that is no more (its length: nowhere). What it says after that may
    /// be about that entry, and is not judged.
    gone: usize,
    /// The entries earlier sentences of the text name.
    before: &'a [Entry],
}

impl<'a> Sentence<'a> {
    fn new(page: &'a Page<'a>, toks: &'a [Tok], before: &'a [Entry], found: &mut Found) -> Sentence<'a> {
        let w = page.w;
        let ws: Vec<String> = toks.iter().map(|t| t.w.clone()).collect();
        let mut named = Vec::new();
        let mut gone = ws.len();
        let mut i = 0;
        while i < ws.len() {
            let (n, es) = w.names_at(&ws, i, None);
            if n > 0 {
                named.push((i, n, es));
                i += n;
                continue;
            }
            let mut step = 1;
            if page.names_rules {
                // An old entry's name: capitals, and more than a sentence's first word.
                for (name, key) in w.gone.get(&ws[i]).map(|v| v.as_slice()).unwrap_or_default() {
                    let n = name.len();
                    if i + n <= ws.len()
                        && ws[i..i + n] == name[..]
                        && (n > 1 || i > 0)
                        && toks[i..i + n].iter().all(|t| t.capital() || ["of", "the", "and"].contains(&t.w.as_str()))
                    {
                        found.add("no such entry", name.join(" "), false, format!("{key} is the name of no row"));
                        gone = gone.min(i);
                        step = n;
                        break;
                    }
                }
            }
            i += step;
        }
        let s = Sentence { w, page, toks, ws, named, gone, before };
        if page.names_rules {
            s.unknown_names(found);
        }
        s
    }

    /// "the X promotion", "the X civic": some end of the capitalised words before it is a name.
    fn unknown_names(&self, found: &mut Found) {
        for (j, word) in self.ws.iter().enumerate() {
            let known = match word.as_str() {
                "promotion" => &self.w.promotion_names,
                "civic" => &self.w.civic_names,
                _ => continue,
            };
            let mut a = j;
            while a > 0 && self.toks[a - 1].capital() {
                a -= 1;
            }
            // ("Wonder promotion": a kind of promotion, one a unit; docs/PROMOTIONS.md.)
            if a < j && self.ws[j - 1] != "wonder" && j <= self.gone && !(a..j).any(|b| known.contains(&self.ws[b..j].join(" "))) {
                found.add("no such entry", self.ws[a..=j].join(" "), false, format!("no {word} of that name"));
            }
        }
    }

    /// The word at `i`, "" past the end.
    fn at(&self, i: usize) -> &str {
        self.ws.get(i).map_or("", |w| w.as_str())
    }

    /// The word `n` before `i`, "" before the start.
    fn back(&self, i: usize, n: usize) -> &str {
        if n > i {
            ""
        } else {
            self.at(i - n)
        }
    }

    /// The `n` words before `i`.
    fn just_before(&self, i: usize, n: usize) -> &[String] {
        &self.ws[i.saturating_sub(n)..i]
    }

    fn negated(&self, i: usize, n: usize) -> bool {
        self.just_before(i, n).iter().any(|w| NEGATIONS.contains(&w.as_str()))
    }

    /// What the claim at `i` is about: the entry of `tables` its sentence opens with, else those
    /// that show the text. A concept page (and a text of no entry) has no such owner: there it is
    /// the last one named before.
    fn subject(&self, tables: &[&str], i: usize) -> Vec<Entry> {
        let owners = &self.page.owners;
        if i > self.gone && !owners.is_empty() {
            return Vec::new();
        }
        let mut near = self.named.iter().filter(|(at, _, _)| *at < i).map(|(at, _, es)| (*at, of_tables(es, tables))).filter(|(_, es)| !es.is_empty());
        let own = self.page.own(tables);
        if own.is_empty() {
            let concept = owners.is_empty() || self.page.key.starts_with("TXT_KEY_CONCEPT_");
            return if concept { near.last().map(|(_, es)| es).unwrap_or_default() } else { own };
        }
        match near.next() {
            Some((at, es)) if at <= 1 && !es.iter().any(|e| own.contains(e)) => es,
            _ => own,
        }
    }

    /// Everything of `tables` the claim at `i` can be about: named before it, the text's own, what
    /// its tech makes available; else what the sentences before it name.
    fn candidates(&self, tables: &[&str], i: usize) -> Vec<Entry> {
        let mut out: Vec<Entry> = self.named.iter().filter(|(at, _, _)| *at < i).flat_map(|(_, _, es)| of_tables(es, tables)).collect();
        out.extend(self.page.own(tables));
        out.extend(of_tables(&self.page.unlocks, tables));
        if out.is_empty() {
            out = of_tables(self.before, tables);
        }
        out
    }

    /// The names of `tables` in the list that starts at `i` ("A, B, and C"; `also`: other words it
    /// may hold), and where it ends.
    fn listed(&self, mut i: usize, tables: &[&str], also: &[&str]) -> (Vec<(String, Vec<Entry>)>, usize) {
        let mut out = Vec::new();
        while i < self.ws.len() {
            let (n, es) = self.w.names_at(&self.ws, i, Some(tables));
            if n > 0 {
                out.push((self.ws[i..i + n].join(" "), es));
                i += n;
            } else if [",", "and", "or", "the", "a", "an", "their", "both"].contains(&self.at(i)) || also.contains(&self.at(i)) {
                i += 1;
            } else {
                break;
            }
        }
        (out, i)
    }

    /// The claims a word opens.
    fn rules(&self, found: &mut Found) {
        for i in 0..self.ws.len() {
            self.civic_rule(i, found);
            self.upgrade(i, found);
            self.promotions(i, found);
            self.immunity(i, found);
            self.requirement(i, found);
            self.required(i, found);
            self.unit_number(i, found);
            self.other_rule(i, found);
        }
    }

    fn civic_rule(&self, i: usize, found: &mut Found) {
        let w = self.w;
        // "unlimited Artists", "as many scientists": the specialists a civic lifts the limit of.
        if self.at(i) == "unlimited" || (self.at(i) == "many" && self.back(i, 1) == "as") {
            for (name, es) in self.listed(i + 1, &["specialists"], &[]).0 {
                found.judge(
                    "unlimited specialists",
                    &self.subject(&["civics"], i),
                    &format!("unlimited {name}"),
                    |c| w.row(c).get("specialist_valids").is_some_and(|v| es.iter().any(|e| is_true(v, &e.1))),
                    |c| format!("specialist_valids {}", list(keys(w.row(c), "specialist_valids"))),
                );
            }
        }
        for (phrase, hurry) in [
            (&["spend", "gold"][..], "HURRY_GOLD"),
            (&["sacrifice", "population"][..], "HURRY_POPULATION"),
            (&["production", "with", "population"][..], "HURRY_POPULATION"),
        ] {
            if reads(&self.ws, i, phrase) {
                let mut about = self.subject(&["civics"], i);
                if about.is_empty() && self.page.owners.is_empty() {
                    about = self.named.iter().flat_map(|(_, _, es)| of_tables(es, &["civics"])).collect();
                }
                found.judge(
                    "hurry",
                    &about,
                    hurry,
                    |c| w.row(c).get("hurrys").is_some_and(|h| is_true(h, hurry)),
                    |c| format!("hurrys {}", list(keys(w.row(c), "hurrys"))),
                );
            }
        }
        if self.at(i) == "draft" {
            found.judge(
                "draft",
                &self.subject(&["civics"], i),
                "can draft",
                |c| num(w.row(c), "max_conscript") > 0,
                |_| "no max_conscript".to_string(),
            );
        }
    }

    /// "upgraded to a Mage", "are upgrades to Soldiers".
    fn upgrade(&self, i: usize, found: &mut Found) {
        let w = self.w;
        if !["upgrade", "upgraded"].contains(&self.at(i)) || !["to", "into"].contains(&self.at(i + 1)) || self.negated(i, 3) {
            return;
        }
        let from = ["are", "is"].contains(&self.back(i, 1));
        let by_itself = has_word(self.just_before(i, 3), "automatically");
        for (name, es) in self.listed(i + 2, &["units"], &["any", "of", "powerful", "full"]).0 {
            let mut about = self.subject(&["units"], i);
            // (a unit's text that says what becomes it: the unit named before)
            if about.iter().any(|e| es.contains(e)) {
                about.clear();
            }
            let near: Vec<Vec<Entry>> = self
                .named
                .iter()
                .filter(|(at, _, _)| *at < i)
                .map(|(_, _, xs)| of_tables(xs, &["units"]).into_iter().filter(|e| !es.contains(e)).collect::<Vec<_>>())
                .filter(|xs| !xs.is_empty())
                .collect();
            if about.is_empty() {
                about = near.last().cloned().unwrap_or_default();
            }
            let hooked = |e: &Entry| w.row(e).as_obj().unwrap_or(&[]).iter().any(|(k, _)| k.starts_with("python"));
            if by_itself && near.iter().flatten().any(hooked) {
                found.skip("an upgrade made by the unit's hook in the code");
                continue;
            }
            let class = |e: &Entry| string(w.row(e), "class").to_string();
            let claim = format!("{} {name}", if from { "comes from" } else { "upgrades to" });
            found.judge(
                "upgrades",
                &about,
                &claim,
                |c| {
                    if from {
                        es.iter().any(|e| w.upgrades(e).contains(&class(c)))
                    } else {
                        let to = w.upgrades(c);
                        es.iter().any(|e| to.contains(&class(e)))
                    }
                },
                |c| format!("in any number of upgrades: {}", list(w.upgrades(c).into_iter().collect())),
            );
        }
    }

    /// "starts with Combat I and Hero", "has the Marksman promotion".
    fn promotions(&self, i: usize, found: &mut Found) {
        let w = self.w;
        let start = reads(&self.ws, i, &["start", "with"]);
        let has = ["have", "has"].contains(&self.at(i)) && has_word(&self.ws[i..self.ws.len().min(i + 7)], "promotion");
        if !(start || has) || has_word(&self.ws[..i], "if") || self.negated(i, 2) {
            return;
        }
        let (names, end) = self.listed(if start { i + 2 } else { i + 1 }, &["promotions", "perks"], &["rare", "level", "promotion"]);
        if !start && self.back(end, 1) != "promotion" {
            return;
        }
        for (name, es) in names {
            found.judge(
                "starts with",
                &self.subject(&["units"], i),
                &format!("starts with {name}"),
                |c| w.free_promotions(c).iter().any(|p| es.iter().any(|e| e.1 == *p)),
                |c| format!("free promotions {}", list(w.free_promotions(c))),
            );
        }
    }

    fn immunity(&self, i: usize, found: &mut Found) {
        let w = self.w;
        if !reads(&self.ws, i, &["immune", "to"]) || self.negated(i, 3) {
            return;
        }
        let mut k = i + 2;
        while IMMUNITIES.contains(&self.at(k)) || [",", "and", "spell", "damage", "all"].contains(&self.at(k)) {
            let what = self.at(k);
            k += 1;
            if !IMMUNITIES.contains(&what) {
                continue;
            }
            let about = if !self.page.own(&["units"]).is_empty() {
                self.subject(&["units"], i)
            } else if !self.page.own(&["civilizations"]).is_empty() {
                Vec::new()
            } else {
                let mut es = self.page.own(&["promotions"]);
                es.extend(of_tables(&self.page.unlocks, &["units", "promotions"]));
                es
            };
            found.judge(
                "immune",
                &about,
                &format!("immune to {what}"),
                |c| w.immune(c, what),
                |c| if c.0 == "units" { format!("free promotions {}", list(w.free_promotions(c))) } else { "its row has no such immunity".to_string() },
            );
        }
    }

    /// "Requires an Elder Council", "does not require Copper": against the generated requirement
    /// lines.
    fn requirement(&self, i: usize, found: &mut Found) {
        const STOP: &[&str] =
            &["that", "to", "in", "which", "when", "before", "but", "than", "instead", "so", "like", "just", "only"];
        let w = self.w;
        if !["require", "req"].contains(&self.at(i)) {
            return;
        }
        let no = self.negated(i, 2) || self.at(i + 1) == "neither";
        let mut k = i + 1;
        while k < self.ws.len() && !STOP.contains(&self.at(k)) {
            let (n, es) = w.names_at(&self.ws, k, Some(NEEDED));
            if n == 0 {
                k += 1;
                continue;
            }
            let name = &self.ws[k..k + n];
            // (a story's "a good natural harbor": a rule names the entry with a capital)
            let story = self.page.lore && !self.toks[k].capital();
            k += n;
            if story {
                continue;
            }
            let about: Vec<Entry> = self
                .subject(NEEDING, i)
                .into_iter()
                .filter(|e| !es.contains(e))
                .collect();
            let needs = |c: &Entry| w.needs(c, name, &es);
            let hooked = about.first().is_some_and(|e| ["spells", "projects", "promotions"].contains(&e.0));
            if !no && hooked && !about.iter().any(needs) {
                found.skip("a requirement only the code checks");
                continue;
            }
            found.judge(
                "requires",
                &about,
                &format!("{} {}", if no { "does not need" } else { "needs" }, name.join(" ")),
                |c| needs(c) != no,
                |c| format!("requirements {}", list(w.requirements(c).iter().map(|l| l.join(" ")).collect())),
            );
        }
    }

    /// "The Ashen Veil state religion required".
    fn required(&self, i: usize, found: &mut Found) {
        let w = self.w;
        if self.at(i) != "required" || self.negated(i, 2) {
            return;
        }
        let Some((at, n)) = self.named.iter().map(|(at, n, _)| (*at, *n)).filter(|(at, n)| at + n <= i).last() else { return };
        if self.ws[at + n..i].iter().any(|x| x != "state" && x != "religion") {
            return;
        }
        let name = &self.ws[at..at + n];
        let es = w.names_at(&self.ws, at, Some(NEEDED)).1;
        if es.is_empty() {
            return;
        }
        found.judge(
            "requires",
            &self.subject(NEEDING, i),
            &format!("needs {}", name.join(" ")),
            |c| w.needs(c, name, &es),
            |c| format!("requirements {}", list(w.requirements(c).iter().map(|l| l.join(" ")).collect())),
        );
    }

    /// The numbers of a unit or building: how many a player may have, its stats, cost and level.
    fn unit_number(&self, i: usize, found: &mut Found) {
        let w = self.w;
        let word = NUMBER_WORDS.iter().position(|n| *n == self.at(i)).map(|n| n as i64 + 1);
        let digits = number(self.at(i)).filter(|n| !n.signed && !n.percent).map(|n| n.value);
        let Some(m) = word.or(digits) else { return };
        let (one, two, next) = (self.back(i, 1), self.back(i, 2), self.at(i + 1));
        let only = two == "only" && one == "have";
        if only
            || (self.back(i, 3) == "national" && two == "unit" && one == ",")
            || [("national", ","), ("national", "limit"), ("limit", "of")].contains(&(two, one))
            || (next == "per" && self.at(i + 2) == "player")
        {
            let mut about: Vec<Entry> = Vec::new();
            if only {
                about = self.listed(i + 1, &["units", "buildings"], &[]).0.into_iter().flat_map(|(_, es)| es).collect();
            }
            if about.is_empty() {
                about = self.candidates(&["units", "buildings"], i);
            }
            found.judge("limit", &about, &format!("{m} per player"), |c| w.per_player(c) == m, |c| w.per_player(c).to_string());
        }
        if digits.is_none() {
            return;
        }
        // "110 HP, 50 ATK, 12 DEF" (not "4 soldiers of 30 HP each", nor a unit healed to 1 HP).
        // (The 5 of "+2.5 ATK" is no number of its own.)
        let after = match next {
            _ if one == "." || number(one).is_some() => None,
            "hp" if m > 10 && self.at(i + 2) != "each" => Some("hp"),
            "atk" => Some("attack"),
            "def" => Some("defense"),
            "mag" if one != "every" && one != "per" => Some("magic"),
            _ => None,
        };
        let stat = match one {
            _ if after.is_some() => after,
            "hp" | "attack" | "magic" | "speed" if next != "damage" => Some(one),
            "defence" | "defense" => Some("defense"),
            "tier" => Some("tier"),
            _ if next == "move" && !["at", "have", "by", "cost"].contains(&one) && self.at(i + 2) != "les" => Some("moves"),
            _ => None,
        };
        if let Some(stat) = stat {
            found.judge(
                "stat",
                &self.candidates(&["units"], i),
                &format!("{stat} {m}"),
                |c| w.stat(c, stat).contains(&m),
                |c| w.stat(c, stat).last().map_or(String::new(), |v| v.to_string()),
            );
        }
        if next == "hammer" && !["per", "every"].contains(&one) && self.at(i + 2) != "it" {
            let costs = |c: &Entry| w.costs(c).iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" or ");
            found.judge("cost", &self.candidates(&["units", "buildings", "projects"], i), &format!("costs {m}"), |c| w.costs(c).contains(&m), costs);
        }
        if next == "level" || (one == "level" && (next == "or" || two == "from")) {
            let level = |e: &Entry| num(w.row(e), "min_level");
            let to = (0..self.ws.len()).rev().find(|&k| ["upgrade", "upgraded"].contains(&self.at(k)) && ["to", "into"].contains(&self.at(k + 1)));
            let mut about: Vec<Entry> = Vec::new();
            if let Some(k) = to {
                about = self.listed(k + 2, &["units"], &[]).0.into_iter().flat_map(|(_, es)| es).collect();
            }
            if about.is_empty() {
                about = self.candidates(&["promotions"], self.ws.len()).into_iter().filter(|e| level(e) > 0).collect();
            }
            if about.is_empty() {
                about = self.page.own(&["units"]).into_iter().filter(|e| level(e) > 0).collect();
            }
            found.judge("level", &about, &format!("level {m}"), |c| level(c) == m, |c| level(c).to_string());
        }
        if next == "armageddon" && has_word(&self.ws[..i], "require") {
            let counter = |c: &Entry| num(w.row(c), "prereq_global_counter");
            found.judge("counter", &self.page.own(&["projects", "units"]), &format!("counter {m}"), |c| counter(c) == m, |c| counter(c).to_string());
        }
    }

    fn other_rule(&self, i: usize, found: &mut Found) {
        let w = self.w;
        // "Allows the Moat (coastal cities)": what a tech makes available names it as its tech. Only
        // the first name: the rest describes it ("Allows the Pioneer: a worker with ...").
        let techs = self.page.own(&["techs"]);
        if self.at(i) == "allow" && !techs.is_empty() {
            let what = self.listed(i + 1, &["units", "buildings", "promotions", "projects", "civics"], &["process", "civic"]).0;
            if let Some((name, es)) = what.first() {
                let tech = |e: &Entry| -> String {
                    let row = w.row(e);
                    let ty = string(row, "prereq_tech");
                    let ty = if ty.is_empty() { string(row, "tech_prereq") } else { ty };
                    ty.to_string()
                };
                found.judge(
                    "allows",
                    &techs,
                    &format!("allows {name}"),
                    |c| es.iter().any(|e| tech(e) == c.1),
                    |_| es.iter().map(|e| format!("{} needs {:?}", e.1, tech(e))).collect::<Vec<_>>().join(", "),
                );
            }
        }
        // "can only join the Ashen Veil"
        if self.at(i) == "join" && has_word(self.just_before(i, 2), "only") {
            for (name, es) in self.listed(i + 1, &["religions"], &[]).0 {
                found.judge(
                    "joins only",
                    &self.subject(&["units"], i),
                    &format!("joins only {name}"),
                    |c| es.iter().any(|e| ["state_religion", "prereq_religion"].iter().any(|k| string(w.row(c), k) == e.1)),
                    |c| format!("state_religion {:?}", string(w.row(c), "state_religion")),
                );
            }
        }
        // "On completion, casts Raging Seas": a world ritual's spell.
        if ["trigger", "cast"].contains(&self.at(i)) && has_word(&self.ws[..i], "completion") {
            for (name, es) in self.listed(i + 1, &["spells"], &[]).0 {
                found.judge(
                    "ritual",
                    &self.page.own(&["projects"]),
                    &format!("casts {name}"),
                    |c| es.iter().any(|e| string(w.row(e), "ritual_charge") == c.1),
                    |_| "no spell of that name has it as its ritual_charge".to_string(),
                );
            }
        }
        if self.at(i) == "affinity" {
            for k in i + 1..(i + 8).min(self.ws.len()) {
                let (n, es) = w.names_at(&self.ws, k, Some(&["bonuses"]));
                if n > 0 && self.at(k + n - 1) == "mana" && self.at(k) != "mana" {
                    let has = |row: &Value| row.get("bonus_affinities").is_some_and(|a| es.iter().any(|e| a.get(&e.1).is_some()));
                    found.judge(
                        "affinity",
                        &self.subject(&["units"], i),
                        &format!("affinity with {}", self.at(k)),
                        |c| has(w.row(c)) || w.any_promotion(c, &|p| has(p)),
                        |c| format!("bonus_affinities {}", list(keys(w.row(c), "bonus_affinities"))),
                    );
                    break;
                }
            }
        }
        // "replaces the Scout", "their version of the Swordsman": the same class.
        let replaces = self.at(i) == "replace";
        if replaces || reads(&self.ws, i, &["version", "of", "the"]) {
            let class = |e: &Entry| string(w.row(e), if e.0 == "units" { "class" } else { "building_class" }).to_string();
            for (name, es) in self.listed(if replaces { i + 1 } else { i + 3 }, &["units", "buildings"], &[]).0 {
                found.judge(
                    "replaces",
                    &self.subject(&["units", "buildings"], i),
                    &format!("replaces {name}"),
                    |c| es.iter().any(|e| class(e) == class(c)),
                    class,
                );
            }
        }
        if !self.page.lore {
            for phrase in ABILITIES {
                if reads(&self.ws, i, phrase) && !self.negated(i, 4) {
                    let ability = phrase.join(" ");
                    found.judge(
                        "ability",
                        &self.subject(&["units"], i),
                        &ability,
                        |c| w.has_ability(c, &ability),
                        |_| "neither its row nor its promotions have it".to_string(),
                    );
                }
            }
        }
    }

    /// "+20% Gold", "+1 Happy from Market": a generated line of the entry has the same number of
    /// the same thing.
    fn numbers(&self, found: &mut Found) {
        let w = self.w;
        for v in w.values(&self.ws) {
            let Some(concept) = v.concept else { continue };
            // (an unsigned number of these is a unit's stat, or a story)
            if !v.num.signed && (!v.num.percent || ["attack", "defence", "hp", "damage"].contains(&concept)) {
                continue;
            }
            let about = self.subject(&["civics", "buildings", "specialists", "units", "religions"], v.at);
            let same = |c: &Entry| -> Vec<&'a Vec<String>> {
                w.lines(c).iter().filter(|l| w.values(l).iter().any(|x| x.is(concept, v.num))).collect()
            };
            let data = |c: &Entry| {
                let lines: Vec<String> =
                    w.lines(c).iter().filter(|l| w.values(l).iter().any(|x| x.concept == Some(concept))).map(|l| l.join(" ")).collect();
                if lines.is_empty() {
                    format!("nothing about {concept}")
                } else {
                    lines.join(" / ")
                }
            };
            let said = format!("{} {concept}", self.at(v.at));
            found.judge("value", &about, &said, |c| !same(c).is_empty(), data);
            // The source it names stands in that line.
            if let Some(k) = (v.at + 1..v.end).find(|&k| ["from", "per", "with"].contains(&self.at(k))) {
                for (name, es) in self.listed(k + 1, &["buildings", "improvements", "bonuses", "features"], &[]).0 {
                    if about.iter().any(|c| !same(c).is_empty()) {
                        found.judge(
                            "value",
                            &about,
                            &format!("{said} from {name}"),
                            |c| same(c).iter().any(|l| es.iter().any(|e| has(l, &words(w.name(e))))),
                            data,
                        );
                    }
                }
            }
        }
    }

    /// The lines of a list: what a state religion gives ("Crusader (unit)"), the civilizations'
    /// world spells ("Lanun- Raging Seas").
    fn list_line(&self, found: &mut Found) {
        let w = self.w;
        let Some((0, n, es)) = self.named.first().map(|(i, n, es)| (*i, *n, es)) else { return };
        let len = self.ws.len();
        if let Some(religion) = self.page.own(&["religions"]).first() {
            if n + 2 < len && self.at(n) == "," && self.at(len - 1) == "," {
                let table = match self.at(len - 2) {
                    "unit" => "units",
                    "building" => "buildings",
                    "civic" => "civics",
                    "technology" => "techs",
                    _ => return,
                };
                let what: Vec<Entry> = w.names_at(&self.ws, 0, Some(&[table])).1.into_iter().take(1).collect();
                found.judge(
                    "state religion gives",
                    &what,
                    &religion.1,
                    |c| ["state_religion", "prereq_religion", "religion_type"].iter().any(|k| string(w.row(c), k) == religion.1),
                    |_| "its row does not name the religion".to_string(),
                );
            }
        }
        if self.page.key == "TXT_KEY_CONCEPT_WORLD_SPELLS_PEDIA" && found.sentence.contains("- ") && n < len {
            let spell = &self.ws[n..];
            let rituals: Vec<Entry> = w
                .table("projects")
                .iter()
                .filter(|r| is_true(r, "world_ritual") && es.iter().any(|e| string(r, "prereq_civilization") == e.1))
                .map(|r| ("projects", string(r, "type").to_string()))
                .collect();
            let name = |c: &Entry| words(w.name(c));
            found.judge("world spell", &rituals, &spell.join(" "), |c| has(&name(c), spell) || has(spell, &name(c)), |c| name(c).join(" "));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Which texts
// ---------------------------------------------------------------------------------------------

/// The texts some entry shows, in the order of the tables, with the entries and the fields.
fn shown_texts(w: &World) -> Vec<(&str, Vec<(Entry, &'static str)>)> {
    let mut out: Vec<(&str, Vec<(Entry, &'static str)>)> = Vec::new();
    let mut at: BTreeMap<&str, usize> = BTreeMap::new();
    for &(table, _) in TABLES {
        for row in w.table(table) {
            for field in ["strategy", "help", "civilopedia"] {
                let Some((key, _)) = w.texts.get_key_value(string(row, field)) else { continue };
                if key.contains("PLACEHOLDER") {
                    continue;
                }
                let i = *at.entry(key.as_str()).or_insert_with(|| {
                    out.push((key.as_str(), Vec::new()));
                    out.len() - 1
                });
                out[i].1.push(((table, string(row, "type").to_string()), field));
            }
        }
    }
    out
}

/// The concept pages and hints of the text table that no entry shows. Nothing reads them, so what
/// they say wrong is counted and does not fail.
fn unshown_texts<'w>(w: &'w World, shown: &[(&str, Vec<(Entry, &'static str)>)]) -> Vec<&'w str> {
    let keys: BTreeSet<&str> = shown.iter().map(|(k, _)| *k).collect();
    w.texts
        .keys()
        .map(|k| k.as_str())
        .filter(|k| !keys.contains(k))
        .filter(|k| {
            (k.starts_with("TXT_KEY_CONCEPT_") && k.ends_with("_PEDIA") && !k.contains("HISTORY") && !k.contains("SOMNIUM"))
                || k.starts_with("TXT_KEY_HINT_")
        })
        .collect()
}

/// The list of known failures: (kind, key, claim) -> reason.
fn allowed() -> BTreeMap<(&'static str, &'static str, &'static str), &'static str> {
    let mut out = BTreeMap::new();
    for (n, line) in ALLOWED.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let part: Vec<&str> = line.split('\t').collect();
        assert!(part.len() == 4 && !part[3].trim().is_empty(), "audit_text_allow.txt:{}: not kind, key, claim, reason", n + 1);
        assert!(out.insert((part[0], part[1], part[2]), part[3]).is_none(), "audit_text_allow.txt:{}: listed twice", n + 1);
    }
    out
}

#[test]
fn what_the_texts_say_is_what_the_data_does() {
    let w = world();
    let all = std::env::var("AUDIT_TEXT_ALL").is_ok();
    let shown = shown_texts(w);
    let mut found = Found::default();
    for (key, entries) in &shown {
        Page::new(w, key, entries).read(&w.texts[*key], &mut found);
    }

    // What was read.
    let mut count: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for c in &found.claims {
        let n = count.entry(c.kind).or_default();
        n.0 += 1;
        n.1 += usize::from(!c.holds);
    }
    println!("{} texts shown by an entry, {} claims read:", shown.len(), found.claims.len());
    for (kind, (n, bad)) in &count {
        println!("  {kind:<24}{n:>5}{bad:>5} wrong");
    }
    for (why, n) in &found.skipped {
        println!("  not judged, {why}: {n}");
    }
    for (kind, n) in &found.lost {
        println!("  not judged, what it is about was not found ({kind}): {n}");
    }
    let numbered = found.unread.iter().filter(|(numbered, _, _)| *numbered).count();
    println!("  sentences outside the stories: {}, of them no claim read: {}", found.rules, found.unread.len());
    println!("  those with a number: {}, of them no claim read: {numbered}", found.numbers);
    if all {
        for (numbered, key, s) in &found.unread {
            println!("    unread{} {key}: {s}", if *numbered { " number" } else { "" });
        }
    }

    // The pages nothing shows.
    let unshown = unshown_texts(w, &shown);
    let mut hidden = Found::default();
    for key in &unshown {
        Page::new(w, key, &[]).read(&w.texts[*key], &mut hidden);
    }
    println!(
        "{} concept pages and hints shown nowhere: {} claims, {} wrong (not a failure)",
        unshown.len(),
        hidden.claims.len(),
        hidden.claims.iter().filter(|c| !c.holds).count()
    );
    if all {
        for c in hidden.claims.iter().filter(|c| !c.holds) {
            println!("    {}\t{}\t{}\t({})", c.kind, c.key, c.claim, c.data);
        }
    }
    println!("{} other texts of the table are not read here", w.texts.len() - shown.len() - unshown.len());

    // Against the list.
    let allowed = allowed();
    let mut wrong: BTreeMap<(&str, &str, &str), &Claim> = BTreeMap::new();
    for c in found.claims.iter().filter(|c| !c.holds) {
        wrong.entry((c.kind, c.key.as_str(), c.claim.as_str())).or_insert(c);
    }
    let untriaged = allowed.values().filter(|r| r.starts_with("UNTRIAGED:")).count();
    println!("{} listed in audit_text_allow.txt, {untriaged} of them UNTRIAGED", allowed.len());
    let mut problems = Vec::new();
    for (id, c) in &wrong {
        if !allowed.contains_key(id) {
            problems.push(format!("{}\t{}\t{}\n    text: {}\n    data: {}", c.kind, c.key, c.claim, c.sentence, c.data));
        }
    }
    for (kind, key, claim) in allowed.keys() {
        if !wrong.contains_key(&(*kind, *key, *claim)) {
            problems.push(format!("{kind}\t{key}\t{claim}\n    listed in audit_text_allow.txt, and no longer wrong or no longer said: remove the line"));
        }
    }
    for &(kind, floor) in FLOORS {
        let n = count.get(kind).map_or(0, |n| n.0);
        if n < floor {
            problems.push(format!("only {n} claims of the kind \"{kind}\" were read, {floor} expected: the parser lost them, or the texts say it less often now: then lower the floor"));
        }
    }
    assert!(
        problems.is_empty(),
        "{} claims of the texts to correct, or to list in crates/ffh-play/tests/audit_text_allow.txt with a reason (tabs between the fields):\n{}",
        problems.len(),
        problems.join("\n")
    );
}

// ---------------------------------------------------------------------------------------------
// The parser
// ---------------------------------------------------------------------------------------------

/// The claims of a made-up text of `entry`: (claim, whether it holds).
fn read_as(entry: Entry, field: &'static str, text: &str) -> Vec<(String, bool)> {
    let mut found = Found::default();
    Page::new(world(), "TXT_KEY_TEST", &[(entry, field)]).read(text, &mut found);
    found.claims.into_iter().map(|c| (c.claim, c.holds)).collect()
}

fn civic(ty: &str) -> Entry {
    ("civics", ty.to_string())
}

/// The game has no concept pages, so a link to one leads nowhere: neither the texts the entries show
/// nor the lines the help is generated from may have one.
#[test]
fn no_text_links_to_a_concept_page() {
    let dead: Vec<&String> = world().texts.iter().filter(|(_, text)| text.contains("[LINK=CONCEPT_")).map(|(key, _)| key).collect();
    assert!(dead.is_empty(), "{dead:?}");
}

#[test]
fn words_are_compared_in_the_singular() {
    assert_eq!(words("The Axemen's cities (6th level), +25% & -1"), ["the", "axeman", "city", ",", "6", "level", ",", ",", "+25%", "and", "-1"]);
    assert_eq!(plain("a[NEWLINE]+1[ICON_HAPPY]from [LINK=BUILDING_INN]Inn[\\LINK]"), "a\n+1 happiness from Inn");
    assert_eq!(sentences("One. Two 1.5 three![NEWLINE]Four"), ["One.", "Two 1.5 three!", "Four"]);
}

#[test]
fn a_civic_that_lifts_no_limit_is_caught() {
    // The case this check was built for: the text of FFH2's Caste System on this game's.
    let text = "You may assign unlimited artist, scientist, and merchant specialists in your cities.";
    let (caste, guilds) = (civic("CIVIC_CASTE_SYSTEM"), civic("CIVIC_GUILDS"));
    let lifts = |c: &Entry, s: &str| world().row(c).get("specialist_valids").is_some_and(|v| is_true(v, s));
    for c in [caste, guilds] {
        let claims = read_as(c.clone(), "strategy", text);
        let expected = [("artist", "SPECIALIST_ARTIST"), ("scientist", "SPECIALIST_SCIENTIST"), ("merchant", "SPECIALIST_MERCHANT")]
            .map(|(name, ty)| (format!("{}: unlimited {name}", c.1), lifts(&c, ty)));
        assert_eq!(claims, expected);
    }
    // The specialists' concept page says it too: there the civic is the one its sentence names.
    let mut found = Found::default();
    let page = "The Caste System civic allows you to create as many Merchant, Scientist, and Artist specialists in a city as you desire.";
    Page::new(world(), "TXT_KEY_CONCEPT_SPECIALISTS_PEDIA", &[(("specialists", "SPECIALIST_ARTIST".to_string()), "civilopedia")]).read(page, &mut found);
    let claims: Vec<&str> = found.claims.iter().map(|c| c.claim.as_str()).collect();
    assert_eq!(claims, ["merchant", "scientist", "artist"].map(|s| format!("CIVIC_CASTE_SYSTEM: unlimited {s}")));
}

/// "Can spend gold to finish production": the civic's `hurrys`.
#[test]
fn a_civic_that_rushes_nothing_is_caught() {
    for (c, holds) in [("CIVIC_GUILDS", true), ("CIVIC_PACIFISM", false)] {
        let claims = read_as(civic(c), "strategy", "Can spend gold to finish production");
        assert!(claims.contains(&(format!("{c}: HURRY_GOLD"), holds)), "{claims:?}");
    }
}

/// The Planar Gate's help names every creature with its charge and the building it needs, and each
/// creature's strategy names that building.
#[test]
fn planar_gate_texts_follow_the_rules() {
    let w = world();
    let d = ffh_data::global();
    let help = &w.texts["TXT_KEY_BUILDING_PLANAR_GATE_HELP"];
    for (building, _, unit) in ffh_core::ffh::planar_gate::PLANAR_GATE_SUMMONS {
        let info = &d.units[d.t::<ffh_data::UnitType>(unit)];
        assert!(help.contains(&format!("{} ({}", d.text.name(&info.base.description), info.gate_charge)), "{unit}: {help}");
        let text = &w.texts[string(w.row(&("units", unit.to_string())), "strategy")];
        assert!(text.contains("Called by a Planar Gate"), "{unit}: {text}");
        if let Some(b) = building {
            let name = d.text.name(&d.buildings[d.t::<ffh_data::BuildingType>(b)].base.description);
            assert!(help.contains(&format!("{name}:")) && text.contains(&*name), "{unit}: {name}");
        }
    }
}

/// Nothing gives Subdue Animal since the random events went (docs/PORTING.md), so no text that an
/// entry shows offers it as the way to an animal.
#[test]
fn no_text_offers_subdue_animal() {
    let w = world();
    for (key, _) in shown_texts(w) {
        assert!(!w.texts[key].contains("Subdue Animal"), "{key}: {}", w.texts[key]);
    }
}

/// What of a spell the data only names or leaves to the reader of its help: its callbacks, delay,
/// population, and limits. Empty for a spell that has none of them.
fn scripted_parts(s: &ffh_data::SpellInfo) -> String {
    let mut parts: Vec<String> = [&s.py_requirement, &s.py_result, &s.py_miscast, &s.py_targets].into_iter().filter(|c| !c.is_empty()).cloned().collect();
    if s.delay != 0 {
        parts.push(format!("delay {}", s.delay));
    }
    if s.change_population != 0 {
        parts.push(format!("population {:+}", s.change_population));
    }
    parts.extend([(s.once, "once"), (s.global, "global")].into_iter().filter(|(on, _)| *on).map(|(_, name)| name.to_string()));
    parts.join("; ")
}

/// The generated help cannot say what a callback asks or does. So every spell that has one is on a
/// list, with the reason why its help is right; a new spell or a changed callback has to be judged.
#[test]
fn every_scripted_spell_has_had_its_help_judged() {
    let mut judged: BTreeMap<&str, &str> = BTreeMap::new();
    let mut wrong = Vec::new();
    for line in JUDGED_SPELLS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [spell, parts, reason] = fields[..] else {
            wrong.push(format!("not three fields: {line}"));
            continue;
        };
        if reason.trim().is_empty() {
            wrong.push(format!("{spell}: no reason"));
        }
        if judged.insert(spell, parts).is_some() {
            wrong.push(format!("{spell}: listed twice"));
        }
    }
    for s in ffh_data::global().spells.iter() {
        let (spell, parts) = (s.base.type_.as_str(), scripted_parts(s));
        match judged.remove(spell) {
            Some(was) if was == parts => {}
            Some(was) if parts.is_empty() => wrong.push(format!("{spell}: nothing left to judge (was {was}): remove its line")),
            Some(was) => wrong.push(format!("{spell}: judged with {was}\n    now {spell}\t{parts}\t<reason>")),
            None if parts.is_empty() => {}
            None => wrong.push(format!("not judged:\n    {spell}\t{parts}\t<reason>")),
        }
    }
    wrong.extend(judged.keys().map(|spell| format!("{spell}: no such spell")));
    assert!(
        wrong.is_empty(),
        "compare what each spell's functions ask and do with the help the player sees, correct the help, then write its line in audit_spell_help.txt:\n{}",
        wrong.join("\n")
    );
}

/// Each kind of claim on an entry of the data, once as its row has it and once wrong.
#[test]
fn right_and_wrong_claims_are_told_apart() {
    let w = world();
    let unit = |ty: &str| ("units", ty.to_string());
    let archmage = unit("UNIT_ARCHMAGE");
    let limit = w.per_player(&archmage);
    let level = num(w.row(&archmage), "min_level");
    assert!(limit > 0 && level > 0, "the Archmage has a limit and a level");
    let text = |n: i64, l: i64| format!("A civilization can only have {n} Archmages at once and a Mage has to be at least {l}th level before it can be upgraded to an Archmage.");
    let judged = |entry: &Entry, text: &str| -> Vec<bool> { read_as(entry.clone(), "strategy", text).into_iter().map(|c| c.1).collect() };
    let right = judged(&archmage, &text(limit, level));
    assert_eq!(right, [true, true, true], "limit, level, upgrade");
    let wrong = judged(&archmage, &text(limit + 1, level + 1)).iter().filter(|ok| !**ok).count();
    assert_eq!(wrong, 2);

    let warrior = unit("UNIT_WARRIOR");
    let (cost, moves) = (num(w.row(&warrior), "cost"), num(w.row(&warrior), "moves"));
    assert_eq!(judged(&warrior, &format!("Costs {cost} hammers. It has: {moves} moves.")), [true, true]);
    assert_eq!(judged(&warrior, &format!("Costs {} hammers. It has: {} moves.", cost + 7, moves + 7)), [false, false]);
    assert_eq!(judged(&warrior, "Immune to magic. It inflicts collateral damage."), [false, false]);

    let needs = "Runes of Kilmorph state religion required.";
    assert_eq!((judged(&civic("CIVIC_ARETE"), needs), judged(&civic("CIVIC_GUILDS"), needs)), (vec![true], vec![false]));
    let tech = |ty: &str| ("techs", ty.to_string());
    let allows = "Allows the Moat (a building): the Warrior stands behind it.";
    assert_eq!((judged(&tech("TECH_CARD_MOAT"), allows), judged(&tech("TECH_CALENDAR"), allows)), (vec![true], vec![false]));

    // Names of no entry, and a link to none.
    let claims = read_as(warrior.clone(), "strategy", "Starts with the Grumbling promotion. See [LINK=UNIT_NO_SUCH]this[\\LINK].");
    assert_eq!(claims, [("grumbling promotion".to_string(), false), ("UNIT_NO_SUCH".to_string(), false)]);
    // A story names no rule.
    assert_eq!(judged(&warrior, "He feared no magic, nor the war."), [false; 0]);
}
