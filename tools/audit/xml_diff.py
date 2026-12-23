#!/usr/bin/env python3
"""Check 4 of the audit (docs/AUDIT.md): the data and its texts against FFH2 0.41's.

    python3 tools/audit/xml_diff.py [--ref DIR]... [--out FILE] [--all]
    python3 tools/audit/xml_diff.py --entity UNIT_CHAMPION      # one entity: rows, texts, docs
    python3 tools/audit/xml_diff.py --probe                     # how many invented changes it would miss

Every row of data/json (cards included) is compared, key by key, with the row of the same type in
the original XML, and data/text/en.tsv with the original texts. A difference is then explained:
  1. by a rule of xml_diff_explained.json: a change of a whole system (pattern, reason, doc);
  2. by a paragraph of docs/PORTING.md, an area doc or a commit message that names the entity and
     the change (its new value, with the key or the old value).
What is left is UNEXPLAINED: a change nobody wrote down, so perhaps one nobody meant. Lists of text
leads follow: rows that changed while their hand-written text did not (and the reverse), and shown
rules texts that still name something, or describe a mechanic, this game removed.

DIR is a tree of the original XML: what tools/fetch-reference.sh fetched (its directory, or FFH2's
Assets/XML in it) or the vendored copy (xml/ and text/). Several may be given:
a table is read from the first that has it (the checkout first, as FFH2 left it; the vendored copy
second, for the files FFH2 inherits from Civ4). Default: $FFH2_REF (separated by ':'), else
/home/user/ref. Exit status 0 with differences; 1 without an original to compare with.
"""
import argparse
import bisect
import collections
import glob
import json
import os
import random
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = lib.REPO
Counter, defaultdict = collections.Counter, collections.defaultdict

# Docs that say what changed and why. Left out: inventories of today's state (ENTITIES, the stat tables of
# STATS_CONTENT), the AI's and the client's, art, and the check's own: naming an entity there explains nothing.
DOC_SKIP = {"AUDIT.md", "COMBAT_INVENTORY.md", "ENTITIES.md", "AI.md", "AI_LOG.md", "AI_ARCHITECTURE.md", "AGENTS.md", "HUMAN.md",
            "HD2D.md", "R3D.md", "ISO.md", "ART.md", "MUSIC.md", "PERF.md", "PROBES.md", "WEB.md", "AUTOPSY.md",
            "CALIBRATION.md", "TELEMETRY.md", "CPPAI.md", "PLAY_DESIGN.md", "STATS_CONTENT.md"}
# Keys whose value is a text or a picture: compared by the text part, or not a rule.
TEXT_KEYS = {"description", "help", "strategy", "civilopedia", "quote", "button", "adjective", "short_description"}


# ---- the original XML ------------------------------------------------------------------------

def tag(e):
    return e.tag.split("}")[-1]


def snake(t):
    """An XML tag as its key (docs/DATA.md, "Keys from the old XML")."""
    t = re.sub(r"^[ibf](?=[A-Z])", "", t).replace("AIs", "Ais").replace("AIblock", "AiBlock")
    t = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", t)
    return re.sub(r"(?<=[A-Z])(?=[A-Z][a-z])", "_", t).lower()


def scalar(e):
    s = (e.text or "").strip()
    if re.fullmatch(r"-?\d+", s):
        return int(s)
    if re.fullmatch(r"-?\d*\.\d+", s):
        return num(float(s))
    return s


def num(v):
    if isinstance(v, bool):
        return int(v)
    if isinstance(v, float) and v == int(v):
        return int(v)
    return v


def none(v):
    return v is None or v == "" or v == "NONE"


def put(out, path, v):
    v = num(v)
    if not none(v):
        out[path] = v


def nth(seen, path):
    seen[path] += 1
    return path if seen[path] == 1 else f"{path}#{seen[path]}"


def flat_xml_value(e, path, out):
    """One XML value as {path: scalar}, in the shape `flat_json_value` gives the same data."""
    ch = [c for c in e if isinstance(c.tag, str)]
    if not ch:
        put(out, path, scalar(e))
        return
    tags = {tag(c) for c in ch}
    if all(len(c) == 0 for c in ch):
        if len(tags) > 1:  # a record
            for c in ch:
                put(out, f"{path}.{snake(tag(c))}", scalar(c))
        else:  # a list: numbers by position, names as a set
            for i, c in enumerate(ch):
                v = scalar(c)
                if isinstance(v, str):
                    if not none(v):
                        out[f"{path}.{v}"] = 1
                else:
                    out[f"{path}.{i}"] = v
        return
    seen = Counter()
    for c in ch:
        g = [x for x in c if isinstance(x.tag, str)]
        if not g:
            if len(tags) > 1:
                put(out, f"{path}.{snake(tag(c))}", scalar(c))
            continue
        if len(tags) > 1:
            flat_xml_value(c, f"{path}.{snake(tag(c))}", out)
            continue
        head = scalar(g[0]) if len(g[0]) == 0 else ""
        leaf = all(len(x) == 0 for x in g)
        if isinstance(head, str) and leaf and len(g) == 2:  # (type, value)
            v = scalar(g[1])
            if path == "trigger_texts":  # (text, era): a list of texts here
                out[f"{path}.{head}"] = 1 if none(v) else v
            elif isinstance(v, str) and path in ("units", "buildings"):
                out[f"{path}.{head}"] = v or "NONE"  # a civilization's NONE forbids the class
            else:
                put(out, nth(seen, f"{path}.{head or '-'}"), v)
        elif path.startswith("building_extra_"):  # (building class, yield or commerce, value)
            put(out, path + "." + ".".join(str(scalar(x)) for x in g[:-1]), scalar(g[-1]))
        else:  # a record, by its first name
            named = isinstance(head, str) and not none(head)
            k = nth(seen, f"{path}.{head if named else '-'}")
            for x in g[1 if named else 0:]:
                flat_xml_value(x, f"{k}.{snake(tag(x))}", out)


def flat_xml(ent, table):
    out = {}
    names = Counter(snake(tag(c)) for c in ent if isinstance(c.tag, str))
    for c in ent:
        if not isinstance(c.tag, str):
            continue
        k = XML_KEYS.get((table, tag(c)), snake(tag(c)))
        # A tag given twice (a mod editor's leftovers): the last one with a value counts.
        if names[snake(tag(c))] > 1 and len(c) == 0 and none(scalar(c)):
            continue
        flat_xml_value(c, k, out)
    return out


