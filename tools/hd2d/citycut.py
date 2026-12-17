"""A civilization's painted city cards, cut out of pictures of the game (docs/HD2D.md §5c).

The Khazad's three cities (a village, a town, a great city) came as three pictures of the HD-2D
map with the city painted in (tools/hd2d/city-src/khazad_N.webp, 1152x864, the owner's,
2026-12-17). Each is cut along an outline traced by hand over the picture (`CITIES`, picture
pixels): `shape` the buildings, crisp; `apron` the ground at the walls' foot, kept as a
faint dark shade, so the card sits on the land. Within a few pixels of the traced
outline the cut follows the picture's colours (the land's greens, its pale ground and the water
are not the city; dark stone, bronze, flame and pennant are). The card is then scaled to fit an
atlas layer (hd2d/sprites.js LAYER, 256) and written as art/NAME.png; run `art.py index` after.

  C:/ComfyUI/python_embeded/python.exe tools/hd2d/citycut.py [NAME ...] [--debug DIR]

Needs Pillow and numpy.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
ART = ROOT / "crates" / "ffh-play" / "assets" / "app" / "r3d" / "hd2d" / "art"
SRC = Path(__file__).with_name("city-src")
LAYER = 256
BAND = 3  # how far (picture pixels) the colours may move the traced outline
# The pennants' colour: the Khazad's own (flags.js CIV_FLAGS khazad, #b0702c), stronger, since a
# building's card takes the land's grade and the banner beside it does not (they then match).
PENNANT = (222, 128, 8)

# The selection ring of the unit standing before the city, where it crosses the picture's pennant
# pole and the village's wall: painted over from the pixels above and below (`mend`).
RING_POLE = [(457, 546.5), (472, 549.5), (472, 558), (457, 555)]

CITIES = {
    # The village (size 1 to 3): a gatehouse, a watchtower, three houses, low walls round a yard.
    "city_khazad_1": {
        "src": "khazad_1.webp",
        "shape": [
            (451, 449), (454, 446), (457, 449), (457, 457), (475, 457), (475, 462), (472, 464), (475.5, 486),
            (481, 486), (492, 465), (494, 465), (509, 471), (510, 463), (521, 463), (522, 476), (527, 478),
            (531, 478), (531, 441), (536, 421), (551, 419), (563, 414), (611, 419), (613, 426), (633, 430),
            (634, 446), (645, 446), (652, 444), (677, 450), (697, 455), (698, 553), (695, 556),
            (677, 560), (666, 556), (642, 573), (590, 590), (575, 592), (552, 588), (535, 581), (534, 553),
            (500, 555), (500, 575), (478, 574), (477, 569), (461, 568), (460, 558), (452, 553), (446, 546),
            (439, 536), (434, 534), (433, 503), (435, 500), (447, 500), (438, 462), (435, 461), (435, 457),
            (451, 457),
        ],
        "mend": [[(440, 545.5), (475, 550.5), (501, 557.5), (501, 566), (475, 558.5), (448, 554)]],
        "pennants": [(434, 445, 481, 525)],
        "pale_below": None,
    },
    # The town (size 4 to 8): a keep in a square of walls and towers, houses outside the gate.
    "city_khazad_2": {
        "src": "khazad_2.webp",
        "shape": [
            (402, 378), (406, 367), (413, 362), (443, 362), (449, 368), (451, 376), (457, 373), (470, 369),
            (486, 364), (501, 360), (509, 353), (525, 352), (525, 331), (537, 322), (570, 317), (571, 302),
            (578, 295), (600, 295), (607, 302), (607, 320), (627, 325), (633, 332), (633, 356), (640, 362),
            (651, 364), (663, 369), (673, 376), (681, 381), (682, 378), (695, 372), (713, 372), (728, 377),
            (727, 402), (723, 406), (723, 443), (728, 445), (728, 472), (713, 476), (712, 497), (712, 528),
            (708, 532), (657, 551), (650, 549), (640, 549), (634, 548), (628, 552), (627, 566), (601, 573),
            (591, 568), (590, 552), (583, 549), (574, 545), (517, 540), (509, 543), (495, 549), (471, 548),
            (471, 574), (459, 574), (458, 529), (435, 538), (400, 516), (397, 515), (397, 422), (407, 420),
            (408, 413), (411, 405), (414, 397), (407, 395), (402, 387),
        ],
        "apron": [(506, 536), (712, 520), (714, 534), (662, 560), (632, 581), (542, 581), (522, 563), (507, 549)],
        "mend": [RING_POLE],
        "pennants": [(436, 447, 475, 526)],
        "pale_below": 500,
        "xmin": 397,
    },
    # The great city (size 9 and up): the domed citadel in its square of walls.
    "city_khazad_3": {
        "src": "khazad_3.webp",
        "shape": [
            (393, 383), (397, 374), (403, 369), (409, 374), (417, 376), (450, 349), (459, 331), (458, 321),
            (468, 316), (475, 311), (482, 316), (488, 318), (489, 300), (498, 296), (507, 298), (510, 292),
            (510, 262), (508, 248), (516, 242), (525, 231), (534, 241), (543, 247), (548, 238), (557, 221),
            (573, 210), (590, 206), (604, 209), (623, 219), (634, 232), (637, 234), (643, 228), (650, 217),
            (657, 228), (667, 234), (666, 288), (672, 296), (704, 304), (705, 327), (732, 362), (738, 361),
            (747, 354), (756, 362), (766, 371), (766, 455), (704, 502), (631, 534), (611, 541), (611, 574),
            (601, 574), (601, 544), (577, 542), (553, 552), (527, 539), (480, 529), (471, 529), (471, 574),
            (460, 574), (459, 528), (427, 497), (401, 465), (397, 404), (393, 392),
        ],
        "apron": [(401, 440), (766, 440), (767, 466), (736, 486), (706, 512), (640, 546), (618, 578), (545, 578), (522, 566),
                  (500, 553), (476, 545), (452, 540), (438, 524), (402, 478)],
        "mend": [RING_POLE],
        "pennants": [(436, 445, 481, 527), (581, 444, 623, 529)],
        "pale_below": 440,
        "xmin": 396,
    },
}


def polygon(size, pts, scale=4):
    """A polygon's coverage (0..1 floats), antialiased by supersampling."""
    im = Image.new("L", (size[0] * scale, size[1] * scale), 0)
    ImageDraw.Draw(im).polygon([(x * scale, y * scale) for x, y in pts], fill=255)
    return np.asarray(im.resize(size, Image.BOX), np.float32) / 255


