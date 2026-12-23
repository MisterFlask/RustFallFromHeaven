#!/usr/bin/env python3
"""Fact sheets for reading every entity against itself (docs/AUDIT.md, check 1): what its data row
says, what its texts tell the player, what the client generates from the row, who else names it, and
the lines of the rules and the AI that do.

A sheet gathers the places that must agree; it judges nothing. The reader looks for two of them that
do not: a text that promises what the row lacks, a number the hook's code contradicts, an AI term for
an effect that is gone.

Usage:
  tools/audit/entity_sheets.py --bin DIR/ffh-play --out DIR [--batch 10] [--table units,spells]
  (--data-json FILE instead of --bin: a saved reply of the `data` query)

Writes DIR/NNN_<table>.md, each about --batch sheets of related entities and at most 60 KB, and
DIR/index.json: {"batches": [{file, table, bytes, entities}], "cut": {type: what was shortened}}.
Whatever a sheet leaves out it counts in place ("... 14 more").
"""
import argparse
import collections
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

LIMIT = 60_000  # bytes of a batch
SHEET = 16_000  # bytes of one sheet's code and quotes, about; the row and its own texts are whole
TEXT = 8_000  # characters of one text: only a few stories are longer
KINDS = {"units": "UnitType", "buildings": "BuildingType", "spells": "SpellType", "projects": "ProjectType",
         "techs": "TechType", "civics": "CivicType", "promotions": "PromotionType", "traits": "TraitType",
         "civilizations": "CivilizationType", "leader_heads": "LeaderHeadType", "improvements": "ImprovementType",
         "bonuses": "BonusType", "religions": "ReligionType", "specialists": "SpecialistType",
         "events": "EventType", "event_triggers": "EventTriggerType"}
# Keys of a row that say nothing about the rules, and those another part of the sheet prints.
NOISE = re.compile(r"^_|^type$|button|(^|_)art(_|$)|sound|movie|formation|advisor|asset$|^power$|advanced_start"
                   r"|diplo.*(music|intro)|flag|_color|^color|movement_sound|font|world_news")
# A leader's diplomacy tables: long, and read by the AI's diplomacy only.
LEADER_NOISE = re.compile(r"contact_|memory_|_attitude_threshold$|_attitude_probs|_rands?$|_attitude_divisor|_change_limit")
ICONS = {"PRODUCTION": "hammers", "TRADE": "routes", "GREATPEOPLE": "great person", "ANGRY_POP": "unhappy"}
HOOK_KEY = re.compile(r"^(py|python)_")


def plain(s):
    """A text without its markup, its icons as words."""
    s = s.replace("\\n", "\n").replace("[NEWLINE]", "\n").replace("[ICON_BULLET]", "\n- ").replace("[SPACE]", " ")
    s = re.sub(r"\[PARAGRAPH:\d+\]", "\n", s)
    s = re.sub(r"\[ICON_(\w+)\]", lambda m: " {" + ICONS.get(m[1], m[1].lower()) + "}", s)
    s = re.sub(r"\[[^\]\n]*\]", "", s)
    return "\n".join(x.rstrip() for x in s.split("\n") if x.strip()).strip()


def data_reply(args):
    if args.data_json:
        with open(args.data_json, encoding="utf-8") as f:
            r = json.load(f)
        return r.get("r", r)
    q = subprocess.run([args.bin, "agent", "--no-game"], input='{"k":"q","q":"data"}\n', capture_output=True,
                       text=True, encoding="utf-8", check=True)
    # (the reply holds raw U+2028 and the like: split at newlines only)
    for line in q.stdout.split("\n"):
        if line.startswith('{"id"'):
            return json.loads(line)["r"]
    sys.exit("no reply to the data query: " + q.stdout[:300] + q.stderr[:300])


