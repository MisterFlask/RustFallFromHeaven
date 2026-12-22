"""The city cards of the Forest of Spires, modelled and drawn in code (docs/HD2D.md 5c; citykit.py draws).

  python tools/hd2d/settlements.py [--out DIR] [--only khazad,capital_walls_3]     then: python tools/hd2d/art.py index

An ordinary city is a crowd of narrow towers rising to a peak: one stone and one roof colour a
civilization, told apart by the towers' outline. It grows denser and taller (_1, _2, _3), and has an
open and a walled card. A capital is one colossal thing with the town at its foot, reduced to roofs
and lights; its three cards are the stages of building it.
  city_<civ>_[walls_]<1-3>.png, city_<civ>_capital_[walls_]<1-3>.png
A new civilization needs a Style, a tower and a monument.
"""
import math
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import citykit as K  # noqa: E402
from citykit import Scene, fire, gold, hash2, leaves, noise, paving, plain, rgb, rock, slate, stone, turf, wood  # noqa: E402

BEAM = wood("#7a5230")


# ---- pieces every civilization shares

def glow(st, mid=0.36, power=1.0):
    return fire(st.low, st.high, mid=mid, power=power)


def slit(s, st, x, z, w, h, y=0.0, lamp=0.18):
    s.plate(s.arch(x, z, w, h, 0.4), glow(st), y, depth=0.8, line=0.3)
    if lamp:
        s.lamp((x, y - 3, z + h * 0.4), lamp, 8, st.lamp)


def patch(s, pts, mat, z=0.1):
    """A flat piece of ground of any star-shaped outline."""
    s.new()
    c = np.mean(pts, 0)
    for a, b in zip(pts, pts[1:] + pts[:1]):
        s.poly([(*c, z), (*a, z), (*b, z)], mat, (*c, -9), line=0)


def ragged(rx, ry, seed=0, n=64, amp=0.05):
    g = np.random.default_rng(seed)
    a = 2 * math.pi * np.arange(n) / n
    r = 1 + amp * (np.sin(3 * a + seed) + 0.7 * np.sin(5 * a + 2 * seed) + 0.5 * np.sin(8 * a + seed)) + g.uniform(-0.03, 0.03, n)
    return [(rx * r[i] * math.cos(a[i]), ry * r[i] * math.sin(a[i])) for i in range(n)]


def house(s, st, x, y, w, h, turn, k=1.0):
    """One light, one roof: at the map's scale that is a house."""
    with s.at(x, y, 0, turn, k):
        s.gable(w, w * 1.2, h, w * 0.62 * st.pitch, st.wall, st.roof, over=1.0, trim=st.dark)
        slit(s, st, 0, h * 0.2, 2.2, h * 0.62, -w * 0.6, 0.25)


def curtain(s, st, pts, h=8, post=7, thick=4):
    """A low wall through the points, a post at each."""
    for a, b in zip(pts, pts[1:]):
        a, b = np.array(a, float), np.array(b, float)
        d = b - a
        ln = np.linalg.norm(d)
        with s.at(*((a + b) / 2), 0, math.degrees(math.atan2(d[1], d[0]))):
            s.box(0, 0, ln, thick, h, st.wall, z=-1)
            s.box(0, 0, ln, thick * 1.3, 1.5, st.trim, z=h - 1.6)
            s.merlons([(-ln / 2 + 4, 0), (ln / 2 - 4, 0)], h - 0.2, st.wall, size=3.2, gap=2.6, h=2.6, thick=thick, closed=False)
    for x, y in pts:
        s.box(x, y, post, post, h + 6, st.wall, z=-1, taper=0.95)
        s.box(x, y, post * 1.2, post * 1.2, 1.6, st.trim, z=h + 4)
        st.cap(s, x, y, post, h + 6)


def gatehouse(s, st, y, w=26, h=19):
    s.box(0, y + 2, w, 8, h, st.wall)
    s.box(0, y + 2, w + 2, 9, 2, st.trim, z=h - 1)
    s.merlons([(-w / 2 + 2, y - 2), (w / 2 - 2, y - 2)], h + 1, st.wall, size=3.4, gap=2.6, h=2.8, thick=2.4, closed=False)
    with s.at(0, y - 2):
        s.plate(s.arch(0, 0, w * 0.62, h * 0.84, 0.3), st.dark, depth=0.5)
        s.plate(s.arch(0, 0, w * 0.46, h * 0.73, 0.3), glow(st), depth=0.8, line=0.3)
        s.lamp((0, -5, 6), 0.9, 20, st.lamp)