# Where the key is not the tag in snake_case (docs/DATA.md, "Keys from the old XML"; the last two
# were renamed when land units got stat sheets).
XML_KEYS = {
    ("units", "Combat"): "unit_combat", ("units", "Invisible"): "invisible_type",
    ("units", "PrereqBonuses"): "prereq_or_bonuses",
    ("buildings", "bStateReligion"): "is_state_religion", ("buildings", "bPrereqReligion"): "is_prereq_religion",
    ("buildings", "iPower"): "power_value",
    ("units", "bPrereqReligion"): "is_prereq_religion",
    ("units", "iCombat"): "strength", ("units", "iCombatDefense"): "strength_defense",
}


def flat_json_value(v, path, out):
    if isinstance(v, dict):
        for k, x in v.items():
            flat_json_value(x, f"{path}.{k}", out)
    elif isinstance(v, list):
        seen = Counter()
        for i, x in enumerate(v):
            if isinstance(x, str):
                if not none(x):
                    out[f"{path}.{x}"] = 1
            elif isinstance(x, list):
                if path in ("units", "buildings", "trigger_texts") or path.startswith("building_extra_"):
                    out[path + "." + ".".join(str(y) for y in x[:-1])] = num(x[-1])
                else:
                    flat_json_value(x, f"{path}.{i}", out)
            elif isinstance(x, dict):
                items = list(x.items())
                named = bool(items) and isinstance(items[0][1], str)
                k = nth(seen, f"{path}.{items[0][1] if named else '-'}")
                for a, b in items[1 if named else 0:]:
                    flat_json_value(b, f"{k}.{a}", out)
            elif x is not None:
                out[f"{path}.{i}"] = num(x)
    else:
        put(out, path, v)


def flat_json(row):
    out = {}
    for k, v in row.items():
        if not k.startswith("_"):
            flat_json_value(v, k, out)
    return out


class Ref:
    """The original data: {table: {type: element}}, defines and texts, and where each came from."""

    def __init__(self, dirs):
        self.tables, self.source, self.defines, self.texts = {}, {}, {}, {}
        self.others = {}  # XML classes with no table here
        files = {}
        self.broken = []
        self.cpp = None
        for d in dirs:
            for base, sub, names in os.walk(d):
                sub.sort()
                for f in sorted(names):
                    p = os.path.join(base, f)
                    if f.lower().endswith(".xml") and "schema" not in f.lower():
                        files.setdefault(f.lower(), (p, d))
                    elif f == "en.tsv" and not self.texts:
                        self.texts = read_tsv(p)
                        self.text_source = p
                    elif f == "CvInfos.cpp" and self.cpp is None:
                        self.cpp = p
        # The first tree's texts win: they are read last (a stock Civ4 file may hold a key of FFH2's).
        text_files = [p for d in reversed(dirs) for f, (p, at) in files.items() if at == d and "gametext" in f]
        self.dirs = dirs
        self.files = files
        rank_of = {}  # class -> the tree it was read from: the first tree wins
        for f, (p, d) in sorted(files.items()):
            if "gametext" in f or "/python/" in p:
                continue
            try:
                root = ET.parse(p).getroot()
            except ET.ParseError as e:
                self.broken.append(f"{p}: {e}")
                continue
            if tag(root) == "Civ4Defines":
                self.read_defines(f, p, root)
                continue
            for lst in root:
                if not len(lst) or not any(tag(c) == "Type" for c in lst[0]):
                    continue
                cls = snake(tag(lst[0]))
                rows = {x.text.strip(): e for e in lst for x in e if tag(x) == "Type" and x.text}
                cls = cls[:-5] if cls.endswith("_info") else cls
                if cls not in self.others or dirs.index(d) <= dirs.index(rank_of[cls]):
                    self.others[cls], rank_of[cls] = (p, rows), d
        for p in text_files:
            self.texts.update(read_gametext(p))
        self.text_files = text_files

    def read_defines(self, f, p, root):
        for d in root:
            v = {tag(c): c for c in d}
            if "DefineName" not in v or len(v) < 2:
                continue
            val = [c for k, c in v.items() if k != "DefineName"][0]
            self.defines.setdefault(f, {})[v["DefineName"].text.strip()] = scalar(val)

    def bind(self, tables):
        """Finds each table's class; returns the classes with no table."""
        for t in tables:
            for cls in list(self.others):
                if t in (cls + "s", cls + "es", cls[:-1] + "ies"):
                    self.source[t], self.tables[t] = self.others.pop(cls)
        return self.others

    def cpp_tags(self):
        """The XML tags the original's C++ reads (CvInfos.cpp), as keys; None without the source."""
        if self.cpp is None:
            return None
        with open(self.cpp, encoding="latin-1") as f:
            return {snake(x) for x in re.findall(r'"([A-Za-z0-9_]+)"', f.read())}


def read_tsv(p):
    with open(p, encoding="utf-8") as f:
        return dict(line.rstrip("\n").split("\t", 1) for line in f if "\t" in line)


def read_gametext(p):
    with open(p, "rb") as f:
        raw = f.read().decode("latin-1")
    root = ET.fromstring(re.sub(r"<\?xml.*?\?>", "", raw, count=1).strip())
    out = {}
    for t in root:
        d = {tag(c): c for c in t}
        if "Tag" not in d:
            continue
        e = d.get("English")
        s = ""
        if e is not None:
            inner = [c for c in e if tag(c) == "Text"]
            s = (inner[0].text if inner else e.text) or ""
        out[d["Tag"].text.strip()] = re.sub(r"\s+", " ", s).strip()
    return out


# ---- the readers -------------------------------------------------------------------------------

def readers():
    """{table: ({key: default}, {keys read})} from crates/ffh-data/src/infos."""
    fns = {}
    base = {}
    for p in sorted(glob.glob(os.path.join(REPO, "crates", "ffh-data", "src", "infos", "*.rs"))):
        with open(p, encoding="utf-8") as f:
            src = f.read()
        for m in re.finditer(r"^(    |)pub fn read(?:_(\w+))?\(rd: &Rd.*?^\1\}", src, re.M | re.S):
            body = m.group(0)
            keys = set(re.findall(r'"([a-z0-9_]+)"', body))
            defs = {k: scalar_of(v) for k, v in
                    re.findall(r'_or(?:::<\w+>)?\((?:rd, )?"([a-z0-9_]+)", ("?[\w-]+"?)\)', body)}
            if m.group(2):
                fns[m.group(2)] = (defs, keys)
            elif "graphical_only" in keys:
                base = keys
    out = {}
    for name, (defs, keys) in fns.items():
        for t in (name + "s", name + "es", name[:-1] + "ies"):
            out[t] = (defs, keys | base)
    return out


