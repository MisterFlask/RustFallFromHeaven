"""The corrupted land's crystals and hell's lava rocks, modelled and drawn in code (docs/HD2D.md 5b;
citykit.py draws). No longer placed on the map; kept with the other retired props.

  python tools/hd2d/crystals.py [--out DIR]     then: python tools/hd2d/art.py index
"""
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import citykit as K  # noqa: E402
from citykit import Scene, hash2, noise, rgb, rock  # noqa: E402

BED = rock("#3a3342")


def glass(base, deep, glow=0.12):
    """Violet crystal: dark at the root, lit through towards the tip, one bright edge a facet."""
    a, b = rgb(base), rgb(deep)

    def f(u, v, U, V, P, s):
        t = np.clip(v / max(V, 1e-3) * 0.9 + (noise(u * 0.4, v * 0.12, s) - 0.5) * 0.5 + (s % 5) * 0.05, 0, 1)[:, None]
        c = b * (1 - t) + a * t
        c = np.where((np.minimum(u, U - u) < 0.55)[:, None], c * 1.25 + 0.22, c)
        c = np.where((np.abs(noise(u * 0.5, v * 0.16, s + 3) - 0.5) < 0.035)[:, None], c * 1.3 + 0.12, c)
        return c * (1 + glow), None

    return f


def ember(base="#453d42"):
    """Black rock split by glowing cracks."""
    stone = rock(base)

    def f(u, v, U, V, P, s):
        c, _ = stone(u, v, U, V, P, s)
        x, y, z = P.T
        # fissures fan out from the top: lines of equal angle about it, made ragged
        a = np.arctan2(x, np.maximum(56 - z, 4)) * 2.3 + (noise(x * 0.20, z * 0.20, 63) - 0.5) * 0.95 + 0.30
        w = np.abs(a - np.round(a)) * 0.62 * np.clip((60 - z) / 40, 0.4, 1.2)
        side = np.abs(noise(x * 0.12, z * 0.17, 64) - 0.5) + 0.02  # and break sideways
        w = np.minimum(w, np.where(noise(x * 0.08, z * 0.08, 65) > 0.70, side, 1))
        hot = np.clip(1 - w / 0.05, 0, 1) * np.clip(1.35 - z / 60, 0.35, 1)
        lit = np.where((hot > 0.55)[:, None], rgb("#ffc04a"), rgb("#f0601a"))
        return c, np.where((hot > 0.12)[:, None], lit, 0)

    return f


def spire(s, x, y, r, h, lean, mat, seed, n=6):
    """One crystal: a six-sided column leaning out, cut to an off-centre point."""
    s.new()
    rng = np.random.default_rng(seed)
    a0 = rng.uniform(0, 1)
    top = np.array([x + lean[0] * h, y + lean[1] * h, h])
    neck = 0.72
    lo = [(x + r * 0.86 * math.cos(a0 + 2 * math.pi * i / n), y + r * 0.86 * math.sin(a0 + 2 * math.pi * i / n), -2) for i in range(n)]
    hi = [(x + lean[0] * h * neck + r * math.cos(a0 + 2 * math.pi * i / n), y + lean[1] * h * neck + r * math.sin(a0 + 2 * math.pi * i / n), h * neck * rng.uniform(0.92, 1.06)) for i in range(n)]
    mid = (x + lean[0] * h * 0.4, y + lean[1] * h * 0.4, h * 0.4)
    for i in range(n):
        j = (i + 1) % n
        s.poly([lo[i], lo[j], hi[j]], mat, mid, seed=i, line=0.25)
        s.poly([lo[i], hi[j], hi[i]], mat, mid, seed=i, line=0.25)
        s.poly([hi[i], hi[j], tuple(top)], mat, mid, seed=i + 1, line=0.25)


