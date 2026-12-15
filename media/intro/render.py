#!/usr/bin/env python3
"""Knit the peeled layers of the intro stills back together under a moving camera.

  python3 media/intro/render.py                      # every still -> out/<id>.mp4 (1920x1080)
  python3 media/intro/render.py 01 05 --width 960    # some stills, half size
  python3 media/intro/render.py --set hd2d           # the HD-2D set, with its look
  python3 media/intro/render.py --flat               # the unpeeled still, same move (for comparison)
  python3 media/intro/render.py --frames             # also save the first and last frame as JPEGs
  python3 media/intro/render.py --check              # only report the camera's edge margins

A still is a stack of planes. peel.py makes, for each layer of layers.json (nearest first), a matte
(`matte_<name>.png`: where the layer is) and a plate (`plate_<name>.jpg`: the picture with the layer
painted out). The layer's pixels are the picture's own under the matte; the plate is used only in and
around the hole the layer leaves. The camera of layers.json then moves each plane by its depth: near
planes zoom and slide more than far ones.

There are three sets of stills: `ink` (stills/, as handed over), `hd2d` (stills_hd2d/, the ink stills
repainted by restyle.py) and `free` (stills_free/, painted from words alone, with its own
layers_free.json). The hd2d and free sets are drawn with the look of <set>.json, after the game's
map: every plane is reduced to a true pixel grid, planes away from the focus depth are blurred as by
a lens, bright things glow, pixel-sized particles drift, and the corners darken.

Needs Pillow, numpy and ffmpeg.
"""
import argparse, json, math, random, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
GAIN_ZOOM = 1.5    # a plane at depth 1 zooms 1 + GAIN_ZOOM times as fast as the background
GAIN_TRUCK = 3.0   # ... and slides 1 + GAIN_TRUCK times as far
GROW, FEATHER = 30, 10   # how far the plate reaches past the matte's edge, and its blend (px)
SET = "ink"


def use_set(name):
    global SET
    SET = name


SETS = ["ink", "hd2d", "free"]


def load_spec():
    """Layers and camera moves: layers_<set>.json for a set with its own compositions, else layers.json."""
    own = HERE / f"layers_{SET}.json"
    return json.loads((own if own.exists() else HERE / "layers.json").read_text())


def load_look():
    """The look and the painter's words of the current set (<set>.json); the ink set has none."""
    return None if SET == "ink" else json.loads((HERE / f"{SET}.json").read_text())


def still_dir(still):
    return HERE / ("stills" if SET == "ink" else f"stills_{SET}") / still["id"]


def pick(spec, wanted):
    stills = [s for s in spec["stills"] if not wanted or any(s["id"].startswith(w) for w in wanted)]
    if not stills:
        sys.exit(f"no still matches {wanted}")
    return stills


def hole(matte):
    """The matte grown and feathered: where the plate replaces the picture."""
    grown = matte.filter(ImageFilter.GaussianBlur(GROW)).point(lambda v: 255 if v > 6 else 0)
    return grown.filter(ImageFilter.GaussianBlur(FEATHER))


def fill_behind(base, plate, matte):
    """`base` with the layer under `matte` painted out, using `plate` in and around the hole only."""
    return Image.composite(plate.convert("RGB"), base, hole(matte))


def shadow_of(matte):
    """A soft contact shadow for a layer, as a black RGBA plane."""
    a = matte.filter(ImageFilter.GaussianBlur(22)).point(lambda v: int(v * 0.45))
    a = a.transform(a.size, Image.AFFINE, (1, 0, -16, 0, 1, -20))   # down and to the right
    sh = Image.new("RGBA", matte.size, (0, 0, 0, 0))
    sh.putalpha(a)
    return sh


def border_sides(matte):
    w, h = matte.size
    edge = {"L": (0, 0, 2, h), "T": (0, 0, w, 2), "R": (w - 2, 0, w, h), "B": (0, h - 2, w, h)}
    return "".join(s for s, box in edge.items() if matte.crop(box).getextrema()[1] > 128)


# ---- the HD-2D look: planes ---------------------------------------------------------------------

