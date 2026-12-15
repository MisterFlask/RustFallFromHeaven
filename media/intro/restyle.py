#!/usr/bin/env python3
"""Repaint the intro stills in the game's own close-up style, for the hd2d set.

  python3 media/intro/restyle.py            # every still that has no stills_hd2d/<id>/source.jpg
  python3 media/intro/restyle.py 05 --redo  # ask the model again for one still
  python3 media/intro/restyle.py --set free # the free set: painted from free.json's words alone

The style is the leader portraits' (tools/m7/prompts/style_leader_hd.txt, after the owner's two
reference images in tools/m7/anchors/): HD pixel art over a softer painted backdrop. The model is
shown those two references and only a small, blurred copy of the ink still, with the scene described
in words (hd2d.json): given the ink still itself it keeps the ink lines and hatching (one still in
three repainted properly); given the blurred layout it kept every composition and none of the ink.

The free set (free.json) is the same style with no picture of the ink stills at all: the model gets
the two references and a description of the shot written from the narration, and composes it itself.

Needs GEMINI_API_KEY and Pillow. Each call is logged in tools/m7/spend.jsonl (about $0.08).
"""
import argparse, json, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageFilter
from render import HERE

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


PROMPT_FREE = (
    "The two attached images are style references for my fantasy strategy game's art. Paint a NEW picture "
    "in exactly their art style: a still from the game's grim opening cinematic. The picture: {shot}. "
    "Compose it as a wide 16:9 cinematic still with one clear subject that has a strong, readable "
    "silhouette; keep everything important well inside the frame, away from the outer tenth of the "
    "picture, and leave open background around the subject. The mood is dark and doomed: deep blacks, a "
    "restrained palette, and one accent colour, {accent}. The style: HD pixel art laid over a rich fantasy "
    "illustration. The foreground subjects ({foreground}) are painted in large, crisp, clearly visible "
    "square pixel blocks (the picture is about 220 blocks across), with painterly shading in many tones, "
    "dithered pixel texture in cloth, skin, stone, wood and water, small bright highlights on metal and "
    "flame, and a dark plum-brown pixel outline that sets them off from what lies behind. The background "
    "({background}) is a detailed painted fantasy vista in the same palette but softer, less pixelated and "
    "slightly out of focus, with haze between its layers. No black comic-book ink lines, no cross-hatching. "
    "Do not copy the references' characters or settings. {text} No border, no frame, no interface.")


def repaint(name, sid, words, redo, king=""):
    """One still of set `name`: 'hd2d' repaints the ink still's layout, 'free' paints from words alone."""
    dst = HERE / f"stills_{name}" / sid / "source.jpg"
    raw = HERE / "work" / ("restyle" if name == "hd2d" else f"restyle_{name}") / f"{sid}.png"
    raw.parent.mkdir(parents=True, exist_ok=True)
    if redo or not raw.exists():
        images = ["anchors/anchor_leader_hd_1.png", "anchors/anchor_leader_hd_2.png"]
        text = words.get("text", "No text.")
        if name == "hd2d":
            layout = raw.with_name(f"{sid}_layout.jpg")
            ink = Image.open(HERE / "stills" / sid / "source.jpg").convert("RGB")
            ink.resize((416, 234), Image.LANCZOS).filter(ImageFilter.GaussianBlur(1.6)) \
               .resize((1248, 702), Image.BICUBIC).save(layout, quality=90)
            images.append(str(layout))
            prompt = PROMPT.format(scene=words["scene"], foreground=words["foreground"],
                                   background=words["background"], text=text)
        else:
            prompt = PROMPT_FREE.format(shot=words["shot"].replace("{king}", king), accent=words["accent"],
                                        foreground=words["foreground"], background=words["background"], text=text)
        cmd = [sys.executable, "lib/imggen.py", "edit", "--tag", f"intro/restyle-{name}", "--model",
               "gemini-nano-banana-3", "--size", "2K", "--aspect", "16:9"]
        for image in images:
            cmd += ["--image", image]
        r = subprocess.run(cmd + ["--prompt", prompt, "--out", str(raw)], cwd=M7, capture_output=True, text=True)
        if r.returncode or not raw.exists():
            sys.exit(f"{sid}: model call failed: {(r.stdout or r.stderr)[-300:]}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    Image.open(raw).convert("RGB").save(dst, quality=93)
    return sid


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("stills", nargs="*", help="id prefixes; default: all")
    ap.add_argument("--set", default="hd2d", choices=["hd2d", "free"], help="which set to paint")
    ap.add_argument("--redo", action="store_true", help="ask the model again even if a picture exists")
    args = ap.parse_args()
    look = json.loads((HERE / f"{args.set}.json").read_text())
    words = look["stills"]
    todo = [sid for sid in words
            if (not args.stills or any(sid.startswith(w) for w in args.stills))
            and (args.redo or not (HERE / f"stills_{args.set}" / sid / "source.jpg").exists())]
    with ThreadPoolExecutor(4) as pool:
        for sid in pool.map(lambda s: repaint(args.set, s, words[s], args.redo, look.get("king", "")), todo):
            print("painted", sid)


if __name__ == "__main__":
    main()
