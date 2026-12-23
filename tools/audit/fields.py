#!/usr/bin/env python3
"""Audit check 2, unread fields (docs/AUDIT.md): fields the data sets that no rule reads.

The loader warns about a JSON key no reader looks up. This finds the next gap: a key that is read
into a struct field of crates/ffh-data/src/infos/*.rs which the rules (ffh-core, ffh-battle) then
never read, or which only the AI, the client or a rules function nobody calls reads. It also lists
values that can never matter: a per-type entry or a reference that names a type no game can have.

Usage:
    python3 tools/audit/fields.py               # the findings
    python3 tools/audit/fields.py --all         # every field with its readers, as TSV
    python3 tools/audit/fields.py --field UnitInfo.quick_combat   # one field: keys, entries, readers
    python3 tools/audit/fields.py --values      # only the values that can never matter

How a read is found: the sources are tokenized (comments, strings and `#[cfg(test)]` items dropped)
and each function walked with a small type inference (parameters, `let`s, patterns, loops and
closures over the info tables), so `x.cost` counts for UnitInfo only when `x` is a UnitInfo. A read
whose receiver the inference cannot type counts only for a name one struct alone has; for a name
several structs have it is `ambiguous`, and is reported when no typed read settles the field.

Reasons come from crates/ffh-core/tests/audit_fields_allow.txt (its header has the format), which the
test audit_fields.rs keeps complete with a simpler scan of its own. Exit code 1 when a finding here has
no reason there, or an entry there is out of date.
"""
import collections
import json
import os
import re
import sys

import lib

REPO = lib.REPO
RULES = ("ffh-core", "ffh-battle")
CRATES = ("ffh-battle", "ffh-data", "ffh-core", "ffh-ai", "ffh-play", "ffh-cli", "ffh-stress", "ffh-harness",
          "ffh-web", "ffh-cppai")

# ---------------------------------------------------------------------------------------------
# Sources: tokens, items
# ---------------------------------------------------------------------------------------------

TOKEN = re.compile(r"""
    (?P<ws>\s+|//[^\n]*)
  | (?P<block>/\*)
  | (?P<str>b?r(?P<h>\#*)".*?"(?P=h)|b?"(?:\\.|[^"\\])*")
  | (?P<char>b?'(?:\\(?:u\{[^}]*\}|.[0-9a-fA-F]?)|[^\\'])')
  | (?P<life>'[A-Za-z_]\w*)
  | (?P<num>\d[\w]*(?:\.\d[\w]*)?)
  | (?P<id>(?:r\#)?[A-Za-z_]\w*)
  | (?P<punct>::|->|=>|==|!=|<=|>=|&&|\|\||\+=|-=|\*=|/=|%=|&=|\|=|\^=|\.\.=|\.\.\.|\.\.|.)
""", re.X | re.S)


class Tok:
    __slots__ = ("k", "t", "line")

    def __init__(self, k, t, line):
        self.k, self.t, self.line = k, t, line

    def __repr__(self):
        return self.t


def tokenize(src):
    out, i, line = [], 0, 1
    while i < len(src):
        m = TOKEN.match(src, i)
        kind = m.lastgroup if m.lastgroup != "h" else "str"
        text = m.group()
        if kind == "block":
            depth, j = 1, i + 2
            while depth:
                n = re.compile(r"/\*|\*/").search(src, j)
                depth += 1 if n.group() == "/*" else -1
                j = n.end()
            text, kind = src[i:j], "ws"
        if kind != "ws":
            out.append(Tok(kind, text, line))
        line += text.count("\n")
        i += len(text)
    return out


OPEN, CLOSE = {"(": ")", "[": "]", "{": "}"}, {")", "]", "}"}


def close(toks, i):
    """The index of the bracket closing the one at `i`."""
    depth = 0
    for j in range(i, len(toks)):
        t = toks[j]
        if t.k == "punct":
            if t.t in OPEN:
                depth += 1
            elif t.t in CLOSE:
                depth -= 1
                if depth == 0:
                    return j
    return len(toks) - 1


def close_angle(toks, i):
    """The index after the `>` closing the `<` at `i`."""
    depth = 0
    j = i
    while j < len(toks):
        t = toks[j].t
        if t in OPEN and toks[j].k == "punct":
            j = close(toks, j)
        elif t == "<":
            depth += 1
        elif t == ">":
            depth -= 1
            if depth == 0:
                return j + 1
        elif t == ">=":
            depth -= 1
            if depth == 0:
                return j
        j += 1
    return j


# The words that begin an item, which ends at its block or its `;`.
ITEMS = {"const", "enum", "fn", "impl", "mod", "static", "struct", "trait", "type", "use"}


def drop_tests(toks):
    """The tokens without `#[cfg(test)]` / `#[test]` items, fields and statements; the names of test
    modules kept in other files."""
    out, i, files = [], 0, []
    while i < len(toks):
        if toks[i].t == "#" and i + 1 < len(toks) and toks[i + 1].t == "[":
            e = close(toks, i + 1)
            attr = "".join(t.t for t in toks[i + 2:e])
            if attr in ("cfg(test)", "test") or attr.startswith("cfg(all(test"):
                j = e + 1
                while toks[j].t == "#":
                    j = close(toks, j + 1) + 1
                k, item = j, False
                while toks[k].t not in ("{", ";", "}") and (item or toks[k].t != ","):
                    item = item or toks[k].t in ITEMS
                    k = close(toks, k) + 1 if toks[k].t in ("(", "[") else k + 1
                if toks[k].t == ",":  # a field: `#[cfg(test)] x: T,`
                    i = k + 1
                elif toks[k].t == "}":
                    i = k
                elif toks[k].t == ";":
                    names = [toks[x + 1].t for x in range(j, k) if toks[x].t == "mod"]
                    files += names
                    i = k + 1
                else:
                    i = close(toks, k) + 1
                    if i < len(toks) and toks[i].t == ";":
                        i += 1
                continue
            i = e + 1  # other attributes say nothing here
            continue
        out.append(toks[i])
        i += 1
    return out, files


# ---- types: (name, [args]); references and boxes are the type itself ----

WRAP = {"Box", "Rc", "Arc", "Cow", "RefCell", "Cell", "Ref", "RefMut", "Reverse"}


def parse_type(toks, aliases):
    i = 0
    while i < len(toks) and (toks[i].t in ("&", "&&", "mut", "const", "*", "impl", "dyn", "pub", "?", "for") or toks[i].k == "life"):
        i += 1
    toks = toks[i:]
    if not toks:
        return None
    if toks[0].t == "(":
        e = close(toks, 0)
        parts = split_commas(toks[1:e])
        if len(parts) == 1 and not (e > 1 and toks[e - 1].t == ","):
            return parse_type(parts[0], aliases)
        return ("()", [parse_type(p, aliases) for p in parts])
    if toks[0].t == "[":
        inner = toks[1:close(toks, 0)]
        semi = [k for k, t in enumerate(inner) if t.t == ";"]
        return ("Vec", [parse_type(inner[:semi[0]] if semi else inner, aliases)])
    # a path: its last segment, with that segment's generics
    name, args, j = None, [], 0
    while j < len(toks):
        if toks[j].k == "id":
            name = toks[j].t
            j += 1
            if name in ("Fn", "FnMut", "FnOnce", "fn") and j < len(toks) and toks[j].t == "(":
                e = close(toks, j)
                ps = [parse_type(p, aliases) for p in split_commas(toks[j + 1:e])]
                ret = parse_type(cut_bounds(toks[e + 2:]), aliases) if e + 1 < len(toks) and toks[e + 1].t == "->" else None
                return ("Fn", [ps, ret])
            if j < len(toks) and toks[j].t == "<":
                e = close_angle(toks, j)
                parts = [p for p in split_commas(toks[j + 1:e - 1]) if p and p[0].k != "life"]
                args = []
                for p in parts:
                    if len(p) > 2 and p[1].t == "=":
                        p = p[2:]
                    args.append(parse_type(p, aliases))
                j = e
            if j < len(toks) and toks[j].t == "::":
                j += 1
                continue
        break
    if name in WRAP and args:
        return args[0]
    if name in ("Iterator", "IntoIterator", "DoubleEndedIterator", "ExactSizeIterator"):
        return ("Vec", args[:1])
    if name in aliases and not args:
        return aliases[name]
    return (name, args) if name else None


def cut_bounds(toks):
    d = 0
    for i, t in enumerate(toks):
        if t.t in ("(", "[", "<"):
            d += 1
        elif t.t in (")", "]", ">"):
            d -= 1
        elif t.t == "+" and d == 0:
            return toks[:i]
    return toks


def split_commas(toks, sep=","):
    out, cur, depth, angle = [], [], 0, 0
    for i, t in enumerate(toks):
        if t.k == "punct":
            if t.t in OPEN:
                depth += 1
            elif t.t in CLOSE:
                depth -= 1
            elif t.t == "<" and i and (toks[i - 1].k == "id" or toks[i - 1].t == "::"):
                angle += 1
            elif t.t == ">" and angle:
                angle -= 1
            elif t.t == sep and depth == 0 and angle == 0:
                out.append(cur)
                cur = []
                continue
        cur.append(t)
    if cur:
        out.append(cur)
    return out


class Fn:
    __slots__ = ("name", "owner", "trait", "params", "ret", "body", "crate", "file", "line", "calls", "is_mut")


