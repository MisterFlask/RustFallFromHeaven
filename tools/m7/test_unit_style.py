"""Offline checks for the canonical unit reference. Run python3 tools/m7/test_unit_style.py."""

import hashlib
import json
import subprocess
import sys
import unittest
from unittest.mock import patch

import m7


ANCHOR = "anchors/anchor_archetype.png"
POSE_LIB = m7.ROOT.parents[1] / "anim-sprint" / "lib"


def unit_job(*options):
    command = [sys.executable, "m7.py", "unit", "--dry-run", "--name", "unit_guard", "--desc", "a guard"]
    return json.loads(subprocess.check_output([*command, *options], cwd=m7.ROOT))


class UnitStyle(unittest.TestCase):
    def test_approved_sheet(self):
        self.assertEqual(m7.UNIT_ANCHOR, m7.ROOT / ANCHOR)
        # Pin the actual four drawings. Several other files are also named Witch Hunter.
        self.assertEqual(hashlib.sha256(m7.UNIT_ANCHOR.read_bytes()).hexdigest(),
                         "3bb7d3b3e7b01ab15361aa620fcdb4fc4d5cfefc1745bedd658510e1d2974c3f")

    def test_new_unit(self):
        job = unit_job()
        self.assertEqual(job["images"], [ANCHOR])
        self.assertIn("Witch Hunter", job["prompt"])
        self.assertIn("amount of detail", job["prompt"])
        self.assertIn("stepped shadows", job["prompt"])
        self.assertNotRegex(job["prompt"].lower(), r"chibi|(?:3|three) heads tall")

    def test_review_uses_the_standing_cell_on_the_map(self):
        reference = m7.unit_reference()
        self.assertEqual(reference.size, (96, 120))
        left, top, right, bottom = reference.getbbox()
        self.assertEqual((top, bottom), (30, 118))
        self.assertLessEqual(abs(left + right - reference.width), 1)
        with patch.object(m7.compose, "render") as render:
            m7.scene_for({"name": "unit_guard", "kind": "unit"}, "candidate.png")
        layout, assets = render.call_args.args
        key = "unit_" + layout["units"][0]["type"]
        self.assertEqual(assets.get(key).tobytes(), reference.tobytes())

    def test_equipment_cannot_replace_style(self):
        roster = "anchors/anchor_roster_r1.png"
        crop = "ref/crop_archer.png"
        job = unit_job("--roster", roster, "--ref", crop, "--extra", "Green bow.")
        self.assertEqual(job["images"], [ANCHOR, roster, crop])
        self.assertIn("Witch Hunter", job["prompt"])
        self.assertIn("Green bow.", job["prompt"])
        self.assertEqual(unit_job("--no-roster")["images"], [ANCHOR])
        self.assertEqual(unit_job("--no-anchor", "--ref", crop)["images"], [crop])

    @unittest.skipUnless(POSE_LIB.is_dir(), "standalone M7 package")
    def test_combat_sheets(self):
        sys.path.insert(0, str(POSE_LIB))
        self.addCleanup(sys.path.remove, str(POSE_LIB))
        import gen

        self.assertEqual(gen.ROSTER, m7.UNIT_ANCHOR)
        self.assertEqual(gen.STYLE_ANCHOR, m7.UNIT_ANCHOR)
        prompt = gen.sheet_prompt("strike", [(2, "Lunge.")])
        self.assertIn("Witch Hunter", prompt)
        self.assertIn("amount of detail", prompt)
        self.assertIn("stepped shadows", prompt)
        self.assertNotRegex(prompt.lower(), r"chibi|fully detailed|(?:3|three) heads tall")


if __name__ == "__main__":
    unittest.main()
