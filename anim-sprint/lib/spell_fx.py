"""Battle spell art: each element's projectile and impact card (the battle screen's spell staging,
crates/ffh-play/assets/app/battle_spellfx.js; ANIMATING_UNITS.md, "Impact cards and key poses").

    python lib/spell_fx.py gen [element ...]       # one image-model call per piece -> spellfx/raw/
    python lib/spell_fx.py cut ../crates/ffh-play/assets/app/fx [element ...]

`gen` asks the OpenAI image model (m7/lib/imggen.py, budget tag `spellfx`) for each piece at 1024 px
on a transparent background. `cut` shrinks each to the sprites' pixel size: crop to the figure,
box-shrink, alpha to 0 or 255, colours snapped to a small palette, a 1 px dark outline. It writes
`spell_<element>_proj.png` (the projectile, flying right), `spell_<element>_front.png` (the impact
card's body) and `spell_<element>_back.png` (its glow: the body blurred and darkened, drawn behind the
target). Deterministic from the raw images.
"""
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
RAW = ROOT / "spellfx" / "raw"

STYLE = (
    "A single 16-bit pixel art game sprite for a fantasy battle screen: {what}. Chunky visible pixels as if drawn at "
    "about {px} pixels across and scaled up, a crisp 1-pixel dark outline, flat cel shading lit from the upper left, a "
    "limited palette of about 12 colours, no anti-aliasing, no gradients. Isolated on a fully transparent background, "
    "centred, filling most of the image, nothing else: no text, no ground line, no frame, no cast shadow."
)

# element -> (projectile, impact card). The projectile flies to the right; the card stands on the ground.
PIECES = {
    "fire": (
        "a roaring fireball flying to the right: a yellow-white core at the front, orange and red flames streaming "
        "back to the left in a tapering tail, a few loose embers",
        "a fire explosion bursting up from the ground: a column of orange and yellow flames swelling into a ball of "
        "fire, dark grey smoke curling at its top edges, embers flying outward",
    ),
    "frost": (
        "a long jagged lance of blue-white ice flying to the right, its sharp point at the right, faceted crystal "
        "with pale cyan highlights, frost sparkles and small snowflakes trailing behind it",
        "a cluster of jagged ice crystals bursting up from the ground, blue and white shards spraying outward, a "
        "low cloud of white frost mist at its base",
    ),
    "lightning": (
        "a ball of crackling blue-white lightning flying to the right, short forked electric arcs around a white "
        "core, a few sparks behind",
        "a lightning bolt striking straight down from the top of the image into the ground: a jagged white and "
        "electric-blue bolt, a burst of sparks and forked arcs where it hits the ground at the bottom",
    ),
    "death": (
        "a spectral skull flying to the right, jaw open, glowing sickly green eye sockets, black and dark purple "
        "smoke and a pale green ghostly trail streaming back to the left",
        "spectral ghostly hands and a screaming skull rising up out of the ground, black and dark purple smoke, "
        "pale green glowing souls",
    ),
    "holy": (
        "a radiant spear of golden holy light flying to the right: a white-hot sun disc at its tip with short "
        "golden rays, a trail of warm golden light behind it",
        "a pillar of golden-white holy light coming straight down from the top of the image onto the ground, "
        "radiant rays and small golden sparkles, a bright ring of light where it meets the ground at the bottom",
    ),
    "nature": (
        "a lashing bramble vine flying to the right: a dark green thorny vine with sharp thorns and a barbed "
        "spiked tip at the right, a few leaves and green poison droplets trailing behind",
        "thorny dark green brambles erupting from the ground and lashing upward, sharp thorns, a few leaves, a "
        "cloud of sickly yellow-green poison spores",
    ),
    "water": (
        "a curling crest of blue water rushing to the right, white foam along its top edge, spray droplets "
        "behind it",
        "a crashing wave of deep blue water slamming down onto the ground, white foam and spray droplets flying "
        "up and outward",
    ),
    "arcane": (
        "an arcane missile flying to the right: a white-violet four-pointed star at the front, a trail of purple "
        "and magenta sparkles and tiny runes behind it",
        "an arcane starburst: a large eight-pointed star of white and violet light with purple and magenta runic "
        "sparks flying outward",
    ),
}

# The pieces' sizes on the battle stage (art px): the projectile's width, the card's height.
PROJ_W = 52
CARD_H = {"lightning": 150, "holy": 150}
CARD_H_DEFAULT = 110
OUTLINE = (20, 16, 24)


