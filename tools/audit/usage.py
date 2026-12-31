#!/usr/bin/env python3
"""Reachability, usage by civilization, and waste (docs/AUDIT.md, checks 6, 9 and 12).

  usage.py run --bin B/ffh --out DIR [--games 24] [--jobs 4] [--turns N] [--sample 5] [--first 0]
               [--decisions DIR2]    also writes the decision log of check 8 (decisions.py DIR2)
        Plays the batch with `ffh usage`: one DIR/<n>_<name>.json.gz a game. A game whose file is
        there is not played again, so a stopped batch goes on where it was. The forced
        civilizations rotate over every playable one, and the Infernals and Mercurians from the
        start in some games (in the others they come by the rules).
  usage.py report DIR [--check 6|9|12] [--civ INFERNAL] [--top 40] [--json FILE]
        The three reports from the games played. --top 0: every line. --json: everything, uncut.
  usage.py closure [NAME ..] [--top 40]
        The static half of check 6 alone, without a game: what no modelled path makes; with names,
        how each of them can be had, by civilization.

Check 6 compares what the data says can be had (a closure over the tables: from what a
civilization starts with, everything each way of getting something adds) with what players had.
Check 9 compares, per civilization, what was legal with what was chosen. Check 12 lists what was
had and did nothing.
"""
import argparse
import collections
import concurrent.futures
import glob
import gzip
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402

# The rows a civilization must have been able to choose for this many samples, over its games,
# before "never chosen" says anything.
MIN_SAMPLES = 20
# A choice open to other civilizations is singled out when they take it in this share of the
# seats that could (else the fault is not this civilization's: "chosen by nobody").
OTHERS_SHARE = 0.25

NOT_PLAYED = {"CIVILIZATION_RANDOM", "CIVILIZATION_BARBARIAN"}
TABLES = ["units", "buildings", "projects", "techs", "civics", "religions", "specialists", "builds",
          "improvements", "promotions", "spells", "events", "event_triggers"]


def short(name):
    return re.sub(r"^(CIVILIZATION|UNIT|BUILDING|SPELL|TECH|CIVIC|PROMOTION|PROJECT|IMPROVEMENT|BUILD|RELIGION|SPECIALIST|EVENTTRIGGER|EVENT|LEADER)_", "", name)


def real(x):
    return bool(x) and x != "NONE"


def names_in(v):
    """The names of a list or of a dict's true (or positive) entries."""
    if isinstance(v, dict):
        return [k for k, n in v.items() if real(k) and (n is True or (isinstance(n, (int, float)) and n > 0) or isinstance(n, (dict, list, str)))]
    if isinstance(v, list):
        return [k for k in v if isinstance(k, str) and real(k)]
    return [v] if isinstance(v, str) and real(v) else []


def names_called(v):
    """The names given to a function of the rules in the data: `spellPackUp(caster, 'UNIT_X')`."""
    return re.findall(r"'([A-Z][A-Z0-9]+_[A-Z0-9_]+)'", v) if isinstance(v, str) and "(" in v else []


# ------------------------------------------------------------------------------------------------
# The static closure.

