#!/usr/bin/env python3
"""Tests of usage.py's own model and wording: python3 tools/audit/test_usage.py"""
import contextlib
import io
import os
import sys
import types
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402
import usage  # noqa: E402


def seat(samples=10):
    return types.SimpleNamespace(samples=samples)


class Cards(unittest.TestCase):
    """A card's tech comes with a stronghold, or not at all (docs/EXILED_CARDS.md)."""

    @classmethod
    def setUpClass(cls):
        cls.T = lib.tables()
        cls.C = usage.Closure(cls.T)

    def test_exiled_cards_have_no_path(self):
        self.assertEqual(len(self.C.exiled), 50)
        self.assertLessEqual(self.C.exiled | {"UNIT_DAWN_KNIGHT", "UNIT_PIONEER"}, self.C.gone)
        self.assertEqual({self.C.kind(t)[0] for t in self.C.gone}, {"none"})
        self.assertFalse(set(self.C.civs) & self.C.gone)

    def test_the_other_cards_come_with_a_stronghold(self):
        cards = [t["type"] for t in self.T["techs"] if usage.real(t.get("card_suit")) and t["type"] not in self.C.exiled]
        self.assertEqual(len(cards), 53)
        for t in cards:
            self.assertEqual(self.C.kind(t), ("open", "a stronghold's Wonder"), t)


class BattleSpells(unittest.TestCase):
    """What only battles see is no unused content: the telemetry does not count it."""

    @classmethod
    def setUpClass(cls):
        cls.C = usage.Closure(lib.tables())

    def test_bound_summons_follow_the_rules(self):
        by = self.C.by
        for n in ("SPELL_SUMMON_SAND_LION", "SPELL_CREATE_PUPPET", "SPELL_SUMMON_SPECTRE"):
            self.assertTrue(usage.bound_summon(by["spells"][n], by["units"]), n)
        # A unit that does not fight, lasting ones, a missile, and no unit at all.
        for n in ("SPELL_SEVER", "SPELL_SUMMON_TIGER", "SPELL_SUMMON_KRAKEN", "SPELL_BREATH_FIRE", "SPELL_KIDNAP"):
            self.assertFalse(usage.bound_summon(by["spells"][n], by["units"]), n)

    def test_units_only_bound_summons_make(self):
        for n in ("UNIT_PUPPET", "UNIT_PUPPET_LOKI", "UNIT_SAND_LION"):
            self.assertTrue(usage.bound_unit(self.C, n), n)
        # (The code gives an Einherjar for a sanctified Graveyard.)
        for n in ("UNIT_WARRIOR", "UNIT_TIGER", "UNIT_EINHERJAR"):
            self.assertFalse(usage.bound_unit(self.C, n), n)

    def test_check_9_leaves_them_out(self):
        seat = player("CIVILIZATION_MALAKIM", {})
        seat.tel["spells"] = {"SPELL_SUMMON_SAND_LION": {"turns_known": 50}}
        own = {r["entity"] for r in report9(self.C, [seat])["The civilizations' own content"]}
        self.assertNotIn("SPELL_SUMMON_SAND_LION", own)
        self.assertIn("UNIT_CAMEL_ARCHER", own)


def player(civ, row, unit="UNIT_NOVICE", made=False):
    """A seat of `civ` whose games hold `row` for `unit`."""
    counts = {"built_unit": {unit: 1}} if made else {}
    return usage.Seat({"sample": 5}, "0", {"civ": civ, "samples": 60, "units": {unit: row}}, {"counts": counts})


def report9(C, seats):
    """Check 9 of `seats`: {title: rows}."""
    out = usage.Out(0)
    with contextlib.redirect_stdout(io.StringIO()):
        usage.check9(C.T, C, [{"sample": 5}], seats, out, "")
    return {k.split(" / ")[1]: v for k, v in out.all.items()}


class Gifts(unittest.TestCase):
    """A unit given to a player is no choice of it (check 9)."""
    NEVER, NOBODY = "Never chosen by a civilization, though long legal and chosen by others", "Long legal, chosen by nobody"

    @classmethod
    def setUpClass(cls):
        cls.C = usage.Closure(lib.tables())

    def report(self, *more):
        idle = {"legal": [30, 1]}
        return report9(self.C, [player("CIVILIZATION_BALSERAPHS", idle), player("CIVILIZATION_MALAKIM", {"got": 1}), player("CIVILIZATION_ELOHIM", idle), *more])

    def test_a_gift_alone_is_chosen_by_nobody(self):
        r = self.report()
        self.assertEqual(r[self.NEVER], [])
        self.assertEqual([(x["entity"], x["seats"]) for x in r[self.NOBODY]], [("UNIT_NOVICE", 2)])

    def test_a_gift_counts_in_neither_number(self):
        r = self.report(player("CIVILIZATION_HIPPUS", {"got": 1}, made=True))
        self.assertEqual({(x["civ"], x["others that could and did"]) for x in r[self.NEVER]}, {("BALSERAPHS", "1 of 2"), ("ELOHIM", "1 of 2")})
        self.assertEqual(r[self.NOBODY], [])

    def test_a_palace_is_no_lead(self):
        seat = player("CIVILIZATION_ELOHIM", {})
        seat.d["buildings"] = {"BUILDING_PALACE": {"legal": [30, 1], "got": 1}}
        self.assertEqual(report9(self.C, [seat])[self.NOBODY], [])


class Judge(unittest.TestCase):
    """The words of check 9 for an entity that was never legal."""

    def test_a_gate_after_the_tech_shows_the_tech(self):
        rows = [(seat(), {"why": {"tech:TECH_A": 9, "upgrade_only": 1}}), (seat(), {"why": {"tech:TECH_A": 10}})]
        state, detail = usage.judge("units", rows)
        self.assertEqual(state, "never legal")
        self.assertEqual(detail, "upgrade_only; past the tech in 1 of 2 seats (tech:TECH_A)")

    def test_a_tech_nobody_reached(self):
        for why in ({"tech:TECH_A": 10}, {"tech:TECH_A": 8, "no_city": 1, "not_made": 1}):
            self.assertEqual(usage.judge("units", [(seat(), {"why": why})]), ("tech never reached", "tech:TECH_A"))

    def test_gates_asked_before_the_tech_show_nothing(self):
        # A project's civilization and counter come before its tech, a tech's own before its prerequisites.
        self.assertEqual(usage.judge("projects", [(seat(), {"why": {"tech:TECH_A": 8, "counter:40": 2}})])[0], "tech never reached")
        self.assertEqual(usage.judge("techs", [(seat(), {"why": {"prereq": 8, "state_religion:RELIGION_A": 2}})])[0], "tech never reached")
        self.assertEqual(usage.judge("units", [(seat(), {"why": {"tech:TECH_A": 8, "counter:40": 2}})])[0], "never legal")


if __name__ == "__main__":
    unittest.main()
