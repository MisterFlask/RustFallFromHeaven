"""The Khazad's six city cards, modelled and drawn in code (docs/HD2D.md 5c; citykit.py draws).

  python tools/hd2d/khazad.py [--out DIR] [--only 1,walls_3]     then: python tools/hd2d/art.py index

A dwarven hold: a great gate of pale granite and gold cut into a crag, light from the forges inside.
The village has the gate, the town a keep on the crag above it, the city terraces and a golden dome.
The walled cards are the same settlements, a little smaller, inside a ring.
"""
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import citykit as K  # noqa: E402
from citykit import Scene, fire, gold, leaves, paving, plain, rock, slate, stone, turf, wood  # noqa: E402

WALL = stone("#978c80")
DARK = stone("#6b6566", h=5.2, w=9.5)
RING = stone("#7f7873", h=5.0, w=9.0, moss=0.22)
TRIM = stone("#b8aa91", h=3.6, w=6.0, contrast=0.7)
CRAG = rock("#716b69")
CRAG_TOP = rock("#8d8577", moss=0.46)
ROOF = slate("#4d6076")
ROOF2 = slate("#5a6b7e")
GOLD = gold("#eaa52a")
SIGN = plain("#7c2a22")
GOLD_BAND = gold("#eaa52a", rivets=5.0)
BEAM = wood("#6b4327")
DOOR = wood("#8a5528", w=2.6, across=False)
IRON = plain("#3a3a46")
LEAF = leaves("#45692c")
LEAF2 = leaves("#5f7a30")


def emblem(s, x, z, k=1.0, y=0.0):
    """The hold's sign: a golden hammer on a dark eight-sided shield, rimmed in gold."""
    oct8 = lambda r: [(x + r * math.cos(math.pi / 8 + i * math.pi / 4), z + r * math.sin(math.pi / 8 + i * math.pi / 4)) for i in range(8)]
    a = lambda pts: [(x + px * k, z + pz * k) for px, pz in pts]
    s.plate(oct8(11.5 * k), GOLD, y, depth=1.6)
    s.plate(oct8(9.2 * k), SIGN, y, depth=1.9, line=0.6)
    s.plate(a([(-1.3, -7.4), (1.3, -7.4), (1.3, 2), (-1.3, 2)]), GOLD, y, depth=2.6)
    s.plate(a([(-6.4, 1.2), (6.4, 1.2), (6.4, 6.2), (-6.4, 6.2)]), GOLD, y, depth=3.4)


def brazier(s, x, y, z=0.0, k=1.0, post=5.0):
    s.box(x, y, 2.4 * k, 2.4 * k, post * k, IRON, z=z)
    s.drum(x, y, 2.4 * k, 2.4 * k, GOLD, z=z + post * k, n=8, taper=1.35)
    s.flame(x, y, z + (post + 2.0) * k, 0.95 * k)


def cottage(s, x, y, turn, w=22, d=24, h=11, rise=13, roof=ROOF, chimney=True, k=1.0, z=0.0, wall=WALL):
    """A stone house, its gable to the front: heavy corner stones, a slate roof with a gilt ridge."""
    with s.at(x, y, z, turn, k):
        s.box(0, 0, w + 2, d + 2, 2.2, DARK, z=-0.4)
        s.gable(w, d, h, rise, wall, roof, z=1.5, over=1.8, ridge=GOLD, trim=BEAM)
        with s.at(0, -d / 2, 1.5):
            s.plate(s.arch(-w * 0.2, 0, 7.4, 10.6), TRIM, depth=1.0)
            s.plate(s.arch(-w * 0.2, 0, 4.8, 8.8), DOOR, depth=1.3, line=0.6)
            s.window(w * 0.24, 3.2, 5.0, 6.4, TRIM, glow=0.8)
            s.window(0, h + 0.4, 4.2, 5.4, TRIM, glow=0.5)
        for sx in (-1, 1):  # windows on the long sides
            with s.at(sx * w / 2, 0, 1.5, 90 * sx):
                for q in (-0.27, 0.2):
                    s.window(q * d, 3.2, 4.8, 6.2, TRIM, glow=0.6)
        if chimney:
            s.box(w * 0.26, d * 0.16, 5, 5, h + rise + 3.5, DARK, z=0)
            s.box(w * 0.26, d * 0.16, 6.4, 6.4, 1.8, TRIM, z=h + rise + 3)


