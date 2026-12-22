"""Each civilization's stone, roof, light, tower and trees for its city cards (settlements.py draws them;
docs/HD2D.md 5c)."""
import math
from types import SimpleNamespace

import numpy as np

from citykit import gold, leaves, paving, plain, rock, slate, stone, turf, wood
from settle_parts import ball, blade, crystal, curve, dome, flat, glow, ice, onion, ring, slit, striped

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


# ---- trees and other things that grow round a town

def oak(colour="#4d7a30", trunk="#5a3f28", lo=6, hi=9):
    m = leaves(colour)

    def f(s, x, y, g):
        r = g.uniform(lo, hi)
        s.drum(x, y, 1.1, r * 0.8, wood(trunk), n=6)
        s.bush(x, y, r * 0.8, r * 0.45, m, r)
        s.bush(x - r * 0.4, y - 1, r * 0.5, r * 0.4, m, r * 0.6)

    return f


def pine(colour="#2f5a35", lo=14, hi=20, thin=0.29):
    def f(s, x, y, g):
        h = g.uniform(lo, hi)
        s.pine(x, y, h, h * thin, colour=colour)

    return f


def palm(s, x, y, g):
    h = g.uniform(12, 18)
    lean = g.uniform(-3, 3)
    s.tube([(x, y, 0), (x + lean * 0.4, y, h * 0.6), (x + lean, y, h)], [1.3, 0.9, 0.8], wood("#8a6238", across=True), 5)
    m = leaves("#5f9438")
    for t in range(7):
        a = t * 2 * math.pi / 7
        c, q = math.cos(a), math.sin(a)
        blade(s, [(x + lean, y, h), (x + lean + 4 * c, y + 4 * q, h + 2), (x + lean + 8 * c, y + 8 * q, h - 2.5)], [0.6, 1.8, 0.2], m, across=(-q, c, 0))


def dead(colour="#4a3a34"):
    bark = rock(colour)

    def f(s, x, y, g):
        h = g.uniform(11, 16)
        for a in (-1, 0.1, 1):
            s.horn([(x, y, 0), (x + a * 1.5, y, h * 0.4), (x + a * h * 0.36, y - 1, h * (0.8 + 0.2 * abs(a - 1)))], 1.7, bark, 5, 4)

    return f


def coral(s, x, y, g):
    m = plain(("#e8788a", "#f09a78", "#d8609a")[int(g.integers(3))])
    h = g.uniform(8, 13)
    for a in (-1.1, -0.4, 0.4, 1.1):
        s.tube([(x, y, 0), (x + a * 2, y, h * 0.5), (x + a * h * 0.42, y, h * (1 - abs(a) * 0.2))], [1.6, 1.2, 0.8], m, 5)


def shard(s, x, y, g):
    for a in (-1, 0, 1):
        crystal(s, x + a * 2.5, y, 0, 2.2, g.uniform(7, 14) * (1 - abs(a) * 0.3), ice(), lean=(a * 3, 0))


def toadstool(s, x, y, g):
    r = g.uniform(3.5, 6)
    s.drum(x, y, r * 0.3, r * 1.4, plain("#f2e4cc"), n=7)
    dome(s, x, y, r * 1.2, r, plain("#d84a5c"), 0.8, 10)


def stake(s, x, y, g):
    for a in (-1, 0, 1):
        s.horn([(x + a * 3, y, 0), (x + a * 4, y - 2, 6), (x + a * 6, y - 4, g.uniform(9, 14))], 1.6, wood("#6d4a30"), 5, 3)


def bone(s, x, y, g):
    for q in (-1, 1):
        s.horn([(x + q * 4, y, 0), (x + q * 6, y, 6), (x + q * 1.5, y, g.uniform(11, 15))], 1.7, plain("#d6cdb4"), 5, 4)


def menhir(s, x, y, g):
    h = g.uniform(8, 14)
    s.boulder(x, y, h * 0.3, h, rock("#87866f"), top=rock("#87866f", moss=0.5), seed=int(h * 99), n=6)


# ---- what stands on a tower: each takes the frame of the tower's top, its width w, and whether it is a
# real tower (or a post of the wall)

