"""Three battle poses made in code from the units' own frames, with no image model (ANIMATING_UNITS.md, "Impact cards
and key poses"):

  python anim-sprint/lib/drawn_poses.py [--out DIR]      # default crates/ffh-play/assets/app/pose

- scout_attack: the lunge of his throw (scout_shoot), the thrown knife now a sword in his leading fist, the other
  hand empty.
- scout_hit: his upright frame (scout_cast) knocked off balance: bent back from the hips by whole-pixel shears, one
  arm pressed to the blow, the leading leg kicked up, eyes shut, crying out.
- ranger_attack: his standing sprite with the hawk gone (impact_cards.release_hawk) and a new arm flung up after it.

New limbs are rounded tubes shaded in the sprite's own tones from the upper left, with its one-pixel outline.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage as ndi

sys.path.insert(0, str(Path(__file__).resolve().parent))
from impact_cards import on_canvas, release_hawk  # noqa: E402

APP = Path(__file__).resolve().parents[2] / "crates" / "ffh-play" / "assets" / "app"
INK = (22, 12, 8)
SKIN = ["#7a3c12", "#a85a1e", "#d0822f", "#eba54c", "#fbcb7c"]
CLOTH = ["#8a6d48", "#b89a70", "#dcc49a", "#f6ead0"]
GLOVE = ["#3f1c08", "#6a3410", "#94501a", "#b86c26", "#d88c3c"]
SLEEVE = ["#16301a", "#234f22", "#39702a", "#588f30", "#7cab3c"]
LIGHT = np.array([-0.6, -0.8])


def tone(h):
    return [int(h[i:i + 2], 16) for i in (1, 3, 5)]


def tube(a, p, q, r0, r1, ramp, ink=INK):
    """A limb from p to q, r0 thick at p and r1 at q, over what is there."""
    h, w = a.shape[:2]
    yy, xx = np.mgrid[0:h, 0:w].astype(float)
    p, q = np.array(p, float), np.array(q, float)
    d = q - p
    t = np.clip(((xx - p[0]) * d[0] + (yy - p[1]) * d[1]) / max(d @ d, 1e-6), 0, 1)
    ox, oy = xx - (p[0] + t * d[0]), yy - (p[1] + t * d[1])
    dist, r = np.hypot(ox, oy), r0 + (r1 - r0) * t
    if ink is not None:
        edge = (dist > r) & (dist <= r + 1.05)
        a[edge] = (*ink, 255)
    inside = dist <= r
    k = (ox * LIGHT[0] + oy * LIGHT[1]) / np.maximum(r, 1)
    i = np.clip(np.floor((k + 1) / 2 * len(ramp)), 0, len(ramp) - 1).astype(int)
    a[inside] = np.array([(*tone(c), 255) for c in ramp], np.uint8)[i][inside]


def erase(a, x0, y0, x1, y1, where=None):
    m = np.zeros(a.shape[:2], bool)
    m[y0:y1, x0:x1] = True
    if where is not None:
        m &= where
    a[m] = 0


def close(a, box):
    """The outline drawn again where a cut opened the figure: bare pixels beside it, inside the box."""
    x0, y0, x1, y1 = box
    on = a[..., 3] > 0
    ink = a[..., :3].astype(int).sum(-1) < 130
    body = on & ~ink
    near = np.roll(body, 1, 0) | np.roll(body, -1, 0) | np.roll(body, 1, 1) | np.roll(body, -1, 1)
    m = np.zeros_like(on)
    m[y0:y1, x0:x1] = True
    a[near & ~on & m] = (*INK, 255)


def specks(a, least=30):
    """Bits left hanging by a cut."""
    n, m = ndi.label(a[..., 3] > 0, np.ones((3, 3)))
    size = np.bincount(n.ravel())
    a[(size[n] < least) & (n > 0)] = 0


def load(name):
    return np.array(Image.open(APP / "pose" / f"{name}.png").convert("RGBA"))


def scout_attack():
    a = load("scout_shoot")
    knife = a[70:90, 124:158].copy()
    erase(a, 115, 60, 160, 100)
    # the trailing hand lets its sword go: the blade, its guard and the outline under them
    yy, xx = np.mgrid[0:a.shape[0], 0:a.shape[1]]
    c = a[..., :3].astype(int)
    green = (c[..., 1] > c[..., 0] + 8) & (c[..., 1] > c[..., 2] + 18)
    erase(a, 12, 80, 42, 103, ~green & ~((xx > 34) & (yy > 95)))
    tube(a, (41, 85.5), (45, 83.5), 3.1, 3.3, SKIN)
    for x, y in ((39, 87), (40, 88), (41, 86), (42, 87), (43, 85)):  # curled fingers
        a[y, x] = (*tone(SKIN[0]), 255)
    erase(a, 12, 80, 37, 97)
    erase(a, 36, 91, 42, 97)
    specks(a)
    close(a, (34, 90, 46, 104))
    specks(a)
    # the leading hand closes on a longer blade
    erase(a, 99, 68, 115, 92)
    x0, y0 = 99, 70
    blade = np.concatenate([knife[:, :24], knife[:, 14:24], knife[:, 24:]], 1)
    on = blade[..., 3] > 0
    a[y0:y0 + 20, x0:x0 + blade.shape[1]][on] = blade[on]
    tube(a, (101.5, 80.5), (104, 80.5), 3.7, 3.7, SKIN)
    for y in (78, 80, 82):  # the fingers
        a[y, 102:107] = (*tone(SKIN[1]), 255)
    a[77:84, 101] = (*tone(SKIN[1]), 255)
    return a


def bend(a, hip, cx, deg):
    """The figure above the hips turned about (cx, hip) by three shears in whole pixels, so none is blended."""
    t = np.radians(deg)
    s1, s2 = -np.tan(t / 2), np.sin(t)
    out = np.zeros_like(a)
    h, w = a.shape[:2]
    for y in range(h):
        for x in range(w):
            if y >= hip:
                sx, sy = x, y
            else:  # where this pixel came from
                X, Y = x - cx, y - hip
                X = round(X - s1 * Y)
                Y = round(Y - s2 * X)
                X = round(X - s1 * Y)
                sx, sy = X + cx, Y + hip
                if sy >= hip + 3:
                    continue
            if 0 <= sx < w and 0 <= sy < h and a[sy, sx, 3]:
                out[y, x] = a[sy, sx]
    return out


def scout_hit():
    a = load("scout_cast")
    # the eye shut, the mouth open, before the bend
    face = {SKIN[4]: [(88, 61), (89, 61), (90, 62), (91, 62), (88, 62), (89, 62)], "#2a1206": [(88, 63), (89, 64), (90, 64), (91, 63), (92, 63)],
            "#5a1810": [(89, 67), (90, 67), (91, 67), (92, 67), (89, 68), (90, 68), (91, 68), (90, 69)], "#f4e6cc": [(90, 66), (91, 66)]}
    for c, spots in face.items():
        for x, y in spots:
            a[y, x] = (*tone(c), 255)
    # the raised arm comes in, its hand pressed to the blow
    erase(a, 99, 50, 125, 82)
    erase(a, 95, 71, 99, 82)
    close(a, (88, 66, 102, 84))
    tube(a, (94.5, 75), (99.5, 84), 3.7, 3.4, CLOTH)
    tube(a, (99, 86.5), (91, 88.5), 2.9, 2.6, ["#6a3410", "#a8641c", "#d8922c", "#efb84e"])
    tube(a, (89, 88), (86, 86.5), 2.9, 2.5, SKIN)
    for x, y in ((85, 85), (85, 87), (86, 89), (84, 86)):  # fingers
        a[y, x] = (*tone(SKIN[1]), 255)
    # off his balance: the leading leg kicks up, the body goes back
    leg = a[102:127, 87:112].copy()
    erase(a, 87, 104, 112, 127)
    erase(a, 83, 109, 87, 127)
    for y in range(leg.shape[0]):
        lift, out = round(y * 0.16) + 1, round(y * 0.34)
        on = leg[y, :, 3] > 0
        a[102 + y - lift, 87 + out:112 + out][on] = leg[y][on]
    a = bend(a, 103, 84, -25)
    close(a, (50, 90, 110, 106))
    return a


def ranger_attack():
    a = np.array(on_canvas(release_hawk(Image.open(APP / "iso" / "unit_ranger.png").convert("RGBA"))))
    keep = a.copy()
    erase(a, 84, 64, 101, 83)
    erase(a, 79, 73, 92, 90, np.array(a[..., 1], int) < np.array(a[..., 0], int) + 6)
    specks(a)
    close(a, (78, 64, 90, 92))
    tube(a, (80, 75), (89, 67.5), 4.4, 4.0, SLEEVE)
    tube(a, (91, 66), (100, 54), 4.3, 3.2, GLOVE)
    tube(a, (90.2, 67), (91.6, 65), 4.5, 4.5, ["#5a4630", "#8f7a5c", "#b5a283", "#dccfb2"])  # the cuff
    for dx, dy in ((-3.5, -8.5), (0.5, -10), (4.5, -9), (8, -6)):  # fingers spread
        tube(a, (102, 50), (102 + dx, 50 + dy), 1.5, 1.0, GLOVE[1:])
    tube(a, (102, 51), (109.5, 51.5), 1.6, 1.1, GLOVE[1:])
    tube(a, (101, 52), (103, 49), 3.2, 3.2, GLOVE, ink=None)
    fur = np.zeros(a.shape[:2], bool)  # the collar lies over the shoulder
    fur[60:80, 60:84] = True
    fur &= keep[..., 3] > 0
    a[fur] = keep[fur]
    return a


if __name__ == "__main__":
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else APP / "pose"
    for make in (scout_attack, scout_hit, ranger_attack):
        Image.fromarray(make()).save(out / f"{make.__name__}.png", optimize=True)
        print(make.__name__)
