//! Check 7 of the audit (docs/AUDIT.md): every flag that changes a general rule for some
//! civilizations, leaders, civics or cities (`ignore_food`, `no_unhappiness`, a city cap) is
//! listed in `audit_exceptions.txt` with where the AI handles it, or why it need not; and so is
//! every function of the AI that reads a quantity such a flag changes. A new flag or a new reader
//! fails here until it is reviewed and has its row; a row that names something gone fails too.
//!
//! The format and the verdicts are in the list's header. `tools/audit/rule_exceptions.py` applies
//! the same checks and joins the list with the data and the code: a change here goes there too.
//! Source text is read as text (a line's comment cut, a function known by the last `fn` above),
//! so nothing here depends on how a game goes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ffh_data::jsonc::{self, Value};

/// Every field of these is an exception or part of one: listed whole.
const WHOLE: [&str; 4] = ["TraitInfo", "CivicInfo", "CivilizationInfo", "ReligionInfo"];
/// Of these, the [`switches`]: a number is a modifier the rules add up, a bool or a reference to
/// another entry switches a rule for its holder. The last three are blocks of the first three.
const SWITCHES: [&str; 6] = ["BuildingInfo", "PromotionInfo", "UnitInfo", "BattleKit", "BattleMagic", "BuildingBattle"];
/// Of the other info structs, the fields keyed by one of these types.
const HOLDERS: [&str; 4] = ["CivilizationType", "TraitType", "CivicType", "ReligionType"];
/// Structs outside the check (the list's header says why).
const OUTSIDE: [&str; 6] = ["LeaderHeadInfo", "EventInfo", "EventTriggerInfo", "DiplomacyResponse", "CardInfo", "VoteSourceInfo"];
/// The data table of each struct a `dormant` row may name.
const TABLES: [(&str, &str); 8] = [
    ("TraitInfo", "traits"),
    ("CivicInfo", "civics"),
    ("CivilizationInfo", "civilizations"),
    ("ReligionInfo", "religions"),
    ("BuildingInfo", "buildings"),
    ("PromotionInfo", "promotions"),
    ("UnitInfo", "units"),
    ("SpecialUnitInfo", "special_units"),
];
/// The type names whose holders the rules' code may single out.
const HARD: [&str; 5] = ["CIVILIZATION", "TRAIT", "CIVIC", "LEADER", "RELIGION"];
const VERDICTS: [&str; 7] = ["handled", "safe", "plain", "dormant", "unread", "unhandled", "unclear"];
/// The verdicts of an open row, whose reason starts with "UNTRIAGED:".
const OPEN: [&str; 2] = ["unhandled", "unclear"];

const HOW: &str = "Read the code, then edit crates/ffh-ai/tests/audit_exceptions.txt (its header has the format and the verdicts; \
                   `python3 tools/audit/rule_exceptions.py` shows the whole table).";

/// One row of the list: its line, its kind, its columns after the kind.
struct Row {
    line: usize,
    kind: String,
    cols: Vec<String>,
}

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn load_list() -> Vec<Row> {
    read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("audit_exceptions.txt"))
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|(i, l)| {
            let mut cols: Vec<String> = l.split(" | ").map(|c| c.trim().to_string()).collect();
            let kind = cols.remove(0);
            Row { line: i + 1, kind, cols }
        })
        .collect()
}

/// The rows of `kind`.
fn rows<'a>(list: &'a [Row], kind: &'a str) -> impl Iterator<Item = &'a Row> + 'a {
    list.iter().filter(move |r| r.kind == kind)
}