def cone(rise=1.9, n=10, over=0.60, ball_=True):
    def f(s, st, w, big):
        s.prism(s.ngon(0, 0, w * over, n, math.pi / n), w * rise, st.roof, taper=0.03, z=-0.4)
        if big and ball_:
            ball(s, 0, 0, w * rise + 0.6, 1.3, st.metal, 6, 4)

    return f


def pyramid(rise=1.2, over=1.0):
    def f(s, st, w, big):
        s.hip(w, w, w * rise, st.roof, over=over)
        if big:
            s.box(0, 0, 0.9, 0.9, 4, st.metal, z=w * rise - 1)

    return f


def dome_cap(r=0.56, tall=1.0, finial=True):
    def f(s, st, w, big):
        dome(s, 0, 0, 0, w * r, st.roof, tall, 12 if big else 8)
        if finial:
            s.tube([(0, 0, w * r * tall - 0.5), (0, 0, w * r * tall + w * 0.4 + 1)], [0.8, 0], st.metal, 5)

    return f


def onion_cap(r=0.56, tall=1.0):
    def f(s, st, w, big):
        onion(s, 0, 0, 0, w * r, st.roof, tall, 12 if big else 8)

    return f


def battlement(s, st, w, big):
    s.box(0, 0, w * 1.16, w * 1.16, 3, st.trim)
    if big:
        q = w * 0.52
        s.merlons([(-q, -q), (q, -q), (q, q), (-q, q)], 3, st.wall, size=3, gap=2.4, h=3, thick=1.8)


def keep_cap(rise=1.0):
    """Battlements round a small roof."""
    def f(s, st, w, big):
        battlement(s, st, w, big)
        s.hip(w * 0.62, w * 0.62, w * rise, st.roof, z=3, over=0.6)

    return f


def pagoda(s, st, w, big):
    for i, (q, z) in enumerate(((1.0, 0), (0.72, 0.42), (0.46, 0.82))[:3 if big else 1]):
        s.hip(w * q, w * q, w * 0.36, st.roof, z=w * z, over=w * 0.22, flat=0.45 if i < 2 and big else 0.0)
        if i < 2 and big:
            s.box(0, 0, w * q * 0.66, w * q * 0.66, w * 0.2, st.wall, z=w * z + w * 0.3)
    if big:
        s.tube([(0, 0, w * 1.1), (0, 0, w * 1.75)], [0.9, 0], st.metal, 5)


def brazier(s, st, w, big):
    s.prism(s.ngon(0, 0, w * 0.42, 8), w * 0.34, st.dark, taper=1.5)
    if big:
        s.flame(0, -w * 0.1, w * 0.36, w * 0.10, 0.8)
    else:
        s.flame(0, 0, w * 0.3, w * 0.08, 0.3)


def horned(s, st, w, big):
    s.prism(s.ngon(0, 0, w * 0.56, 6, math.pi / 6), w * 1.5, st.roof, taper=0.05)
    if big:
        for q in (-1, 1):
            s.horn([(q * w * 0.4, 0, 0), (q * w * 0.95, 0, w * 0.35), (q * w * 0.8, 0, w * 1.15)], w * 0.17, st.trim, 5, 4)


def shard_cap(s, st, w, big):
    crystal(s, 0, 0, -0.5, w * 0.5, w * (2.4 if big else 1.6), st.roof)
    if big:
        for a, b in ((-1, 0.5), (1, 0.7)):
            crystal(s, a * w * 0.36, -w * 0.2, -1, w * 0.24, w * 1.5 * b, st.roof, lean=(a * w * 0.3, 0))


def toad_cap(s, st, w, big):
    r = w * 0.98
    s.lathe(0, 0, -w * 0.14, [(w * 0.3, 0), (r, 0.05), (r * 0.98, r * 0.22), (r * 0.78, r * 0.55), (r * 0.42, r * 0.80), (0, r * 0.88)], st.roof, 14 if big else 9)
    if big:
        for a, z, q in ((-0.55, 0.36, 0.11), (0.12, 0.42, 0.15), (0.62, 0.28, 0.10), (-0.18, 0.70, 0.10)):
            y = -math.sqrt(max(0, 0.80 - a * a - (z * 0.9) ** 2)) * r
            ball(s, a * r, y, z * r, q * r, plain("#fff2e0"), 7, 4, 0.7)