class Closure:
    """What each civilization can get. A way is (label, groups): one of each group is needed."""

    # Requirement keys of the rows that the ways below do not read: a path that hangs on one of
    # these is shown as open. Printed with the report.
    NOT_READ = {
        "units": ["prereq_alignment", "prereq_global_counter"],
        "buildings": ["level_prereq", "cities_prereq", "requires_caster", "prereq_bonuses_needed (as 1)"],
        "spells": ["py_requirement", "caster_min_level", "feature_or_prereq1/2", "target", "world_action"],
        "projects": ["prereq_global_counter", "Python requirements"],
        "civics": ["prereq_war", "block_alignment"],
        "event_triggers": ["python_can_do", "terrains, plots and routes required"],
    }

    def __init__(self, T):
        self.T = T
        self.by = {t: {r["type"]: r for r in rows if "type" in r} for t, rows in T.items()}
        self.table_of = {}
        for t in lib.ENTITY_TABLES + ["builds"]:
            for n in self.by[t]:
                self.table_of[n] = t
        # The cards taken out of the game, and all that their files hold: nothing in it is reachable.
        self.exiled = lib.exiled_cards(T)
        files = {r["_file"] for r in T["techs"] if r["type"] in self.exiled}
        self.gone = {r["type"] for rows in T.values() for r in rows if "type" in r and r["_file"] in files}
        self.code = {n: at for n, at in self.read_code().items() if n not in self.gone}
        self.mentions = self.read_mentions()
        self.units_of_class = collections.defaultdict(list)
        for u in T["units"]:
            self.units_of_class[u["class"]].append(u["type"])
        self.combat = collections.defaultdict(list)
        for u in T["units"]:
            if real(u.get("unit_combat")):
                self.combat[u["unit_combat"]].append(u["type"])
        # The units with FFH2's promotion menu: the land fighters have careers instead
        # (`unit_uses_training`, crates/ffh-core/src/unit/training.rs).
        self.old_menu = {u["type"] for u in T["units"] if u.get("domain") != "DOMAIN_LAND"
                         or (u.get("unit_combat") == "UNITCOMBAT_ADEPT" and "PROMOTION_CHANNELING1" not in names_in(u.get("free_promotions")))}
        self.civs = [c["type"] for c in T["civilizations"] if c["type"] not in NOT_PLAYED | self.gone and names_in(c.get("leaders"))]
        self.solve()

    # ---- where names are written ----

    def read_code(self):
        """{name: [file:line]} for the types the rules name in a string, tests left out."""
        out = collections.defaultdict(list)
        root = os.path.join(lib.REPO, "crates", "ffh-core", "src")
        pat = re.compile(r'"((?:UNIT|UNITCLASS|EQUIPMENT|BUILDING|BUILDINGCLASS|TECH|CIVIC|PROMOTION|PROJECT|IMPROVEMENT|BUILD|RELIGION|SPECIALIST|SPELL|EVENT|EVENTTRIGGER|BONUS|TRAIT)_[A-Z0-9_]+)"')
        for d, _, files in sorted(os.walk(root)):
            for f in sorted(files):
                if not f.endswith(".rs") or "test" in f or "telemetry" in f or os.path.basename(d) == "save":
                    continue
                p = os.path.join(d, f)
                with open(p, encoding="utf-8") as h:
                    src = h.read()
                cut = re.search(r"#\[cfg\(test\)\]\s*(?:pub(?:\([a-z]+\))? )?mod \w+ \{", src)
                src = src[:cut.start()] if cut else src
                for i, line in enumerate(src.split("\n"), 1):
                    if line.lstrip().startswith("//"):
                        continue
                    for n in pat.findall(line):
                        out[n].append(f"{os.path.relpath(p, lib.REPO)}:{i}")
        return out

    def read_mentions(self):
        """{name: {table.key}}: the data keys that name an entity (or its class)."""
        out = collections.defaultdict(set)

        def walk(v, where, own):
            if isinstance(v, str):
                if v != own and re.match(r"^[A-Z][A-Z0-9]+_[A-Z0-9_]+$", v):
                    out[v].add(where)
                for n in names_called(v):
                    out[n].add(where)
            elif isinstance(v, dict):
                for k, x in v.items():
                    walk(k, where, own)
                    walk(x, where, own)
            elif isinstance(v, list):
                for x in v:
                    walk(x, where, own)

        for t, rows in self.T.items():
            for r in rows:
                for k, v in r.items():
                    if k not in ("type", "class", "building_class", "description", "help", "civilopedia", "strategy") and not k.startswith("_"):
                        walk(v, f"{t}.{k}", r.get("type"))
        return out

    # ---- the ways ----

    def slot_unit(self, civ, cls):
        for c, u in self.by["civilizations"][civ].get("units") or []:
            if c == cls:
                return u if real(u) else None
        u = self.by["unit_classes"].get(cls, {}).get("default_unit")
        return u if real(u) else None

    def slot_building(self, civ, cls):
        for c, b in self.by["civilizations"][civ].get("buildings") or []:
            if c == cls:
                return b if real(b) else None
        b = self.by["building_classes"].get(cls, {}).get("default_building")
        return b if real(b) else None

    def ways(self, civ):
        """{name: [(label, groups)]} for a player of `civ`."""
        T, W = self.T, collections.defaultdict(list)
        me = self.by["civilizations"][civ]
        U = {c["type"]: self.slot_unit(civ, c["type"]) for c in T["unit_classes"]}
        B = {c["type"]: self.slot_building(civ, c["type"]) for c in T["building_classes"]}

        def add(name, label, *groups):
            if real(name):
                W[name].append((label, [tuple(x for x in g if real(x)) for g in groups]))

        def unit(cls, label, *groups):
            add(U.get(cls), label, *groups)

        def one(row, *keys):
            return [(row[k],) for k in keys if real(row.get(k))]

        # What it starts with.
        W[civ].append(("the civilization", []))
        for t in names_in(me.get("free_techs")):
            add(t, "starting tech")
        for c in names_in(me.get("free_unit_classes")) + [c for s in me.get("start_squads") or [] for c in s]:
            unit(c, "starting unit")
        for c in names_in(me.get("free_building_classes")):
            add(B.get(c), "starting building")
        for c in names_in(me.get("initial_civics")):
            add(c, "starting civic")
        traits = names_in(me.get("civ_trait"))
        for l in names_in(me.get("leaders")):
            traits += names_in(self.by["leader_heads"][l].get("traits"))
        for t in traits:
            add(t, "leader's trait")
        # (The TRAIT_PERK_ traits are held by nobody: docs/ROLLED_PERKS.md.)
        for t in T["traits"]:
            for p in names_in(t.get("free_promotions")) + [p for v in (t.get("house_unit_combat_free_promotions") or {}).values() for p in names_in(v)]:
                add(p, "trait", (t["type"],))
        for k in ("unit_promotion", "default_race"):
            add(me.get(k), "every unit of the civilization")

        for r in T["units"]:
            u, cls = r["type"], r["class"]
            add(cls, "a unit of the class", (u,))
            needs = one(r, "prereq_tech", "prereq_civ", "prereq_building", "prereq_building_class", "bonus_type", "prereq_religion", "state_religion", "holy_city", "prereq_civic")
            needs += [(t,) for t in names_in(r.get("tech_types"))]
            if names_in(r.get("prereq_or_bonuses")):
                needs.append(tuple(names_in(r["prereq_or_bonuses"])))
            if U.get(cls) == u:
                if r.get("cost", 0) >= 0 and not r.get("min_level"):
                    add(u, "trained", *needs)
                for v in T["units"]:
                    if cls in names_in(v.get("unit_class_upgrades")):
                        add(u, "upgrade of " + v["type"], (v["type"],), *needs)
            for k, label in (("unit_create_from_combat", "won battles of "), ("unit_convert_from_combat", "won battles of ")):
                add(r.get(k), label + u, (u,))
            if real(r.get("capture")):
                unit(r["capture"], "captured from another player")
            for k in ("buildings", "force_buildings"):
                for b in names_in(r.get(k)):
                    add(b, "raised by " + u, (u,))
            for p in names_in(r.get("free_promotions")):
                add(p, "comes with " + u, (u,))
            add(r.get("promotion_from_combat"), "won battles of " + u, (u,))
            if real(r.get("equipment_promotion")):
                add(r["equipment_promotion"], "picked up: " + u, (u,))
                add(u, "dropped by its bearer", (r["equipment_promotion"],))
            for s in names_in(r.get("great_peoples")):
                add(s, "settled " + u, (u,))
            for b in names_in(r.get("builds")):
                add("can:" + b, "a builder", (u,))

        for r in T["buildings"]:
            b, cls = r["type"], r["building_class"]
            add(cls, "a building of the class", (b,))
            if B.get(cls) == b and r.get("cost", 0) >= 0:
                needs = one(r, "prereq_tech", "prereq_civ", "prereq_religion", "state_religion", "holy_city", "bonus", "prereq_trait")
                needs += [(c,) for k in ("prereq_building_classes", "building_class_neededs") for c in names_in(r.get(k))]
                for k in ("prereq_bonuses", "prereq_building_classes_any"):
                    if names_in(r.get(k)):
                        needs.append(tuple(names_in(r[k])))
                add(b, "built", *needs)
            if real(r.get("free_building")):
                add(B.get(r["free_building"]), "free with " + b, (b,))
            for c in names_in(r.get("free_unit_classes")):
                unit(c, "free with " + b, (b,))
            unit(r.get("great_people_unit_class"), "great person of " + b, (b,))
            for t in r.get("train_units") or []:
                add(t["unit"], "trained by " + b, (b,), *one(self.by["units"].get(t["unit"], {}), "prereq_tech"), *one(t, "bonus"))
            add(r.get("guard_unit"), "guard of " + b, (b,))
            for k in ("free_promotion", "extra_free_promotion", "rebirth_promotion", "free_promotion_choices"):
                for p in names_in(r.get(k)):
                    add(p, "given by " + b, (b,))
            for k in ("free_bonus", "free_bonus2", "free_bonus3", "free_bonus_choices"):
                for x in names_in(r.get(k)):
                    add(x, "made by " + b, (b,))
            for s in names_in(r.get("specialist_counts")) + names_in(r.get("free_specialist_counts")):
                add(s, "slot of " + b, (b,))
        # The city guards every city raises (docs/MUSTER.md).
        for r in T["units"]:
            if r.get("city_guard") and U.get(r["class"]) == r["type"]:
                add(r["type"], "city guard", *one(r, "prereq_tech", "prereq_building", "prereq_building_class"))

        for r in T["techs"]:
            t = r["type"]
            needs = [(x,) for x in names_in(r.get("and_pre_reqs"))]
            if names_in(r.get("or_pre_reqs")):
                needs.append(tuple(names_in(r["or_pre_reqs"])))
            needs += one(r, "prereq_religion")
            if real(r.get("card_suit")):
                # (A captured stronghold gives it, whatever its suit, religion or prerequisites say:
                # `team_sync_wonder`, crates/ffh-core/src/deck/mod.rs.)
                if t not in self.exiled:
                    add(t, "a stronghold's Wonder")
            elif not r.get("disable") and r.get("cost", 0) >= 0:
                add(t, "researched", *needs)
            if real(r.get("first_free_unit_class")):
                unit(r["first_free_unit_class"], "first to " + t, (t,))
        for r in T["religions"]:
            add(r["type"], "founded, or spread by another player")
            unit(r.get("free_unit_class"), "founding " + r["type"], (r["type"],))
        for r in T["civics"]:
            add(r["type"], "adopted", *one(r, "tech_prereq", "prereq_civilization", "prereq_religion"))
            for s in names_in(r.get("specialist_valids")):
                add(s, "allowed by " + r["type"], (r["type"],))
        for r in T["projects"]:
            if r.get("cost", 0) >= 0:
                add(r["type"], "made", *one(r, "tech_prereq", "prereq_civilization", "anyone_prereq_project"))
        for r in T["specialists"]:
            unit(r.get("great_people_unit_class"), "great person of " + r["type"], (r["type"],))
        add("SPECIALIST_CITIZEN", "a citizen without a job")
        for r in T["builds"]:
            needs = one(r, "prereq_tech")
            add("can:" + r["type"], "a builder of " + str(r.get("same_builders_as")), *([("can:" + r["same_builders_as"],)] if real(r.get("same_builders_as")) else [("nobody",)]))
            add(r["type"], "a builder", ("can:" + r["type"],), *needs)
            if real(r.get("improvement_type")):
                own = self.by["improvements"].get(r["improvement_type"], {})
                add(r["improvement_type"], "built by " + r["type"], (r["type"],), *one(own, "prereq_civilization"))
        for r in T["improvements"]:
            i = r["type"]
            if r.get("goody") or r.get("unique") or r.get("appearance_probability") or r.get("tiles_per_goody"):
                add(i, "on the map from the start")
            add(r.get("improvement_upgrade"), "grown from " + i, (i,))
            add(r.get("improvement_pillage"), "what is left of " + i, (i,))
            add(r.get("bonus_convert"), "made by " + i, (i,))
        for r in T["bonuses"]:
            if any(r.get(k) for k in ("terrain_booleans", "feature_terrain_booleans", "feature_booleans", "const_appearance")):
                add(r["type"], "on the map from the start")
            for p in names_in(r.get("free_promotion")):
                add(p, "the resource " + r["type"], (r["type"],))

        for r in T["promotions"]:
            p = r["type"]
            holders = [u for c in names_in(r.get("unit_combats")) for u in self.combat[c]]
            holders += [u for c in names_in(r.get("unit_classes")) for u in self.units_of_class[c]]
            career, card = real(r.get("training")), (r.get("tech_prereq") or "").startswith("TECH_CARD_")
            if not career and not card:
                holders = [u for u in holders if u in self.old_menu]
            if career and not holders:
                # (A Chaos mutation has no unit class: the rules grant it.)
                add(p, "granted mutation", ("PROMOTION_CHAOS1", "PROMOTION_MUTATED"))
            elif career:
                rank = self.by["promotions"].get(r.get("sphere"), {})
                add(p, "career", tuple(holders), *one(rank, "bonus_prereq"))
            elif r.get("min_level", 0) != -1 and not r.get("equipment") and holders:
                needs = one(r, "tech_prereq", "bonus_prereq", "state_religion_prereq", "promotion_prereq")
                needs += [(x,) for x in names_in(r.get("promotion_prereq_and"))]
                alt = [r[k] for k in ("promotion_prereq_or1", "promotion_prereq_or2", "promotion_prereq_or3") if real(r.get(k))]
                add(p, "learned from a card" if card else "learned", tuple(holders), *needs, *([tuple(alt)] if alt else []))
            for k, label in (("promotion_next_level", "next step of "), ("promotion_combat_apply", "given in battle by "), ("promotion_random_apply", "given at random by ")):
                add(r.get(k), label + p, (p,))
            for k in ("battle_spell", "strike_spell"):
                add(r.get(k), "a battle action of " + p, (p,))
        for r in T["spells"]:
            s = r["type"]
            needs = one(r, "unit_prereq", "unit_class_prereq", "unit_in_stack_prereq", "promotion_prereq1", "promotion_prereq2", "promotion_in_stack_prereq", "tech_prereq",
                        "building_prereq", "building_class_owned_prereq", "religion_prereq", "state_religion_prereq", "improvement_prereq", "civilization_prereq", "ritual_charge")
            if real(r.get("unit_combat_prereq")):
                needs.append(tuple(self.combat[r["unit_combat_prereq"]]) or ("nobody",))
            if not r.get("taught_only") and not r.get("wonder_only"):
                add(s, "cast", *needs)
            for x in names_in(r.get("battle_wonder")):
                add(x, "an outcome of " + s, (s,))
            for k in ("create_unit_type", "convert_unit_type", "create_building_type", "create_improvement_type", "spread_religion", "add_promotion_type1", "add_promotion_type2", "create_unit_promotion"):
                add(r.get(k), "cast " + s, (s,))
            for x in names_called(r.get("py_result")):
                add(U.get(x) or B.get(x) or x, "the script of " + s, (s,))
        for r in T["units"]:
            for s in names_in(r.get("battle_spell")):
                add(s, "a battle action of " + r["type"], (r["type"],))

        # Events. No random events (docs/PORTING.md): a weighted trigger never fires by itself.
        for r in T["event_triggers"]:
            t = r["type"]
            if r.get("weight") == -1 and not r.get("prereq_global_counter"):
                needs = [(x,) for x in names_in(r.get("and_pre_reqs"))] + one(r, "civic", "prereq_trait")
                for k in ("or_pre_reqs", "units_required", "buildings_required", "prereq_events", "religions_required"):
                    if names_in(r.get(k)):
                        needs.append(tuple(names_in(r[k])))
                add(t, "fires by itself", *needs)
            for e in names_in(r.get("events")):
                own = self.by["events"].get(e, {})
                add(e, "a choice of " + t, (t,), *one(own, "prereq_civilization", "prereq_tech", "prereq_religion", "prereq_bonus"))
        for r in T["events"]:
            e = r["type"]
            for x in names_in(r.get("additional_events")):
                add(x, "follows " + e, (e,))
            if r.get("num_free_units", 0) > 0:
                unit(r.get("unit_class"), "event " + e, (e,))
            if r.get("building_change", 0) > 0:
                add(B.get(r.get("building_class")), "event " + e, (e,))
            for k in ("unit_promotion", "improvement_type", "bonus_gift"):
                add(r.get(k), "event " + e, (e,))
            for p in list((r.get("unit_class_promotions") or {}).values()) + list((r.get("unit_combat_promotions") or {}).values()):
                for x in names_in(p):
                    add(x, "event " + e, (e,))
            if r.get("bonus_change", 0) > 0:
                add(r.get("bonus_type"), "event " + e, (e,))
            for s in names_in(r.get("free_specialist_counts")):
                add(s, "event " + e, (e,))
        for r in T["goodies"]:
            unit(r.get("unit_class"), "goody " + r["type"])
        for r in T["votes"]:
            unit(r.get("free_unit_class"), "council vote " + r["type"])
        return W

    @staticmethod
    def grow(ways, have):
        """Adds to `have` ({name: label}) all that its contents lead to."""
        todo = {n: w for n, w in ways.items() if n not in have}
        moved = True
        while moved:
            moved = False
            for n in list(todo):
                for label, groups in todo[n]:
                    if all(any(x in have for x in g) for g in groups):
                        have[n] = label
                        del todo[n]
                        moved = True
                        break
        return have

    def solve(self):
        W = {c: self.ways(c) for c in self.civs}
        self.W = W
        # What trade and capture share: a resource anybody has.
        shared = {}
        self.by_civ = {}
        for _ in range(2):
            for c in self.civs:
                have = self.grow(W[c], dict(shared))
                self.by_civ[c] = have
            for c in self.civs:
                for n, label in self.by_civ[c].items():
                    if n.startswith("BONUS_"):
                        shared.setdefault(n, "traded, or " + label)
        self.civs_of = collections.defaultdict(list)
        for c in self.civs:
            for n in self.by_civ[c]:
                self.civs_of[n].append(c)
        # Every way of every civilization together: a captured city builds as its founders do.
        self.mixed = {}
        union = collections.defaultdict(list)
        for c in self.civs:
            for n, w in W[c].items():
                union[n] += w
        self.mixed = self.grow(union, dict(shared))
        # And with everything the rules' code names taken as given.
        coded = {n: "named in the rules' code" for n in self.code}
        for c in [n for n in self.code if n.startswith(("UNITCLASS_", "BUILDINGCLASS_"))]:
            for civ in self.civs:
                x = self.slot_unit(civ, c) if c.startswith("UNIT") else self.slot_building(civ, c)
                if x:
                    coded.setdefault(x, f"its class {c} is named in the rules' code")
        self.hooked = self.grow(union, dict(shared, **coded))
        # What only barbarians, lairs and neutral dens have.
        barb = {}
        by = self.by
        for c in by["unit_classes"]:
            u = self.slot_unit("CIVILIZATION_BARBARIAN", c)
            if u and by["units"][u].get("cost", 0) >= 0 and not by["units"][u].get("min_level"):
                barb[u] = "trained by barbarians"
        for t, k in (("improvements", "spawn_unit_type"), ("improvements", "den_guards")):
            for r in self.T[t]:
                for u in names_in(r.get(k)):
                    barb[u] = f"spawned by {r['type']}"
        for r in self.T["goodies"]:
            u = self.slot_unit("CIVILIZATION_BARBARIAN", r["barbarian_class"]) if real(r.get("barbarian_class")) else None
            if u:
                barb.setdefault(u, "let loose by " + r["type"])
        for r in self.T["units"]:
            if r.get("animal"):
                barb.setdefault(r["type"], "an animal")
        self.barbarian = barb

    def kind(self, name):
        """(class, detail) of an entity's way to a player: open, mixed, code, barbarian, none."""
        if name in self.civs_of:
            civs = self.civs_of[name]
            return "open", self.by_civ[civs[0]][name] + ("" if len(civs) == len(self.civs) else f" [{', '.join(short(c) for c in civs[:6])}{', ..' if len(civs) > 6 else ''}]")
        if name in self.mixed:
            return "mixed", self.mixed[name]
        if name in self.gone:
            return "none", "its card is taken out of the game (docs/EXILED_CARDS.md)"
        if name in self.barbarian:
            return "barbarian", self.barbarian[name]
        if name in self.hooked:
            where = self.code.get(name) or self.code.get(self.class_of(name)) or []
            old = " only in the code of the random events," if where and all("random_events" in w for w in where) else ""
            return "code", self.hooked[name] + (f" ({old} {where[0]}{' ..' if len(where) > 1 else ''})".replace("( ", "(") if where else "")
        return "none", self.missing(name)

    def class_of(self, name):
        t = self.table_of.get(name)
        r = self.by.get(t, {}).get(name, {})
        return r.get("class") if t == "units" else r.get("building_class") if t == "buildings" else None

    def missing(self, name, seen=()):
        """Why no way is open: what its nearest way lacks, down to what has no way at all."""
        lacks = collections.Counter()
        for c in self.civs:
            for label, groups in self.W[c].get(name, []):
                lack = tuple(g[0] if g else "nobody" for g in groups if not any(x in self.hooked for x in g))
                lacks[(label, lack)] += 1
        if lacks:
            (label, lack), _ = min(lacks.items(), key=lambda x: (len(x[0][1]), -x[1], x[0]))
            deeper = [x for x in lack if x not in seen and x in self.table_of]
            down = f" <- {self.missing(deeper[0], (*seen, name))}" if deeper and len(seen) < 5 else ""
            return f"{label}, needs {', '.join(lack)}{down}"
        own = self.by["units"].get(name, {})
        if own.get("cost", 0) >= 0 and own.get("min_level"):
            return f"no city trains it (min_level {own['min_level']}: only an upgrade), and no unit upgrades to it"
        where = sorted(self.mentions.get(name, set()) | self.mentions.get(self.class_of(name), set()))
        return "no way in the data" + (f"; named by {', '.join(where[:5])}" if where else "; nothing names it")

    def retired(self, name, seen=()):
        """An event or trigger the rules no longer fire: FFH2's random events (a weighted trigger)
        with all that follows from them, and the counter's (the Armageddon deck plays those)."""
        t = self.table_of.get(name)
        if name in seen:
            return True
        seen = (*seen, name)
        if t == "event_triggers":
            r = self.by[t][name]
            before = names_in(r.get("prereq_events"))
            return r.get("weight", 0) != -1 or r.get("prereq_global_counter", 0) > 0 or bool(before) and all(self.retired(e, seen) for e in before)
        if t == "events":
            return all(self.retired(r["type"], seen) for r in self.T["event_triggers"] if name in names_in(r.get("events")))
        return False


