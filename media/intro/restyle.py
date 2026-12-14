#!/usr/bin/env python3
"""Repaint the intro stills in the game's own close-up style, for the hd2d set.

  python3 media/intro/restyle.py            # every still that has no stills_hd2d/<id>/source.jpg
  python3 media/intro/restyle.py 05 --redo  # ask the model again for one still

The style is the leader portraits' (tools/m7/prompts/style_leader_hd.txt, after the owner's two
reference images in tools/m7/anchors/): HD pixel art over a softer painted backdrop. The model is
shown those two references and only a small, blurred copy of the ink still, with the scene described
in words (hd2d.json): given the ink still itself it keeps the ink lines and hatching (one still in
three repainted properly); given the blurred layout it kept every composition and none of the ink.

Needs GEMINI_API_KEY and Pillow. Each call is logged in tools/m7/spend.jsonl (about $0.08).
"""
import argparse, json, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageFilter
from render import HERE, load_spec, pick

M7 = HERE.parents[1] / "tools" / "m7"
PROMPT = (
    "The first two attached images are style references for my fantasy strategy game's art. The third "
    "image is only a blurred, low-resolution layout sketch: take from it the composition, the placement "
    "and size of every element, the colours and the dark mood, and nothing of its drawing style. Paint a "
    "NEW, sharp, fully detailed picture of this scene in exactly the art style of the first two images. "
    "The scene: {scene}. The style: HD pixel art laid over a rich fantasy illustration. The foreground "
    "subjects ({foreground}) are painted in large, crisp, clearly visible square pixel blocks (the "
    "picture is about 220 blocks across), with painterly shading in many tones, dithered pixel texture "
    "in cloth, skin, stone, wood and water, small bright highlights on metal and flame, and a dark "
    "plum-brown pixel outline that sets them off from what lies behind. The background ({background}) is "
    "a detailed painted fantasy vista in the same palette but softer, less pixelated and slightly out of "
    "focus, with haze between its layers. No black comic-book ink lines, no cross-hatching. Do not copy "
    "the references' characters or settings. {text} No border, no interface.")


def repaint(sid, words, redo):
    dst = HERE / "stills_hd2d" / sid / "source.jpg"
    raw = HERE / "work" / "restyle" / f"{sid}.png"
    raw.parent.mkdir(parents=True, exist_ok=True)
    if redo or not raw.exists():
        layout = raw.with_name(f"{sid}_layout.jpg")
        ink = Image.open(HERE / "stills" / sid / "source.jpg").convert("RGB")
        ink.resize((416, 234), Image.LANCZOS).filter(ImageFilter.GaussianBlur(1.6)) \
           .resize((1248, 702), Image.BICUBIC).save(layout, quality=90)
        prompt = PROMPT.format(scene=words["scene"], foreground=words["foreground"],
                               background=words["background"], text=words.get("text", "No text."))
        r = subprocess.run(
            [sys.executable, "lib/imggen.py", "edit", "--tag", "intro/restyle", "--model", "gemini-nano-banana-3",
             "--size", "2K", "--aspect", "16:9", "--image", "anchors/anchor_leader_hd_1.png",
             "--image", "anchors/anchor_leader_hd_2.png", "--image", str(layout), "--prompt", prompt,
             "--out", str(raw)], cwd=M7, capture_output=True, text=True)
        if not raw.exists():
            sys.exit(f"{sid}: model call failed: {(r.stdout or r.stderr)[-300:]}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    Image.open(raw).convert("RGB").save(dst, quality=93)
    return sid


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("stills", nargs="*", help="id prefixes; default: all")
    ap.add_argument("--redo", action="store_true", help="ask the model again even if a repaint exists")
    args = ap.parse_args()
    words = json.loads((HERE / "hd2d.json").read_text())["stills"]
    todo = [s["id"] for s in pick(load_spec(), args.stills)
            if args.redo or not (HERE / "stills_hd2d" / s["id"] / "source.jpg").exists()]
    with ThreadPoolExecutor(4) as pool:
        for sid in pool.map(lambda s: repaint(s, words[s], args.redo), todo):
            print("repainted", sid)


if __name__ == "__main__":
    main()
