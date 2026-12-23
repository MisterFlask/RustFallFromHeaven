//! Every field of the info structs (`crates/ffh-data/src/infos/*.rs`) is read by a rule, or is
//! listed with a reason in `audit_fields_allow.txt`. The loader warns about a data key no reader
//! looks up; a key that is read into a field the rules then ignore says something about a unit or
//! a building that is not so, and nothing else shows it (docs/AUDIT.md, check 2).
//!
//! Scans the source of the crates the rules are in: every `x.field` that is not a call and not an
//! assignment is a read. A field name only one struct has settles whose field it is. For a name
//! several structs have, the type of `x` is worked out from the text: `self`, an index into a
//! table of `GameData`, a field of a known struct, or a variable bound to one of these. A read
//! whose `x` stays unknown is counted for no struct, and a field with only such reads has to be
//! listed too, with the place that reads it.
//!
//! What this does not see: who asks the function a read is in (a rule, or only the client's help)
//! and which entities set the field. `python3 tools/audit/fields.py` does both.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The crates scanned, in the order their structs count: a struct of ffh-core never replaces one
/// of the same name from the crates below it.
const CRATES: &[&str] = &["ffh-battle", "ffh-data", "ffh-core"];

/// The calls that hand on the info struct they are made on (`d.units.get(u)`, `x.as_ref()`).
const SAME: &[&str] = &[
    "as_mut", "as_ref", "clone", "cloned", "copied", "expect", "filter", "find", "first", "get", "into_iter", "iter",
    "iter_enumerated", "iter_mut", "last", "rev", "skip", "take", "unwrap", "unwrap_or_default",
];

/// The words that begin an item, which ends at its block or its `;`.
const ITEMS: &[&str] = &["const", "enum", "fn", "impl", "mod", "static", "struct", "trait", "type", "use"];

/// How many bindings are followed for one read (`let b = &d.buildings[x]; let t = &b.battle; t.y`).
const FOLLOW: u32 = 3;

struct Source {
    krate: &'static str,
    /// With `/` between its parts, from the crates directory on.
    path: String,
    text: String,
}

// ---------------------------------------------------------------------------------------------
// Tokens
// ---------------------------------------------------------------------------------------------

/// The tokens of `src`, without comments and lifetimes; a string or a char is the token `""`.
fn lex(src: &str) -> Vec<&str> {
    let b = src.as_bytes();
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() || !c.is_ascii() {
            i += 1;
        } else if c == b'/' && at(i + 1) == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && at(i + 1) == b'*' {
            let mut depth = 1;
            i += 2;
            while i < b.len() && depth > 0 {
                if b[i] == b'/' && at(i + 1) == b'*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && at(i + 1) == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if let Some(end) = raw_string(b, i) {
            out.push("\"\"");
            i = end;
        } else if c == b'"' || c == b'b' && at(i + 1) == b'"' {
            i += if c == b'b' { 2 } else { 1 };
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            out.push("\"\"");
        } else if c == b'\'' {
            // `'x'`, `'\n'`, `'\u{1F}'`, or a lifetime. (`b'x'` is the word `b` and a char.)
            let next = if at(i + 1) == b'\\' {
                i + 3
            } else {
                let mut j = i + 2;
                while at(j) & 0xC0 == 0x80 {
                    j += 1; // the rest of a character of several bytes
                }
                j
            };
            if at(i + 1) == b'\\' || at(next) == b'\'' {
                i = next;
                while i < b.len() && b[i] != b'\'' {
                    i += 1;
                }
                i += 1;
                out.push("\"\"");
            } else {
                i += 1;
                while word(at(i)) {
                    i += 1;
                }
            }
        } else if word(c) {
            let start = i;
            while word(at(i)) || c.is_ascii_digit() && at(i) == b'.' && at(i + 1).is_ascii_digit() {
                i += 1;
            }
            out.push(&src[start..i]);
        } else {
            let two = &b[i..b.len().min(i + 2)];
            let pairs: [&[u8]; 14] =
                [b"..", b"::", b"->", b"=>", b"==", b"!=", b"<=", b">=", b"&&", b"||", b"+=", b"-=", b"*=", b"/="];
            let n = if pairs.contains(&two) { 2 } else { 1 };
            out.push(&src[i..i + n]);
            i += n;
        }
    }
    out
}