# ------------------------------------------------------------------------------------------------
# The batch.

def plan(T, games, turns, first):
    """[(name, args)]: the sizes and the forced civilizations rotate, the seeds count up."""
    civs = [c["type"] for c in T["civilizations"] if c.get("playable") and c["type"] not in NOT_PLAYED]
    shapes = [("WORLDSIZE_SMALL", 6, 350), ("WORLDSIZE_STANDARD", 8, 350), ("WORLDSIZE_TINY", 4, 400)]
    out, at = [], 0
    for n in range(first + games):
        size, seats, long = shapes[n % len(shapes)]
        forced = []
        # (Infernals and Mercurians from the start: more turns of them than their late arrival gives.)
        if n % 4 == 1:
            forced.append("CIVILIZATION_INFERNAL")
        if n % 8 == 3:
            forced.append("CIVILIZATION_MERCURIANS")
        while len(forced) < 4:
            forced.append(civs[at % len(civs)])
            at += 1
        args = ["--seed", str(1000 + n), "--size", size, "--civs", str(seats), "--turns", str(turns or long)]
        for c in forced:
            args += ["--civ", c]
        out.append((f"{n:03d}_{short(size.replace('WORLDSIZE_', '')).lower()}_{'-'.join(short(c).lower() for c in forced)}", args))
    return out[first:]