def tower(s, x, y, w, h, z=0.0, turn=0.0, roof=None, fire_top=False, mat=WALL, windows=2, k=1.0):
    """A square tower: a splayed foot, a gilt band, a jutting parapet."""
    with s.at(x, y, z, turn, k):
        s.box(0, 0, w * 1.18, w * 1.18, h * 0.16, DARK, taper=0.92)
        s.box(0, 0, w, w, h, mat, taper=0.94)
        s.box(0, 0, w * 1.02, w * 1.02, 2.6, GOLD_BAND, z=h * 0.80)
        s.box(0, 0, w * 1.20, w * 1.20, h * 0.10, TRIM, z=h * 0.92)
        for face in (0, 90, -90):
            with s.at(0, 0, 0, face):
                for i in range(windows):
                    s.window(0, h * (0.30 + 0.27 * i), 4.4, 7.6, TRIM, y=-w * 0.49)
        top = h * 1.02
        q = w * 0.55
        s.merlons([(-q, -q), (q, -q), (q, q), (-q, q)], top, TRIM, size=w * 0.2, gap=w * 0.15, h=w * 0.19, thick=2.4)
        if roof:
            s.box(0, 0, w * 0.8, w * 0.8, w * 0.3, mat, z=top)
            s.hip(w * 0.8, w * 0.8, w * 0.95, roof, z=top + w * 0.3)
            s.lathe(0, 0, top + w * 1.22, [(1.4, 0), (1.6, 1.4), (0.8, 2.4), (0.5, 4.6), (0.02, 6)], GOLD, n=8)
        if fire_top:
            s.drum(0, 0, w * 0.24, 3.4, IRON, z=top, n=8, taper=1.3)
            s.flame(0, 0, top + 3, w * 0.085, lamp=1.6)


def great_gate(s, w=34, h=44):
    """The hold's gate, on the plane y = 0 facing the viewer."""
    # the block it is cut from, stepping in as it rises
    s.box(0, 9, w + 34, 20, h * 0.62, DARK, taper=0.95)
    s.box(0, 9, w + 22, 18, h + 5, WALL, taper=0.95)
    s.box(0, 9, w + 27, 21, 4.4, TRIM, z=h + 4)
    s.box(0, 9, w + 28, 22, 2.4, GOLD_BAND, z=h + 8.2)
    # a stepped gable with the sign in it
    s.box(0, 10, w + 14, 17, 7, WALL, z=h + 10.4)
    s.box(0, 10, w + 17, 18.6, 2.2, TRIM, z=h + 17)
    s.box(0, 10, w - 2, 16, 8, WALL, z=h + 19)
    s.box(0, 10, w + 1, 17.6, 2.2, TRIM, z=h + 27)
    s.box(0, 10, w - 20, 14, 4, WALL, z=h + 29, taper=0.9)
    with s.at(0, 1.2):
        emblem(s, 0, h + 19.4, 0.98)
    # pillars
    for sx in (-1, 1):
        px = sx * (w / 2 + 6.4)
        s.box(px, -1.4, 12.6, 10, 5.5, DARK, taper=0.94)
        s.box(px, -1.4, 9.6, 8, h - 5, TRIM, z=5, taper=0.93)
        s.box(px, -1.4, 10.8, 9.2, 3.0, GOLD_BAND, z=h * 0.30)
        s.box(px, -1.4, 12.0, 10, 4.6, GOLD_BAND, z=h - 2)
        s.box(px, -1.4, 13.4, 11.4, 2.8, TRIM, z=h + 2.4)
    # the opening, frame within frame, and the lit hall going back behind it
    s.plate(s.arch(0, 0, w + 1, h - 1, 0.30), DARK, depth=0.4)
    s.plate(s.arch(0, 0, w - 4, h - 4, 0.30), GOLD, depth=1.0)
    s.plate(s.arch(0, 0, w - 9, h - 7, 0.30), plain("#5a3218"), depth=1.2)
    hall = [("#a3501a", "#d9812c"), ("#cf701c", "#f2ab45"), ("#ea9427", "#ffd77a"), ("#f9bf55", "#fff3c4")]
    for i, (lo, hi) in enumerate(hall):
        q = 1 - i * 0.2
        s.plate(s.arch(0, i * 1.7, (w - 11) * q, (h - 8.5) * (1 - i * 0.17), 0.30), fire(lo, hi, mid=0.25), depth=1.3 + i * 0.02, line=0)
    # the doors stand open against the jambs
    for sx in (-1, 1):
        a = w / 2 - 5.4
        s.plate([(sx * a, 0), (sx * (a - 4.6), 1.6), (sx * (a - 4.6), h - 13), (sx * a, h - 16)], DOOR, depth=1.6)
        for q in (0.2, 0.62):
            s.plate([(sx * a, h * q), (sx * (a - 4.6), h * q), (sx * (a - 4.6), h * q + 2), (sx * a, h * q + 2)], GOLD, depth=2.0, line=0.4)
    s.lamp((0, -5, h * 0.35), 1.9, 44)