def to_pixels(plane, look, hard=True):
    """A plane as pixel art: box-reduced to the grid (as tools/m7/leaders.py reduces a portrait) and
    drawn back with `cell` px to the art pixel. A sprite's edge is all or nothing."""
    gw, gh = look["grid"]
    small = plane.resize((gw, gh), Image.BOX)          # Pillow premultiplies RGBA for this
    if hard:
        small.putalpha(small.getchannel("A").point(lambda v: 255 if v >= 128 else 0))
    return small.resize((gw * look["cell"], gh * look["cell"]), Image.NEAREST)


def lens_blur(plane, radius):
    """Gaussian blur of an RGBA plane in premultiplied colour, so a blurred edge takes no fringe."""
    if radius < 0.3:
        return plane
    blur = ImageFilter.GaussianBlur(radius)
    alpha = plane.getchannel("A")
    black = Image.new("RGB", plane.size)
    pm = np.asarray(Image.composite(plane.convert("RGB"), black, alpha).filter(blur), dtype=np.float32)
    a = np.asarray(alpha.filter(blur), dtype=np.float32)[..., None]
    rgb = np.clip(pm * 255 / np.maximum(a, 1), 0, 255)
    return Image.fromarray(np.dstack([rgb, a]).astype(np.uint8))


def build_stack(still):
    """The planes of a still, far to near: [(name, depth, RGBA image, touches-border sides)]."""
    d, look = still_dir(still), load_look()
    base = Image.open(d / "source.jpg").convert("RGB")
    planes = []
    for layer in still["layers"]:                      # nearest first
        matte = Image.open(d / f"matte_{layer['name']}.png").convert("L")
        plate = Image.open(d / f"plate_{layer['name']}.jpg")
        img = base.convert("RGBA")
        img.putalpha(matte)
        planes.append((layer["name"], layer["depth"], img, border_sides(matte)))
        if layer.get("shadow"):
            planes.append((layer["name"] + ".shadow", layer["depth"] * 0.85, shadow_of(matte), ""))
        base = fill_behind(base, plate, matte)
    planes.append(("background", 0.0, base.convert("RGBA"), "LTRB"))
    planes = planes[::-1]
    if look:
        mine = look["stills"][still["id"]]
        focus, soft = mine["focus"], mine.get("soft", [])     # soft: layers edged in spray or smoke
        planes = [(n, dep, lens_blur(to_pixels(p, look, hard="." not in n and n not in soft),
                                     look["dof"] * abs(dep - focus)), s)
                  for n, dep, p, s in planes]
    return planes


# ---- camera ---------------------------------------------------------------------------------

def smooth(u):
    return u * u * (3 - 2 * u)


def camera_at(keys, t):
    """The camera at t (0..1), eased between the keyframes on either side."""
    full = [0.0, 0.0, 1.0, 1.0]
    def norm(k):
        f = k["focus"]
        return {"focus": f, "at": k.get("at", f), "zoom": k["zoom"], "truck": k.get("truck", [0, 0]),
                "spot": k.get("spot", full), "dim": k.get("dim", 0.0) if "spot" in k else 0.0}
    i = max(j for j, k in enumerate(keys) if k["t"] <= t)
    a = norm(keys[i])
    if i == len(keys) - 1:
        return a
    b = norm(keys[i + 1])
    u = smooth((t - keys[i]["t"]) / (keys[i + 1]["t"] - keys[i]["t"]))
    mix = lambda x, y: x + (y - x) * u
    out = {k: [mix(x, y) for x, y in zip(a[k], b[k])] for k in ("focus", "at", "truck")}
    out["zoom"], out["dim"] = mix(a["zoom"], b["zoom"]), mix(a["dim"], b["dim"])
    # a spot that appears or goes fades in place; it does not grow from the whole frame
    out["spot"] = a["spot"] if b["dim"] == 0 else b["spot"] if a["dim"] == 0 else \
        [mix(x, y) for x, y in zip(a["spot"], b["spot"])]
    return out


def affine(cam, depth, src, out):
    """Output pixel -> source pixel for a plane at `depth`: (scale, x offset, y offset)."""
    (sw, sh), (w, h) = src, out
    zoom = 1 + (cam["zoom"] - 1) * (1 + GAIN_ZOOM * depth)
    k = sw / (w * zoom)
    slide = w * (1 + GAIN_TRUCK * depth)
    c = cam["focus"][0] * sw - k * (cam["at"][0] * w + cam["truck"][0] * slide)
    f = cam["focus"][1] * sh - k * (cam["at"][1] * h + cam["truck"][1] * slide)
    return k, c, f


