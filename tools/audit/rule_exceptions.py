#!/usr/bin/env python3
"""Check 7 of the audit (docs/AUDIT.md): the rule exceptions and how the AI handles each.

A rule exception is a flag that changes a general rule for some civilizations, leaders, civics,
religions, units or buildings (`ignore_food`: the Fallow trait's cities need no food). Code that
reads the quantity such a flag changes, without knowing the flag, is wrong for its holders only.

Joined here:
- the reviewed list, `crates/ffh-ai/tests/audit_exceptions.txt`: per flag the quantity it changes
  and the verdict, per AI function that reads such a quantity the verdict (its header describes
  the format; the test `audit_exceptions.rs` keeps it complete);
- the data: who has each flag;
- the rules (`crates/ffh-core/src`): the functions that read each flag;
- the AI (`crates/ffh-ai/src`): the functions that read each quantity, with their lines today.

Usage: python3 tools/audit/rule_exceptions.py [--all] [--flag NAME] [--json OUT]
  (nothing)   the flags with something open, each with its open readers, then the coverage
  --all       every flag, and every reader
  --flag N    one flag in full
  --json OUT  every flag, one row each, as JSON
Exit code 1 when the list is not complete or names something gone (the test fails as well).
"""
import argparse
import collections
import glob
import json
import os
import re
import sys

import lib

LIST = os.path.join(lib.REPO, "crates", "ffh-ai", "tests", "audit_exceptions.txt")
CRATES = os.path.join(lib.REPO, "crates")
# Every field of these is listed: all of them exist to make one civilization, leader or state differ.
WHOLE = {"TraitInfo": "traits", "CivicInfo": "civics", "CivilizationInfo": "civilizations", "ReligionInfo": "religions"}
# Of these, the switches (`switches`): a number is a modifier the rules add up, a bool or a reference
# to another entry switches a rule for its holder. BattleKit, BattleMagic and BuildingBattle are
# blocks of the first three: their holders are looked up in those tables.
SWITCHES = {"BuildingInfo": ("buildings",), "PromotionInfo": ("promotions",), "UnitInfo": ("units",),
            "BattleKit": ("units", "promotions"), "BattleMagic": ("units", "promotions"), "BuildingBattle": ("buildings",)}
# The json keys of fields the reader does not take from one line.
KEYS = {("BattleKit", "immune_spells"): "battle_immune", ("BattleKit", "immune_charms"): "battle_immune", ("BattleKit", "immune_hexes"): "battle_immune",
        ("BattleMagic", "spell_pattern"): "battle_spell_pattern", ("BattleMagic", "presence"): "battle_presence",
        ("BuildingBattle", "pre_battle_damage"): "pre_battle_damage"}
# Of every other info struct, the fields keyed by one of these types.
HOLDERS = ("CivilizationType", "TraitType", "CivicType", "ReligionType")
# Structs outside the check (the list's header says why).
OUTSIDE = ("LeaderHeadInfo", "EventInfo", "EventTriggerInfo", "DiplomacyResponse", "CardInfo", "VoteSourceInfo")
OTHER_TABLES = {"SpecialBuildingInfo": "special_buildings", "SpecialUnitInfo": "special_units", "CivicOptionInfo": "civic_options",
                "VoteInfo": "votes", "ProjectInfo": "projects", "TechInfo": "techs", "TerrainInfo": "terrains",
                "FeatureInfo": "features", "ImprovementInfo": "improvements", "SpellInfo": "spells"}
HARD = re.compile(r'"((?:CIVILIZATION|TRAIT|CIVIC|LEADER|RELIGION)_\w+)"')
VERDICTS = ("handled", "safe", "plain", "dormant", "unread", "unhandled", "unclear")
OPEN = ("unhandled", "unclear")
FN = re.compile(r"\s*(?:pub(?:\([^)]*\))? )?(?:const )?(?:unsafe )?fn (\w+)")
TESTS = re.compile(r"\s*(?:pub(?:\(crate\))? )?mod \w+ \{")
TEST_FILE = re.compile(r"\s*#\[cfg\(test\)\][^\n]*\n\s*(?:pub(?:\(crate\))? )?mod (\w+);")


def test_files(root):
    """The files that `#[cfg(test)] mod name;` declares under `root`."""
    out = set()
    for p in glob.glob(os.path.join(root, "**", "*.rs"), recursive=True):
        with open(p, encoding="utf-8") as f:
            names = TEST_FILE.findall(f.read())
        stem = os.path.basename(p)[:-3]
        d = os.path.dirname(p) if stem in ("lib", "main", "mod") else p[:-3]
        out.update(os.path.join(d, name + ".rs") for name in names)
    return out


