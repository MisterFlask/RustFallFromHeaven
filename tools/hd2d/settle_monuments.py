"""The capitals' monuments (settlements.py draws them; docs/HD2D.md 5c): one colossal thing a civilization,
the town small at its foot, in three stages of building."""
import math

import numpy as np

from citykit import Scene, gold, hash2, leaves, noise, plain, rgb, rock, slate, stone, wood
from settle_parts import *  # noqa: F401,F403
from settle_parts import BEAM, ball, below, blade, both, crystal, curve, cut, disc, dome, fading, flat, foot, glow, ice, onion, patch, portal, ragged, ring, scaffold, shine, slit, striped  # noqa: F401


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



def whole(half):
    """Half an outline, from the middle line round to it again, and its mirror image, as one."""
    return half + [(-x, z) for x, z in half[::-1] if x]


# ---- the others: each draws its monument on the ground laid by `monument`, which adds the town

MONUMENTS = {"khazad": dwarf_king, "sheaim": planar_gate}


def monument(name, bloom=0.2, amb=1.0, seed=4):
    def wrap(f):
        def draw(st, stage, walls):
            s = Scene()
            patch(s, ragged(113, 56, seed, amp=0.06), st.soil)
            f(s, st, stage)
            foot(s, st, stage, walls)
            return s, dict(bloom=bloom, amb=amb)

        MONUMENTS[name] = draw
        return draw

    return wrap


def terrace(s, st, w, d, y=8, h=7, n=3, step=8):
    """A stepped platform."""
    for i in range(n):
        s.box(0, y, w + (n - 1 - i) * step * 1.6, d + (n - 1 - i) * step, h, st.wall, z=i * h)
        s.box(0, y, w + (n - 1 - i) * step * 1.6 + 1.6, d + (n - 1 - i) * step + 1.6, 1.4, st.trim, z=i * h + h - 1.2)
    return n * h


def at_towers(s, st, spots):
    for x, y, w, h in spots:
        st.tower(s, st, x, y, w, h)


@monument("aifon", 0.35)
def scallop(s, st, stage):
    """A shell the height of a hill, opening on its pearl."""
    pink, cream, pearl = plain("#e8909a"), plain("#fbe4d4"), shine("#f0a8c0", "#fffafc", 48 + (13, 20, 27)[stage - 1] * 1.3, (13, 20, 27)[stage - 1] * 1.1, -6)
    R, open_ = (0.58, 0.82, 1.0)[stage - 1], (0.55, 0.82, 1.0)[stage - 1]
    n, y, z0 = 11, 22, 26
    for i in range(n):
        a = math.pi / 2 + (i - (n - 1) / 2) * 0.262 * open_
        d = 0.150 * open_
        tip = lambda q, r: (108 * R * r * math.cos(q), z0 + 178 * R * r * math.sin(q))
        o = [(0.0 + 5 * math.cos(a - 1.57), z0), tip(a - d, 0.55), tip(a - d, 0.94), tip(a - d * 0.45, 1.03), tip(a + d * 0.45, 1.03), tip(a + d, 0.94), tip(a + d, 0.55), (5 * math.cos(a + 1.57), z0)]
        cut(s, o, cream if i % 2 else pink, y - abs(i - 5) * 1.5, depth=10 if i % 2 else 7, bevel=3)
    if stage == 3:  # the shell's growth lines
        for r in (0.62, 0.82):
            for i in range(n):
                a = math.pi / 2 + (i - 5) * 0.262
                p = [(108 * r * math.cos(q), y - 12 - abs(i - 5) * 0.2, z0 + 178 * r * math.sin(q)) for q in (a - 0.12, a + 0.12)]
                s.tube(p, [1.0, 1.0], plain("#f0b45a"), 4)
    r = (13, 20, 27)[stage - 1]
    # the lower shell, a ribbed bowl
    for i in range(13):
        a = math.pi + math.pi * (i + 0.5) / 13
        blade(s, curve([(16 * math.cos(a), 4 + 10 * math.sin(a), 8), (62 * math.cos(a), 4 + 24 * math.sin(a), 16), (86 * math.cos(a), 4 + 30 * math.sin(a), 38 + 8 * R)], 4),
              [5, 6, 8, 9, 10, 10.5, 11, 11, 9], cream if i % 2 else pink, across=(-math.sin(a), math.cos(a), 0), fold=0.35)
    ball(s, 0, -4, 38 + r, r, pearl, 18, 10)
    s.lamp((0, -40, 44 + r), 1.6, 60, "#ffc0d8")
    for q in (-1, 1):
        for k in range(1 + stage):
            x, h = q * (78 + 9 * k), 58 - k * 11
            for a in (-0.7, 0.0, 0.8):
                s.tube(curve([(x, 4 - 9 * k, 0), (x + a * 4, 3 - 9 * k, h * 0.5), (x + a * h * 0.34, 2 - 9 * k, h * (1 - abs(a) * 0.2))], 3), np.linspace(4.2, 1.5, 7), plain(("#e8788a", "#f0986c", "#d8609a", "#40b0a8")[k % 4]), 6)
    with s.at(0, 0):
        portal(s, st, -30, 18, 24, 4, 9)


@monument("amurites", 0.4)
def orrery(s, st, stage):
    """Rings of gold turning round a captive star."""
    g, cz = gold("#eab53c"), 146
    z = terrace(s, st, 74, 40, 10, 8, 3)
    s.drum(0, 12, 24, 40, st.wall, z=z, n=12, taper=0.72)
    s.drum(0, 12, 21, 3, st.trim, z=z + 38, n=12)
    at_towers(s, st, [(-66, 6, 14, 78), (66, 6, 14, 78), (-44, 16, 12, 100), (44, 16, 12, 100)][:2 * min(stage, 2)])
    if stage == 1:
        ring(s, (0, 10, cz), (72, 0, 0), (0, 0, 72), 4.2, g, 26, math.pi * 1.08, math.pi * 1.92, 7)
        ball(s, 0, 10, 92, 10, plain("#8ad0ff", light=1.0), 12, 8)
        scaffold(s, -80, -50, -8, 20, 128)
        scaffold(s, 50, 80, -8, 20, 128)
        s.lamp((0, -8, 92), 1.0, 30, "#62bcff")
    else:
        s.tube([(0, 12, z + 40), (0, 12, cz - 74)], [6, 3], g, 7)
        ring(s, (0, 10, cz), (76, 0, 0), (0, 0, 76), 4.6, g, 44, k=7)
        ring(s, (0, 10, cz), (62, 0, 18), (6, 58, -14), 3.4, g, 40)
        r = 17 if stage == 2 else 23
        ball(s, 0, 10, cz, r, shine("#2a78e0", "#e8fbff", cz + 4, r), 18, 12)
        s.lamp((0, -20, cz), 2.0, 90, "#62bcff")
        if stage == 3:
            ring(s, (0, 10, cz), (30, 40, 40), (-52, 20, 20), 3.0, g, 40)
            for a, q, rr in ((0.7, 76, 6), (2.5, 76, 5), (4.0, 76, 7), (5.5, 76, 4)):
                ball(s, q * math.cos(a), 5, cz + q * math.sin(a), rr, plain(("#e8e2f4", "#f0a03c", "#7ad0f0", "#e07898")[int(rr) - 4]), 10, 6)
            for i in range(8):  # the star's points
                a = i * math.pi / 4
                c, q = math.cos(a), math.sin(a)
                L = 44 if i % 2 == 0 else 34
                s.plate([(r * 0.8 * c - 4 * q, cz + r * 0.8 * q + 4 * c), (L * c, cz + L * q), (r * 0.8 * c + 4 * q, cz + r * 0.8 * q - 4 * c)], shine("#58a8f0", "#f0fcff", cz, 46), -4, line=0.4)
    portal(s, st, -26, 20, 32, 4)


@monument("balseraphs", 0.2)
def mask(s, st, stage):
    """A laughing mask whose grin is the way in."""
    face, dark = gold("#f0c848"), plain("#4a1a4a")
    a, b = striped("#c4308a", "#f0c040", 16, 0.4), striped("#6a34a8", "#e85a9a", 16, 0.4)
    o = [(0, 12), (24, 18), (46, 40), (58, 74), (62, 112), (56, 142), (40, 158), (18, 150), (0, 144)]
    if stage == 1:  # one half stands
        cut(s, [(-x, z) for x, z in o], face, 14, 16, 5)
        s.box(28, 18, 56, 20, 60, wood("#8a5c38"), taper=0.9)
        scaffold(s, 6, 62, 0, 0, 132)
    else:
        cut(s, whole(o), face, 14, 16, 5)
    for q in (-1, 1):
        if stage == 1 and q == 1:
            continue
        # brow, eye, cheek
        cut(s, [(q * 12, 112), (q * 22, 124), (q * 38, 126), (q * 50, 112), (q * 38, 116), (q * 24, 115)], dark, -2, 3, 0.8)
        s.plate([(q * 15, 112), (q * 24, 120), (q * 37, 121), (q * 46, 112), (q * 37, 114), (q * 24, 114)][::1], glow(st, mid=0.5), -5, depth=0.4, line=0.3)
        s.lamp((q * 30, -14, 112), 0.7, 18, st.lamp)
        cut(s, [(q * 10, 130), (q * 26, 142), (q * 46, 136), (q * 52, 124), (q * 38, 132), (q * 24, 134)], st.roof2, -2, 5, 1.5)
        cut(s, [(q * 30, 92), (q * 38, 100), (q * 46, 92), (q * 38, 84)], plain("#e0508a"), -2, 4, 1.5)
    if stage > 1:
        cut(s, [(-7, 120), (7, 120), (12, 82), (0, 74), (-12, 82)], face, 0, 12, 4)
        grin = [(-46, 76), (-24, 60), (0, 55), (24, 60), (46, 76), (40, 48), (22, 27), (0, 21), (-22, 27), (-40, 48)]
        cut(s, grin, dark, -2, 3, 1)
        cut(s, [(x * 0.90, 50 + (z - 50) * 0.84) for x, z in grin], shine("#d8501e", "#fff0a0", 30, 46), -4.6, 0.6, 0)
        for i in range(-3, 4):
            s.plate([(i * 11 - 5, 62 + abs(i) * 3.6), (i * 11 + 5, 62 + abs(i + 0.4) * 3.6), (i * 11 + 4, 52 + abs(i) * 3.2), (i * 11 - 4, 52 + abs(i) * 3.2)], plain("#fff4dc"), -5, depth=1)
        s.lamp((0, -20, 36), 1.8, 46, st.lamp)
    if stage == 3:  # the fool's cap
        for pts, r, m in (([(-24, 14, 146), (-52, 12, 186), (-88, 6, 184), (-104, 2, 148)], 23, a), ([(24, 14, 146), (52, 12, 186), (88, 6, 184), (104, 2, 148)], 23, b), ([(0, 16, 148), (-4, 14, 196), (14, 10, 222), (38, 4, 212)], 22, b)):
            s.horn(pts, r, m, 9, 6, 0.75)
            ball(s, *pts[-1], 7, st.metal, 10, 7)
        for i in range(-4, 5):
            cut(s, [(i * 11 - 6, 158 - abs(i) * 2.2), (i * 11 + 6, 158 - abs(i) * 2.2), (i * 11, 140 - abs(i) * 2.4)], a if i % 2 else b, -3, 4, 1)
    for q in (-1, 1):
        for x, y, r, h in ((84, 4, 13, 34), (64, -14, 10, 24)):
            s.drum(q * x, y, r, h * 0.55, striped("#e8d8a8", "#d8558e", 9), n=10)
            s.prism(s.ngon(q * x, y, r * 1.2, 10), h * 0.8, a if q > 0 else b, taper=0.03, z=h * 0.55)
    for i in range(4):
        s.box(0, -8 - i * 4.4, 34 + i * 5, 4.6, (4 - i) * 3, st.trim)


@monument("bannor", 0.25)
def greatsword(s, st, stage):
    """A sword driven into the rock, the cathedral built round its point."""
    steel, edge, g = plain("#dfe6ee"), plain("#aebccc"), gold("#eab53c")
    Y, top = 6, (96, 150, 150)[stage - 1]
    for q in (-1, 1):  # the blade, ridged down the middle
        s.new()
        s.poly([(0, Y - 7, 10), (q * 15, Y, 10), (q * 17, Y, top), (0, Y - 7, top)], steel if q < 0 else edge, (0, Y + 20, 60))
    s.plate([(-3, 40), (3, 40), (3, top - 6), (-3, top - 6)], plain("#ffe8a0"), Y - 6.4, line=0.4)
    s.lamp((0, -14, top * 0.7), 0.9, 40, "#ffe0a0")
    for x, y, r, h in ((-34, 26, 30, 40), (34, 26, 30, 36), (0, 34, 34, 52), (-62, 20, 20, 24), (62, 18, 20, 22)):
        s.boulder(x, y, r, h, st.rock, seed=x + 90, n=8)
    if stage == 1:
        scaffold(s, -46, -18, -6, 24, 112)
        scaffold(s, 18, 46, -6, 24, 98)
    else:
        for q in (-1, 1):
            cut(s, [(0, 150), (q * 34, 153), (q * 58, 164), (q * 62, 176), (q * 50, 172), (q * 32, 167), (0, 168)], g, Y + 6, 15, 3)
        ball(s, 0, -9, 159, 8, plain("#e0302a"), 12, 8)
        s.tube([(0, Y, 166), (0, Y, 204 if stage == 3 else 178)], [6.5, 6], striped("#8a2420", "#5c1614", 7), 8)
    if stage == 3:
        ball(s, 0, Y, 212, 11, g, 14, 9)
        ring(s, (0, Y + 10, 160), (46, 0, 0), (0, 0, 46), 3.2, g, 36)
        for i in range(16):
            a = (i + 0.5) * math.pi / 8
            c, q = math.cos(a), math.sin(a)
            L = 74 if i % 2 else 62
            if 160 + L * q > 95:
                s.plate([(48 * c - 4 * q, 160 + 48 * q + 4 * c), (L * c, 160 + L * q), (48 * c + 4 * q, 160 + 48 * q - 4 * c)], plain("#ffd860"), Y + 12, depth=2, line=0.6)
    # the cathedral
    with s.at(0, -8):
        s.gable(40, 34, 38, 22, st.wall, st.roof, trim=st.trim)
        for q in (-1, 1):
            slit(s, st, q * 14, 10, 4, 20, -17.2)
        with s.at(0, 0):
            cut(s, disc(0, 44, 7, 14), glow(st, mid=0.5), -17.4, 1, 0.3)
    at_towers(s, st, [(-30, -10, 13, 82), (30, -10, 13, 82), (-54, 0, 12, 60), (54, 0, 12, 60)][:2 + 2 * (stage > 1)])
    portal(s, st, -25, 15, 27, 4, 9)


