#!/usr/bin/env python3
"""Tests of usage.py's own model and wording: python3 tools/audit/test_usage.py"""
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
