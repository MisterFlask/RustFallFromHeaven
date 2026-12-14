#!/usr/bin/env python3
"""Peel the intro stills into parallax layers with Nano Banana 3 (tools/m7/lib/imggen.py).

  python3 media/intro/peel.py                 # every still that has no layers yet
  python3 media/intro/peel.py 05              # one still (id prefix)
  python3 media/intro/peel.py 05 --redo near_crowd          # ask the model again for one layer
  python3 media/intro/peel.py 05 --redo near_crowd:matte    # ... for only its matte (or :plate)
  python3 media/intro/peel.py --process       # no model calls: rebuild mattes, checks and review sheets
  python3 media/intro/peel.py --set hd2d      # the repainted set (stills_hd2d/, made by restyle.py)

For each layer of a still in layers.json, nearest first, the model is asked twice about the current
picture: once for the layer alone on transparency (its alpha becomes the matte), once for the picture
with the layer painted out (the plate). The plate then fills the hole and the next layer is peeled
from the result. Raw model output goes to work/ (not committed); what render.py needs goes to
stills/<id>/: matte_<name>.png, plate_<name>.jpg, plus review.jpg and qa.json to judge the peel by.

Needs GEMINI_API_KEY, Pillow and numpy. Each call is logged in tools/m7/spend.jsonl (about $0.06).
"""
import argparse, json, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image, ImageFilter
import render
from render import HERE, fill_behind, load_spec, pick, still_dir

IMGGEN = HERE.parents[1] / "tools" / "m7" / "lib" / "imggen.py"
MODEL = "gemini-nano-banana-3"

MATTE_PROMPT = (
    "From this illustration keep only {subject}, exactly as drawn: identical line work, colours, size "
    "and position in the frame. Remove everything else and leave it fully transparent. Do not move, "
    "scale, redraw or restyle what is kept. No shadow, no background, no border.")
PLATE_PROMPT = (
    "Edit this illustration. Remove {subject} completely, with any shadow it casts. Paint in what was "
    "hidden behind: {behind}. Keep everything else exactly as it is: identical composition, framing, "
    "line work, ink style, colours and lighting, every other element unchanged and in the same "
    "position. Do not add anything new. Do not crop, zoom or shift the image.")


def ask(image, prompt, out, transparent):
    cmd = [sys.executable, str(IMGGEN), "edit", "--tag", f"intro/peel-{render.SET}", "--model", MODEL, "--size", "2K",
           "--aspect", "16:9", "--image", str(image), "--prompt", prompt, "--out", str(out)]
    if transparent:
        cmd += ["--background", "transparent"]
    r = subprocess.run(cmd, cwd=IMGGEN.parents[1], capture_output=True, text=True)
    try:
        res = json.loads(r.stdout.strip().splitlines()[-1])
    except (IndexError, ValueError):
        res = {"ok": False, "error": (r.stderr or r.stdout)[-400:]}
    if not res.get("ok"):
        sys.exit(f"model call failed for {out.name}: {res.get('error')}")
    return res.get("usd", 0.0)


def clean_matte(raw, size):
    """The model's alpha as a matte: pulled in a pixel so no background rides on the edge, then softened."""
    a = raw.convert("RGBA").split()[3]
    if a.size != size:
        a = a.resize(size, Image.LANCZOS)
    return a.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.8))