@monument("barbarian", 0.2)
def waraxe(s, st, stage):
    """An axe for a giant, planted haft down in the camp."""
    iron, bright, haft = rock("#7c8088"), plain("#c8ced4"), wood("#8a5c38", 5)
    s.tube([(0, 8, 0), (0, 8, (150, 214, 222)[stage - 1])], [8.5, 7.5], haft, 9)
    for z in range(20, 90, 12):
        s.drum(0, 8, 9.6, 3.6, plain("#b89060"), z=z, n=10)
    if stage == 1:
        scaffold(s, -34, -14, 0, 0, 142)
        scaffold(s, 14, 34, 0, 0, 142)
        cut(s, [(-50, 12), (-20, 26), (18, 14), (28, 34), (-10, 52), (-56, 40)], iron, -22, 8, 3)
    for q in (-1, 1)[:max(0, stage - 1)]:
        o = [(6, 140), (30, 132), (58, 108), (74, 118), (84, 146), (84, 176), (72, 204), (56, 214), (30, 190), (6, 182)]
        cut(s, [(q * x, z) for x, z in o], iron, 12, 15, 5)
        cut(s, [(q * x, z) for x, z in [(58, 108), (74, 116), (86, 146), (86, 176), (72, 206), (56, 214), (70, 186), (74, 160), (70, 134)]], bright, -1, 4, 1.5)
        cut(s, [(q * x, z) for x, z in [(24, 160), (38, 172), (54, 162), (38, 150)]], plain("#d8501e"), -2.6, 1.4, 0.6)
        s.lamp((q * 38, -16, 160), 0.8, 26, st.lamp)
    if stage > 1:
        s.box(0, 6, 24, 22, 46, plain("#6a4a34"), z=138)
        for z in (142, 158, 174):
            s.box(0, 5, 26, 24, 3, plain("#c8a878"), z=z)
    if stage == 3:
        with s.at(0, -8, 150):  # a bull's skull lashed to the head
            bone_ = plain("#e8dcc0")
            cut(s, [(-14, 24), (14, 24), (15, 10), (8, -4), (6, -20), (-6, -20), (-8, -4), (-15, 10)], bone_, 0, 9, 3)
            for q in (-1, 1):
                cut(s, [(q * 4, 8), (q * 10, 12), (q * 11, 6), (q * 6, 3)], plain("#ff7a28", light=1.0), -9, 0.4, 0)
                s.horn([(q * 12, -4, 20), (q * 30, -6, 22), (q * 42, -8, 34), (q * 40, -9, 50)], 6, bone_, 7, 5)
    # the camp's palisade and halls
    for i in range(15):
        a = math.pi * (1.06 + 0.88 * i / 14)
        x, y = 74 * math.cos(a), 6 + 34 * math.sin(a)
        if abs(x) > 14:
            h = 26 + 7 * math.sin(i * 2.3)
            s.prism(s.ngon(x, y, 5.4, 6), h, haft)
            s.prism(s.ngon(x, y, 5.4, 6), 9, plain("#c09a68"), taper=0.03, z=h)
    at_towers(s, st, [(-66, 12, 16, 64), (66, 12, 16, 64)])
    for q in (-1, 1):
        s.horn([(q * 14, -30, 0), (q * 24, -34, 24), (q * 16, -36, 50), (q * 3, -36, 60)], 6, plain("#e8dcc0"), 7, 5)
    s.flame(0, -26, 6, 2.6, 1.8)
    for q in (-1, 1):
        s.box(q * 5, -24, 14, 4, 4, wood("#54381f"), z=1)


@monument("brood", 0.45)
def spider(s, st, stage):
    """A queen in her crown and pearls above the draped Royal Loom."""
    hide_, belly, eye = rock("#42304f"), rock("#9a285a"), plain("#ff467b", light=1.0)
    silk, thread = plain("#ffefef"), gold("#ffc659")
    s.lathe(0, 14, 0, [(56, 0), (58, 14), (50, 34), (34, 56), (18, 70), (0, 76)], rock("#8f7fa2"), 14)
    for i in range(9):
        a = math.pi * (1 + (i + 0.5) / 9)
        s.tube([(57 * math.cos(a), 14 + 57 * math.sin(a), 4), (48 * math.cos(a), 14 + 48 * math.sin(a), 38), (12 * math.cos(a), 14 + 12 * math.sin(a), 74)], [1, 0.9, 0.7], silk, 4)
    # Silk swags. The pearls follow the two hems down to the entrance.
    for q in (-1, 1):
        cut(s, [(q*x, z) for x, z in [(0, 74), (18, 69), (46, 53), (57, 30), (55, 10), (34, 26), (15, 46)]],
            rock("#ac184f"), -39, 3, 1.4)
        for dz in (0, 10):
            path = curve([(0, -44, 75), (q*17, -44, 48 + dz), (q*39, -44, 33 + dz), (q*56, -44, 28 + dz)], 4)
            s.tube(path, [1.5] * len(path), thread, 5)
            if not dz:
                for x, y, z in path[1::2]:
                    ball(s, x, y - 2, z - 3, 3.2, silk, 9, 6)
    lift = (0, 112, 132)[stage - 1]
    if stage == 1:
        for x, y, r in ((-26, -30, 11), (28, -32, 12), (-54, -14, 13), (54, -12, 11), (0, 14, 22)):
            ball(s, x, y, (r if x else 88), r, silk, 12, 8, 1.2)
        for q in (-1, 1):
            for x, h in ((84, 92), (62, 120)):
                s.horn([(q * x, 20, 0), (q * (x + 10), 20, h * 0.6), (q * (x - 14), 18, h)], 6, hide_, 6, 5)
                s.tube([(q * (x - 14), 18, h), (0, 14, 104)], [0.7, 0.7], silk, 4)
    else:
        k = 0.86 if stage == 2 else 1.0
        ball(s, 0, 44, lift + 34 * k, 48 * k, belly, 18, 11, 0.92)
        ball(s, 0, 2, lift, 25 * k, hide_, 14, 9, 0.85)
        ball(s, 0, -22, lift - 7, 18 * k, hide_, 14, 9, 0.9)
        for x, z, r in ((-5, 0, 4.2), (5, 0, 4.2), (-12, 5, 3), (12, 5, 3), (-4, 9, 2.6), (4, 9, 2.6), (-9, 12, 2), (9, 12, 2)):
            ball(s, x * k, -39 * k + abs(x) * 0.5, lift - 6 + z * k, r, eye, 8, 5)
        s.lamp((0, -52, lift), 1.3, 32, "#ff5080")
        # The diadem sits above her eyes, in front of the raised abdomen.
        with s.at(0, -34, lift + 8):
            cut(s, whole([(0, 0), (17, 0), (25, 27), (12, 16), (0, 43)]), thread, 0, 5, 2)
            cut(s, [(0, 8), (7, 18), (0, 30), (-7, 18)], shine("#9a023a", "#ff9e9e", 21, 7), -5.2, 2, 1)
            for x in range(-15, 16, 6):
                ball(s, x, -7, 3, 2.9, silk, 8, 5)
        for q in (-1, 1):
            for i in range(7):
                t = i / 6
                ball(s, q*(8 + 31*t)*k, (1 + 17*t*t)*k, lift + (54 + 13*t*t)*k, 3.6, silk, 8, 5)
        for q in (-1, 1):
            s.horn([(q * 6, -36 * k, lift - 14), (q * 12, -44, lift - 26), (q * 4, -46, lift - 42)], 5, silk, 6, 4)
            for x0, y0, kx, ky, kz, fx, fy in ((14, -14, 62, -38, 168, 72, -44), (18, -4, 88, -14, 190, 104, -20), (18, 6, 92, 16, 206, 111, 12), (14, 14, 66, 34, 214, 90, 34)):
                kz = kz if stage == 3 else kz * 0.84
                s.tube(curve([(q * x0, y0, lift + 2), (q * kx * 0.55, (y0 + ky) / 2, (lift + kz) / 2 + 12), (q * kx, ky, kz), (q * (kx + fx) / 2 + q * 7, (ky + fy) / 2, kz * 0.52), (q * fx, fy, 0)], 4),
                       [6.5, 6.5, 6.4, 6.2, 6.0, 6.0, 6.6, 7.4, 7.0, 5.4, 4.6, 4.0, 3.6, 3.0, 2.4, 1.6, 0.4], hide_, 7)
                s.tube([(q * kx, ky, kz + 5), (q * (kx + 3), ky, kz + 17)], [2.4, 0], silk, 5)
        if stage == 3:  # the mark on her back
            cut(s, [(-9, 176), (9, 176), (3, 164), (9, 152), (-9, 152), (-3, 164)], plain("#ff70e8"), -2, 0.8, 0)
            for q in (-1, 1):
                for a, b in (((66, 34, 200), (30, 14, 60)), ((90, 16, 190), (44, 10, 40))):
                    s.tube([(q * a[0], a[1], a[2]), (q * b[0], b[1], b[2])], [0.6, 0.6], silk, 4)
    portal(s, st, -42, 20, 30, 3)


@monument("calabim", 0.35)
def chalice(s, st, stage):
    """A cup of black iron and gold, brimming."""
    iron, g, blood = rock("#4c3a46"), gold("#c89a4a"), plain("#c01828")
    z = terrace(s, st, 86, 50, 10, 8, 2)
    s.lathe(0, 10, z, [(38, 0), (36, 5), (18, 13), (10, 26), (9, 40), (16, 46), (17, 53), (10, 60), (11, 70)], iron, 18)
    s.lathe(0, 10, z + 44, [(16, 0), (20, 4), (20, 7), (16, 11)], g, 18)
    b = z + 68
    full = [(11, 0), (34, 10), (58, 34), (70, 64), (74, 96), (80, 104)]
    for q in (-1, 1):
        at_towers(s, st, [(q * 78, 6, 11, 74), (q * 60, 22, 11, 96)][:min(stage, 2)])
    if stage == 1:
        s.lathe(0, 10, b, full[:3], iron, 18)
        for i, (a, h) in enumerate(((3.5, 34), (4.1, 18), (5.0, 30), (5.8, 42), (0.3, 30), (2.6, 24))):
            c, q = math.cos(a), math.sin(a)
            blade(s, [(58 * c, 10 + 58 * q, b + 33), (66 * c, 10 + 66 * q, b + 33 + h * 0.6), (69 * c, 10 + 69 * q, b + 33 + h)], [12, 9, 3], iron, across=(-q, c, 0))
        scaffold(s, -84, -52, -20, 0, 142)
        scaffold(s, 52, 84, -20, 0, 128)
    else:
        s.lathe(0, 10, b, full, iron, 24)
        s.lathe(0, 10, b + 96, [(75, 0), (82, 3), (83, 9), (76, 10)], g, 24)
        s.lathe(0, 10, b + 40, [(62.5, 0), (66, 3), (66.5, 7)], g, 24)
        for i in range(7):
            a = math.pi * (1 + (i + 0.5) / 7)
            c, q = math.cos(a), math.sin(a)
            ball(s, 70 * c, 10 + 70 * q, b + 58, 6, plain("#e8304a"), 9, 6)
        level = b + (92 if stage == 2 else 104)
        s.new()
        o = s.ngon(0, 10, 72 if stage == 2 else 76, 28)
        s.poly([(*p, level) for p in o], shine("#8a0c1c", "#ff6a50", level, 90) if stage == 3 else plain("#8a1424"), (0, 10, 0), line=0.4)
        if stage == 3:
            s.lamp((0, -40, level + 8), 1.7, 80, "#ff4a40")
            for a, l, w in ((3.75, 58, 5), (4.25, 86, 7), (4.75, 44, 5), (5.35, 74, 6), (5.8, 38, 4)):  # it runs down the side
                c, q = math.cos(a), math.sin(a)
                prof = lambda dz: np.interp(dz, [p[1] for p in full], [p[0] for p in full]) + 5
                pts = [(prof(104 - t) * c, 10 + prof(104 - t) * q, b + 106 - t) for t in np.linspace(0, l, 7)]
                s.tube(pts, list(np.linspace(w, w * 0.6, 6)) + [w * 0.9], blood, 7, line=0.5)
    if stage > 1:
        for q in (-1, 1):  # bats' wings for handles
            w = [(q * 16, z + 40), (q * 40, z + 66), (q * 70, z + 78), (q * 100, z + 72), (q * 90, z + 58), (q * 92, z + 40), (q * 74, z + 46), (q * 66, z + 26), (q * 50, z + 38), (q * 34, z + 22)]
            cut(s, w, plain("#6d1c34"), -4, 4, 1.2)
            for e in (3, 5, 7, 9):
                s.tube([(q * 16, -9, z + 40), (w[e][0], -9, w[e][1])], [2.0, 1.2], iron, 5)
    portal(s, st, -24, 18, 26, 3)


@monument("clan_of_embers", 0.3)
def torch(s, st, stage):
    """A fist of stone out of the ground, holding up the fire."""
    skin, dark, iron = fading("#8a5a3c", "#c08a5c", 10, 160), rock("#5a4034"), gold("#8a6a54", rivets=9)
    for x, y, r, h in ((-40, 20, 28, 30), (42, 20, 28, 26), (0, 34, 34, 34), (-70, 12, 18, 20), (72, 10, 18, 18)):
        s.boulder(x, y, r, h, st.rock, seed=x + 200, n=8)
    s.prism(s.ngon(0, 14, 34, 10, math.pi / 10), 74, skin, taper=0.88)
    s.prism(s.ngon(0, 14, 39, 10, math.pi / 10), 26, iron, z=34, taper=0.96)
    for i in range(10):
        a = math.pi / 10 + i * math.pi / 5
        s.horn([(37 * math.cos(a), 14 + 37 * math.sin(a), 47), (50 * math.cos(a), 14 + 50 * math.sin(a), 52)], 5, plain("#d8c4a0"), 6, 2)
    z = 74
    if stage == 1:
        s.box(0, 16, 74, 44, 26, dark, z=z, taper=0.94)
        scaffold(s, -60, -26, -16, 0, 122)
        scaffold(s, 26, 60, -16, 0, 122)
    else:
        s.prism([(-36, -2), (-28, -12), (24, -12), (36, 4), (34, 34), (-34, 34)], 70, dark, z=z - 4, taper=1.04)
        for i in range(4):  # the fingers wrap round the haft, the knuckles to the left
            zz, w = z + 8 + i * 16.4, 9.2 - abs(i - 1.6) * 0.5
            s.tube(curve([(-34, 14, zz + 1), (-41, -8, zz + 1), (-28, -23, zz), (2, -26, zz - 1), (24, -21, zz - 1)], 3), [w * 0.9, w, w * 1.08, w * 1.14, w * 1.14, w * 1.1, w * 1.05, w * 1.02, w, w * 0.98, w * 0.96, w * 0.9, w * 0.6], skin, 9)
            s.plate([(17, zz - 5), (26, zz - 5), (27, zz + 3), (17, zz + 4)], plain("#efe0bc"), -28, depth=1.5)
        s.tube(curve([(40, 8, z + 6), (45, -14, z + 26), (34, -32, z + 48), (12, -37, z + 62)], 4), [13, 13, 12.5, 12.4, 12.2, 12, 11.6, 11.4, 11.2, 11, 10.6, 10, 7], skin, 9)
        s.plate([(4, z + 58), (15, z + 53), (18, z + 61), (6, z + 68)], plain("#efe0bc"), -47, depth=1.5)
    if stage > 1:
        s.tube([(0, 10, z + 60), (0, 10, z + 84)], [11, 12], wood("#6d4426", 5), 9)
        s.prism(s.ngon(0, 10, 18, 10), 20, iron, z=z + 78, taper=1.85)
        s.box(0, 14, 0.1, 0.1, 0.1, dark)
        for i in range(10):
            a = i * math.pi / 5
            s.tube([(31 * math.cos(a), 10 + 31 * math.sin(a), z + 94), (37 * math.cos(a), 10 + 37 * math.sin(a), z + 106)], [3, 0], iron, 5)
        if stage == 2:
            s.flame(0, 4, z + 94, 4.0, 1.8)
        else:
            for x, k in ((-17, 6.0), (18, 5.6)):
                s.flame(x, 6, z + 92, k, 0)
            s.flame(0, 0, z + 90, 8.6, 0)
            s.lamp((0, -14, z + 116), 2.4, 90, "#ff7a28")
    else:
        s.flame(0, -2, z + 26, 2.4, 1.2)
    at_towers(s, st, [(-68, 2, 13, 56), (68, 2, 13, 56), (-88, 0, 11, 40), (88, 0, 11, 40)][:2 * min(stage, 2)])
    portal(s, st, -20, 20, 28, 4)


