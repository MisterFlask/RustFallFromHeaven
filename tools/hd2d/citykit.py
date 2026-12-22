"""A small renderer for city cards of the HD-2D map (docs/HD2D.md 5c): a settlement modelled from
flat polygons in code, textured stone by stone, lit from the upper left and drawn at five times the
card's size, then scaled down as the painted cards were. No image model. settlements.py builds with it.

World units are card pixels: x to the right, y away from the viewer, z up. The camera is parallel,
30 degrees above the ground, so a circle on the ground is an ellipse half as high as it is wide.

Everything is a convex polygon. Under a parallel camera a polygon's depth, place and texture
coordinates are linear in the picture's x and y, so the picture is one buffer of polygon numbers
and the rest is computed for all pixels at once. Needs numpy, scipy and Pillow.
"""
import math

import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage as ndi

SS = 5  # samples a card pixel, each way
SIN, COS = 0.5, math.sqrt(3) / 2  # the camera's elevation: the ground's and the walls' foreshortening
VIEW = np.array([0, -COS, SIN])  # towards the viewer
SUN = np.array([-0.60, -0.46, 0.655])
SUN = SUN / np.linalg.norm(SUN)


def rgb(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float) / 255


def hash2(a, b, s=0):
    """A number in 0..1 for each pair of whole numbers."""
    with np.errstate(over="ignore"):  # the products wrap, as a hash wants
        n = (np.asarray(a).astype(np.int64) * 374761393 + np.asarray(b).astype(np.int64) * 668265263 + np.asarray(s).astype(np.int64) * 974711) & 0xFFFFFFFF
        n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
        n = ((n ^ (n >> 16)) * 2246822519) & 0xFFFFFFFF
    return ((n ^ (n >> 13)) & 0xFFFFFF) / float(0x1000000)


def noise(x, y, s=0):
    xi, yi = np.floor(x), np.floor(y)
    fx, fy = x - xi, y - yi
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a = hash2(xi, yi, s) * (1 - fx) + hash2(xi + 1, yi, s) * fx
    b = hash2(xi, yi + 1, s) * (1 - fx) + hash2(xi + 1, yi + 1, s) * fx
    return a * (1 - fy) + b * fy


# ---- materials: (u, v, U, V, place, seed) -> colour, own light. u runs along a face and v up it,
# both from its lower left corner; U and V are the face's size.

def _courses(u, v, U, h, w, s, joint=0.75):
    row = np.floor(v / h)
    uu = u + (hash2(row, 7, s) * 0.5 + (row % 2) * 0.5) * w
    col = np.floor(uu / w)
    # some stones are cut in two, so the wall is not a net
    cut = hash2(col, row, s + 5) < 0.28
    fu, fv = (uu / w - col) * w, (v / h - row) * h
    half = w / 2
    col2 = np.where(cut, col * 2 + (fu > half), col * 2)
    fu = np.where(cut, fu % half, fu)
    width = np.where(cut, half, w)
    tone = hash2(col2, row, s + 1)
    gap = (fu < joint) | (fv < joint)
    lip = (fv > h - 1.0) & ~gap
    side = (fu > width - 0.8) & ~gap
    return tone, gap, lip, side


def stone(base, h=4.6, w=8.0, contrast=1.0, moss=0.0):
    base = rgb(base)

    def f(u, v, U, V, P, s):
        tone, gap, lip, side = _courses(u, v, U, h, w, s)
        k = 1 + contrast * ((tone - 0.5) * 0.36 + (noise(u * 0.9, v * 0.9, s) - 0.5) * 0.22)
        k = np.where(lip, k * 1.17, k)
        k = np.where(side, k * 0.86, k)
        k = np.where(gap, 0.66, k)
        c = base[None] * k[:, None]
        # stones lean warm or cool
        t = (hash2(np.floor(tone * 977), 3, s) - 0.5)[:, None]
        c = c * (1 + t * np.array([0.16, 0.02, -0.16]))
        if moss:
            m = (noise(u * 0.18 + s, v * 0.25, 9) + np.clip(1 - v / 9, 0, 1) * 0.5) > 1.25 - moss
            c = np.where((m & ~gap)[:, None], c * 0.45 + rgb("#6d8436") * 0.5 * k[:, None], c)
        return c, None

    return f


