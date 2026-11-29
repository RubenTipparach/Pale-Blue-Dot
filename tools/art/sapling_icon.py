#!/usr/bin/env python3
"""The sapling's pack icon (`openspec/changes/tree-saplings` design 2):
`assets/items/goods/sapling.png`, 16 x 16.

A young tree with its root ball: a thin stem in the log icon's bark ramp,
four leaves in the fibre and log icons' greens lit from the upper left, and
a clod of earth at its foot, with the 1 px dark outline every inventory icon
keeps (CLAUDE.md: outlines belong to icons, never the world). Only colours
the existing goods icons already use, so no new colour enters the palette.
Deterministic: the same file on every run.

    python3 tools/art/sapling_icon.py            # write the icon
    python3 tools/art/sapling_icon.py --check    # fail if it differs
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "items" / "goods" / "sapling.png"

OUTLINE = (22, 22, 18)
# Greens, dark to light (fibre.png, log.png).
LEAF = [(5, 88, 45), (41, 117, 55), (85, 150, 66), (155, 182, 117)]
# Bark, dark to light (log.png).
BARK = [(65, 50, 44), (114, 82, 68), (171, 132, 101)]
# Earth (log.png's darks, fibre.png's rust).
EARTH = [(65, 50, 44), (141, 69, 38), (114, 82, 68)]


def leaf(px, cx, cy, rx, ry):
    """An oval leaf, its tones lit from the upper left."""
    for y in range(16):
        for x in range(16):
            u, v = (x - cx) / rx, (y - cy) / ry
            if u * u + v * v <= 1.0:
                lit = -(u + v)
                tone = 3 if lit > 0.9 else 2 if lit > 0.0 else 1 if lit > -0.9 else 0
                px[(x, y)] = LEAF[tone]


def draw():
    px = {}
    # The clod at the foot.
    for y in range(12, 15):
        for x in range(4, 12):
            if (y == 12 and x in (4, 11)) or (y == 14 and x in (4, 11)):
                continue
            px[(x, y)] = EARTH[2 if x + y < 19 else 1 if x + y < 22 else 0]
    # The stem, curving a little.
    for y, x in [(11, 8), (10, 8), (9, 7), (8, 7), (7, 7), (6, 8), (5, 8)]:
        px[(x, y)] = BARK[1]
        px[(x + 1, y)] = BARK[0]
    px[(7, 11)] = BARK[2]
    # The leaves: two low, two high, one at the tip.
    leaf(px, 4.5, 8.0, 2.6, 1.5)
    leaf(px, 11.0, 7.5, 2.6, 1.5)
    leaf(px, 5.5, 4.5, 2.2, 1.4)
    leaf(px, 10.5, 4.0, 2.2, 1.4)
    leaf(px, 8.5, 2.2, 1.4, 1.4)
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for (x, y), c in px.items():
        if 0 <= x < 16 and 0 <= y < 16:
            img.putpixel((x, y), c + (255,))
    # The 1 px outline round the whole shape.
    for y in range(16):
        for x in range(16):
            if (x, y) in px:
                continue
            if any((x + dx, y + dy) in px for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                img.putpixel((x, y), OUTLINE + (255,))
    return img


def main():
    img = draw()
    if "--check" in sys.argv:
        old = Image.open(OUT).convert("RGBA")
        if list(old.getdata()) != list(img.getdata()):
            sys.exit(f"{OUT} differs from the script")
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    img.save(OUT)
    print("wrote", OUT)


if __name__ == "__main__":
    main()