def shell_cap(s, st, w, big):
    """A whelk: whorls narrowing to a point."""
    z, r = 0.0, w * 0.68
    for i in range(7 if big else 3):
        h = r * 0.86
        s.lathe(math.cos(i * 1.4) * r * 0.10, math.sin(i * 1.4) * r * 0.1, z, [(r * 0.72, 0), (r, h * 0.45), (r * 0.70, h)], st.roof if i % 2 else st.roof2, 10)
        z += h * 0.86
        r *= 0.77
    s.tube([(0, 0, z), (0, 0, z + w * 0.3)], [r * 0.6, 0], st.metal, 5)


def jester(s, st, w, big):
    s.prism(s.ngon(0, 0, w * 0.62, 8, math.pi / 8), w * 1.1, st.roof, taper=0.42)
    s.horn([(0, 0, w * 1.0), (w * 0.05, 0, w * 1.7), (w * 0.55, 0, w * 2.1), (w * 0.85, 0, w * 1.7)], w * 0.27, st.roof2, 6, 4)
    if big:
        ball(s, w * 0.85, 0, w * 1.62, w * 0.15, st.metal, 7, 5)


def hide(s, st, w, big):
    """A ragged hide over crossed poles."""
    s.prism(s.ngon(0, 0, w * 0.72, 5, 0.4), w * 1.05, st.roof, taper=0.10)
    for a in (-1, 1):
        s.tube([(0, 0, w * 0.75), (a * w * 0.28, 0, w * 1.5)], [0.8, 0.4], st.trim, 4)


def thatch(s, st, w, big):
    s.hip(w, w, w * 1.7, st.roof, over=w * 0.14)
    s.hip(w * 0.52, w * 0.52, w * 0.84, plain("#eef2f4"), z=w * 0.95, over=0.4)
    if big:
        for a in (-1, 1):
            s.horn([(0, 0, w * 1.5), (a * w * 0.3, 0, w * 1.9), (a * w * 0.42, 0, w * 2.4)], 1.4, st.metal, 5, 3)


def stepped_gable(s, st, w, big):
    d = w * 0.5
    s.gable(w, w * 0.9, 0.5, w * 0.95, st.wall, st.roof, over=0.6, trim=st.trim)
    for i, q in enumerate((1.08, 0.80, 0.52, 0.24)):
        s.box(0, -d - 0.6, w * q, 2.4, w * 0.32, st.wall, z=i * w * 0.31)
        s.box(0, -d - 0.8, w * q + 1.6, 3.4, 1.7, st.trim, z=(i + 1) * w * 0.31 - 1)


def bud(s, st, w, big):
    """A leaf-green point, closed like a bud."""
    r = w * 0.58
    s.lathe(0, 0, -0.4, [(r * 0.86, 0), (r * 1.05, r * 0.6), (r * 0.80, r * 1.5), (r * 0.36, r * 2.6), (r * 0.08, r * 3.8), (0, r * 4.3)], st.roof, 8)
    if big:
        for q in (-1, 1):
            blade(s, curve([(q * r * 0.8, -1, 0), (q * r * 1.35, -1, r * 0.7), (q * r * 1.1, -1, r * 1.7)], 3), [r * 0.3] * 2 + [r * 0.34] * 2 + [r * 0.2, r * 0.1, 0], st.metal)


def smokestack(s, st, w, big):
    dome(s, 0, 0, 0, w * 0.58, st.roof, 0.85, 12)
    s.drum(0, 0, w * 0.15, w * 0.7, st.metal, z=w * 0.42, n=8)
    s.drum(0, 0, w * 0.21, w * 0.14, st.metal, z=w * 1.08, n=8)
    if big:
        s.drum(w * 0.42, 0.5, w * 0.10, w * 1.1, st.metal, n=7)


def pyramidion(s, st, w, big):
    s.prism(s.ngon(0, 0, w * 0.70, 4, math.pi / 4), w * 0.75, st.roof, taper=0.03)


def temple(s, st, w, big):
    """A small temple front under a low roof."""
    s.box(0, 0, w * 1.18, w * 1.18, 1.6, st.trim)
    s.gable(w * 0.96, w * 1.05, w * 0.42, w * 0.34, st.wall, st.roof, z=1.4, over=0.7, trim=st.trim)


