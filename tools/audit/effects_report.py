#!/usr/bin/env python3
"""Summary of `ffh effects` (docs/AUDIT.md, check 3): which fields of the data do nothing.

    ffh effects --out effects.jsonl
    python3 tools/audit/effects_report.py effects.jsonl [--table T] [--key K] [--list N]
    python3 tools/audit/effects_report.py effects.jsonl --entity CIVIC_GUILDS

Without `--entity`: what was covered, then the findings, the strongest first:
  1. keys whose removal changed nothing for any entity they were tried on;
  2. keys that work for some entities and changed nothing for others;
  3. keys that only change the field storing them;
  4. entities the rules still refused in the constructed game, and those that could not run;
  5. entities whose use changed nothing.
A key "changed nothing" where the scenario lacks its condition too, so each is shown with the
places in the rules that read a field of its name: none (a dead field, unless the loader renames
it), only the AI or the client, or file:line, where the condition to look for is.

With `--entity`: how the entity was used, what it changed, and each key's result.
"""
import argparse
import collections
import glob
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

PHASES = ["start", "gate", "now", "trained", "fight", "turns"]


def load(path):
    rows, bad = [], 0
    with open(path, encoding="utf-8") as f:
        for line in f:
            if not line.strip():
                continue
            try:
                rows.append(json.loads(line))
            except ValueError:
                bad += 1
    return rows, bad


# --------------------------------------------------------------------- where a key's field is read

class Readers:
    """Where the code reads the field that a JSON key fills. By name only: a name several structs
    share lists all their readers (`tools/audit/fields.py` tells them apart), and a key the loader
    turns into fields of other names (`stats`, `initial_civics`) is not found."""

    def __init__(self):
        self.fields = collections.defaultdict(set)
        for path in glob.glob(os.path.join(lib.REPO, "crates/ffh-data/src/infos/*.rs")):
            src = self.source(path)
            for m in re.finditer(r'^\s*(\w+)\s*:\s*[^\n]*?"(\w+)"', src, re.M):
                self.fields[m[2]].add(m[1])
            # (A local the key is read into is a field's name only by habit: short ones are not.)
            for m in re.finditer(r'let (?:mut )?([a-z]\w{3,})\b[^=\n]*=[^\n]*?"(\w+)"', src):
                self.fields[m[2]].add(m[1])
        self.rules = self.index(["ffh-core", "ffh-battle"])
        self.data = self.index(["ffh-data"])
        self.other = self.index(["ffh-ai", "ffh-play"])

    @staticmethod
    def source(path):
        """The file without its unit tests and comments (their lines kept, for the numbers)."""
        with open(path, encoding="utf-8") as f:
            src = f.read()
        at = src.find("#[cfg(test)]\nmod ")
        src = src if at < 0 else src[:at]
        return re.sub(r"//[^\n]*", "", src)

    def index(self, crates):
        out = collections.defaultdict(list)
        for crate in crates:
            root = os.path.join(lib.REPO, "crates", crate, "src")
            for path in sorted(glob.glob(os.path.join(root, "**", "*.rs"), recursive=True)):
                name = crate + "/" + os.path.relpath(path, root)
                for i, line in enumerate(self.source(path).split("\n"), 1):
                    for w in set(re.findall(r"\.(\w+)\b(?!\()", line)):
                        out[w].append(f"{name}:{i}")
        return out

    def of(self, key):
        fields = self.fields.get(key, set()) | {key}
        rules = [p for f in sorted(fields) for p in self.rules.get(f, [])]
        if rules:
            return "read at " + ", ".join(rules[:3]) + (f" and {len(rules) - 3} more" if len(rules) > 3 else "")
        data = [p for f in sorted(fields) for p in self.data.get(f, [])]
        if data:
            return "read only through ffh-data's functions, at " + ", ".join(data[:2]) + (" .." if len(data) > 2 else "")
        other = [p for f in sorted(fields) for p in self.other.get(f, [])]
        if other:
            return "NO RULE reads it; " + ", ".join(other[:2]) + (" .." if len(other) > 2 else "")
        return "NOTHING reads a field of that name"


# ----------------------------------------------------------------------------------- the report

def tally(rows):
    """{(table, key): {result: [entity]}}"""
    out = collections.defaultdict(lambda: collections.defaultdict(list))
    for r in rows:
        for k, v in r.get("keys", {}).items():
            out[r["table"], k][v["r"]].append(r["entity"])
    return out


def some(names, n):
    return ", ".join(names[:n]) + (f" and {len(names) - n} more" if len(names) > n else "")


def section(title, lines, note=""):
    print(f"\n== {title}: {len(lines)}")
    if note:
        print(f"   {note}")
    for x in lines:
        print("  " + x)


def total_diff(r):
    return sum(r["diff"].get(p, {}).get("n", 0) for p in PHASES)


