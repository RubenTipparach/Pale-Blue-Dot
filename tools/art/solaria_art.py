#!/usr/bin/env python3
"""Solaria's settlement textures (`intro-cutscene` design 23y, Solaria's
settlements): 32 px tiles in assets/textures/settlement, sampled nearest,
with their rows in its manifest.ron.

- solaria_hedge: a planter's clipped greenery, Solaria's vibrant
  yellow-green, leaf clumps lit from the top left over a dark core, a few
  pale flower specks; it rings the garden towers' terraces.
- glasshouse: a glass dome's glazing: pale clear glass (mostly see-through)
  in iron glazing bars every 16 texels with a thinner bar between, and a
  glint down one pane; the dome's ribs are this texture's bars, never
  modelled.

    python3 tools/art/solaria_art.py            # write them
    python3 tools/art/solaria_art.py --check    # fail if any differs
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "textures" / "settlement"
M32 = 0xFFFFFFFF

# Solaria's yellow-green ramp, dark to light, and a pale blossom.
HEDGE = [(38, 66, 22), (66, 104, 30), (108, 150, 40), (156, 196, 56), (206, 230, 98)]
BLOSSOM = (240, 236, 200)
IRON = (58, 64, 66, 255)
IRON_LIT = (104, 112, 112, 255)
GLASS = (196, 232, 226, 70)
GLINT = (236, 250, 246, 150)


def h(x, y, s=0):
    v = (x * 374761393 + y * 668265263 + s * 2246822519) & M32
    v = ((v ^ (v >> 13)) * 1274126177) & M32
    return ((v ^ (v >> 16)) & M32) / 4294967296.0


def hedge(x, y):
    # Leaf clumps: each 8 px cell a lit dome of leaves, offset row by row so
    # the clumps interlock; the light from the top left.
    # The nearest of the clumps round it, each nudged off the grid, so the
    # leaves read as a mass rather than tiles.
    best = None
    for gx in range(-1, 2):
        for gy in range(-1, 2):
            i, j = x // 8 + gx, (y + (4 if (x // 8 + gx) % 2 else 0)) // 8 + gy
            ox = i * 8 + 3.5 + (h(i % 4, j % 4, 5) - 0.5) * 4.0
            oy = j * 8 + 3.5 - (4 if i % 2 else 0) + (h(i % 4, j % 4, 9) - 0.5) * 4.0
            cx, cy = x - ox, y - oy
            d = (cx * cx + cy * cy) ** 0.5
            if best is None or d < best[0]:
                best = (d, cx, cy)
    d, cx, cy = best
    light = 2.7 - d * 0.42 - (cx + cy) * 0.16 + (h(x, y, 3) - 0.5) * 1.3
    k = max(0, min(4, int(light)))
    if h(x, y, 17) > 0.975 and k >= 2:
        return BLOSSOM + (255,)
    return HEDGE[k] + (255,)


def glasshouse(x, y):
    if x % 16 == 0 or y % 16 == 0:
        return IRON_LIT if (x % 16 == 0 and y % 16 == 1) else IRON
    if x % 16 == 8 and y % 4 != 2:
        return IRON
    if (x - y) % 32 in (6, 7) and 3 < x % 16 < 13:
        return GLINT
    return GLASS


TILES = {"solaria_hedge": hedge, "glasshouse": glasshouse}


def draw(fn):
    im = Image.new("RGBA", (32, 32))
    im.putdata([tuple(fn(x, y)) for y in range(32) for x in range(32)])
    return im


def main():
    check = "--check" in sys.argv
    bad = []
    for name, fn in TILES.items():
        im = draw(fn)
        path = OUT / f"{name}.png"
        if check:
            if not path.exists() or list(Image.open(path).convert("RGBA").getdata()) != list(im.getdata()):
                bad.append(str(path.relative_to(ROOT)))
        else:
            im.save(path)
    if bad:
        print("differs:", ", ".join(bad))
        sys.exit(1)
    print("ok" if check else f"wrote {len(TILES)} tiles to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