def laurel_dome(s, st, w, big):
    s.drum(0, 0, w * 0.50, w * 0.32, st.trim, n=12)
    dome(s, 0, 0, w * 0.32, w * 0.56, st.roof, 0.95, 14)
    ball(s, 0, 0, w * 0.92, w * 0.09 + 0.6, st.metal, 7, 5)


def step_temple(s, st, w, big):
    for i, q in enumerate((1.14, 0.86, 0.58)):
        s.box(0, 0, w * q, w * q, w * 0.24, st.trim if i % 2 else st.roof, z=i * w * 0.24)
    if big:
        s.box(0, 0, w * 0.5, w * 0.5, w * 0.4, st.wall, z=w * 0.72)
        s.box(0, 0, w * 0.72, w * 0.72, w * 0.14, st.metal, z=w * 1.1)


def rough_top(s, st, w, big):
    s.prism(s.ngon(0, 0, w * 0.60, 5, 0.7), w * 0.35, st.roof, taper=0.7, shift=(w * 0.1, 0))


def nest(s, st, w, big):
    """A pinched point with claws."""
    r = w * 0.55
    s.lathe(0, 0, -0.3, [(r, 0), (r * 1.12, r * 0.5), (r * 0.55, r * 1.4), (r * 0.2, r * 2.4), (0, r * 3.6)], st.roof, 8)
    if big:
        for t in range(4):
            a = 0.6 + t * math.pi / 2
            c, q = math.cos(a), math.sin(a)
            s.horn([(r * c, r * q, 0), (r * 1.7 * c, r * 1.7 * q, r * 0.9), (r * 1.1 * c, r * 1.1 * q, r * 2.1)], 1.5, st.trim, 5, 3)


def winged(s, st, w, big):
    cone(1.7, 10)(s, st, w, big)
    if big and w > 10:
        for q in (-1, 1):
            for i in range(3):
                blade(s, [(q * w * 0.4, -w * 0.3, i * 1.5), (q * w * (0.95 - i * 0.16), -w * 0.3, w * (0.45 + i * 0.22)), (q * w * (1.05 - i * 0.2), -w * 0.3, w * (0.95 + i * 0.3))], [1.2, 1.8, 0], st.metal)


# ---- towers

def tower(cap, n=4, cuts=(0.6, 0.4), shrink=0.8, taper=0.95, band=1.07, win=(1.9, 0.34), foot=0.0, skirt=0.0, bulge=0.0, peak=1.3):
    """A tower of n sides (0: round) set back at each of its cuts under its cap. `peak` is the cap's height in
    widths, taken from the tower's own; `skirt` gives every storey eaves, `bulge` swells the walls."""
    sides = n or 12

    def f(s, st, x, y, w, h, turn=0.0, lean=0.0, **_):
        k = math.sqrt(2) if n == 4 else 1.06
        ring_ = lambda r: s.ngon(0, 0, r / 2 * k, sides, math.pi / sides)
        parts = cuts if h > 46 or len(cuts) < 3 else (0.6, 0.4)
        body = max(h * 0.45, h - w * peak * 0.6)
        with s.at(x, y, 0, turn if n in (4, 5, 6) else 0):
            z, q, dx = 0.0, w, 0.0
            if foot:
                s.prism(ring_(w * (1 + foot)), body * 0.12, st.dark, taper=0.86)
            for i, c in enumerate(parts):
                hh = body * c
                with s.at(dx, 0):
                    if bulge:
                        r = q / 2
                        s.lathe(0, 0, z, [(r, 0), (r * (1 + bulge), hh * 0.35), (r * (1 + bulge * 0.4), hh * 0.75), (r * taper, hh)], st.wall, sides)
                    else:
                        s.prism(ring_(q), hh, st.wall, taper=taper, z=z, shift=(lean * c, 0))
                    if hh > 8:
                        for a in (0, 70, -70) if n != 4 else (0, 90, -90):
                            with s.at(lean * c * 0.5, 0, 0, a):
                                slit(s, st, 0, z + hh * 0.44, win[0], min(9, hh * win[1]), -q * 0.5 * (1 + bulge) * (0.98 if n == 4 else 1.02), 0.18 if a == 0 else 0)
                    dx += lean * c
                z += hh
                if i < len(parts) - 1:
                    with s.at(dx, 0):
                        if skirt:
                            s.hip(q * 0.9, q * 0.9, q * 0.3, st.roof, z=z - 0.5, over=q * skirt, flat=0.55)
                            z += q * 0.12
                        elif band:
                            s.prism(ring_(q * taper * band), 1.8, st.trim, z=z - 0.6)
                    q *= shrink
            with s.at(dx, 0, z):
                if band and not skirt:
                    s.prism(ring_(q * taper * band), 1.8, st.trim, z=-0.8)
                cap(s, st, q, True)

    return f