def rock(base, moss=0.0):
    base = rgb(base)

    def f(u, v, U, V, P, s):
        x, y, z = P.T
        q = x * 0.8 + y * 0.6
        strata = noise(q * 0.22, z * 0.16 + noise(q * 0.2, z * 0.2, 4) * 1.2, 11)
        grit = noise(q * 0.6, z * 0.6, 12)
        chip = hash2(np.floor(q / 2.6 + strata * 2), np.floor(z / 3.4 + grit), 14)
        k = 0.80 + (strata - 0.5) * 0.34 + (grit - 0.5) * 0.30 + (chip - 0.5) * 0.20 + 0.10
        crack = np.abs(noise(q * 0.16, z * 0.05, 13) - 0.5) < 0.018
        k = np.where(crack, k * 0.62, k)
        if moss:
            m = noise(x * 0.12, y * 0.12 + z * 0.1, 15) + (grit - 0.5) * 0.4 < moss
            return np.where(m[:, None], rgb("#75803a") * (k * (0.8 + 0.4 * chip))[:, None], base[None] * k[:, None]), None
        edge = np.minimum(np.minimum(u, U - u), V - v)
        k = np.where(edge < 0.9, k * 1.22, k)
        c = base[None] * k[:, None]
        c = c * (1 + (strata - 0.5)[:, None] * np.array([0.12, 0.02, -0.10]))
        return c, None

    return f


def turf(base="#7d8638", dark="#46521f", earth="#8a6b43", worn=0.50):
    """Trodden earth with grass growing over it in patches, thicker towards the rim."""
    a, b, e = rgb(base), rgb(dark), rgb(earth)

    def f(u, v, U, V, P, s):
        x, y, z = P.T
        n = noise(x * 0.8, y * 1.6 + z, 21) * 0.6 + noise(x * 0.16, y * 0.16, 22) * 0.4
        blade = hash2(np.floor(x / 0.8), np.floor((y * 0.5 + z) / 1.6), 23)
        t = np.clip(n * 1.5 - 0.35 + (blade - 0.5) * 0.5, 0, 1)[:, None]
        c = b * (1 - t) + a * t
        c = np.where((blade > 0.965)[:, None], a * 1.35, c)
        patch = noise(x * 0.075, y * 0.11, 24) * 0.65 + noise(x * 0.3, y * 0.45, 25) * 0.35 + (blade - 0.5) * 0.16
        soil = e * (0.74 + 0.5 * noise(x * 0.5, y * 0.8, 26))[:, None]
        soil = np.where((hash2(np.floor(x / 1.3), np.floor(y / 2), 27) > 0.95)[:, None], soil * 1.35, soil)
        return np.where((patch < worn)[:, None], soil, c), None

    return f


def paving(base="#a08f74", dirt="#866a45", r=5.2):
    """Flagstones set in earth: cells round scattered points."""
    a, d = rgb(base), rgb(dirt)

    def f(u, v, U, V, P, s):
        x, y = P[:, 0] / r, P[:, 1] / (r * 1.25)
        xi, yi = np.floor(x), np.floor(y)
        best = np.full(len(x), 9.0)
        second = np.full(len(x), 9.0)
        tone = np.zeros(len(x))
        for i in (-1, 0, 1):
            for j in (-1, 0, 1):
                cx, cy = xi + i, yi + j
                q = np.hypot(cx + 0.2 + 0.6 * hash2(cx, cy, 31) - x, cy + 0.2 + 0.6 * hash2(cx, cy, 32) - y)
                near = q < best
                second = np.where(near, best, np.minimum(second, q))
                tone = np.where(near, hash2(cx, cy, 33), tone)
                best = np.where(near, q, best)
        gap = second - best < 0.11
        earth = noise(P[:, 0] * 0.07, P[:, 1] * 0.07, 34) + tone * 0.35 > 0.72
        k = 0.82 + tone * 0.36 + (noise(P[:, 0], P[:, 1], 35) - 0.5) * 0.2
        c = np.where((earth | gap)[:, None], d[None] * (0.72 + 0.5 * noise(P[:, 0] * 0.5, P[:, 1] * 0.7, 36))[:, None], a[None] * k[:, None])
        c = np.where((gap & ~earth)[:, None], c * 0.72, c)
        return c, None

    return f


def slate(base, row=3.9, w=5.0):
    """A roof's overlapping stones: each row's lower edge casts a line on the row below."""
    base = rgb(base)

    def f(u, v, U, V, P, s):
        r = np.floor(v / row)
        uu = u + (r % 2) * w / 2 + hash2(r, 2, s) * 1.4
        c0 = np.floor(uu / w)
        t = hash2(c0, r, s)
        fv, fu = v - r * row, uu - c0 * w
        sag = (t - 0.5) * 0.9
        k = 0.74 + t * 0.44
        k = np.where(fv < 0.95 + sag * 0.5, 0.42, k)  # the shadow under the row above's edge
        k = np.where((fv > 0.95 + sag * 0.5) & (fv < 1.95), k * 1.30, k)
        k = np.where(fu < 0.7, k * 0.66, k)
        c = base[None] * k[:, None] * (1 + (hash2(c0, r, s + 9) - 0.5)[:, None] * np.array([0.22, 0.04, -0.12]))
        return c, None

    return f


def wood(base="#7a4f2c", w=3.4, across=False):
    base = rgb(base)

    def f(u, v, U, V, P, s):
        a, b = (v, u) if across else (u, v)
        n = np.floor(a / w)
        k = 0.8 + hash2(n, 1, s) * 0.4 + (noise(a * 1.6, b * 0.22, s) - 0.5) * 0.4
        k = np.where(a - n * w < 0.75, 0.48, k)
        return base[None] * k[:, None], None

    return f