def files(crate):
    """(path under src, full path) of the crate's source files, without tests."""
    root = os.path.join(CRATES, crate, "src")
    tests = test_files(root)
    for p in sorted(glob.glob(os.path.join(root, "**", "*.rs"), recursive=True)):
        rel = os.path.relpath(p, root).replace(os.sep, "/")
        if "test" not in rel and p not in tests:
            yield rel, p


def lines(path):
    """(function, line number, code without its comment), without the test modules. The function is
    the last `fn` above the line, "-" before the first."""
    with open(path, encoding="utf-8") as f:
        src = f.read().split("\n")
    fn, end = "-", None  # `end`: the line that closes the test module we are in
    for i, line in enumerate(src):
        if end is not None:
            if line.rstrip() == end:
                end = None
            continue
        if line.strip().startswith("#[cfg(test)]") and i + 1 < len(src) and TESTS.match(src[i + 1]):
            end = src[i + 1][:len(src[i + 1]) - len(src[i + 1].lstrip())] + "}"
            continue
        m = FN.match(line)
        if m:
            fn = m[1]
        yield fn, i + 1, line.split("//")[0]


def token_re(tokens):
    """The tokens of a quantity as one pattern: whole words, `*` for any word characters."""
    out = []
    for t in tokens:
        body = re.escape(t.strip("*"))
        head = "" if t[0] == "*" or not re.match(r"\w", t) else r"(?<!\w)"
        tail = "" if t[-1] == "*" or not re.match(r"\w", t[-1]) else r"(?!\w)"
        out.append(head + body + tail)
    return re.compile("|".join(out))


