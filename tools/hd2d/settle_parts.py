"""The pieces every settlement shares (settlements.py draws them; docs/HD2D.md 5c): lit openings, houses,
walls, scaffolds, and the shapes the towers and monuments are cut from."""
import math

import numpy as np

from citykit import fire, noise, rgb, wood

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


# ---- round a capital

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


# ---- shapes

def flat(mat):
    """The material laid over the wall as a whole, so a shape cut into triangles shows no seams."""
    return lambda u, v, U, V, P, s: mat(P[:, 0] + 400, P[:, 2] + 60, np.maximum(U, 900), np.maximum(V, 900), P, 7)


def _ears(o):
    """A simple outline, counter-clockwise, cut into triangles."""
    left, out = list(range(len(o))), []
    side = lambda a, b, c: (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    while len(left) > 3:
        for k in range(len(left)):
            i, j, m = left[k - 1], left[k], left[(k + 1) % len(left)]
            a, b, c = o[i], o[j], o[m]
            if side(a, b, c) <= 1e-9:
                continue
            if any(side(a, b, o[q]) >= 0 and side(b, c, o[q]) >= 0 and side(c, a, o[q]) >= 0 for q in left if q not in (i, j, m)):
                continue
            out.append((i, j, m))
            left.pop(k)
            break
        else:
            left.pop(0)
    return out + [tuple(left)]


def cut(s, o, mat, y=0.0, depth=8.0, bevel=2.5, side=None, line=1.0):
    """Any outline [(x, z), ...] standing out of the plane y by depth, its rim bevelled to catch the light."""
    o = [np.array(p, float) for p in o]
    if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(o, o[1:] + o[:1])) < 0:
        o = o[::-1]
    n = len(o)
    nrm = []
    for i in range(n):
        d = o[(i + 1) % n] - o[i]
        nrm.append(np.array([d[1], -d[0]]) / max(np.linalg.norm(d), 1e-6))
    inner = []
    for i in range(n):
        m = nrm[i - 1] + nrm[i]
        m = m / max(np.linalg.norm(m), 0.3)
        inner.append(o[i] - m * bevel / max(m @ nrm[i], 0.45))
    mat, side = flat(mat), flat(side or mat)
    s.new()
    for i, j, k in _ears(inner):
        s.poly([(*inner[q][:1], y - depth, inner[q][1]) for q in (i, j, k)], mat, (*inner[i][:1], y + 60, inner[i][1]), line=line)
    for i in range(n):
        j = (i + 1) % n
        a, b, c, d = o[i], o[j], inner[j], inner[i]
        mid = (a + b) / 2 - nrm[i] * 6
        if bevel:
            s.poly([(a[0], y - depth + bevel, a[1]), (b[0], y - depth + bevel, b[1]), (c[0], y - depth, c[1]), (d[0], y - depth, d[1])], side, (mid[0], y + 6, mid[1]), line=line)
        s.poly([(a[0], y - depth + bevel, a[1]), (b[0], y - depth + bevel, b[1]), (b[0], y, b[1]), (a[0], y, a[1])], side, (mid[0], y - depth / 2, mid[1]), line=line)


def both(s, o, mat, y=0.0, depth=6.0, **k):
    """The outline and its mirror image."""
    for q in (-1, 1):
        cut(s, [(q * a, b) for a, b in o], mat, y, depth, **k)


def below(o, z):
    """The part of an outline under a height: what is built of it so far."""
    out = []
    for a, b in zip(o, o[1:] + o[:1]):
        if a[1] <= z:
            out.append(a)
        if (a[1] - z) * (b[1] - z) < 0:
            t = (z - a[1]) / (b[1] - a[1])
            out.append((a[0] + (b[0] - a[0]) * t, z))
    return out


def disc(x, z, r, n=28, a0=0.0, a1=2 * math.pi, rz=None):
    m = n if a1 - a0 > 6.28 else n + 1
    return [(x + r * math.cos(a0 + (a1 - a0) * i / n), z + (rz or r) * math.sin(a0 + (a1 - a0) * i / n)) for i in range(m)]


def ring(s, c, a, b, rad, mat, n=36, t0=0.0, t1=2 * math.pi, k=6):
    """A hoop round c: a and b are its two half axes in space."""
    c, a, b = (np.array(q, float) for q in (c, a, b))
    t = np.linspace(t0, t1, n + 1)
    s.tube([c + a * math.cos(q) + b * math.sin(q) for q in t], [rad] * (n + 1), mat, k, line=0.5)


def ball(s, x, y, z, r, mat, n=16, m=8, squash=1.0):
    p = [(r * math.sin(math.pi * i / m), r * squash * (1 - math.cos(math.pi * i / m))) for i in range(m + 1)]
    s.lathe(x, y, z - r * squash, p, mat, n)


def onion(s, x, y, z, r, mat, tall=1.0, n=12):
    p = [(0.80, 0), (1.0, 0.28), (1.02, 0.55), (0.84, 0.92), (0.46, 1.30), (0.18, 1.62), (0.05, 2.05), (0, 2.3)]
    s.lathe(x, y, z, [(r * a, r * b * tall) for a, b in p], mat, n)


def dome(s, x, y, z, r, mat, tall=1.0, n=14):
    s.lathe(x, y, z, [(r * math.cos(t), r * tall * math.sin(t)) for t in np.linspace(0, math.pi / 2, 7)], mat, n)