def gold(base="#e2a02c", ribs=0.0, rivets=0.0):
    base = rgb(base)

    def f(u, v, U, V, P, s):
        k = 0.92 + (noise(u * 0.7, v * 0.7, s) - 0.5) * 0.22
        e = np.minimum(np.minimum(u, U - u), np.minimum(v, V - v))
        k = np.where(e < 0.7, k * 0.72, k)
        k = np.where(V - v < 1.0, k * 1.35, k)
        if ribs:
            k = np.where((u % ribs) < 0.9, k * 0.6, k)
        if rivets:
            d = np.hypot(u % rivets - rivets / 2, v - V / 2)
            k = np.where(d < 1.0, 1.55, k)
        return base[None] * k[:, None], None

    return f


def plain(base, light=0.0):
    base = rgb(base)

    def f(u, v, U, V, P, s):
        k = 0.95 + (noise(u * 0.8, v * 0.8, s) - 0.5) * 0.2
        c = base[None] * k[:, None]
        return c, (c * light if light else None)

    return f


def fire(low="#f07a18", high="#ffe58a", bars=0, power=1.0, mid=0.36):
    """A lit opening: brightest a third of the way up, with the bars of its window dark over it."""
    lo, hi = rgb(low), rgb(high)

    def f(u, v, U, V, P, s):
        d = np.hypot((u - U / 2) / np.maximum(U, 1e-3), (v - V * mid) / np.maximum(V, 1e-3) * 0.8)
        t = np.clip(1.12 - d * 1.9 + (noise(u, v, s) - 0.5) * 0.12, 0, 1)[:, None]
        c = lo * (1 - t) + hi * t
        if bars:
            b = (np.abs(u - U / 2) < 0.34) | (np.abs(v - V * 0.55) < 0.34)
            c = np.where(b[:, None], c * 0.45, c * 1.12)
        return np.zeros_like(c), c * power

    return f


def leaves(base="#3f6a2c"):
    base = rgb(base)

    def f(u, v, U, V, P, s):
        x, y, z = P.T
        h = hash2(np.floor((x + z * 0.35) / 1.5), np.floor((z - x * 0.2) / 1.25), 41)
        k = 0.58 + h * 0.85
        return base[None] * k[:, None] * (1 + (h - 0.5)[:, None] * np.array([0.5, 0.15, -0.3])), None

    return f


# ---- the scene