class Sources:
    """Every struct and function of the crates."""

    def __init__(self):
        self.structs = {}       # name -> {field: type}
        self.struct_crate = {}
        self.dup_structs = set()
        self.enums = collections.defaultdict(dict)  # name -> {variant: [types]}
        self.aliases = {"StatSheet": ("Vec", [("i32", [])])}
        self.fns = []
        self.methods = {}       # (type, name) -> [Fn]
        self.free = collections.defaultdict(list)
        self.by_name = collections.defaultdict(list)
        self.consts = {}
        files = []
        for c in CRATES:
            root = os.path.join(REPO, "crates", c, "src")
            for d, _, names in sorted(os.walk(root)):
                files += [(c, os.path.join(d, n)) for n in sorted(names) if n.endswith(".rs")]
        self.files = []
        tests = set()
        for c, p in files:
            with open(p, encoding="utf-8") as f:
                toks, mods = drop_tests(tokenize(f.read()))
            base = os.path.dirname(p) if os.path.basename(p) in ("mod.rs", "lib.rs", "main.rs") else p[:-3]
            tests |= {os.path.join(base, m) for m in mods}
            self.files.append((c, p, toks))
        # a test module's file and those of the modules in it (`x_tests.rs` is named by a `#[path]`)
        self.files = [x for x in self.files if not x[1].endswith("_tests.rs") and not any(
            x[1] == m + ".rs" or x[1].startswith(m + os.sep) for m in tests)]
        self.tables = {}        # GameData table -> its info struct
        self.table_readers = {}  # GameData table -> its reader
        for c, p, toks in self.files:
            if p.endswith("ffh-data/src/lib.rs"):
                self.game_data(toks)
        for pass_ in (0, 1):  # types first, so that aliases are known
            for c, p, toks in self.files:
                self.items(c, p, toks, 0, len(toks), None, None, pass_)
        for f in self.fns:
            self.by_name[f.name].append(f)
            if f.owner:
                self.methods.setdefault((f.owner, f.name), []).append(f)
            else:
                self.free[f.name].append(f)

    def game_data(self, toks):
        """The tables of `game_data! { table: IdType => Info, reader; ... }` and the fields the macro
        declares for GameData besides them."""
        i = next(k for k in range(len(toks)) if toks[k].t == "game_data" and toks[k + 1].t == "!")
        e = close(toks, i + 2)
        fields = {}
        for row in split_commas(toks[i + 3:e], ";"):
            if row:
                table, key, info = row[0].t, row[2:3], row[4:5]
                self.tables[table] = info[0].t
                self.table_readers[table] = row[-1].t
                fields[table] = ("IdxVec", [parse_type(key, {}), parse_type(info, {})])
        i = next(k for k in range(len(toks)) if toks[k].t == "struct" and toks[k + 1].t == "GameData")
        for part in split_commas(toks[i + 3:close(toks, i + 2)]):
            part = strip_vis(part)
            if len(part) > 2 and part[1].t == ":" and part[0].k == "id":
                fields[part[0].t] = part[2:]
        self.structs["GameData"] = fields
        self.struct_crate["GameData"] = "ffh-data"

    def items(self, crate, path, toks, i, end, owner, trait, pass_):
        while i < end:
            t = toks[i].t
            if t == "struct" and toks[i + 1].k == "id" and toks[i + 1].t != "GameData":
                name = toks[i + 1].t
                j = i + 2
                if toks[j].t == "<":
                    j = close_angle(toks, j)
                while j < end and toks[j].t not in ("{", ";", "("):
                    j += 1
                e = close(toks, j) if toks[j].t != ";" else j
                if pass_ == 0 and toks[j].t == "{":
                    fields = {}
                    for part in split_commas(toks[j + 1:e]):
                        part = strip_vis(part)
                        if len(part) > 2 and part[1].t == ":":
                            fields[part[0].t] = part[2:]
                    if name in self.structs:
                        self.dup_structs.add(name)
                    if name not in self.structs or crate in ("ffh-data", "ffh-battle"):
                        self.structs[name] = fields
                        self.struct_crate[name] = crate
                i = e + 1
            elif t == "enum" and toks[i + 1].k == "id":
                j = i + 2
                while toks[j].t != "{":
                    j += 1
                e = close(toks, j)
                if pass_ == 0:
                    for part in split_commas(toks[j + 1:e]):
                        if part and len(part) > 1 and part[1].t == "(":
                            self.enums[toks[i + 1].t][part[0].t] = split_commas(part[2:close(part, 1)])
                i = e + 1
            elif t == "type" and toks[i + 1].k == "id" and owner is None:
                j = i
                while toks[j].t != ";":
                    j += 1
                if pass_ == 0 and toks[i + 2].t == "=":
                    self.aliases.setdefault(toks[i + 1].t, parse_type(toks[i + 3:j], self.aliases))
                i = j + 1
            elif t in ("const", "static") and toks[i + 1].k == "id" and toks[i + 1].t not in ("fn", "unsafe"):
                j = i
                while toks[j].t not in (";",):
                    j = close(toks, j) + 1 if toks[j].t in OPEN else j + 1
                if pass_ == 1:
                    eq = next((k for k in range(i, j) if toks[k].t == "="), j)
                    if toks[i + 2].t == ":":
                        self.consts.setdefault(toks[i + 1].t, parse_type(toks[i + 3:eq], self.aliases))
                    f = self.make_fn(crate, path, "const " + toks[i + 1].t, owner, trait, [], None, toks[eq:j + 1], toks[i].line)
                    self.fns.append(f)
                i = j + 1
            elif t in ("impl", "trait") and (i == 0 or toks[i - 1].t in ("}", ";", "{", "pub", "unsafe", "]", ")")):
                j = i + 1
                if toks[j].t == "<":
                    j = close_angle(toks, j)
                k = j
                while toks[k].t != "{":
                    k += 1
                head = toks[j:k]
                w = next((x for x, h in enumerate(head) if h.t == "where"), len(head))
                head = head[:w]
                tr = None
                fo = next((x for x, h in enumerate(head) if h.t == "for"), None)
                if t == "impl" and fo is not None:
                    tr = "".join(h.t for h in head[:fo])
                    head = head[fo + 1:]
                elif t == "trait":
                    head = head[:1]
                    tr = head[0].t
                e = close(toks, k)
                ty = parse_type(head, self.aliases)
                self.items(crate, path, toks, k + 1, e, ty[0] if ty else None, tr, pass_)
                i = e + 1
            elif t == "mod" and toks[i + 1].k == "id" and toks[i + 2].t == "{":
                e = close(toks, i + 2)
                self.items(crate, path, toks, i + 3, e, None, None, pass_)
                i = e + 1
            elif t == "macro_rules":
                j = i
                while toks[j].t not in OPEN:
                    j += 1
                e = close(toks, j)
                if pass_ == 1:
                    self.items(crate, path, toks, j + 1, e, None, None, pass_)
                i = e + 1
            elif t == "fn" and toks[i + 1].k == "id":
                j = i + 2
                if toks[j].t == "<":
                    j = close_angle(toks, j)
                if toks[j].t != "(":
                    i += 1
                    continue
                pe = close(toks, j)
                k = pe + 1
                while toks[k].t not in ("{", ";"):
                    k = close(toks, k) + 1 if toks[k].t in ("(", "[") else k + 1
                ret = None
                if toks[pe + 1].t == "->":
                    rt = toks[pe + 2:k]
                    w = next((x for x, h in enumerate(rt) if h.t == "where"), len(rt))
                    ret = rt[:w]
                e = close(toks, k) if toks[k].t == "{" else k
                if pass_ == 1:
                    params = []
                    for p in split_commas(toks[j + 1:pe]):
                        c = next((x for x, h in enumerate(p) if h.t == ":"), None)
                        params.append((p[:c], p[c + 1:]) if c is not None else (p, None))
                    f = self.make_fn(crate, path, toks[i + 1].t, owner, trait, params, ret, toks[k:e + 1], toks[i].line)
                    self.fns.append(f)
                i = e + 1
            elif t == "{":
                i = close(toks, i) + 1
            else:
                i += 1

    def make_fn(self, crate, path, name, owner, trait, params, ret, body, line):
        f = Fn()
        f.name, f.owner, f.trait, f.crate, f.file, f.line = name, owner, trait, crate, os.path.relpath(path, REPO), line
        f.params = [(p, parse_type(self_type(t, owner), self.aliases) if t else None) for p, t in params]
        f.ret = parse_type(self_type(ret, owner), self.aliases) if ret else None
        f.body = body
        f.calls = set()
        # changes the game: takes a `&mut` receiver or argument
        f.is_mut = any("&mut" in "".join(x.t for x in (p + (t or [])) if x.k != "life") for p, t in params)
        return f

    def field_type(self, ty, name):
        if ty and ty[0] in self.structs and name in self.structs[ty[0]]:
            t = self.structs[ty[0]][name]
            if isinstance(t, list):
                t = parse_type(t, self.aliases)
                self.structs[ty[0]][name] = t
            return t
        return None


def self_type(toks, owner):
    return [Tok("id", owner, t.line) if t.t == "Self" and owner else t for t in toks]


def strip_vis(part):
    while part and part[0].t == "pub":
        part = part[close(part, 1) + 1:] if len(part) > 1 and part[1].t == "(" else part[1:]
    return part


# ---------------------------------------------------------------------------------------------
# The walk: who reads which field
# ---------------------------------------------------------------------------------------------

SEQ = {"Vec", "Option", "IdxVec", "BTreeSet", "HashSet", "VecDeque", "BTreeMap", "HashMap", "Slab", "Result", "BinaryHeap"}
SAME = {"as_ref", "as_mut", "clone", "cloned", "copied", "iter", "iter_mut", "into_iter", "to_vec", "rev", "skip", "take", "filter",
        "step_by", "peekable", "skip_while", "take_while", "inspect", "chain", "borrow", "as_deref", "to_owned", "or", "or_else",
        "drain", "as_slice", "by_ref", "then_some", "fuse", "retain", "borrow_mut", "ok", "as_deref_mut", "as_mut_slice", "xor"}
OPT = {"first", "last", "get", "get_mut", "next", "nth", "pop", "find", "max_by_key", "min_by_key", "max_by", "min_by", "peek",
       "first_mut", "last_mut", "pop_front", "pop_back", "front", "back", "next_back", "reduce", "remove"}
UNW = {"unwrap", "expect", "unwrap_or", "unwrap_or_else", "unwrap_or_default", "swap_remove"}
ELEM_PARAM = {"filter", "map", "for_each", "any", "all", "find", "position", "retain", "is_some_and", "is_none_or", "map_or", "map_or_else",
              "and_then", "filter_map", "flat_map", "max_by_key", "min_by_key", "sort_by_key", "sort_unstable_by_key", "sort_by_cached_key",
              "take_while", "skip_while", "partition", "inspect", "find_map", "partition_point", "rposition", "dedup_by_key", "map_while",
              "binary_search_by_key", "try_for_each", "take_if", "try_fold"}