def coverage(rows, keys, bad):
    print("== Coverage")
    all_rows = lib.tables()
    per = collections.Counter(r["table"] for r in rows)
    for t in sorted(per, key=lambda t: -per[t]):
        got = collections.Counter()
        for (table, _), res in keys.items():
            if table == t:
                for word, names in res.items():
                    got[word] += len(names)
        have = len(all_rows.get(t, []))
        tried = sum(v for k, v in got.items() if k != "skipped")
        words = ", ".join(f"{got[w]} {w}" for w in ["effective", "none", "stored", "default", "breaks"] if got[w])
        print(f"  {t}: {per[t]} of {have} entities; {tried} keys tried ({words}), {got['skipped']} skipped")
    missing = [t for t in lib.ENTITY_TABLES if t not in per]
    if missing:
        print(f"  entity tables not in this file: {', '.join(missing)}")
    why = collections.Counter()
    for r in rows:
        for v in r.get("keys", {}).values():
            if v["r"] == "skipped":
                why[v.get("why", "")] += 1
    print("  skipped keys: " + "; ".join(f"{n} {w}" for w, n in why.most_common()))
    if bad:
        print(f"  {bad} lines of the file could not be read (a run cut short?)")
    controls = [r for r in rows if r.get("control")]
    if controls:
        print(f"  {len(controls)} entities replay differently on the SAME data (the names are ignored in their keys): "
              + some([f"{r['entity']} ({r['control'][0]})" for r in controls], 5))
    failed = [r for r in rows if r.get("refused_keys")]
    if failed:
        print("  keys not tried: " + some([f"{r['entity']}: {r['refused_keys']}" for r in failed], 5))


def report(rows, bad, a):
    keys = tally(rows)
    readers = Readers()
    coverage(rows, keys, bad)
    n = a.list
    never, partly, stored, breaks = [], [], [], []
    for (t, k), res in sorted(keys.items()):
        if a.key and k != a.key:
            continue
        none, works, kept, broke = res["none"], res["effective"], res["stored"], res["breaks"]
        if none and not works and not kept:
            never.append((-len(none), f"{t}.{k}: {len(none)} tried ({some(none, n)}); {readers.of(k)}"))
        elif none:
            share = len(none) / (len(none) + len(works) + len(kept))
            partly.append((-share, f"{t}.{k}: nothing for {len(none)}, works for {len(works)} ({some(none, n)}); {readers.of(k)}"))
        if kept:
            by = next(v["by"] for r in rows for kk, v in r.get("keys", {}).items() if kk == k and r["table"] == t and v["r"] == "stored")
            stored.append((-len(kept), f"{t}.{k}: {len(kept)}, works for {len(works)} ({some(kept, n)}); e.g. {some(by, 2)}; {readers.of(k)}"))
        if broke:
            why = next(v.get("why", "") for r in rows for kk, v in r.get("keys", {}).items() if kk == k and r["table"] == t and v["r"] == "breaks")
            breaks.append((-len(broke), f"{t}.{k}: {len(broke)} ({some(broke, n)}): {why[:160]}"))
    text = lambda items: [s for _, s in sorted(items)]  # noqa: E731
    section("Keys that change nothing for any entity tried", text(never),
            "Read at a place: look there for the condition the scenario lacks. Nothing or no rule reads it: a dead field, "
            "unless the loader turns the key into fields of other names (search ffh-data for the key).")
    section("Keys that change nothing for some entities", text(partly))
    section("Keys that only change the field storing them", text(stored),
            "The value arrives in the game's state, and nothing observed answers differently for it.")
    if a.key:
        return
    refused = collections.defaultdict(list)
    for r in rows:
        if r.get("refused"):
            refused[r["refused"] if r.get("applied") else "NOT RUN: " + r["refused"]].append(f"{r['table']}/{r['entity']}")
    section("Entities the rules refuse in the constructed game", [f"{w}: {len(v)} ({some(v, n)})" for w, v in sorted(refused.items(), key=lambda x: -len(x[1]))],
            "Those marked NOT RUN have no result; the others were given to the player all the same, except spells: "
            "of a spell not cast only the prerequisites are tried.")
    empty = [f"{r['table']}/{r['entity']}: {'; '.join(r.get('how', []))}" for r in rows if r.get("applied") and r.get("diff") and not total_diff(r)]
    section("Entities whose use changes nothing", empty)
    section("Keys the game cannot run without", text(breaks), "They count as read.")


def show(r):
    print(f"{r['table']}/{r['entity']}: " + ("; ".join(r.get("how", [])) or "not used"))
    if r.get("refused"):
        print(f"  refused: {r['refused']}")
    for x in r.get("plan", []):
        print(f"  {x}")
    for p in PHASES:
        d = r.get("diff", {}).get(p)
        if d and d["n"]:
            print(f"\n{p}: {d['n']} differences with the entity")
            for x in d["lines"]:
                print("  " + x)
            if d["n"] > len(d["lines"]):
                print(f"  .. and {d['n'] - len(d['lines'])} more (--diff-lines)")
    print("\nkeys (what their removal changes)")
    for k, v in r.get("keys", {}).items():
        rest = v.get("why", "")
        if v["r"] == "effective":
            rest = f"{v['phase']}, {v['n']} differences: " + ", ".join(v["by"][:3])
        elif v["r"] == "stored":
            rest = ", ".join(v["by"][:3])
        print(f"  {k}: {v['r']}" + (f" ({rest})" if rest else ""))
    if r.get("control"):
        print("  differing between two equal replays, ignored: " + ", ".join(r["control"]))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("file", help="the output of `ffh effects`")
    p.add_argument("--table", help="only this table")
    p.add_argument("--key", help="only this key")
    p.add_argument("--entity", help="everything about one entity")
    p.add_argument("--list", type=int, default=5, metavar="N", help="entities named per line (5)")
    a = p.parse_args()
    rows, bad = load(a.file)
    if a.table:
        rows = [r for r in rows if r["table"] == a.table]
    if a.entity:
        rows = [r for r in rows if r["entity"] == a.entity]
        if not rows:
            sys.exit(f"{a.entity} is not in {a.file}")
        for r in rows:
            show(r)
        return
    if not rows:
        sys.exit("no entity to report on")
    report(rows, bad, a)


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        sys.stderr.close()
