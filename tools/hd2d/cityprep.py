"""A painted settlement on a plain white background -> a city card of the HD-2D map (docs/HD2D.md
5c): cut out, brought to 248 pixels across (or 252 high), its edge freed of the background's white.

  python tools/hd2d/cityprep.py SRC NAME [SRC NAME ...]     then: python tools/hd2d/art.py index

The Khazad's six are tools/hd2d/city-src/khazad_paint_*.webp. Needs Pillow and numpy.
"""
import sys

import numpy as np
from PIL import Image, ImageFilter

from art import ART, cutout

WIDTH, HEIGHT = 248, 252


def card(src):
    rgb = np.asarray(Image.open(src).convert("RGB"))
    solid = cutout(rgb, 236)
    # The rim holds a blend with the white: take it off, and lend the pixels left outside the
    # cut their nearest inside colour, so that scaling down brings no white back.
    mask = Image.fromarray((solid * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.MinFilter(3))
    a = np.asarray(mask) > 127
    c = rgb.astype(np.float32) * a[..., None]
    n = a.astype(np.float32)
    for _ in range(8):
        empty = n == 0
        near, count = np.zeros_like(c), np.zeros_like(n)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            near += np.roll(c, step, axis)
            count += np.roll(n, step, axis)
        fill = empty & (count > 0)
        c[fill] = near[fill] / count[fill][:, None]
        n[fill] = 1
    ys, xs = np.nonzero(a)
    box = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
    k = min(WIDTH / (box[2] - box[0]), HEIGHT / (box[3] - box[1]))
    size = (round((box[2] - box[0]) * k), round((box[3] - box[1]) * k))
    colour = Image.fromarray(c.clip(0, 255).astype(np.uint8)).crop(box).resize(size, Image.LANCZOS)
    colour = colour.filter(ImageFilter.UnsharpMask(0.7, 70, 0))
    alpha = Image.fromarray((a * 255).astype(np.uint8)).crop(box).resize(size, Image.BOX)
    colour.putalpha(alpha.point(lambda v: 0 if v < 24 else v))
    return colour


if __name__ == "__main__":
    args = sys.argv[1:]
    if not args or len(args) % 2:
        sys.exit(__doc__)
    for src, name in zip(args[::2], args[1::2]):
        im = card(src)
        im.save(ART / f"{name}.png", optimize=True)
        print(name, im.size)