/// The end of the raw string starting at `i` (`r"..."`, `r#"..."#`, `br"..."`), if one does.
fn raw_string(b: &[u8], i: usize) -> Option<usize> {
    let mut j = if b[i] == b'b' { i + 1 } else { i };
    if b.get(j) != Some(&b'r') {
        return None;
    }
    j += 1;
    let mut hashes = 0;
    while b.get(j) == Some(&b'#') {
        hashes += 1;
        j += 1;
    }
    if b.get(j) != Some(&b'"') {
        return None;
    }
    j += 1;
    while j < b.len() {
        if b[j] == b'"' && b[j + 1..].iter().take_while(|&&c| c == b'#').count() >= hashes {
            return Some(j + 1 + hashes);
        }
        j += 1;
    }
    Some(j)
}

fn is_word(t: &str) -> bool {
    t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

/// The token at `i`, or an empty one past the end.
fn at<'a>(t: &[&'a str], i: usize) -> &'a str {
    t.get(i).copied().unwrap_or("")
}

/// The index of the bracket closing the one at `i`.
fn close(t: &[&str], i: usize) -> usize {
    let mut depth = 0;
    for (j, x) in t.iter().enumerate().skip(i) {
        match *x {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return j;
                }
            }
            _ => {}
        }
    }
    t.len().saturating_sub(1)
}

/// The tokens without attributes and without the items, fields and statements only the tests have,
/// and the names of the test modules kept in files of their own (`#[cfg(test)] mod x;`).
fn drop_tests<'a>(t: &[&'a str]) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut out: Vec<&'a str> = Vec::new();
    let mut files: Vec<&'a str> = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if t[i] != "#" || at(t, i + 1) != "[" {
            out.push(t[i]);
            i += 1;
            continue;
        }
        let end = close(t, i + 1);
        let attr: String = t[i + 2..end].concat();
        i = end + 1;
        if attr != "cfg(test)" && attr != "test" && !attr.starts_with("cfg(all(test") {
            continue;
        }
        while at(t, i) == "#" {
            i = close(t, i + 1) + 1;
        }
        let start = i;
        let mut item = false;
        while i < t.len() && !matches!(t[i], "{" | ";" | "}") && (item || t[i] != ",") {
            item |= ITEMS.contains(&t[i]);
            i = if t[i] == "(" || t[i] == "[" { close(t, i) + 1 } else { i + 1 };
        }
        if at(t, i) == ";" {
            for x in start..i {
                if t[x] == "mod" {
                    files.push(at(t, x + 1));
                }
            }
            i += 1;
        } else if at(t, i) == "," {
            i += 1; // a field `#[cfg(test)] x: T,`
        } else if at(t, i) == "{" {
            i = close(t, i) + 1;
            if at(t, i) == ";" {
                i += 1;
            }
        }
    }
    (out, files)
}

// ---------------------------------------------------------------------------------------------
// Structs, tables, and the type of an expression
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Types<'a> {
    /// Struct -> field -> the tokens of its type.
    structs: BTreeMap<&'a str, BTreeMap<&'a str, Vec<&'a str>>>,
    /// Table of `GameData` -> its info struct (`units` -> `UnitInfo`).
    tables: BTreeMap<&'a str, &'a str>,
    /// The structs of ffh-data/src/infos.
    infos: BTreeSet<&'a str>,
}

