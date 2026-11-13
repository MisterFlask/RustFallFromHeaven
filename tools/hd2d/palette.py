"""The land's palette of a shot in docs/HD2D.md §6's columns: brightness, saturation, the share of
pixels over 0.6 saturation, foliage saturation / value, the near-black share (medians; saturation
and value as HSV). Measure the map area only: --crop takes fractions of the image (x0,y0,x1,y1),
cut to leave out the interface's panels and the void past the map's edge.

  python tools/hd2d/palette.py SHOT.png [--crop 0.05,0.1,0.8,0.65] [SHOT2.png ...]

Brightness is the median value; foliage is the pixels whose hue lies between yellow-green and
cyan (60-180 degrees) with saturation over 0.2; near-black is value under 0.12. The look
target (docs/art/hd2d-reference.png, --crop 0.2,0.06,0.94,0.8) gives the table's first row.
Pillow and numpy (ComfyUI's bundled Python has both).
"""
import argparse

import numpy as np
from PIL import Image


def measure(path, crop):
    im = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32) / 255.0
    h, w, _ = im.shape
    x0, y0, x1, y1 = crop
    im = im[int(y0 * h):int(y1 * h), int(x0 * w):int(x1 * w)].reshape(-1, 3)
    mx, mn = im.max(1), im.min(1)
    v = mx
    s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0.0)
    r, g, b = im[:, 0], im[:, 1], im[:, 2]
    d = np.maximum(mx - mn, 1e-6)
    hue = np.select([mx == r, mx == g], [((g - b) / d) % 6, (b - r) / d + 2], (r - g) / d + 4) * 60.0
    leaf = (hue >= 60) & (hue <= 180) & (s > 0.2)
    return {
        "brightness": float(np.median(v)),
        "saturation": float(np.median(s)),
        "over 0.6": float((s > 0.6).mean()),
        "foliage s": float(np.median(s[leaf])) if leaf.any() else 0.0,
        "foliage v": float(np.median(v[leaf])) if leaf.any() else 0.0,
        "near-black": float((v < 0.12).mean()),
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("shots", nargs="+")
    ap.add_argument("--crop", default="0,0,1,1")
    a = ap.parse_args()
    crop = [float(c) for c in a.crop.split(",")]
    print("| | brightness | saturation | pixels over 0.6 saturation | foliage saturation / value | near-black |")
    for p in a.shots:
        m = measure(p, crop)
        print(f"| {p} | {m['brightness']:.2f} | {m['saturation']:.2f} | {m['over 0.6']:.0%} | "
              f"{m['foliage s']:.2f} / {m['foliage v']:.2f} | {m['near-black']:.0%} |")


if __name__ == "__main__":
    main()