def scalar_of(s):
    s = s.strip('"')
    return {"true": 1, "false": 0}.get(s, int(s) if re.fullmatch(r"-?\d+", s) else s)


# ---- what explains a difference ------------------------------------------------------------------

class Rules:
    def __init__(self, path):
        with open(path, encoding="utf-8") as f:
            doc = json.load(f)
        self.scales = doc["scales"]
        self.not_compared = doc["not_compared"]
        self.words = doc["key_words"]
        self.doc_words = {**self.words, **doc["doc_words"]}
        self.read = [dict(r, n=0) for r in doc["read"]]
        self.gone_words = [dict(g, met=set()) for g in doc["gone_words"]]
        self.names = doc["names"]
        self.common = set(doc["common_words"])
        self.rules = doc["rules"]
        for r in self.rules:
            r["n"] = 0
            r["ents"] = set()
            for k in ("table", "type", "key", "kind", "old", "new"):
                if k in r:
                    r["_" + k] = re.compile(r[k])

    def match(self, d):
        for r in self.rules:
            if all(k not in r or r["_" + k].fullmatch(str(getattr(d, k))) for k in ("table", "type", "key", "kind", "old", "new")):
                r["n"] += 1
                r["ents"].add(d.type)
                return r
        return None

    def stale(self):
        """Rules, read leads and exceptions that match nothing, and rules whose doc no longer has the
        words they point at."""
        out = [f"read {r['text']} {r['key']}: no such lead" for r in self.read if not r["n"]]
        for g in self.gone_words:
            out += [f"{g['id']}: the exception {k} is not needed" for k in g.get("except", []) if k not in g["met"]]
        for r in self.rules + self.gone_words:
            if r.get("n") == 0:
                out.append(f"{r['id']}: matches no difference")
            for ref in r["doc"].split("; "):
                name, _, words = ref.partition(": ")
                p = os.path.join(REPO, name)
                if not os.path.exists(p):
                    out.append(f"{r['id']}: no file {name}")
                elif words:
                    with open(p, encoding="utf-8") as f:
                        if squash(words) not in squash(f.read()):
                            out.append(f"{r['id']}: {name} no longer says \"{words}\"")
        return out


def squash(s):
    return re.sub(r"[\s*`]+", " ", s)


class Docs:
    """The docs' paragraphs (each list item one, with the items it is under as context) and the
    commit messages, searchable by a name."""

    def __init__(self):
        self.chunks = []  # (where, own text, own text + context)
        files = ["docs/PORTING.md"] + sorted(
            os.path.relpath(p, REPO) for p in glob.glob(os.path.join(REPO, "docs", "*.md"))
            if os.path.basename(p) not in DOC_SKIP and not p.endswith("PORTING.md"))
        for f in files:
            with open(os.path.join(REPO, f), encoding="utf-8") as h:
                self.read(f, h.read().split("\n"))
        self.nfiles = len(files)
        self.commits = self.read_commits()
        self.text = []
        self.starts = []
        pos = 0
        for _, own, _ in self.chunks:
            self.starts.append(pos)
            self.text.append(own)
            pos += len(own) + 1
        self.text = "\n".join(self.text)
        self.cache = {}

    def read(self, f, lines):
        stack, own, at = [], [], 0  # stack: (indent, first line)
        head = ""

        def flush():
            if own:
                t = squash(" ".join(own)).strip()
                ctx = " ".join(x for _, x in stack[:-1] if x != own[0])
                self.chunks.append((f"{f}:{at}", t, squash(f"{head} {ctx} {t}")))
            own.clear()

        for i, line in enumerate(lines, 1):
            m = re.match(r"(\s*)(?:[-*]|\d+\.)\s+(.*)", line)
            s = line.strip()
            if not s or line.startswith("#") or s.startswith("|") or m:
                flush()
                at = i
            if line.startswith("#"):
                head, stack = s.lstrip("# "), []
            elif m:
                ind = len(m.group(1))
                stack = [x for x in stack if x[0] < ind]
                stack.append((ind, m.group(2)))
                own.append(m.group(2))
            elif s:
                own.append(s)
        flush()

    def read_commits(self):
        try:
            log = subprocess.run(["git", "-C", REPO, "log", "--format=%x1e%h%x1f%B"], capture_output=True, text=True, timeout=30).stdout
        except (OSError, subprocess.SubprocessError):
            return 0
        n = 0
        for c in log.split("\x1e"):
            h, _, body = c.partition("\x1f")
            for para in re.split(r"\n\s*\n|\n(?=\s*[-*] )", body):
                t = squash(para).strip()
                if t and not re.match(r"[A-Z][A-Za-z]*-[A-Za-z-]+: ", t):  # a trailer
                    self.chunks.append((f"commit {h.strip()}", t, squash(body[:300]) + " " + t))
            n += bool(h)
        return n

    def naming(self, name):
        """The chunks that name `name` (as a word; a plural counts)."""
        if name in self.cache:
            return self.cache[name]
        out, at = [], self.text.find(name)
        while at >= 0:
            if WORD_AT.match(self.text, at + len(name)) and (at == 0 or not (self.text[at - 1].isalpha() or self.text[at - 1] == "_")):
                i = bisect.bisect_right(self.starts, at) - 1
                if not out or out[-1] != i:
                    out.append(i)
            at = self.text.find(name, at + 1)
        self.cache[name] = out
        return out


# What may follow a name: a plural, then no letter.
WORD_AT = re.compile(r"(?:s|es)?(?![A-Za-z_])")


def word(name, flags=0):
    return re.compile(r"(?<![A-Za-z_])" + re.escape(name) + r"(?:s|es)?(?![A-Za-z_])", flags)


def number(v):
    """A number as docs write it: 1200, 1,200."""
    s = str(abs(v))
    alt = [re.escape(s)] + ([re.escape(f"{abs(v):,}")] if isinstance(v, int) and abs(v) >= 1000 else [])
    return re.compile(r"(?<![\d.,])(?:" + "|".join(alt) + r")(?![\d]|[.,]\d)")


class Diff:
    __slots__ = ("table", "type", "key", "kind", "old", "new", "how", "why")

    def __init__(self, table, type_, key, kind, old, new):
        self.table, self.type, self.key, self.kind, self.old, self.new = table, type_, key, kind, old, new
        self.how, self.why = None, None

    @property
    def root(self):
        return self.key.split(".")[0]


# ---- the comparison --------------------------------------------------------------------------------