def arch_door(kind):
    def f(s, st, w, h):
        k = h * (1.3 if kind == "pointed" else 1.0)
        o = (lambda a, b: pointed(a, b)) if kind == "pointed" else (lambda a, b: s.arch(0, 0, a, b, 0.3, 9 if kind == "round" else 0))
        s.plate(o(w + 7, k + 5), st.trim, depth=1.4)
        s.plate(o(w + 2.4, k + 2.4), st.metal, depth=2.0)
        s.plate(o(w, k), glow(st, power=1.1), depth=2.4, line=0.4)

    return f


STYLES = {"khazad": KHAZAD, "sheaim": SHEAIM}


def style(name, wall, roof, cap, build, light=("#ea7a1c", "#ffe48c", "#ffab45"), dark="#5d5652", trim="#d6c8ac", metal="#eaa52a", ground=None, pave=("#8d8172", "#6d5a42"),
          rocks="#76706a", tree=None, door="round", pitch=1.0, widths=(10, 14), heart=(27, 18), seed=None, roof2=None, square=False):
    as_mat = lambda m, f: f(m) if isinstance(m, str) else m
    st = SimpleNamespace(
        name=name, wall=as_mat(wall, lambda c: stone(c, h=3.6, w=6.5, contrast=0.75)), roof=as_mat(roof, lambda c: slate(c, row=3.0, w=4.0)),
        roof2=as_mat(roof2, lambda c: slate(c, row=3.0, w=4.0)), dark=as_mat(dark, lambda c: stone(c, h=4.4, w=8)), trim=as_mat(trim, lambda c: stone(c, h=3.0, w=6, contrast=0.5)),
        metal=as_mat(metal, gold), low=light[0], high=light[1], lamp=light[2], pitch=pitch, rock=rock(rocks), pave=paving(*pave), soil=turf(*(ground or ())),
        tower=build, door=arch_door(door), tree=tree or oak(), widths=widths, heart=heart, seed=seed if seed is not None else len(STYLES) + 3,
        turns=(0, 0, 18, -18) if square else None)
    st.cap = lambda s, x, y, w, z: _post(s, st, cap, x, y, w, z)
    STYLES[name] = st
    return st


def _post(s, st, cap, x, y, w, z):
    with s.at(x, y, z):
        cap(s, st, w * 0.9, False)


PALE, VIOLET, GREEN, RED = ("#e89a34", "#fff2b8", "#ffc670"), ("#a51fd0", "#ffc2ff", "#c04bff"), ("#2fae3a", "#dcffa0", "#7dff5a"), ("#c81a1a", "#ffb07a", "#ff4a30")
BLUE, PINK, FIRE = ("#2a86d8", "#d8f6ff", "#62bcff"), ("#e0508a", "#ffe6d8", "#ff9ab8"), ("#e0400e", "#ffd060", "#ff7a28")
SAND, SNOW, ASH, GLOOM, LUSH = ("#c9a45e", "#93753c", "#b98f55"), ("#e6edf2", "#a9bccb", "#8b8578"), ("#5f544a", "#352c28", "#4c3c32"), ("#58554f", "#33323a", "#4c443f"), ("#7fa03a", "#48681f", "#8a7a48")

style("aifon", "#f0d8c4", "#3fb4b0", shell_cap, tower(shell_cap, 0, (0.55, 0.45), 0.84, bulge=0.10, peak=2.0), PINK, dark="#b98a8c", trim="#ffe9d8", metal="#f0b45a", roof2="#f09aa0",
      ground=SAND, pave=("#d8c4a8", "#b89a70"), rocks="#b08a88", tree=coral)