@monument("dawn_knights", 0.25)
def helm(s, st, stage):
    """A knight's helm of gilded steel, the light coming out through the visor."""
    steel, g, red = plain("#dcdfe4"), gold("#f0bc40", rivets=9), plain("#c8342c")
    lines = slate("#dfe2e8", row=60, w=17)
    z0, n = 14, 14
    terrace(s, st, 116, 44, 14, 7, 2)
    r = 58
    top = (74, 112, 112)[stage - 1]
    s.lathe(0, 16, z0, [(62, 0), (60, 6), (r - 4, 12), (r, 40), (r, 74)][:5], lines, n * 2)
    s.lathe(0, 16, z0 + 4, [(61, 0), (63, 3), (61, 7)], g, n * 2)
    front = 16 - r - 1.5
    if stage == 1:
        for x in range(-48, 49, 16):
            s.box(x, 16 - math.sqrt(max(0, r * r - x * x)) * 0.9, 1.6, 1.6, 44, BEAM, z=z0 + 60)
        scaffold(s, -64, -34, -34, 0, 126)
        scaffold(s, 34, 64, -34, 0, 110)
    else:
        s.lathe(0, 16, z0 + 74, [(r, 0), (r, 38), (r * 0.94, 52), (r * 0.74, 66), (r * 0.40, 76), (0, 80)], lines, n * 2)
        s.lathe(0, 16, z0 + 110, [(r + 0.6, 0), (r + 3, 3), (r + 0.4, 7)], g, n * 2)
        for i in range(-6, 7):  # the visor's slit follows the curve
            a0, a1 = -math.pi / 2 + (i - 0.5) * 0.17, -math.pi / 2 + (i + 0.5) * 0.17
            p = lambda a, rr, z: (rr * math.cos(a), 16 + rr * math.sin(a), z)
            for lo, hi, rr, m in ((88, 104, r + 1.6, g), (91.5, 100.5, r + 2.2, glow(st, mid=0.5))):
                if m is not g and i == 0:
                    continue
                s.new()
                s.poly([p(a0, rr, z0 + lo), p(a1, rr, z0 + lo), p(a1, rr, z0 + hi), p(a0, rr, z0 + hi)], m, (0, 16, z0 + 90), line=0.6 if m is g else 0.2)
        s.lamp((-22, -58, z0 + 96), 1.0, 26, st.lamp)
        s.lamp((22, -58, z0 + 96), 1.0, 26, st.lamp)
        for q in (-1, 1):
            for i in range(3):
                for j in range(4):
                    a = -math.pi / 2 + q * (0.30 + i * 0.20)
                    s.plate([((r + 1) * math.cos(a) + dx, z0 + 48 + j * 9 + dz) for dx, dz in ((-1.4, 0), (1.4, 0), (1.4, 4), (-1.4, 4))], plain("#3a3530"), 16 + (r + 1) * math.sin(a) - 0.6, line=0.2)
    s.plate([(-6, 40), (6, 40), (6, top + 6), (0, top + 16), (-6, top + 6)], g, front, depth=3)
    if stage == 3:
        s.lathe(0, 16, z0 + 151, [(16, 0), (15, 5), (9, 9), (0, 11)], g, 14)
        for row, y in ((1, 20), (0, 10)):  # the crest
            for i in sorted(range(9), key=lambda i: -abs(i - 4)):
                u = (i - 4) / 4
                L = 66 - 20 * abs(u) - row * -6
                a = math.radians(90 - 62 * u)
                c, q = math.cos(a), math.sin(a)
                blade(s, curve([(3 * u, y, z0 + 156), (L * 0.55 * c, y - 2, z0 + 156 + L * 0.72 * q), (L * 1.12 * c + 8 * u, y, z0 + 150 + L * q)], 3), [3, 5, 7.5, 8.5, 8, 5, 0.6], g if (i + row) % 2 else red)
    at_towers(s, st, [(-82, 4, 14, 70), (82, 4, 14, 70)] if stage > 1 else [(-84, 2, 12, 46), (84, 2, 12, 46)])
    portal(s, st, front - 4, 20, 36, 4, 9)


WOLF = [(-94, 0), (-102, 14), (-92, 28), (-72, 30), (-74, 58), (-64, 90), (-46, 118), (-31, 138), (-27, 154), (-46, 162), (-62, 182), (-36, 181), (-14, 185), (6, 203), (22, 225), (35, 231), (39, 222), (30, 205),
        (19, 187), (24, 181), (43, 199), (54, 197), (45, 179), (30, 163), (24, 149), (36, 131), (50, 110), (54, 84), (46, 58), (46, 22), (60, 12), (60, 0), (22, 0), (24, 26), (14, 48), (4, 34), (14, 12), (14, 0)]


@monument("doviello", 0.2)
def wolf(s, st, stage):
    """A wolf cut from the mountain, howling."""
    fur, light, snow = fading("#5c5654", "#a29a92", 0, 230), fading("#8f867c", "#d8d0c4", 40, 220), plain("#eef3f7")
    o = [(x * 0.98 + 14, 8 + z * 0.95) for x, z in WOLF]
    for x, y, r, h in ((-52, 40, 34, 60), (50, 44, 36, 84), (84, 30, 22, 44), (-86, 28, 22, 34), (0, 50, 36, 70)):
        s.boulder(x, y, r, h, st.rock, top=snow, seed=x + 300, n=8)
    if stage == 1:
        cut(s, below(o, 92), fur, 18, 30, 6)
        s.box(4, 6, 54, 24, 22, fur, z=88, taper=0.8)
        scaffold(s, -70, -40, -18, 0, 126)
        scaffold(s, 34, 66, -18, 0, 126)
    else:
        cut(s, o, fur, 18, 30, 6)
        t = lambda pts: [(x * 0.98 + 14, 8 + z * 0.95) for x, z in pts]
        cut(s, t([(24, 146), (42, 122), (49, 90), (41, 62), (34, 82), (28, 68), (22, 92), (13, 82), (10, 110), (-2, 112), (2, 132), (10, 150)]), light, -11, 5, 2)  # the ruff
        cut(s, t([(-30, 159), (-45, 166), (-56, 180), (-36, 177), (-22, 168)]), light, -11, 4, 1.5)
        s.plate(t([(-5, 180), (5, 188), (6, 181)]), plain("#ffd050", light=1.0), -12.6, line=0.3)
        s.lamp((22, -20, 192), 0.8, 16, st.lamp)
        if stage == 3:
            for pts in ([(-62, 92), (-46, 120), (-28, 142), (-22, 138), (-40, 112), (-54, 86)], [(-92, 24), (-70, 28), (-72, 44), (-66, 40), (-62, 24), (-80, 18)], [(-34, 180), (-14, 184), (6, 202), (7, 195), (-11, 178)]):
                cut(s, t(pts), snow, -11.5, 3.4, 1.2)  # snow on its back
            for z, x0 in ((46, -58), (62, -56), (78, -50)):
                s.plate(t([(x0, z), (x0 + 16, z + 7), (x0 + 15, z + 4), (x0 + 1, z - 3)]), rock("#554f4b"), -12.4, line=0.2)
            ring(s, (14 + 2, 2, 8 + 0.95 * 144), (28, -3, 4), (0, 20, -5), 3.4, gold("#c89a4a"), 24)
        else:
            scaffold(s, 58, 84, -14, 0, 168)
    cut(s, [(x * 0.98 + 14, 8 + z * 0.95) for x, z in [(-66, 4), (-70, 30), (-58, 58), (-34, 66), (-12, 54), (-2, 32), (-4, 4)]], light if stage == 1 else fur, -11, 7, 3)  # the haunch
    with s.at(-22, 0):
        portal(s, st, -20, 20, 36, 4)
        for q in (-1, 1):
            s.horn([(q * 14, -26, 0), (q * 22, -28, 24), (q * 15, -30, 46), (q * 3, -30, 56)], 5, plain("#efe6d0"), 7, 5)


@monument("elohim", 0.25)
def bell(s, st, stage):
    """A bell the size of a temple in its gate."""
    g, post, red = gold("#e0aa3c"), wood("#c0543a", 40), plain("#e8d29a")
    z = terrace(s, st, 150, 46, 10, 7, 2)
    H = 150
    for q in (-1, 1):
        s.drum(q * 60, 10, 12, 8, st.trim, z=z, n=12)
        s.drum(q * 60, 10, 8, (H if stage > 1 else 96), post, z=z + 6, n=12)
    bz, br = (z + 2, 34) if stage == 1 else (z + 34, 36)
    s.lathe(0, 10, bz, [(br * 1.12, 0), (br * 1.10, 5), (br * 0.94, 12), (br * 0.84, 40), (br * 0.72, 62), (br * 0.40, 76), (0, 80)], g, 20)
    for h, rr in ((14, 0.95), (44, 0.84)):
        s.lathe(0, 10, bz + h, [(br * rr, 0), (br * rr + 2, 2), (br * rr, 4)], plain("#8a6420"), 20)
    cut(s, disc(0, bz + 30, 7, 12), plain("#fff0b0"), 10 - br * 0.92, 1.5, 0.6)
    if stage == 1:
        scaffold(s, -74, -46, -6, 14, 124)
        scaffold(s, 46, 74, -6, 14, 124)
    else:
        s.box(0, 10, 152, 12, 9, post, z=z + H - 22)
        s.box(0, 10, 16, 8, 16, post, z=z + H - 38)
        ring(s, (0, 10, bz + 82), (6, 0, 0), (0, 0, 6), 2, plain("#8a6420"), 14)
        eaves(s, st, 0, 10, z + H - 2, 176, 44)
        s.lamp((0, -20, z + 24), 1.3, 46, st.lamp)
        if stage == 3:
            s.box(0, 10, 84, 22, 16, st.wall, z=z + H + 22)
            for x in (-28, -14, 0, 14, 28):
                with s.at(x, -1.2):
                    slit(s, st, 0, z + H + 25, 6, 10)
            eaves(s, st, 0, 10, z + H + 36, 108, 32)
            s.tube([(0, 10, z + H + 54), (0, 10, z + H + 72)], [2.4, 0], g, 6)
            ball(s, 0, 10, z + H + 58, 4, g, 8, 6)
    for q in (-1, 1):
        for y, x in ((-26, 40), (-20, 88)):
            s.box(q * x, y, 5, 5, 14, st.trim)
            s.box(q * x, y, 7, 7, 7, glow(st, mid=0.5), z=14)
            with s.at(q * x, y):
                s.hip(8, 8, 5, st.roof, z=21, over=1.5)
            s.lamp((q * x, y - 5, 18), 0.6, 14, st.lamp)
    cherry = leaves("#eba2bc")
    for x, y, r in ((-94, 8, 15), (96, 10, 16), (-80, 26, 13), (82, 28, 12)):
        s.drum(x, y, 2, r, wood("#5a3f34"), n=6)
        s.bush(x, y, r, r * 0.7, cherry, r)
    for i in range(5):
        s.box(0, -16 - i * 4.6, 40 + i * 5, 4.8, (5 - i) * 2.8, st.trim)


def eaves(s, st, x, y, z, w, d):
    """A long tiled roof, its corners turned up."""
    with s.at(x, y, z):
        s.box(0, 0, w * 0.92, d * 0.8, 4, wood("#8a3a2a"), z=-2)
        s.hip(w * 0.92, d, d * 0.52, st.roof, over=3, flat=0.62)
        for q in (-1, 1):
            for e in (-1, 1):
                s.horn([(q * w * 0.40, e * d * 0.44, 2), (q * w * 0.50, e * d * 0.58, 1), (q * w * 0.56, e * d * 0.66, 10)], 3.0, gold("#e0aa3c"), 6, 3)


@monument("fey_court", 0.4)
def lotus(s, st, stage):
    """A flower opening over the court."""
    outer, inner, stem = fading("#b8305e", "#ff9ac0", 60, 170), fading("#e05088", "#ffe0ec", 70, 180), wood("#7a8a4a", 5)
    for i in range(9):  # roots, and the court's hall between them
        a = math.pi * (1 + (i + 0.5) / 9) if i < 9 else 0
        s.horn([(12 * math.cos(a), 14, 70), (34 * math.cos(a), 14 + 26 * math.sin(a), 40), (62 * math.cos(a), 14 + 46 * math.sin(a), 0)], 9, stem, 7, 5, 0.6)
    s.lathe(0, 16, 0, [(40, 0), (34, 20), (20, 46), (16, 74)], stem, 14)
    k = (0.30, 0.68, 1.0)[stage - 1]
    base = 70
    grown = 0.68 if stage == 1 else 1.0
    for row, (n, L, m, off, spread) in enumerate(((10, 118, outer, 0.0, 1.0), (9, 112, inner, 0.33, 0.68), (7, 92, inner, 0.1, 0.36))):
        L *= grown
        for i in sorted(range(n), key=lambda i: -math.sin(2 * math.pi * i / n + off)):
            a = 2 * math.pi * i / n + off
            c, q = math.cos(a), math.sin(a)
            r = L * k * spread
            h = L * (1.18 - 0.62 * k * spread) * (0.55 if row and q < -0.3 and stage > 1 else 1)
            p = curve([(8 * c, 16 + 8 * q, base), (r * 0.52 * c + 14 * c, 16 + (r * 0.52 + 14) * q * 0.8, base + h * 0.30), (r * 0.92 * c + 8 * c, 16 + (r * 0.92 + 8) * q * 0.8, base + h * 0.72), (r * c * 0.98, 16 + r * q * 0.8, base + h)], 4)
            blade(s, p, [w * (0.62 + 0.38 * k) for w in (5, 9, 13, 16, 18.5, 20, 20, 19, 17, 14, 10, 5, 0.6)], m, across=(-q, c, 0), fold=0.30)
    if stage > 1:
        r = 13 if stage == 2 else 19
        ball(s, 0, 8, base + 34 + r, r, shine("#f0c020", "#ffffd8", base + 38 + r, r), 16, 10)
        s.lamp((0, -20, base + 46), 2.0, 80, "#fff07a")
    if stage == 3:
        g = np.random.default_rng(4)
        for i in range(16):
            ball(s, g.uniform(-76, 76), -20, g.uniform(150, 226), 1.8, plain("#ffffa0", light=1.0), 6, 4)
    for x, y, r in ((-78, 6, 15), (80, 8, 16), (-54, -18, 10), (56, -18, 10), (-94, -6, 9), (96, -8, 9))[:2 + 2 * stage]:
        with s.at(x, y):
            st.tower(s, st, 0, 0, r, r * 3.6)
    portal(s, st, -26, 20, 32, 3, 9)


