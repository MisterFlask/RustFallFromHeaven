#!/usr/bin/env python3
"""A video that shows the peel: each still is built up plane by plane, then moved.

  python3 media/intro/demo.py                 # every still -> out/peel_demo.mp4 (1280x720)
  python3 media/intro/demo.py 05 --width 960  # some stills, another size
  python3 media/intro/demo.py --set hd2d --moves-only   # the HD-2D set, camera moves only

For each still: the background with every layer painted out, then the layers added one at a time
from the farthest to the nearest, then the camera move of layers.json. A caption names each stage.
"""
import argparse, subprocess, sys
from PIL import Image, ImageDraw, ImageFont
import render
from render import HERE, build_stack, camera_at, fit_planes, frame, load_spec, pick

HOLD, FADE = 0.9, 0.35      # seconds each stage of the build-up is shown, and its fade-in


def caption(img, text):
    w, h = img.size
    font = ImageFont.load_default(size=h // 26)
    draw = ImageDraw.Draw(img, "RGBA")
    box = draw.textbbox((0, 0), text, font=font)
    pad, x, y = h // 60, h // 30, h - h // 30 - (box[3] - box[1]) - h // 30
    draw.rectangle((x - pad, y - pad, x + box[2] + pad, y + box[3] + pad), fill=(0, 0, 0, 170))
    draw.text((x, y), text, font=font, fill=(235, 225, 200, 255))
    return img


def frames_of(still, out, fps, buildup):
    planes, look = fit_planes(build_stack(still), out), render.load_look()
    title = still["id"].split("_", 1)[1].replace("_", " ")
    # the build-up is seen through the move's first camera; the triptych, whose move starts on one
    # panel, is built up in full view
    cam = {"focus": [.5, .5], "at": [.5, .5], "zoom": 1.0, "truck": [0, 0], "spot": [0, 0, 1, 1], "dim": 0.0} \
        if still.get("overscan") else camera_at(still["camera"], 0.0)
    names = [n for n, _, _, _ in planes if "." not in n]            # far to near
    shown = {n: 0.0 for n in names}
    for i, name in enumerate(names if buildup else []):
        label = f"{title}: background, layers painted out" if i == 0 else f"{title}: + {name.replace('_', ' ')}"
        for j in range(int(HOLD * fps)):
            shown[name] = 1.0 if i == 0 else min(1.0, (j + 1) / (FADE * fps))
            yield caption(frame(still, planes, 0.0, out, cam=cam, opacity=shown, look=look), label)
    n = int(round(still["seconds"] * fps))
    for j in range(n):
        yield caption(frame(still, planes, j / (n - 1), out, look=look), f"{title}: camera move" if buildup else title)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("stills", nargs="*", help="id prefixes; default: all")
    ap.add_argument("--width", type=int, default=1280)
    ap.add_argument("--set", default="ink", choices=render.SETS, help="which set of stills")
    ap.add_argument("--moves-only", action="store_true", help="skip the plane-by-plane build-up")
    args = ap.parse_args()
    render.use_set(args.set)
    spec = load_spec()
    out = (args.width, args.width * spec["output"]["height"] // spec["output"]["width"])
    fps = spec["output"]["fps"]
    (HERE / "out").mkdir(exist_ok=True)
    stem = ("moves" if args.moves_only else "peel_demo") + ("" if args.set == "ink" else f"_{args.set}")
    path = HERE / "out" / f"{stem}.mp4"
    enc = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{out[0]}x{out[1]}",
         "-r", str(fps), "-i", "-", "-c:v", "libx264", "-crf", "24", "-pix_fmt", "yuv420p",
         "-movflags", "+faststart", str(path)], stdin=subprocess.PIPE)
    for still in pick(spec, args.stills):
        for img in frames_of(still, out, fps, not args.moves_only):
            enc.stdin.write(img.tobytes())
        print("done", still["id"], flush=True)
    enc.stdin.close()
    if enc.wait():
        sys.exit("ffmpeg failed")
    print("wrote", path)


if __name__ == "__main__":
    main()