def load_list():
    rows = collections.defaultdict(list)
    with open(LIST, encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            c = [x.strip() for x in line.split(" | ")]
            rows[c[0]].append((n, c[1:]))
    return rows


def structs():
    """{struct: {field: (type, json keys)}} of the info structs (no key: not read by one line of
    the reader)."""
    out = {}
    for p in glob.glob(os.path.join(CRATES, "ffh-data", "src", "infos", "*.rs")):
        with open(p, encoding="utf-8") as f:
            src = f.read()
        keys = collections.defaultdict(set)
        for a, b in re.findall(r'^\s*(\w+): [^"\n]*\brd\b[^"\n]*"(\w+)"', src, re.M):
            if b != "type":  # the entry's name, passed on for a warning
                keys[a].add(b)
        for s, body in re.findall(r"^pub struct (\w+) \{\n(.*?)\n\}", src, re.S | re.M):
            fields = re.findall(r"^    pub (\w+): (.*?),?\s*(?://.*)?$", body, re.M)
            out[s] = {a: (t, sorted(keys.get(a, ())) or [KEYS[k] for k in [(s, a)] if k in KEYS]) for a, t in fields}
    return out


def switches(ty):
    """Does a field of this type switch a rule (a bool, a reference to another entry, or a list of
    them), and not a number, a name or a block of fields listed on its own?"""
    t = ty.replace("IdxVec<", "<")
    return ty != "Vec<String>" and ("bool" in t or "Option<" in t or "Vec<" in t)


def exception_fields(st):
    """The fields the list must hold: {(struct, field)}."""
    out = set()
    for s, fields in st.items():
        if s in OUTSIDE:
            continue
        for a, (t, _) in fields.items():
            if a != "base" and (s in WHOLE or s in SWITCHES and switches(t) or any(h in t for h in HOLDERS)):
                out.add((s, a))
    return out


def scan():
    d = argparse.Namespace()
    d.rows = load_list()
    d.structs = structs()
    d.tables = lib.tables()
    d.ai = [(rel, fn, n, code) for rel, p in files("ffh-ai") for fn, n, code in lines(p)]
    d.core = [(rel, fn, n, code) for rel, p in files("ffh-core") for fn, n, code in lines(p)]
    d.core_fields = collections.defaultdict(set)
    for rel, fn, _, code in d.core:
        for m in re.finditer(r"\.(\w+)", code):
            d.core_fields[m[1]].add((rel, fn))
    d.tokens = {c[0]: c[1].split() for _, c in d.rows["tokens"]}
    d.instead = {c[0]: c[2] for _, c in d.rows["tokens"]}
    d.skipped = {c[0] for _, c in d.rows["skip"]}
    d.readers = collections.defaultdict(list)  # (quantity, file, fn) -> [(line, code)]
    for q, toks in d.tokens.items():
        r = token_re(toks)
        for rel, fn, n, code in d.ai:
            if rel not in d.skipped and r.search(code):
                d.readers[(q, rel, fn)].append((n, code.strip()))
    d.hard = collections.defaultdict(set)
    for rel, fn, _, code in d.core:
        if not rel.startswith("save/") and not rel.startswith("ffh/random_events"):
            for m in HARD.findall(code):
                d.hard[(rel, fn)].add(m)
    return d


def who(d, struct, keys):
    """The entries of `struct`'s table that set one of the json `keys`."""
    of = SWITCHES.get(struct) or ({**WHOLE, **OTHER_TABLES}.get(struct),)
    return [r.get("type", "?") for t in of for r in d.tables.get(t, []) if any(r.get(k) not in (None, False, 0, "", [], {}) for k in keys)]


def check(d):
    """What the list lacks, names in vain, or says wrongly."""
    bad = []
    listed = set()
    for kind in ("flag", "reader", "hard", "option"):
        width = {"flag": 5, "reader": 6, "hard": 4, "option": 3}[kind]
        for n, c in d.rows[kind]:
            if len(c) != width:
                bad.append(f"line {n}: a `{kind}` row has {width + 1} columns, not {len(c) + 1}")
                continue
            verdict, why = c[{"flag": 3, "reader": 3, "hard": 2, "option": 1}[kind]], c[-1]
            if verdict not in VERDICTS:
                bad.append(f"line {n}: verdict `{verdict}`")
            if (verdict in OPEN) != why.startswith("UNTRIAGED:"):
                bad.append(f"line {n}: `{verdict}` and the mark UNTRIAGED: go together")
            if len(why) < 15:
                bad.append(f"line {n}: no reason")
            if kind == "flag":
                for f in c[1].split():
                    listed.add((c[0], f))
                    known = d.structs.get(c[0], {}).get(f)
                    if known and verdict == "dormant" and not known[1]:
                        bad.append(f"line {n}: {c[0]}.{f} is `dormant`, but its json key is not found")
                    if known and verdict == "dormant" and who(d, c[0], known[1]):
                        bad.append(f"line {n}: {c[0]}.{f} is `dormant`, but set by {who(d, c[0], known[1])[:3]}")
                    if known and verdict == "unread" and d.core_fields[f]:
                        bad.append(f"line {n}: {c[0]}.{f} is `unread`, but the rules read it: {sorted(d.core_fields[f])[:3]}")
    known = {rel for rel, *_ in d.ai}
    bad += [f"line {n}: skips {c[0]}, which is gone" for n, c in d.rows["skip"] if c[0] not in known]
    bad += [f"line {n}: `{k}` is no kind of row" for k in d.rows if k not in ("tokens", "flag", "reader", "skip", "hard", "option") for n, _ in d.rows[k]]
    want = exception_fields(d.structs)
    bad += [f"flag not listed: {s}.{f}" for s, f in sorted(want - listed)]
    bad += [f"flag gone: {s}.{f}" for s, f in sorted(listed - want)]
    have = {(c[0], c[1], f) for _, c in d.rows["reader"] if len(c) == 6 for f in c[2].split()}
    bad += [f"reader not listed: {q} | {f} | {fn}" for q, f, fn in sorted(set(d.readers) - have)]
    bad += [f"reader gone: {q} | {f} | {fn}" for q, f, fn in sorted(have - set(d.readers))]
    have = {(c[0], f) for _, c in d.rows["hard"] if len(c) == 4 for f in c[1].split()}
    bad += [f"hardcoded type not listed: {f} | {fn} ({' '.join(sorted(d.hard[(f, fn)])[:4])})" for f, fn in sorted(set(d.hard) - have)]
    bad += [f"hardcoded type gone: {f} | {fn}" for f, fn in sorted(have - set(d.hard))]
    have = {o for _, c in d.rows["option"] for o in c[0].split()}
    real = {r["type"] for r in d.tables["game_options"]}
    bad += [f"option not listed: {o}" for o in sorted(real - have)] + [f"option gone: {o}" for o in sorted(have - real)]
    return bad


def table(d):
    """One row per flag, hardcoded check and option."""
    out = []
    verdicts = collections.defaultdict(list)  # quantity -> [(file, fn, verdict, flags, why)]
    for _, c in d.rows["reader"]:
        for fn in c[2].split():
            verdicts[c[0]].append((c[1], fn, c[3], c[4].split(), c[5]))
    for _, (s, fields, quantity, verdict, why) in d.rows["flag"]:
        for f in fields.split():
            sites = []
            # The quantities named before the colon are the scanned ones.
            scanned = [q for q in d.tokens if q in re.split(r"[ ,]+", quantity.split(":")[0])]
            for q in scanned:
                for file, fn, v, flags, w in verdicts[q]:
                    # A reader's row names the flags it mishandles; it treats the others right.
                    hit = v in OPEN and f in flags
                    v2 = v if hit or v not in OPEN else "safe"
                    w2 = w if hit or v not in OPEN else "open for another flag (%s), not this one" % " ".join(flags)
                    at = [n for n, _ in d.readers.get((q, file, fn), [])]
                    sites.append({"quantity": q, "file": "crates/ffh-ai/src/" + file, "fn": fn, "lines": at, "verdict": v2, "why": w2})
            field = d.structs.get(s, {}).get(f)
            out.append({"flag": f"{s}.{f}", "who": who(d, s, field[1]) if field else [], "quantity": quantity, "verdict": verdict, "why": why,
                        "rules_functions": sorted(":".join(x) for x in d.core_fields.get(f, ())),
                        "safe_accessors": {q: d.instead[q] for q in scanned}, "ai_sites": sites})
    for _, (file, fns, verdict, why) in d.rows["hard"]:
        for fn in fns.split():
            out.append({"flag": f"hardcoded {fn}", "who": sorted(d.hard.get((file, fn), ())), "quantity": "", "verdict": verdict, "why": why,
                        "rules_functions": [f"{file}:{fn}"], "safe_accessors": {}, "ai_sites": []})
    for _, (opts, verdict, why) in d.rows["option"]:
        for o in opts.split():
            out.append({"flag": o, "who": ["games with the option"], "quantity": "", "verdict": verdict, "why": why, "rules_functions": [], "safe_accessors": {}, "ai_sites": []})
    return out


def show(row, full):
    names = row["who"]
    print(f"\n{row['flag']}  [{row['verdict']}]  {row['quantity']}")
    print("  who: " + (", ".join(names[:8]) + (f" and {len(names) - 8} more" if len(names) > 8 else "") if names else "nobody"))
    print("  " + row["why"])
    if full and row["rules_functions"]:
        fns = row["rules_functions"]
        print("  rules: " + ", ".join(fns[:12]) + (f" and {len(fns) - 12} more" if len(fns) > 12 else ""))
    for q, a in row["safe_accessors"].items() if full else ():
        print(f"  ask ({q}): {a}")
    for s in row["ai_sites"]:
        if full or s["verdict"] in OPEN:
            print(f"    {s['verdict']:9} {s['file']}:{','.join(map(str, s['lines'][:4]))} {s['fn']} ({s['quantity']}): {s['why']}")


def main():
    ap = argparse.ArgumentParser(usage=__doc__)
    ap.add_argument("--all", action="store_true")
    ap.add_argument("--flag")
    ap.add_argument("--json")
    a = ap.parse_args()
    d = scan()
    rows = table(d)
    for r in rows:
        name = r["flag"].split(".")[-1]
        if a.flag:
            if a.flag == name or a.flag == r["flag"]:
                show(r, True)
        elif a.all or r["verdict"] in OPEN or any(s["verdict"] in OPEN for s in r["ai_sites"]):
            show(r, a.all)
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            json.dump(rows, f, indent=1)
    bad = check(d)
    n = collections.Counter(r["verdict"] for r in rows)
    sites = collections.Counter(c[3] for _, c in d.rows["reader"] for _ in c[2].split())
    print(f"\n{len(rows)} flags, hardcoded checks and options: " + ", ".join(f"{v} {n[v]}" for v in VERDICTS if n[v]))
    print(f"{len(d.readers)} AI readers of {len(d.tokens)} quantities ({', '.join(d.tokens)}): " + ", ".join(f"{v} {sites[v]}" for v in VERDICTS if sites[v]))
    print(f"skipped files of the AI: {', '.join(sorted(d.skipped))}")
    print("not checked (reasons in the list's header): " + ", ".join(OUTSIDE) + ", numeric modifiers of buildings, promotions and units, the shapes of attack patterns, spell targeting flags, "
          "PROMOTION_/BUILDING_/UNIT_ names in the rules, random events, crates/ffh-cppai")
    for b in bad:
        print("LIST: " + b)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