ACCUM = {"+=", "-=", "*=", "/=", "|=", "&=", "^=", "%="}
TWO_ELEM = {"max_by", "min_by", "sort_by", "sort_unstable_by", "reduce", "dedup_by"}


def elem(ty):
    if not ty or ty[0] not in SEQ or not ty[1]:
        return None
    if ty[0] in ("IdxVec", "Slab"):
        return ty[1][1] if len(ty[1]) > 1 else None
    if ty[0] in ("BTreeMap", "HashMap"):
        return ("()", list(ty[1]))
    return ty[1][0]


class Walk:
    """One function's body."""

    def __init__(self, src, fn, sink):
        self.s, self.f, self.sink = src, fn, sink
        self.scopes = [{}]
        self.t = fn.body
        if fn.owner:
            self.scopes[0]["self"] = (fn.owner, [])
        for pat, ty in fn.params:
            if ty is None:
                continue
            self.bind(pat, ty)

    def run(self):
        self.block(0, len(self.t))

    def look(self, name):
        for s in reversed(self.scopes):
            if name in s:
                return s[name]
        return self.s.consts.get(name)

    def read(self, ty, field, tok, how="read", at=None):
        self.sink(self.f, ty[0] if ty else None, field, tok.line, how, self.statement(at) if at is not None else None)

    def statement(self, i):
        """The (first, last) token of the statement around token `i`."""
        a = b = i
        while a > 0 and not (self.t[a - 1].k == "punct" and self.t[a - 1].t in (";", "{", "}")):
            a -= 1
        while b < len(self.t) and not (self.t[b].k == "punct" and self.t[b].t in (";", "{", "}")):
            b += 1
        return a, b

    # ---- patterns ----

    def bind(self, pat, ty):
        """Binds a pattern's names to their types; a struct pattern reads its fields."""
        pat = [p for p in pat if p.t not in ("&", "&&", "mut", "ref", "box") and p.k != "life"]
        if not pat:
            return
        alts = split_commas(pat, "|")
        if len(alts) > 1:
            for a in alts:
                self.bind(a, ty)
            return
        if len(pat) > 1 and pat[1].t == "@":
            self.scopes[-1][pat[0].t] = ty
            self.bind(pat[2:], ty)
            return
        if pat[0].t == "(" and close(pat, 0) == len(pat) - 1:
            parts = split_commas(pat[1:-1])
            args = ty[1] if ty and ty[0] == "()" else []
            if len(parts) == 1 and ty and ty[0] != "()":
                self.bind(parts[0], ty)
                return
            rest = next((i for i, p in enumerate(parts) if p and p[0].t == ".."), None)
            for i, p in enumerate(parts):
                j = i if rest is None or i < rest else len(args) - (len(parts) - i)
                self.bind(p, args[j] if 0 <= j < len(args) else None)
            return
        if pat[0].t == "[":
            for p in split_commas(pat[1:-1]):
                self.bind(p, elem(ty))
            return
        # a path
        j = 0
        while j + 2 < len(pat) and pat[j].k == "id" and pat[j + 1].t == "::":
            j += 2
        if pat[j].k != "id":
            return
        name = pat[j].t
        if j + 1 < len(pat) and pat[j + 1].t == "(":
            parts = split_commas(pat[j + 2:close(pat, j + 1)])
            if name in ("Some", "Ok"):
                self.bind(parts[0] if parts else [], elem(ty))
            else:
                en = pat[j - 2].t if j >= 2 else None
                en = self.f.owner if en == "Self" else en
                types = self.s.enums.get(en, {}).get(name, [])
                for i, p in enumerate(parts):
                    self.bind(p, parse_type(types[i], self.s.aliases) if i < len(types) else None)
            return
        if j + 1 < len(pat) and pat[j + 1].t == "{":
            st = self.f.owner if name == "Self" else name
            known = (st, []) if st in self.s.structs else None
            for p in split_commas(pat[j + 2:close(pat, j + 1)]):
                p = [x for x in p if x.t not in ("ref", "mut")]
                if not p or p[0].t == "..":
                    continue
                fty = self.s.field_type(known, p[0].t)
                if known and not (len(p) > 2 and p[2].t == "_"):
                    self.read(known, p[0].t, p[0], "pattern")
                self.bind(p[2:] if len(p) > 2 else p[:1], fty)
            return
        if len(pat) == 1 and (name[0].islower() or name[0] == "_") and name not in ("true", "false"):
            self.scopes[-1][name] = ty

    # ---- statements and expressions ----

    def until(self, i, end, stops):
        """The first token at depth 0 from `i` that is one of `stops`."""
        while i < end:
            t = self.t[i]
            if t.k == "punct" and t.t in stops:
                return i
            i = close(self.t, i) + 1 if t.k == "punct" and t.t in OPEN else i + 1
        return end

    def block(self, i, end):
        """Statements or any run of expressions; returns the type of the last one."""
        T = self.t
        last = None
        pending = None
        while i < end:
            t = T[i]
            x = t.t
            if t.k == "id":
                if x == "let":
                    cond = i > 0 and T[i - 1].t in ("if", "while", "&&")
                    eq = i + 1
                    while eq < end and T[eq].t not in ("=", ";"):
                        eq = close(T, eq) + 1 if T[eq].t in OPEN else eq + 1
                    pat = T[i + 1:eq]
                    ty = None
                    c = next((k for k, p in enumerate(pat) if p.t == ":" and depth0(pat, k)), None)
                    if c is not None:
                        ty = parse_type(self_type(pat[c + 1:], self.f.owner), self.s.aliases)
                        pat = pat[:c]
                    if eq < end and T[eq].t == "=":
                        got, j = self.expr(eq + 1, end, no_struct=cond)
                        if ty is None or ty[0] in ("Vec", "_"):
                            ty = got or ty
                    else:
                        j = eq
                    if cond:
                        pending = pending or {}
                        self.scopes.append(pending)
                        self.bind(pat, ty)
                        self.scopes.pop()
                        # visible to the rest of the condition too (`if let Some(x) = a && x.f`)
                        self.scopes[-1].update(pending)
                    else:
                        self.bind(pat, ty)
                    i, last = j, None
                    continue
                if x == "for" and T[i + 1].t != "<":
                    j = i + 1
                    while T[j].t != "in":
                        j = close(T, j) + 1 if T[j].t in OPEN else j + 1
                    ty, k = self.expr(j + 1, end, no_struct=True)
                    pending = {}
                    self.scopes.append(pending)
                    self.bind(T[i + 1:j], elem(ty))
                    self.scopes.pop()
                    i, last = k, None
                    continue
                if x == "match":
                    last, i = self.match(i, end)
                    continue
                if x in ("if", "while", "else", "loop", "return", "break", "continue", "move", "unsafe", "in", "as", "mut", "ref", "where", "pub", "use"):
                    if x == "use":
                        while i < end and T[i].t != ";":
                            i += 1
                    if x == "as":  # `x as T`: skip the type
                        i += 1
                    i += 1
                    last = None
                    continue
                if x in ("fn", "struct", "enum", "impl", "const", "static", "type"):
                    # an item inside a function
                    j = i
                    while j < end and T[j].t not in ("{", ";"):
                        j = close(T, j) + 1 if T[j].t in ("(", "[") else j + 1
                    if x in ("fn", "impl") and j < end and T[j].t == "{":
                        e = close(T, j)
                        self.nested(i, e)
                        i = e + 1
                    else:
                        i = (close(T, j) if j < end and T[j].t == "{" else j) + 1
                    last = None
                    continue
                last, i = self.expr(i, end)
                continue
            if x == "{" and t.k == "punct":
                e = close(T, i)
                self.scopes.append(pending or {})
                pending = None
                last = self.block(i + 1, e)
                self.scopes.pop()
                i = e + 1
                continue
            if x == ";" or x == ",":
                last = None
                i += 1
                continue
            j0 = i
            last, i = self.expr(i, end)
            if i <= j0:
                i = j0 + 1
        return last

    def nested(self, i, e):
        toks = self.t[i:e + 1]
        before = len(self.s.fns)
        self.s.items(self.f.crate, os.path.join(REPO, self.f.file), toks, 0, len(toks), None, None, 1)
        for f in self.s.fns[before:]:
            f.name = self.f.name  # its reads are its parent's
            Walk(self.s, f, self.sink).run()
            self.f.calls |= f.calls
        del self.s.fns[before:]

    def match(self, i, end):
        """`match X { pat => body, ... }` at `i`: (type of the arms, index after)."""
        T = self.t
        ty, j = self.expr(i + 1, end, no_struct=True)
        while j < end and T[j].t != "{":
            j = close(T, j) + 1 if T[j].t in OPEN else j + 1
        if j >= end:
            return None, end
        e = close(T, j)
        out = None
        k = j + 1
        while k < e:
            a = k
            while a < e and T[a].t != "=>":
                a = close(T, a) + 1 if T[a].t in OPEN else a + 1
            pat = T[k:a]
            g = next((n for n, p in enumerate(pat) if p.t == "if" and depth0(pat, n)), None)
            self.scopes.append({})
            self.bind(pat[:g] if g is not None else pat, ty)
            if g is not None:
                self.block(k + g + 1, a)
            if a + 1 < e and T[a + 1].t == "{":
                be = close(T, a + 1)
                r = self.block(a + 2, be)
                k = be + 1
                if k < e and T[k].t == ",":
                    k += 1
            else:
                be = self.until(a + 1, e, (",",))
                r = self.block(a + 1, be)
                k = be + 1
            self.scopes.pop()
            out = out or r
        return self.postfix(out, e + 1, end)

    def expr(self, i, end, no_struct=False):
        """An expression up to an operator of low precedence: (type, index after). Operators are
        walked over; the type is the first operand's when nothing but `||`, `&&` or a comparison
        follows is not needed, so a binary expression has none."""
        T = self.t
        start = i
        ty = None
        n = 0
        while i < end:
            t = T[i]
            x = t.t
            if t.k == "punct":
                if x in (";", ",", "=>", ")", "]", "}"):
                    break
                if x == "{":
                    if no_struct:
                        break
                    e = close(T, i)
                    self.scopes.append({})
                    ty = self.block(i + 1, e)
                    self.scopes.pop()
                    ty, i = self.postfix(ty, e + 1, end)
                    n += 1
                    break  # a block ends the expression (`if ... {} else {}` is taken up by block())
                if x == "|" or x == "||":
                    prev = T[i - 1].t if i else "{"
                    if i == start or prev in ("(", ",", "=", "move", "{", ";", "=>", "return", "&", "["):
                        ret, i = self.closure(i, end, [])
                        ty = ("Fn", [self.closure_params, ret])
                        n += 1
                        continue
                if x in ("&", "*", "&&", "-", "!") and (i == start or T[i - 1].k == "punct" and T[i - 1].t not in (")", "]", "?")):
                    i += 1
                    continue
                if x == "(":
                    e = close(T, i)
                    parts = split_ranges(T, i + 1, e)
                    types = [self.expr_all(a, b) for a, b in parts]
                    ty = types[0] if len(types) == 1 and T[e - 1].t != "," else ("()", types)
                    ty, i = self.postfix(ty, e + 1, end)
                    n += 1
                    continue
                if x == "[":
                    e = close(T, i)
                    semi = self.until(i + 1, e, (";",))
                    types = [self.expr_all(a, b) for a, b in split_ranges(T, i + 1, semi)]
                    if semi < e:
                        self.block(semi + 1, e)
                    ty, i = self.postfix(("Vec", [next((q for q in types if q), None)]), e + 1, end)
                    n += 1
                    continue
                if x in ("..", "..="):
                    ty = None
                    n = 2
                    i += 1
                    continue
                if x == "<":  # `<T as Trait>::f` at the start, else a comparison
                    if i == start:
                        i = close_angle(T, i)
                        continue
                # a binary operator
                n += 1
                ty = None if x not in ("=",) else ty
                i += 1
                continue
            if t.k != "id":
                ty, i = self.postfix(("lit", []) if t.k != "life" else None, i + 1, end)
                n += 1
                continue
            if x == "else" and i != start:  # `let .. = .. else {`
                break
            if x in ("if", "while", "loop", "else", "unsafe", "for") and i == start:
                # `if` as a value: the condition is walked, then each block
                return self.if_value(i, end)
            if x == "match":
                ty, i = self.match(i, end)
                n += 1
                continue
            if x == "move":
                i += 1
                continue
            if x == "as":
                i += 1
                # skip the type
                while i < end and (T[i].k == "id" or T[i].t in ("::",)):
                    i += 1
                    if i < end and T[i].t not in ("::",):
                        break
                    while i < end and T[i].t == "::":
                        i += 2
                ty = ("i32", [])
                continue
            if x in ("return", "break", "continue", "in", "mut", "ref", "let"):
                if x == "let":
                    # `a && let Some(x) = ..`: hand back to block()
                    break
                i += 1
                continue
            ty, i = self.primary(i, end, no_struct)
            n += 1
        return (ty if n == 1 else (ty if n and ty and ty[0] in ("()",) else (ty if n == 1 else None))), i

    def expr_all(self, a, b):
        """The type of the whole range (an argument), walking all of it."""
        ty, j = self.expr(a, b)
        if j < b:
            self.block(j, b)
            ty = None
        return ty

    def if_value(self, i, end):
        T = self.t
        # find the end of the chain: if cond {..} else if cond {..} else {..}
        j = i
        out = None
        while j < end:
            k = j
            while k < end and not (T[k].t == "{" and T[k].k == "punct"):
                if T[k].t == "match":
                    break
                k = close(T, k) + 1 if T[k].t in ("(", "[") and T[k].k == "punct" else k + 1
                if k < end and T[k].t in (";",):
                    return None, k
            if k >= end:
                self.block(j, end)
                return out, end
            e = close(T, k)
            before = len(self.scopes)
            ty = self.block(j, e + 1) if T[j].t not in ("else", "loop", "unsafe") or k != j + 1 else self.block(j + 1, e + 1)
            del self.scopes[before:]
            out = out or ty
            j = e + 1
            if not (j < end and T[j].t == "else"):
                break
            if T[j + 1].t == "if":
                j += 1
        return self.postfix(out, j, end)

    def closure(self, i, end, ptypes):
        """A closure at `|`: (its body's type, index after)."""
        T = self.t
        if T[i].t == "||":
            j, params = i + 1, []
        else:
            j = i + 1
            while T[j].t != "|":
                j = close(T, j) + 1 if T[j].t in OPEN else j + 1
            params = split_commas(T[i + 1:j])
            j += 1
        self.scopes.append({})
        for n, p in enumerate(params):
            c = next((k for k, q in enumerate(p) if q.t == ":" and depth0(p, k)), None)
            ty = ptypes[n] if n < len(ptypes) else None
            if c is not None:
                ty = parse_type(self_type(p[c + 1:], self.f.owner), self.s.aliases) or ty
                p = p[:c]
            self.bind(p, ty)
            ptypes = ptypes[:n] + [ty] + ptypes[n + 1:] if n < len(ptypes) else ptypes + [ty]
        ret = None
        if j < end and T[j].t == "->":
            k = self.until(j, end, ("{",))
            ret = parse_type(T[j + 1:k], self.s.aliases)
            j = k
        if j < end and T[j].t == "{":
            e = close(T, j)
            got = self.block(j + 1, e)
            j = e + 1
        else:
            got, k = self.expr(j, end)
            if k < end and T[k].t not in (",", ")", "]", "}", ";"):
                k2 = self.until(k, end, (",", ";"))
                self.block(k, k2)
                k, got = k2, None
            j = k
        self.scopes.pop()
        self.closure_params = ptypes
        return ret or got, j

    def args(self, i, ptypes_of):
        """Walks the arguments of the call whose `(` is at `i`; returns (types, closure return, index after)."""
        T = self.t
        e = close(T, i)
        types, ret = [], None
        for n, (a, b) in enumerate(split_ranges(T, i + 1, e)):
            k = a + 1 if T[a].t == "move" else a
            if k < b and T[k].t in ("|", "||"):
                r, j = self.closure(k, b, ptypes_of(n))
                ret = r or ret
                types.append(("Fn", [[], r]))
            elif k + 1 < b and T[k].t == "&" and T[k + 1].t in ("|", "||"):
                r, j = self.closure(k + 1, b, ptypes_of(n))
                ret = r or ret
                types.append(("Fn", [[], r]))
            else:
                types.append(self.expr_all(a, b))
        return types, ret, e + 1

    def fn_params(self, fns, skip_self):
        def of(n):
            for f in fns:
                ps = [t for p, t in f.params if not (len(p) and p[-1].t == "self")]
                if n < len(ps) and ps[n] and ps[n][0] == "Fn":
                    return ps[n][1][0]
            return []
        return of

    def ret_of(self, fns):
        rets = {json.dumps(f.ret) for f in fns if f.ret}
        return fns[0].ret if len(rets) == 1 and fns[0].ret else (next((f.ret for f in fns if f.ret), None) if len(rets) == 1 else None)

    def primary(self, i, end, no_struct):
        T = self.t
        x = T[i].t
        # a macro
        if i + 1 < end and T[i + 1].t == "!" and i + 2 < end and T[i + 2].t in OPEN:
            e = close(T, i + 2)
            for a, b in split_ranges(T, i + 3, e):
                self.expr_all(a, b)
            return self.postfix(None, e + 1, end)
        # a path
        segs = [x]
        j = i + 1
        while j + 1 < end and T[j].t == "::":
            if T[j + 1].t == "<":
                j = close_angle(T, j + 1)
                continue
            if T[j + 1].k != "id":
                break
            segs.append(T[j + 1].t)
            j += 2
        name = segs[-1]
        if len(segs) == 1:
            if x == "self":
                return self.postfix(self.look("self"), j, end)
            if j < end and T[j].t == "(":
                if x in ("Some", "Ok"):
                    types, _, j = self.args(j, lambda n: [])
                    return self.postfix(("Option", types[:1]), j, end)
                local = self.look(x)
                if local and local[0] == "Fn":
                    ps = local[1][0]
                    _, _, j = self.args(j, lambda n: ps[n][1][0] if n < len(ps) and ps[n] and ps[n][0] == "Fn" else [])
                    return self.postfix(local[1][1], j, end)
                fns = [f for f in self.s.free.get(x, ()) if f.crate == self.f.crate] or self.s.free.get(x, [])
                self.f.calls.add(x)
                _, _, j = self.args(j, self.fn_params(fns, False))
                return self.postfix(self.ret_of(fns) if fns else None, j, end)
            if j < end and T[j].t == "{" and not no_struct and x[0].isupper():
                return self.literal(x, j, end)
            if x in self.s.consts:
                self.f.calls.add("const " + x)
            elif self.look(x) is None:
                self.f.calls.add(x)  # a function named as a value
            return self.postfix(self.look(x), j, end)
        self.f.calls.add("const " + name if name in self.s.consts else name)
        owner = segs[-2] if segs[-2] != "Self" else self.f.owner
        if j < end and T[j].t == "(":
            fns = self.s.methods.get((owner, name)) or self.s.free.get(name, []) if owner else self.s.free.get(name, [])
            types, ret, j = self.args(j, self.fn_params(fns, False))
            ty = self.ret_of(fns) if fns else None
            if not fns and name in ("new", "default", "from") and owner in self.s.structs:
                ty = (owner, [])
            return self.postfix(ty, j, end)
        if j < end and T[j].t == "{" and not no_struct and name[0].isupper():
            return self.literal(owner if name == "Self" else name, j, end)
        return self.postfix(self.s.consts.get(name), j, end)

    def literal(self, name, j, end):
        """A struct literal at its `{`: its fields are written, its values walked."""
        T = self.t
        name = self.f.owner if name == "Self" else name
        e = close(T, j)
        for a, b in split_ranges(T, j + 1, e):
            if a < b and T[a].k == "id" and a + 1 < b and T[a + 1].t == ":":
                self.expr_all(a + 2, b)
            else:
                self.expr_all(a + 1 if T[a].t == ".." else a, b)
        return self.postfix((name, []) if name in self.s.structs else None, e + 1, end)

    def postfix(self, ty, i, end):
        T = self.t
        while i < end:
            x = T[i].t
            if T[i].k != "punct":
                return ty, i
            if x == "?":
                ty = elem(ty)
                i += 1
            elif x == "[":
                e = close(T, i)
                rng = any(T[k].t in ("..", "..=") and depth0_range(T, i + 1, k) for k in range(i + 1, e))
                self.expr_all(i + 1, e)
                if not rng:
                    if ty and ty[0] in ("BTreeMap", "HashMap"):
                        ty = ty[1][1] if len(ty[1]) > 1 else None
                    elif ty and ty[0] not in SEQ and self.s.methods.get((ty[0], "index")):
                        ty = self.ret_of(self.s.methods[(ty[0], "index")])
                    else:
                        ty = elem(ty)
                i = e + 1
            elif x == "(":
                _, _, i = self.args(i, lambda n: [])
                ty = ty[1][1] if ty and ty[0] == "Fn" else None
            elif x == "." and i + 1 < end and T[i + 1].k == "num":
                # `x.0`, `x.0.1`
                for n in T[i + 1].t.split("."):
                    ty = ty[1][int(n)] if ty and ty[0] == "()" and n.isdigit() and int(n) < len(ty[1]) else None
                i += 2
            elif x == "." and i + 1 < end and T[i + 1].k == "id":
                name = T[i + 1].t
                j = i + 2
                if j < end and T[j].t == "::" and T[j + 1].t == "<":
                    k = close_angle(T, j + 1)
                    fish = T[j + 2:k - 1]
                    j = k
                else:
                    fish = None
                if j < end and T[j].t == "(" and T[j].k == "punct":
                    ty, i = self.method(ty, name, T[i + 1], j, fish)
                    continue
                k = j  # a write?  x.f = .., x.f[i] = ..
                while k < end and T[k].t == "[":
                    k = close(T, k) + 1
                how = "read" if k >= end else "write" if T[k].t == "=" else "accum" if T[k].t in ACCUM else "read"
                self.read(ty, name, T[i + 1], how, i)
                ty = self.s.field_type(ty, name)
                i = j
            else:
                return ty, i
        return ty, i

    def method(self, ty, name, tok, j, fish):
        self.f.calls.add(name)
        # (the containers' own methods are the rules below, not their generic definitions)
        fns = self.s.methods.get((ty[0], name)) if ty and ty[0] not in SEQ else None
        if fns is None and ty is None and name not in SAME | OPT | UNW | ELEM_PARAM | TWO_ELEM:
            fns = [f for f in self.s.by_name.get(name, ()) if f.owner] or None
        if fns:
            _, _, i = self.args(j, self.fn_params(fns, True))
            return self.ret_of(fns), i
        e = elem(ty)
        opt = bool(ty) and ty[0] in ("Option", "Result")

        def ptypes(n):
            if name in ELEM_PARAM:
                return [e]
            if name in TWO_ELEM:
                return [e, e]
            if name == "fold":
                return [None, e]
            if name == "for_each_enumerated":
                return []
            return []
        types, ret, i = self.args(j, ptypes)
        if name in SAME:
            if ty and ty[0] == "Slab" and name in ("iter", "iter_mut"):
                return ("Vec", [("()", list(ty[1]))]), i
            return (("Vec", [e]) if name in ("iter", "iter_mut", "into_iter", "drain") and e else ty), i
        if name in ("then",):
            return ("Option", [ret]), i
        if name in OPT:
            if name in ("get", "get_mut", "remove") and ty and ty[0] in ("BTreeMap", "HashMap"):
                return ("Option", [ty[1][1] if len(ty[1]) > 1 else None]), i
            return ("Option", [e]), i
        if name in ("max", "min"):
            return (("Option", [e]) if e and not opt else ty), i
        if name in UNW:
            return e or (types[0] if types and types[0] and types[0][0] != "Fn" else None), i
        if name == "keys":
            return ("Vec", [ty[1][0]]) if ty and ty[0] in ("IdxVec", "BTreeMap", "HashMap", "Slab") and ty[1] else None, i
        if name in ("values", "values_mut"):
            return ("Vec", [ty[1][1]]) if ty and ty[0] in ("BTreeMap", "HashMap") and len(ty[1]) > 1 else None, i
        if name == "iter_enumerated":
            return ("Vec", [("()", list(ty[1]))]) if ty and ty[0] == "IdxVec" else None, i
        if name == "enumerate":
            return ("Vec", [("()", [("usize", []), e])]), i
        if name == "zip":
            return (("Option" if opt else "Vec"), [("()", [e, elem(types[0]) if types else None])]), i
        if name in ("windows", "chunks"):
            return ("Vec", [("Vec", [e])]), i
        if name == "map":
            return (("Option" if opt else "Vec"), [ret]), i
        if name == "and_then" or name == "find_map":
            return ret, i
        if name in ("filter_map", "flat_map", "map_while"):
            return ("Vec", [elem(ret)]), i
        if name == "flatten":
            return (("Option" if opt else "Vec"), [elem(e)]), i
        if name in ("map_or", "map_or_else"):
            return ret or (types[0] if types else None), i
        if name == "collect":
            if fish:
                t = parse_type(fish, self.s.aliases)
                if t and t[1] and t[1][0] and t[1][0][0] != "_":
                    return t, i
            return ("Vec", [e]), i
        if name in ("ok_or", "ok_or_else"):
            return ("Result", [e]), i
        if name in ("len", "sum", "count", "abs", "idx"):
            return ("i32", []), i
        if name in ("partition",):
            return ("()", [("Vec", [e]), ("Vec", [e])]), i
        return None, i