def crystal(seed, spires, wide):
    s = Scene()
    rng = np.random.default_rng(seed)
    violet, rose = glass("#bd84ff", "#3f1696"), glass("#ff7fe6", "#7d1580")
    for i in range(11):
        t = 2 * math.pi * i / 11 + rng.uniform(-0.2, 0.2)
        r = rng.uniform(6, 9.5)
        s.boulder(wide * 0.78 * math.cos(t), 11 * math.sin(t), r, r * rng.uniform(0.8, 1.2), BED, seed=seed * 50 + i, n=6)
    for i, (x, y, r, h, lx, ly) in enumerate(spires):
        spire(s, x, y, r, h, (lx, ly), rose if i % 3 == 2 else violet, seed * 9 + i)
    s.lamp((0, -8, 10), 0.9, 26, "#c070ff")
    return s


def lava(seed, wide, h):
    s = Scene()
    rng = np.random.default_rng(seed)
    m = ember()
    s.new()
    # slabs leaning together to a broken point
    s.boulder(0, 3, wide * 0.36, h, m, seed=seed, n=7)
    for i in range(9):
        t = 2 * math.pi * i / 9 + 0.2
        c, d = math.cos(t), math.sin(t)
        s.boulder(wide * 0.27 * c, wide * 0.17 * d, wide * rng.uniform(0.17, 0.22), h * rng.uniform(0.55, 0.80), m, seed=seed * 20 + i, n=6, lean=(-c * wide * 0.10, -d * wide * 0.06))
    for i in range(10):
        t = 2 * math.pi * i / 10
        s.boulder(wide * 0.45 * math.cos(t), wide * 0.27 * math.sin(t), wide * rng.uniform(0.09, 0.13), h * rng.uniform(0.18, 0.34), m, seed=seed * 40 + i, n=6)
    s.lamp((0, -wide * 0.7, 3), 0.7, wide * 0.6, "#ff7a2a")
    return s


CARDS = {
    "crystal_1": (62, 66, lambda: crystal(1, [(0, 2, 7, 54, 0.02, 0), (-15, -1, 5.5, 34, -0.28, 0), (15, -2, 5.5, 38, 0.26, 0), (-7, -7, 4.6, 27, -0.14, -0.1), (8, -8, 4.2, 23, 0.16, -0.1), (-11, 5, 4.6, 44, -0.12, 0), (11, 6, 4.6, 46, 0.12, 0), (1, -10, 3.4, 15, 0.02, -0.1)], 30)),
    "crystal_2": (76, 66, lambda: crystal(2, [(2, 4, 7, 56, -0.02, 0), (-14, 2, 5.6, 44, -0.2, 0), (17, 2, 5.4, 42, 0.2, 0), (-26, -2, 4.6, 28, -0.36, 0), (28, -2, 4.4, 26, 0.38, 0), (-6, -7, 4.8, 30, -0.08, -0.1), (10, -8, 4.6, 27, 0.14, -0.1), (-8, 7, 4.8, 50, -0.10, 0), (11, 7, 4.8, 50, 0.10, 0), (-17, -7, 3.8, 20, -0.26, -0.1), (20, -8, 3.6, 18, 0.28, -0.1)], 38)),
    "crystal_3": (74, 66, lambda: crystal(3, [(-2, 3, 8.4, 58, 0.03, 0), (-19, -1, 6, 38, -0.2, 0), (17, 0, 6.4, 44, 0.16, 0), (27, -4, 4.2, 24, 0.36, 0), (7, -8, 5, 28, 0.08, -0.1), (-9, -7, 4.8, 28, -0.12, -0.1), (-12, 6, 4.8, 46, -0.12, 0), (9, 7, 4.8, 48, 0.08, 0), (-28, -4, 4, 22, -0.36, 0)], 37)),
    "lava_rock_1": (51, 48, lambda: lava(4, 50, 40)),
    "lava_rock_2": (59, 48, lambda: lava(7, 60, 38)),
}

if __name__ == "__main__":
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else Path(__file__).resolve().parents[2] / "crates/ffh-play/assets/app/r3d/hd2d/art"
    for name, (w, h, make) in CARDS.items():
        im = K.render(make(), w, h)
        im.save(out / f"{name}.png", optimize=True)
        print(name, im.size)