def crystal(s, x, y, z, r, h, mat, lean=(0, 0), n=6, tip=0.34, turn=0.3):
    """A six-sided shard with a pointed end."""
    a = h * (1 - tip)
    with s.at(x, y, z):
        s.prism(s.ngon(0, 0, r, n, turn), a, mat, taper=0.86, shift=(lean[0] * (1 - tip), lean[1] * (1 - tip)))
        s.prism(s.ngon(lean[0] * (1 - tip), lean[1] * (1 - tip), r * 0.86, n, turn), h * tip, mat, taper=0.02, z=a, shift=(lean[0] * tip, lean[1] * tip))


def blade(s, pts, wide, mat, across=None, line=0.7, fold=0.25):
    """A feather, petal or leaf: a strip along the points, each with its width, folded a little along the middle."""
    p = np.array(pts, float)
    m = len(p)
    s.new()
    rows = []
    for i in range(m):
        t = p[min(i + 1, m - 1)] - p[max(i - 1, 0)]
        t /= np.linalg.norm(t)
        w = np.cross(t, np.array(across, float) if across is not None else np.array([0, -1.0, 0.35]))
        w /= max(np.linalg.norm(w), 1e-6)
        out = np.cross(w, t)
        out = out if out[1] < 0 else -out
        rows.append((p[i] - w * wide[i], p[i] + out * wide[i] * fold, p[i] + w * wide[i]))
    for a, b in zip(rows, rows[1:]):
        for q in (0, 1):
            s.poly([a[q], a[q + 1], b[q + 1], b[q]], mat, None, line=line)


def curve(pts, k=5):
    """Points along a smooth line through these."""
    p = np.array(pts, float)
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    c = []
    for i in range(1, len(q) - 2):
        a, b, d, e = q[i - 1:i + 3]
        c += [0.5 * (2 * b + (d - a) * t + (2 * a - 5 * b + 4 * d - e) * t * t + (3 * b - a - 3 * d + e) * t ** 3) for t in np.arange(k) / k]
    return c + [p[-1]]


def portal(s, st, y, w, h, steps=4, round_top=0, frame=None):
    """The monument's lit gate, with steps down to the town."""
    a = lambda dw, dh: s.arch(0, 0, w + dw, h + dh, 0.3, round_top)
    s.plate(a(9, 6), frame or st.trim, y, depth=2)
    s.plate(a(3.5, 2.6), st.dark, y, depth=2.6)
    s.plate(a(0, 0), glow(st, power=1.1), y, depth=3.2, line=0.4)
    s.lamp((0, y - 14, h * 0.35), 1.6, 34, st.lamp)
    for i in range(steps):
        s.box(0, y - 5 - i * 4.4, w + 6 + i * 5, 4.6, (steps - i) * 2.0, st.trim)


# ---- materials

def striped(a, b, pitch=7.0, slant=0.9):
    """Two colours winding up a tower."""
    a, b = rgb(a), rgb(b)

    def f(u, v, U, V, P, s):
        q = ((v + u * slant) % pitch) / pitch
        k = 0.93 + (noise(u * 0.8, v * 0.8, s) - 0.5) * 0.2
        k = np.where((q < 0.06) | (np.abs(q - 0.5) < 0.03), k * 0.7, k)
        return np.where((q < 0.5)[:, None], a, b) * k[:, None], None

    return f


def ice(base="#8fd4f2", glow_=0.16):
    """Clear ice: pale at the edges, lit a little from inside, with long flaws."""
    base = rgb(base)

    def f(u, v, U, V, P, s):
        e = np.minimum(np.minimum(u, U - u), np.minimum(v, V - v))
        k = 0.80 + 0.30 * v / np.maximum(V, 1) + (noise(u * 0.3, v * 0.08, s) - 0.5) * 0.45
        c = base[None] * k[:, None]
        c = np.where((e < 0.9)[:, None], c * 0.35 + 0.68, c)
        c = np.where((np.abs(noise(u * 0.22 + 3, v * 0.10, s + 2) - 0.5) < 0.02)[:, None], c * 0.4 + 0.6, c)
        return np.clip(c, 0, 1.1), None

    return f


def shine(low, high, cz, r, cx=0.0):
    """Light spreading from a point on a wall."""
    lo, hi = rgb(low), rgb(high)

    def f(u, v, U, V, P, s):
        d = np.hypot(P[:, 0] - cx, P[:, 2] - cz) / r
        t = np.clip(1.15 - d * 1.1 + (noise(P[:, 0] * 0.3, P[:, 2] * 0.3, 5) - 0.5) * 0.2, 0, 1)[:, None]
        c = lo * (1 - t) + hi * t
        return np.zeros_like(c), c

    return f


def fading(low, high, z0, z1, own=0.0):
    """One colour turning into another with height, some of it its own light."""
    lo, hi = rgb(low), rgb(high)

    def f(u, v, U, V, P, s):
        t = np.clip((P[:, 2] - z0) / (z1 - z0) + (noise(P[:, 0] * 0.4, P[:, 2] * 0.3, 6) - 0.5) * 0.35, 0, 1)[:, None]
        c = (lo * (1 - t) + hi * t) * (0.88 + 0.24 * noise(u * 0.5, v * 0.2, s))[:, None]
        return (c, None) if not own else (c, c * (own + (1 - own) * t))

    return f