def run(a):
    if not os.path.exists(a.bin):
        sys.exit(f"usage.py: no such program: {a.bin}")
    os.makedirs(a.out, exist_ok=True)
    if a.decisions:
        os.makedirs(a.decisions, exist_ok=True)
    slot = os.path.join(lib.REPO, "tools", "agents", "slot.sh")

    def play(job):
        name, args = job
        path = os.path.join(a.out, name + ".json.gz")
        if os.path.exists(path):
            return name, "kept", ""
        tmp = os.path.join(a.out, f"{name}.{os.getpid()}.tmp")
        cmd = [slot, "-q", os.path.abspath(a.bin), "usage", *args, "--sample", str(a.sample), "--out", tmp]
        env = dict(os.environ)
        if a.decisions:
            env["FFH_DECISIONS_FILE"] = os.path.join(os.path.abspath(a.decisions), name + ".json")
        r = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, env=env)
        try:
            with open(tmp, encoding="utf-8") as f:
                g = json.load(f)
        except (OSError, ValueError) as e:
            tail = "\n".join(r.stderr.strip().split("\n")[-5:])
            return name, "FAILED", f"exit {r.returncode}: {e}\n{tail}\n  {' '.join(cmd)}"
        finally:
            if os.path.exists(tmp):
                with open(tmp, "rb") as f:
                    text = f.read()
                os.remove(tmp)
        if r.returncode != 0:
            return name, "FAILED", f"exit {r.returncode}"
        with gzip.open(path + ".part", "wb") as f:
            f.write(text)
        os.replace(path + ".part", path)
        over = 100 * g["usage_ms"] // max(1, g["play_ms"])
        return name, "played", f"{g['turns']} turns, {g['play_ms'] // 1000} s of play, record +{over}%, {len(text) // 1024} KB, checksum {g['checksum']}"

    jobs = plan(lib.tables(), a.games, a.turns, a.first)
    failed = 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        done = [pool.submit(play, j) for j in jobs]
        for i, f in enumerate(concurrent.futures.as_completed(done), 1):
            name, state, note = f.result()
            failed += state == "FAILED"
            print(f"[{i}/{len(jobs)}] {name}: {state} {note}", flush=True)
    if failed:
        sys.exit(f"usage.py: {failed} games failed")


# ------------------------------------------------------------------------------------------------
# Reading the games.

class Seat:
    def __init__(self, game, p, d, tel):
        self.game, self.p, self.d, self.tel = game, p, d, tel
        self.civ = d["civ"]
        self.samples = d["samples"]
        self.sample = game["sample"]

    def rows(self, table):
        return self.d.get(table, {})


def had(row):
    return bool(row.get("had") or row.get("got"))


# The telemetry's counts of what a player made itself.
MADE = {"units": ("built_unit", "upgrade_to"), "buildings": ("built_building",), "projects": ("built_project",), "builds": ("build",)}


def made(seat, table):
    """The names of a table's entities the player made itself."""
    counts = seat.tel.get("counts", {})
    return {n for k in MADE[table] for n in counts.get(k, {})}


def chose(seat, table, name, row):
    """Whether the player took it, for a civilization's own content. What it makes counts when made:
    a building that came with a captured city is no choice, unless the player could never have made
    it (the Infernals' Manes are only ever given)."""
    return took_itself(seat, table, name, row) or had(row) and not row.get("legal")


def took_itself(seat, table, name, row):
    """Whether the player took it by its own choice: what it makes only when made. A gift (the free
    disciple of a religion's tech) is no choice of a seat that could not make it."""
    if table in MADE and "counts" in seat.tel:
        return name in made(seat, table)
    return had(row)


def bound_summon(r, units):
    """Whether spell row `r` is a bound summon, called into its caster's battles and never cast on
    the map: `spell_summons_in_battle` (crates/ffh-data/src/lib.rs) on the data rows."""
    u = units.get(r.get("create_unit_type"))
    if not u or r.get("permanent_unit_create") or u.get("suicide") or not u.get("stats"):
        return False
    might = max(u["stats"].get("attack", 0), u["stats"].get("defense", 0)) + sum((u.get("damage_type_attacks") or {}).values())
    return u.get("domain") in ("DOMAIN_LAND", "DOMAIN_IMMOBILE") and might > 0