def grow(mask, r):
    """A boolean mask dilated (r > 0) or eroded (r < 0) by |r| pixels."""
    im = Image.fromarray((mask * 255).astype(np.uint8))
    f = ImageFilter.MaxFilter(2 * abs(r) + 1) if r > 0 else ImageFilter.MinFilter(2 * abs(r) + 1)
    return np.asarray(im.filter(f)) > 127


def land(rgb, pale_below):
    """What in the picture is surely not the city: the land's greens, water, and (below the row
    `pale_below`, where the walls' feet are dark) pale ground."""
    r, g, b = (rgb[..., i].astype(np.int32) for i in range(3))
    lum = (r * 3 + g * 6 + b) // 10
    green = (g - np.maximum(r, b) > 5) & (lum > 40)
    water = (b - r > 14) & (lum > 80)
    out = green | water
    if pale_below is not None:
        pale = (lum > 118) & (r - b < 34)
        pale[:pale_below] = False
        out |= pale
    return out


def mend(rgb, pts):
    """Paints over the inside of a polygon, each column from the pixels just above and below."""
    inside = polygon((rgb.shape[1], rgb.shape[0]), pts) > 0.25
    for x in np.nonzero(inside.any(0))[0]:
        ys = np.nonzero(inside[:, x])[0]
        y0, y1 = ys.min() - 1, ys.max() + 1
        for y in ys:
            t = (y - y0) / (y1 - y0)
            rgb[y, x] = rgb[y0, x] * (1 - t) + rgb[y1, x] * t


def built(rgb):
    """What is surely the city: dark stone, and the warm bright of bronze, flame and pennant."""
    r, g, b = (rgb[..., i].astype(np.int32) for i in range(3))
    lum = (r * 3 + g * 6 + b) // 10
    stone = (lum < 72) & (g <= b + 1)
    warm = (r - b > 60) & (r >= g)
    return stone | warm