def depth0(toks, k):
    d = 0
    for t in toks[:k]:
        if t.k == "punct":
            if t.t in OPEN:
                d += 1
            elif t.t in CLOSE:
                d -= 1
    return d == 0


def depth0_range(T, a, k):
    return depth0(T[a:k + 1], k - a)


def split_ranges(T, a, e):
    """(start, end) of each comma-separated part of `T[a:e]`, closures' `|a, b|` kept whole."""
    out, i, s = [], a, a
    while i < e:
        t = T[i]
        if t.k == "punct":
            if t.t in OPEN:
                i = close(T, i) + 1
                continue
            if t.t == "|" and (i == s or T[i - 1].t in ("move", "&", "=", "=>", "{")):
                i += 1
                while i < e and T[i].t != "|":
                    i = close(T, i) + 1 if T[i].t in OPEN else i + 1
            elif t.t == "::" and i + 1 < e and T[i + 1].t == "<":
                i = close_angle(T, i + 1)
                continue
            elif t.t == ",":
                out.append((s, i))
                s = i + 1
        i += 1
    if s < e:
        out.append((s, e))
    return out


# ---------------------------------------------------------------------------------------------
# JSON keys of the fields, and who sets them
# ---------------------------------------------------------------------------------------------

class Keys:
    """Which JSON key each struct field is read from, by following the readers of crates/ffh-data."""

    def __init__(self, src):
        self.s = src
        self.readers = {f.name: f for f in src.fns if f.crate == "ffh-data" and "/infos/" in f.file and not f.owner
                        and any(t and t[0] in ("Rd", "Vec") and (t[0] == "Rd" or t[1] and t[1][0] and t[1][0][0] == "Rd") for _, t in f.params)}
        for f in src.fns:  # `InfoBase::read`, `Training::read`
            if f.crate == "ffh-data" and "/infos/" in f.file and f.owner and any(t and t[0] == "Rd" for _, t in f.params):
                self.readers[f.owner + "::" + f.name] = f
        # table -> {(struct, field): {(path, default)}}
        self.of = {}
        for table, reader in src.table_readers.items():
            out = collections.defaultdict(set)
            self.follow(self.readers[reader], (), out, 0)
            # a nested record's own key says more than the record's
            self.of[table] = {k: {p for p in v if not any(q[0] != p[0] and q[0][:len(p[0])] == p[0] for q in v)} for k, v in out.items()}

    def follow(self, fn, prefix, out, depth):
        """Records the keys `fn` reads for each struct field, its reader argument at `prefix`; answers all of them."""
        if depth > 6:
            return set()
        T, at, local, all_keys = fn.body, {}, {}, set()
        tags = {T[i + 1].t: T[i + 6].t.strip('"') for i in range(len(T) - 6) if T[i].t == "const" and T[i + 6].k == "str"}
        for p, t in fn.params:
            if t and "Rd" in repr(t):
                at[p[-1].t] = prefix

        def keys(a, b, whole=False):
            """The keys read by the tokens `a..b`."""
            found = set()
            i = a
            while i < b:
                t = T[i]
                if t.k == "id" and t.t in at and T[i - 1].t != ".":
                    if T[i + 1].t == "." and T[i + 2].t not in ("cx", "v", "reg"):
                        # rd.int("key"), rd.pairs_int::<T>("key", 0)
                        j = i + 3
                        if T[j].t == "::":
                            j = close_angle(T, j + 1)
                        if T[j].t == "(" and T[j + 1].k == "str":
                            e = close(T, j)
                            d = None
                            if T[i + 2].t.endswith("_or") and T[j + 2].t == ",":
                                d = "".join(x.t for x in T[j + 3:e])
                            found.add((at[t.t] + (T[j + 1].t.strip('"'),), d))
                        elif T[j].t == "(" and T[i + 2].t in ("text", "scalar_text", "children"):
                            found.add((at[t.t], None))
                if t.k == "id" and i + 1 < b and T[i + 1].t in ("(", "::") and T[i - 1].t != ".":
                    # helper(rd, "key"), read_x(rd, ..), Training::read(rd)
                    j, name = i, t.t
                    while T[j + 1].t == "::":
                        if T[j + 2].t == "<":
                            j = close_angle(T, j + 2) - 1
                        else:
                            name = name + "::" + T[j + 2].t
                            j += 2
                    parts = name.split("::")
                    name = parts[-1] if parts[-1] in self.readers else "::".join(parts[-2:])
                    if T[j + 1].t == "(" and name in self.readers:
                        e = close(T, j + 1)
                        arg = [x for x in T[j + 2:e] if x.t not in ("&", "crate")]
                        if arg and arg[0].t in at:
                            strs = [tags.get(p[0].t, p[0].t.strip('"')) for p in split_commas(arg)[1:2] if len(p) == 1 and (p[0].k == "str" or p[0].t in tags)]
                            if strs:
                                found.add((at[arg[0].t] + (strs[0],), None))
                                self.follow(self.readers[name], at[arg[0].t] + (strs[0],), out, depth + 1)
                            else:
                                found |= self.follow(self.readers[name], at[arg[0].t], out, depth + 1)
                        i = e
                elif t.k == "id" and t.t in self.readers and T[i - 1].t == "(" and T[i + 1].t == ")" and not whole:
                    # .filter_map(read_x): the list read before it
                    for p, _ in list(found):
                        self.follow(self.readers[t.t], p, out, depth + 1)
                if t.k == "id" and t.t in local and T[i - 1].t != ".":
                    found |= local[t.t]
                i += 1
            return found

        i = 0
        while i < len(T):
            t = T[i].t
            if t in ("let", "for"):
                stop = "=" if t == "let" else "in"
                j = i + 1
                while T[j].t not in (stop, ";"):
                    j += 1
                if T[j].t != ";":
                    e = j + 1
                    while e < len(T) and T[e].t != ";" and not (T[e].t == "{" and (t == "for" or T[i - 1].t in ("if", "while"))) and T[e].t != "else":
                        e = close(T, e) + 1 if T[e].t in OPEN else e + 1
                    got = keys(j + 1, e)
                    for p in T[i + 1:j]:
                        if p.k == "id" and p.t[0].islower() and p.t != "mut" and got:
                            local[p.t] = got
                            at.setdefault(p.t, sorted(got, key=repr)[0][0])
                    all_keys |= got
            elif T[i].k == "id" and T[i + 1].t == "{" and (t in self.s.structs or t == "Self") and T[i - 1].t not in ("->", "impl", "struct", "for"):
                name = fn.owner if t == "Self" else t
                for a, b in split_ranges(T, i + 2, close(T, i + 1)):
                    if T[a].k != "id":
                        continue
                    k = keys(a + 2, b) if T[a + 1].t == ":" else local.get(T[a].t, set())
                    out[(name, T[a].t)] |= k
                    all_keys |= k
            elif t == "." and T[i + 1].k == "id" and T[i + 2].t in ("=", "[") and T[i - 1].k == "id":
                eq = i + 2
                while T[eq].t == "[":
                    eq = close(T, eq) + 1
                if T[eq].t != "=":
                    i += 1
                    continue
                e = eq
                while e < len(T) and T[e].t != ";":
                    e = close(T, e) + 1 if T[e].t in OPEN else e + 1
                k = keys(eq + 1, e)
                st = next((p[1][0] for p in fn.params if p[1] and p[0][-1].t == T[i - 1].t), None)
                if st:
                    out[(st, T[i + 1].t)] |= k
                all_keys |= k
            i += 1
        return all_keys | keys(0, len(T), True)