def stairs(s, w, n, step=3.0, rise=2.4, y=0.0, sides=True):
    """Steps falling towards the viewer from height n * rise at y."""
    for i in range(n):
        s.box(0, y - (i + 0.5) * step, w + i * 0.8, step, (n - i) * rise, TRIM)
    if sides:
        for sx in (-1, 1):
            for i in range(0, n, 2):
                s.box(sx * (w / 2 + 3 + i * 0.4), y - (i + 1) * step, 4.4, step * 2, (n - i) * rise + 3.4, WALL, top=TRIM)


def crag(s, rocks):
    for i, (x, y, r, h) in enumerate(rocks):
        s.boulder(x, y, r, h, CRAG, top=CRAG_TOP, seed=100 + i, n=8)


def ground(s, r=118, squash=0.8, seed=3, yard=(0, -14, 70, 50), road=(15, 24)):
    """Trodden ground, `squash` as deep as it is wide, its edge ragged with tufts, and the paved yard."""
    rng = np.random.default_rng(seed)
    n = 150
    a = np.arange(n) * 2 * np.pi / n
    rad = 0.955 + 0.022 * np.sin(a * 5 + seed) + 0.016 * np.sin(a * 11 + 2 * seed) + rng.uniform(-0.016, 0.016, n)
    rim = [(r * rad[i] * math.cos(a[i]), r * squash * rad[i] * math.sin(a[i])) for i in range(n)]
    g = turf()
    s.new()
    for i in range(n):
        s.poly([(0, 0, 0), (*rim[i], 0), (*rim[(i + 1) % n], 0)], g, (0, 0, -9), line=0)
    # blades standing along the edge
    blade = leaves("#6f7d33")
    for i in range(n * 2):
        t = rng.uniform(0, 2 * math.pi)
        q = rng.uniform(0.90, 0.965)
        x, y = r * q * math.cos(t), r * squash * q * math.sin(t)
        h = rng.uniform(2.4, 5.2)
        for k in (-1, 0, 1):
            s.poly([(x + k * 1.1 - 0.7, y, 0), (x + k * 1.1 + 0.7, y, 0), (x + k * 2.1, y, h * (1 - 0.25 * abs(k)))], blade, None, line=0, cast=False)
    pav = paving()
    x0, y0, rx, ry = yard
    m = 40
    rr = [1 + 0.09 * math.sin(i * 1.9) + 0.06 * math.sin(i * 3.1 + 1) for i in range(m)]
    e = [(x0 + rx * rr[i] * math.cos(2 * math.pi * i / m), y0 + ry * rr[i] * math.sin(2 * math.pi * i / m), 0.12) for i in range(m)]
    for i in range(m):
        s.poly([(x0, y0, 0.12), e[i], e[(i + 1) % m]], pav, (x0, y0, -9), line=0)
    w0, w1 = road
    s.poly([(-w0, y0, 0.14), (w0, y0, 0.14), (w1, -r * squash * 0.93, 0.14), (-w1, -r * squash * 0.93, 0.14)], pav, (0, 0, -9), line=0)