class Audit:
    def __init__(self, dirs):
        self.ref = Ref(dirs)
        self.now = {t: rows for t, rows in lib.tables().items()}
        self.text = lib.texts()
        self.unported = self.ref.bind(self.now)
        self.rules = Rules(os.path.join(HERE, "xml_diff_explained.json"))
        self.readers = readers()
        self.rows = {}   # (table, type) -> (old flat, new flat)
        self.diffs, self.added, self.removed = [], [], []
        self.same = Counter()
        self.unread = defaultdict(Counter)  # table -> key -> rows with a value nothing here reads
        self.flags = {(t, k) for t, rows in self.now.items() for r in rows for k, v in r.items() if isinstance(v, bool)}
        self.names = {}  # type -> [names, today's first]
        for t, rows in self.now.items():
            for r in rows:
                if "type" in r:
                    self.name(r["type"], self.text.get(r.get("description", ""), ""))
        for t, rows in self.ref.tables.items():
            for k, e in rows.items():
                d = [x for x in e if tag(x) == "Description"]
                self.name(k, self.ref.texts.get((d[0].text or "").strip(), "") if d else "")
        for k, extra in self.rules.names.items():
            self.names.setdefault(k, []).extend(extra)
        self.docs = Docs()

    def name(self, type_, text):
        """A type's names: its text's first form (Civ4 writes `Warrior:Warriors`)."""
        n = self.names.setdefault(type_, [])
        first = lib.plain(text).split(":")[0].strip()
        if first and first not in n:
            n.append(first)

    def compare(self):
        for t, old in self.ref.tables.items():
            new = {r["type"]: r for r in self.now[t] if "type" in r}
            defs, read = self.readers.get(t, ({}, set()))
            used = {k for r in new.values() for k in r}
            for k in old:
                if k not in new:
                    self.removed.append(Diff(t, k, "", "removed", "", ""))
            for k, r in new.items():
                if k not in old:
                    d = Diff(t, k, "", "added", "", r["_file"])
                    d.why = r["_file"]
                    self.added.append(d)
                    continue
                a, b = flat_xml(old[k], t), flat_json(r)
                a = self.rescale(t, a, b)
                for p in list(a):
                    q = p.split(".")[0]
                    if q not in read and q not in used:
                        if a[p] != 0:
                            self.unread[t][q] += 1
                        del a[p]
                self.rows[(t, k)] = (a, b)
                n = 0
                for p in sorted(set(a) | set(b)):
                    df = defs.get(p, 0)
                    u, v = a.get(p, df), b.get(p, df)
                    if u == v:
                        continue
                    # A name that is not there is no name, not 0.
                    u, v = (("" if x == 0 and isinstance(y, str) else x) for x, y in ((u, v), (v, u)))
                    kind = "change" if p in a and p in b else "set" if p in b else "unset"
                    self.diffs.append(Diff(t, k, p, kind, u, v))
                    n += 1
                self.same[t] += n == 0
        self.compare_defines()

    def rescale(self, t, a, b):
        """Applies the conversions of the rules file (a key renamed, a scale changed), so that only
        a value that did not follow its conversion is a difference."""
        out = {}
        for p, v in a.items():
            root, _, rest = p.partition(".")
            s = self.rules.scales.get(f"{t}.{root}")
            if s and isinstance(v, (int, float)):
                p, v = s.get("to", root) + ("." + rest if rest else ""), v * s["times"]
            out[p] = v
        # A comma-separated tag (<SeeInvisible>A,B</SeeInvisible>) is a list here.
        for p, v in list(out.items()):
            if isinstance(v, str) and any(q.startswith(p + ".") for q in b) and p not in b:
                del out[p]
                for x in v.split(","):
                    out[f"{p}.{x.strip()}"] = 1
        return out

    def compare_defines(self):
        old = {}
        for f in ("globaldefines.xml", "globaldefinesalt.xml", "pythoncallbackdefines.xml"):
            old.update(self.ref.defines.get(f, {}))
        new = {}
        import jsonc
        for f in ("global_defines", "global_defines_alt", "python_callback_defines", "rules_defines"):
            for k, v in jsonc.load(os.path.join(lib.DATA, "json", f + ".jsonc")).items():
                new[k] = (num(v), f)
        self.ndefines = len(new)
        if not old:
            return
        for k in sorted(set(old) | set(new)):
            u, (v, f) = old.get(k), new.get(k, (None, ""))
            if none(u) and none(v):
                continue
            if k not in old:
                d = Diff("defines", k, "", "added", "", v)
                d.why = f
                self.added.append(d)
            elif k not in new:
                self.removed.append(Diff("defines", k, "", "removed", u, ""))
            elif u != v:
                self.diffs.append(Diff("defines", k, "value", "change", u, v))

    # ---- explaining ----

    def explain(self):
        for d in self.diffs + self.removed + self.added:
            r = self.rules.match(d)
            if r:
                d.how, d.why = "rule", r
                continue
            if d.kind in ("added", "removed"):
                file = d.why
                at = self.find_named(d)
                # A card's units, spells and buildings are described under the card.
                card = re.fullmatch(r"cards/(\w+)\.jsonc", file or "")
                if not at and card:
                    at = min((self.docs.chunks[i][0] for i in self.docs.naming(card[1])), key=rank, default=None)
                d.how, d.why = ("doc", at) if at else (None, file)
            else:
                d.how, d.why = self.find_change(d)

    def names_of(self, d):
        """What a paragraph can call the entity: its names, its type; a class or a define only its
        type and what it stands for."""
        out = list(self.names.get(d.type, []))
        # "The Standing Stones" are "the Standing Stones" in a sentence, "Abashi the Black Dragon"
        # is often Abashi.
        out += [n[4:] for n in out if n.startswith("The ")]
        if d.table in ("units", "leader_heads"):
            out += [n.split(" the ")[0] for n in out if " the " in n]
        out = [n for n in dict.fromkeys(out) if len(n) > 2]
        return out + [d.type]

    def find_named(self, d):
        best = None
        for n in self.names_of(d):
            for i in self.docs.naming(n):
                w = self.docs.chunks[i][0]
                if best is None or rank(w) < rank(best):
                    best = w
        return best

    def find_change(self, d):
        """("doc", where) when a paragraph names the entity and states the change; ("key", where)
        when it names the entity and the key but not the change; ("named", where) when only the entity.

        To state a change is to give its new value and either the key (in one of its key_words) or
        the old value too. One number beside a name is not enough: a stat table's row would then
        explain any change of any key that lands on one of its numbers."""
        def says(v):
            """A test (paragraph, paragraph with its context) for a value; None for none or 0."""
            if isinstance(v, str) and not none(v):
                pats = [word(n) for n in self.names.get(v, []) + [v]]
                return lambda own, ctx: any(p.search(ctx) for p in pats)
            if isinstance(v, (int, float)) and v:
                pat = number(v)
                return lambda own, ctx: pat.search(own)
            return None

        new, old = d.new, d.old
        leaf = d.key.split(".")[-1]
        if leaf in self.names and leaf != d.type:
            # A list's member (`tech_types.TECH_X` 0 -> 1) is its name, with or without a number.
            member = says(leaf)
            new, old = (None if none(v) or isinstance(v, int) and abs(v) <= 1 else v for v in (new, old))
        else:
            member = None
        # Two single digits in a paragraph are no evidence; a yes or no is stated by its key alone.
        pair = not all(isinstance(v, int) and abs(v) < 10 for v in (d.new, d.old))
        flag = (d.table, d.root) in self.flags
        new, old = says(new), says(old)
        # A key of one word (`units`, `power`) is an ordinary word in a doc: only key_words can name it.
        words = self.rules.doc_words.get(d.root) or ([d.root, d.root.replace("_", " ")] if "_" in d.root else [])
        kw = [re.compile(r"(?<![A-Za-z])(?:" + w + r")(?![A-Za-z])", re.I) for w in words]
        found = {}
        for n in self.names_of(d):
            for i in self.docs.naming(n):
                where, own, ctx = self.docs.chunks[i]
                # A define has one value: naming it is naming the key.
                has_kw = d.table == "defines" or any(k.search(ctx) for k in kw)
                a, b = (bool(f and f(own, ctx)) for f in (new, old))
                if flag:
                    ok = has_kw
                elif member:
                    ok = has_kw and member(own, ctx) and (a or not new)
                elif new:
                    ok = a and (has_kw or b and pair)
                else:  # a value taken away: the key, and what it was unless that is a plain yes
                    ok = has_kw and (b or old is None or d.old == 1)
                g = "doc" if ok else "key" if has_kw else "named"
                if g not in found or rank(where) < rank(found[g]):
                    found[g] = where
        for g in ("doc", "key", "named"):
            if g in found:
                return g, found[g]
        return None, None