style("amurites", "#dcdce6", "#3f57c8", cone(2.1), tower(cone(2.1), 0, (0.62, 0.38), 0.82, peak=2.1), BLUE, dark="#7c7f96", trim="#f4f2ea", tree=pine("#3c6a4a"), door="pointed", widths=(9, 13))
style("balseraphs", striped("#e8d8a8", "#d8558e", 9), striped("#c43a8a", "#f0c040", 6), jester, tower(jester, 0, (0.58, 0.42), 0.86, peak=1.9), dark="#7a3a62", trim="#f2cf5a", metal="#f4c63a",
      roof2=striped("#7a3aa8", "#e85a9a", 5), tree=oak("#8a4a88"))
style("bannor", "#ece4d2", "#c23a30", pyramid(2.2, 0.6), tower(pyramid(2.2, 0.6), 4, (0.5, 0.3, 0.2), 0.80, peak=2.1), PALE, dark="#8f867a", trim="#fbf4e4", door="pointed", square=True)
style("barbarian", wood("#7d5636", 3.0), "#94382a", hide, tower(hide, 5, (0.66, 0.34), 1.05, taper=0.90, peak=1.3), FIRE, dark=wood("#4d3422"), trim=wood("#a07a4c"), metal=plain("#dcd0b4"), ground=ASH,
      pave=("#6f5c46", "#5a4430"), tree=stake, pitch=0.9)
style("brood", rock("#8a7a9c"), rock("#6a5684"), nest, tower(nest, 7, (0.6, 0.4), 0.78, taper=0.80, band=0, bulge=0.16, peak=1.9), ("#b03ae0", "#ffd0f4", "#d070ff"), dark=rock("#54465f"), trim=plain("#d8cfe0"),
      metal=plain("#e8e0ee"), ground=GLOOM, pave=("#6d6474", "#4b4250"), rocks="#5f546c", tree=dead("#6d6078"), door="pointed")
style("calabim", "#5d4a55", "#8c1c30", cone(2.7, 6, 0.6, False), tower(cone(2.7, 6, 0.6, False), 6, (0.6, 0.4), 0.76, foot=0.2, peak=2.5), RED, dark="#3a2d36", trim="#cdb9a2", metal="#c9a05a", ground=GLOOM,
      pave=("#5f5254", "#433436"), rocks="#4b4048", tree=dead("#3d2f36"), door="pointed", pitch=1.6, widths=(8, 12), heart=(23, 15))
style("clan_of_embers", "#7a5a48", "#d8661e", brazier, tower(brazier, 6, (0.62, 0.38), 0.84, taper=0.84, foot=0.2, peak=0.9), FIRE, dark="#45332c", trim="#b0834e", metal="#b86a30", ground=ASH,
      pave=("#6d5646", "#4d382c"), rocks="#54443c", tree=dead())
style("dawn_knights", "#f0e4c4", "#e6ae34", cone(1.9), tower(cone(1.9), 0, (0.6, 0.4), 0.80, peak=1.8), PALE, dark="#a89468", trim="#fff6da", metal="#ffd45a")
style("doviello", wood("#8a6a48", 3.6), slate("#8d8066", row=2.4, w=2.4), thatch, tower(thatch, 4, (0.62, 0.38), 0.86, taper=0.92, peak=1.8), dark=wood("#54402e"), trim=wood("#b08a5c"), metal=plain("#e8e0cc"),
      ground=SNOW, pave=("#9a9286", "#746650"), rocks="#7d7f80", tree=pine("#4a6a5a"), door="cut", pitch=1.4, square=True)
style("elohim", "#f2ecdc", "#3c78b8", pagoda, tower(pagoda, 4, (0.40, 0.33, 0.27), 0.82, skirt=0.20, peak=1.5), PALE, dark="#94724e", trim="#e9d6a8", tree=oak("#e69ab4"), door="cut", square=True, widths=(11, 15))
style("fey_court", plain("#f0dfc6"), plain("#e0466a"), toad_cap, tower(toad_cap, 0, (0.55, 0.45), 0.86, taper=0.84, band=1.0, bulge=0.12, peak=1.2), ("#8ec02c", "#fbffc0", "#d8ff7a"), dark=wood("#7a5638"), trim=leaves("#d870a0"),
      metal=plain("#9ad05a"), ground=LUSH, rocks="#7f8a66", tree=toadstool, widths=(8, 12), heart=(24, 16))