/// Column `i` of a row (empty when it lacks one: `rows_are_complete` reports that).
fn col(row: &Row, i: usize) -> &str {
    row.cols.get(i).map_or("", |c| c.as_str())
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word at the start of `s` (empty for none).
fn word(s: &str) -> &str {
    let end = s.find(|c: char| !word_char(c)).unwrap_or(s.len());
    &s[..end]
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|e| e.expect("a directory entry").path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The name of the function a line opens.
fn fn_name(line: &str) -> Option<&str> {
    let mut s = line.trim_start();
    if let Some(r) = s.strip_prefix("pub") {
        let r = match r.strip_prefix('(') {
            Some(inner) => inner.split_once(')').map_or(inner, |(_, rest)| rest),
            None => r,
        };
        s = r.strip_prefix(' ').unwrap_or(s);
    }
    s = s.strip_prefix("const ").unwrap_or(s);
    s = s.strip_prefix("unsafe ").unwrap_or(s);
    let name = word(s.strip_prefix("fn ")?);
    (!name.is_empty()).then_some(name)
}

/// The module a line opens or declares, and what follows its name.
fn module(line: &str) -> Option<(&str, &str)> {
    let s = line.trim_start();
    let s = s.strip_prefix("pub(crate) ").or_else(|| s.strip_prefix("pub ")).unwrap_or(s);
    let rest = s.strip_prefix("mod ")?;
    let name = word(rest);
    (!name.is_empty()).then_some((name, &rest[name.len()..]))
}

/// Does the line open a module (the one after `#[cfg(test)]`: tests)?
fn opens_module(line: &str) -> bool {
    module(line).is_some_and(|(_, rest)| rest.starts_with(" {"))
}

/// The files `#[cfg(test)] mod name;` declares in the file `path` of text `src`.
fn test_files(path: &Path, src: &str, out: &mut BTreeSet<PathBuf>) {
    let root = path.file_stem().is_some_and(|s| s == "lib" || s == "main" || s == "mod");
    let dir = if root { path.parent().unwrap_or(path).to_path_buf() } else { path.with_extension("") };
    let mut after = false;
    for line in src.lines() {
        if after {
            if let Some((name, rest)) = module(line) {
                if rest.starts_with(';') {
                    out.insert(dir.join(format!("{name}.rs")));
                }
            }
        }
        after = line.trim_start().starts_with("#[cfg(test)]");
    }
}

/// A line of code: its file under the crate's `src`, the last `fn` above it ("-": none), its text
/// without the comment.
struct Line {
    file: String,
    func: String,
    code: String,
}

/// The code of `krate`, without test files and test modules.
fn code(krate: &str) -> Vec<Line> {
    let root = crates_dir().join(krate).join("src");
    let mut files = Vec::new();
    rs_files(&root, &mut files);
    let sources: Vec<(PathBuf, String)> = files.into_iter().map(|p| (p.clone(), read(&p))).collect();
    let mut tests = BTreeSet::new();
    for (path, src) in &sources {
        test_files(path, src, &mut tests);
    }
    let mut out = Vec::new();
    for (path, src) in &sources {
        let file = path.strip_prefix(&root).expect("a file under src").to_string_lossy().replace('\\', "/");
        if file.contains("test") || tests.contains(path) {
            continue;
        }
        let lines: Vec<&str> = src.split('\n').collect();
        let mut func = "-".to_string();
        // The line that closes the test module we are in.
        let mut end: Option<String> = None;
        for (i, line) in lines.iter().enumerate() {
            if let Some(e) = &end {
                if line.trim_end() == e.as_str() {
                    end = None;
                }
                continue;
            }
            if line.trim_start().starts_with("#[cfg(test)]") {
                if let Some(next) = lines.get(i + 1).filter(|l| opens_module(l)) {
                    let indent = next.len() - next.trim_start().len();
                    end = Some(format!("{}}}", &next[..indent]));
                    continue;
                }
            }
            if let Some(name) = fn_name(line) {
                func = name.to_string();
            }
            let code = line.split("//").next().unwrap_or("");
            if !code.trim().is_empty() {
                out.push(Line { file: file.clone(), func: func.clone(), code: code.to_string() });
            }
        }
    }
    assert!(out.len() > 1000, "only {} lines of code found in {}", out.len(), root.display());
    out
}

/// Does `code` hold the token `t`: a whole word (or what starts or ends with other characters),
/// `*` at an end for any word characters?
fn holds(code: &str, t: &str) -> bool {
    let body = t.trim_matches('*');
    let free_head = t.starts_with('*') || !body.starts_with(word_char);
    let free_tail = t.ends_with('*') || !body.ends_with(word_char);
    code.match_indices(body).any(|(i, _)| {
        (free_head || !code[..i].ends_with(word_char)) && (free_tail || !code[i + body.len()..].starts_with(word_char))
    })
}

/// A field of an info struct: its type, and the json keys the reader takes it from.
struct Field {
    ty: String,
    keys: BTreeSet<String>,
}

/// `field: ..rd..("key"..`: the field and its json key, for a line of an info reader.
fn read_key(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start();
    let field = word(line);
    let rest = line[field.len()..].strip_prefix(": ")?;
    let (before, after) = rest.split_once('"')?;
    let key = word(after);
    let reads = !field.is_empty() && !key.is_empty() && after[key.len()..].starts_with('"') && holds(before, "rd");
    reads.then_some((field, key))
}

/// The public fields of the info structs, by struct and field.
fn info_fields() -> BTreeMap<(String, String), Field> {
    let mut files = Vec::new();
    rs_files(&crates_dir().join("ffh-data").join("src").join("infos"), &mut files);
    let mut out = BTreeMap::new();
    for path in files {
        let src = read(&path);
        let mut keys: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        // (`type` is the entry's name, passed on for a warning.)
        for (field, key) in src.lines().filter_map(read_key).filter(|&(_, key)| key != "type") {
            keys.entry(field).or_default().insert(key.to_string());
        }
        let mut within: Option<String> = None;
        for line in src.lines() {
            if let Some(r) = line.strip_prefix("pub struct ") {
                within = line.ends_with('{').then(|| word(r).to_string());
            } else if line.starts_with('}') {
                within = None;
            }
            let (Some(st), Some(r)) = (&within, line.strip_prefix("    pub ")) else { continue };
            let name = word(r);
            let Some(ty) = r[name.len()..].strip_prefix(": ") else { continue };
            let ty = ty.split("//").next().unwrap_or("").trim().trim_end_matches(',').to_string();
            out.insert((st.clone(), name.to_string()), Field { ty, keys: keys.get(name).cloned().unwrap_or_default() });
        }
    }
    out
}

/// Does a field of type `ty` switch a rule (a bool, a reference to another entry, or a list of
/// them), and not a number, a name or a block of fields listed on its own?
fn switches(ty: &str) -> bool {
    let t = ty.replace("IdxVec<", "<");
    ty != "Vec<String>" && (t.contains("bool") || t.contains("Option<") || t.contains("Vec<"))
}

/// Must the list hold this field?
fn is_exception(st: &str, field: &str, ty: &str) -> bool {
    let holder = HOLDERS.iter().any(|&h| ty.contains(h));
    field != "base" && !OUTSIDE.contains(&st) && (WHOLE.contains(&st) || (SWITCHES.contains(&st) && switches(ty)) || holder)
}

/// Does the entry set `key` to something (not null, false, 0 or empty)?
fn sets(entry: &Value, key: &str) -> bool {
    match entry.get(key) {
        None | Some(Value::Null) | Some(Value::Bool(false)) | Some(Value::Int(0)) => false,
        Some(Value::Float(f)) => *f != 0.0,
        Some(Value::Str(s)) => !s.is_empty(),
        Some(Value::Arr(a)) => !a.is_empty(),
        Some(Value::Obj(o)) => !o.is_empty(),
        Some(_) => true,
    }
}

fn parse(path: &Path) -> Value {
    jsonc::parse(&read(path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The entries of the data's `table`: its own file and the cards' rows.
fn table_entries(table: &str) -> Vec<Value> {
    let dir = ffh_data::default_data_dir().join("json");
    let mut out: Vec<Value> = parse(&dir.join(format!("{table}.jsonc"))).as_arr().unwrap_or(&[]).to_vec();
    let mut cards: Vec<PathBuf> = std::fs::read_dir(dir.join("cards")).expect("the cards' data").map(|e| e.expect("a directory entry").path()).collect();
    cards.sort();
    for p in cards.iter().filter(|p| p.extension().is_some_and(|x| x == "jsonc")) {
        out.extend_from_slice(parse(p).get(table).and_then(|v| v.as_arr()).unwrap_or(&[]));
    }
    out
}

fn type_of(entry: &Value) -> String {
    entry.get("type").and_then(|t| t.as_str()).unwrap_or("?").to_string()
}

/// Panics with what is wrong, one line each.
fn report(what: &str, bad: Vec<String>) {
    assert!(bad.is_empty(), "{what}\n{HOW}\n  {}\n", bad.join("\n  "));
}

/// What `real` has and the list lacks, and what the list names in vain.
fn compare(what: &str, listed: &BTreeSet<String>, real: &BTreeSet<String>) -> Vec<String> {
    let lacking = real.difference(listed).map(|x| format!("{what} not listed: {x}"));
    let gone = listed.difference(real).map(|x| format!("{what} gone, drop it from its row: {x}"));
    lacking.chain(gone).collect()
}

#[test]
fn rows_are_complete() {
    let mut bad = Vec::new();
    for r in load_list() {
        // The columns after the kind, and the verdict's place.
        let (width, verdict) = match r.kind.as_str() {
            "tokens" => (3, None),
            "skip" => (2, None),
            "flag" => (5, Some(3)),
            "reader" => (6, Some(3)),
            "hard" => (4, Some(2)),
            "option" => (3, Some(1)),
            other => {
                bad.push(format!("line {}: `{other}` is no kind of row", r.line));
                continue;
            }
        };
        if r.cols.len() != width {
            bad.push(format!("line {}: a `{}` row has {} columns, not {}", r.line, r.kind, width + 1, r.cols.len() + 1));
            continue;
        }
        let why = col(&r, width - 1);
        if why.len() < 15 {
            bad.push(format!("line {}: no reason", r.line));
        }
        if let Some(i) = verdict {
            let v = col(&r, i);
            if !VERDICTS.contains(&v) {
                bad.push(format!("line {}: verdict `{v}`, not one of {VERDICTS:?}", r.line));
            }
            if OPEN.contains(&v) != why.starts_with("UNTRIAGED:") {
                bad.push(format!("line {}: `{v}`: a reason starts with UNTRIAGED: for {OPEN:?}, and only for them", r.line));
            }
        }
    }
    report("Rows of the list of rule exceptions are not well formed.", bad);
}

#[test]
fn every_rule_exception_is_listed() {
    let list = load_list();
    let fields = info_fields();
    let real: BTreeSet<String> = fields.iter().filter(|((st, f), info)| is_exception(st, f, &info.ty)).map(|((st, f), _)| format!("{st}.{f}")).collect();
    assert!(real.len() > 200, "only {} fields found: has the form of the info structs changed?", real.len());
    let mut listed = BTreeSet::new();
    for r in rows(&list, "flag") {
        listed.extend(col(r, 1).split_whitespace().map(|f| format!("{}.{f}", col(r, 0))));
    }
    report("How does the AI handle these flags?", compare("flag", &listed, &real));
}

/// A `dormant` flag is set by no entry of the data and an `unread` one is read by no rule: the
/// day that changes, the AI has to handle it.
#[test]
fn dormant_and_unread_flags_stay_so() {
    let list = load_list();
    let fields = info_fields();
    let core = code("ffh-core");
    let mut tables: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    let mut bad = Vec::new();
    for r in rows(&list, "flag") {
        let (st, verdict) = (col(r, 0), col(r, 3));
        for f in col(r, 1).split_whitespace() {
            let Some(field) = fields.get(&(st.to_string(), f.to_string())) else { continue };
            if verdict == "dormant" {
                let Some(&(_, table)) = TABLES.iter().find(|(s, _)| *s == st) else {
                    bad.push(format!("line {}: {st} has no table in TABLES", r.line));
                    continue;
                };
                if field.keys.is_empty() {
                    bad.push(format!("line {}: the json key of {st}.{f} is not found", r.line));
                }
                let entries = tables.entry(table).or_insert_with(|| table_entries(table));
                if let Some(e) = entries.iter().find(|e| field.keys.iter().any(|k| sets(e, k))) {
                    bad.push(format!("line {}: {st}.{f} is `dormant`, but {} sets it", r.line, type_of(e)));
                }
            }
            if verdict == "unread" {
                let token = format!(".{f}");
                if let Some(l) = core.iter().find(|l| holds(&l.code, &token)) {
                    bad.push(format!("line {}: {st}.{f} is `unread`, but {} ({}) in the rules reads it", r.line, l.func, l.file));
                }
            }
        }
    }
    report("These flags work now: how does the AI handle them?", bad);
}

#[test]
fn every_reader_of_an_excepted_quantity_is_listed() {
    let list = load_list();
    let ai = code("ffh-ai");
    let skipped: BTreeSet<&str> = rows(&list, "skip").map(|r| col(r, 0)).collect();
    let mut bad: Vec<String> = skipped.iter().filter(|s| !ai.iter().any(|l| l.file == **s)).map(|s| format!("skipped file gone: {s}")).collect();
    let mut real = BTreeSet::new();
    for t in rows(&list, "tokens") {
        let tokens: Vec<&str> = col(t, 1).split_whitespace().collect();
        for l in ai.iter().filter(|l| !skipped.contains(l.file.as_str())) {
            if tokens.iter().any(|t| holds(&l.code, t)) {
                real.insert(format!("{} | {} | {}", col(t, 0), l.file, l.func));
            }
        }
    }
    assert!(real.len() > 100, "only {} readers found: has the form of the code or of the tokens changed?", real.len());
    let mut listed = BTreeSet::new();
    for r in rows(&list, "reader") {
        listed.extend(col(r, 2).split_whitespace().map(|f| format!("{} | {} | {f}", col(r, 0), col(r, 1))));
    }
    bad.extend(compare("reader", &listed, &real));
    report("These functions read a quantity that some flags change (the `tokens` rows say what to ask instead). Are they right for the flags' holders?", bad);
}

/// The functions of the rules that name a civilization, trait, civic, leader or religion.
#[test]
fn every_hardcoded_holder_is_listed() {
    let list = load_list();
    let mut real = BTreeSet::new();
    for l in code("ffh-core") {
        if l.file.starts_with("save/") || l.file.starts_with("ffh/random_events") {
            continue;
        }
        let named = HARD.iter().any(|p| {
            let head = format!("\"{p}_");
            let found = l.code.match_indices(head.as_str()).any(|(i, _)| {
                let rest = &l.code[i + head.len()..];
                let name = word(rest);
                !name.is_empty() && rest[name.len()..].starts_with('"')
            });
            found
        });
        if named {
            real.insert(format!("{} | {}", l.file, l.func));
        }
    }
    assert!(real.len() > 30, "only {} functions found: has the form of the rules' code changed?", real.len());
    let mut listed = BTreeSet::new();
    for r in rows(&list, "hard") {
        listed.extend(col(r, 1).split_whitespace().map(|f| format!("{} | {f}", col(r, 0))));
    }
    report("These functions of the rules single out a civilization, trait, civic, leader or religion by name. Does the AI know?", compare("function", &listed, &real));
}

#[test]
fn every_game_option_is_listed() {
    let list = load_list();
    let real: BTreeSet<String> = table_entries("game_options").iter().map(type_of).collect();
    let listed: BTreeSet<String> = rows(&list, "option").flat_map(|r| col(r, 0).split_whitespace()).map(|o| o.to_string()).collect();
    report("How does the AI play under these game options?", compare("option", &listed, &real));
}

/// The scanner's own rules, on lines like those it meets.
#[test]
fn the_scanner_reads_code_as_intended() {
    assert_eq!(fn_name("    pub(crate) fn city_value(g: &Game) {"), Some("city_value"));
    assert_eq!(fn_name("pub const unsafe fn x() {}"), Some("x"));
    assert_eq!(fn_name("const YIELD_W: [i64; 3] = [2, 2, 1];"), None);
    assert_eq!(module("    pub(crate) mod sanity;"), Some(("sanity", ";")));
    let mut files = BTreeSet::new();
    test_files(Path::new("src/lib.rs"), "#[cfg(test)]\nmod sanity;\npub mod sites;\n", &mut files);
    test_files(Path::new("src/units.rs"), "#[cfg(test)]\nmod cases;\n", &mut files);
    assert_eq!(files.into_iter().collect::<Vec<_>>(), [Path::new("src/sanity.rs"), Path::new("src/units/cases.rs")]);
    assert!(switches("bool") && switches("Option<BuildingClassType>") && switches("IdxVec<TerrainType, bool>") && switches("Vec<Option<TechType>>"));
    assert!(!switches("i32") && !switches("IdxVec<BonusType, i32>") && !switches("Vec<String>") && !switches("BattleKit"));
    assert!(opens_module("mod tests {") && opens_module("pub(crate) mod testkit {") && !opens_module("mod tests;"));
    assert!(holds("g.map.plots[q].yields[0]", "yields[0]") && holds("old_yields(g)", "*yields") && !holds("old_yields[0]", "yields[0]"));
    assert!(holds("g.city_food_difference(c, true)", "city_food_*") && !holds("info.food_kept", ".food") && holds("ev.food as i64", ".food"));
    assert_eq!(read_key("        food_production: rd.bool(\"food\"),"), Some(("food_production", "food")));
    assert_eq!(read_key("        best_defender1: rf_or(rd, \"e_best_defender1\", \"UNITCLASS_ARCHER\"),"), Some(("best_defender1", "e_best_defender1")));
    assert_eq!(read_key("        name: \"rd\","), None);
}