def default(v, d=None):
    """Is a data value the same as leaving the key out?"""
    if d is not None and not isinstance(v, (list, dict)):
        return json.dumps(v).strip('"') == d.strip('"').strip()
    if isinstance(v, dict):
        return all(default(x) for x in v.values())
    if isinstance(v, list):
        return all(default(x) for x in v)
    return v in (0, False, None, "", "NONE")


def at_path(row, path):
    """The values at a key path, lists entered."""
    vals = [row]
    for k in path:
        nxt = []
        for v in vals:
            for x in v if isinstance(v, list) else [v]:
                if isinstance(x, dict) and k in x:
                    nxt.append(x[k])
        vals = nxt
    return vals


# ---------------------------------------------------------------------------------------------
# The verdicts
# ---------------------------------------------------------------------------------------------

Read = collections.namedtuple("Read", "fn field line how stmt")


class Audit:
    def __init__(self):
        self.src = s = Sources()
        self.keys = Keys(s)
        self.rows = lib.tables()
        self.reads = collections.defaultdict(list)     # (struct, field) -> [Read]
        self.untyped = collections.defaultdict(list)   # field -> [Read]
        self.stmts = collections.defaultdict(list)     # (function, statement) -> the fields it writes
        for f in list(s.fns):
            Walk(s, f, self.sink).run()
        self.owners = collections.defaultdict(set)     # field name -> the structs that have one
        for n, fs in s.structs.items():
            for x in fs:
                self.owners[x].add(n)
        self.liveness()
        self.entity_fields()
        self.dead_state = self.find_dead_state()
        self.writes_of = collections.defaultdict(list)
        for (f, _), w in self.stmts.items():
            self.writes_of[f] += w
        self.enders = self.dead_ends()

    def sink(self, fn, struct, field, line, how, stmt):
        r = Read(fn, field, line, how, stmt)
        if struct and how in ("write", "accum"):
            self.stmts[(id(fn), stmt)].append((struct, field))
        if struct:
            self.reads[(struct, field)].append(r)
        else:
            self.untyped[field].append(r)

    # ---- which functions the rules run ----

    def liveness(self):
        """`rule`: the functions of the rules crates that something changing the game reaches: every
        function taking a `&mut` that another crate calls (a command, the turn), the trait
        implementations, and whatever those call. The rest answer questions: of the AI, of the
        client, or of nobody."""
        s = self.src
        ours = [f for f in s.fns if f.crate in RULES or f.crate == "ffh-data"]
        outside = collections.defaultdict(set)
        for f in s.fns:
            if f.crate not in RULES and f.crate != "ffh-data":
                for c in f.calls:
                    outside[c].add(f.crate)
        engine = {c for c, by in outside.items() if by - {"ffh-cppai"}}

        def reach(roots):
            seen, todo = set(), list(roots)
            while todo:
                f = todo.pop()
                if id(f) in seen:
                    continue
                seen.add(id(f))
                for c in f.calls:
                    todo += [g for g in s.by_name.get(c, ()) if g.crate in RULES or g.crate == "ffh-data"]
            return seen
        loads = {"load_patched", "load_from_source", "load", "load_tables", "derive", "global"}
        self.rule = reach(f for f in ours if f.crate != "ffh-data" and (f.trait or f.is_mut and f.name in engine))
        self.load = reach(f for f in ours if f.crate == "ffh-data" and f.name in loads)
        self.asked = {}
        for c in ("ffh-ai", "ffh-play", "ffh-cli", "ffh-stress", "ffh-harness", "ffh-web", "ffh-cppai"):
            self.asked[c] = reach(f for f in ours if c in outside.get(f.name, ()))

    def reader(self, r):
        """Who a read belongs to."""
        f = r.fn
        if f.crate in RULES or f.crate == "ffh-data":
            if "/telemetry" in f.file:
                return "telemetry"
            if f.crate == "ffh-data" and id(f) in self.load and id(f) not in self.rule:
                return "load"
            if id(f) in self.rule:
                return "rule"
            for c, seen in self.asked.items():
                if id(f) in seen:
                    return "core for " + c[4:]
            return "core, uncalled"
        return f.crate[4:]

    # ---- the fields and who sets them ----

    def entity_fields(self):
        """(struct, field) -> {key path as text: [entries that set it]} over every table."""
        self.set_by = collections.defaultdict(lambda: collections.defaultdict(list))
        self.where = {}
        self.unmapped = []
        for table, fields in self.keys.of.items():
            rows = self.rows.get(table, [])
            info = self.src.tables[table]
            known = set()
            for (st, fd), paths in fields.items():
                paths = {p for p in paths if p[0] and (p[0] != ("type",) or st == "InfoBase")}
                known |= {p[0][0] for p in paths}
                self.where.setdefault((st, fd), set()).add(table)
                for path, d in paths:
                    k = table + ":" + ".".join(path)
                    hit = self.set_by[(st, fd)][k]
                    for r in rows:
                        if any(not default(v, d) for v in at_path(r, path)):
                            hit.append(r.get("type", "#%d" % r["_index"]))
            for fd in self.src.structs[info]:
                self.where.setdefault((info, fd), set()).add(table)
            self.unmapped += sorted({table + ":" + k for r in rows for k in r if not k.startswith("_") and k not in known})

    # ---- game state nothing reads ----

    def find_dead_state(self):
        """Fields of the rules' own structs that a rule only adds to (`x.f += ..`) or stores, and that
        no rule reads back: a data field that ends in one does nothing."""
        out = set()
        for n, fs in self.src.structs.items():
            if self.src.struct_crate[n] != "ffh-core":
                continue
            for x in fs:
                rs = self.reads.get((n, x), [])
                if any(r.how in ("write", "accum") for r in rs) and not self.maybe(x) \
                        and not any(r.how not in ("write", "accum") and self.reader(r) == "rule" for r in rs):
                    out.add((n, x))
        return out

    def dead_ends(self):
        """The functions that only add to dead state (`fn team_change_x(..) { self.teams[t].x += n; }`)."""
        out = set()
        for f in self.src.fns:
            if f.crate == "ffh-core" and f.is_mut and id(f) in self.rule and f.body:
                w = self.writes_of.get(id(f), [])
                if w and all(x in self.dead_state for x in w) and len(f.body) < 60 and not any(
                        g.is_mut and g is not f for c in f.calls for g in self.src.by_name.get(c, ()) if g.crate == "ffh-core"):
                    out.add(f.name)
        return {n for n in out if len(self.src.by_name[n]) == 1}

    def feeds_dead_state(self, key):
        """The dead state every rule read of a field ends in, or None."""
        ends = set()
        for r in self.reads.get(key, ()):
            if r.how != "read" or self.reader(r) != "rule":
                continue
            if r.stmt is None:
                return None
            w = self.stmts.get((id(r.fn), r.stmt), [])
            called = {t.t for i, t in enumerate(r.fn.body[r.stmt[0]:r.stmt[1]]) if t.k == "id"} & self.enders
            if w and all(x in self.dead_state for x in w):
                ends |= {".".join(x) for x in w}
            elif called:
                ends |= called
            else:
                return None
        return ends or None

    def maybe(self, field):
        """The untyped reads of a name in the rules."""
        return [r for r in self.untyped.get(field, ()) if r.fn.crate in RULES and r.how not in ("write", "accum")]

    def verdict(self, key):
        """(verdict, {reader: count}) of one info field."""
        rs = [r for r in self.reads.get(key, ()) if r.how != "write"]
        who = collections.Counter(self.reader(r) for r in rs)
        if who["rule"]:
            return "rule", who
        others = self.owners[key[1]] - {key[0]}
        loose = [r for r in self.untyped.get(key[1], ()) if r.how != "write"]
        for r in loose:
            who["?" + self.reader(r)] += 1
        if who["?rule"]:
            return ("ambiguous" if others else "rule"), who
        if who["load"]:
            return "load only", who
        for c in ("core for ai", "ai", "core for play", "play"):
            if who[c]:
                return c.split()[-1] + " only", who
        if who["core, uncalled"]:
            return "uncalled only", who
        if who["cppai"] or who["core for cppai"]:
            return "cppai only", who
        return ("nobody", who)


