"""Render four-frame unit idles from the shipped sprites. No image service or art budget.

From the repo root, e.g. python anim-sprint/lib/idle.py --out /tmp/idles militia ogre
For the earlier mounted, animal and procedural rigs, see UNITS.md (--sprint).
"""
import argparse
import json
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

APP = Path(__file__).resolve().parents[2] / "crates/ffh-play/assets/app"
W = 160
# The two middle beats lift the shoulders, then the head follows them down.
BREATH = (0.72, 1.0, 0.36)
SWAY = (1, 0, -1)


def glint(base):
    """A warm highlight travels across the bright detail on dropped equipment. No change in alpha."""
    x0, y0, x1, y1 = base.getbbox()
    y, x = np.indices((base.height, W))
    u = (x - x0) / (x1 - x0) + 0.32 * (y - y0) / (y1 - y0)
    a = np.array(base)
    rgb = a[:, :, :3].astype(float)
    light = np.clip((rgb.max(axis=2) - 55) / 140, 0, 1)
    for centre in (0.36, 0.65, 0.94):
        band = np.maximum(0, 1 - abs(u - centre) / 0.23) * light
        a[:, :, :3] = np.minimum(255, rgb + band[:, :, None] * [65, 60, 44])
        yield Image.fromarray(a)


def handles(name):
    """(x, y, rise, sway) in fractions of the ink box and pixels of motion.
    Keep feet, wheels and rooted props fixed. Add handles where a silhouette branches."""
    if name in {"ghost", "eye", "severed_soul"}:
        return [(0.5, 0.18, 2.6, 0.2), (0.15, 0.66, 2, 0.8), (0.85, 0.66, 2, -0.8),
                (0.5, 0.94, 1.1, 1.4)]
    if name in {"fireball", "meteor"}:
        # Flame tongues flicker behind a steady core.
        return [(0.8, 0.69, 0.6, 0), (0.7, 0.9, 0.6, 0), (0.1, 0.1, 2.2, 2.5),
                (0.35, 0.22, -1, -1.8), (0.1, 0.55, -1.6, 2.3)]
    feet = [(x, y, 0, 0) for x in (0.12, 0.5, 0.88) for y in (0.88, 0.99)]
    if name in {"caravan", "city_caravan", "chariot", "chariot_scorpion_clan", "ratha"}:
        return feet + [(0.15, 0.55, 0, 0), (0.3, 0.15, 1, 0.6), (0.56, 0.65, 0.7, 0),
                       (0.76, 0.5, 1.2, 0), (0.94, 0.63, 1.8, 0.7)]
    if name in {"trebuchet", "siege_ballista", "powder_charge"}:
        return feet + [(0.2, 0.28, 1.1, 0.5), (0.5, 0.5, 0.35, 0), (0.95, 0.5, -0.6, 0.65)]
    if name in {"dawn_knight", "erlking", "gryphon_rider", "rosier_oathtaker", "war_elephant",
                "war_tortoise", "wolf_rider_scorpion_clan"}:
        return feet + [(0.11, 0.58, 0.7, 1.2), (0.42, 0.11, 1.65, 0.2), (0.44, 0.48, 1.0, 0),
                       (0.71, 0.55, 1.1, 0), (0.91, 0.54, 1.9, 0.8)]
    if name in {"polar_bear", "wolf_pack", "familiar", "brood_spider", "spider_queen"}:
        return feet + [(0.18, 0.45, 0.7, 0.8), (0.5, 0.31, 1.3, 0), (0.76, 0.38, 1.6, 0.5),
                       (0.9, 0.62, 0.8, 0.5)]
    if name in {"treant_guard", "guardian_vines"}:
        return feet + [(0.5, 0.61, 0.5, 0), (0.24, 0.18, 1.0, 1.8), (0.72, 0.09, 1.5, 1.15)]
    if name == "brigit_held":
        # The stone arch and the ends of the chains stay in place.
        return feet + [(x, 0.5, 0, 0) for x in (0.08, 0.92)] + [(0.5, 0.1, 0, 0),
                                                               (0.43, 0.45, 1.2, 0), (0.5, 0.63, 1.4, 0)]
    if name == "sylvarith":
        return feet + [(0.08, 0.25, 2, -1.5), (0.38, 0.62, 1.1, 0), (0.76, 0.17, 1.5, 1),
                       (0.77, 0.56, 1, 0)]
    # The head, sternum and shoulders lift together. The hips barely move.
    points = feet + [(0.5, 0.17, 1.15, 0), (0.5, 0.36, 1.55, 0), (0.5, 0.65, 0.26, 0),
                     (0.28, 0.38, 1.5, -0.22), (0.72, 0.38, 1.5, 0.22)]
    if name in {"ashen_seraph", "cinder_angel", "sariel"}:
        points += [(0.07, 0.18, 1.85, -1.2), (0.93, 0.18, 1.85, 1.2)]
    else:
        points += [(0.13, 0.52, 0.8, -0.58), (0.87, 0.52, 0.8, 0.58)]
    # Plant banner, staff and polearm shafts along with their tips.
    shaft = {"devout": 0.16, "grand_master": 0.26, "luonnotar": 0.12, "sentinel": 0.15,
             "town_guard": 0.2, "palisade_guard": 0.12, "lich_prince": 0.85, "herald_of_agares": 0.88,
             "archon": 0.83, "lizardman_druid": 0.22, "eater_of_dreams": 0.19}.get(name)
    if shaft is not None:
        points.extend((shaft, y, 0, 0) for y in (0.03, 0.35, 0.56, 0.81))
    return points