def gen_one(el, which):
    what = PIECES[el][0 if which == "proj" else 1]
    px = 56 if which == "proj" else 110
    prompt = STYLE.format(what=what, px=px)
    out = RAW / f"{el}_{which}.png"
    if out.exists():
        return f"{out.name}: kept"
    size = "1536x1024" if which == "proj" else "1024x1024"
    cmd = [sys.executable, str(ROOT / "m7" / "lib" / "imggen.py"), "gen", "--tag", "spellfx", "--model", "gpt-image-2.6-sunburst",
           "--size", size, "--quality", "medium", "--background", "transparent", "--prompt", prompt, "--out", str(out)]
    r = subprocess.run(cmd, capture_output=True, text=True, env={**__import__("os").environ, "IMGGEN_ROOT": str(ROOT)})
    return f"{out.name}: {r.stdout.strip() or r.stderr.strip()[-300:]}"


def gen(els):
    RAW.mkdir(parents=True, exist_ok=True)
    jobs = [(el, w) for el in els for w in ("proj", "card")]
    with ThreadPoolExecutor(4) as ex:
        for line in ex.map(lambda j: gen_one(*j), jobs):
            print(line, flush=True)


def figure(im):
    """The image cropped to its opaque pixels (alpha over half)."""
    a = np.asarray(im)[:, :, 3]
    ys, xs = np.nonzero(a > 127)
    return im.crop((xs.min(), ys.min(), xs.max() + 1, ys.max() + 1))


def shrink(im, w, h):
    """Box-shrunk to w x h: alpha hard (0 or 255), colours snapped to a 20-colour palette."""
    # premultiply so the transparent pixels' colours do not bleed in
    a = np.asarray(im).astype(float) / 255
    rgb = a[:, :, :3] * a[:, :, 3:4]
    pm = Image.fromarray(np.dstack([rgb, a[:, :, 3:4]]).__mul__(255).clip(0, 255).astype(np.uint8), "RGBA")
    s = np.asarray(pm.resize((w, h), Image.BOX)).astype(float)
    al = s[:, :, 3:4] / 255
    col = np.where(al > 0, s[:, :, :3] / np.maximum(al, 1e-6), 0).clip(0, 255)
    keep = (al[:, :, 0] > 0.45)
    rgbim = Image.fromarray(col.astype(np.uint8), "RGB")
    q = rgbim.quantize(20, method=Image.MEDIANCUT, dither=Image.NONE).convert("RGB")
    out = np.dstack([np.asarray(q), np.where(keep, 255, 0).astype(np.uint8)])
    return Image.fromarray(out, "RGBA")


def outline(im):
    """A 1 px dark outline round the opaque pixels (4-neighbours), on a canvas 2 px larger."""
    a = np.asarray(im)
    h, w = a.shape[:2]
    big = np.zeros((h + 2, w + 2, 4), np.uint8)
    big[1:-1, 1:-1] = a
    on = big[:, :, 3] > 0
    ring = np.zeros_like(on)
    ring[1:, :] |= on[:-1, :]
    ring[:-1, :] |= on[1:, :]
    ring[:, 1:] |= on[:, :-1]
    ring[:, :-1] |= on[:, 1:]
    ring &= ~on
    big[ring] = (*OUTLINE, 255)
    return Image.fromarray(big, "RGBA")


def glow(front):
    """The card's back layer: its body widened and blurred, a soft halo at half strength."""
    pad = 12
    w, h = front.size
    c = Image.new("RGBA", (w + 2 * pad, h + 2 * pad))
    c.paste(front, (pad, pad), front)
    c = c.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(6))
    a = np.asarray(c).astype(float)
    a[:, :, 3] *= 0.55
    # back to the front's canvas: the halo drawn on the same box, cropped to it
    return Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA").crop((pad, pad, pad + w, pad + h))


def cut(out_dir, els):
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    report = {}
    for el in els:
        p = RAW / f"{el}_proj.png"
        if p.exists():
            f = figure(Image.open(p).convert("RGBA"))
            w = PROJ_W - 2
            h = max(4, round(f.height * w / f.width))
            proj = outline(shrink(f, w, h))
            proj.save(out_dir / f"spell_{el}_proj.png")
            report[f"{el}_proj"] = proj.size
        c = RAW / f"{el}_card.png"
        if c.exists():
            f = figure(Image.open(c).convert("RGBA"))
            h = CARD_H.get(el, CARD_H_DEFAULT) - 2
            w = max(4, round(f.width * h / f.height))
            # a wide card is held to 130 px
            if w > 128:
                w, h = 128, round(f.height * 128 / f.width)
            front = outline(shrink(f, w, h))
            front.save(out_dir / f"spell_{el}_front.png")
            glow(front).save(out_dir / f"spell_{el}_back.png")
            report[f"{el}_card"] = front.size
    print(json.dumps(report))


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in ("gen", "cut"):
        raise SystemExit(__doc__)
    if sys.argv[1] == "gen":
        gen(sys.argv[2:] or list(PIECES))
    else:
        cut(sys.argv[2], sys.argv[3:] or list(PIECES))


if __name__ == "__main__":
    main()