impl<'a> Types<'a> {
    fn add(&mut self, src: &Source, t: &[&'a str]) {
        for i in 0..t.len() {
            // `units: UnitType => UnitInfo, unit::read_unit;` in `game_data!`
            if src.path == "ffh-data/src/lib.rs"
                && is_word(t[i])
                && at(t, i + 1) == ":"
                && is_word(at(t, i + 2))
                && at(t, i + 3) == "=>"
                && is_word(at(t, i + 4))
            {
                self.tables.insert(t[i], t[i + 4]);
            }
            let name = at(t, i + 1);
            if t[i] != "struct" || !is_word(name) || name == "GameData" {
                continue;
            }
            let mut j = i + 2;
            while j < t.len() && t[j] != "{" && t[j] != ";" && t[j] != "(" {
                j += 1;
            }
            if at(t, j) != "{" {
                continue;
            }
            if src.path.starts_with("ffh-data/src/infos/") {
                self.infos.insert(name);
            }
            if src.krate != "ffh-core" || !self.structs.contains_key(name) {
                self.structs.insert(name, fields(&t[j + 1..close(t, j)]));
            }
        }
    }

    /// The first known struct a type names (`Option<IdxVec<UnitType, UnitInfo>>`).
    fn named(&self, ty: &[&'a str]) -> Option<&'a str> {
        ty.iter().copied().find(|x| self.structs.contains_key(x))
    }

    /// The struct that `x.name` is, or holds, for an `x` that is an `of` (`None`: not known). A name
    /// the struct has no field of, as for `GameData` and a guess that was wrong, is a table's.
    fn field(&self, of: Option<&'a str>, name: &str) -> Option<&'a str> {
        match of.and_then(|s| self.structs.get(s)).and_then(|fields| fields.get(name)) {
            Some(ty) => self.named(ty),
            None => self.tables.get(name).copied(),
        }
    }
}

/// `pub name: Type, ...` between a struct's braces.
fn fields<'a>(t: &[&'a str]) -> BTreeMap<&'a str, Vec<&'a str>> {
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < t.len() {
        if t[i] == "pub" {
            i += 1;
            if at(t, i) == "(" {
                i = close(t, i) + 1;
            }
            continue;
        }
        if !is_word(t[i]) || at(t, i + 1) != ":" {
            i += 1;
            continue;
        }
        let name = t[i];
        let mut ty: Vec<&'a str> = Vec::new();
        let mut angle = 0;
        i += 2;
        while i < t.len() && !(t[i] == "," && angle == 0) {
            match t[i] {
                "<" => angle += 1,
                ">" => angle -= 1,
                "(" | "[" | "{" => {
                    let end = close(t, i);
                    ty.extend_from_slice(&t[i..end]);
                    i = end;
                }
                _ => {}
            }
            ty.push(t[i]);
            i += 1;
        }
        i += 1;
        out.insert(name, ty);
    }
    out
}

/// One file's code, for asking what an expression in it is.
struct Code<'a, 'w> {
    t: Vec<&'a str>,
    /// `impl` blocks: from, to, and the struct they are of.
    impls: Vec<(usize, usize, Option<&'a str>)>,
    types: &'w Types<'a>,
}

impl<'a, 'w> Code<'a, 'w> {
    fn new(t: Vec<&'a str>, types: &'w Types<'a>) -> Self {
        let mut impls = Vec::new();
        for i in 0..t.len() {
            if t[i] != "impl" || i > 0 && !matches!(t[i - 1], "}" | ";" | "{" | "]" | ")" | "unsafe") {
                continue;
            }
            let mut open = i;
            while open < t.len() && t[open] != "{" {
                open += 1;
            }
            // `impl Trait for Struct {`: the struct is after the `for`.
            let from = (i..open).find(|&x| t[x] == "for").unwrap_or(i);
            impls.push((open, close(&t, open), types.named(&t[from..open])));
        }
        Code { t, impls, types }
    }

    /// The first token of the chain `a.b(c)[d].e` whose last token is at `i`.
    fn chain_start(&self, mut i: usize) -> usize {
        let t = &self.t;
        loop {
            if t[i] == ")" || t[i] == "]" {
                let mut depth = 0;
                loop {
                    match t[i] {
                        ")" | "]" | "}" => depth += 1,
                        "(" | "[" | "{" => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 || i == 0 {
                        break;
                    }
                    i -= 1;
                }
                // A call or an index: go on with what is called or indexed.
                if i > 0 && (is_word(t[i - 1]) || matches!(t[i - 1], ")" | "]" | "?")) {
                    i -= 1;
                    continue;
                }
                return i;
            }
            if t[i] == "?" && i > 0 {
                i -= 1;
            } else if i > 1 && t[i - 1] == "." {
                i -= 2;
            } else {
                return i;
            }
        }
    }

    /// The struct the expression in `from..to` is, or holds. `start` is where its function begins.
    fn of(&self, mut from: usize, to: usize, start: usize, follow: u32) -> Option<&'a str> {
        let t = &self.t;
        while from < to && matches!(t[from], "&" | "*" | "mut" | "&&" | "(") {
            from += 1;
        }
        if from >= to || !is_word(t[from]) {
            return None;
        }
        let mut is = if t[from] == "self" {
            self.impls.iter().find(|x| x.0 < from && from < x.1).and_then(|x| x.2)
        } else if from + 1 < to && matches!(t[from + 1], "(" | "::" | "{") || follow == 0 {
            None
        } else {
            self.variable(t[from], from, start, follow - 1)
        };
        let mut i = from + 1;
        while i < to {
            if t[i] == "[" {
                i = close(t, i) + 1;
            } else if t[i] == "?" || t[i] == ")" {
                i += 1;
            } else if t[i] == "." && i + 1 < to && is_word(t[i + 1]) {
                let name = t[i + 1];
                if i + 2 < to && t[i + 2] == "(" {
                    if !SAME.contains(&name) {
                        is = None;
                    }
                    i = close(t, i + 2) + 1;
                } else {
                    is = self.types.field(is, name);
                    i += 2;
                }
            } else {
                return None;
            }
        }
        is
    }

    /// The struct of the variable `name` used at `used`: its type where it is declared, or the
    /// expression a `let`, a `for`, or a closure's caller binds it to.
    fn variable(&self, name: &str, used: usize, start: usize, follow: u32) -> Option<&'a str> {
        let t = &self.t;
        let mut j = used;
        while j > start + 1 {
            j -= 1;
            if t[j] != name || t[j - 1] == "." {
                continue;
            }
            // `name: Type`, a parameter or a `let`
            if at(t, j + 1) == ":" && matches!(t[j - 1], "(" | "," | "|" | "mut" | "let") {
                let mut e = j + 2;
                while e < t.len() && !matches!(t[e], "," | ")" | "=" | "|" | ";" | "{") {
                    e += 1;
                }
                return self.types.named(&t[j + 2..e]);
            }
            // Back to the word that binds; an `=` before it means this is a use, not a binding.
            let mut b = j;
            while b > start && !matches!(t[b], "let" | "for" | ";" | "{" | "}" | "|" | "=" | "=>" | ".") {
                b -= 1;
            }
            if t[b] == "let" || t[b] == "for" {
                let mut e = j;
                while e < t.len() && !matches!(t[e], "=" | "in" | ";" | ":") {
                    e += 1;
                }
                if at(t, e) == ":" {
                    let ty = e;
                    while e < t.len() && t[e] != "=" && t[e] != ";" {
                        e += 1;
                    }
                    return self.types.named(&t[ty..e]);
                }
                if at(t, e) == ";" {
                    return None;
                }
                let value = e + 1;
                e = value;
                while e < used && !matches!(t[e], ";" | "{" | "else" | "&&" | "||") {
                    e = if t[e] == "(" || t[e] == "[" { close(t, e) + 1 } else { e + 1 };
                }
                return self.of(value, e, start, follow);
            }
            // `d.units.iter().find(|u| u.x)`: a closure given to a call on what it is about
            if t[b] == "|" && b > 0 && (t[b - 1] == "(" || t[b - 1] == "move") {
                let open = if t[b - 1] == "(" { b - 1 } else { b.saturating_sub(2) };
                if open > 2 && t[open] == "(" && is_word(t[open - 1]) && t[open - 2] == "." {
                    return self.of(self.chain_start(open - 3), open - 2, start, follow);
                }
                return None;
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------------------------
// The scan
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Reads {
    /// Reads known to be of this struct's field.
    sure: usize,
    /// The first read of the name that could be of this struct's field or of another's.
    unsure: Option<String>,
}

struct Scan {
    /// (info struct, field) -> its reads; every field of every info struct is here.
    fields: BTreeMap<(String, String), Reads>,
    tables: usize,
    reads: usize,
}

fn scan(sources: &[Source]) -> Scan {
    let mut files: Vec<(&Source, Vec<&str>)> = Vec::new();
    let mut tests: BTreeSet<String> = BTreeSet::new(); // the test modules' paths, without `.rs`
    for s in sources {
        let (tokens, mods) = drop_tests(&lex(&s.text));
        // The directory the file's modules are in.
        let dir = match s.path.rsplit_once('/') {
            Some((dir, "mod.rs" | "lib.rs" | "main.rs")) => dir,
            _ => s.path.trim_end_matches(".rs"),
        };
        for m in mods {
            tests.insert(format!("{dir}/{m}"));
        }
        files.push((s, tokens));
    }
    // A test module's file and those of the modules in it. (`x_tests.rs` is named by a `#[path]`.)
    files.retain(|(s, _)| {
        let of_test = |m: &String| s.path.strip_prefix(m.as_str()).is_some_and(|rest| rest == ".rs" || rest.starts_with('/'));
        !s.path.ends_with("_tests.rs") && !tests.iter().any(of_test)
    });

    let mut types = Types::default();
    for (s, t) in &files {
        types.add(s, t);
    }
    let mut owners: BTreeMap<&str, Vec<&str>> = BTreeMap::new(); // field name -> the structs with one
    let mut out = Scan { fields: BTreeMap::new(), tables: types.tables.len(), reads: 0 };
    for (&name, fields) in &types.structs {
        for &f in fields.keys() {
            owners.entry(f).or_default().push(name);
            if types.infos.contains(name) {
                out.fields.insert((name.to_string(), f.to_string()), Reads::default());
            }
        }
    }

    for (s, t) in files {
        // Telemetry writes down what a rule would have read; it is no rule.
        if s.path.contains("telemetry") {
            continue;
        }
        let code = Code::new(t, &types);
        let t = &code.t;
        let mut start = 0;
        for i in 0..t.len() {
            if t[i] == "fn" {
                start = i;
            }
            if t[i] != "." || i == 0 {
                continue;
            }
            let field = at(t, i + 1);
            let Some(owners) = owners.get(field) else { continue };
            if !owners.iter().any(|o| types.infos.contains(o)) {
                continue;
            }
            let mut next = i + 2;
            if at(t, next) == "(" || at(t, next) == "::" {
                continue;
            }
            while at(t, next) == "[" {
                next = close(t, next) + 1;
            }
            if at(t, next) == "=" {
                continue;
            }
            let of = if owners.len() == 1 { Some(owners[0]) } else { code.of(code.chain_start(i - 1), i, start, FOLLOW) };
            match of.filter(|o| owners.contains(o)) {
                Some(o) => {
                    out.reads += 1;
                    if let Some(r) = out.fields.get_mut(&(o.to_string(), field.to_string())) {
                        r.sure += 1;
                    }
                }
                None => {
                    for o in owners {
                        if let Some(r) = out.fields.get_mut(&(o.to_string(), field.to_string())) {
                            if r.unsure.is_none() {
                                let from = code.chain_start(i - 1);
                                r.unsure = Some(format!("`{}` in {}", t[from..i + 2].concat(), s.path));
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The list
// ---------------------------------------------------------------------------------------------

struct Entry {
    line: usize,
    strukt: String,
    field: String,
    reason: String,
}

/// `audit_fields_allow.txt`; its header describes the format.
fn entries(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut reason = "";
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(r) = line.strip_prefix("because:") {
            reason = r.trim();
            assert!(!reason.is_empty(), "line {}: a `because:` without a reason", n + 1);
            continue;
        }
        let Some((strukt, field)) = line.split_once('.') else {
            panic!("line {}: `{line}` is not `Struct.field`", n + 1);
        };
        assert!(!reason.is_empty(), "line {}: `{line}` has no `because:` before it", n + 1);
        out.push(Entry { line: n + 1, strukt: strukt.to_string(), field: field.to_string(), reason: reason.to_string() });
    }
    out
}

/// Does `name` match `pattern`, which may have one `*`?
fn fits(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((a, b)) => name.len() >= a.len() + b.len() && name.starts_with(a) && name.ends_with(b),
    }
}

/// The names, icons and pedia texts every info struct carries (`base`): the client's by nature.
fn presentation(strukt: &str, field: &str) -> bool {
    strukt == "InfoBase" || field == "base"
}

// ---------------------------------------------------------------------------------------------
// The tests
// ---------------------------------------------------------------------------------------------

#[test]
fn every_info_field_is_read_by_a_rule_or_explained() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut sources: Vec<Source> = Vec::new();
    for &krate in CRATES {
        let mut paths = Vec::new();
        rust_files(&crates.join(krate).join("src"), &mut paths);
        for p in paths {
            let name = p.strip_prefix(&crates).expect("found below the crates directory");
            let parts: Vec<String> = name.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
            let text = std::fs::read_to_string(&p).expect("readable source");
            sources.push(Source { krate, path: parts.join("/"), text });
        }
    }
    let scan = scan(&sources);
    // The scan saw the code (2026-12: 221 files, 65 tables, 1790 fields, 4001 reads).
    assert!(sources.len() > 100, "only {} source files found", sources.len());
    assert!(scan.tables > 40, "only {} tables found in game_data!", scan.tables);
    assert!(scan.fields.len() > 1000, "only {} info fields found", scan.fields.len());
    assert!(scan.reads > 3000, "only {} reads found", scan.reads);

    let list = entries(include_str!("audit_fields_allow.txt"));
    let mut problems: Vec<String> = Vec::new();
    for ((strukt, field), reads) in &scan.fields {
        if reads.sure > 0 || presentation(strukt, field) || list.iter().any(|e| fits(&e.strukt, strukt) && fits(&e.field, field)) {
            continue;
        }
        problems.push(match &reads.unsure {
            None => format!("{strukt}.{field}: no rule reads it"),
            Some(site) => format!("{strukt}.{field}: no read is surely of it; it may be {site}"),
        });
    }
    for e in &list {
        let hits: Vec<&Reads> =
            scan.fields.iter().filter(|((s, f), _)| fits(&e.strukt, s) && fits(&e.field, f)).map(|(_, r)| r).collect();
        let place = format!("audit_fields_allow.txt:{}: {}.{}", e.line, e.strukt, e.field);
        if hits.is_empty() {
            problems.push(format!("{place}: no info struct has such a field any more; remove the entry"));
        } else if hits.iter().all(|r| r.sure > 0) && !e.reason.starts_with("script:") && !e.reason.starts_with("read:") {
            problems.push(format!("{place}: a rule reads it now; remove the entry"));
        }
    }
    assert!(
        problems.is_empty(),
        "{} info fields disagree with crates/ffh-core/tests/audit_fields_allow.txt:\n  {}\n\
         A field no rule reads is a promise of the data the game does not keep: make a rule read it, remove it,\n\
         or list it with the reason. `python3 tools/audit/fields.py --field Struct.field` shows who reads it and\n\
         which entities set it.",
        problems.len(),
        problems.join("\n  ")
    );
}

/// The scan itself, on a small example with one case of each kind.
#[test]
fn the_scan_tells_reads_apart() {
    let source = |krate: &'static str, path: &str, text: &str| Source { krate, path: path.to_string(), text: text.to_string() };
    let sources = [
        source("ffh-data", "ffh-data/src/lib.rs", "game_data! { units: UnitType => UnitInfo, unit::read; techs: TechType => TechInfo, tech::read; }"),
        source(
            "ffh-data",
            "ffh-data/src/infos/all.rs",
            "pub struct UnitInfo { pub cost: i32, pub moves: i32, pub range: i32, pub kit: Kit, pub names: Vec<(i32, i32)>, pub odd: i32 }
             pub struct TechInfo { pub cost: i32, pub range: i32, pub odd: i32 }
             pub struct Kit { pub range: i32 }",
        ),
        source(
            "ffh-core",
            "ffh-core/src/lib.rs",
            "fn a(d: &GameData, u: UnitType) -> i32 {
                 let info = &d.units[u]; // d.techs[t].range
                 d.units[u].names[0] = \"x.moves\";
                 let kit = &info.kit;
                 info.cost + kit.range + f(u).odd
             }
             struct Soldier { moves: i32 }
             struct Player { #[cfg(test)] fake: bool, units: Vec<Soldier> }
             fn b(p: &Player) -> i32 { p.units[0].moves }
             #[cfg(test)]
             mod tests { fn t(d: &GameData) -> i32 { d.units[0].moves } }",
        ),
    ];
    let scan = scan(&sources);
    let of = |s: &str, f: &str| &scan.fields[&(s.to_string(), f.to_string())];
    assert_eq!(scan.tables, 2);
    assert_eq!(of("UnitInfo", "cost").sure, 1);
    assert_eq!(of("UnitInfo", "kit").sure, 1);
    assert_eq!(of("Kit", "range").sure, 1);
    for (s, f) in [("TechInfo", "cost"), ("UnitInfo", "moves"), ("UnitInfo", "range"), ("TechInfo", "range"), ("UnitInfo", "names")] {
        assert!(of(s, f).sure == 0 && of(s, f).unsure.is_none(), "{s}.{f} is read by nothing here");
    }
    for s in ["UnitInfo", "TechInfo"] {
        assert!(of(s, "odd").sure == 0 && of(s, "odd").unsure.is_some(), "{s}.odd may be read");
    }
}