def stones(s, st, spots, seed=5, r=(2, 4)):
    g = np.random.default_rng(seed)
    for i, (x, y) in enumerate(spots):
        q = g.uniform(*r)
        s.boulder(x, y, q, q * 1.1, st.rock, seed=seed * 50 + i, n=6)


# ---- the Khazad: square towers, set back as they rise, a gilt pyramid on each

def khazad_cap(s, x, y, w, z):
    with s.at(x, y, z):
        s.hip(w, w, w * 0.8, KHAZAD.roof, over=0.6)


def khazad_tower(s, st, x, y, w, h, turn=0.0, **_):
    cuts = [0.52, 0.30, 0.18] if h > 60 else [0.63, 0.37]
    with s.at(x, y, 0, turn):
        z, q = 0, w
        for i, c in enumerate(cuts):
            hh = h * c
            s.box(0, 0, q, q, hh, st.wall, z=z, taper=0.96)
            s.box(0, 0, q * 1.07, q * 1.07, 1.8, st.trim, z=z + hh - 1.4)
            if i < len(cuts) - 1 and w > 12:
                for a in (-1, 1):
                    s.box(a * q * 0.42, -q * 0.42, q * 0.16, q * 0.16, 5, st.trim, z=z + hh, taper=0.5)
            if hh > 9:
                for f in (0, 90, -90):
                    with s.at(0, 0, 0, f):
                        for u in ((-0.22, 0.22) if q > 13 else (0,)):
                            slit(s, st, u * q, z + hh * 0.42, 1.9, min(8, hh * 0.34), -q * 0.49)
            z += hh
            q *= 0.74
        q /= 0.74
        s.hip(q * 0.9, q * 0.9, q * 1.25, st.roof, z=z, over=1.2)
        s.box(0, 0, 0.9, 0.9, 4, st.metal, z=z + q * 1.25 - 1)


def khazad_door(s, st, w, h):
    s.plate(s.arch(0, 0, w + 7, h + 5, 0.3), st.trim, depth=1.4)
    s.plate(s.arch(0, 0, w + 2.4, h + 2.4, 0.3), st.metal, depth=2.0)
    s.plate(s.arch(0, 0, w, h, 0.3), glow(st, power=1.1), depth=2.4, line=0.4)


def garden_pine(s, x, y, g):
    h = g.uniform(15, 21)
    s.pine(x, y, h, h * 0.29)


KHAZAD = SimpleNamespace(
    name="khazad", wall=stone("#aca092", h=3.6, w=6.5, contrast=0.8), dark=stone("#6f6864", h=4.4, w=8), trim=stone("#cbbda2", h=3.0, w=6, contrast=0.5),
    roof=slate("#cf8e2c", row=3.0, w=4.2), low="#ea7a1c", high="#ffe48c", lamp="#ffab45", metal=gold("#eaa52a"), pitch=1.0, rock=rock("#716b69"),
    pave=paving("#8d8172", "#6d5a42"), soil=turf(), tower=khazad_tower, cap=khazad_cap, door=khazad_door, tree=garden_pine,
    widths=(11, 16), heart=(30, 21), seed=4, turns=(0, 0, 18, -18))


# ---- the Sheaim: six-sided needles, barbed under long violet points

def sheaim_cap(s, x, y, w, z):
    s.prism(s.ngon(x, y, w * 0.6, 6, math.pi / 6), w * 2.2, SHEAIM.roof, taper=0.03, z=z - 0.4)