class Code:
    """The lines of a crate's sources by the words of their string literals, and its functions."""

    def __init__(self, crate):
        self.files = {}
        self.at = collections.defaultdict(list)
        self.fns = collections.defaultdict(list)
        root = os.path.join(lib.REPO, "crates", crate, "src")
        for d, _, names in sorted(os.walk(root)):
            for n in sorted(names):
                if not n.endswith(".rs"):
                    continue
                path = os.path.relpath(os.path.join(d, n), lib.REPO)
                with open(os.path.join(d, n), encoding="utf-8") as f:
                    self.files[path] = lines = f.read().split("\n")
                test = n == "tests.rs"
                for i, line in enumerate(lines):
                    # (a file's unit tests are at its end)
                    test = test or line.startswith("mod tests")
                    for w in set(re.findall(r"\"[^\"]*\"|\b[A-Z][A-Z0-9]*_[A-Z0-9_]+\b", line)):
                        for x in set(re.findall(r"\w+", w)):
                            self.at[x].append((path, i, test))
                    m = re.match(r"\s*(?:pub(?:\([^)]*\))? )?(?:const )?fn (\w+)", line)
                    if m and not test:
                        self.fns[m[1]].append((path, i))

    def hits(self, word, most):
        """The lines that name `word`, the tests' only counted."""
        found = list(dict.fromkeys(self.at.get(word, [])))
        real = [(p, i) for p, i, test in found if not test]
        out = [f"{p}:{i + 1}: {self.files[p][i].strip()[:220]}" for p, i in real[:most]]
        if len(real) > most:
            out.append(f"... {len(real) - most} more")
        if len(found) > len(real):
            out.append(f"(and {len(found) - len(real)} in tests)")
        return out

    def body(self, name, near, most):
        """The source of function `name` (the one in file `near` if several)."""
        defs = sorted(self.fns.get(name, []), key=lambda d: d[0] != near)
        if not defs:
            return []
        path, i = defs[0]
        lines = self.files[path]
        end = i
        indent = len(lines[i]) - len(lines[i].lstrip())
        while end + 1 < len(lines) and not (lines[end].startswith(" " * indent + "}") and end > i):
            end += 1
        out = [f"{path}:{i + 1}"] + lines[i:min(end + 1, i + most)]
        if end + 1 > i + most:
            out.append(f"... {end + 1 - i - most} more lines")
        return out

    def hook(self, name, most):
        """The function a hook's name is dispatched to, or the lines that name it."""
        for path, i, test in self.at.get(name, []):
            m = re.search(r"\"" + name + r"\"[^=]*=>\s*(?:Some\()?([\w:]+)", self.files[path][i])
            if m and not test:
                got = self.body(m[1].split("::")[-1], path, most)
                if got:
                    return got
        return self.hits(name, 6)