@monument("free_city", 0.18)
def windmill(s, st, stage):
    """A mill over the burghers' roofs."""
    brick, cloth = stone("#c0603f", h=3.6, w=7, contrast=0.8), plain("#fbf2dc")
    z = terrace(s, st, 92, 48, 14, 8, 2)
    H = (84, 116, 124)[stage - 1]
    s.prism(s.ngon(0, 16, 38, 8, math.pi / 8), H, brick, taper=0.66, z=z)
    s.prism(s.ngon(0, 16, 47, 8, math.pi / 8), 5, st.trim, z=z + 42)
    for i in range(8):
        a = math.pi / 8 + i * math.pi / 4
        s.tube([(46 * math.cos(a), 16 + 46 * math.sin(a), z + 47), (46 * math.cos(a), 16 + 46 * math.sin(a), z + 56)], [1, 1], plain("#fbf2dc"), 4)
    for dz, w in ((56, 7), (80, 6)):
        for f in (0, 45, -45):
            with s.at(0, 16, 0, f):
                r = 38 * (1 - 0.34 * dz / H) * math.cos(math.pi / 8)
                if dz < H - 10:
                    slit(s, st, 0, z + dz, w, 13, -r - 0.6)
    if stage == 1:
        scaffold(s, -48, -16, -30, 0, 122)
        scaffold(s, 16, 48, -30, 0, 122)
    else:
        s.lathe(0, 16, z + H, [(28, 0), (30, 4), (27, 14), (17, 28), (5, 38), (0, 42)], slate("#c23a2c", row=4, w=5), 16)
        ball(s, 0, 16, z + H + 42, 3, st.metal, 8, 6)
        hz, hy = z + H - 4, -24
        s.tube([(0, 10, hz), (0, hy - 8, hz)], [5, 6], wood("#6d4426", 5), 8)
        for i in range(4):
            if stage == 2 and i in (0, 3):
                continue
            a = math.radians(28 + 90 * i)
            c, q = math.cos(a), math.sin(a)
            P = lambda u, v: (u * c - v * q, hz + u * q + v * c)
            L = 88
            s.plate([P(16, 2), P(L, 2), P(L, 21), P(16, 17)], cloth, hy, depth=1.2)
            for u in np.linspace(18, L - 1, 7):
                s.tube([(P(u, 1)[0], hy - 2.4, P(u, 1)[1]), (P(u, 21)[0], hy - 2.4, P(u, 21)[1])], [0.9, 0.9], wood("#a8482e"), 4)
            s.tube([(P(16, 11)[0], hy - 2.4, P(16, 11)[1]), (P(L, 11)[0], hy - 2.4, P(L, 11)[1])], [0.9, 0.9], wood("#a8482e"), 4)
            s.tube([(P(0, 0)[0], hy - 3, P(0, 0)[1]), (P(L + 3, 0)[0], hy - 3, P(L + 3, 0)[1])], [2.8, 1.8], wood("#6d4426", 5), 6)
        ball(s, 0, hy - 8, hz, 6, st.metal, 10, 7)
    at_towers(s, st, [(-72, 0, 22, 62), (72, 0, 22, 60), (-50, 4, 18, 78), (50, 4, 18, 74), (-94, -2, 16, 42), (94, -4, 16, 40)][:2 + 2 * min(stage, 2)])
    portal(s, st, -24, 20, 30, 4, 9)


@monument("free_companies", 0.18)
def coin(s, st, stage):
    """The company's pay: one coin, and the swords it buys."""
    g, bright, shadow = gold("#dfa430"), gold("#f8cc58"), gold("#a8741c")
    cz, R, Y = 132, 74, 10
    steel = plain("#d4dbe2")
    if stage == 3:
        for q in (-1, 1):
            d = np.array([q * 0.60, 0.80])
            p = np.array([-d[1], d[0]])
            c = np.array([0, cz])
            P = lambda u, v: tuple(c + d * u + p * v)
            cut(s, [P(-60, -7), P(112, -7), P(126, 0), P(112, 7), P(-60, 7)], steel, Y + 16, 6, 2.5)
            cut(s, [P(-96, -24), P(-88, -24), P(-88, 24), P(-96, 24)], g, Y + 4, 8, 2)
            s.tube([(*P(-94, 0)[:1], Y, P(-94, 0)[1]), (*P(-122, 0)[:1], Y, P(-122, 0)[1])], [4.6, 4.2], striped("#7a2a22", "#4a1814", 6), 7)
    o = disc(0, cz, R, 40)
    lim = 118 if stage == 1 else 999
    clip = (lambda q: below(q, lim)) if stage == 1 else (lambda q: q)
    cut(s, clip(o), g, Y + 12, 20, 4)
    cut(s, clip(disc(0, cz, R - 9, 40)), shadow, Y - 8, 0.8, 0)
    for i in range(40):
        a = 2 * math.pi * i / 40
        if cz + (R - 4) * math.sin(a) < lim - 3:
            ball(s, (R - 4.5) * math.cos(a), Y - 9, cz + (R - 4.5) * math.sin(a), 2.2, bright, 6, 4)
    if stage > 1:
        head = [(-26, 82), (-20, 98), (-30, 112), (-34, 134), (-28, 156), (-10, 168), (12, 166), (24, 154), (27, 142), (36, 126), (28, 122), (30, 114), (26, 108), (27, 98), (14, 96), (12, 82), (20, 76), (-32, 76)]
        cut(s, head, bright, Y - 8, 9, 3)
        for i in range(8):  # laurel
            a = math.radians(20 + i * 21)
            c, q = math.cos(a), math.sin(a)
            x, z = 0 + 33 * c - 2, 136 + 31 * q
            cut(s, [(x - 6 * q, z + 6 * c), (x + 4 * c, z + 4 * q), (x + 5 * q, z - 5 * c), (x - 3 * c, z - 3 * q)], g, Y - 14, 5, 1.2)
        s.plate([(14, 132), (21, 134), (20, 130)], shadow, Y - 17.4, line=0.2)
    else:
        scaffold(s, -78, -44, -10, 0, 148)
        scaffold(s, 44, 78, -10, 0, 148)
    for x, w in ((-46, 26), (46, 26), (0, 84)):
        s.box(x, 6, w, 34, 58 if x else 50, st.wall, taper=0.95)
        s.box(x, 6, w + 3, 37, 3, st.trim, z=56 if x else 48)
        s.merlons([(x - w / 2, -12), (x + w / 2, -12)], 59 if x else 51, st.wall, size=5, gap=3.4, h=5, thick=3, closed=False)
    for x in (-46, 46):
        slit(s, st, x, 22, 4, 16, -12.2)
    at_towers(s, st, [(-76, 0, 17, 62), (76, 0, 17, 62)])
    for x, c in ((-26, "#c4543a"), (28, "#e0b040")):  # the recruiters' tents
        s.prism(s.ngon(x, -34, 11, 8), 12, striped("#f4e6c8", c, 7, 0.0), taper=0.05, z=8)
        s.prism(s.ngon(x, -34, 9, 8), 8, plain("#f4e6c8"))
    portal(s, st, -14, 22, 36, 4)


@monument("grigori", 0.25)
def clock(s, st, stage):
    """The clock of a people who ask no god the hour."""
    H, cz, w = (92, 158, 158)[stage - 1], 116, 78
    timber = wood("#7a4f30", 5)
    z = 0
    s.box(0, 14, w + 14, 60, 12, st.dark)
    s.box(0, 14, w, 52, H, st.wall, taper=0.97)
    for q in (-1, 1):
        for zz, hh in ((12, H - 14),):
            s.box(q * (w / 2 - 1), -12, 7, 7, hh, timber, z=zz)
        for zz in (50, H - 6):
            s.box(0, 13, w + 5, 56, 5, timber, z=min(zz, H - 5))
    if stage == 1:
        scaffold(s, -46, -14, -20, 0, 118)
        scaffold(s, 14, 46, -20, 0, 118)
        for x, r in ((-20, 13), (22, 10)):  # the wheels wait
            gear(s, x, 26 + r, r, -20, gold("#c88a3c"))
    else:
        fy = -13.4
        cut(s, disc(0, cz, 37, 32), gold("#c88a3c"), fy, 6, 2)
        cut(s, disc(0, cz, 32, 32), shine("#f0c878", "#fffbe8", cz, 42), fy - 4.6, 1.4, 0)
        s.lamp((0, -40, cz), 1.6, 56, st.lamp)
        for i in range(12):
            a = i * math.pi / 6
            c, q = math.cos(a), math.sin(a)
            r0, ww = (24, 2.0) if i % 3 == 0 else (27, 1.2)
            s.plate([(r0 * c - ww * q, cz + r0 * q + ww * c), (30.5 * c - ww * q, cz + 30.5 * q + ww * c), (30.5 * c + ww * q, cz + 30.5 * q - ww * c), (r0 * c + ww * q, cz + r0 * q - ww * c)], plain("#3a2a20"), fy - 6.4, line=0)
        for a, L, ww in ((math.radians(118), 18, 2.4), (math.radians(42), 27, 1.7)):
            c, q = math.cos(a), math.sin(a)
            s.plate([(-4 * c - ww * q, cz - 4 * q + ww * c), (L * c, cz + L * q), (-4 * c + ww * q, cz - 4 * q - ww * c)], plain("#2c2018"), fy - 7, depth=0.6, line=0)
        cut(s, disc(0, cz, 3.4, 10), gold("#c88a3c"), fy - 7.4, 1, 0.3)
        if stage == 2:
            scaffold(s, -42, -12, -18, H, H + 42)
            scaffold(s, 12, 42, -18, H, H + 30)
        else:
            s.hip(w - 2, 52, 34, st.roof, z=H, over=5, flat=0.42)
            with s.at(0, 14, H + 34):
                s.prism(s.ngon(0, 0, 14, 8, math.pi / 8), 18, st.wall)
                for f in (0, 45, -45):
                    with s.at(0, 0, 0, f):
                        slit(s, st, 0, 3, 7, 12, -13.4)
                s.lathe(0, 0, 18, [(17, 0), (15, 8), (8, 16), (0, 20)], st.metal, 12)
                s.tube([(0, 0, 37), (0, 0, 52)], [1.6, 0], st.metal, 5)
            for q in (-1, 1):
                with s.at(q * 26, -8, H + 2):
                    s.gable(13, 16, 8, 9, st.wall, st.roof, over=1.5, trim=timber)
                    slit(s, st, 0, 1.5, 4, 7, -8.4)
    for q in (-1, 1):
        with s.at(q * 56, 4):
            s.gable(32, 40, 34, 20, st.wall, st.roof, over=2.5, trim=timber)
            for x in (-8, 8):
                slit(s, st, x, 12, 5, 12, -20.4)
        with s.at(q * 86, 2):
            s.gable(24, 30, 22, 15, st.wall, st.roof, over=2, trim=timber)
            slit(s, st, 0, 8, 5, 10, -15.4)
    if stage == 3:
        for x, zz, r in ((-34, 62, 9), (34, 60, 11)):
            gear(s, x, zz, r, -15, gold("#c88a3c"))
    portal(s, st, -15, 22, 36, 4, 9)


def gear(s, x, z, r, y, mat, n=10):
    o = []
    for i in range(n):
        a = 2 * math.pi * i / n
        for d, k in ((-0.20, 1.0), (-0.12, 1.22), (0.12, 1.22), (0.20, 1.0)):
            o.append((x + r * k * math.cos(a + d), z + r * k * math.sin(a + d)))
    cut(s, o, mat, y, 4, 1.2)
    cut(s, disc(x, z, r * 0.62, 14), plain("#3a2a20"), y - 4, 0.6, 0)
    for i in range(3):
        a = i * math.pi / 3 + 0.3
        c, q = math.cos(a) * r * 0.7, math.sin(a) * r * 0.7
        s.tube([(x - c, y - 5, z - q), (x + c, y - 5, z + q)], [r * 0.11] * 2, mat, 5)
    cut(s, disc(x, z, r * 0.22, 8), mat, y - 5, 2, 0.5)


@monument("hill_clans", 0.16)
def trilithon(s, st, stage):
    """Two stones and a third across them, raised before anyone kept count."""
    old, mossy, dark = rock("#a7a38c"), rock("#8f9670", moss=0.5), rock("#5a5848")
    rune = plain("#ffd860", light=1.0)
    for x, y, r, h in ((-88, 14, 13, 66), (88, 16, 13, 62), (-70, 34, 13, 90), (70, 36, 13, 86), (-100, -8, 10, 36), (100, -10, 10, 34), (0, 60, 18, 60))[:3 + 2 * stage - (stage == 3) * 0]:
        s.boulder(x, y, r, h, old, top=mossy, seed=x + 400, n=7)

    def pillar(x, h, seed):
        g = np.random.default_rng(seed)
        o = [(x - 21, 0), (x + 21, 0), (x + 19 + g.uniform(-2, 2), h * 0.35), (x + 17, h * 0.7), (x + 15, h), (x - 14, h + 2), (x - 18, h * 0.66), (x - 19 + g.uniform(-2, 2), h * 0.3)]
        cut(s, o, old, 26, 34, 6)
        for a, b in ((h * 0.22, 8), (h * 0.62, 9)):
            spiral(s, x, a + 6, b, -9.2, rune if stage == 3 else dark)

    pillar(-46, 138, 1)
    pillar(46, 96 if stage == 1 else 138, 2)
    if stage == 1:
        scaffold(s, 24, 70, -18, 0, 134)
        for i in range(4):
            s.tube([(-26 + i * 15, -36, 4), (-14 + i * 15, -18, 4)], [3.6, 3.6], wood("#8a6238", across=True), 8)
        cut(s, [(-30, 9), (34, 9), (36, 24), (-28, 26)], old, -18, 18, 4)
    else:
        cut(s, [(-80, 138), (78, 137), (84, 156), (76, 172), (0, 178), (-74, 172), (-86, 154)], old, 28, 40, 7)
        cut(s, [(-72, 170), (0, 177), (72, 170), (60, 178), (0, 184), (-58, 178)], mossy, 24, 30, 3)
        for x in (-48, 0, 48):
            spiral(s, x, 155, 9, -13.2, rune if stage == 3 else dark)
    if stage == 3:
        cut(s, [(-44, 182), (44, 182), (40, 204), (22, 214), (-24, 212), (-42, 200)], old, 24, 30, 7)
        cut(s, [(-36, 208), (-22, 212), (20, 214), (34, 208), (18, 220), (-18, 218)], mossy, 20, 22, 2)
        spiral(s, 0, 197, 9, -7.2, rune)
        for q in (-1, 1):
            s.lamp((q * 46, -26, 90), 1.0, 60, "#ffc850")
        s.lamp((0, -30, 160), 1.2, 60, "#ffc850")
        s.new()
        o = disc(0, 70, 25, 20, rz=60)
        for a, b in zip(o, o[1:] + o[:1]):  # what stands between the stones
            s.poly([(0, 20, 70), (a[0], 20, a[1]), (b[0], 20, b[1])], shine("#d89018", "#fffbd0", 60, 62), (0, 60, 70), line=0)
    else:
        with s.at(0, 0):
            s.box(0, 24, 54, 6, 60, dark)
    for i in range(5):
        s.box(0, -8 - i * 5, 36 + i * 6, 5.2, (5 - i) * 2.2, old)
    if stage < 3:
        portal(s, st, 20, 22, 40, 0)
    for q in (-1, 1):
        s.box(q * 26, -30, 5, 5, 12, old)
        s.flame(q * 26, -31, 12, 1.2, 0.8)


def spiral(s, x, z, r, y, mat, turns=2.1):
    p = [(x + r * (1 - t) * math.cos(t * turns * 2 * math.pi), y, z + r * (1 - t) * math.sin(t * turns * 2 * math.pi)) for t in np.linspace(0, 0.92, 22)]
    s.tube(p, [1.1] * len(p), mat, 4, line=0)


HORSE = [(-66, 14), (-68, 70), (-58, 112), (-40, 146), (-18, 172), (-6, 184), (-8, 206), (4, 196), (12, 184), (28, 172), (46, 146), (64, 116), (76, 100), (78, 88), (70, 78), (58, 78), (50, 86), (34, 98), (14, 108), (8, 96), (14, 72),
         (34, 44), (50, 14)]