def sheaim_tower(s, st, x, y, w, h, turn=0.0, lean=0.0, roof=None, **_):
    roof = roof or (3.4 if h > 70 else 2.6)
    ring = lambda r: s.ngon(0, 0, r, 6, math.pi / 6)
    with s.at(x, y, 0, turn):
        a = h * 0.62
        s.prism(ring(w * 0.625), a * 0.16, st.dark, taper=0.85)
        s.prism(ring(w / 2), a, st.wall, taper=0.82, shift=(lean * 0.5, 0))
        for f in (0, 60, -60):
            with s.at(lean * 0.2, 0, 0, f):
                slit(s, st, 0, a * 0.5, 1.7, min(9, a * 0.24), -w * 0.40)
        with s.at(lean * 0.5, 0, a):
            s.prism(ring(w * 0.56), 1.8, st.trim, taper=1.05)
            s.prism(ring(w * 0.36), h * 0.38, st.wall, taper=0.86, z=1.8, shift=(lean * 0.4, 0))
            slit(s, st, 0, h * 0.12, 1.4, h * 0.14, -w * 0.29, 0)
            if w > 9:
                for t in range(6):
                    c, q = math.cos(math.pi / 6 + t * math.pi / 3), math.sin(math.pi / 6 + t * math.pi / 3)
                    s.tube([(w * 0.5 * c, w * 0.5 * q, 1), (w * 0.66 * c, w * 0.66 * q, 4), (w * 0.62 * c, w * 0.62 * q, 5 + w * 0.55)], [1.0, 0.8, 0], st.trim, 4)
            with s.at(lean * 0.4, 0, h * 0.38 + 1.8):
                s.prism(ring(w * 0.49), w * roof, st.roof, taper=0.03, shift=(lean * 0.6, 0))


def pointed(w, h):
    return [(-w / 2, 0), (w / 2, 0), (w / 2, h * 0.55), (w * 0.3, h * 0.82), (0, h), (-w * 0.3, h * 0.82), (-w / 2, h * 0.55)]


def sheaim_door(s, st, w, h):
    h *= 1.35
    s.plate(pointed(w + 6, h + 7), st.trim, depth=1.4)
    s.plate(pointed(w + 2, h + 2.6), st.dark, depth=1.8)
    s.plate(pointed(w - 1, h), glow(st, power=1.1), depth=2.4, line=0.4)


def thorn_tree(s, x, y, g):
    bark = rock("#4c4156")
    h = g.uniform(11, 16)
    for a in (-1, 0.1, 1):
        s.horn([(x, y, 0), (x + a * 1.5, y, h * 0.4), (x + a * h * 0.36, y - 1, h * (0.8 + 0.2 * abs(a - 1)))], 1.7, bark, 5, 4)


SHEAIM = SimpleNamespace(
    name="sheaim", wall=stone("#81758c", h=3.6, w=6, contrast=0.8), dark=stone("#54495f", h=4.4, w=8), trim=stone("#a99bb2", h=3.0, w=6, contrast=0.5),
    roof=slate("#6d3aa0", row=3.0, w=4.0), low="#a51fd0", high="#ffc2ff", lamp="#c04bff", metal=plain("#b06be0"), pitch=1.7, rock=rock("#4c4454"),
    pave=paving("#5d5366", "#40374a"), soil=turf("#5c5563", "#3a3344", "#4b3f4f"), tower=sheaim_tower, cap=sheaim_cap, door=sheaim_door, tree=thorn_tree,
    widths=(8, 12), heart=(23, 15), seed=9, turns=None)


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


# ---- the capitals

FOOT = [(-62, -30), (62, -30), (-44, -42), (44, -40), (-84, -20), (84, -20), (-30, -46), (30, -47), (-72, -6), (72, -6), (-98, -4), (98, -4),
        (-54, -16), (54, -16), (-80, -34), (80, -34), (-20, -40), (21, -41), (-100, 8), (101, 8), (-62, -44), (62, -46), (-92, -14), (93, -14)]


def foot(s, st, stage, walls):
    """The town at the monument's foot: roofs a few pixels wide, each with its light."""
    g = np.random.default_rng(3)
    for x, y in FOOT[:(9, 16, 24)[stage - 1]]:
        house(s, st, x, y, g.uniform(6, 8), g.uniform(5, 7.5), g.uniform(-30, 30))
    if walls:
        for q in (-1, 1):
            curtain(s, st, [(q * x, y) for x, y in ((12, -57), (40, -56), (68, -51), (94, -36), (112, -12), (108, 14))], h=9)
        gatehouse(s, st, -57, 24, 18)
    else:
        for x, y in ((-108, -14), (-74, -46), (-12, -54), (14, -55), (74, -47), (108, -16)):
            st.tree(s, x, y, g)