def fly(rgb, box, colour):
    """A pennant's cloth (the yellow inside `box`: the pictures were made on a yellow player's
    city) in `colour`, its shading kept."""
    x0, y0, x1, y1 = box
    part = rgb[y0:y1, x0:x1].astype(np.float32)
    r, g, b = part[..., 0], part[..., 1], part[..., 2]
    cloth = (r > 120) & (g > 100) & (r - b > 70) & (np.abs(r - g) < 50)
    shade = np.clip((r * 0.3 + g * 0.6 + b * 0.1) / 175, 0, 1.3)
    part[cloth] = np.clip(np.asarray(colour, np.float32) * shade[cloth][:, None], 0, 255)
    rgb[y0:y1, x0:x1] = part.astype(np.uint8)


def cut(name, debug=None):
    spec = CITIES[name]
    im = Image.open(SRC / spec["src"]).convert("RGB")
    rgb = np.array(im)
    for pts in spec.get("mend", []):
        mend(rgb, pts)
    for box in spec.get("pennants", []):
        fly(rgb, box, PENNANT)
    shape = polygon(im.size, spec["shape"])
    inside = shape > 0.5
    core, reach = grow(inside, -BAND), grow(inside, BAND)
    band = reach & ~core
    alpha = shape.copy()
    not_city = land(rgb, spec.get("pale_below"))
    alpha[band & not_city] = 0
    alpha[band & built(rgb) & ~not_city] = 1
    # (Specks the colours left off the outline: keep what touches the core.)
    solid = alpha > 0.5
    keep = core.copy()
    for _ in range(2 * BAND + 2):
        keep = grow(keep, 1) & solid | core
    alpha[~keep & ~core] = 0
    # A half-pixel of softening, so the cut edge is not a stair.
    alpha = np.asarray(Image.fromarray((alpha * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(0.6)), np.float32) / 255
    alpha = np.clip((alpha - 0.25) / 0.6, 0, 1)
    if spec.get("apron"):
        # (The picture's ground is its own land's, pale beside the map's: only a faint dark shade
        # is kept at the walls' foot, which sits on any ground.)
        apron = polygon(im.size, spec["apron"])
        soft = np.asarray(Image.fromarray((apron * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(7)), np.float32) / 255 * 0.36
        ground = soft > alpha
        rgb[ground] = (46, 38, 32)
        alpha = np.maximum(alpha, soft)
    # (What stands in front of the picture's left edge is the game's own banner.)
    alpha[:, :spec.get("xmin", 0)] = 0
    rgba = np.dstack([rgb, (alpha * 255 + 0.5).astype(np.uint8)])
    ys, xs = np.nonzero(rgba[..., 3] > 8)
    box = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
    out = Image.fromarray(rgba, "RGBA").crop(box)
    if debug:
        # The full-size cut over magenta, three times enlarged, for the eye.
        bg = Image.new("RGBA", out.size, (255, 0, 255, 255))
        bg.alpha_composite(out)
        bg.resize((out.width * 3, out.height * 3), Image.NEAREST).save(Path(debug) / f"{name}_cut.png")
    k = min(1, LAYER / out.width, LAYER / out.height)
    if k < 1:
        # (Scaled with the colours premultiplied, so no land shows through the soft edge.)
        a = np.asarray(out, np.float32) / 255
        pm = np.dstack([a[..., :3] * a[..., 3:], a[..., 3:]])
        size = (round(out.width * k), round(out.height * k))
        chans = [np.asarray(Image.fromarray(pm[..., i], "F").resize(size, Image.LANCZOS)) for i in range(4)]
        al = np.clip(chans[3], 0, 1)
        col = [np.clip(np.where(al > 1e-4, c / np.maximum(al, 1e-4), 0), 0, 1) for c in chans[:3]]
        out = Image.fromarray((np.dstack(col + [al]) * 255 + 0.5).astype(np.uint8), "RGBA")
    out.save(ART / f"{name}.png")
    print(f"{name}: cut {box[2] - box[0]}x{box[3] - box[1]} at {box[:2]}, card {out.width}x{out.height}")


if __name__ == "__main__":
    args = sys.argv[1:]
    debug = None
    if "--debug" in args:
        i = args.index("--debug")
        debug = args[i + 1]
        del args[i:i + 2]
    for name in args or CITIES:
        cut(name, debug)