style("free_city", stone("#b8543a", h=2.8, w=5, contrast=0.8), "#d0703c", stepped_gable, tower(stepped_gable, 4, (0.42, 0.32, 0.26), 0.96, taper=1.0, band=1.04, win=(2.8, 0.42), peak=1.0), PALE, dark="#6d3a2c", trim="#f4e6cc",
      square=True, widths=(11, 14))
style("free_companies", "#d8bc8e", "#c4543a", keep_cap(0.8), tower(keep_cap(0.8), 4, (0.62, 0.38), 0.86, taper=0.93, peak=1.0), dark="#8a7050", trim="#ecd8b0", metal="#f0be3c", tree=oak("#7a8a3c"), square=True, widths=(12, 16))
style("grigori", "#ece0c6", "#2f8580", cone(1.6, 8), tower(cone(1.6, 8), 8, (0.44, 0.32, 0.24), 0.86, band=1.12, win=(2.4, 0.36), peak=1.6), PALE, dark="#7a5a40", trim=wood("#8a5c38"), metal="#d08a40")
style("hill_clans", rock("#a09c84"), rock("#8d9268", moss=0.55), rough_top, tower(rough_top, 5, (0.72, 0.28), 0.74, taper=0.84, band=0, peak=0.4), ("#e8a020", "#fff0a0", "#ffc850"), dark=rock("#6d6a58"), trim=rock("#bab596"),
      metal=plain("#e8c45a"), ground=LUSH, rocks="#8d8b74", tree=menhir, door="cut", widths=(10, 15))
style("hippus", striped("#f4e6c8", "#d88a3c", 22, 0.0), striped("#f6e8cc", "#c8702c", 7, 0.0), cone(1.5, 9, 0.80), tower(cone(1.5, 9, 0.80), 0, (0.6, 0.4), 0.80, taper=0.92, peak=1.6), dark=wood("#6d4426"), trim=wood("#a8703c"),
      metal="#e8a83c", ground=("#a9a043", "#6d6a28", "#a07c48"), tree=oak("#8a8a34"))
style("illians", stone("#c4d8e6", h=4.5, w=9, contrast=0.4), ice("#8ad0f4"), shard_cap, tower(shard_cap, 6, (0.62, 0.38), 0.76, taper=0.84, peak=2.4), BLUE, dark="#6f8ba6", trim="#f2f8fc", metal=plain("#eaf6ff"), ground=SNOW,
      pave=("#b8c8d4", "#8b98a4"), rocks="#8b9cad", tree=shard, door="pointed", pitch=1.6)
style("infernal", "#5a3a36", "#8a241a", horned, tower(horned, 6, (0.62, 0.38), 0.76, taper=0.84, foot=0.25, peak=1.6), FIRE, dark="#321f20", trim=rock("#3c2a2c"), metal=plain("#ff8a3a"), ground=ASH, pave=("#5a4038", "#3c2622"),
      rocks="#432f2e", tree=dead("#34211f"), door="pointed", pitch=1.6)
style("kuriotates", "#f2e8cc", "#e2b040", cone(2.4, 8), tower(cone(2.4, 8), 8, (0.48, 0.30, 0.22), 0.78, peak=2.2), ("#e08ad0", "#fff0e8", "#f4b8ff"), dark="#a08c6c", trim="#fff8e4", metal="#ffcf4a", door="pointed", widths=(9, 13), heart=(25, 16))
style("lanun", striped("#f6f0e0", "#d8604a", 15, 0.0), "#2a9c98", cone(1.0, 10, 0.68), tower(cone(1.0, 10, 0.68), 0, (0.76, 0.24), 0.74, taper=0.80, band=1.25, peak=1.1), dark="#7a8a86", trim="#faf4e6", metal="#f0c050", ground=SAND,
      pave=("#c8b48c", "#a08458"), tree=palm)
style("ljosalfar", "#e2e6cc", "#58a838", bud, tower(bud, 0, (0.64, 0.36), 0.78, taper=0.86, peak=2.6), ("#b8b020", "#ffffc8", "#f4f07a"), dark="#7d8a62", trim="#f6f4dc", metal=leaves("#8cc850"), ground=LUSH, tree=oak("#5f9a30", lo=8, hi=12),
      door="pointed", widths=(8, 12), heart=(23, 15))