def scaffold(s, x0, x1, y, z0, z1):
    """Poles, planks and braces against the carving."""
    n = max(2, int((x1 - x0) / 13) + 1)
    for i in range(n):
        s.box(x0 + (x1 - x0) * i / (n - 1), y, 1.6, 1.6, z1 - z0, BEAM, z=z0)
    zz = np.arange(z0 + 10, z1 + 1, 15)
    for i, z in enumerate(zz):
        s.box((x0 + x1) / 2, y, x1 - x0 + 5, 5, 1.6, wood("#a5743f", across=True), z=z)
        if i:
            a, b = (x0, x1) if i % 2 else (x1, x0)
            s.tube([(a, y - 1.5, zz[i - 1] + 2), (b, y - 1.5, z)], [0.7, 0.7], BEAM, 4)


def dwarf_king(st, stage, walls):
    """The Khazad's: a mountain being carved into a king whose mouth is the gate. First the gate and
    the rough head behind its scaffolds, then the face, then the crown."""
    s = Scene()
    face, deep, beard = stone("#94887d", h=7, w=13, contrast=0.4), stone("#2f292d", h=6, w=10), stone("#c9b48c", h=5, w=26, contrast=0.6)
    crag, top = rock("#645c5c"), rock("#7c7469", moss=0.42)
    patch(s, ragged(114, 56, 3, amp=0.06), st.soil)
    up = (0.80, 0.93, 1.0)[stage - 1]
    for i, (x, y, r, h) in enumerate(((0, 58, 50, 212), (-32, 56, 40, 182), (34, 56, 40, 174), (-58, 48, 36, 136), (60, 48, 36, 124), (-82, 34, 26, 82), (84, 34, 26, 72),
                                      (-100, 18, 16, 36), (101, 16, 16, 32), (-62, 22, 20, 60), (64, 22, 20, 54))):
        s.boulder(x, y, r, h * (up if h > 100 else 1), crag, top=rock("#dfe4ea") if h * up > 172 else top, seed=60 + i, n=9)
    Y = 12

    def both(o, m, y, d, **k):
        for q in (-1, 1):
            s.plate([(q * a, b) for a, b in o], m, y, depth=d, **k)

    if stage == 1:  # the block, squared off and marked out
        s.box(0, Y + 18, 98, 36, 104, rock("#a2978a"), taper=0.88)
        s.box(0, Y + 19, 70, 30, 24, rock("#a2978a"), z=102, taper=0.7)
        s.plate([(-7, 112), (7, 112), (12, 80), (-12, 80)], face, Y + 1, depth=8)
        both([(6, 114), (40, 118), (41, 110), (7, 105)], face, Y + 2, 5)
        scaffold(s, -44, -16, Y - 6, 0, 118)
        scaffold(s, 16, 44, Y - 6, 0, 100)
    else:
        s.box(0, Y + 18, 96, 36, 150, face, taper=0.90)
        s.box(0, Y + 17, 100, 40, 11, gold("#eaa52a", rivets=8) if stage == 3 else st.trim, z=128)
        for i, (w, h) in enumerate(((92, 13), (76, 12), (56, 11), (34, 10))):
            s.box(0, Y + 18, w, 34 - i * 4, h, face, z=138 + i * 12, taper=0.92)
        if stage == 3:  # the crown
            s.plate([(-6, 136), (6, 136), (8, 168), (0, 190), (-8, 168)], st.metal, Y - 2, depth=3)
            both([(38, 132), (50, 132), (62, 172), (50, 160)], st.metal, Y + 6, 5)
        else:
            scaffold(s, -50, -24, Y - 9, 112, 172)
        both([(4, 118), (44, 124), (46, 113), (6, 104)], face, Y - 2, 9)  # brow
        both([(8, 90), (41, 95), (42, 110), (8, 105)], deep, Y - 1, 1)
        both([(14, 95), (32, 98), (32, 104), (14, 102)], glow(st, mid=0.5), Y - 1, 1.6, line=0.3)
        for q in (-1, 1):
            s.lamp((q * 22, Y - 8, 100), 0.6, 14, st.lamp)
        s.plate([(-7, 112), (7, 112), (13, 78), (8, 71), (-8, 71), (-13, 78)], face, Y - 3, depth=12)  # nose
        both([(16, 88), (42, 90), (45, 74), (20, 74)], face, Y - 1, 5)
        both([(13, 74), (46, 72), (46, 62), (13, 62)], deep, Y - 1, 1)
        both([(3, 72), (20, 74), (48, 60), (56, 40), (24, 57), (4, 60)], beard, Y - 2, 11)
        for x0, x1, z0, d in ((22, 34, 2, 9), (34, 46, 8, 6), (46, 55, 18, 3)):
            both([(x0, 60 - (x0 - 22) * 0.4), (x1, 60 - (x1 - 22) * 0.4), (x1 - 1, z0 + 8), ((x0 + x1) / 2, z0), (x0 + 1, z0 + 8)], beard, Y - 1, d)
        both([(24, 20), (33, 20), (33, 25), (24, 25)], st.metal, Y - 10, 2)
        both([(36, 26), (45, 26), (45, 31), (36, 31)], st.metal, Y - 7, 2)
    s.plate(s.arch(0, 0, 42, 60, 0.34), deep, Y - 1, depth=2)
    s.plate(s.arch(0, 0, 36, 56, 0.34), st.metal, Y - 1, depth=3)
    s.plate(s.arch(0, 0, 31, 53, 0.34), glow(st, power=1.1), Y - 1, depth=3.6, line=0.4)
    s.lamp((0, Y - 14, 18), 1.7, 38, st.lamp)
    for i in range(5):
        s.box(0, Y - 10 - i * 5, 34 + i * 5, 5.2, (5 - i) * 2.2, st.trim)
    foot(s, st, stage, walls)
    return s, dict(bloom=0.15)