# what grows round the settlement's edge
VERGE = [(-106, 8, "b"), (-100, -26, "s"), (-74, -58, "b"), (108, -4, "b"), (100, -34, "s"), (52, -74, "b"), (-104, 34, "p"), (-94, 50, "p"), (106, 34, "p"), (96, 48, "p"),
         (-90, -44, "b"), (80, -58, "b"), (-52, -72, "s"), (34, -84, "s"), (-112, -8, "b"), (112, 14, "b")]


def scatter(s, spots, seed=5):
    """Bushes and stones: (x, y, kind)."""
    rng = np.random.default_rng(seed)
    for i, (x, y, kind) in enumerate(spots):
        if kind == "b":
            r = rng.uniform(4.2, 6.4)
            s.bush(x, y, r, mat=LEAF if i % 2 else LEAF2, h=r * 0.95)
            s.bush(x + r * 0.9, y - 1.5, r * 0.62, mat=LEAF2 if i % 2 else LEAF, h=r * 0.6)
        elif kind == "s":
            r = rng.uniform(3.6, 6.0)
            s.boulder(x, y, r, r * 1.1, CRAG, top=CRAG_TOP, seed=300 + i, n=6)
            s.boulder(x + r * 1.1, y - 2, r * 0.5, r * 0.55, CRAG, top=CRAG_TOP, seed=400 + i, n=6)
        elif kind == "p":
            h = rng.uniform(24, 31)
            s.pine(x, y, h, h * 0.27)


def ore_cart(s, x, y, turn=0, load="gold"):
    with s.at(x, y, 0, turn):
        for q in (-3.2, 3.2):
            s.box(0, q, 34, 1.0, 0.9, IRON)
        for i in range(-3, 4):
            s.box(i * 5, 0, 1.8, 9.4, 0.5, BEAM)
        for wx in (-4, 4):
            for wy in (-4.2, 4.2):
                s.box(wx, wy, 3.4, 1.0, 3.4, IRON, z=0.7)
        s.box(0, 0, 14, 8.6, 6.4, wood("#8a5528", w=2.2, across=True), z=2.6, taper=1.14)
        s.box(0, 0, 16.4, 10.4, 1.2, IRON, z=8.6)
        rng = np.random.default_rng(int(x * 3) & 255)
        for i in range(8):
            s.boulder(rng.uniform(-5.4, 5.4), rng.uniform(-3, 3), rng.uniform(1.9, 2.9), 3.4, gold("#f2b53a") if load == "gold" else CRAG, seed=900 + i, z=8.6, n=5)


def forge(s, x, y, turn=0, k=1.0):
    """An open smithy: a lean roof on posts, the hearth alight, an anvil outside."""
    with s.at(x, y, 0, turn, k):
        s.box(0, 6, 32, 18, 18, WALL)
        with s.at(0, -3):
            s.plate(s.arch(3, 0, 18, 16), TRIM, depth=1.0)
            s.plate(s.arch(3, 1.5, 14, 12.6), fire("#ee5a12", "#ffe27a"), depth=1.3)
            s.window(-10.5, 6, 4, 6, TRIM)
        s.lamp((3, -8, 5), 1.9, 28)
        s.new()
        s.poly([(-18, -6, 17), (18, -6, 17), (18, 6, 28), (-18, 6, 28)], ROOF2, (0, 0, 0))
        s.poly([(-18, 18, 17), (18, 18, 17), (18, 6, 28), (-18, 6, 28)], ROOF2, (0, 0, 0))
        s.poly([(-18, -6, 15.4), (18, -6, 15.4), (18, -6, 17), (-18, -6, 17)], BEAM, (0, 9, 16))
        for px in (-16, 16):
            s.poly([(px, -3, 16), (px, 15, 16), (px, 6, 27)], WALL, (0, 6, 14))
        s.box(0, 6, 37, 2.4, 1.6, GOLD, z=27.4)
        s.box(9, 9, 8, 8, 44, DARK, taper=0.82)
        s.box(9, 9, 8.4, 8.4, 2.4, TRIM, z=42)
        s.box(9, 9, 5, 5, 0.6, fire("#ff7a18", "#ffd060"), z=44.2)
        s.lamp((9, 9, 47), 0.8, 9)
        s.box(-8, -14, 5.4, 4.4, 4.0, BEAM)
        s.box(-8, -14, 4.0, 3.2, 1.6, IRON, z=4.0)
        s.box(-8, -14, 9.4, 4.2, 2.8, plain("#6a6a78"), z=5.6)


