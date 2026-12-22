"""The city cards of the Forest of Spires, modelled and drawn in code (docs/HD2D.md 5c; citykit.py draws).

  python tools/hd2d/settlements.py [--out DIR] [--only khazad,capital_walls_3]     then: python tools/hd2d/art.py index

An ordinary city is a crowd of narrow towers rising to a peak: one stone and one roof colour a
civilization, told apart by the towers' outline. It grows denser and taller (_1, _2, _3), and has an
open and a walled card. A capital is one colossal thing with the town at its foot, reduced to roofs
and lights; its three cards are the stages of building it.
  city_<civ>_[walls_]<1-3>.png, city_<civ>_capital_[walls_]<1-3>.png
settle_civs.py has each civilization's colours and tower, settle_monuments.py its capital, settle_parts.py
the pieces they share. A new civilization needs a style there and a monument.
"""
import math
import os
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")  # each drawing has its own process: more threads only take memory
import numpy as np  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parent))
import citykit as K  # noqa: E402
from citykit import Scene  # noqa: E402
from settle_civs import STYLES  # noqa: E402
from settle_monuments import MONUMENTS  # noqa: E402
from settle_parts import curtain, gatehouse, house, patch, ragged, stones  # noqa: E402


# ---- the ordinary city

# half width, half depth, the peak's height, towers, houses
SIZES = {1: (84, 46, 74, 5, 15), 2: (100, 56, 122, 14, 22), 3: (112, 62, 176, 28, 26)}
EAST = {1: [(12, -44), (38, -45), (66, -32), (82, -8), (72, 18)], 2: [(13, -55), (40, -56), (68, -44), (92, -26), (101, 2), (88, 26)],
        3: [(13, -62), (38, -64), (62, -50), (92, -44), (104, -20), (114, 4), (98, 30)]}
WEST = {1: [(-12, -44), (-36, -40), (-62, -36), (-84, -10), (-76, 14)], 2: [(-13, -55), (-38, -49), (-64, -50), (-90, -28), (-102, 0), (-90, 24)],
        3: [(-13, -62), (-42, -54), (-66, -58), (-90, -40), (-112, -20), (-108, 8), (-92, 30)]}