class Scene:
    def __init__(self):
        self.pts, self.nrm, self.mat, self.seed, self.obj, self.line, self.flag = [], [], [], [], [], [], []
        self.lamps = []
        self.n_obj = 0
        self.stack = [(np.eye(2), np.zeros(3), 1.0)]

    # where things go: at(x, y, z, turn, scale) nests
    def at(self, x=0, y=0, z=0, turn=0, scale=1.0):
        return _At(self, x, y, z, turn, scale)

    def place(self, p):
        m, t, k = self.stack[-1]
        p = np.atleast_2d(np.asarray(p, float)) * k
        return np.column_stack([p[:, :2] @ m.T, p[:, 2]]) + t

    def new(self):
        self.n_obj += 1
        return self.n_obj

    def poly(self, pts, mat, inside=None, seed=None, line=1.0, cast=True, obj=None, local=True):
        """One flat convex polygon. `inside` is a point behind it (its normal turns away from there)."""
        p = self.place(pts) if local else np.asarray(pts, float)
        n = np.zeros(3)
        for i in range(len(p)):  # Newell's normal stands collinear corners
            a, b = p[i], p[(i + 1) % len(p)]
            n += np.cross(a, b)
        ln = np.linalg.norm(n)
        if ln < 1e-6:
            return
        n /= ln
        ref = VIEW if inside is None else p.mean(0) - (self.place(inside)[0] if local else np.asarray(inside))
        if n @ ref < 0:
            n = -n
        self.pts.append(p)
        self.nrm.append(n)
        self.mat.append(mat)
        self.obj.append(self.n_obj if obj is None else obj)
        self.seed.append(int(hash2(int(p[0, 0] * 7) , int(p[:, 2].mean() * 5) + len(self.pts), 77) * 9999) if seed is None else seed)
        self.line.append(line)
        self.flag.append(cast)

    def lamp(self, p, power=1.0, reach=16, colour="#ffab45"):
        self.lamps.append((self.place(p)[0], power, reach * self.stack[-1][2], rgb(colour)))

    # ---- solids

    def prism(self, base, h, mat, top=None, taper=1.0, z=0.0, shift=(0, 0), bottom=False):
        """Straight or tapering walls over a flat outline [(x, y), ...]."""
        self.new()
        b = np.asarray(base, float)
        c = b.mean(0)
        t = (b - c) * taper + c + np.asarray(shift)
        inn = (*c, z + h / 2)
        for i in range(len(b)):
            j = (i + 1) % len(b)
            self.poly([(*b[i], z), (*b[j], z), (*t[j], z + h), (*t[i], z + h)], mat, inn)
        if top is not False and taper > 0.02:
            self.poly([(*q, z + h) for q in t], top or mat, inn)

    def box(self, x, y, w, d, h, mat, z=0.0, top=None, taper=1.0):
        self.prism([(x - w / 2, y - d / 2), (x + w / 2, y - d / 2), (x + w / 2, y + d / 2), (x - w / 2, y + d / 2)], h, mat, top, taper, z)

    def ngon(self, x, y, r, n=12, turn=0.0, squash=1.0):
        return [(x + r * math.cos(turn + 2 * math.pi * i / n), y + r * squash * math.sin(turn + 2 * math.pi * i / n)) for i in range(n)]

    def drum(self, x, y, r, h, mat, z=0.0, n=16, top=None, taper=1.0):
        self.prism(self.ngon(x, y, r, n, math.pi / n), h, mat, top, taper, z)

    def lathe(self, x, y, z, profile, mat, n=20):
        """A turned shape: profile is [(radius, height), ...] from the bottom."""
        self.new()
        for (r0, z0), (r1, z1) in zip(profile, profile[1:]):
            for i in range(n):
                a, b = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
                q = [(x + r0 * math.cos(a), y + r0 * math.sin(a), z + z0), (x + r0 * math.cos(b), y + r0 * math.sin(b), z + z0),
                     (x + r1 * math.cos(b), y + r1 * math.sin(b), z + z1), (x + r1 * math.cos(a), y + r1 * math.sin(a), z + z1)]
                m = (a + b) / 2
                back = 1.0 if z1 >= z0 else -1.0
                self.poly(q, mat(i) if getattr(mat, "ringed", False) else mat, (x - math.cos(m) * 0.01, y - math.sin(m) * 0.01, z + (z0 + z1) / 2 - 0.4 * back * abs(r0 - r1)))

    def gable(self, w, d, h, rise, wall, roof, z=0.0, over=1.8, ridge=None, trim=None):
        """A house body whose gable faces the viewer (-y): width w, depth d, walls h, roof rise."""
        x, y = w / 2, d / 2
        self.new()
        inn = (0, 0, z + h * 0.6)
        self.poly([(-x, -y, z), (x, -y, z), (x, -y, z + h), (0, -y, z + h + rise), (-x, -y, z + h)], wall, inn)
        self.poly([(-x, y, z), (x, y, z), (x, y, z + h), (0, y, z + h + rise), (-x, y, z + h)], wall, inn)
        for s in (-1, 1):
            self.poly([(s * x, -y, z), (s * x, y, z), (s * x, y, z + h), (s * x, -y, z + h)], wall, inn)
        self.new()
        k = rise / x
        ex, ey, t = x + over, y + over, 1.7
        for s in (-1, 1):
            lo, hi = z + h - over * k + 0.6, z + h + rise + 0.6
            self.poly([(s * ex, -ey, lo + t), (s * ex, ey, lo + t), (0, ey, hi + t), (0, -ey, hi + t)], roof, (0, 0, z))
            for yy in (-ey, ey):  # the bargeboard
                self.poly([(s * ex, yy, lo - 0.6), (s * ex, yy, lo + t), (0, yy, hi + t), (0, yy, hi - 1.2)], trim or wall, (0, 0, z + h))
            self.poly([(s * ex, -ey, lo - 0.6), (s * ex, ey, lo - 0.6), (s * ex, ey, lo + t), (s * ex, -ey, lo + t)], trim or wall, inn)
        if ridge:
            self.box(0, 0, 2.6, 2 * ey + 0.8, 1.8, ridge, z=z + h + rise + t - 0.2)

    def hip(self, w, d, rise, roof, z=0.0, over=1.5, flat=0.0):
        """A pyramid or hipped roof over a w by d plan."""
        self.new()
        x, y = w / 2 + over, d / 2 + over
        fx, fy = x * flat, y * flat
        inn = (0, 0, z)
        lo = [(-x, -y), (x, -y), (x, y), (-x, y)]
        hi = [(-fx, -fy), (fx, -fy), (fx, fy), (-fx, fy)]
        for i in range(4):
            j = (i + 1) % 4
            q = [(*lo[i], z), (*lo[j], z), (*hi[j], z + rise)]
            if flat:
                q.append((*hi[i], z + rise))
            self.poly(q, roof, inn)
            self.poly([(*lo[i], z - 1.4), (*lo[j], z - 1.4), (*lo[j], z), (*lo[i], z)], plain("#2c2a30"), inn)
        if flat:
            self.poly([(*q, z + rise) for q in hi], roof, inn)

    def merlons(self, outline, z, mat, size=3.4, h=3.6, gap=3.0, thick=2.2, closed=True, ends=True):
        """Battlements along an outline."""
        p = [np.asarray(q, float) for q in outline]
        for i in range(len(p) if closed else len(p) - 1):
            a, b = p[i], p[(i + 1) % len(p)]
            ln = np.linalg.norm(b - a)
            n = max(1, int(round((ln + gap) / (size + gap))))
            turn = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))
            for k in range(n):
                q = a + (b - a) * ((k + 0.5) / n)
                with self.at(q[0], q[1], z, turn):
                    self.box(0, 0, min(size, ln / n * 0.6), thick, h, mat)

    def boulder(self, x, y, r, h, mat, top=None, seed=0, z=-1.0, n=7, lean=(0, 0)):
        """A faceted stone: three uneven rings and a slanted top."""
        self.new()
        rng = np.random.default_rng(seed)
        rings = []
        a0 = rng.uniform(0, 6)
        jit = rng.uniform(0.82, 1.14, n)
        for k, (hh, rr) in enumerate(((0, 1.0), (0.45, 0.93), (0.86, 0.72), (1.0, 0.46))):
            ring = []
            for i in range(n):
                a = a0 + 2 * math.pi * (i + rng.uniform(-0.16, 0.16)) / n
                rad = r * rr * jit[i] * rng.uniform(0.93, 1.07)
                zz = hh * h * (rng.uniform(0.9, 1.08) if k else 1)
                ring.append((x + rad * math.cos(a) + lean[0] * hh, y + rad * math.sin(a) + lean[1] * hh, z + zz))
            rings.append(ring)
        for k in range(3):
            c = (x + lean[0] * 0.5, y + lean[1] * 0.5, z + h * (0.12 + 0.3 * k))
            for i in range(n):
                j = (i + 1) % n
                a, b, c1, d1 = rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]
                m = top if (k == 2 and top) else mat
                self.poly([a, b, c1], m, c, line=0.4)
                self.poly([a, c1, d1], m, c, line=0.4)
        cap = np.mean(rings[3], 0)
        for i in range(n):
            self.poly([rings[3][i], rings[3][(i + 1) % n], tuple(cap + [0, 0, h * 0.03])], top or mat, (x, y, z), line=0.4)

    def bush(self, x, y, r, z=0.0, mat=None, h=None):
        self.new()
        mat = mat or leaves()
        h = h or r
        for zz0, zz1 in ((-0.3, 0.25), (0.25, 0.65), (0.65, 0.92), (0.92, 1.0)):
            r0, r1 = r * math.sqrt(1 - zz0 * zz0), r * math.sqrt(max(0, 1 - zz1 * zz1))
            for i in range(9):
                a, b = 2 * math.pi * i / 9, 2 * math.pi * (i + 1) / 9
                self.poly([(x + r0 * math.cos(a), y + r0 * math.sin(a), z + (zz0 + .3) * h), (x + r0 * math.cos(b), y + r0 * math.sin(b), z + (zz0 + .3) * h),
                           (x + r1 * math.cos(b), y + r1 * math.sin(b), z + (zz1 + .3) * h), (x + r1 * math.cos(a), y + r1 * math.sin(a), z + (zz1 + .3) * h)], mat, (x, y, z), line=0.3)

    def pine(self, x, y, h, r, z=0.0, colour="#2f5a35"):
        self.drum(x, y, 1.0, h * 0.2, wood("#5a3a22"), z=z, n=6)
        m = leaves(colour)
        for k in range(4):
            q = 1 - k * 0.22
            self.new()
            z0, z1 = z + h * (0.12 + 0.2 * k), z + h * (0.46 + 0.18 * k)
            for i in range(9):
                a, b = 2 * math.pi * i / 9 + k, 2 * math.pi * (i + 1) / 9 + k
                self.poly([(x + r * q * math.cos(a), y + r * q * math.sin(a), z0 - (i % 2) * h * 0.03), (x + r * q * math.cos(b), y + r * q * math.sin(b), z0 - ((i + 1) % 2) * h * 0.03), (x, y, z1)], m, (x, y, z0), line=0.35)

    def tube(self, pts, rad, mat, n=7, line=0.7):
        """A round limb through points in space, a radius at each (0 ends it in a point)."""
        self.new()
        p = np.asarray(pts, float)
        m = len(p)
        rings, u = [], None
        for i in range(m):
            t = p[min(i + 1, m - 1)] - p[max(i - 1, 0)]
            t = t / np.linalg.norm(t)
            if u is None:
                u = np.cross(t, [0, 1, 0]) if abs(t[1]) < 0.9 else np.cross(t, [1, 0, 0])
            u = u - t * (u @ t)
            u /= np.linalg.norm(u)
            v = np.cross(t, u)
            rings.append([p[i] + max(rad[i], 0.05) * (math.cos(a) * u + math.sin(a) * v) for a in 2 * math.pi * np.arange(n) / n])
        for i in range(m - 1):
            c = (p[i] + p[i + 1]) / 2
            for j in range(n):
                k = (j + 1) % n
                self.poly([rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]], mat, c, line=line)
        self.poly(rings[0], mat, p[1], line=line)
        self.poly(rings[-1], mat, p[-2], line=line)

    def horn(self, pts, r, mat, n=6, k=6, power=0.8):
        """A limb curving smoothly through the points and tapering to nothing."""
        p = np.asarray(pts, float)
        q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
        c = []
        for i in range(1, len(q) - 2):
            a, b, d, e = q[i - 1:i + 3]
            c += [0.5 * (2 * b + (d - a) * t + (2 * a - 5 * b + 4 * d - e) * t * t + (3 * b - a - 3 * d + e) * t ** 3) for t in np.arange(k) / k]
        c.append(p[-1])
        self.tube(c, r * (1 - np.linspace(0, 1, len(c))) ** power, mat, n)

    # ---- things on a wall: drawn on the plane y = 0 of the present frame, facing -y

    def plate(self, outline, mat, y=0.0, line=1.0, depth=0.0, side=None):
        """A flat shape [(x, z), ...] on the wall, standing out by `depth`."""
        self.new()
        self.poly([(px, y - depth, pz) for px, pz in outline], mat, (np.mean([q[0] for q in outline]), y + 9, np.mean([q[1] for q in outline])), line=line)
        if depth:
            c = np.mean(np.asarray(outline, float), 0)
            for i in range(len(outline)):
                a, b = outline[i], outline[(i + 1) % len(outline)]
                self.poly([(a[0], y - depth, a[1]), (b[0], y - depth, b[1]), (b[0], y, b[1]), (a[0], y, a[1])], side or mat, (c[0], y - depth / 2, c[1]))

    @staticmethod
    def arch(x, z, w, h, shoulder=0.34, steps=0):
        """A dwarven opening: straight jambs, cut shoulders, a flat head. With steps, a round head."""
        a = w / 2
        if steps:
            r = h - a
            return [(x - a, z), (x + a, z)] + [(x + a * math.cos(t), z + r + a * math.sin(t)) for t in np.linspace(0, math.pi, steps)]
        c = w * shoulder
        return [(x - a, z), (x + a, z), (x + a, z + h - c), (x + a - c, z + h), (x - a + c, z + h), (x - a, z + h - c)]

    def window(self, x, z, w, h, frame, y=0.0, glow=0.55, bars=3.2):
        self.plate(self.arch(x, z - 0.9, w + 2.2, h + 2.0, 0.3), frame, y, depth=0.8)
        self.plate(self.arch(x, z, w, h, 0.3), fire(bars=bars), y, depth=0.95, line=0.5)
        if glow:
            self.lamp((x, y - 3, z + h * 0.4), glow, 9)

    def flame(self, x, y, z, s=1.0, lamp=1.3):
        """Three nested tongues facing the viewer."""
        self.new()
        def shape(k, lift):
            out = [(-0.62, 0.1), (-0.95, 0.9), (-0.52, 1.7), (-0.6, 2.5), (-0.1, 2.05), (0.18, 3.3), (0.52, 2.0), (0.95, 1.35), (0.8, 0.5), (0.45, 0.0)]
            return [(px * k * 2.6, (pz * k + lift) * 2.6) for px, pz in out]
        for i, (k, lift, col) in enumerate(((1.0, 0.0, "#e4541a"), (0.7, 0.12, "#ff9a22"), (0.4, 0.2, "#fff0a0"))):
            o = shape(k * s, lift * s)
            c = (0.0, o[0][1] + 2.0 * s)
            for a, b in zip(o, o[1:] + o[:1]):  # a fan: the tongues are not convex
                q = [(x + px, y - 0.8 - i * 0.5, z + pz / COS) for px, pz in (c, a, b)]
                self.poly(q, _glow(col), None, line=0.0 if i else 0.6, cast=False)
        if lamp:
            self.lamp((x, y - 2, z + 4 * s), lamp, 24 * s)