def ring(s, r=108):
    """The wall round it: flat lengths between round towers, a gatehouse in front."""
    n = 14
    a = [-math.pi / 2 + 2 * math.pi * (i + 0.5) / n for i in range(n)]
    p = [(r * math.cos(t), r * math.sin(t)) for t in a]
    for i in range(n):
        q0, q1 = np.array(p[i]), np.array(p[(i + 1) % n])
        if i == n - 1:
            continue  # the gatehouse closes the front
        mid, d = (q0 + q1) / 2, q1 - q0
        ln, turn = np.linalg.norm(d), math.degrees(math.atan2(d[1], d[0]))
        front = mid[1] < 0
        h = 19
        with s.at(*mid, 0, turn):
            s.box(0, 0, ln + 2, 9.5, 4.5, DARK, z=-3, taper=1.0)
            s.box(0, 0, ln + 1, 7, h, RING)
            s.box(0, 0, ln + 1, 8.6, 2.2, TRIM, z=h - 1)
            out = 3.4 if mid @ (s.place((0, 9, 0))[0][:2] - s.place((0, 0, 0))[0][:2]) > 0 else -3.4
            s.merlons([(-ln / 2 + 3, out), (ln / 2 - 3, out)], h + 1.2, RING, size=5.2, gap=3.6, h=5.0, thick=2.6, closed=False)
    for i in range(n):
        if i in (0, n - 1) or i % 2:
            continue
        x, y = p[i]
        s.drum(x, y, 11.5, 6, DARK, z=-3, n=10, taper=0.93)
        s.drum(x, y, 9.6, 27, RING, n=10, taper=0.95)
        s.drum(x, y, 10.6, 3.0, GOLD_BAND, z=18, n=10)
        s.drum(x, y, 11.4, 3.2, TRIM, z=26, n=10)
        s.merlons(s.ngon(x, y, 10.6, 10, math.pi / 10), 29.2, RING, size=4.0, gap=2.4, h=4.2, thick=2.4)
    rng = np.random.default_rng(8)
    for t in (-2.98, -2.80, -2.36, -2.24, -1.96, -1.18, -0.92, -0.80, -0.40, -0.16):  # clumps at its foot
        q = r + 8
        x, y = q * math.cos(t), q * math.sin(t)
        for j in range(3):
            k = rng.uniform(2.6, 5.4) * (1.2 if j == 0 else 0.8)
            dx, dy = rng.uniform(-7, 7), rng.uniform(-1.5, 2.5)
            if rng.uniform() < 0.22:
                s.boulder(x + dx, y + dy, k, k, CRAG, top=CRAG_TOP, seed=int(k * 1000), z=-2, n=6)
            else:
                s.bush(x + dx, y + dy, k, z=-1.5, mat=LEAF if j != 1 else LEAF2, h=k)
    # the gatehouse
    x, y = p[0]
    with s.at(0, y - 1):
        s.box(0, 3, 2 * x - 8, 13, 27, WALL)
        s.box(0, 3, 2 * x - 6, 15, 3, TRIM, z=26)
        s.merlons([(-x + 6, -3.6), (x - 6, -3.6)], 29, TRIM, size=5, gap=3.4, h=4.8, thick=2.8, closed=False)
        with s.at(0, -3.6):
            s.plate(s.arch(0, -2, 31, 26.5, 0.3), GOLD, depth=1.0)
            s.plate(s.arch(0, -2, 26, 23.5, 0.3), DOOR, depth=1.3)
            for q in (3, 12.5):
                s.plate([(-13, q), (13, q), (13, q + 2.2), (-13, q + 2.2)], GOLD, depth=1.9, line=0.5)
            s.plate([(-0.5, -2), (0.5, -2), (0.5, 21.5), (-0.5, 21.5)], IRON, depth=1.6, line=0.3)
            s.plate([(-4.2, 9), (0, 5.4), (4.2, 9), (4.2, 15.6), (0, 19), (-4.2, 15.6)], GOLD, depth=2.4)
            s.plate([(-2.4, 9.8), (0, 7.8), (2.4, 9.8), (2.4, 14.8), (0, 16.6), (-2.4, 14.8)], IRON, depth=2.8, line=0.4)
    for sx in (-1, 1):
        with s.at(sx * x, y - 2):
            s.box(0, 0, 23, 21, 8, DARK, z=-3, taper=0.94)
            s.box(0, 0, 19, 17.5, 37, WALL, taper=0.96)
            s.box(0, 0, 20, 18.6, 3, GOLD_BAND, z=28)
            s.box(0, 0, 23, 21.4, 4, TRIM, z=36)
            s.merlons([(-10.4, -9.6), (10.4, -9.6), (10.4, 9.6), (-10.4, 9.6)], 40, TRIM, size=4.6, gap=3.2, h=4.8, thick=2.6)
            s.window(0, 13, 4.2, 7.5, TRIM, y=-8.9)
            s.drum(0, 0, 4.4, 4, IRON, z=40, n=8, taper=1.3)
            s.flame(0, 0, 43.4, 1.5)