# ---------------------------------------------------------------------------------------------
# Values that can never matter: a type no game can have
# ---------------------------------------------------------------------------------------------

# Where the data hands a type out (table:key path, `{}` the names of an object). A type of a table in
# CHECKED that none of these reaches from a row that is itself obtainable, that nothing trains, builds,
# places or levels into, and that the rules never name, is unobtainable.
GIVES = """
unit_classes:default_unit(class) buildings:guard_unit buildings:train_units.unit improvements:den_guards
improvements:spawn_unit_type spells:convert_unit_type spells:create_unit_type units:unit_convert_from_combat
units:unit_create_from_combat
buildings:free_unit_classes buildings:great_people_unit_class specialists:great_people_unit_class
civilizations:free_unit_classes{} civilizations:start_squads events:unit_class goodies:barbarian_class
goodies:unit_class religions:free_unit_class techs:first_free_unit_class units:capture
units:unit_class_upgrades{} votes:free_unit_class
units:buildings{} units:force_buildings{} spells:create_building_type buildings:free_building
civilizations:free_building_classes{} events:building_class
units:free_promotions{} units:equipment_promotion units:promotion_from_combat bonuses:free_promotion
buildings:extra_free_promotion buildings:free_promotion buildings:free_promotion_choices
buildings:unlocked_unit_promotion buildings:rebirth_promotion civilizations:default_race
civilizations:unit_promotion events:unit_promotion events:unit_class_promotions events:unit_combat_promotions
promotions:promotion_combat_apply promotions:promotion_next_level promotions:promotion_random_apply
promotions:promotion_summon_perk spells:add_promotion_type1 spells:add_promotion_type2
spells:add_promotion_type3 spells:create_unit_promotion traits:free_promotions{}
buildings:free_bonus buildings:free_bonus2 buildings:free_bonus3 buildings:free_bonus_choices
events:bonus_type events:bonus_gift improvements:bonus_convert
builds:improvement_type events:improvement_type improvements:improvement_pillage
improvements:improvement_upgrade spells:create_improvement_type
features:feature_upgrade improvements:feature_upgrade spells:create_feature_type events:feature_type
civilizations:free_techs{} leader_heads:traits{} leader_heads:permanent_trait civilizations:civ_trait
units:unit_combat units:damage_type_attacks{} units:attack_damage_type promotions:damage_type_attacks{}
promotions:attack_damage_type spells:damage_type bonuses:damage_type buildings:pre_battle_damage.damage_type
promotions:battle_spell promotions:strike_spell units:battle_spell spells:battle_wonder{}
units:builds{}
""".replace("(class)", "").split()
# A row without one of these cannot be had by the ordinary road (trained, built, picked, cast).
NEEDS = {
    "units": "prereq_tech tech_types bonus_type prereq_building prereq_building_class prereq_civ".split(),
    "buildings": "prereq_tech tech_types bonus prereq_trait building_class_neededs".split(),
    "promotions": "tech_prereq promotion_prereq promotion_prereq_and bonus_prereq".split(),
    "spells": "promotion_prereq1 promotion_prereq2 building_prereq unit_prereq unit_class_prereq unit_combat_prereq tech_prereq "
              "improvement_prereq civilization_prereq unit_in_stack_prereq promotion_in_stack_prereq building_class_owned_prereq".split(),
    "builds": ["prereq_tech"], "projects": ["tech_prereq", "prereq_civilization"], "civics": ["tech_prereq", "prereq_civilization"],
    "techs": [],
}
CHECKED = ("units", "unit_classes", "buildings", "building_classes", "promotions", "spells", "bonuses", "improvements", "features",
           "techs", "traits", "unit_combats", "damages", "projects", "civics", "builds")