def bound_unit(C, name):
    """Whether bound summons are the only way to unit `name`: it is then only ever in battles. One
    that the rules' code names can also be given on the map (Sanctify's Einherjar, a lair's)."""
    if name in C.code:
        return False
    ways = {label for w in C.W.values() for label, _ in w.get(name, [])}
    spells = [C.by["spells"].get(label[5:]) if label.startswith("cast ") else None for label in ways]
    return bool(spells) and all(s and bound_summon(s, C.by["units"]) for s in spells)


def reasons(row, samples):
    """{reason: samples} that refused it."""
    if "why" in row:
        return collections.Counter(row["why"])
    now = row.get("now")
    if now and now != "have":
        return collections.Counter({now: max(1, samples - row.get("legal", [0])[0])})
    return collections.Counter()


def load(d):
    games = []
    for p in sorted(glob.glob(os.path.join(d, "*.json.gz")) + glob.glob(os.path.join(d, "*.json"))):
        with (gzip.open if p.endswith(".gz") else open)(p, "rt", encoding="utf-8") as f:
            g = json.load(f)
        g["name"] = os.path.basename(p).split(".json")[0]
        games.append(g)
    if not games:
        sys.exit(f"usage.py: no games in {d}")
    seats = [Seat(g, p, s, g["telemetry"].get(p, {})) for g in games for p, s in g["players"].items()]
    return games, seats


class Out:
    """Prints the report, each list cut at `top` lines with the count left out; keeps it whole."""

    def __init__(self, top):
        self.top, self.all, self.cur = top, {}, None

    def head(self, title, note=""):
        print(f"\n## {title}")
        if note:
            print(note)
        self.cur = title

    def rows(self, title, header, rows, note=""):
        rows = list(rows)
        print(f"\n### {title}: {len(rows)}")
        if note:
            print(note)
        self.all[f"{self.cur} / {title}"] = [dict(zip(header, r)) for r in rows]
        if not rows:
            return
        cut = rows if self.top == 0 else rows[:self.top]
        cells = [[str(x) for x in r] for r in [header] + cut]
        wide = [max(len(r[i]) for r in cells) for i in range(len(header) - 1)]
        for r in cells:
            print("  " + "  ".join(x.ljust(w) for x, w in zip(r, wide)) + ("  " if wide else "") + r[-1])
        if len(cut) < len(rows):
            print(f"  ({len(rows) - len(cut)} more: --top 0 or --json)")


# ------------------------------------------------------------------------------------------------
# Check 6.

def obtained(seats):
    """{name: seats that had it}, and the names of the entities the games have a record for."""
    got = collections.Counter()
    for s in seats:
        for t in ("units", "buildings", "projects", "techs", "civics", "religions", "specialists", "builds", "improvements", "promotions"):
            for n, r in s.rows(t).items():
                if had(r) or t == "builds" and n in made(s, t):
                    got[n] += 1
        for n, r in s.tel.get("spells", {}).items():
            if r.get("casts"):
                got[n] += 1
        for t in ("events", "triggers"):
            got.update(s.rows(t).keys())
    return got


def check6(T, C, games, seats, out):
    out.head("Check 6: what nobody ever had",
             "Static path: a closure over the data from what each civilization starts with. Played: units that joined,\n"
             "buildings stood, projects made, techs, civics, religions held, promotions had, spells cast, events seen.")
    got = obtained(seats)
    seat_civs = collections.Counter(s.civ for s in seats)
    none, code, never, gaps = [], [], [], []
    retired, battle, scenario, barb, unseen_civ, exiled = [], [], [], [], [], []
    for t in TABLES:
        for r in T[t]:
            n = r["type"]
            kind, how = C.kind(n)
            if n in got:
                if kind == "none":
                    gaps.append((t, n, got[n], how))
                continue
            if n in C.gone:
                exiled.append(n)
            elif t in ("events", "event_triggers") and (n.startswith(("EVENT_WB_", "EVENTTRIGGER_WB_"))):
                scenario.append(n)
            elif C.retired(n) and kind in ("none", "code") and n not in C.code:
                retired.append(n)
            elif t == "spells" and (r.get("battle_only") or r.get("aura") or r.get("wonder_only") or r.get("graphical_only") or bound_summon(r, C.by["units"])) and kind != "none":
                battle.append(n)
            elif t == "units" and kind != "none" and bound_unit(C, n):
                battle.append(n)
            elif kind == "none":
                none.append((t, n, how))
            elif kind == "barbarian":
                barb.append(n)
            elif kind == "code":
                code.append((t, n, how))
            else:
                civs = C.civs_of.get(n) or C.civs
                seen = sum(seat_civs[c] for c in civs)
                if seen == 0:
                    unseen_civ.append((t, n, ", ".join(short(c) for c in civs)))
                    continue
                why, legal = collections.Counter(), 0
                for s in seats:
                    if s.civ not in civs:
                        continue
                    row = s.rows(t).get(n)
                    if t == "spells":
                        row = s.tel.get("spells", {}).get(n)
                        why["castable, not cast" if row and row.get("castable") else "known, never castable" if row and row.get("known") else "no unit knew it"] += 1
                        continue
                    if row is None:
                        why["no slot of its own, or no cost"] += 1
                        continue
                    legal += row.get("legal", [0])[0]
                    why.update(reasons(row, s.samples))
                top = ", ".join(f"{w} x{k}" for w, k in why.most_common(3))
                never.append((t, n, seen, legal, ("only with another civilization's city: " if kind == "mixed" else "") + how, top))
    never.sort(key=lambda x: (-x[3], x[0], -x[2], x[1]))
    out.rows("No path, never had", ["table", "entity", "why"], none, "Nothing in the data or in the rules' code leads to it.")
    out.rows("Only the rules' code names it, never had", ["table", "entity", "where"], code, "A path if that code gives it (read the place), else dead.")
    out.rows("A path exists, never had", ["table", "entity", "seats", "legal samples", "path", "refused by"], never,
             "Seats: players of a civilization with the path. Legal samples > 0: it was on offer (check 9).")
    out.rows("Path only for civilizations not in the batch", ["table", "entity", "civs"], unseen_civ, "Not judged: play more games.")
    out.rows("Had, though the closure finds no path", ["table", "entity", "seats", "what the closure says"], gaps, "Gaps of this check's own model, not of the game.")
    print(f"\nNot listed: {len(retired)} events and triggers the rules no longer fire (random events and the counter's: docs/PORTING.md); "
          f"{len(scenario)} of scenarios; {len(battle)} battle, aura and outcome spells, bound summons and their units (only inside battles: the telemetry does not count them); "
          f"{len(exiled)} entries of the {len(C.exiled)} cards taken out of the game (docs/EXILED_CARDS.md); "
          f"{len(barb)} units only barbarians, lairs and animals have ({', '.join(short(u) for u in barb)}).")
    out.all["Check 6 / not listed"] = {"retired": retired, "scenario": scenario, "barbarian": barb, "battle spells": battle, "exiled cards": exiled}
    static(C, out)


def static(C, out):
    print("\nRequirements the closure does not read (a path that hangs on one counts as open): "
          + "; ".join(f"{t}: {', '.join(k)}" for t, k in C.NOT_READ.items()) + ".")


# ------------------------------------------------------------------------------------------------
# Check 9.

# Refusals that do not show that the player had the tech: the rules can give them before they ask for
# it (`player_train_refusal`, `city_construct_refusal`, `city_create_refusal`).
BEFORE_TECH = {"prereq", "no_city", "no record", "not_made", "outpost", "onecitychallenge", "espionage", "barbarian"}


def past_tech(table, why):
    """Whether refusal `why` shows that the player had the entity's tech: a gate asked after it."""
    if why.startswith("tech:") or why in BEFORE_TECH:
        return False
    if table == "projects":
        return why != "civ" and not why.startswith("counter:")
    # (A tech's own refusals come before its prerequisites are asked.)
    return table != "techs"