class Sheets:
    def __init__(self, args):
        self.tables = lib.tables()
        self.texts = lib.texts()
        reply = data_reply(args)["tables"]
        self.shown = {t: {e["type"]: e for e in reply.get(k, [])} for t, k in KINDS.items()}
        self.core, self.ai = Code("ffh-core"), Code("ffh-ai")
        self.cut = {}
        self.named_by = collections.defaultdict(list)
        for t, rows in self.tables.items():
            for r in rows:
                ty = r.get("type")
                for key, v in r.items():
                    if key != "type" and not key.startswith("_"):
                        for s in set(self.strings(v)):
                            self.named_by[s].append((t, ty, key, v))
        # The texts by the words of their links and names, and who shows each.
        self.plain = {k: plain(v) for k, v in self.texts.items()}
        self.users = collections.defaultdict(list)
        for t in lib.ENTITY_TABLES:
            for r in self.tables[t]:
                for key, v in r.items():
                    for s in self.strings(v):
                        if s in self.texts:
                            self.users[s].append(r["type"])
        # What a player can read: a text a row names, or a concept page or hint.
        self.read = [k for k in self.texts if k in self.named_by or k.startswith(("TXT_KEY_CONCEPT_", "TXT_KEY_HINT_"))]
        self.links = collections.defaultdict(list)
        self.words = collections.defaultdict(set)
        for k in self.read:
            for ty in set(re.findall(r"\[LINK=(\w+)\]", self.texts[k])):
                self.links[ty].append(k)
            for w in set(re.findall(r"\w+", self.plain[k])):
                self.words[w].add(k)
        self.trigger = {}
        for i, r in enumerate(self.tables["event_triggers"]):
            for e in self.strings(r.get("events")):
                self.trigger.setdefault(e, i)

    @classmethod
    def strings(cls, v):
        if isinstance(v, str):
            yield v
        elif isinstance(v, dict):
            for k, x in v.items():
                yield k
                yield from cls.strings(x)
        elif isinstance(v, list):
            for x in v:
                yield from cls.strings(x)

    def name(self, table, r):
        n = self.shown.get(table, {}).get(r["type"], {}).get("name")
        return plain(n or self.texts.get(r.get("description"), "") or r["type"])

    def row(self, table, r):
        """The row's fields, without the empty ones and those that are no rule; and what was dropped."""
        out, dropped = [], []
        for k, v in r.items():
            if NOISE.search(k) or (table == "leader_heads" and LEADER_NOISE.search(k)):
                if not k.startswith("_") and k != "type":
                    dropped.append(k)
            # (an explicit 0 or false stays: a file writes one where the default is something else)
            elif v not in ("", [], {}, None) and not (v == -1 and k in ("nuke_range", "air_range", "min_area_size")):
                out.append(f"{k}: {json.dumps(v, ensure_ascii=False)}")
        return out, dropped

    def mentions(self, r, name, own, most):
        """Excerpts of other texts that link to the entity or call it by name."""
        keys = list(self.links.get(r["type"], []))
        first = re.findall(r"\w+", name)
        # (a name of one short or lowercase word finds prose, not mentions)
        if first and len(name) > 3 and name[:1].isupper():
            sets = [self.words.get(w, set()) for w in first]
            pattern = re.compile(r"\b" + re.escape(name))
            keys += sorted(k for k in set.intersection(*sets) if pattern.search(self.plain[k]))
        keys = [k for k in dict.fromkeys(keys) if k not in own]
        # The texts of rules before the stories.
        keys.sort(key=lambda k: (not k.endswith(("_STRATEGY", "_HELP")), k.endswith("_PEDIA")))
        out = []
        for k in keys[:most]:
            text = self.plain[k].replace("\n", " ")
            i = max(text.find(name), 0)
            a, b = max(0, i - 110), i + len(name) + 150
            out.append(f"{k}: {'...' if a else ''}{text[a:b]}{'...' if b < len(text) else ''}")
        if len(keys) > most:
            out.append(f"... {len(keys) - most} more texts")
        return out

    def referrers(self, ty, most):
        seen = collections.OrderedDict()
        for t, other, key, v in self.named_by.get(ty, []):
            value = v[ty] if isinstance(v, dict) and ty in v else None
            shown = "" if value in (None, True) else f"={json.dumps(value)}"
            seen.setdefault(f"{t}.{key}", []).append(f"{other}{shown}")
        out = [f"{k}: {', '.join(str(x) for x in v[:most])}{f' ... {len(v) - most} more' if len(v) > most else ''}" for k, v in seen.items()]
        return out

    def sheet(self, table, r):
        ty = r["type"]
        name = self.name(table, r)
        s = [f"## {ty}  ({name})", f"{table}, {r['_file']}"]

        def part(title, lines):
            if lines:
                s.append(f"### {title}")
                s.extend(lines)

        fields, dropped = self.row(table, r)
        part("Row", fields)
        if table == "leader_heads" and dropped:
            s.append(f"(not shown: {len(dropped)} fields of art and AI diplomacy)")
        klass = r.get("class") if table == "units" else r.get("building_class") if table == "buildings" else None
        if klass:
            rows = [c for c in self.tables["unit_classes" if table == "units" else "building_classes"] if c["type"] == klass]
            if rows:
                part(f"Its class {klass}", self.row("classes", rows[0])[0])

        # (its plain name is the title)
        own = [x for k, v in r.items() for x in self.strings(v) if x in self.texts and not (k == "description" and self.plain[x] == name)]
        lines = []
        for k in dict.fromkeys(own):
            who = [u for u in dict.fromkeys(self.users[k]) if u != ty]
            shared = f" (shared with {', '.join(who[:5])}{' ...' if len(who) > 5 else ''})" if who else ""
            text = self.plain[k]
            if len(text) > TEXT:
                self.cut[ty] = f"{k}: {len(text) - TEXT} characters"
                text = text[:TEXT] + f" ... {len(text) - TEXT} more characters"
            lines += [f"{k}{shared}:", text or "(empty)", ""]
        part("Its written texts", lines)
        if ty in self.trigger:
            t = self.tables["event_triggers"][self.trigger[ty]]
            part(f"Its trigger {t['type']}", self.row("event_triggers", t)[0] + [self.plain[x] for x in self.strings(t.get("trigger_texts")) if x in self.plain])
        missing = [x for k, v in r.items() for x in self.strings(v) if x.startswith("TXT_KEY_") and x not in self.texts]
        part("Text keys with no text", missing)

        e = self.shown.get(table, {}).get(ty, {})
        effects = plain(e.get("effects") or "")
        part("Generated help", effects.split("\n") if effects else [])
        more = plain(e.get("effects_engagement") or "")
        part("Generated help, battle", more.split("\n") if more else [])

        refs = [x for t in dict.fromkeys(filter(None, (ty, klass))) for x in self.referrers(t, 12)]
        part("Rows that name it", [x for x in refs if not re.match(r"(units|unit_classes)\.(class|default_unit)|(buildings|building_classes)\.(building_class|default_building)", x)])
        part("Other texts that mention it", self.mentions(r, name, {x for v in r.values() for x in self.strings(v)}, 8))

        # The code last: it is what is cut when a sheet is too long.
        budget = SHEET
        for title, lines in self.code(r, klass):
            size = sum(len(x) + 1 for x in lines)
            if size > budget:
                kept = []
                while lines and len(lines[0]) < budget:
                    budget -= len(lines[0]) + 1
                    kept.append(lines.pop(0))
                kept.append(f"... {len(lines)} more lines")
                self.cut[ty] = title
                lines, size = kept, budget
            budget -= size
            part(title, lines)
        return "\n".join(s) + "\n"

    def code(self, r, klass):
        hooks = collections.OrderedDict()
        for k, v in r.items():
            if HOOK_KEY.match(k) and isinstance(v, str):
                for h in re.findall(r"\b([A-Za-z_]\w+)\s*\(|^(\w+)$", v):
                    hooks.setdefault(h[0] or h[1], k)
        for h, k in hooks.items():
            yield f"Hook {h} ({k})", ["```rust"] + (self.core.hook(h, 60) or ["(no line of ffh-core names it)"]) + ["```"]
        for word in filter(None, (r["type"], klass)):
            yield f"ffh-core: {word}", self.core.hits(word, 14)
            yield f"ffh-ai: {word}", self.ai.hits(word, 14)

    def order(self, table, rows):
        """The rows with the related ones next to each other."""
        civ = {}
        for c in self.tables["civilizations"]:
            for key in ("units", "buildings"):
                for x in self.strings(c.get(key)):
                    civ.setdefault(x, c["type"])
        text = lambda r, *keys: tuple(str(r.get(k) or "") for k in keys)  # noqa: E731
        keys = {
            "units": lambda r: (civ.get(r["type"]) or str(r.get("prereq_civ") or ""), *text(r, "unit_combat", "class")),
            "buildings": lambda r: (civ.get(r["type"]) or str(r.get("prereq_civ") or ""), *text(r, "prereq_religion", "prereq_tech")),
            "spells": lambda r: text(r, "promotion_prereq1", "civilization_prereq", "religion_prereq"),
            "promotions": lambda r: (bool(r.get("training")), re.sub(r"\d+$", "", r["type"])),
            "techs": lambda r: (r["type"].startswith("TECH_CARD_"), r["_file"]),
            "improvements": lambda r: text(r, "prereq_civilization"),
            "events": lambda r: (self.trigger.get(r["type"], 1 << 20),),
        }
        return sorted(rows, key=keys[table]) if table in keys else rows


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--bin", help="the ffh-play that answers the data query")
    p.add_argument("--data-json", help="a saved reply of it")
    p.add_argument("--out", required=True)
    p.add_argument("--batch", type=int, default=10, help="sheets a file")
    p.add_argument("--table", help="only these tables, by commas")
    args = p.parse_args()
    if not args.bin and not args.data_json:
        p.error("--bin or --data-json is needed")
    tables = args.table.split(",") if args.table else lib.ENTITY_TABLES
    unknown = [t for t in tables if t not in lib.ENTITY_TABLES]
    if unknown:
        p.error(f"no entity table {', '.join(unknown)}")
    sheets = Sheets(args)
    os.makedirs(args.out, exist_ok=True)
    # (the files of an earlier run would pass for this one's)
    for f in os.listdir(args.out):
        if re.fullmatch(r"\d{3}_\w+\.md", f):
            os.remove(os.path.join(args.out, f))
    batches = []

    def write(table, held):
        name = f"{len(batches) + 1:03}_{table}.md"
        body = f"# {table}, batch {len(batches) + 1}\n\n" + "\n".join(text for _, text in held)
        with open(os.path.join(args.out, name), "w", encoding="utf-8") as f:
            f.write(body)
        batches.append({"file": name, "table": table, "bytes": len(body.encode()), "entities": [ty for ty, _ in held]})

    for table in tables:
        held, size = [], 0
        for r in sheets.order(table, sheets.tables[table]):
            text = sheets.sheet(table, r)
            n = len(text.encode())
            if held and (len(held) >= args.batch or size + n > LIMIT - 200):
                write(table, held)
                held, size = [], 0
            held.append((r["type"], text))
            size += n + 1
        if held:
            write(table, held)
    with open(os.path.join(args.out, "index.json"), "w", encoding="utf-8") as f:
        json.dump({"batches": batches, "cut": sheets.cut}, f, indent=1)
    count = sum(len(b["entities"]) for b in batches)
    want = sum(len(sheets.tables[t]) for t in tables)
    print(f"{count} of {want} entities in {len(batches)} batches, {sum(b['bytes'] for b in batches) // 1024} KB, "
          f"the largest {max(b['bytes'] for b in batches)} bytes; {len(sheets.cut)} sheets shortened (index.json, \"cut\")")


if __name__ == "__main__":
    main()