@monument("hippus", 0.2)
def horse(s, st, stage):
    """The herd's first mare, in bronze."""
    bronze, mane, g = fading("#7a4a28", "#c88a4c", 0, 200), fading("#5a2c14", "#e8a850", 60, 210), gold("#f0be3c", rivets=7)
    o = [(x, 12 + z) for x, z in HORSE]
    z = terrace(s, st, 130, 44, 12, 7, 2)
    if stage == 1:
        cut(s, below(o, 98), bronze, 20, 28, 7)
        scaffold(s, -78, -44, -14, 0, 136)
        scaffold(s, 14, 48, -14, 0, 120)
    else:
        cut(s, o, bronze, 20, 28, 7)
        t = lambda p: [(x, 12 + zz) for x, zz in p]
        cut(s, t([(18, 158), (30, 156), (30, 148), (20, 148)]), plain("#2c1810"), -8, 2, 0.8)
        s.plate(t([(21, 155), (27, 155), (27, 150), (21, 150)]), plain("#ffd860", light=1.0), -11, line=0.2)
        cut(s, t([(64, 92), (70, 96), (72, 90), (67, 87)]), plain("#2c1810"), -8, 1, 0.3)
        cut(s, t([(10, 110), (30, 104), (40, 122), (34, 140), (16, 142), (4, 128)]), bronze, -8, 5, 3)  # the cheek
        # the bridle
        for a, b in (((-4, 178), (12, 106)), ((40, 154), (28, 100)), ((-4, 178), (38, 156)), ((62, 118), (48, 90))):
            s.tube([(a[0], -11, 12 + a[1]), (b[0], -13, 12 + b[1])], [2.4, 2.4], g, 5)
        for x, zz in ((36, 128), (2, 142)):
            cut(s, disc(x, 12 + zz, 5, 10), g, -10, 4, 1)
        n = 9
        for i in range(n):  # the mane streams
            u = i / (n - 1)
            x, zz = -2 - 62 * u ** 1.1, 12 + 188 - 104 * u
            if stage == 2 and i % 2:
                continue
            L = 34 + 10 * math.sin(i * 1.7)
            blade(s, curve([(x + 8, 2, zz), (x - L * 0.45, -2, zz + 5), (x - L, 2, zz - 14)], 3), [6, 8, 9, 9, 8, 5, 0.5], mane)
            blade(s, curve([(x + 10, -10, zz - 4), (x - L * 0.2, -13, zz - 10), (x - L * 0.45, -12, zz - 30)], 3), [5, 6, 7, 7, 6, 4, 0.5], mane)
        if stage == 3:
            for i, (x, c) in enumerate(((4, "#c8342c"), (-1, "#f4e6c8"), (-6, "#c8342c"))):
                blade(s, curve([(x, 4, 206), (x - 8, 4, 226), (x - 26, 4, 232)], 3), [2, 4, 5, 5, 4, 3, 0.4], plain(c))
            cut(s, [(-60, 34), (48, 34), (42, 46), (-62, 46)], g, -8, 5, 1.5)
        else:
            scaffold(s, -84, -58, -14, 0, 156)
    for x, y, r, h in ((-88, 0, 15, 44), (88, 0, 15, 44), (68, 14, 14, 58), (-64, -22, 11, 28), (62, -22, 11, 28))[:3 + stage]:
        s.drum(x, y, r, h * 0.45, st.wall, n=12)
        s.prism(s.ngon(x, y, r * 1.35, 12), h * 0.62, st.roof, taper=0.03, z=h * 0.45)
        s.tube([(x, y, h), (x, y, h + 13)], [0.9, 0.6], st.trim, 4)
        s.plate([(x, h + 12), (x + 11, h + 9), (x, h + 6)], plain("#c8342c"), y - 0.5, line=0.5)
    portal(s, st, -12, 20, 32, 4, 9)


@monument("illians", 0.35)
def snowflake(s, st, stage):
    """Winter's own seal, grown out of the ice."""
    clear, deep, white = ice("#9adcf8"), ice("#5aa8e0"), plain("#f4faff")
    for x, y, r, h, l in ((-56, 24, 15, 122, -14), (56, 24, 15, 114, 14), (-82, 14, 12, 82, -16), (82, 14, 12, 76, 16), (-34, 34, 15, 150, -6), (34, 34, 15, 140, 6), (-100, 0, 8, 44, -8), (100, 0, 8, 40, 8), (0, 40, 17, 120, 0)):
        crystal(s, x, y, 0, r, h * (0.62, 0.86, 1.0)[stage - 1], deep if abs(x) % 4 else clear, lean=(l, 0), turn=x)
    cz, R, Y = 142, (0, 62, 82)[stage - 1], 6
    if stage == 1:
        crystal(s, 0, 8, 0, 21, 128, clear)
        scaffold(s, -34, -20, -14, 0, 104)
        scaffold(s, 20, 34, -14, 0, 104)
        s.lamp((0, -24, 60), 1.0, 50, "#62bcff")
    else:
        crystal(s, 0, 12, 0, 16, 66, clear, tip=0.1)
        for i in range(6):
            a = math.pi / 2 + i * math.pi / 3
            c, q = math.cos(a), math.sin(a)
            P = lambda u, v: (u * c - v * q, cz + u * q + v * c)
            if stage == 2 and i in (1, 5):
                u1 = 0.55
            else:
                u1 = 1.0
            cut(s, [P(8, -5), P(R * u1 * 0.92, -4), P(R * u1, 0), P(R * u1 * 0.92, 4), P(8, 5)], clear, Y, 12, 3)
            for u, L in ((0.42, 0.26), (0.66, 0.30), (0.86, 0.17))[:3 if u1 == 1 else 1]:
                for v in (-1, 1):
                    b = P(R * u, 0)
                    e = P(R * u + R * L * 0.72, v * R * L)
                    d = np.array(e) - np.array(b)
                    m = np.array([-d[1], d[0]]) / np.linalg.norm(d) * 3.2
                    cut(s, [tuple(b - m), tuple(e - m * 0.6), tuple(np.array(e) + d * 0.12), tuple(e + m * 0.6), tuple(b + m)], clear, Y, 9, 2)
        cut(s, disc(0, cz, 17, 6, 0.0), deep, Y - 2, 13, 3)
        cut(s, disc(0, cz, 10, 6, 0.0), shine("#58b8f0", "#ffffff", cz, 12), Y - 15, 1, 0)
        s.lamp((0, -34, cz), 1.8, 90, "#7accff")
    if stage == 3:
        for x, z in ((-62, 214), (66, 208), (-88, 178), (90, 172), (30, 228), (-28, 230)):
            ball(s, x, -10, z, 1.8, plain("#ffffff", light=1.0), 6, 4)
    for x, y in ((-40, -6), (40, -6), (-68, -8), (68, -8)):
        st.tower(s, st, x, y, 12, 44)
    portal(s, st, -16, 20, 34, 5)


@monument("infernal", 0.4)
def maw(s, st, stage):
    """A devil's head breaking out of the ground, its jaws the gate."""
    hide_, horn, lit = rock("#7a2a22"), rock("#3a2830"), plain("#ffb030", light=1.0)
    k = (0.42, 0.75, 1.0)[stage - 1]
    for x, y, r, h in ((-54, 34, 32, 66), (54, 34, 32, 62), (0, 44, 40, 84), (-86, 18, 20, 34), (88, 16, 20, 30)):
        s.boulder(x, y, r, h, st.rock, seed=x + 500, n=8)
    for q in (-1, 1):
        if stage == 1:
            s.horn([(q * 36, 12, 88), (q * 62, 10, 98), (q * 76, 8, 122)], 13, horn, 9, 5, 0.7)
        else:
            s.horn([(q * 34, 12, 100), (q * 74, 10, 108), (q * 100, 6, 148), (q * 88, 4, 146 + 58 * k), (q * 56, 2, 158 + 70 * k)], 19, horn, 10, 6, 0.62)
            s.horn([(q * 46, 8, 70), (q * 82, 2, 66), (q * 96, 0, 88)], 10, horn, 8, 5, 0.7)
    head = [(0, 128), (22, 124), (42, 112), (54, 90), (52, 62), (44, 34), (36, 6), (24, 0), (0, 0)]
    if stage == 1:
        cut(s, below(whole(head), 96), hide_, 20, 24, bevel=6)
        scaffold(s, -52, -22, -20, 0, 116)
        scaffold(s, 22, 52, -20, 0, 116)
    else:
        cut(s, whole(head), hide_, 20, 28, bevel=7)
        both(s, [(2, 104), (12, 112), (40, 108), (52, 94), (36, 96), (16, 88), (2, 84)], rock("#5c1c1a"), -4, 12, bevel=3)
        both(s, [(12, 86), (40, 96), (38, 84), (24, 78)], lit, -8, 3, bevel=0)
        for q in (-1, 1):
            s.lamp((q * 26, -24, 86), 1.2, 30, st.lamp)
        cut(s, [(-6, 84), (6, 84), (13, 68), (8, 62), (-8, 62), (-13, 68)], hide_, -8, 9, 3)
        if stage == 3:
            both(s, [(4, 124), (12, 122), (14, 114), (6, 112)], lit, -8, 1, bevel=0)
    mouth = [(-34, 58), (-14, 62), (14, 62), (34, 58), (30, 20), (24, 0), (-24, 0), (-30, 20)]
    cut(s, mouth, plain("#2a0c0c"), -8, 2, 1)
    cut(s, [(x * 0.90, z * 0.95) for x, z in mouth], shine("#c82a08", "#ffe880", 16, 58), -9.6, 1, 0)
    s.lamp((0, -30, 24), 2.4, 60, st.lamp)
    for x, h, w in ((-26, 22, 5), (-13, 15, 4.4), (0, 12, 4), (13, 15, 4.4), (26, 22, 5)):
        s.plate([(x - w, 60), (x + w, 60), (x + w * 0.1, 60 - h)], plain("#efe0c4"), -11, depth=4)
    for x, h, w in ((-22, 20, 4.6), (22, 20, 4.6)):
        s.plate([(x - w, 0), (x + w, 0), (x, h)], plain("#efe0c4"), -13, depth=4)
    if stage == 3:
        for x, y, kk in ((-26, 24, 5.0), (0, 28, 7.6), (27, 24, 5.0)):
            s.flame(x, y, 116, kk, 0)
        s.lamp((0, 0, 160), 1.8, 80, st.lamp)
    for i in range(3):
        s.box(0, -18 - i * 5, 50 + i * 6, 5.2, (3 - i) * 2.2, rock("#4a302c"))
    at_towers(s, st, [(-78, -2, 12, 58), (78, -2, 12, 58), (-60, -16, 10, 36), (60, -16, 10, 36)][:2 * min(stage, 2)])


@monument("kuriotates", 0.25)
def dragon(s, st, stage):
    """A golden dragon wound round the highest tower."""
    scale, belly, web = slate("#e8ac34", row=4, w=5), plain("#ffe8a8"), fading("#b05ac0", "#f4b8e8", 90, 220)
    z = terrace(s, st, 88, 50, 14, 8, 2)
    H = (110, 132, 132)[stage - 1]
    s.prism(s.ngon(0, 16, 25, 10, math.pi / 10), H, st.wall, taper=0.80, z=z)
    for zz in range(30, H - 8, 34):
        for f in (0, 36, -36):
            with s.at(0, 16, 0, f):
                slit(s, st, 0, z + zz, 5, 15, -25 * (1 - 0.2 * zz / H) * 0.96 - 0.5)
    if stage == 1:
        scaffold(s, -36, -14, -18, 0, z + H + 6)
        scaffold(s, 14, 36, -18, 0, z + H - 14)
        ball(s, 0, -26, 44, 15, scale, 14, 10, 1.35)  # the egg
        s.box(0, -26, 34, 24, 26, st.trim)
        s.lamp((0, -46, 46), 0.8, 26, st.lamp)
    else:
        s.lathe(0, 16, z + H, [(23, 0), (25, 3), (20, 8), (12, 16), (4, 27), (0, 34)], st.roof, 14)
        turns = 1.55 if stage == 2 else 2.08
        n = int(turns * 16)
        a0 = 0.6
        pts, rad = [], []
        for i in range(n + 1):
            u = i / n
            a = a0 - u * turns * 2 * math.pi
            r = 50 - 10 * u
            pts.append((r * math.cos(a), 16 + r * 0.92 * math.sin(a), z + 8 + u * (H * (0.60 if stage == 2 else 0.72))))
            rad.append(2.5 + 10.5 * min(1, u * 2.2))
        if stage == 3:
            x, y, zz = pts[-1]
            pts += curve([pts[-1], (54, -2, z + H * 0.98), (57, -4, z + H * 1.22), (46, -8, z + H * 1.44), (24, -10, z + H * 1.53), (6, -10, z + H * 1.50)], 3)[1:]
            rad += list(np.linspace(12.5, 9.5, 15))
        s.tube(pts, rad, scale, 9, line=0.8)
        for i in range(4, len(pts) - 2, 1):
            p, q = np.array(pts[i]), np.array(pts[i + 1])
            m, rr = (p + q) / 2, rad[i]
            o = np.array([m[0], (m[1] - 16), 0])
            o = o / max(np.linalg.norm(o), 1e-6)
            s.tube([m + o * rr * 0.7 + (0, 0, rr * 0.6), m + o * rr * 1.25 + (0, 0, rr * 1.5)], [rr * 0.28, 0], belly, 4)
        if stage == 3:
            for q in (-1, 1):  # wings from behind the tower
                root = (q * 22, 24, z + 104)
                tips = [(q * 70, 28, z + 196), (q * 104, 28, z + 158), (q * 106, 26, z + 112), (q * 82, 24, z + 80)]
                w = [(root[0], root[2]), (q * 44, z + 168), (q * 70, z + 198), (q * 82, z + 170), (q * 106, z + 160), (q * 98, z + 134), (q * 108, z + 112), (q * 90, z + 100), (q * 82, z + 78), (q * 58, z + 90), (q * 34, z + 82)]
                cut(s, w, web, 30, 3, 1)
                for t_ in tips:
                    s.tube([(root[0], 25, root[2]), ((root[0] + t_[0]) / 2 - q * 4, 25, (root[2] + t_[2]) / 2 + 8), (t_[0], 25, t_[2])], [4.4, 3.0, 1.0], scale, 6)
            with s.at(-6, -10, z + H * 1.48, 0, 1.25):
                m = lambda o: [(-x, zz) for x, zz in o]
                cut(s, m([(-16, 12), (0, 16), (12, 12), (32, 5), (37, -1), (32, -4), (12, -4), (16, -11), (31, -14), (28, -18), (6, -16), (-14, -9)]), fading("#e0a030", "#ffd870", 180, 230), 8, 16, 4)
                s.plate(m([(1, 9), (11, 7), (8, 3), (2, 3)]), plain("#d02a20", light=1.0), -8.6, line=0.3)
                for dy in (4, -4):
                    s.horn([(6, dy, 12), (22, dy, 23), (36, dy, 20)], 4.6, belly, 6, 4)
                for x in (14, 20, 26):
                    s.plate(m([(x - 2, -3), (x + 2, -3), (x, -9)]), plain("#fffbe8"), -8, line=0.3)
    at_towers(s, st, [(-74, 4, 14, 80), (74, 4, 14, 80), (-90, -6, 10, 46), (90, -6, 10, 46)][:2 * min(stage, 2)])
    portal(s, st, -16, 20, 34, 4)