def judge(table, rows):
    """(class, detail) of an entity that some players of a civilization never had, from their rows
    [(seat, row)]."""
    legal = sum(r.get("legal", [0])[0] for _, r in rows)
    why = collections.Counter()
    for s, r in rows:
        why.update(reasons(r, s.samples))
    if legal == 0:
        top, _ = why.most_common(1)[0] if why else ("no record", 0)
        if top.startswith("tech:") or top == "prereq":
            # The turns before a tech outnumber those after it: the most common refusal alone does
            # not say that no seat had it.
            later, past = collections.Counter(), 0
            for s, r in rows:
                gates = {w: n for w, n in reasons(r, s.samples).items() if past_tech(table, w)}
                past += bool(gates)
                later.update(gates)
            if past:
                return "never legal", f"{later.most_common(1)[0][0]}; past the tech in {past} of {len(rows)} seats ({top})"
            return "tech never reached", top
        return "never legal", ", ".join(w for w, _ in why.most_common(2)) or top
    x = [r["x"] for _, r in rows if r.get("x")]
    if table == "civics" and x:
        n, ours, held, more = (sum(v[i] for v in x) for i in range(4))
        d = f"worth {ours // max(1, n)}, the adopted one {held // max(1, n)}, worth more in {more} of {n} samples"
        return ("legal, no value" if ours <= 0 else "outbid" if more * 2 < n else "worth more, not adopted"), d
    if table == "buildings" and x:
        n, v, top = sum(v[0] for v in x), sum(v[1] for v in x), max(v[2] for v in x)
        return ("legal, no value" if top <= 0 else "outbid"), f"worth {v // max(1, n)} on average, at most {top}"
    if table == "techs":
        n = sum(v[0] for v in x)
        return ("begun, not finished" if n else "legal, never researched"), f"researched in {n} samples"
    return "legal, not chosen", ""


def own_content(T, C, civ):
    """The civilization's own: [(table, name, tag)]."""
    row = C.by["civilizations"][civ]
    out = []
    hero = names_in(row.get("hero"))
    for cls, u in row.get("units") or []:
        if real(u) and u != C.by["unit_classes"].get(cls, {}).get("default_unit"):
            out.append(("units", u, "hero" if u in hero else "unit"))
    listed = {n for _, n, _ in out}
    out += [("units", u, "hero") for u in hero if u not in listed]
    for cls, b in row.get("buildings") or []:
        if real(b) and b != C.by["building_classes"].get(cls, {}).get("default_building"):
            out.append(("buildings", b, "building"))
    listed = {n for _, n, _ in out}
    for t, key in (("units", "prereq_civ"), ("buildings", "prereq_civ"), ("projects", "prereq_civilization"), ("civics", "prereq_civilization"), ("spells", "civilization_prereq")):
        for r in T[t]:
            if r.get(key) == civ and r["type"] not in listed:
                tag = ("world spell" if r.get("global") else "spell") if t == "spells" else t[:-1]
                out.append((t, r["type"], tag))
    return out


def check9(T, C, games, seats, out, only):
    out.head("Check 9: what each civilization could choose and did",
             f"A sample is {games[0]['sample']} turns. Legal: a city could make it, the player could adopt or research it.")
    by_civ = collections.defaultdict(list)
    for s in seats:
        by_civ[s.civ].append(s)
    civs = [c for c in C.by["civilizations"] if by_civ.get(c) and (not only or only in c)]
    # (table, name) -> civ -> [(seat, row)]
    rows = collections.defaultdict(lambda: collections.defaultdict(list))
    for s in seats:
        for t in ("units", "buildings", "projects", "techs", "civics", "religions", "specialists", "builds"):
            for n, r in s.rows(t).items():
                rows[(t, n)][s.civ].append((s, r))
    own = []
    for c in civs:
        for t, n, tag in own_content(T, C, c):
            ss = by_civ[c]
            if t == "spells":
                # (Cast inside battles only, which the telemetry does not count.)
                if C.by["spells"][n].get("battle_only") or bound_summon(C.by["spells"][n], C.by["units"]):
                    continue
                tel = [s.tel.get("spells", {}).get(n, {}) for s in ss]
                k = {f: sum(x.get(f, 0) or 0 for x in tel) for f in ("casts", "turns_castable", "turns_known")}
                state = "" if k["casts"] else "castable, never cast" if k["turns_castable"] else "known, never castable" if k["turns_known"] else "never known"
                detail = "" if k["casts"] else C.kind(n)[1] if not k["turns_known"] else ""
                own.append((short(c), tag, n, len(ss), sum(bool(x.get("casts")) for x in tel), k["turns_castable"], state or "chosen", detail))
                continue
            have = rows[(t, n)].get(c, [])
            took = sum(chose(s, t, n, r) for s, r in have)
            other = sum(had(r) for _, r in have) - took
            legal = sum(r.get("legal", [0])[0] for _, r in have)
            state, detail = ("chosen", "") if took else judge(t, have) if have else ("never legal", C.kind(n)[1])
            if other > 0 and not took:
                detail = f"{detail}{', ' if detail else ''}had by {other} seats another way (captured, given)"
            own.append((short(c), tag, n, len(ss), took, legal * seats[0].sample, state, detail))
    head = ["civ", "what", "entity", "seats", "seats that chose it", "turns legal", "state", "detail"]
    own.sort(key=lambda r: (r[6] == "chosen", r[0], -r[5], r[2]))
    out.rows("The civilizations' own content", head, own, "Never chosen first.")

    single, nobody, classes = [], [], collections.Counter()
    for (t, n), cs in rows.items():
        takers = {c: (sum(took_itself(s, t, n, r) for s, r in rs), sum(bool(r.get("legal") or took_itself(s, t, n, r)) for s, r in rs)) for c, rs in cs.items()}
        taken = sum(a for a, _ in takers.values())
        legal_all = sum(r.get("legal", [0])[0] for rs in cs.values() for _, r in rs)
        if taken == 0:
            # (A palace comes free with the first city.)
            if legal_all >= MIN_SAMPLES and not n.startswith("BUILDING_PALACE"):
                every = [x for rs in cs.values() for x in rs]
                state, detail = judge(t, every)
                nobody.append((t, n, sum(b for _, b in takers.values()), legal_all * seats[0].sample, state, detail))
            continue
        for c, rs in cs.items():
            if c not in civs or takers[c][0]:
                continue
            legal = sum(r.get("legal", [0])[0] for _, r in rs)
            state, detail = judge(t, rs)
            classes[state] += 1
            if legal < MIN_SAMPLES:
                continue
            a = sum(x for k, (x, _) in takers.items() if k != c)
            b = sum(y for k, (_, y) in takers.items() if k != c)
            # (A civic the AI holds worthless for this civilization alone is told whatever the share.)
            if b and (a / b >= OTHERS_SHARE or t == "civics" and state == "legal, no value"):
                single.append((short(c), t, n, len(rs), legal * seats[0].sample, f"{a} of {b}", state, detail))
    order = {"legal, no value": 0, "worth more, not adopted": 1, "outbid": 2}
    single.sort(key=lambda r: (r[1] != "civics", order.get(r[6], 3), -r[4]))
    out.rows("Never chosen by a civilization, though long legal and chosen by others",
             ["civ", "table", "entity", "seats", "turns legal", "others that could and did", "state", "detail"], single,
             f"At least {MIN_SAMPLES} samples legal; at least {OTHERS_SHARE:.0%} of the other civilizations' seats that could, did (a civic without value to the AI: any).")
    nobody.sort(key=lambda r: (order.get(r[4], 3), -r[3]))
    if not only:
        out.rows("Long legal, chosen by nobody", ["table", "entity", "seats", "turns legal", "state", "detail"], nobody)
    print("\nPairs of a civilization and an entity others had, by why this one never did: "
          + (", ".join(f"{k} {n}" for k, n in classes.most_common()) or "none")
          + f". Of them, those legal for fewer than {MIN_SAMPLES} samples, or that few others choose, are only counted here.")
    known = rows[("civics", "CIVIC_GUILDS")].get("CIVILIZATION_INFERNAL", [])
    print("Known case, Infernals and Guilds: " + (
        f"{sum(had(r) for _, r in known)} of {len(known)} seats adopted it; " + (" ".join(judge("civics", known)) if not any(had(r) for _, r in known) else "")
        if known else "no Infernals in the batch."))
    seen = ", ".join(f"{short(c)} {len(v)}" for c, v in sorted(by_civ.items()))
    unseen = [short(c) for c in C.civs if c not in by_civ]
    print(f"Seats by civilization: {seen}. Never seen: {', '.join(unseen) or 'none'}.")
    out.all["Check 9 / classes"] = dict(classes)