def shift(x, y):
    """Whole-pixel offset of image x against y by phase correlation."""
    fx, fy = np.fft.rfft2(x - x.mean()), np.fft.rfft2(y - y.mean())
    r = fx * np.conj(fy)
    c = np.fft.irfft2(r / (np.abs(r) + 1e-9), s=x.shape)
    iy, ix = np.unravel_index(np.argmax(c), c.shape)
    return [int(ix if ix < x.shape[1] // 2 else ix - x.shape[1]),
            int(iy if iy < x.shape[0] // 2 else iy - x.shape[0])]


def judge(base, raw_cut, plate, matte):
    """Numbers that say whether a peel can be trusted, and the reasons it cannot."""
    a = np.asarray(matte, dtype=np.float32) / 255
    b = np.asarray(base.convert("RGB"), dtype=np.float32)
    cut = np.asarray(raw_cut.convert("RGB").resize(base.size), dtype=np.float32)
    p = np.asarray(plate.convert("RGB").resize(base.size), dtype=np.float32)
    inside, outside = a > 0.9, a < 0.02
    grey = lambda v: v.mean(-1)
    q = {
        "coverage_pct": round(100 * float(inside.mean()), 1),
        # the cut-out against the picture it was cut from, where the matte is solid
        "cut_shift_px": shift(grey(cut) * a, grey(b) * a),
        "cut_diff": round(float(np.median(np.abs(b - cut).mean(-1)[inside])), 1) if inside.any() else None,
        # the plate against the picture: unchanged outside the matte, changed inside it
        "plate_shift_px": shift(grey(p), grey(b)),
        "plate_diff_outside": round(float(np.median(np.abs(b - p).mean(-1)[outside])), 1),
        "plate_changed_outside_pct": round(100 * float((np.abs(b - p).mean(-1)[outside] > 30).mean()), 1),
        "plate_diff_inside": round(float(np.median(np.abs(b - p).mean(-1)[inside])), 1) if inside.any() else None,
    }
    why = []
    if not 0.3 <= q["coverage_pct"] <= 85:
        why.append("matte covers %s%% of the picture" % q["coverage_pct"])
    if q["cut_shift_px"] != [0, 0]:
        why.append("cut-out is shifted")
    if q["cut_diff"] is not None and q["cut_diff"] > 20:
        why.append("cut-out was redrawn")
    if q["plate_shift_px"] != [0, 0]:
        why.append("plate is shifted")
    if q["plate_diff_outside"] > 6 or q["plate_changed_outside_pct"] > 12:
        why.append("plate changed the rest of the picture")
    if q["plate_diff_inside"] is not None and q["plate_diff_inside"] < 4:
        why.append("plate may still hold the layer")
    q["flags"] = why
    return q


def on_colour(img, matte, colour=(255, 0, 255)):
    out = Image.new("RGB", img.size, colour)
    out.paste(img.convert("RGB"), mask=matte)
    return out


def review_sheet(tiles, path, tile=(900, 506)):
    cols = 2
    rows = (len(tiles) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * tile[0], rows * tile[1]))
    for i, im in enumerate(tiles):
        sheet.paste(im.convert("RGB").resize(tile, Image.LANCZOS), ((i % cols) * tile[0], (i // cols) * tile[1]))
    sheet.save(path, quality=86)


def peel(still, args):
    d = still_dir(still)
    w = HERE / "work" / (still["id"] if render.SET == "ink" else f"{render.SET}_{still['id']}")
    w.mkdir(parents=True, exist_ok=True)
    source = Image.open(d / "source.jpg").convert("RGB")
    base, spent, qa, tiles = source, 0.0, {}, [source]
    redo = dict((r.split(":") + ["both"])[:2] for r in args.redo)
    stale = False                                      # a re-peeled layer changes what lies under it
    for layer in still["layers"]:                      # nearest first
        name = layer["name"]
        raw_cut, raw_plate, given = w / f"{name}_cut.png", w / f"{name}_plate.png", w / f"{name}_in.jpg"
        want = "both" if stale else redo.get(name)
        jobs = []
        if not args.process:
            if not raw_cut.exists() or want in ("both", "matte"):
                jobs.append((given, MATTE_PROMPT.format(**layer), raw_cut, True))
            if not raw_plate.exists() or want in ("both", "plate"):
                jobs.append((given, PLATE_PROMPT.format(**layer), raw_plate, False))
        if jobs:
            base.save(given, quality=95)
            with ThreadPoolExecutor(2) as pool:
                spent += sum(pool.map(lambda j: ask(*j), jobs))
            stale = True
        if not (raw_cut.exists() and raw_plate.exists()):
            sys.exit(f"{still['id']}: no raw output for layer {name}; run without --process")
        cut, plate = Image.open(raw_cut), Image.open(raw_plate).convert("RGB")
        matte = clean_matte(cut, base.size)
        if plate.size != base.size:
            plate = plate.resize(base.size, Image.LANCZOS)
        qa[name] = judge(base, cut, plate, matte)
        matte.save(d / f"matte_{name}.png", optimize=True)
        plate.save(d / f"plate_{name}.jpg", quality=88)
        tiles.append(on_colour(base, matte))
        base = fill_behind(base, plate, matte)
    tiles.insert(1, base)                              # source | background | each layer on magenta
    review_sheet(tiles, d / "review.jpg")
    (d / "qa.json").write_text(json.dumps(qa, indent=2) + "\n")
    return still["id"], qa, spent


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("stills", nargs="*", help="id prefixes (01, 05_the ...); default: all")
    ap.add_argument("--redo", action="append", default=[], metavar="LAYER[:matte|:plate]",
                    help="ask the model again for this layer (give one still)")
    ap.add_argument("--process", action="store_true", help="no model calls; rebuild from work/")
    ap.add_argument("--set", default="ink", choices=["ink", "hd2d"], help="which set of stills")
    args = ap.parse_args()
    render.use_set(args.set)
    stills = pick(load_spec(), args.stills)
    if args.redo and len(stills) != 1:
        sys.exit("--redo needs exactly one still")
    with ThreadPoolExecutor(4) as pool:
        results = list(pool.map(lambda s: peel(s, args), stills))
    total = 0.0
    for sid, qa, spent in results:
        total += spent
        for name, q in qa.items():
            mark = "FLAG " + "; ".join(q["flags"]) if q["flags"] else "ok"
            print(f"{sid:22s} {name:11s} cover {q['coverage_pct']:5.1f}%  cut diff {q['cut_diff']}  "
                  f"plate diff out/in {q['plate_diff_outside']}/{q['plate_diff_inside']}  {mark}")
    print(f"spent ${total:.2f}")


if __name__ == "__main__":
    main()