@monument("lanun", 0.22)
def galleon(s, st, stage):
    """The first ship, hauled up and made the harbour's crown."""
    hull, dark, gilt = wood("#a06a3c", 6, across=True), wood("#6d4426", 6, across=True), gold("#f0be3c")
    sail = striped("#fbf4e2", "#e8dcc0", 26, 0.0)
    teal = plain("#2fa39c")
    for x, y, r, h in ((-60, 22, 26, 34), (0, 30, 34, 36), (60, 22, 26, 32), (-90, 10, 16, 20), (92, 8, 16, 18), (-30, 2, 18, 24), (32, 2, 18, 24)):
        s.boulder(x, y, r, h, st.rock, seed=x + 600, n=8)
    o = [(-84, 100), (-86, 78), (-74, 48), (-46, 30), (0, 25), (44, 30), (70, 50), (88, 84), (104, 98), (80, 94), (58, 82), (30, 74), (-26, 72), (-44, 80), (-48, 100)]
    if stage == 1:
        cut(s, below(o, 66), hull, 26, 40, 8)
        for x in range(-66, 80, 16):
            top = np.interp(x, [-70, -40, 40, 80], [104, 86, 84, 96])
            s.tube([(x, 24, 50), (x, 24, top)], [2.6, 1.8], wood("#8a5c38"), 5)
            s.tube([(x, -12, 50), (x, -13, top)], [2.6, 1.8], wood("#8a5c38"), 5)
        scaffold(s, -92, -58, -24, 0, 104)
        scaffold(s, 60, 90, -24, 0, 104)
    else:
        cut(s, o, hull, 26, 40, 8)
        for pts, m, d in (([(-84, 92), (-46, 92), (-42, 78), (-26, 69), (30, 71), (58, 79), (80, 91), (82, 86), (58, 73), (30, 65), (-27, 63), (-46, 72), (-84, 84)], teal, 3), ([(-78, 60), (-30, 50), (30, 51), (72, 62), (70, 57), (30, 46), (-30, 45), (-74, 55)], gilt, 2.4)):
            cut(s, pts, m, -14, d, 0.8)
        for x, z in ((-66, 82), (-56, 82)):
            slit(s, st, x, z - 14, 6, 9, -14.4, 0.4)
        for x in (-34, -18, -2, 14, 30, 46):
            slit(s, st, x, 53 + abs(x) * 0.05, 5.5, 7, -14.4, 0.25)
        s.tube([(84, 6, 92), (112, 6, 122)], [3.2, 1.4], dark, 6)
        masts = ((-50, 176, 0.72), (0, 222, 1.0), (44, 190, 0.80))
        for x, top, k in masts:
            s.tube([(x, 8, 74), (x, 8, top)], [3.6, 1.8], dark, 7)
            if stage == 3 or x == 0:
                z1 = top - 8
                for w, h in ((40 * k, 34 * k), (48 * k, 42 * k), (52 * k, 38 * k)):
                    z0 = z1 - h
                    if z0 < 84:
                        break
                    s.tube([(x - w * 0.54, 3, z1), (x + w * 0.54, 3, z1)], [1.8, 1.8], dark, 5)
                    s.new()
                    cols = np.linspace(-0.5, 0.5, 5)
                    rows = [(0, 0.90), (0.35, 1.0), (0.7, 1.06), (1, 1.0)]
                    G = [[(x + c * w * ww, 1 - 13 * k * math.sin(math.pi * min(t + 0.12, 1)) * (1 - 1.5 * c * c), z1 - 2 - (h - 4) * t) for c in cols] for t, ww in rows]
                    for i in range(3):
                        for j in range(4):
                            s.poly([G[i][j], G[i][j + 1], G[i + 1][j + 1], G[i + 1][j]], sail if j % 2 else plain("#fbf4e2"), (x, 60, z0), line=0.6)
                    z1 = z0 - 3
                s.plate([(x, top + 2), (x + 16, top - 3), (x, top - 8)], plain("#d8604a"), 7, line=0.6)
        if stage == 3:
            cut(s, disc(0, 192, 7.5, 12), teal, -14, 0.8, 0)
            for x, y, z in ((-84, -6, 108), (88, -2, 100)):
                ball(s, x, y, z, 5, plain("#ffe08a", light=1.0), 10, 7)
                s.lamp((x, y - 8, z), 1.0, 26, st.lamp)
            s.tube([(-46, 8, 170), (0, 8, 214), (44, 8, 184), (110, 6, 120)], [0.6] * 4, dark, 4)
        else:
            scaffold(s, -66, -38, -16, 92, 150)
    foam, sea = plain("#dff6f2"), plain("#3aa8b0")
    for q in (-1, 1):
        at_towers(s, st, [(q * 88, -4, 13, 60)])
    with s.at(0, 4):
        s.box(0, 6, 34, 30, 34, st.wall)
        s.box(0, 6, 37, 33, 3, st.trim, z=32)
        portal(s, st, -9.2, 18, 26, 4, 9)


@monument("ljosalfar", 0.25)
def worldtree(s, st, stage):
    """The tree the elves were promised, lit from inside."""
    bark = rock("#a08a62")
    k = (0.62, 0.84, 1.0)[stage - 1]
    for i in range(9):
        a = math.pi * (1 + (i + 0.5) / 9)
        s.horn([(10 * math.cos(a), 16, 60 * k), (26 * math.cos(a), 16 + 18 * math.sin(a), 26), (66 * math.cos(a) * k, 16 + 40 * math.sin(a), 0)], 12 * k, bark, 7, 5, 0.6)
    s.tube(curve([(0, 16, 0), (-3, 16, 60 * k), (3, 18, 112 * k), (0, 18, 160 * k)], 4), np.linspace(24 * k, 9 * k, 13), bark, 12)
    limbs = ((-70, 6, 120), (72, 8, 126), (-44, -4, 158), (46, -2, 164), (0, 4, 182), (-88, 20, 92), (90, 22, 96))
    for x, y, z in limbs[:7 if stage > 1 else 5]:
        s.tube(curve([(0, 17, 84 * k + z * 0.12), (x * 0.45 * k, 14, z * 0.74 * k), (x * k * 0.86, y, z * k * 0.94)], 3), np.linspace(9 * k, 3, 7), bark, 7)
    greens = [leaves(c) for c in ("#5f9a2c", "#76b234", "#93c840", "#4d8628")]
    g = np.random.default_rng(12)
    crowd = [(x, y, z, 27) for x, y, z in limbs[:7 if stage > 1 else 5]] + [(-26, 12, 196, 25), (26, 12, 200, 25), (0, 30, 176, 34), (-58, 28, 144, 28), (58, 28, 150, 28), (-22, -8, 176, 20), (24, -10, 180, 20), (-88, 2, 116, 18), (90, 4, 120, 18)]
    for i, (x, y, z, r) in enumerate(sorted(crowd, key=lambda c: -c[1])):
        for j in range(4):
            dx, dy, dz = g.uniform(-0.6, 0.6) * r, g.uniform(-0.7, 0.2) * r, g.uniform(-0.35, 0.35) * r
            s.bush((x + dx) * k, y + dy * k, r * 0.72 * k, z=(z + dz - r * 0.6) * k, mat=greens[(i + j) % 4], h=r * 0.62 * k)
    if stage > 1:  # lanterns in the boughs, galleries round the trunk
        for x, y, z in ((-60, -22, 104), (62, -20, 110), (-34, -30, 134), (36, -30, 140), (0, -34, 150), (-84, -8, 82), (86, -6, 86))[:3 + 2 * (stage - 1)]:
            s.tube([(x * k, y, z * k + 9), (x * k, y, z * k)], [0.5, 0.5], bark, 4)
            ball(s, x * k, y, z * k - 3, 4.2, plain("#fff8b0", light=1.0), 9, 6)
            s.lamp((x * k, y - 5, z * k - 3), 1.0, 26, "#fff08a")
        for z, r in ((52, 30), (82, 26))[:stage - 1]:
            s.drum(0, 16, r * k, 3.4, wood("#c8b080"), z=z * k, n=16)
            s.lathe(0, 16, z * k + 3, [(r * k - 1, 0), (r * k, 5), (r * k - 1, 6)], plain("#f6f4dc"), 16)
    at_towers(s, st, [(-78, -6, 12, 62), (78, -6, 12, 62), (-50, -14, 10, 44), (52, -14, 10, 44)][:2 * min(stage, 2)])
    portal(s, st, -16, 18, 36, 3)


@monument("luchuirp", 0.3)
def golem(s, st, stage):
    """A golem as tall as the walls of a mountain, its furnace lit."""
    bronze, copper, dark = gold("#b87838", rivets=9), gold("#d8925a", rivets=8), rock("#5a4a42")
    green = gold("#6a9478", rivets=7)
    z = terrace(s, st, 124, 48, 14, 7, 2)
    for q in (-1, 1):  # feet, shins, knees
        s.box(q * 26, 4, 34, 40, 14, bronze, z=z, taper=0.9)
        s.box(q * 26, 14, 24, 24, 40, dark, z=z + 12)
        s.box(q * 26, 12, 29, 28, 24, copper, z=z + 16, taper=0.92)
        if stage > 1:
            s.box(q * 25, 13, 24, 26, 14, green, z=z + 44)
    if stage == 1:
        scaffold(s, -52, -8, -20, 0, 108)
        scaffold(s, 8, 52, -20, 0, 108)
        with s.at(58, -26, 0, 20):  # the head waits on the ground
            s.box(0, 0, 24, 20, 20, copper, taper=0.84)
            for x in (-5, 5):
                s.plate(disc(x, 10, 2.6, 8), plain("#4a3a30"), -10.6)
        s.box(0, 14, 70, 30, 12, dark, z=z + 52)
    else:
        b = z + 58
        s.box(0, 14, 52, 34, 14, dark, z=b)
        s.prism([(-34, -6), (34, -6), (42, 14), (34, 34), (-34, 34), (-42, 14)], 58, bronze, z=b + 12, taper=1.16)
        s.box(0, 14, 74, 36, 7, copper, z=b + 66)
        cy = -7.4
        gear(s, 0, b + 42, 21, cy - 2, gold("#e8b850"), 12)
        cut(s, disc(0, b + 42, 13, 20), shine("#e05a10", "#fff0a0", b + 40, 16), cy - 7.4, 1, 0)
        s.lamp((0, -34, b + 42), 1.6, 50, st.lamp)
        for i in range(4):
            s.plate([(-14 + i * 8, b + 31), (-12 + i * 8, b + 31), (-12 + i * 8, b + 53), (-14 + i * 8, b + 53)], dark, cy - 8.6, depth=0.8, line=0.3)
        for q in (-1, 1):
            ball(s, q * 56, 14, b + 60, 19, copper, 14, 9)
            s.tube([(q * 60, 12, b + 48), (q * 68, 8, b + 22)], [9, 9], dark, 8)
            s.tube([(q * 68, 8, b + 26), (q * 70, -2, b - 12)], [13, 15], bronze, 10)
            s.box(q * 70, -6, 28, 26, 20, copper, z=b - 32)
            for i in range(3):
                s.box(q * 70 - 9 + i * 9, -19, 7.4, 7, 14, bronze, z=b - 40)
        if stage == 3:
            h = b + 73
            s.drum(0, 12, 13, 6, dark, z=h, n=10)
            s.box(0, 10, 36, 32, 24, copper, z=h + 5, taper=0.92)
            dome(s, 0, 10, h + 29, 17, green, 0.7, 14)
            for x in (-8, 8):
                cut(s, disc(x, h + 19, 5.4, 12), dark, -6.4, 2, 0.5)
                cut(s, disc(x, h + 19, 3.8, 12), plain("#ffe070", light=1.0), -8.6, 0.6, 0)
                s.lamp((x, -16, h + 19), 0.8, 18, st.lamp)
            for i in range(5):
                s.plate([(-10 + i * 4.4, h + 7), (-7.4 + i * 4.4, h + 7), (-7.4 + i * 4.4, h + 12), (-10 + i * 4.4, h + 12)], dark, -6.4, depth=0.8, line=0.2)
            for q in (-1, 1):
                s.drum(q * 26, 32, 6, 44, dark, z=b + 66, n=9)
                s.drum(q * 26, 32, 7.6, 5, copper, z=b + 106, n=9)
        else:
            scaffold(s, -30, 30, -4, b + 73, b + 112)
    at_towers(s, st, [(-94, 0, 14, 48), (94, 0, 14, 48)])
    portal(s, st, -12, 18, 28, 4)


@monument("malakim", 0.3)
def sunrise(s, st, stage):
    """The sun itself, coming up behind the temple."""
    g, face = gold("#f0b030"), gold("#ffd860")
    cz, R, Y = (62, 128, 134)[stage - 1], 62, 26
    if stage == 3:
        for i in range(24):
            a = 2 * math.pi * i / 24
            c, q = math.cos(a), math.sin(a)
            L, w = (98, 8) if i % 2 == 0 else (84, 6)
            if cz + L * q < 40:
                continue
            cut(s, [(R * c - w * q, cz + R * q + w * c), (L * c, cz + L * q), (R * c + w * q, cz + R * q - w * c)], fading("#e88a20", "#ffe070", 60, 230) if i % 2 else face, Y + 2, 6, 2)
    cut(s, disc(0, cz, R, 40), g, Y, 12, 4)
    cut(s, disc(0, cz, R - 10, 36), shine("#f0a020", "#fff4b0", cz, R), Y - 11, 3, 1)
    s.lamp((0, -40, cz), 1.8 if stage > 1 else 1.0, 90, "#ffc850")
    if stage > 1:  # a calm face
        for q in (-1, 1):
            cut(s, [(q * 10, cz + 12), (q * 20, cz + 18), (q * 33, cz + 12), (q * 21, cz + 9)], plain("#a8601c"), Y - 14, 2, 0.4)
            cut(s, [(q * 8, cz + 22), (q * 20, cz + 28), (q * 35, cz + 21), (q * 20, cz + 24)], g, Y - 14, 3, 0.8)
        cut(s, [(-4, cz + 18), (4, cz + 18), (8, cz - 6), (0, cz - 10), (-8, cz - 6)], face, Y - 14, 5, 2)
        cut(s, [(-16, cz - 20), (0, cz - 17), (16, cz - 20), (8, cz - 26), (-8, cz - 26)], plain("#c06a28"), Y - 14, 2.4, 0.8)
    if stage == 1:
        scaffold(s, -72, -40, -2, 0, 132)
        scaffold(s, 40, 72, -2, 0, 132)
    # the temple before it
    s.box(0, 6, 116, 40, 34, st.wall)
    s.box(0, 6, 119, 43, 3, st.trim, z=33)
    s.merlons([(-57, -14), (57, -14)], 36, st.wall, size=6, gap=4, h=5, thick=3, closed=False)
    for x in (-40, -24, 24, 40):
        slit(s, st, x, 8, 7, 18, -14.4, 0.4)
    s.box(0, -8, 34, 20, 44, st.wall)
    s.box(0, -8, 37, 23, 3, st.trim, z=43)
    with s.at(0, -8, 46):
        s.drum(0, 0, 13, 5, st.trim, n=14)
        s.lathe(0, 0, 5, [(12, 0), (15, 4), (15, 8), (11, 15), (5, 22), (0, 30)], st.roof, 14)
    at_towers(s, st, [(-82, 4, 15, 104), (82, 4, 15, 104), (-58, 8, 12, 70), (58, 8, 12, 70)][:2 + 2 * (stage > 1)])
    portal(s, st, -18.4, 18, 30, 4, 9)