def margins(cam, depth, src, out):
    """How far the plane's edges lie outside the frame, in output px (negative: the edge shows)."""
    k, c, f = affine(cam, depth, src, out)
    return {"L": c / k, "T": f / k, "R": (src[0] - c) / k - out[0], "B": (src[1] - f) / k - out[1]}


def check(still, planes, out, frames):
    """Worst edge margin of each plane over the move, for the sides where its edge must not show."""
    bad = []
    for name, depth, img, sides in planes:
        worst = {s: min(margins(camera_at(still["camera"], i / (frames - 1)), depth, img.size, out)[s]
                        for i in range(frames)) for s in sides}
        short = {s: round(v, 1) for s, v in worst.items() if v < 0}
        if short and not still.get("overscan"):
            bad.append(f"{still['id']}: {name} shows its {'/'.join(short)} edge (px: {short})")
    return bad


def spot_overlay(cam, src, out):
    """Black RGBA plane that dims the frame outside the camera's spot rectangle."""
    if cam["dim"] <= 0:
        return None
    k, c, f = affine(cam, 0.0, src, out)
    x0, y0, x1, y1 = cam["spot"]
    box = [(x0 * src[0] - c) / k, (y0 * src[1] - f) / k, (x1 * src[0] - c) / k, (y1 * src[1] - f) / k]
    a = Image.new("L", out, int(255 * cam["dim"]))
    ImageDraw.Draw(a).rectangle(box, fill=0)
    over = Image.new("RGBA", out, (0, 0, 0, 0))
    over.putalpha(a.filter(ImageFilter.GaussianBlur(out[0] / 240)))
    return over


# ---- the HD-2D look: the frame --------------------------------------------------------------------

PARTICLES = {   # kind: (count, colour, rise per second (+ up), sideways drift per second, sway)
    "embers": (70, (255, 150, 50), 0.060, 0.010, 0.020),
    "snow": (150, (235, 242, 255), -0.090, 0.050, 0.012),
    "dust": (45, (230, 215, 180), 0.012, 0.006, 0.015),
}
_seeds = {}