def elsewhere(cz, R):
    """What shows through the gate: two arms of light turning on a white heart, and stars."""
    def f(u, v, U, V, P, s):
        x, z = P[:, 0], P[:, 2] - cz
        r, a = np.hypot(x, z) / R, np.arctan2(z, x)
        q = a / math.pi + r * 1.5
        n = noise(np.cos(a) * 3 + r * 4 + 9, np.sin(a) * 3 + r * 4 + 9, 81)
        arm = 0.5 + 0.5 * np.cos(2 * math.pi * (q + n * 0.35))
        t = np.clip(arm * (1.05 - r * 0.55) + np.exp(-(r / 0.26) ** 2) * 1.1 - 0.12, 0, 1.3)[:, None]
        k = np.clip(t * 1.6 - 0.7, 0, 1)
        c = rgb("#2a0a4a") * (1 - np.clip(t * 2, 0, 1)) + rgb("#a02ae0") * np.clip(t * 2, 0, 1) * (1 - k) + rgb("#ffe6ff") * k
        c = np.where((hash2(np.floor(x / 1.6), np.floor(z / 1.6), 5) > 0.985)[:, None], rgb("#ffd8ff"), c)
        return np.zeros_like(c), c

    return f


def planar_gate(st, stage, walls):
    """The Sheaim's: a ring of black stone the height of a hill. First its two feet and a spark between
    them, then most of the ring and a small rift, then the gate, open, its broken stones hanging."""
    s = Scene()
    ringstone, dark = rock("#5b4f68"), rock("#443a50")
    g = np.random.default_rng(8)
    cz, rr, Y = 110, 80, 14
    patch(s, ragged(112, 56, 4, amp=0.06), st.soil)
    hole = (0.20, 0.60, 0.98)[stage - 1] * rr
    n = 40
    if stage < 3:  # a ragged tear
        tear = np.random.default_rng(17)
        jag = [hole * (tear.uniform(0.98, 1.34) if tear.uniform() < 0.28 else tear.uniform(0.70, 0.86)) for _ in range(n)]
    else:
        jag = [hole] * n
    hz = cz - (28, 8, 0)[stage - 1]
    o = [(jag[i] * math.cos(2 * math.pi * i / n), hz + jag[i] * math.sin(2 * math.pi * i / n)) for i in range(n)]
    m = elsewhere(hz, max(hole, 1))
    s.new()
    for a, b in zip(o, o[1:] + o[:1]):
        s.poly([(0, Y + 2, hz), (a[0], Y + 2, a[1]), (b[0], Y + 2, b[1])], m, (0, 60, hz), line=0)
    s.lamp((0, Y - 14, hz), (1.0, 1.6, 2.0)[stage - 1], hole + 30, "#b53dff")
    k = 22
    # the stones from the foot up: a stage sets those below its height
    reach = (-0.30, 0.72, 2)[stage - 1]
    for i in range(k):
        a0, a1 = 2 * math.pi * (i + 0.04) / k, 2 * math.pi * (i + 0.96) / k
        a = (a0 + a1) / 2
        r0, r1, d = rr - 6, rr + 13 + g.uniform(-3, 4), 20 + g.uniform(-2, 3)
        if math.sin(a) > reach or (stage == 3 and i in (4, 5)):
            continue
        s.plate([(r0 * math.cos(a0), cz + r0 * math.sin(a0)), (r1 * math.cos(a0), cz + r1 * math.sin(a0)), (r1 * math.cos(a1), cz + r1 * math.sin(a1)), (r0 * math.cos(a1), cz + r0 * math.sin(a1))],
                ringstone, Y + 8, depth=d)
        c, q, mid = math.cos(a), math.sin(a), rr + 3
        if i % 2 == 0:  # a rune
            s.plate([(mid * c + 4 * math.cos(t), cz + mid * q + 4 * math.sin(t)) for t in (a, a + 1.9, a + math.pi, a - 1.9)], glow(st, mid=0.5), Y - 13, line=0.3)
            s.lamp((mid * c, Y - 18, cz + mid * q), 0.6, 13, st.lamp)
        else:
            s.tube([(r1 * c * 0.98, Y, cz + r1 * q * 0.98), ((r1 + 8) * c, Y, cz + (r1 + 8) * q + 3), ((r1 + 13) * c, Y, cz + (r1 + 13) * q + 11)], [5, 3, 0], dark, 5)
    if stage == 3:
        for x, z, r in ((36, 202, 9), (14, 212, 7), (52, 216, 5), (30, 224, 4), (64, 202, 4)):
            s.boulder(x, Y, r, r * 1.7, ringstone, seed=x, z=z - r, n=6)
    elif stage == 1:  # stones waiting to be raised, and the scaffolds
        for x, y in ((-34, -20), (36, -18), (-58, -34), (30, -34)):
            s.box(x, y, 15, 11, 9, ringstone)
        for q in (-1, 1):
            scaffold(s, *sorted((q * 62, q * 92)), Y - 10, 0, 92)
    for i in range(4):
        s.box(0, Y - 2 - i * 2, 104 + i * 14, 34 + i * 13, 7, stone("#675a74", h=3.5, w=8), z=21 - i * 7)
    for i in range(6):
        s.box(0, Y - 32 - i * 3.6, 26 + i * 2, 3.8, (6 - i) * 3.4, st.trim)
    if stage > 1:
        for q in (-1, 1):
            if stage == 3:
                s.horn([(q * 62, Y + 4, 0), (q * 88, Y + 4, 40), (q * 106, Y + 4, 90), (q * 92, Y + 4, 138)], 12, dark)
            s.horn([(q * 76, Y - 10, 0), (q * 98, Y - 10, 24), (q * 106, Y - 10, 56), (q * 94, Y - 10, 84)], 8, dark)
    foot(s, st, stage, walls)
    return s, dict(bloom=0.45, amb=0.95)


CIVS = {"khazad": (KHAZAD, dwarf_king), "sheaim": (SHEAIM, planar_gate)}


def names():
    return [f"{civ}_{cap}{w}{t}" for civ in CIVS for cap in ("", "capital_") for w in ("", "walls_") for t in (1, 2, 3)]


def draw(name, out):
    civ, rest = name.split("_", 1)
    st, monument = CIVS[civ]
    size, walls = int(name[-1]), "walls" in rest
    scene, tones = (monument if "capital" in rest else spires)(st, size, walls)
    im = K.render(scene, **tones)
    im.save(Path(out) / f"city_{name}.png", optimize=True)
    return name, im.size


if __name__ == "__main__":
    args = sys.argv[1:]
    out = args[args.index("--out") + 1] if "--out" in args else str(Path(__file__).resolve().parents[2] / "crates/ffh-play/assets/app/r3d/hd2d/art")
    only = args[args.index("--only") + 1].split(",") if "--only" in args else None
    todo = [n for n in names() if not only or n in only or any(n.startswith(o + "_") or n.split("_", 1)[1] == o for o in only)]
    with ProcessPoolExecutor(4) as pool:
        for name, size in pool.map(draw, todo, [out] * len(todo)):
            print(name, *size)