# ------------------------------------------------------------------------------------------------
# Check 12.

# The keys of a building's row whose effect the rules read from the row when it is used, so that
# taking the building away moves no stored number.
ON_DEMAND = """train_units free_promotion_choices free_promotion_pick rebirth_promotion rebirth_range free_unit_turns
free_unit_classes guard_unit guard_muster_change guard_ranged_resist legion_cost_percent doom_sight reveals_sites
global_counter_commerces defender_defense naval_capture_percent border_stops_enemies blocks_enemy_ships lifeboat
conquest_keeps_all apply_free_promotion_on_move never_lost_damage pre_battle_damage last_stand_damage hold_melee_passes
hide_invisible see_invisible global_religion_commerce state_religion_commerces golden_age global_population_change
free_techs remove_promotion equipment nuke_immune""".split()
# Spell data whose effect the telemetry's result line does not hold.
UNSEEN_EFFECTS = ["create_building_type", "create_improvement_type", "create_feature_type", "convert_unit_type", "spread_religion", "py_result",
                  "remove_promotion_type1", "dispel", "immobile_turns", "change_population"]
# A tech's row: keys that are no effect.
TECH_BOOKS = set("type description civilopedia advisor cost advanced_start_cost asset power goody_tech flavors button ai_trade_modifier ai_weight or_pre_reqs and_pre_reqs "
                 "first_free_unit_class prereq_religion preferred_alignment disable strategy repeat help band card_suit card_alignment card_religion card_block_alignment "
                 "quote sound sound_mp era grid_x grid_y".split())


def unlocked_by(name, T, C):
    """What a building opens elsewhere: [table.key]."""
    keys = set()
    for n in (name, C.class_of(name)):
        for k in C.mentions.get(n, ()):
            if k in ("units.prereq_building", "units.prereq_building_class", "buildings.prereq_building_classes", "buildings.prereq_building_classes_any",
                     "buildings.building_class_neededs", "spells.building_prereq", "spells.building_class_owned_prereq"):
                keys.add("opens " + k.split(".")[0])
    return sorted(keys)


def idle(games, out):
    total, first = collections.defaultdict(lambda: [0, 0, 0, 0, set(), ""]), []
    for g in games:
        for i in g["idle"]:
            r = total[(i["unit"], i["why"])]
            r[0] += i["stretches"]
            r[1] += i["turns"]
            r[2] += i["war"]
            r[4].add((g["name"], i["p"]))
            if i["longest"] > r[3]:
                r[3], r[5] = i["longest"], f"{g['name']}: {short(g['players'][str(i['p'])]['civ'])} {i['example']}"
        for s in g["settlers"]:
            if s["longest"] >= g["idle_turns"]:
                why = collections.Counter({k: n for k, n in s["life"].items() if k.startswith("settler:")}).most_common(2)
                civ = short(g["players"][str(s["p"])]["civ"])
                first.append((civ, s["unit"], "starting" if s["starting"] else "trained", s["longest"], s["idle"], ", ".join(f"{k[8:]} x{n}" for k, n in why),
                              f"{g['name']}: player {s['p']} unit {s['id']}, turns {s['first']}-{s['last']}{', alive' if s['alive'] else ''}"))
    first.sort(key=lambda r: (r[2] != "starting", not any(w in r[5] for w in ("no_site", "claimed", "out_of_reach")), -r[3]))
    out.rows("Settlers idle for a stretch of 20 turns or more", ["civ", "unit", "which", "longest", "idle turns", "what the settlers were told", "where"], first,
             "Starting: it came with its player (also a player who joined later). What was told is the player's record that turn: with several settlers, all of it.")
    by_why = collections.defaultdict(lambda: [0, 0, 0, collections.Counter()])
    for (unit, why), r in total.items():
        w = by_why[why]
        w[0] += r[0]
        w[1] += r[1]
        w[2] += r[2]
        w[3][short(unit)] += r[1]
    out.rows("Idle units by reason", ["reason", "stretches", "unit-turns", "at war", "units"],
             sorted(((k, w[0], w[1], w[2], ", ".join(f"{u} {n}" for u, n in w[3].most_common(4))) for k, w in by_why.items()), key=lambda r: -r[2]),
             "A stretch: 20 or more turns in a row without moving, fighting, casting, healing or working.")
    out.rows("Idle units by type", ["unit", "reason", "stretches", "unit-turns", "at war", "seats", "longest", "example"],
             sorted(((short(u), w, r[0], r[1], r[2], len(r[4]), r[3], r[5]) for (u, w), r in total.items()), key=lambda r: -r[3]))
    excused = collections.Counter()
    for g in games:
        excused.update(g["excused"])
    print("\nUnit-turns still and not judged: " + ", ".join(f"{k} {n}" for k, n in excused.most_common())
          + f". Idle stretches under 20 turns, only counted: {sum(g['idle_short'] for g in games)}.")


def casts(T, C, games, out):
    total, why, seen = collections.Counter(), collections.defaultdict(collections.Counter), collections.Counter()
    for g in games:
        for _p, spell, reason, n, nothing in g["casts"]:
            total[spell] += n
            if nothing:
                seen[spell] += nothing
                why[spell][reason] += nothing
    sharp = any(g.get("cast_state") for g in games)
    a, b = [], []
    for s, n in seen.most_common():
        row = C.by["spells"].get(s, {})
        hidden = [k for k in UNSEEN_EFFECTS if row.get(k)]
        r = (s, total[s], n, f"{100 * n // total[s]}%", ", ".join(f"{w} x{k}" for w, k in why[s].most_common(3)), ", ".join(hidden))
        (b if hidden and not sharp else a).append(r)
    head = ["spell", "casts", "without effect", "share", "why it was cast", "effects the telemetry misses"]
    out.rows("Spells cast without any effect", head, a,
             "No unit killed, hurt, healed, summoned, converted or promoted" + (", and nothing else changed in the units, the plots, the city, the player or the area effects." if sharp else "."))
    if not sharp:
        out.rows("Casts without a result the telemetry sees", head, b, "Not judged: the spell's data has an effect of another kind (the telemetry has no `cast_state` event).")


def buildings(T, C, games, out):
    stand, nothing, passive, bad = collections.Counter(), collections.Counter(), collections.Counter(), []
    fields, where, first = collections.defaultdict(set), collections.defaultdict(list), {}
    for g in games:
        r = g["buildings_removed"]
        if "error" in r:
            bad.append(f"{g['name']}: {r['error']}")
            continue
        for p, bs in r["players"].items():
            for b, x in bs.items():
                stand[b] += x["cities"]
                nothing[b] += len(x.get("nothing", []))
                passive[b] += len(x.get("passive", []))
                for f in x["changes"]:
                    fields[f].add(b)
                for c in x.get("passive", [])[:1]:
                    first.setdefault(b, f"{g['name']} {short(g['players'][p]['civ'])} {c}")
                for c in x.get("nothing", [])[:1]:
                    where[b].append(f"{g['name']} {short(g['players'][p]['civ'])} {c}")
    dead, later = [], []
    for b, n in nothing.most_common():
        if not n:
            continue
        row = C.by["buildings"].get(b, {})
        # (The rules' code may read a building it names, whatever its row says.)
        code = (C.code.get(b, []) + C.code.get(C.class_of(b), []))[:1]
        use = [k for k in ON_DEMAND if row.get(k)] + unlocked_by(b, T, C) + ["named in " + w for w in code]
        r = (b, stand[b], n, ", ".join(use), where[b][0])
        (later if use else dead).append(r)
    head = ["building", "cities with it", "cities where it changes nothing", "used on demand", "example"]
    out.rows("Buildings that change nothing where they stand", head[:3] + head[4:], [r[:3] + r[4:] for r in dead],
             "Taken away at the end of the game, no number of the city, its owner, its team or its area moved, and the row has no effect read on demand.")
    out.rows("Buildings that change no stored number, with effects used on demand", head, later, "Waste only where the effect on demand is not used: read the row.")
    out.rows("Buildings that change only percentages or conditions that give nothing there", ["building", "cities with it", "cities where it gives nothing", "share", "example"],
             [(b, stand[b], n, f"{100 * n // stand[b]}%", first[b]) for b, n in sorted(passive.items(), key=lambda x: (-x[1] / stand[x[0]], -x[1])) if n],
             "At the end of the game: a percentage of a yield the city does not make (or that rounds to nothing), happiness of a religion not run, and the like. Cities in disorder left out.")
    books = sorted(f for f, bs in fields.items() if not f.startswith("now.") and len(stand) >= 20 and len(bs) >= 0.9 * len(stand))
    if books:
        print(f"\nWARNING: {', '.join(books)}: moved by nearly every building, so bookkeeping, not an effect: add to BOOKS in crates/ffh-cli/src/usage.rs, or nothing above counts as nothing.")
    print(f"\nBuildings tried: {sum(stand.values())} in {len(stand)} types.")
    for b in bad:
        print("No copy of the game could be made: " + b)