# Tables whose references are the AI's tastes, the client's or the frozen benchmark's.
NOT_RULES = {"leader_heads", "diplomacies", "keywords", "tech_lanes", "city_roles"}


def refs(row, cls):
    """[(key path, type named)] of a row; an object's member names are under `path{}`, and a member set to
    false, 0 or null names nothing."""
    out = []

    def walk(path, v):
        if isinstance(v, dict):
            for k, x in v.items():
                if k in cls:
                    if not default(x):
                        out.append((path + "{}", k))
                        walk(path + "{}", x)
                else:
                    walk(path + "." + k, x)
        elif isinstance(v, list):
            for x in v:
                walk(path, x)
        elif isinstance(v, str) and v in cls:
            out.append((path, v))
        elif isinstance(v, str) and "(" in v:  # a rules callback: `spellTakeEquipment('EQUIPMENT_X')`
            out.extend((path + "()", x) for x in re.findall(r"[A-Z][A-Z0-9]*_[A-Z0-9_]+", v) if x in cls)
    for k, v in row.items():
        if not k.startswith("_") and k != "type":
            walk(k, v)
    return out


class Values:
    def __init__(self, a):
        T = a.rows
        self.cls = cls = {r["type"]: t for t, rows in T.items() for r in rows if r.get("type")}
        self.row = {r["type"]: r for rows in T.values() for r in rows if r.get("type")}
        # the names in the rules' code, except the list of cards taken out of the game
        self.code, exiled = set(), set()
        for f in a.src.fns:
            if f.crate == "ffh-core":
                names = {t.t.strip('"') for t in f.body if t.k == "str"}
                if f.name == "const EXILED_WONDERS":
                    exiled = names
                else:
                    self.code |= names & set(cls)
        with open(os.path.join(lib.DATA, "json", "global_defines.jsonc"), encoding="utf-8") as f:
            self.code |= set(re.findall(r'"([A-Z0-9_]+)"', f.read())) & set(cls)
        self.exiled = {t["type"] for t in T["techs"] if t.get("card_suit") and (t["type"] in exiled or any(
            s.get("tech_prereq") == t["type"] and (s.get("once") or s.get("global")) for s in T["spells"]))}
        self.refs = {t: refs(r, cls) for t, r in self.row.items()}
        gives = set(GIVES)
        self.given = {t: [x for k, x in rs if cls[t] + ":" + k in gives or k.endswith("()") and "req" not in k and "can" not in k]
                      for t, rs in self.refs.items()}
        # a card taken out of the game takes its whole file with it
        cards = collections.defaultdict(set)
        for t in T["techs"]:
            if t.get("card_suit"):
                cards[t["_file"]].add(t["type"])
        self.gone = {t for t, r in self.row.items() if cards.get(r["_file"]) and cards[r["_file"]] <= self.exiled}
        # the unit an equipment promotion is dropped as
        for t, r in self.row.items():
            if r.get("equipment_promotion") in self.given and cls[t] == "units":
                self.given[r["equipment_promotion"]].append(t)
        # class -> its types over the civilizations
        self.members = collections.defaultdict(set)
        for ct, dflt in (("unit_classes", "default_unit"), ("building_classes", "default_building")):
            over = "units" if ct == "unit_classes" else "buildings"
            for c in T[ct]:
                for civ in T["civilizations"]:
                    if civ["type"] in self.gone:
                        continue
                    o = dict(civ.get(over) or [])  # [[class, the civilization's own type or NONE]]
                    x = o[c["type"]] if c["type"] in o else c.get(dflt)
                    if isinstance(x, str) and x in cls:
                        self.members[c["type"]].add(x)
        self.live = set()
        self.grow()
        self.dead = {t for t in self.row if cls[t] in CHECKED and t not in self.live}

    def needs_met(self, t):
        for k, x in self.refs[t]:
            if k.replace("{}", "") in NEEDS.get(self.cls[t], ()) and self.cls[x] in CHECKED and x not in self.live:
                return False
        return True

    def by_itself(self, t, r):
        """Can a player or the map have it without another row handing it out?"""
        c = self.cls[t]
        if r.get("animal") or c == "promotions" and r.get("mutation"):  # spawned in the wild; rolled by Mutation
            return True
        if c in ("units", "buildings"):
            own = r.get("class") if c == "units" else r.get("building_class")
            return r.get("cost", 0) != -1 and t in self.members.get(own, ()) and self.needs_met(t)
        if c == "promotions" and r.get("training"):  # a career choice (docs/PROMOTIONS.md)
            return True
        if c == "promotions":
            taken = [k for k, v in (r.get("unit_combats") or {}).items() if v and k in self.live]
            return bool(taken) and r.get("min_level", 0) != -1 and self.needs_met(t)
        if c == "techs":
            return t not in self.exiled and (not r.get("disable") or bool(r.get("card_suit")))
        if c == "bonuses":
            return bool(r.get("const_appearance"))
        if c == "improvements":
            return bool(r.get("appearance_probability") or r.get("unique"))
        if c in ("spells", "projects", "civics", "builds"):
            return self.needs_met(t)
        return c not in CHECKED

    def grow(self):
        todo = True
        while todo:
            todo = False
            for t, r in self.row.items():
                if t in self.live:
                    continue
                ok = self.by_itself(t, r) or t in self.code and t not in self.gone and not (self.cls[t] == "spells" and not self.needs_met(t))
                if not ok and self.cls[t] in ("unit_classes", "building_classes"):
                    ok = any(u in self.live for u in self.members[t])
                if ok:
                    self.live.add(t)
                    todo = True
            for t in list(self.live):
                for x in self.given[t]:
                    more = [x] + ([m for m in self.members[x]] if x in self.members else [])
                    if self.cls[t] == "unit_classes" or self.cls[t] == "building_classes":
                        continue
                    for m in more:
                        if m not in self.live:
                            self.live.add(m)
                            todo = True

    def useless(self):
        """{(table:key path, dead type): [live rows naming it]}: what the reference says never applies."""
        out = collections.defaultdict(list)
        for t in sorted(self.row):
            tb = self.cls[t]
            if t in self.dead or t in self.gone or tb in NOT_RULES:
                continue
            for k, x in self.refs[t]:
                if x in self.dead and x != "TECH_NEVER" and tb + ":" + k not in ("unit_classes:default_unit", "building_classes:default_building"):
                    out[(tb + ":" + k, x)].append(t)
        return out