def dome(s, r=20, z=0.0):
    """The hall of the vault: a ribbed golden dome on an eight-sided drum."""
    s.drum(0, 0, r * 1.22, 5, DARK, z=z, n=8)
    s.drum(0, 0, r * 1.08, 17, WALL, z=z + 4, n=8)
    for i in range(8):
        with s.at(0, 0, z + 4, 45 * i):
            s.window(0, 3.5, 5.4, 9.5, TRIM, y=-r * 1.08 * math.cos(math.pi / 8))
    s.drum(0, 0, r * 1.2, 3.6, GOLD_BAND, z=z + 20, n=16)
    lit, seam = gold("#f0ae32"), gold("#b5721c")

    def ribs(i):
        return seam if i % 4 == 0 else lit
    ribs.ringed = True
    prof = [(r * 1.04 * math.cos(t), r * 1.04 * math.sin(t)) for t in np.linspace(0, math.pi / 2 * 0.93, 8)]
    s.lathe(0, 0, z + 23.6, prof, ribs, n=32)
    zt = z + 23.6 + r * 1.03
    s.drum(0, 0, r * 0.24, 4, TRIM, z=zt - 1, n=8)
    s.lathe(0, 0, zt + 3, [(r * 0.28, 0), (r * 0.30, 1.2), (r * 0.12, 4), (r * 0.16, 5.4), (0.9, 7.4), (0.4, 12), (0.02, 13)], GOLD, n=10)


def village(s):
    crag(s, [(-40, 58, 27, 60), (-22, 70, 24, 84), (6, 74, 26, 98), (32, 66, 26, 76), (54, 56, 22, 50), (-62, 50, 20, 38), (74, 46, 17, 28), (-80, 42, 13, 17), (90, 38, 12, 14), (20, 80, 18, 104), (-34, 44, 14, 40), (42, 42, 14, 38), (-52, 38, 11, 20), (60, 38, 11, 22)])
    for x, y, z, h in ((-60, 46, 34, 22), (64, 50, 38, 20), (-80, 40, 13, 20), (46, 60, 68, 17)):
        s.pine(x, y, h, h * 0.28, z=z)
    with s.at(2, 26, 7, 0, 1.12):
        great_gate(s, 38, 44)
    with s.at(2, 24, 0, 0, 1.12):
        stairs(s, 34, 3, step=4.0, rise=2.3, y=-1)
    cottage(s, -76, -4, 32, 27, 30, 13, 16, k=1.28)
    cottage(s, 84, 14, -32, 24, 26, 12, 14, roof=ROOF2, k=1.15)
    forge(s, 62, -32, -18, 1.22)
    ore_cart(s, -32, -50, 20)
    brazier(s, -34, 6, k=1.35)
    brazier(s, 38, 6, k=1.35)
    scatter(s, VERGE[:-2] + [(-56, 22, "b"), (-34, -78, "s")])