def techs(T, C, seats, out):
    opens = collections.defaultdict(list)
    for t, keys in (("units", ("prereq_tech", "tech_types")), ("buildings", ("prereq_tech",)), ("civics", ("tech_prereq",)), ("spells", ("tech_prereq",)), ("builds", ("prereq_tech",)),
                    ("projects", ("tech_prereq",)), ("religions", ("tech_prereq", "religion_tech1", "religion_tech2")), ("promotions", ("tech_prereq",))):
        for r in T[t]:
            for k in keys:
                for x in names_in(r.get(k)):
                    opens[x].append((t, r["type"], r))
    after = collections.defaultdict(set)
    for r in T["techs"]:
        for x in names_in(r.get("and_pre_reqs")) + names_in(r.get("or_pre_reqs")):
            after[x].add(r["type"])
    # What reads a tech without being opened by it: a yield, a route's speed, a resource's reveal.
    other = {n: sorted(k for k in C.mentions.get(n, ()) if k.split(".")[0] in ("improvements", "bonuses", "routes", "processes", "buildings") and k != "buildings.prereq_tech")
             for n in C.by["techs"]}
    flat = {r["type"]: sorted(k for k, v in r.items() if v and k not in TECH_BOOKS and not k.startswith("_")) + other[r["type"]] for r in T["techs"]}
    stat = collections.defaultdict(lambda: [0, 0, 0, collections.Counter()])
    for s in seats:
        known = {n for n, r in s.rows("techs").items() if r.get("had")}
        for n in known:
            row = s.rows("techs")[n]
            if row["had"][0] * s.sample < 30:
                continue
            st = stat[n]
            st[0] += 1
            mine = [(t, x) for t, x, r in opens[n] if t not in ("units", "buildings") or
                    (C.slot_unit(s.civ, r["class"]) if t == "units" else C.slot_building(s.civ, r["building_class"])) == x]
            used = False
            for t, x in mine:
                r = s.tel.get("spells", {}).get(x, {}) if t == "spells" else s.rows(t).get(x, {})
                if (r.get("casts") if t == "spells" else had(r)):
                    used = True
                    break
            if used:
                continue
            st[1] += 1
            st[2] += bool(after[n] & known)
            st[3].update(short(x) for _, x in mine)
    waste, step = [], []
    for n, (known, unused, on, what) in stat.items():
        if not unused:
            continue
        r = (n, known, unused, on, ", ".join(x for x, _ in what.most_common(5)) or "nothing for that civilization", ", ".join(flat[n]))
        (step if flat[n] or on == unused else waste).append(r)
    head = ["tech", "seats that knew it 30 turns", "seats that used no unlock", "of them, went on to a later tech", "unlocks not used", "effects of its own"]
    out.rows("Techs none of whose unlocks was used", head, sorted(waste, key=lambda r: -(r[2] - r[3])), "No effect of its own, and for some of those seats no later tech needed it.")
    out.rows("Techs whose unlocks were not used, but a step or an effect", head, sorted(step, key=lambda r: -r[2] / r[1]))


def check12(T, C, games, seats, out):
    out.head("Check 12: waste")
    idle(games, out)
    casts(T, C, games, out)
    buildings(T, C, games, out)
    techs(T, C, seats, out)


# ------------------------------------------------------------------------------------------------

def report(a):
    T = lib.tables()
    C = Closure(T)
    games, seats = load(a.dir)
    out = Out(a.top)
    slow = [100 * g["usage_ms"] / max(1, g["play_ms"]) for g in games]
    print(f"# Usage over {len(games)} games, {len(seats)} seats, {sum(g['turns'] for g in games)} turns "
          f"(the record took {sum(slow) / len(slow):.0f}% of the play time on average)")
    odd = {g["sample"] for g in games}
    if len(odd) > 1:
        print(f"WARNING: games with different --sample {sorted(odd)}: 'turns legal' is wrong for some.")
    dead = [g["name"] for g in games if "0" not in g["players"]]
    if dead:
        print(f"WARNING: player 0 was never sampled (dead from the start: does its civilization get a Settler?) in "
              f"{len(dead)} games, so what only it could get is missing: {', '.join(dead)}")
    only = a.civ.upper() if a.civ else ""
    if a.check in (0, 6):
        check6(T, C, games, seats, out)
    if a.check in (0, 9):
        check9(T, C, games, seats, out, only)
    if a.check in (0, 12):
        check12(T, C, games, seats, out)
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            json.dump(out.all, f, indent=1)
        print(f"\nEverything, uncut: {a.json}")


def closure(a):
    T = lib.tables()
    C = Closure(T)
    if a.names:
        for q in a.names:
            hits = [n for n in C.table_of if n == q] or [n for n in C.table_of if q.upper() in n]
            for n in hits:
                kind, how = C.kind(n)
                print(f"{n} ({C.table_of[n]}): {kind}: {how}")
                if kind == "open":
                    ways = collections.defaultdict(list)
                    for c in C.civs_of[n]:
                        ways[C.by_civ[c][n]].append(short(c))
                    for w, cs in ways.items():
                        print(f"    {w}: {', '.join(cs)}")
        return
    out = Out(a.top)
    out.head("Check 6, static half")
    count = collections.Counter()
    lists = collections.defaultdict(list)
    for t in TABLES:
        for r in T[t]:
            n = r["type"]
            kind, how = C.kind(n)
            if n.startswith(("EVENT_WB_", "EVENTTRIGGER_WB_")):
                kind = "scenario"
            elif n in C.gone:
                kind = "exiled card"
            elif kind in ("none", "code") and C.retired(n) and n not in C.code:
                kind = "event no longer fired"
            count[(t, kind)] += 1
            lists[kind].append((t, n, how))
    kinds = ["open", "mixed", "code", "barbarian", "event no longer fired", "scenario", "exiled card", "none"]
    out.rows("Entities by path", ["table", *kinds], [(t, *(count[(t, k)] for k in kinds)) for t in TABLES])
    out.rows("No path", ["table", "entity", "why"], lists["none"])
    out.rows("Only the rules' code names it", ["table", "entity", "where"], lists["code"])
    out.rows("Only by combining civilizations (a captured city)", ["table", "entity", "path"], lists["mixed"])
    static(C, out)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    s = p.add_subparsers(dest="cmd", required=True)
    r = s.add_parser("run")
    r.add_argument("--bin", required=True)
    r.add_argument("--out", required=True)
    r.add_argument("--games", type=int, default=24)
    r.add_argument("--first", type=int, default=0)
    r.add_argument("--decisions", help="also write each game's decision log here (check 8)")
    r.add_argument("--jobs", type=int, default=4)
    r.add_argument("--turns", type=int, default=0)
    r.add_argument("--sample", type=int, default=5)
    r = s.add_parser("report")
    r.add_argument("dir")
    r.add_argument("--check", type=int, default=0, choices=[0, 6, 9, 12])
    r.add_argument("--civ", default="")
    r.add_argument("--top", type=int, default=40)
    r.add_argument("--json")
    r = s.add_parser("closure")
    r.add_argument("names", nargs="*")
    r.add_argument("--top", type=int, default=40)
    a = p.parse_args()
    {"run": run, "report": report, "closure": closure}[a.cmd](a)


if __name__ == "__main__":
    main()