def _glow(col):
    c = rgb(col)

    def f(u, v, U, V, P, s):
        e = np.repeat(c[None], len(u), 0)
        return np.zeros_like(e), e

    return f


class _At:
    def __init__(self, s, x, y, z, turn, scale):
        self.s, self.a = s, (x, y, z, turn, scale)

    def __enter__(self):
        x, y, z, turn, k = self.a
        m, t, k0 = self.s.stack[-1]
        c, sn = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        self.s.stack.append((m @ np.array([[c, -sn], [sn, c]]), self.s.place((x, y, z))[0], k0 * k))
        return self.s

    def __exit__(self, *a):
        self.s.stack.pop()


# ---- drawing

def _raster(polys, w, h, keep):
    """Polygon numbers and depths. polys: [(n, 3)] of picture x, picture y, nearness."""
    ids = np.full((h, w), -1, np.int32)
    near = np.full((h, w), -1e9, np.float32)
    planes = np.zeros((len(polys), 3))
    for k, p in enumerate(polys):
        if not keep[k]:
            continue
        x0, x1 = max(0, int(math.floor(p[:, 0].min()))), min(w, int(math.ceil(p[:, 0].max())) + 1)
        y0, y1 = max(0, int(math.floor(p[:, 1].min()))), min(h, int(math.ceil(p[:, 1].max())) + 1)
        if x0 >= x1 or y0 >= y1:
            continue
        area = 0.5 * np.sum(p[:, 0] * np.roll(p[:, 1], -1) - np.roll(p[:, 0], -1) * p[:, 1])
        if abs(area) < 0.05:
            continue
        q = p if area > 0 else p[::-1]
        A = np.column_stack([q[:, 0], q[:, 1], np.ones(len(q))])
        co = np.linalg.lstsq(A, q[:, 2], rcond=None)[0]
        planes[k] = co
        gx = np.arange(x0, x1) + 0.5
        gy = (np.arange(y0, y1) + 0.5)[:, None]
        m = np.ones((y1 - y0, x1 - x0), bool)
        for i in range(len(q)):
            a, b = q[i], q[(i + 1) % len(q)]
            m &= (b[0] - a[0]) * (gy - a[1]) - (b[1] - a[1]) * (gx - a[0]) >= -1e-6
        z = co[0] * gx + co[1] * gy + co[2]
        sub = near[y0:y1, x0:x1]
        m &= z > sub
        sub[m] = z[m] if z.shape == sub.shape else np.broadcast_to(z, sub.shape)[m]
        ids[y0:y1, x0:x1][m] = k
    return ids, near