def keep(s, k=1.0):
    """The keep on the crag: a broad tower between two slighter ones."""
    with s.at(0, 0, 0, 0, k):
        s.box(0, 0, 74, 30, 26, DARK, taper=0.97)
        s.merlons([(-36, -14.5), (36, -14.5), (36, 14.5), (-36, 14.5)], 26, TRIM, size=4.4, gap=3.4, h=4.4, thick=2.6)
        for q in (-20, 20):
            with s.at(0, -15):
                s.window(q, 9, 4.6, 8, TRIM)
        tower(s, 0, 2, 32, 54, z=4, windows=0)
        with s.at(0, -13.6, 4):
            for q in (-7, 7):
                s.window(q, 35, 4.6, 8, TRIM, y=0.4)
                s.window(q, 23, 4.6, 8, TRIM)
        tower(s, -34, -3, 18, 44, z=0, roof=ROOF)
        tower(s, 34, -3, 18, 38, z=0, roof=ROOF2)


def town(s):
    crag(s, [(-58, 50, 26, 50), (-36, 64, 28, 72), (-8, 72, 30, 80), (22, 72, 30, 82), (48, 62, 28, 70), (68, 48, 24, 46), (-80, 42, 18, 28), (88, 42, 17, 26), (-40, 38, 15, 42), (44, 36, 15, 40), (-100, 38, 11, 14), (104, 36, 11, 13), (0, 50, 26, 72)])
    for x, y, z, h in ((-62, 42, 42, 20), (66, 42, 40, 20), (-84, 38, 24, 20), (88, 36, 22, 18), (-52, 60, 66, 15)):
        s.pine(x, y, h, h * 0.28, z=z)
    with s.at(3, 62, 64):
        keep(s, 1.0)
    with s.at(2, 20, 7):
        great_gate(s, 36, 42)
    with s.at(2, 18):
        stairs(s, 32, 3, step=4.0, rise=2.3, y=-1)
    cottage(s, -92, 10, 34, 23, 26, 12, 14)
    cottage(s, -62, 2, 22, 24, 26, 14, 14, roof=ROOF2)
    cottage(s, -84, -30, 40, 25, 28, 12, 14)
    cottage(s, -50, -36, 26, 24, 26, 12, 14)
    cottage(s, 66, 6, -24, 24, 26, 14, 14)
    cottage(s, 98, 12, -34, 21, 24, 12, 13, roof=ROOF2)
    cottage(s, 90, -24, -36, 24, 26, 12, 14)
    forge(s, 54, -42, -18, 1.02)
    brazier(s, -30, 0, k=1.2)
    brazier(s, 34, 0, k=1.2)
    ore_cart(s, -12, -52, 14)
    scatter(s, VERGE + [(-30, -20, "b"), (30, -20, "b"), (-70, -58, "s")])


def terrace(s, r, h, y=0.0, squash=0.62, mat=None):
    """A walled step of the city: an eight-sided platform with a parapet."""
    pts = [(r * math.cos(t), y + r * squash * math.sin(t)) for t in (math.pi / 8 + i * math.pi / 4 for i in range(8))]
    s.prism(pts, h, mat or DARK, top=paving())
    c = lambda q, k: [(x * k, y + (yy - y) * k) for x, yy in q]
    s.prism(c(pts, 1.012), 2.8, GOLD_BAND, z=h - 6, top=False)
    s.prism(c(pts, 1.03), 2.6, TRIM, z=h - 1.2, top=paving())
    s.merlons(c(pts, 1.0), h + 1.4, TRIM, size=5.0, gap=3.6, h=3.8, thick=2.6)