def spires(st, size, walls):
    """The towers crowd round one heart and fall away from it; its lit door faces down the street."""
    s = Scene()
    g = np.random.default_rng(st.seed)
    R, D, H, towers, houses = SIZES[size]
    patch(s, ragged(R * 0.97, D * 1.02, 3), st.pave if walls else st.soil)
    if not walls:
        patch(s, ragged(R * 0.62, D * 0.62, 5), st.pave, 0.2)
        patch(s, [(-7, -D * 0.4), (7, -D * 0.4), (10, -D), (-10, -D)], st.pave, 0.25)
    w0 = st.heart[0] * (0.72, 0.86, 1.0)[size - 1]
    w1 = st.heart[1]
    crowd = [(0, 12, w0, H)]
    if size > 1:
        crowd += [(-27, 20, w1, H * 0.76), (26, 18, w1, H * 0.70)]
    if size > 2:
        crowd += [(-19, -8, w1 * 0.8, H * 0.50), (20, -10, w1 * 0.76, H * 0.45)]
    put = [(x, y, w) for x, y, w, _ in crowd]

    def clear(x, y, r):
        return all(math.hypot(x - a, (y - b) * 1.25) > (r + c) * 0.52 for a, b, c in put)

    def spot(rim):
        a, q = g.uniform(0, 2 * math.pi), math.sqrt(g.uniform(0.02, rim))
        return R * q * math.cos(a), D * q * math.sin(a)

    for _ in range(2500):
        if len(crowd) >= towers:
            break
        x, y = spot(0.80)
        w = g.uniform(*st.widths)
        if abs(x) < 15 and y < 0 or not clear(x, y, w * 1.45):
            continue
        near = max(0, 1 - (abs(x) / R) ** 0.85) * (1 if y > 0 else 0.62 + 0.38 * (1 + y / D))
        crowd.append((x, y, w, 26 + H * 0.62 * near * g.uniform(0.72, 1.06)))
        put.append((x, y, w * 1.2))
    for x, y, w, h in crowd:
        turn = g.choice(st.turns) if st.turns else (0 if (x, y) == (0, 12) else g.uniform(0, 60))
        st.tower(s, st, x, y, w, h * (1 if st.turns else 0.88), turn=0 if (x, y) == (0, 12) else turn, lean=g.uniform(-3, 3) + x * 0.02 if x else 0)
    # the heart's door
    dw, dh = (9, 13, 15)[size - 1], (15, 23, 29)[size - 1]
    with s.at(0, 12 - w0 * 0.60):
        s.box(0, 3, dw + 12, 8, dh * (1.12 if st.turns else 1.3), st.wall, taper=0.94)
        with s.at(0, -1.6):
            st.door(s, st, dw, dh)
        s.lamp((0, -9, dh * 0.4), 1.7, 26 + dh * 0.5, st.lamp)
        for i in range(3):
            s.box(0, -4 - i * 3, dw + 6 + i * 3, 3.2, (3 - i) * 1.5, st.trim)
    put.append((0, -14, 16))
    n = 0
    for _ in range(4000):
        if n >= houses:
            break
        x, y = spot(0.84 if walls else 1.0)
        if abs(x) < 10 and y < 0 or not clear(x, y, 11):
            continue
        house(s, st, x, y, g.uniform(9, 12), g.uniform(8, 12), g.uniform(-40, 40))
        put.append((x, y, 9))
        n += 1
    if walls:
        for line in (WEST[size], EAST[size]):
            curtain(s, st, line)
        gatehouse(s, st, WEST[size][0][1], 2 * EAST[size][0][0])
        stones(s, st, [(x * 1.02, y - 4) for x, y in (WEST[size][2], WEST[size][4], EAST[size][1], EAST[size][3])])
    else:  # it ends in trees and stones
        n = 0
        for _ in range(3000):
            if n >= 9 + size * 2:
                break
            a = g.uniform(0, 2 * math.pi)
            x, y = R * 0.95 * math.cos(a), D * 0.95 * math.sin(a)
            if abs(x) < 14 and y < 0 or not clear(x, y, 9):
                continue
            st.tree(s, x, y, g)
            put.append((x, y, 7))
            n += 1
        stones(s, st, [(-R * 0.86, -D * 0.5), (-R * 0.3, -D * 0.93), (R * 0.42, -D * 0.92), (R * 0.93, -D * 0.3)])
    return s, dict(bloom=0.12)


def names():
    return [f"{civ}_{cap}{w}{t}" for civ in STYLES for cap in ("", "capital_") for w in ("", "walls_") for t in (1, 2, 3)]


def draw(name, out):
    civ = max((c for c in STYLES if name.startswith(c + "_")), key=len)
    st, rest = STYLES[civ], name[len(civ):]
    size, walls = int(name[-1]), "walls" in rest
    scene, tones = (MONUMENTS[civ] if "capital" in rest else spires)(st, size, walls)
    im = K.render(scene, **tones)
    im.save(Path(out) / f"city_{name}.png", optimize=True)
    return name, im.size


if __name__ == "__main__":
    args = sys.argv[1:]
    out = args[args.index("--out") + 1] if "--out" in args else str(Path(__file__).resolve().parents[2] / "crates/ffh-play/assets/app/r3d/hd2d/art")
    only = args[args.index("--only") + 1].split(",") if "--only" in args else None
    todo = [n for n in names() if not only or n in only or any(n.startswith(o + "_") or n.endswith(o) for o in only)]
    with ProcessPoolExecutor(min(8, max(2, (os.cpu_count() or 4) // 2))) as pool:
        for name, size in pool.map(draw, todo, [out] * len(todo)):
            print(name, *size)