@monument("mercurians", 0.4)
def angel(s, st, stage):
    """An angel over the city, its wings the sky's width."""
    robe, shadow, g = fading("#c8c4cc", "#ffffff", 10, 150), plain("#aeb0bc"), gold("#f4c848")
    z = terrace(s, st, 90, 46, 12, 8, 3)
    top = z + 112
    if stage > 1:
        for q in (-1, 1):
            n = 9
            for i in reversed(range(n)):
                u = i / (n - 1)
                a = math.radians(74 - 88 * u)
                L = (104 - 34 * u) * (1.0 if stage == 3 else 0.62)
                bx, bz = q * (12 + 16 * math.sin(u * 2.4)), top - 4 + 12 * math.cos(u * 2.6)
                ex, ez = bx + q * L * math.cos(a) * 1.02, bz + L * math.sin(a) * 0.92
                p = curve([(bx, 26, bz), ((bx + ex) / 2 + q * 8, 24 - i * 0.6, (bz + ez) / 2 + 9), (ex, 26 - i * 0.6, ez)], 4)
                blade(s, p, [5, 7, 8.5, 9.5, 10, 10, 9, 7, 1.0], fading("#dfe4f0", "#ffffff", 60, 230))
            for i in range(6):  # the short feathers over their roots
                u = i / 5
                a = math.radians(66 - 78 * u)
                L = 42 * (1.0 if stage == 3 else 0.7)
                bx, bz = q * (10 + 12 * math.sin(u * 2.4)), top + 9 * math.cos(u * 2.6)
                blade(s, [(bx, 17, bz), (bx + q * L * 0.6 * math.cos(a), 15, bz + L * 0.6 * math.sin(a)), (bx + q * L * math.cos(a), 17, bz + L * math.sin(a))], [5, 7.5, 0.8], g)
    s.lathe(0, 14, z, [(40, 0), (36, 10), (27, 44), (18, 76), (15, 88)], robe, 20)
    for i in range(9):  # the robe's folds
        a = math.pi * (1 + (i + 0.5) / 9)
        c, q = math.cos(a), math.sin(a)
        s.tube([(40 * c, 14 + 40 * q, z), (28 * c, 14 + 28 * q, z + 44), (16.5 * c, 14 + 16.5 * q, z + 84)], [2.6, 2.0, 0.6], shadow if i % 2 else robe, 5, line=0.4)
    s.lathe(0, 14, z + 82, [(16.5, 0), (18, 3), (16.5, 6)], g, 18)
    if stage == 1:
        scaffold(s, -46, -18, -20, 20, 140)
        scaffold(s, 18, 46, -20, 20, 128)
    else:
        s.lathe(0, 14, z + 88, [(15, 0), (20, 12), (21, 22), (12, 29), (6, 32), (6, 38)], robe, 18)
        ball(s, 0, 12, z + 135, 12, plain("#fff0dc"), 16, 10, 1.15)
        s.lathe(0, 15, z + 128, [(12.6, 0), (13.6, 10), (11, 19), (5, 23), (0, 24)], g, 16)
        cut(s, [(-7, z + 146), (7, z + 146), (8, z + 134), (3, z + 126), (-3, z + 126), (-8, z + 134)], plain("#fff0dc"), 1, 3, 1.5)
        for q in (-1, 1):  # hands on the sword
            s.tube([(q * 19, 10, z + 112), (q * 24, -8, z + 92), (q * 4, -22, z + 82)], [6.5, 6, 4.5], robe, 8)
        s.plate([(-3.6, z + 80), (3.6, z + 80), (3.0, z + 14), (0, z + 4), (-3.0, z + 14)], plain("#fff6c8"), -24, depth=2)
        s.box(0, -25, 28, 4, 4, g, z=z + 78)
        s.tube([(0, -25, z + 82), (0, -25, z + 96)], [2, 2], g, 6)
        s.lamp((0, -40, z + 44), 1.2, 50, st.lamp)
    if stage == 3:
        ring(s, (0, 20, z + 146), (23, 0, 0), (0, 7, 22), 2.4, plain("#ffe070", light=1.0), 30)
        s.lamp((0, 0, z + 146), 1.4, 50, "#ffe890")
    at_towers(s, st, [(-74, 2, 13, 60), (74, 2, 13, 60), (-94, -4, 10, 38), (94, -4, 10, 38)][:2 * min(stage, 2)])
    portal(s, st, -28, 16, 22, 5, 9)


@monument("necropolis", 0.24)
def skull(s, st, stage):
    """The skull of something no one remembers, ribs and all."""
    bone_, old, dark = fading("#8f8a70", "#ece4c8", 0, 150), plain("#b0a888"), plain("#141c16")
    for x, y, r, h in ((-40, 40, 30, 50), (40, 42, 30, 46), (-90, 16, 18, 24), (92, 14, 18, 22)):
        s.boulder(x, y, r, h, st.rock, seed=x + 700, n=8)
    for q in (-1, 1):
        for i in range((1, 2, 3)[stage - 1]):
            x = 64 + i * 17
            h = 122 - i * 26
            s.horn([(q * x, 24 - i * 14, 0), (q * (x + 16), 20 - i * 14, h * 0.5), (q * (x + 4), 12 - i * 14, h * 0.88), (q * (x - 22), 4 - i * 14, h)], 8, bone_, 8, 5, 0.6)
    head = [(0, 176), (24, 173), (46, 160), (60, 136), (63, 108), (56, 86), (46, 76), (46, 58), (34, 44), (0, 42)]
    if stage == 1:
        cut(s, below(whole(head), 112), bone_, 22, 34, bevel=9)
        scaffold(s, -64, -30, -26, 0, 146)
        scaffold(s, 30, 64, -26, 0, 146)
    else:
        cut(s, whole(head), bone_, 22, 38, bevel=12)
    y = -12 if stage == 1 else -16
    for q in (-1, 1):
        o = [(12, 88), (17, 104), (34, 108), (46, 98), (44, 82), (30, 74), (18, 77)]
        cut(s, [(q * a, b) for a, b in o], dark, y, 2, 0.8)
        if stage > 1:
            ball(s, q * 30, y - 1, 90, 6.5 if stage == 2 else 10, shine("#1e9a30", "#e8ffb0", 92, 12, q * 30), 12, 8)
            s.lamp((q * 30, y - 14, 91), 0.8, 26, "#6aff5a")
            cut(s, [(q * a, b) for a, b in ((8, 104), (16, 114), (38, 118), (52, 104), (38, 110), (20, 108))], bone_, y, 7, 2)
            cut(s, [(q * a, b) for a, b in ((36, 72), (54, 82), (52, 72), (42, 62))], bone_, y, 6, 2)
    cut(s, [(-1, 78), (1, 78), (8, 62), (4, 59), (0, 63), (-4, 59), (-8, 62)], dark, y, 1.6, 0)
    for i in range(-4, 5):
        s.plate([(i * 8 - 3.5, 52), (i * 8 + 3.5, 52), (i * 8 + 3, 38 + abs(i)), (i * 8 - 3, 38 + abs(i))], bone_, y - 1, depth=4)
    # the jaw is the gatehouse
    cut(s, [(-46, 0), (-50, 30), (-42, 42), (-38, 26), (-22, 26), (-22, 0)], old, y + 8, 14, 3)
    cut(s, [(46, 0), (50, 30), (42, 42), (38, 26), (22, 26), (22, 0)], old, y + 8, 14, 3)
    s.box(0, 14, 80, 30, 44, dark)
    if stage == 3:
        for q in (-1, 1):
            s.horn([(q * 40, 10, 152), (q * 74, 6, 166), (q * 88, 4, 200), (q * 70, 2, 226)], 12, old, 9, 5, 0.65)
        lights = (("#1e8a34", 1.0, 0.0), ("#5ae048", 0.68, 2.0), ("#e8ffb0", 0.38, 4.0))
        for x, k in ((-18, 0.72), (20, 0.66), (0, 1.0)):  # a green fire in the broken crown
            s.new()
            for col, kk, dy in lights:
                w, h = 17 * k * kk, 64 * k * kk
                o = [(-w * 0.6, 0), (-w, h * 0.26), (-w * 0.5, h * 0.52), (-w * 0.62, h * 0.78), (0, h * 0.62), (w * 0.24, h), (w * 0.56, h * 0.58), (w, h * 0.36), (w * 0.6, 0)]
                for a, b in zip(o, o[1:] + o[:1]):
                    s.poly([(x, 14 - dy, 168 + h * 0.3), (x + a[0], 14 - dy, 168 + a[1]), (x + b[0], 14 - dy, 168 + b[1])], plain(col, light=1.0), None, line=0, cast=False)
        s.lamp((0, -20, 188), 0.8, 50, "#6aff5a")
    at_towers(s, st, [(-66, -8, 11, 58), (66, -8, 11, 58)] if stage > 1 else [(-80, -4, 10, 40), (80, -4, 10, 40)])
    portal(s, st, y + 2, 24, 34, 4)


@monument("patrians", 0.25)
def rotunda(s, st, stage):
    """The dome every road leads to, a jewel in its lantern."""
    lilac, g, marble = slate("#a878d0", row=7, w=11), gold("#f0c048"), plain("#fbf6f0")
    z = terrace(s, st, 158, 58, 12, 6, 3, 5)
    s.drum(0, 14, 66, 46, st.wall, z=z, n=28)
    for i in range(15):
        a = math.pi * (1 + i / 14)
        c, q = math.cos(a), math.sin(a)
        s.drum(74 * c, 14 + 74 * q * 0.92, 4.0, 42, marble, z=z, n=8)
        if i % 2 and 2 < i < 13 and i != 7:
            with s.at(67 * c, 14 + 67 * q, 0, math.degrees(a) + 90):
                slit(s, st, 0, z + 8, 8, 24, -0.4, 0.4)
    for zz, r, h, m in ((42, 79, 5, st.trim), (47, 82, 3, g)):
        s.drum(0, 14, r, h, m, z=z + zz, n=30)
    b = z + 50
    if stage == 1:
        scaffold(s, -70, -30, -54, 0, 128)
        scaffold(s, 30, 70, -54, 0, 128)
    s.drum(0, 14, 66, 14, st.wall, z=b, n=28)
    prof = [(66 * math.cos(t), 78 * math.sin(t)) for t in np.linspace(0, 1.36, 9)]
    if stage == 2:
        s.lathe(0, 14, b + 14, prof[:5], lilac, 28)
    if stage == 3:
        s.lathe(0, 14, b + 14, prof, lilac, 28)
    if stage > 1:
        for i in range(12):
            a = 2 * math.pi * (i + 0.5) / 12
            s.tube([((r + 1) * math.cos(a), 14 + (r + 1) * math.sin(a), b + 14 + h) for r, h in prof], [2.6] * len(prof), g, 5, line=0.5)
        for i in range(9):
            a = math.pi * (1 + (i + 0.5) / 9)
            with s.at(66.4 * math.cos(a), 14 + 66.4 * math.sin(a), 0, math.degrees(a) + 90):
                slit(s, st, 0, b + 3, 6, 9, -0.2, 0.3)
    if stage == 3:
        t = b + 14 + prof[-1][1]
        s.drum(0, 14, 17, 4, g, z=t - 1, n=14)
        for i in range(8):
            a = 2 * math.pi * i / 8 + 0.2
            s.drum(13 * math.cos(a), 14 + 13 * math.sin(a), 1.8, 16, marble, z=t + 3, n=6)
        s.drum(0, 14, 16, 3, g, z=t + 18, n=14)
        gem = plain("#c060ff")
        s.prism(s.ngon(0, 14, 6, 8), 9, gem, taper=2.2, z=t + 21)
        s.prism(s.ngon(0, 14, 13.2, 8), 10, plain("#e0a0ff"), taper=0.4, z=t + 30)
        s.lamp((0, -10, t + 30), 1.8, 60, "#d080ff")
    with s.at(0, -58):  # the portico
        s.box(0, 6, 50, 18, 5, st.trim)
        for x in (-21, -12.6, 12.6, 21):
            s.drum(x, 0, 3.0, 30, marble, z=5, n=8)
        s.box(0, 6, 40, 10, 32, st.wall, z=4)
        with s.at(0, 4, 35):
            s.gable(52, 20, 3, 13, st.trim, st.roof, over=1.5, trim=g)
        portal(s, st, 0.4, 15, 26, 0, 9)
    for i in range(4):
        s.box(0, -66 - i * 1.0, 44 + i * 3, 3, (4 - i) * 1.3, st.trim)


@monument("scaled_kingdom", 0.25)
def ziggurat(s, st, stage):
    """Steps to the sun, and the serpent that keeps them."""
    block, edge, g = stone("#a89c60", h=7, w=12, contrast=0.6, moss=0.35), stone("#d4c684", h=4, w=10, contrast=0.4), gold("#f0b83c")
    scale, belly = slate("#18857f", row=4.4, w=5), plain("#f0d878")
    tiers = [(166, 78, 24), (132, 62, 24), (100, 48, 22), (70, 36, 20)][:(2, 3, 4)[stage - 1]]
    z, Y = 0, 18
    for i, (w, d, h) in enumerate(tiers):
        s.box(0, Y, w, d, h, block, z=z, taper=0.94)
        s.box(0, Y, w * 0.955, d * 0.955, 3, edge, z=z + h - 2)
        z += h
        for q in (-1, 1):
            for x in np.arange(24, w * 0.42, 17):
                s.plate([(q * x - 4, z - h + 6), (q * x + 4, z - h + 6), (q * x + 4, z - 6), (q * x - 4, z - 6)], block if i % 2 else scale, Y - d / 2 + 1.0, depth=1.6)
    # The Sun on its stand, a great aureole behind the cobra when complete.
    r, height = ((19, 46), (26, 56), (40, 105))[stage - 1]
    sun = z + height
    s.box(0, Y + 9, 9, 9, height - r * 0.65, g, z=z)
    for i in range(16):
        a = i * math.pi / 8
        ray = [(u * math.cos(t), sun + u * math.sin(t)) for t, u in
               [(a - 0.15, r*0.94), (a, r * (1.6 if i % 2 == 0 else 1.34)), (a + 0.15, r*0.94)]]
        cut(s, ray, g, Y + 5, 4, 0.65)
    cut(s, disc(0, sun, r), shine("#ff8a14", "#ffffcd", sun, r), Y + 1, 4, 1)
    ring(s, (0, Y - 3, sun), (r, 0, 0), (0, 0, r), 2.5, g)
    s.lamp((0, Y - 8, sun), 1.2, r * 2, "#ffb21a")
    n = 16  # the stair
    y0, y1 = Y - 39 - 16, Y - tiers[-1][1] / 2
    for i in range(n):
        s.box(0, y0 + (y1 - y0) * i / (n - 1), 26, abs(y1 - y0) / n + 1.4, z * (i + 1) / n, edge)
    for q in (-1, 1):
        for (w, d, h), zz in zip(tiers, np.cumsum([0] + [t[2] for t in tiers[:-1]])):
            s.box(q * w * 0.44, Y - d * 0.42, 9, 9, 6, edge, z=zz + h)
            s.flame(q * w * 0.44, Y - d * 0.42 - 1, zz + h + 6, 1.4, 0.7)
    if stage < 3:
        scaffold(s, -46, -16, Y - 20, z, z + 42)
        scaffold(s, 16, 46, Y - 20, z, z + 30)
        s.box(0, Y + 2, 40, 22, 14, block, z=z)
    if stage == 2:
        for q in (-1, 1):
            s.tube(curve([(q * 88, 0, 10), (q * 78, -8, 34), (q * 62, 0, 60), (q * 40, 4, 74)], 4), np.linspace(4, 9, 13), scale, 8)
    if stage == 3:
        # the coils, the raised neck, the hood
        for i, (r, zz) in enumerate(((46, z + 5), (38, z + 18))):
            ring(s, (0, Y, zz), (r, 0, 0), (0, r * 0.62, 0), 9.5 - i, scale, 28, k=9)
        s.tube(curve([(26, Y + 8, z + 18), (12, Y + 10, z + 40), (0, Y + 4, z + 66), (0, Y - 2, z + 96)], 4), np.linspace(11, 10, 13), scale, 10)
        c = z + 76
        cut(s, whole([(0, c - 36), (12, c - 26), (32, c - 2), (42, c + 24), (36, c + 44), (18, c + 56), (0, c + 60)]), scale, Y - 4, 7, bevel=3)
        for i in range(7):
            w = 8 + 1.2 * i
            s.plate([(-w, c - 24 + i * 9), (w, c - 24 + i * 9), (w + 1, c - 16.5 + i * 9), (-w - 1, c - 16.5 + i * 9)], belly, Y - 10, depth=3 + i * 0.3)
        both(s, [(18, c + 10), (28, c + 18), (30, c + 30), (22, c + 36), (15, c + 26)], g, Y - 10.6, 1.4, bevel=0.5)
        with s.at(0, Y - 8, c + 40):
            cut(s, [(-15, 6), (-17, 18), (-10, 28), (10, 28), (17, 18), (15, 6), (7, -6), (-7, -6)], scale, 0, 20, 6)
            for q in (-1, 1):
                s.plate([(q * 5, 16), (q * 13, 20), (q * 12, 13), (q * 6, 12)], plain("#ffb020", light=1.0), -20.4, line=0.3)
                s.plate([(q * 3, -4), (q * 6, -4), (q * 4.4, -15)], plain("#fff8e0"), -18, depth=1, line=0.4)
            s.lamp((0, -32, 16), 1.2, 30, st.lamp)
            s.tube([(0, -20, 0), (0, -30, -5), (-4, -34, -12)], [1.2, 1.0, 0], plain("#d83a30"), 4)
    portal(s, st, y0 - 2.4, 16, 24, 0)