def city(s):
    crag(s, [(-88, 38, 24, 58), (-68, 56, 28, 96), (-44, 72, 28, 124), (86, 40, 24, 54), (68, 56, 28, 90), (44, 72, 28, 118), (0, 84, 34, 120), (-106, 28, 14, 26), (106, 28, 14, 24)])
    for x, y, z, h in ((-90, 32, 50, 20), (88, 32, 46, 20), (-72, 48, 84, 17), (72, 48, 78, 17), (-52, 62, 108, 15)):
        s.pine(x, y, h, h * 0.28, z=z)
    terrace(s, 88, 32, y=30)
    with s.at(0, 38, 32):
        terrace(s, 62, 34, y=4)
        with s.at(0, -36, 0, 0, 0.66):
            great_gate(s, 28, 34)
        with s.at(0, 6, 34):
            s.box(0, 2, 82, 36, 26, WALL, taper=0.97)
            s.box(0, 2, 84, 38, 3, GOLD_BAND, z=20)
            s.box(0, 2, 84, 38, 3, TRIM, z=25)
            s.merlons([(-41, -16), (41, -16), (41, 20), (-41, 20)], 28, TRIM, size=4.8, gap=3.6, h=4.4, thick=2.6)
            with s.at(0, -16):
                for q in (-25, -14, 14, 25):
                    s.window(q, 6, 5.4, 10.4, TRIM)
                s.plate(s.arch(0, 0, 14, 18), GOLD, depth=1.0)
                s.plate(s.arch(0, 0, 10.4, 15.6), fire("#e8821c", "#fff0b0", mid=0.3), depth=1.3)
                s.lamp((0, -4, 6), 1.0, 18)
            with s.at(0, 3, 24):
                dome(s, 31)
            tower(s, -44, -7, 19, 66, roof=ROOF)
            tower(s, 44, -7, 19, 66, roof=ROOF)
    with s.at(0, -29, 0, 0, 0.98):
        great_gate(s, 34, 40)
    with s.at(0, -31, 0, 0, 0.98):
        stairs(s, 28, 2, step=3.4, rise=1.6)
    # houses along the first step, then round the foot
    for x, y, a, k in ((-68, 24, 26, 0.80), (-48, 4, 18, 0.80), (68, 24, -26, 0.80), (48, 4, -18, 0.80)):
        cottage(s, x, y, a, 24, 22, 13, 13, k=k, z=33, roof=ROOF if x < 0 else ROOF2)
    for x, y, a, k, f in ((-102, 8, 30, 0.98, 0), (-76, -12, 24, 1.0, 1), (-103, -24, 34, 0.94, 1), (-50, -36, 18, 1.0, 0), (-78, -48, 28, 1.0, 0), (-42, -66, 16, 0.86, 1),
                          (102, 8, -30, 0.98, 1), (76, -12, -24, 1.0, 0), (104, -24, -34, 0.94, 0), (50, -36, -18, 1.0, 1), (42, -68, -14, 0.86, 0)):
        cottage(s, x, y, a, 24, 23, 13, 13, k=k, roof=ROOF2 if f else ROOF)
    forge(s, 78, -50, -20, 0.92)
    brazier(s, -24, -46, k=1.3)
    brazier(s, 24, -46, k=1.3)
    for x, y, z, h in ((-36, 0, 32, 15), (36, 0, 32, 15), (-60, 4, 0, 17), (62, 0, 0, 16), (-30, -58, 0, 15), (32, -56, 0, 14)):
        s.pine(x, y, h, h * 0.27, z=z)
    scatter(s, VERGE + [(-22, -78, "b"), (24, -80, "b")])


TIERS = {1: village, 2: town, 3: city}


def build(tier, walls):
    s = Scene()
    if walls:
        ground(s, 122, 1.0, seed=4)
        with s.at(0, 6, 0, 0, 0.83):
            TIERS[tier](s)
        ring(s)
    else:
        ground(s, 118)
        TIERS[tier](s)
    return s


if __name__ == "__main__":
    args = sys.argv[1:]
    out = Path(args[args.index("--out") + 1]) if "--out" in args else Path(__file__).resolve().parents[2] / "crates/ffh-play/assets/app/r3d/hd2d/art"
    only = args[args.index("--only") + 1].split(",") if "--only" in args else [f"{w}{t}" for w in ("", "walls_") for t in TIERS]
    for name in only:
        im = K.render(build(int(name[-1]), name.startswith("walls_")))
        im.save(out / f"city_khazad_{name}.png", optimize=True)
        print(name, im.size)