def particles(img, kind, seconds, cell):
    """Pixel-sized motes drawn over the frame: each is one or two art pixels, and twinkles."""
    count, colour, rise, drift, sway = PARTICLES[kind]
    if kind not in _seeds:
        rng = random.Random(kind)                      # one stream: the six values of a mote differ
        _seeds[kind] = [[rng.random() for _ in range(6)] for _ in range(count)]
    seeds = _seeds[kind]
    w, h = img.size
    over = Image.new("RGBA", img.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(over)
    for x0, y0, speed, phase, size, glint in seeds:
        speed = 0.5 + speed
        x = (x0 + drift * speed * seconds + sway * math.sin(6.283 * phase + seconds * (0.6 + speed))) % 1
        y = (y0 - rise * speed * seconds) % 1
        s = cell * (2 if size > 0.8 else 1)
        px, py = int(x * w / cell) * cell, int(y * h / cell) * cell      # motes sit on the art grid
        alpha = int(255 * (0.35 + 0.65 * (0.5 + 0.5 * math.sin(6.283 * glint + seconds * 2.2 * speed))))
        draw.rectangle((px, py, px + s - 1, py + s - 1), fill=colour + (alpha,))
    img.alpha_composite(over)


def bloom(img, strength):
    """Glow: what is bright spills light around itself."""
    w, h = img.size
    small = img.resize((w // 4, h // 4), Image.BILINEAR)
    bright = small.point(lambda v: max(0, v - 150) * 255 // 105)
    glow = bright.filter(ImageFilter.GaussianBlur(w / 160)).resize((w, h), Image.BILINEAR)
    return ImageChops.screen(img, glow.point(lambda v: int(v * strength)))


_vignettes = {}


def vignette(img):
    if img.size not in _vignettes:
        w, h = img.size
        y, x = np.mgrid[0:h, 0:w].astype(np.float32)
        r = np.hypot((x - w / 2) / (w / 2), (y - h / 2) / (h / 2)) / 1.414
        fall = 1 - 0.55 * np.clip((r - 0.45) / 0.55, 0, 1) ** 2
        _vignettes[img.size] = Image.fromarray((fall * 255).astype(np.uint8), "L").convert("RGB")
    return ImageChops.multiply(img, _vignettes[img.size])


def frame(still, planes, t, out, cam=None, opacity=None, look=None):
    """One frame at t (0..1). `cam` overrides the keyframed camera; `opacity` maps layer names to
    0..1 for planes that are fading in (a layer's shadow follows its layer); `look` is hd2d.json."""
    cam = cam or camera_at(still["camera"], t)
    img = Image.new("RGBA", out, (0, 0, 0, 255))
    for name, depth, plane, _ in planes:
        a = (opacity or {}).get(name.split(".")[0], 1.0)
        if a <= 0:
            continue
        k, c, f = affine(cam, depth, plane.size, out)
        view = plane.transform(out, Image.AFFINE, (k, 0, c, 0, k, f), resample=Image.BICUBIC)
        if a < 1:
            view.putalpha(view.getchannel("A").point(lambda v: int(v * a)))
        img.alpha_composite(view)
    if look:
        cell = max(1, round(out[0] / look["grid"][0]))
        particles(img, look["stills"][still["id"]]["particles"], t * still["seconds"], cell)
    over = spot_overlay(cam, planes[0][2].size, out)
    if over:
        img.alpha_composite(over)
    img = img.convert("RGB")
    return vignette(bloom(img, look["bloom"])) if look else img


def fit_planes(planes, out):
    """At a reduced width, shrink the planes once with a good filter: bicubic alone would shimmer."""
    shrink = min(1.0, 1.5 * out[0] / planes[0][2].size[0])
    if shrink >= 1:
        return planes
    size = tuple(int(round(v * shrink)) for v in planes[0][2].size)
    return [(n, d, p.resize(size, Image.LANCZOS), s) for n, d, p, s in planes]


def render(still, spec, args):
    out = (args.width, args.width * spec["output"]["height"] // spec["output"]["width"])
    fps = spec["output"]["fps"]
    frames = int(round(still["seconds"] * fps))
    look = None if args.flat else load_look()
    if args.flat:
        src = Image.open(still_dir(still) / "source.jpg").convert("RGBA")
        planes = [("flat", 0.0, src, "LTRB")]
    else:
        planes = build_stack(still)
    bad = check(still, planes, out, frames)
    for line in bad:
        print("EDGE", line)
    if args.check:
        return bad
    planes = fit_planes(planes, out)
    outdir = HERE / "out"
    outdir.mkdir(exist_ok=True)
    stem = still["id"] + ("" if SET == "ink" else f"_{SET}") + ("_flat" if args.flat else "")
    enc = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{out[0]}x{out[1]}",
         "-r", str(fps), "-i", "-", "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p",
         str(outdir / f"{stem}.mp4")], stdin=subprocess.PIPE)
    for i in range(frames):
        img = frame(still, planes, i / (frames - 1), out, look=look)
        if args.frames and i in (0, frames - 1):
            img.save(outdir / f"{stem}_{'first' if i == 0 else 'last'}.jpg", quality=90)
        enc.stdin.write(img.tobytes())
    enc.stdin.close()
    if enc.wait():
        sys.exit("ffmpeg failed")
    print("wrote", outdir / f"{stem}.mp4")
    return bad


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("stills", nargs="*", help="id prefixes (01, 05_the ...); default: all")
    ap.add_argument("--set", default="ink", choices=SETS, help="which set of stills")
    ap.add_argument("--width", type=int, default=0, help="output width (default: layers.json's)")
    ap.add_argument("--flat", action="store_true", help="render the unpeeled still with the same move")
    ap.add_argument("--frames", action="store_true", help="also save the first and last frame")
    ap.add_argument("--check", action="store_true", help="report edge margins and render nothing")
    args = ap.parse_args()
    use_set(args.set)
    spec = load_spec()
    args.width = args.width or spec["output"]["width"]
    bad = [b for still in pick(spec, args.stills) for b in render(still, spec, args)]
    sys.exit(1 if bad and args.check else 0)


if __name__ == "__main__":
    main()