style("luchuirp", "#a88a6c", gold("#c87840", ribs=5), smokestack, tower(smokestack, 8, (0.6, 0.4), 0.88, taper=0.96, band=1.12, peak=1.2), dark="#5c4a40", trim=gold("#b8743c", rivets=5), metal=gold("#5f8a6c"), tree=pine("#4a6a34"), widths=(11, 15))
style("malakim", "#e6c48c", "#28a08c", onion_cap(0.58), tower(onion_cap(0.58), 0, (0.66, 0.34), 0.78, taper=0.94, band=1.24, peak=1.4), PALE, dark="#b08a54", trim="#f8e4b8", metal="#ffc83c", ground=SAND, pave=("#d8b880", "#b08c54"),
      rocks="#b89468", tree=palm, widths=(9, 13))
style("mercurians", "#f6f4ee", "#e8c25a", winged, tower(winged, 0, (0.62, 0.38), 0.82, peak=1.7), ("#f0c040", "#ffffee", "#ffeaa0"), dark="#b4b0a8", trim="#ffffff", metal="#ffd860", pave=("#d8d2c4", "#a89c80"), tree=pine("#5c8a4a", thin=0.2))
style("necropolis", "#5f6660", "#39453e", cone(2.4, 5, 0.6, False), tower(cone(2.4, 5, 0.6, False), 5, (0.62, 0.38), 0.78, foot=0.2, peak=2.2), GREEN, dark="#363c3a", trim=plain("#d4ccb2"), metal=plain("#d4ccb2"), ground=GLOOM,
      pave=("#5d625c", "#40433c"), rocks="#4d5450", tree=bone, door="pointed", pitch=1.6, widths=(8, 12), heart=(23, 15))
style("patrians", "#f0eae6", "#9a6cc8", laurel_dome, tower(laurel_dome, 0, (0.60, 0.40), 0.84, taper=0.97, band=1.2, peak=1.0), PALE, dark="#a89cac", trim="#fffaf4", metal="#f0c048", pave=("#d8cec8", "#a89480"), tree=pine("#4a7040", thin=0.2), widths=(11, 15))
style("scaled_kingdom", "#a8a068", "#5f8a50", step_temple, tower(step_temple, 4, (0.46, 0.32, 0.22), 0.80, taper=0.86, band=1.10, peak=1.1), dark="#5f6640", trim="#d0c284", metal="#f0b83c", ground=LUSH, rocks="#7d8258", tree=palm,
      door="cut", square=True, widths=(12, 16))
style("scorched_host", "#6d5450", "#c0361e", cone(2.3, 4, 0.72, False), tower(cone(2.3, 4, 0.72, False), 4, (0.5, 0.3, 0.2), 0.80, taper=0.92, peak=2.2), FIRE, dark="#3d2c2c", trim="#a88a70", metal="#f08a30", ground=ASH,
      pave=("#665048", "#48342e"), rocks="#4d3c3a", tree=dead("#3a2826"), door="pointed", pitch=1.5, widths=(9, 13), heart=(25, 16), square=True)
style("sidar", "#c4c6d0", "#8c90a8", pyramidion, tower(pyramidion, 4, (0.80, 0.20), 0.9, taper=0.72, band=1.02, peak=0.7), ("#38a890", "#e4fff4", "#8cf0d8"), dark="#6d7080", trim="#e2e4ec", metal=plain("#b8f0e0"), ground=("#7a8268", "#4c5648", "#7a7468"),
      pave=("#a8aab4", "#787a80"), rocks="#80828e", tree=pine("#3f5a54", thin=0.2), square=True, widths=(9, 13))
style("svartalfar", wood("#6d5a7a", 3.0), "#7a3a9c", cone(2.0, 5, 0.86, False), tower(cone(2.0, 5, 0.86, False), 5, (0.60, 0.40), 0.84, taper=0.88, band=1.2, peak=1.9), GREEN, dark=wood("#423450"), trim=wood("#8c749c"), metal=plain("#b8e868"),
      ground=GLOOM, pave=("#5a5264", "#403a46"), rocks="#4c4656", tree=oak("#7d3f94", "#3c2c40", 8, 12), door="pointed", pitch=1.7, widths=(8, 12), heart=(23, 15))