def basic(name, base):
    import rig
    if name.startswith("equipment_"):
        yield from glint(base)
        return
    left, top, right, bottom = base.getbbox()
    x, y, rise, sway = np.array(handles(name)).T
    src = np.column_stack((left + x * (right - left), top + y * (bottom - top)))
    for breath, side in zip(BREATH, SWAY):
        dst = src + np.column_stack((side * sway, -breath * rise))
        yield rig.mls_warp(base, src, dst, sharpen=3)


def from_sprint(sprint, name, sprite, fallback):
    """Reuse the same anim-all rigs as the horsemen, with the current export as their input."""
    import procedural, quad, recipe, rig
    procedural.SPRITE_DIRS = [sprite.parent]
    entry = next(iter(procedural.roster(names={"unit_" + name})), None)
    if entry:
        _, frames, _ = procedural.animate(entry, write=False)
        return frames["idle"][1:]
    path = sprint / "units" / (name + ".json")
    if not path.exists() or name == "ogre":  # the original ogre rig belongs to ogre_embers
        return basic(name, fallback)
    # The archived unit file points at a historical roster. Resolve the current sprite instead.
    with tempfile.TemporaryDirectory() as directory:
        local = Path(directory) / path.name
        spec = json.loads(path.read_text(encoding="utf-8"))
        spec["sprite"] = str(sprite)
        local.write_text(json.dumps(spec))
        unit = recipe.load_unit(local)
    poses = recipe.unit_poses(unit)["idle"]
    warp = (quad if recipe.is_quad(unit) else rig).warp_to_pose
    return [warp(fallback, poses[0], p, sharpen=unit.get("sharpen", 3)) for p in poses[1:]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("units", nargs="+", help="sprite keys without unit_")
    parser.add_argument("--sprint", type=Path, help="anim-sprint from the anim-all branch")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(exist_ok=True, parents=True)
    if args.sprint:
        sys.path.insert(0, str(args.sprint.resolve() / "lib"))
    for name in args.units:
        sprite = APP / "iso" / f"unit_{name}.png"
        im = Image.open(sprite).convert("RGBA")
        height = 144 if im.height > 124 else 128  # leave room for the upward beat
        base = Image.new("RGBA", (W, height))
        base.alpha_composite(im, ((W - im.width) // 2, height - im.height))
        motion = from_sprint(args.sprint, name, sprite, base) if args.sprint else basic(name, base)
        sheet = Image.new("RGBA", (4 * W, height))
        sheet.paste(base)
        for i, frame in enumerate(motion, 1):
            # Large creature rigs use a wider working canvas with the same foot anchor.
            x = (frame.width - W) // 2
            sheet.paste(frame.crop((x, frame.height - height, x + W, frame.height)), (i * W, 0))
        sheet.save(args.out / f"{name}_idle.png")


if __name__ == "__main__":
    main()