def rank(where):
    """PORTING.md first, then the area docs, then the commits."""
    return (0 if where.startswith("docs/PORTING.md") else 2 if where.startswith("commit") else 1,
            where.split(":")[0], int(where.split(":")[1]) if ":" in where else 0)


# ---- the texts ---------------------------------------------------------------------------------------

def same_text(a, b):
    f = lambda s: re.sub(r"\s+", " ", s.replace("&lt;", "<").replace("&gt;", ">")).strip()  # noqa: E731
    return f(a) == f(b)


def code_texts():
    """The TXT_KEYs the code names, and the pictures of the keys it builds (`TXT_KEY_X_{}`)."""
    keys, built = set(), set()
    for base, sub, names in os.walk(os.path.join(REPO, "crates")):
        sub[:] = sorted(x for x in sub if x not in ("target", "tests"))
        for f in sorted(names):
            if f.endswith((".rs", ".js", ".html", ".mjs")):
                with open(os.path.join(base, f), encoding="utf-8", errors="replace") as h:
                    s = h.read()
                keys.update(re.findall(r"TXT_KEY_[A-Z0-9_]+", s))
                built.update(re.findall(r"(TXT_KEY_[A-Z0-9_]+_)\{", s))
    return keys, built


class Texts:
    def __init__(self, a):
        self.a = a
        self.used = defaultdict(set)  # key -> {(table, type, field)}
        for t, rows in a.now.items():
            for r in rows:
                for p, v in flat_json(r).items():
                    for k in (v, p.split(".")[-1]):
                        if isinstance(k, str) and k in a.text:
                            self.used[k].add((t, r.get("type", ""), p.split(".")[0]))
        code, built = code_texts()
        self.shown = {k for k in a.text if k in self.used or k in code or any(k.startswith(b) for b in built)}
        # A text a shown text quotes by [LINK=...] is its own entity's, already used.
        self.old = a.ref.texts
        self.changed = {k for k in a.text if k in self.old and not same_text(a.text[k], self.old[k])}
        self.same = {k for k in a.text if k in self.old and k not in self.changed}

    def rules_text(self, k):
        """Whether the text states rules (help, strategy, concepts, hints) rather than a story."""
        if k not in self.shown or re.search(r"_QUOTE$|DIPLO", k):
            return False
        if re.search(r"HELP|STRATEGY|CONCEPT|HINT|TOOLTIP", k):
            return not re.match(r"TXT_KEY_EVENT", k)  # no random events: nothing shows them
        if re.search(r"_CITY_|LEADER|EVENT", k):
            return False
        return any(f in ("help", "strategy", "reminder") for _, _, f in self.used[k])

    def stale_values(self):
        """Rows that changed, with a rules text that states the old value ("states"; an edited text
        too, if it does not give the new one) or, unchanged, only speaks of what changed ("speaks");
        and the entries whose unchanged text does neither."""
        out, silent = [], set()
        own = defaultdict(list)
        for k, users in self.used.items():
            s = lib.plain(self.a.text[k])
            for t, ty, f in users:
                # A civilopedia text is a story, unless it is a list of rules.
                if k in self.old and (f in ("help", "strategy") or f == "civilopedia" and s.startswith("- ")):
                    own[(t, ty)].append((k, s))
        for d in self.a.diffs:
            if d.root in TEXT_KEYS or isinstance(d.why, dict) and d.why.get("silent"):
                continue
            for k, s in own.get((d.table, d.type), []):
                how, at = self.speaks(d, s)
                if k in self.changed:
                    if how != "states" or isinstance(d.new, (int, float)) and d.new and number(d.new).search(s):
                        continue
                read = [r for r in self.a.rules.read if r["text"] == k and re.fullmatch(r["key"], d.key)]
                for r in read:
                    r["n"] += how is not None
                if how and not read:
                    out.append((how, d, k, clip(s, at)))
                elif not how:
                    silent.add((d.type, k))
        told = {(d.type, k) for _, d, k, _ in out}
        return sorted(out, key=lambda x: x[0] != "states"), silent - told

    def speaks(self, d, s):
        """("states", where) when the text has the difference's old value, ("speaks", where) when it
        has only a word for the key, else (None, 0)."""
        olds = []
        if isinstance(d.old, str) and d.old in self.a.names:
            olds = [word(n) for n in self.a.names[d.old] if n not in self.a.names.get(d.type, [])]
        elif d.kind == "unset" and d.key.split(".")[-1] in self.a.names:
            olds = [word(n) for n in self.a.names[d.key.split(".")[-1]]]
        for o in olds:
            m = o.search(s)
            if m:
                return "states", m.start()
        if isinstance(d.old, str):
            return None, 0
        # Only the keys key_words has words for: a key's own name is seldom a player's word.
        found = [m for w in self.a.rules.words.get(d.root, ()) for m in re.finditer(r"(?<![A-Za-z])" + w + r"(?![a-z])", s, re.I)]
        for m in found:
            # The old number within a few words of the key's word.
            if d.old and number(d.old).search(s[max(0, m.start() - 30):m.end() + 30]):
                return "states", m.start()
        return ("speaks", found[0].start()) if found else (None, 0)

    def reworded(self):
        """Rules texts that state other numbers or names than FFH2's, of rows whose rules are the
        same: either the change is in the code, or the text is wrong."""
        out = []
        touched = {(d.table, d.type) for d in self.a.diffs if d.root not in TEXT_KEYS}
        for k in sorted(self.changed):
            if not self.rules_text(k):
                continue
            users = {(t, ty) for t, ty, f in self.used[k] if f in ("help", "strategy", "civilopedia")}
            if not users or users & touched or any(u not in self.a.rows for u in users):
                continue
            a, b = lib.plain(self.old[k]), lib.plain(self.a.text[k])
            na, nb = Counter(re.findall(r"\d+", a)), Counter(re.findall(r"\d+", b))
            out.append((k, sorted(users), a, b, na != nb))
        return out

    def old_names(self):
        """Shown rules texts that name an entity this game removed, or by a name it no longer has."""
        now = set()
        for t, rows in self.a.now.items():
            for r in rows:
                n = lib.plain(self.a.text.get(r.get("description", ""), "")).split(":")
                now.update(x.strip() for x in n)
        gone = {}
        for d in self.a.removed:
            for n in self.a.names.get(d.type, []):
                gone[n] = f"{d.type} removed"
        for t, rows in self.a.ref.tables.items():
            for ty, e in rows.items():
                k = [(x.text or "").strip() for x in e if tag(x) == "Description"]
                if not k or k[0] not in self.changed:
                    continue
                n = lib.plain(self.old[k[0]]).split(":")[0].strip()
                gone[n] = f"{ty} is called {lib.plain(self.a.text[k[0]]).split(':')[0]}"
        for r in self.a.now.get("techs", []):
            if r.get("disable"):
                gone[lib.plain(self.a.text.get(r.get("description", ""), ""))] = f"{r['type']} is disabled"
                now.discard(lib.plain(self.a.text.get(r.get("description", ""), "")))
        out, story = [], Counter()
        for n, why in sorted(gone.items()):
            if n in now or len(n) < 4 or n in self.a.rules.common:
                continue
            pat = word(n)
            for k in sorted(self.shown):
                m = pat.search(lib.plain(self.a.text[k]))
                if not m:
                    continue
                if self.rules_text(k):
                    out.append((n, why, k, clip(lib.plain(self.a.text[k]), m.start())))
                else:
                    story[n] += 1
        return out, story

    def gone_words(self):
        """Shown rules texts, unchanged since FFH2, that describe a mechanic a rule says is gone."""
        out = []
        for g in self.a.rules.gone_words:
            pat = re.compile(g["words"], re.I)
            for k in sorted(self.same):
                if not self.rules_text(k):
                    continue
                s = lib.plain(self.a.text[k])
                m = pat.search(s)
                if m and k in g.get("except", []):
                    g["met"].add(k)
                elif m:
                    out.append((g, k, clip(s, m.start())))
        return out


