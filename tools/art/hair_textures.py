#!/usr/bin/env python3
"""Draw the hairstyles' texture, assets/textures/settlement/hair.png
(`player-character` design 10, M40 version 5's `hair-kit.js`).

A strip of three 16 x 16 tiles, side by side, each seamless both ways, in
grey to be tinted by the hair's colour and sampled nearest:

    0 strands  strands running down v, each column its own shade, a few
               lighter and darker runs
    1 curls    little rings, a dark centre and a lit rim, on a mid ground
    2 plait    a braid's plaits: diagonal lobes down v, a dark seam between

The same tiles the mockup draws (its `tex(...)`, seed 7, Park-Miller). The
townsfolk's figure is coloured by swatches today, not sampled textures, so
the game lays these tiles as their shades per cell of the shell (the hair's
colour and its 0.84 or 0.78 shade, `figure/hair.rs`); a figure with UVs
samples this file. No outline, no harsh contrast.

    python3 tools/art/hair_textures.py            # write the PNG
    python3 tools/art/hair_textures.py --check    # fail if it differs
"""

import math
import sys
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "assets" / "textures" / "settlement" / "hair.png"
T = 16


class Rnd:
    """The mockup's `rnd`: Park-Miller from seed 7."""

    def __init__(self):
        self.s = 7

    def __call__(self):
        self.s = (self.s * 16807) % 2147483647
        return self.s / 2147483647


def tile(draw):
    px = {}

    def put(x, y, v):
        px[x % T, y % T] = max(0, min(255, round(v * 255)))

    draw(put, Rnd())
    return px


def strands(put, rnd):
    col = [0.78 + rnd() * 0.16 for _ in range(T)]
    for x in range(T):
        for y in range(T):
            put(x, y, col[x] + (rnd() - 0.5) * 0.05)
    for _ in range(9):
        x, y0 = int(rnd() * 16), int(rnd() * 16)
        length = 3 + int(rnd() * 6)
        v = 0.7 if rnd() < 0.5 else 0.96
        for y in range(length):
            put(x, y0 + y, v)


def curls(put, rnd):
    for x in range(T):
        for y in range(T):
            put(x, y, 0.72 + (rnd() - 0.5) * 0.06)
    for cx, cy in [(2, 2), (7, 1), (12, 3), (4, 7), (10, 8), (15, 9), (1, 12), (6, 13), (12, 14)]:
        for dy in range(-2, 3):
            for dx in range(-2, 3):
                d = math.hypot(dx, dy)
                if d < 0.8:
                    put(cx + dx, cy + dy, 0.56)
                elif d < 2.1:
                    put(cx + dx, cy + dy, 0.98 if dy < 0 else 0.82)


def plait(put, rnd):
    for x in range(T):
        for y in range(T):
            a = ((y + (x if x < 8 else 15 - x) * 0.6) % 8) / 8
            v = 0.55 if a < 0.12 else 0.8 + 0.16 * math.sin(a * math.pi)
            put(x, y, v + (rnd() - 0.5) * 0.05)


def image():
    img = Image.new("RGBA", (T * 3, T))
    for k, draw in enumerate((strands, curls, plait)):
        for (x, y), v in tile(draw).items():
            img.putpixel((k * T + x, y), (v, v, v, 255))
    return img


def main():
    img = image()
    if "--check" in sys.argv:
        old = Image.open(OUT).convert("RGBA")
        if list(old.getdata()) != list(img.getdata()):
            sys.exit(f"{OUT} differs from what this script draws")
        return
    img.save(OUT)
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
