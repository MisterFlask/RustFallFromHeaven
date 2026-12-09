"""Impact cards from Nano Banana 3 (Google's Gemini image model): the spells' cards and the shots' and cannons'
(ANIMATING_UNITS.md, "Impact cards and key poses"; the battle screen draws them, crates/ffh-play/assets/app/battle_snap.js).

    python lib/gemini_cards.py gen arrows [--n 2]        # one call per variant -> spellfx/gemini/work/<card>_<i>.png
    python lib/gemini_cards.py keep arrows work/arrows_2.png   # the variant to keep -> spellfx/gemini/<card>.png
    python lib/gemini_cards.py cut ../crates/ffh-play/assets/app/fx [card ...]   # every kept raw -> its two layers

`gen` sends the prompt below with one reference image: the catapult's rubble over a knight at 6x
(`spellfx/gemini/ref_rubble.png`), so the model matches the sprites' pixel size and shading. It asks for a
transparent background, which Nano Banana 3 gives as real alpha. Calls go through tools/m7/lib/imggen.py
(`--model gemini-nano-banana-3`, needs GEMINI_API_KEY; logged in tools/m7/spend.jsonl under `fx/cards_gemini`).

`cut` crops a kept raw to its figure, samples it down to the sprites' pixel size (block centres, so the
model's coarse pixels stay whole), keys alpha to 0 or 255, then splits it into `<card>_back.png` (drawn
behind the target) and `<card>_front.png` (over it): the grey smoke of a fireball or a cannon shot goes
behind, everything else in front. The kept raws are committed (palette PNGs), so `cut` is reproducible.

The spell cards are named by the spell's look (battle_spellfx.js `FX`): `spell_fire` lands for every fire
spell, and so on. The shot, cannon and ram cards are given to units in battle_stage.js (`RANGED_CARDS`)."""
import argparse
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
DIR = ROOT / "spellfx" / "gemini"
IMGGEN = ROOT.parent / "tools" / "m7" / "lib" / "imggen.py"
MODEL = "gemini-nano-banana-3"

STYLE = (
    "Pixel-art battle effect sprite for a 2D fantasy strategy game, matching the attached reference exactly in pixel size "
    "and shading: the reference shows a knight being struck by a catapult's rubble (an 'impact card'), drawn at 6x, every art pixel a "
    "6x6 block. Draw ONLY the new effect, not the knight and not the rubble, centred, standing on the bottom edge of the image, "
    "about as wide and tall as the knight. Chunky square pixels on a coarse grid (the whole effect about 100 art pixels across), "
    "limited palette, flat faces lit from the upper left, a 1-pixel dark outline on solid matter, no anti-aliasing, no soft glow, no "
    "bloom, no gradients, no text. Transparent background (if not possible, a flat solid pure magenta #FF00FF background). "
    "A single still frame frozen at the moment of impact. The effect: "
)

# card -> (what is drawn, how it is cut: its size in art px and how it splits into layers)
CARDS = {
    "spell_fire": ("a fireball bursting on impact: a ragged ball of orange and yellow flame with a white-hot core, tongues of fire flung "
                   "outward, a few two-tone embers and chunky grey smoke puffs at the rim.", {"w": 100}, "smoke"),
    "spell_frost": ("a burst of jagged ice shards and icicles erupting from the ground in a fan, pale cyan and white crystal faces with deep "
                    "blue shading, a few snowflake pixels and a low white snow puff at their base.", {"w": 100}, "front"),
    "spell_lightning": ("a jagged lightning bolt striking straight down from the top edge to the ground, white core with pale blue and violet "
                        "edges, forking into two smaller branches, a crackling burst of blue-white sparks where it meets the ground.", {"h": 128}, "front"),
    "spell_death": ("a sickly green-yellow poison miasma cloud billowing up from the ground, the dark negative space inside it forming the "
                    "shape of a grinning skull, a few drips and bubbles, dithered edges.", {"w": 84}, "front"),
    "spell_holy": ("a narrow vertical pillar of holy golden-white light slamming down from the top edge onto the ground, hard-edged pixel "
                   "bands, a ring of short golden rays and small four-point stars bursting at its foot.", {"h": 128}, "front"),
    "spell_nature": ("a cluster of thick thorny green vines and brambles bursting up out of the ground and whipping upward, sharp "
                     "pale thorns, a few bright green leaves torn loose, clods of brown earth thrown up at the base.", {"w": 96}, "front"),
    "spell_water": ("a crashing wave of deep blue water slamming down onto the ground and splashing outward, white foam crests, "
                    "round droplets flung in an arc, a low ring of spray at the base.", {"w": 100}, "front"),
    "spell_arcane": ("a burst of violet arcane force: a big eight-pointed magic star of pale lilac light with a white core, a ring of "
                     "small floating runes and sharp violet sparks scattering outward, standing just above the ground.", {"w": 92}, "front"),
    "spell_starfall": ("a small falling star plummeting straight down from the top edge onto the ground, a white-hot five-point star "
                       "with a long tapering lilac and pale violet tail above it, a crater burst of white and violet star sparks "
                       "where it lands.", {"h": 128}, "front"),
    "arrows": ("three wooden arrows with grey fletching that have just struck, stuck at a slant into the ground and the air where a body "
               "would stand, all pointing down and to the right as if shot from the upper left, a small puff of dust and two splinters "
               "where they hit.", {"w": 90}, "front"),
    "javelin": ("two heavy javelins with leaf-shaped iron heads that have just struck at a steep slant, shafts quivering (two short motion "
                "lines), a small burst of dust and three white impact sparks at the points.", {"w": 90}, "front"),
    "sling": ("three round grey sling stones that have just struck, flying down and to the right as if slung from the upper left, "
              "each with two short speed lines behind it, a small puff of dust and a few chips of stone where they hit.", {"w": 80}, "front"),
    "musket": ("a lead musket ball striking at chest height from the left: a bright white and yellow spark burst with a few hot "
               "splinters thrown right, a thin streak behind the ball, and a small puff of grey gunpowder smoke.", {"w": 80}, "smoke"),
    "ram": ("a battering ram's blow from the left: the blunt iron-capped head of a thick wooden log ram (only its front end, "
            "entering from the left edge, pointing right) slamming into the spot where a body would stand, a burst of broken "
            "wooden splinters, chips of grey stone and chunky grey-brown dust thrown out to the right and up. No arcs, no "
            "shockwave lines, no horns.", {"w": 100}, "smoke"),
    "cannonshot": ("a black iron cannonball blasting into the ground: a flash of orange fire, a fan of thrown dirt clods and splinters, and "
                   "a thick billow of chunky grey gunpowder smoke behind it.", {"w": 100}, "smoke"),
}