def clip(s, at, n=70):
    s = s.replace("\n", " ")
    a, b = max(0, at - n), at + n
    return ("..." if a else "") + s[a:b].strip() + ("..." if b < len(s) else "")


# ---- the report -----------------------------------------------------------------------------------------

def show(v):
    return "none" if v in ("", None) else str(v)


class Report:
    def __init__(self, a, all_):
        self.a, self.all, self.lines = a, all_, []

    def p(self, s=""):
        self.lines.append(s)

    def head(self, s):
        self.p()
        self.p(f"==== {s} ====")

    def label(self, type_):
        n = self.a.names.get(type_)
        return f"{type_} ({n[0]})" if n else type_

    def groups(self, diffs):
        """The differences by key; entities that changed alike share a line."""
        by = defaultdict(lambda: defaultdict(list))
        for d in diffs:
            by[(d.table, d.root)][d.type].append(d)
        for (t, root), ents in sorted(by.items(), key=lambda x: (order(x[0][0]), x[0][1])):
            alike = defaultdict(list)
            for ty, ds in ents.items():
                where = sorted({d.why for d in ds if isinstance(d.why, str)}, key=rank)
                alike[(self.change(root, ds), tuple(where[:1]))].append(ty)
            self.p(f"  {t}.{root}: {sum(map(len, ents.values()))} values, {len(ents)} entries")
            for (what, where), tys in alike.items():
                who = ", ".join(self.label(x) for x in (tys if self.all else tys[:6]))
                more = "" if self.all or len(tys) <= 6 else f" and {len(tys) - 6} more"
                self.p(f"    {who}{more}: {what}" + (f"   [{where[0]}]" if where else ""))

    def change(self, root, ds):
        """One entity's differences under one key: `+X` and `-X` for a list's members."""
        out = []
        for d in ds:
            sub = d.key[len(root) + 1:]
            if d.kind == "set" and d.new == 1 and sub:
                out.append(f"+{sub}")
            elif d.kind == "unset" and d.old == 1 and sub:
                out.append(f"-{sub}")
            else:
                out.append(f"{sub} {show(d.old)} -> {show(d.new)}".strip())
        return ", ".join(out if self.all or len(out) <= 12 else out[:12] + [f"and {len(out) - 12} more"])

    def run(self):
        a = self.a
        a.compare()
        a.explain()
        t = Texts(a)
        d = a.diffs
        self.p("Data and texts against FFH2 0.41 (tools/audit/xml_diff.py)")
        n = len(a.rows)
        self.p(f"{n} rows in both, {sum(a.same.values())} of them identical; {len(a.added)} entries added, "
               f"{len(a.removed)} removed; {len(d)} values differ.")
        how = Counter(x.how for x in d)
        self.p(f"Values: {how['rule']} explained by a rule, {how['doc']} by a paragraph that states them, "
               f"{how['key']} by one that names the key, {how['named']} where only the entity is named, "
               f"{how[None]} with nothing. {sum(x.how == 'rule' and 'new' not in x.why for x in d)} of the rules' values "
               f"are explained by their key alone: the rule does not say what they should be. Docs read: {a.docs.nfiles}, commit messages: {a.docs.commits}.")

        self.head("1. UNEXPLAINED: the entity is named in no doc or commit, or the change is not")
        self.groups([x for x in d if x.how is None])
        un = [x for x in a.added + a.removed if x.how is None]
        if un:
            self.p("  entries added or removed that no doc names:")
            by = defaultdict(list)
            for x in un:
                by[(x.table, x.kind, x.why if x.kind == "added" else "")].append(x.type)
            for (tb, kind, f), tys in sorted(by.items(), key=lambda x: (order(x[0][0]), x[0])):
                self.p(f"    {tb} {kind}{' in ' + f if f else ''}: {len(tys)}: " + ", ".join(self.label(x) for x in tys))

        self.head("2. Weak: a paragraph names the entity, but not this change ([where] is that paragraph)")
        self.groups([x for x in d if x.how == "named"])
        self.head("3. The paragraph names the entity and the key, but not this change (is the doc's number old?)")
        self.groups([x for x in d if x.how == "key"])

        self.head("4. The row changed, its rules text did not")
        stale, silent = t.stale_values()
        shown = Counter()
        for want, title in (("states", "states the old value"), ("speaks", "speaks of what changed")):
            self.p(f"  the text {title}:")
            alike = defaultdict(list)
            for how, x, k, s in stale:
                if how == want:
                    alike[(x.key, show(x.old), show(x.new), k, s)].append(x.type)
                    shown[how] += 1
            for (key, u, v, k, s), tys in alike.items():
                self.p(f"    {', '.join(tys)} {key}: {u} -> {v}   {k}: \"{s}\"")
            if not shown[want]:
                self.p("    none")
        self.p(f"  (other changed rows whose unchanged help or strategy text does not speak of the change: {len(silent)}"
               + (": " + ", ".join(sorted(ty for ty, _ in silent)) if self.all else "; listed with --all") + ")")
        self.head("5. Rules texts that name something removed or renamed")
        old, story = t.old_names()
        for nme, why, k, s in old:
            self.p(f"  \"{nme}\" ({why})   {k}: \"{s}\"")
        self.p(f"  (stories, names and dialogue with such a name, not listed: {sum(story.values())}: "
               + ", ".join(f"{x} {c}" for x, c in story.most_common(12)) + ")")
        self.head("6. Rules texts unchanged since FFH2 that describe a mechanic this game removed")
        last = None
        for g, k, s in t.gone_words():
            if g is not last:
                self.p(f"  {g['id']} ({g['doc']}): {g['why']}")
                last = g
            self.p(f"    {k}: \"{s}\"")
        self.head("7. The text changed, the row did not (a rule changed in the code, or a wrong text)")
        rew = t.reworded()
        for k, users, u, v, nums in rew:
            if not nums and not self.all:
                continue
            who = Diff(users[0][0], users[0][1], "", "text", "", "")
            at = a.find_named(who)
            self.p(f"  {k} ({', '.join(x for _, x in users[:3])}) [{at or 'NO DOC'}]")
            # A long text from its first difference on, not from its start.
            at = 0 if len(u) + len(v) < 520 else max(0, len(os.path.commonprefix([u, v])) - 60)
            self.p(f"    was: {'...' if at else ''}{clip(u[at:], 0, 260)}")
            self.p(f"    now: {'...' if at else ''}{clip(v[at:], 0, 260)}")
        self.p(f"  (texts reworded with the same numbers, listed with --all: {sum(1 for r in rew if not r[4])})")

        self.head("8. Original keys that nothing in this game reads (dropped, with values in the original)")
        cpp = a.ref.cpp_tags()
        for tb in sorted(a.unread, key=order):
            for k, c in sorted(a.unread[tb].items()):
                x = Diff(tb, "", k, "dropped", "", "")
                r = a.rules.match(x)
                note = r["id"] if r else "UNEXPLAINED" + ("" if cpp is None else "; the C++ reads it" if k in cpp else "; the C++ never read it")
                if not r or self.all:
                    self.p(f"  {tb}.{k}: {c} values: {note}")
        self.head("9. Explained by a rule (xml_diff_explained.json)")
        for r in a.rules.rules:
            self.p(f"  {r['id']}: {r['n']} ({len(r['ents'])} entries). {r['why']} [{r['doc']}]")
        for k, s in sorted(a.rules.scales.items()):
            self.p(f"  scale {k}: x{s['times']}{' as ' + s['to'] if 'to' in s else ''}. {s['why']} [{s['doc']}]")
        self.head("10. Explained by a paragraph")
        by = Counter()
        for x in d:
            if x.how == "doc":
                by[(x.table, x.root)] += 1
        self.p("  " + ", ".join(f"{tb}.{k} {c}" for (tb, k), c in sorted(by.items(), key=lambda x: (order(x[0][0]), x[0][1]))))
        if self.all:
            self.groups([x for x in d if x.how == "doc"])
        self.p("  entries added: " + ", ".join(f"{tb} {c}" for tb, c in sorted(Counter(x.table for x in a.added if x.how == 'doc').items())))
        self.p("  entries removed: " + ", ".join(self.label(x.type) for x in a.removed if x.how == "doc"))
        self.coverage(t)
        return "\n".join(self.lines) + "\n"

    def probe(self, n=6000):
        """How much the check would miss: `n` invented changes of values that are still FFH2's (the
        same ones every run), and how many of them a rule or a paragraph would explain by accident."""
        a = self.a
        a.compare()
        rng = random.Random(5)
        ds = []
        for (t, ty), (u, v) in a.rows.items():
            if t not in lib.ENTITY_TABLES or t in ("events", "event_triggers"):
                continue
            for p, x in v.items():
                if u.get(p) != x or p.split(".")[0] in TEXT_KEYS or p == "type":
                    continue
                if isinstance(x, str):
                    y = ""
                elif x in (0, 1):
                    y = 1 - x
                else:
                    y = rng.choice([x + 1, x + (x // 2 or 2), x // 2])
                if x != y:
                    ds.append(Diff(t, ty, p, "change" if y else "unset", x, y))
        rng.shuffle(ds)
        ds = ds[:n]
        self.p(f"{len(ds)} invented changes, by what the check would say of them:")
        by = defaultdict(Counter)
        for d in ds:
            d.how, d.why = ("rule", a.rules.match(d)) if a.rules.match(d) else a.find_change(d)
            by[d.table][d.how] += 1
        for t in sorted(by, key=order):
            c = by[t]
            self.p(f"  {t}: {c[None] + c['named'] + c['key']} listed in parts 1 to 3, {c['doc'] + c['rule']} missed")
        lost = [d for d in ds if d.how in ("doc", "rule")]
        self.p(f"missed: {len(lost)} of {len(ds)}")
        for d in lost if self.all else lost[:20]:
            self.p(f"  {d.table} {d.type} {d.key}: {show(d.old)} -> {show(d.new)}   [{d.why['id'] if d.how == 'rule' else d.why}]")
        return "\n".join(self.lines) + "\n"

    def coverage(self, t):
        a = self.a
        self.head("Coverage")
        for i, x in enumerate(a.ref.dirs, 1):
            self.p(f"  original {i}: {x}")

        def short(f):
            i, x = next((i, x) for i, x in enumerate(a.ref.dirs, 1) if f.startswith(x))
            return f"{i}: {os.path.relpath(f, x)}"
        for tb in sorted(a.ref.source, key=order):
            old = len(a.ref.tables[tb])
            self.p(f"  {tb}: {old} original, {len(a.now[tb])} now, {a.same[tb]} identical   <- {short(a.ref.source[tb])}")
        miss = [tb for tb in a.now if tb not in a.ref.source]
        for tb in sorted(miss):
            self.p(f"  not compared: {tb} ({len(a.now[tb])}): " + a.rules.not_compared.get(tb, "NO ORIGINAL in the reference (a file FFH2 inherits from Civ4; the vendored copy has it), or no reason given"))
        for cls, (p, rows) in sorted(a.unported.items()):
            self.p(f"  original class with no table here: {cls} ({len(rows)}): " + a.rules.not_compared.get(cls, "NO REASON GIVEN"))
        for x in ("global_types",):
            self.p(f"  not compared: {x}: " + a.rules.not_compared[x])
        for x in a.ref.broken:
            self.p(f"  not read: {x}")
        if not a.ref.defines:
            self.p("  defines: not compared, no original defines file in the reference")
        else:
            self.p(f"  defines: {a.ndefines} now, original from " + ", ".join(sorted(a.ref.defines)))
        self.p(f"  texts: {len(t.old)} original, {len(a.text)} now: {len(t.same)} unchanged, {len(t.changed)} changed, "
               f"{sum(k not in t.old for k in a.text)} new, {sum(k not in a.text for k in t.old)} gone. "
               f"{sum(map(t.rules_text, a.text))} are shown and state rules; {len(a.text) - len(t.shown)} are named by no row and no code and were skipped.")
        if not a.ref.text_files:
            self.p("  the original texts are the vendored en.tsv alone (no CIV4GameText file in the reference)")
        if a.ref.cpp is None:
            self.p("  no CvInfos.cpp in the reference: part 8 cannot say what the original's C++ read")
        stale = a.rules.stale()
        self.p("  rules file: " + ("every rule matches and every doc reference is there" if not stale else f"{len(stale)} problems"))
        for s in stale:
            self.p("    " + s)

    def entity(self, type_):
        a = self.a
        a.compare()
        a.explain()
        t = Texts(a)
        for (tb, ty), (u, v) in a.rows.items():
            if ty == type_:
                self.p(f"{tb} {self.label(ty)}: names " + ", ".join(a.names.get(ty, [])))
                ds = [d for d in a.diffs if d.table == tb and d.type == ty]
                self.p("  the row is as in FFH2 0.41" if not ds else f"  {len(ds)} values differ:")
                for d in ds:
                    w = d.why["id"] if isinstance(d.why, dict) else d.why
                    self.p(f"    {d.key}: {show(d.old)} -> {show(d.new)}   [{d.how or 'UNEXPLAINED'}{': ' + w if w else ''}]")
                for k, users in sorted(t.used.items()):
                    if any(x[:2] == (tb, ty) for x in users):
                        st = "new" if k not in t.old else "changed" if k in t.changed else "as in FFH2"
                        self.p(f"  text {k} ({st}): {lib.plain(a.text[k])[:300]!r}")
                        if st == "changed":
                            self.p(f"    was: {lib.plain(t.old[k])[:300]!r}")
        for d in a.added + a.removed:
            if d.type == type_:
                self.p(f"{d.table} {d.type}: {d.kind}, {d.why['id'] if isinstance(d.why, dict) else d.why}")
        for n in dict.fromkeys(a.names.get(type_, []) + [type_]):
            for i in a.docs.naming(n)[:40]:
                self.p(f"  {a.docs.chunks[i][0]}: {a.docs.chunks[i][1][:200]}")
        return "\n".join(self.lines) + "\n"


def order(t):
    o = lib.ENTITY_TABLES
    return (0, o.index(t), t) if t in o else (1, 0, t)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ref", action="append", help="a tree of the original XML (repeatable; the first with a table wins)")
    ap.add_argument("--out", help="write the report here and print only its counts")
    ap.add_argument("--all", action="store_true", help="also list what is explained, and every entity of a group")
    ap.add_argument("--entity", help="everything about one entity")
    ap.add_argument("--probe", action="store_true", help="how many invented changes the check would miss")
    args = ap.parse_args()
    given = args.ref or [x for x in os.environ.get("FFH2_REF", "").split(":") if x] or ["/home/user/ref"]
    # tools/fetch-reference.sh puts FFH2 in <dir>/ffh2 (a link) beside stock Civ4, which has files
    # of the same names: FFH2's come first, and stock Civ4 after every other tree.
    dirs = [os.path.join(d, "ffh2", "") if os.path.isdir(os.path.join(d, "ffh2")) else d for d in given]
    dirs += [d for d in given if d not in dirs]
    dirs = [d for d in dirs if os.path.isdir(d)]
    a = Audit(dirs) if dirs else None
    if a is None or not a.ref.tables:
        sys.exit("no original XML: run tools/fetch-reference.sh, or give --ref DIR (see the top of this file)")
    r = Report(a, args.all)
    s = r.entity(args.entity) if args.entity else r.probe() if args.probe else r.run()
    if args.out:
        with open(args.out, "w", encoding="utf-8") as f:
            f.write(s)
        print("\n".join(s.split("\n")[:3]))
        print(f"report: {args.out}")
    else:
        sys.stdout.write(s)


if __name__ == "__main__":
    main()