# ---------------------------------------------------------------------------------------------
# The report
# ---------------------------------------------------------------------------------------------

ALLOW = os.path.join(REPO, "crates", "ffh-core", "tests", "audit_fields_allow.txt")
MEANS = {
    "nobody": "read by nobody",
    "cppai only": "read only for the frozen benchmark",
    "uncalled only": "read only in functions of the rules that nothing calls",
    "load only": "read only while loading",
    "play only": "read only for the client",
    "ai only": "read only for the AI",
    "adds to dead state": "a rule reads it, but only to add it to game state that no rule reads back",
    "ambiguous": "a read that may be another struct's (check by hand)",
}


def reasons():
    """[(pattern for Struct.field, reason)] of the allow file."""
    out, why = [], None
    with open(ALLOW, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if line.startswith("because:"):
                why = line[len("because:"):].strip()
            elif line and not line.startswith("#"):
                out.append((re.compile(re.escape(line).replace(r"\*", ".*")), why))
    out.sort(key=lambda x: ".*" in x[0].pattern)  # an entry in full before the class rules
    return out


class Report:
    def __init__(self, a):
        self.a = a
        self.allow = reasons()
        self.rows = []
        for key in sorted(a.where):
            v, who = a.verdict(key)
            if v == "rule":
                ends = a.feeds_dead_state(key)
                if ends:
                    v = "adds to dead state"
                    who = collections.Counter({"-> " + e: 1 for e in sorted(ends)})
            sets = {k: rows for k, rows in a.set_by.get(key, {}).items()}
            n = len({(k.split(":")[0], e) for k, rows in sets.items() for e in rows})
            self.rows.append((key, v, who, sets, n))

    def presentation(self, key):
        return key[0] == "InfoBase" or key[1] == "base"

    def reason(self, key):
        """The reason a field is listed with; one about the test's scan (`read:`) is no reason here."""
        for pat, why in self.allow:
            if pat.fullmatch(".".join(key)) and not why.startswith("read:"):
                return why.replace("script: ", "", 1)
        return None

    def examples(self, sets, most=4):
        cards = {r["type"] for rows in self.a.rows.values() for r in rows if r.get("type") and r["_file"].startswith("cards/")}
        rows = [e for r in sets.values() for e in r]
        rows = list(dict.fromkeys(rows))
        some = rows[:most] + [e for e in rows[most:] if e in cards][:1]
        return ", ".join(e + (" (card)" if e in cards else "") for e in some) + (", .." if len(rows) > len(some) else "")

    def line(self, key, v, who, sets, n):
        keys = " ".join(sorted(sets)) or "no key of its own"
        by = ", ".join("%s %d" % x if not x[0].startswith("->") else x[0] for x in sorted(who.items())) or "nobody"
        return "%-52s set by %-4d [%s] read by: %s%s" % (".".join(key), n, keys, by, "\n%56s%s" % ("", self.examples(sets)) if n else "")

    def print(self):
        """The findings; returns how many have no reason, or a reason that no longer applies."""
        open_, new, known, unset = [], [], collections.defaultdict(list), []
        for row in self.rows:
            key, v, who, sets, n = row
            if v == "rule" or self.presentation(key):
                continue
            why = self.reason(key)
            if why is None:
                new.append(row)
            elif not n and not why.startswith("UNTRIAGED"):
                unset.append(row)
            elif why.startswith("UNTRIAGED"):
                open_.append(row)
            else:
                known[why].append(row)
            if n and why and why.startswith("no entity sets it"):
                new.append(row)
        if new:
            print("== NEW: no reason in %s" % os.path.relpath(ALLOW, REPO))
            for row in new:
                print("  %s\n%56s(%s)" % (self.line(row[0], *row[1:]), "", MEANS[row[1]]))
            print()
        print("== Open (UNTRIAGED): set by the data, ignored by the rules")
        last = None
        for row in sorted(open_, key=lambda r: (self.reason(r[0]), r[0])):
            if self.reason(row[0]) != last:
                last = self.reason(row[0])
                print("  " + last.replace("UNTRIAGED: ", ""))
            print("    " + self.line(row[0], *row[1:]))
        print("\n== Explained: set by the data, ignored by the rules for a reason (how many entities set it, who reads it)")
        for why, rows in known.items():
            print("  %s\n    %s" % (why, " ".join("%s(%d, %s)" % (".".join(r[0]), r[4], r[1].replace(" only", "")) for r in rows)))
        print("\n== Neither set by any entity nor read by a rule (%d): %s" % (
            len(unset), " ".join(".".join(r[0]) for r in unset)))
        stale = self.stale()
        if stale:
            print("\n== Out of date in the allow file: a rule reads every field the entry stands for; remove it")
            for x in stale:
                print("  " + x)
        return len(new) + len(stale)

    def stale(self):
        """The entries whose fields the rules all read now. (The test sees the entries that name no field.)"""
        verdicts = {".".join(r[0]): r[1] for r in self.rows}
        out = []
        for pat, why in self.allow:
            hits = [v for f, v in verdicts.items() if pat.fullmatch(f)]
            if hits and not why.startswith("read:") and all(v == "rule" for v in hits):
                out.append("%s (%s)" % (pat.pattern.replace("\\", ""), why))
        return out

    def coverage(self):
        a = self.a
        checked = [r for r in self.rows if not self.presentation(r[0])]
        typed = sum(1 for rs in a.reads.values() for r in rs if r.fn.crate in RULES)
        loose = sum(1 for rs in a.untyped.values() for r in rs if r.fn.crate in RULES)
        count = collections.Counter(r[1] for r in checked)
        print("\n== Coverage")
        print("  %d tables, %d entities, %d fields of %d info structs; %d fields set by some entity." % (
            len(a.keys.of), sum(len(a.rows.get(t, ())) for t in a.keys.of), len(checked), len({r[0][0] for r in checked}),
            sum(1 for r in checked if r[4])))
        print("  Verdicts: " + ", ".join("%s %d" % x for x in count.most_common()))
        print("  Field accesses in ffh-core and ffh-battle: %d with a known struct, %d without." % (typed, loose))
        print("  Data keys no field was found for: %s" % (" ".join(a.unmapped) or "none"))
        print("  Skipped: InfoBase (names, icons, texts), global_defines.jsonc, tests, telemetry (it writes down, it decides nothing).")
        print("  Not judged: whether a rule that reads a field does the right thing with it (the other checks).")


def print_values(a):
    v = Values(a)
    card = {t for t, r in v.row.items() if r["_file"].startswith("cards/")}
    print("\n== Values that can never matter: they name a type no game can have")
    found = v.useless()
    for (k, x), rows in sorted(found.items()):
        print("  %s names %s: %s" % (k, x, ", ".join(rows[:12]) + (", .. (%d)" % len(rows) if len(rows) > 12 else "")))
    if not found:
        print("  none")
    print("\n== Entries nobody can have (nothing trains, builds, places, casts or hands them out)")
    by = collections.defaultdict(list)
    for t in sorted(v.dead - v.gone):
        by[v.cls[t]].append(t)
    for c in CHECKED:
        if by.get(c):
            print("  %-16s %3d  %s" % (c, len(by[c]), " ".join(by[c])))
    print("  Left out: %d entries of the %d cards taken out of the game (docs/EXILED_CARDS.md)." % (len(v.gone), len(v.exiled)))
    refs_n = sum(len(v.refs[t]) for t in v.row if v.cls[t] not in NOT_RULES and t not in v.dead and t not in v.gone)
    print("  Checked: %d references of obtainable entries to %s." % (refs_n, ", ".join(CHECKED)))
    print("  Counted as obtainable without proof: whatever ffh-core's code or global_defines.jsonc names.")
    print("  Not known here: a rule that hands out whatever has some flag (animals and mutations are).")
    print("  Not followed: Python-style requirements, and whether two requirements can be met together. Skipped tables: %s." % ", ".join(sorted(NOT_RULES)))


def main(argv):
    if any(x not in ("--all", "--field", "--values") for x in argv if x.startswith("-")) or "--field" in argv and len(argv) != 2:
        print(__doc__)
        return 2
    a = Audit()
    if "--values" in argv:
        print_values(a)
        return 0
    r = Report(a)
    if "--field" in argv:
        name = argv[1]
        rows = [x for x in r.rows if ".".join(x[0]) == name or x[0][1] == name]
        for row in rows:
            key = row[0]
            print(r.line(key, *row[1:]))
            print("    %s; listed: %s" % (MEANS.get(row[1], "read by a rule"), r.reason(key) or "no"))
            for k, es in sorted(row[3].items()):
                print("    set as %s by: %s" % (k, " ".join(es) or "nothing"))
            for x in a.reads.get(key, ()):
                print("    %-14s %-6s %s:%d %s" % (a.reader(x), x.how, os.path.relpath(os.path.join(REPO, x.fn.file), REPO), x.line, x.fn.name))
            for x in a.untyped.get(key[1], ()):
                print("    %-14s %-6s %s:%d %s (whose field is unknown)" % (
                    a.reader(x), x.how, os.path.relpath(os.path.join(REPO, x.fn.file), REPO), x.line, x.fn.name))
        if not rows:
            print("no info field " + name)
        return 0 if rows else 2
    if "--all" in argv:
        print("field\tverdict\tset by\tkeys\treaders\texamples\treason")
        for key, v, who, sets, n in r.rows:
            print("\t".join([".".join(key), v, str(n), " ".join(sorted(sets)), " ".join("%s:%d" % x for x in sorted(who.items())),
                             r.examples(sets), r.reason(key) or ""]))
        return 0
    bad = r.print()
    print_values(a)
    r.coverage()
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