def gen(card, n):
    work = DIR / "work"
    work.mkdir(parents=True, exist_ok=True)
    prompt = STYLE + CARDS[card][0]

    def one(i):
        out = work / f"{card}_{i}.png"
        cmd = [sys.executable, str(IMGGEN), "gen", "--tag", "fx/cards_gemini", "--model", MODEL, "--size", "1K", "--aspect", "1:1",
               "--background", "transparent", "--image", str(DIR / "ref_rubble.png"), "--prompt", prompt, "--out", str(out)]
        r = subprocess.run(cmd, capture_output=True, text=True, cwd=IMGGEN.parent.parent)
        print(r.stdout.strip() or r.stderr.strip())
        return out

    with ThreadPoolExecutor(4) as ex:
        list(ex.map(one, range(1, n + 1)))


def keep(card, src):
    """The kept raw, as a palette PNG (256 colours, the alpha kept): a seventh of the size, the same cut."""
    im = Image.open(src).convert("RGBA")
    im.quantize(256, method=Image.Quantize.FASTOCTREE).save(DIR / f"{card}.png", optimize=True)


def figure(im, size):
    """The raw's figure: alpha keyed to 0 or 255 (or the corner colour keyed when the model sent no alpha), cropped,
    sampled at block centres down to `size` ({"w": px} or {"h": px})."""
    a = np.array(im.convert("RGBA")).astype(int)
    alpha = a[..., 3]
    if (alpha < 128).mean() < 0.05:
        bg = a[2, 2, :3]
        a[..., 3] = np.where(np.abs(a[..., :3] - bg).sum(-1) < 90, 0, 255)
    else:
        a[..., 3] = np.where(alpha < 128, 0, 255)
    ys, xs = np.nonzero(a[..., 3])
    a = a[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    h, w = a.shape[:2]
    s = h / size["h"] if "h" in size else w / size["w"]
    nw, nh = max(1, round(w / s)), max(1, round(h / s))
    yi = ((np.arange(nh) + 0.5) * h / nh).astype(int)
    xi = ((np.arange(nw) + 0.5) * w / nw).astype(int)
    out = a[yi][:, xi]
    out[out[..., 3] == 0] = 0
    return out.astype(np.uint8)


def split(a, mode):
    """`back` and `front` layers: with `smoke`, the grey mid-tones (smoke) behind and the rest (fire, a white core, a
    black ball) in front; with `front`, all in front and an empty back."""
    rgb = a[..., :3].astype(int)
    sat = rgb.max(-1) - rgb.min(-1)
    lum = rgb.mean(-1)
    back, front = a.copy(), a.copy()
    if mode == "smoke":
        smoke = (sat < 40) & (lum > 70) & (lum < 205) & (a[..., 3] > 0)
        front[smoke] = 0
        back[~smoke] = 0
    else:
        back[...] = 0
    return Image.fromarray(back), Image.fromarray(front)


def cut(out, cards):
    out.mkdir(parents=True, exist_ok=True)
    for card in cards or CARDS:
        _, size, mode = CARDS[card]
        back, front = split(figure(Image.open(DIR / f"{card}.png"), size), mode)
        back.save(out / f"{card}_back.png", optimize=True)
        front.save(out / f"{card}_front.png", optimize=True)
        print(json.dumps({"card": card, "size": front.size}))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    g = sub.add_parser("gen")
    g.add_argument("card", choices=sorted(CARDS))
    g.add_argument("--n", type=int, default=2)
    k = sub.add_parser("keep")
    k.add_argument("card", choices=sorted(CARDS))
    k.add_argument("src", type=Path)
    c = sub.add_parser("cut")
    c.add_argument("out", type=Path)
    c.add_argument("cards", nargs="*")
    a = ap.parse_args()
    if a.cmd == "gen":
        gen(a.card, a.n)
    elif a.cmd == "keep":
        keep(a.card, a.src)
    else:
        cut(a.out, a.cards)


if __name__ == "__main__":
    main()