@monument("scorched_host", 0.4)
def phoenix(s, st, stage):
    """The Republic's batteries salute the phoenix rising over the Arsenal."""
    ash, coal = rock("#4a3634"), rock("#33262a")
    for x, y, r, h in ((-36, 30, 28, 44), (36, 32, 28, 40), (0, 38, 34, 60), (-72, 20, 20, 28), (74, 18, 20, 26)):
        s.boulder(x, y, r, h, coal, seed=x + 800, n=8)
    k = (0.45, 0.76, 1.0)[stage - 1]
    b = 78
    if stage > 1:
        for q in (-1, 1):
            n = 10
            for i in reversed(range(n)):  # long feathers, burning at the ends
                u = i / (n - 1)
                a = math.radians(80 - 96 * u)
                L = (138 - 62 * u) * k
                bx, bz = q * (12 + 12 * u), b + 34 - 16 * u
                ex, ez = bx + q * L * math.cos(a) * 1.0, bz + L * math.sin(a) * 0.98
                ex = q * min(abs(ex), 108)
                p = curve([(bx, 28, bz), (bx + (ex - bx) * 0.36 + q * 14, 24 - i, bz + (ez - bz) * 0.52), (ex, 26 - i, ez)], 4)
                m = far_fire(bx, bz, L)
                blade(s, p, [5, 7.5, 9, 10, 10.5, 10, 9, 6, 0.8], m)
            s.lamp((q * 60, -10, b + 74), 1.2, 60, st.lamp)
    for i in range(7):  # the tail
        x = (i - 3) * 10 * k
        blade(s, curve([(x * 0.3, 2, b), (x, -12, b - 36), (x * 1.6, -16, b - 70)], 3), [4, 6, 7, 7, 6, 4, 0.6], far_fire(0, b, 74))
    s.tube(curve([(0, 14, 40), (0, 6, b + 6), (0, 4, b + 40), (0, 2, b + 66)], 4), [15, 17, 19, 20, 20, 19, 17, 14, 12, 10, 9, 8.5, 8] if stage > 1 else [10] * 13, ash, 10)
    if stage == 1:
        scaffold(s, -40, -14, -14, 20, 142)
        scaffold(s, 14, 40, -14, 20, 142)
        s.flame(0, -10, b + 2, 3, 1.2)
    else:
        with s.at(0, 0, b + 72):  # the head, turned
            cut(s, [(-12, 4), (-6, 14), (6, 15), (14, 8), (30, 1), (14, -2), (8, -10), (-10, -10)], ash, 8, 16, 4)
            cut(s, [(13, 8), (32, 0), (14, -2)], gold("#f0a838"), -8, 3, 1)
            s.plate([(2, 7), (9, 6), (3, 3)], plain("#ffe070", light=1.0), -9.4, line=0.2)
            for a, L in ((100, 30), (122, 36), (142, 30)):
                a = math.radians(a)
                blade(s, [(-4, 0, 12), (-4 + L * 0.6 * math.cos(a), -1, 12 + L * 0.6 * math.sin(a)), (-4 + L * math.cos(a), 0, 12 + L * math.sin(a))], [2.4, 4.4, 0.4], plain("#ff9a30"))
        r = 9 if stage == 2 else 12
        z = b + 30
        cut(s, [(-r, z), (0, z + r * 1.5), (r, z), (0, z - r * 1.5)], shine("#d01818", "#ffd0a0", z, r * 1.6), -14, 5, 2)
        s.lamp((0, -34, z), 1.8, 50, "#ff5a30")
    for q in (-1, 1):
        s.horn([(q * 8, 2, 54), (q * 14, -10, 44), (q * 12, -18, 30)], 5, gold("#c8842c"), 6, 3)
    at_towers(s, st, [(-60, -2, 14, 72), (60, -2, 14, 72), (-88, 0, 11, 48), (88, 0, 11, 48)][:2 * min(stage, 2)])
    s.box(0, 4, 56, 30, 34, st.wall, taper=0.92)
    s.box(0, 4, 55, 31, 3, st.trim, z=32)
    bronze, g, wood_ = gold("#c48437"), gold("#ffd05a"), wood("#a41b20")
    for q in (-1, 1):
        # A tricolour above each carriage.
        x = q * 42
        h = 77 + 6 * stage
        s.tube([(x, -7, 18), (x, -7, h + 3)], [1.8, 1.8], g)
        ball(s, x, -7, h + 4, 3.2, g)
        for i, colour in enumerate(("#1c3669", "#fff4dc", "#d32129")):
            l = x + q*9*i
            s.plate([(l, h), (l + q*9, h), (l + q*9, h - 29), (l, h - 29)], plain(colour), -9, depth=1.5, line=0.4)
        # Cast barrel, flared muzzle, dark bore and spoked wheel.
        barrel = [(q*x, -y, z) for x, y, z in ((24, 16, 33), (28, 18, 35), (67, 32, 54), (69, 33, 55), (75, 35, 58))]
        s.tube(barrel, [6, 11, 8, 11, 11], bronze, 12)
        s.tube([barrel[-1], (q*76, -35.4, 58.5)], [8, 8], coal, 12)
        x = q*38
        ring(s, (x, -34, 27), (16, 0, 0), (0, 0, 16), 3.5, wood_, 18)
        for a in np.arange(4) * math.pi / 4:
            s.tube([(x + t*15*math.cos(a), -34, 27 + t*15*math.sin(a)) for t in (-1, 1)], [1.6, 1.6], bronze, 5)
        ball(s, x, -35, 27, 5.3, g, 10, 6)
    portal(s, st, -12, 18, 27, 4)


def far_fire(cx, cz, L):
    """Charred at the root, burning at the tip."""
    a, b, c = rgb("#3c2424"), rgb("#d83c10"), rgb("#ffd860")

    def f(u, v, U, V, P, s):
        d = np.hypot(P[:, 0] - cx, P[:, 2] - cz) / L
        t = np.clip(d * 1.25 - 0.18 + (noise(P[:, 0] * 0.25, P[:, 2] * 0.25, 8) - 0.5) * 0.35, 0, 1)[:, None]
        col = np.where(t < 0.55, a + (b - a) * t / 0.55, b + (c - b) * (t - 0.55) / 0.45)
        return col * (1 - t) + 0.001, col * np.clip(t * 1.1, 0.25, 1)

    return f


@monument("sidar", 0.35)
def hourglass(s, st, stage):
    """The hour the Sidar stepped out of."""
    pale, dark, silver = stone("#c8cad4", h=5, w=9, contrast=0.4), stone("#6d7082", h=5, w=9), plain("#d8dce8")
    z = terrace(s, st, 118, 50, 14, 7, 2)
    H, Y = 178, 14
    for h, r, m in ((0, 56, dark), (6, 52, pale), (12, 48, silver)):
        s.drum(0, Y, r, 7, m, z=z + h, n=20)
    posts = [(46 * math.cos(a), Y + 46 * math.sin(a)) for a in (0.0, math.pi, 1.05, 2.09, -1.95, -1.19)]
    ph = H if stage > 1 else 92
    for x, y in posts:
        s.drum(x, y, 4.4, ph - 30, pale, z=z + 18, n=8)
        for zz in (20, ph / 2, ph - 18):
            s.drum(x, y, 6.2, 4, silver, z=z + zz, n=8)
    if stage == 1:
        scaffold(s, -66, -36, -38, 0, 134)
        scaffold(s, 36, 66, -38, 0, 134)
        s.lathe(0, Y, z + 19, [(12, 0), (30, 8), (36, 26), (34, 38)], plain("#a8d8d0"), 18)
    else:
        for h, r, m in ((H - 12, 48, silver), (H - 6, 52, pale), (H, 56, dark)):
            s.drum(0, Y, r, 7, m, z=z + h, n=20)
        bulb = [(10, 0), (30, 6), (39, 24), (36, 44), (20, 62), (5, 74), (5, 78), (20, 90), (36, 108), (39, 128), (30, 146), (10, 152)]
        lit = 0.2 if stage == 2 else 1.0
        s.lathe(0, Y, z + 17, bulb, sand(z + 17, lit, stage == 3), 22)
        s.lamp((0, -40, z + 50), 1.0 + 0.6 * (stage == 3), 60, "#8cf0d8")
        s.lamp((0, -40, z + 130), 0.8 + 0.6 * (stage == 3), 60, "#8cf0d8")
    if stage == 3:
        with s.at(0, Y, z + H + 7):
            s.prism(s.ngon(0, 0, 26, 4, math.pi / 4), 5, pale)
            s.prism(s.ngon(0, 0, 18, 4, math.pi / 4), 22, st.roof, taper=0.03, z=5)
        g = np.random.default_rng(3)
        for i in range(12):
            ball(s, g.uniform(-90, 90), -14, g.uniform(110, 220), 1.6, plain("#d8fff4", light=1.0), 6, 4)
    at_towers(s, st, [(-76, 2, 15, 88), (76, 2, 15, 88), (-94, -6, 11, 52), (94, -6, 11, 52)][:2 * min(stage, 2)])
    portal(s, st, -44, 16, 22, 3)


def sand(z0, lit, running):
    """Glass with pale light in it, brightest where the sand is."""
    glass, grain = rgb("#a4f0e2"), rgb("#fffff0")

    def f(u, v, U, V, P, s):
        z, x = P[:, 2] - z0, P[:, 0]
        low = z < 34 - np.abs(x) * 0.55
        high = (z > 80) & (z < 112 + np.abs(x) * 0.12)
        fall = running & (np.abs(x) < 2.6) & (z < 82)
        t = np.where(low | high | fall, 1.0, 0.0)[:, None]
        streak = (np.abs(x + 17 + (z - 40) * 0.05) < 2.2)[:, None]
        own = (glass * (0.35 + 0.35 * noise(x * 0.1, z * 0.08, 3))[:, None]) * (1 - t) + grain * t * (0.85 + 0.3 * hash2(np.floor(x), np.floor(z), 4))[:, None]
        own = np.where(streak, own * 0.6 + 0.4, own) * (0.6 + 0.4 * lit)
        return glass * 0.3 + own * 0.001, own

    return f


@monument("svartalfar", 0.4)
def crescent(s, st, stage):
    """A dark moon caught in thorns."""
    thorn, moon, rim = rock("#4a3a56"), fading("#4a2f68", "#a678d0", 60, 220), plain("#c8ff70", light=1.0)
    cx, cz, R = 0, 140, 80
    for q in (-1, 1):
        s.horn([(q * 18, 18, 0), (q * 52, 18, 26), (q * 98, 14, 74), (q * 104, 10, 134), (q * 80, 8, 178)], 15, thorn, 9, 6, 0.62)
        s.horn([(q * 8, 8, 0), (q * 34, 4, 28), (q * 74, 2, 44), (q * 92, 0, 86)], 11, thorn, 8, 6, 0.65)
        s.horn([(q * 90, 12, 56), (q * 110, 8, 72), (q * 111, 8, 96)], 6, thorn, 6, 4)
        s.horn([(q * 26, 18, 14), (q * 30, 14, 54), (q * 12, 10, 84)], 8, thorn, 7, 5)
    if stage == 1:
        cut(s, below([(cx + R * math.cos(a), cz - 22 + R * math.sin(a)) for a in np.linspace(math.pi * 1.12, math.pi * 1.88, 14)] + [(cx + 60 * math.cos(a), cz - 2 + 60 * math.sin(a)) for a in np.linspace(math.pi * 1.84, math.pi * 1.16, 12)], 200), moon, 14, 16, 5)
        scaffold(s, -84, -56, -8, 0, 128)
        scaffold(s, 56, 84, -8, 0, 128)
    else:
        gap = math.radians(38)  # half the opening, up and to the right
        up, n, r2 = math.radians(62), 36, 0.0
        e0, e1 = up + gap, up + 2 * math.pi - gap
        A = [np.array([cx + R * math.cos(t), cz + R * math.sin(t)]) for t in np.linspace(e0, e1, n + 1)]
        c2 = np.array([cx, cz]) + (R * math.cos(gap) - 6) * np.array([math.cos(up), math.sin(up)]) * 0.55
        r2 = np.linalg.norm(A[0] - c2)
        b0, b1 = math.atan2(*(A[0] - c2)[::-1]), math.atan2(*(A[-1] - c2)[::-1])
        while b1 < b0:
            b1 += 2 * math.pi
        B = [c2 + r2 * np.array([math.cos(t), math.sin(t)]) for t in np.linspace(b0, b1, n + 1)]
        M, D = flat(moon), 20
        s.new()
        for k in range(n if stage == 3 else 24):
            a, b, c, d = A[k], A[k + 1], B[k + 1], B[k]
            m, o = (a + b + c + d) / 4, (a + b) / 2 - np.array([cx, cz])
            o = o / np.linalg.norm(o)
            e = lambda p, q, u: p + (q - p) * u  # the ridge runs a third of the way in
            r0, r1 = e(a, d, 0.35), e(b, c, 0.35)
            for quad in (((*a, 1), (*b, 1), (*r1, 0), (*r0, 0)), ((*r0, 0), (*r1, 0), (*c, 1), (*d, 1))):
                s.poly([(x, 14 - D + 9 * w, zz) for x, zz, w in quad], M, (m[0], 60, m[1]))
            s.poly([(a[0], 14 - D + 9, a[1]), (b[0], 14 - D + 9, b[1]), (b[0], 14, b[1]), (a[0], 14, a[1])], M, (*(m - o * 4)[:1], 8, (m - o * 4)[1]))
            q = (c + d) / 2
            s.poly([(d[0], 14 - D + 9, d[1]), (c[0], 14 - D + 9, c[1]), (c[0], 14, c[1]), (d[0], 14, d[1])], M, (q[0] + (q - c2)[0] * 0.1, 8, q[1] + (q - c2)[1] * 0.1))
        s.tube([(p[0], 2, p[1]) for p in B[: n + 1 if stage == 3 else 25]], [1.7] * (n + 1 if stage == 3 else 25), rim, 5, line=0)
        if stage == 2:
            scaffold(s, 44, 78, -10, 0, 142)
        s.lamp((0, -20, cz + 6), 1.8, 90, "#9aff5a")
        for x, z, r in ((-56, 118, 6), (-36, 90, 8), (-8, 74, 5), (16, 72, 4)):
            cut(s, disc(x, z, r, 12), plain("#3a2452"), -6.4, 0.8, 0)
    if stage == 3:
        r = 15
        ball(s, 20, 4, cz + 34, r, shine("#5ac830", "#fbffd8", cz + 36, r, 20), 16, 10)
    for x, y, z in ((-66, -8, 58), (66, -8, 60), (-88, -2, 92), (90, -2, 96))[:2 * min(stage, 2)]:
        s.tube([(x, y, z + 14), (x, y, z)], [0.5, 0.5], thorn, 4)
        ball(s, x, y, z - 3, 4, plain("#d0ff80", light=1.0), 8, 6)
        s.lamp((x, y - 5, z - 3), 0.9, 24, "#9aff5a")
    at_towers(s, st, [(-42, -10, 13, 62), (42, -10, 13, 62), (-72, -8, 11, 46), (72, -8, 11, 46)][:2 * min(stage, 2)])
    s.box(0, 2, 40, 24, 40, st.wall, taper=0.9)
    with s.at(0, 2, 38):
        s.prism(s.ngon(0, 0, 26, 5, 0.3), 30, st.roof, taper=0.03)
    portal(s, st, -10.6, 17, 24, 4)