def render(sc, width=248, height=252, pad=3, ink="#17131c", amb=1.0, bloom=0.0):
    """The scene as a card: cut to its drawn part and at most width by height. `amb` scales the sky's
    light, `bloom` spreads the lit openings' own light over what stands round them."""
    P = np.concatenate(sc.pts)
    sx, sy = P[:, 0], -(P[:, 2] * COS + P[:, 1] * SIN)
    fit = min((width - 1.6) / (sx.max() - sx.min()), (height - 1.6) / (sy.max() - sy.min()))
    k = SS * fit
    ox, oy = sx.min() - pad, sy.min() - pad
    W, H = int((sx.max() - ox + pad) * k), int((sy.max() - oy + pad) * k)
    N = np.array(sc.nrm)
    flat = [np.column_stack([(p[:, 0] - ox) * k, (-(p[:, 2] * COS + p[:, 1] * SIN) - oy) * k, (p @ VIEW)]) for p in sc.pts]
    ids, near = _raster(flat, W, H, N @ VIEW > 1e-4)

    # what each drawn sample is: its place, its face's coordinates
    ys, xs = np.nonzero(ids >= 0)
    pid = ids[ys, xs]
    X = (xs + 0.5) / k + ox
    Yp = -((ys + 0.5) / k + oy)  # = z cos + y sin
    d = near[ys, xs]  # = -y cos + z sin
    place = np.column_stack([X, Yp * SIN - d * COS, Yp * COS + d * SIN])

    # the sun's own picture, for the cast shadows
    r = np.cross([0, 0, 1.0], SUN)
    r /= np.linalg.norm(r)
    up = np.cross(SUN, r)
    sk = 3.0
    a, b = P @ r, P @ up
    sw, sh = int((a.max() - a.min()) * sk) + 8, int((b.max() - b.min()) * sk) + 8
    sun = [np.column_stack([(p @ r - a.min()) * sk + 4, (p @ up - b.min()) * sk + 4, p @ SUN]) for p in sc.pts]
    _, depth = _raster(sun, sw, sh, np.array(sc.flag))
    n = N[pid]
    q = place + n * 0.7
    lit = np.zeros(len(pid))
    for jx, jy in ((-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)):
        u = np.clip(((q @ r - a.min()) * sk + 4 + jx).astype(int), 0, sw - 1)
        v = np.clip(((q @ up - b.min()) * sk + 4 + jy).astype(int), 0, sh - 1)
        lit += (depth[v, u] < q @ SUN + 0.6) * 0.25

    # corners and crowded places get less of the sky
    fill = np.where(ids >= 0, near, np.nan)
    base = np.where(ids >= 0, near, np.nanmin(fill))
    ao = np.zeros_like(base)
    for rad, kk, cap in ((3, 0.5, 5.0), (9, 0.5, 14.0)):
        s = rad * k
        blur = ndi.uniform_filter(base, int(s) * 2 + 1, mode="nearest")
        ao += kk * np.clip((blur - base) / cap, 0, 1)
    occ = 1 - 0.75 * ao[ys, xs]

    col, own = np.zeros((len(pid), 3)), np.zeros((len(pid), 3))
    order = np.argsort(pid, kind="stable")
    cuts = np.flatnonzero(np.diff(pid[order])) + 1
    for g in np.split(order, cuts):
        i = pid[g[0]]
        nn, p = N[i], sc.pts[i]
        if abs(nn[2]) > 0.97:
            eu, ev = np.array([1.0, 0, 0]), np.array([0, 1.0, 0])
        else:
            eu = np.cross([0, 0, 1.0], nn)
            eu /= np.linalg.norm(eu)
            ev = np.cross(nn, eu)
        pu, pv = p @ eu, p @ ev
        c, e = sc.mat[i](place[g] @ eu - pu.min(), place[g] @ ev - pv.min(), pu.max() - pu.min(), pv.max() - pv.min(), place[g], sc.seed[i])
        col[g] = c
        if e is not None:
            own[g] = e

    ndl = np.clip(n @ SUN, 0, 1)
    sky = 0.5 + 0.5 * n[:, 2]
    shade = np.array([0.62, 0.575, 0.66]) * 0.60
    warm = np.array([1.17, 1.02, 0.78]) * 1.10
    light = amb * (shade * (0.55 + 0.75 * sky)[:, None]) * occ[:, None] + warm * (ndl * lit)[:, None] * (0.6 + 0.4 * occ[:, None])
    # light thrown back up from the lit ground
    light += np.array([0.10, 0.08, 0.05]) * (np.clip(-n[:, 1], 0, 1) * np.clip(1 - place[:, 2] / 40, 0, 1))[:, None]
    for lp, power, reach, lc in sc.lamps:
        v = lp - place
        dd = np.sqrt((v * v).sum(1)) + 1e-3
        m = dd < reach * 1.6
        if not m.any():
            continue
        fall = np.clip(1 - dd[m] / (reach * 1.6), 0, 1) ** 2
        face = 0.35 + 0.65 * np.clip((v[m] / dd[m][:, None] * n[m]).sum(1), 0, 1)
        light[m] += lc * (power * 1.5 * fall * face)[:, None]
    out = col * light
    out = np.where(own.any(1)[:, None], own, out)

    pic = np.zeros((H, W, 3))
    pic[ys, xs] = out
    alpha = np.zeros((H, W))
    alpha[ys, xs] = 1
    lights = np.zeros((H, W, 3))
    lights[ys, xs] = own

    # ink where one thing stands before another, and round the whole
    obj = np.where(ids >= 0, np.array(sc.obj)[ids], -1)
    wgt = np.where(ids >= 0, np.array(sc.line)[ids], 0)
    dark = np.zeros((H, W))
    t = max(1, int(round(0.55 * SS)))
    for dy, dx in ((0, t), (0, -t), (t, 0), (-t, 0)):
        o2, n2 = np.roll(obj, (dy, dx), (0, 1)), np.roll(base, (dy, dx), (0, 1))
        w2 = np.roll(wgt, (dy, dx), (0, 1))
        step = n2 - base
        dark = np.maximum(dark, (o2 != obj) * (o2 >= 0) * np.clip((step - 0.5) / 3.5, 0, 1) * w2 * 0.66)
    pic = pic * (1 - dark[..., None]) + rgb(ink) * 0.55 * dark[..., None]
    solid = alpha > 0
    soft = np.where(ids >= 0, np.array(sc.line)[ids] == 0, False)  # the ground: no ink where it ends
    rim = ndi.binary_dilation(solid & ~soft, iterations=int(SS * 0.9)) & ~solid
    pic[rim] = rgb(ink) * 1.3
    inner = solid & ~ndi.binary_erosion(solid, iterations=max(1, int(SS * 0.3)))
    pic[inner & ~soft] *= 0.6
    alpha[rim] = 1

    if bloom:
        for sg, kk in ((1.6, 0.55), (5.5, 0.75)):
            pic += bloom * kk * np.dstack([ndi.gaussian_filter(lights[..., q], sg * k) for q in range(3)]) * (alpha > 0)[..., None]
    # the picture's tones: a soft shoulder, richer colour
    pic = np.clip(pic, 0, None)
    pic = pic / (1 + 0.18 * pic) * 1.12
    grey = (pic @ [0.3, 0.59, 0.11])[..., None]
    pic = np.clip(grey + (pic - grey) * 1.16, 0, 1)

    yy, xx = np.nonzero(alpha)
    x0, x1, y0, y1 = xx.min(), xx.max() + 1, yy.min(), yy.max() + 1
    pic, alpha = pic[y0:y1, x0:x1], alpha[y0:y1, x0:x1]
    size = (min(width, round((x1 - x0) / SS)), min(height, round((y1 - y0) / SS)))
    pre = Image.fromarray((np.clip(pic, 0, 1) * 255).astype(np.uint8)).resize(size, Image.BOX)
    al = Image.fromarray((alpha * 255).astype(np.uint8)).resize(size, Image.BOX)
    aa = np.asarray(al, float)[..., None] / 255
    c = np.where(aa > 0, np.asarray(pre, float) / np.maximum(aa, 0.05), 0).clip(0, 255).astype(np.uint8)
    im = Image.fromarray(c).filter(ImageFilter.UnsharpMask(0.8, 45, 0))
    im.putalpha(al.point(lambda v: 0 if v < 40 else (255 if v > 215 else v)))
    return im
