#!/usr/bin/env python3
"""The regrown plants' pack icons and world sprites
(`openspec/changes/regrow-everything` design 1 and 4).

Icons, 16 x 16, under `assets/items/goods/`: a sapling per tree species (the
sapling icon's stem and clod, leaves in the species' own greens and shape),
a cactus cutting, a fern frond and a pinch of grass seed. Each keeps the
1 px dark outline every inventory icon has.

World sprites, 32 x 32, under `assets/items/plants/`: a fern clump and a
grass tuft cover, drawn on the planted plants' crossed cards. No outline:
they stand in the world (CLAUDE.md, no outlines in the world), in the
ground's own greens.

Only colours the goods icons and tile sets already use. Deterministic.

    python3 tools/art/regrow_icons.py            # write them
    python3 tools/art/regrow_icons.py --check    # fail if any differs
"""

import math
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
GOODS = ROOT / "assets" / "items" / "goods"
PLANTS = ROOT / "assets" / "items" / "plants"

OUTLINE = (22, 22, 18)
BARK = [(65, 50, 44), (114, 82, 68), (171, 132, 101)]
EARTH = [(65, 50, 44), (141, 69, 38), (114, 82, 68)]
GREEN = [(5, 88, 45), (41, 117, 55), (85, 150, 66), (155, 182, 117)]
JUNGLE = [(5, 70, 40), (20, 105, 50), (60, 140, 60), (120, 175, 90)]
OLIVE = [(62, 58, 26), (122, 116, 50), (183, 169, 90), (210, 196, 120)]
NEEDLE = [(20, 60, 45), (35, 85, 60), (60, 115, 75), (100, 150, 100)]
SWAMP = [(40, 80, 40), (70, 110, 50), (110, 145, 70), (160, 180, 110)]
BIRCH = [(60, 110, 40), (95, 145, 55), (140, 180, 80), (190, 210, 120)]
CACTUS = [(28, 72, 40), (45, 105, 55), (85, 140, 70), (140, 175, 100)]
SEED = [(114, 82, 68), (171, 132, 101), (210, 180, 120)]


def lit_tone(u, v):
    lit = -(u + v)
    return 3 if lit > 0.9 else 2 if lit > 0.0 else 1 if lit > -0.9 else 0


def oval(px, ramp, cx, cy, rx, ry, size=16):
    for y in range(size):
        for x in range(size):
            u, v = (x - cx) / rx, (y - cy) / ry
            if u * u + v * v <= 1.0:
                px[(x, y)] = ramp[lit_tone(u, v)]


def clod_and_stem(px):
    for y in range(12, 15):
        for x in range(4, 12):
            if (y in (12, 14)) and x in (4, 11):
                continue
            px[(x, y)] = EARTH[2 if x + y < 19 else 1 if x + y < 22 else 0]
    for y, x in [(11, 8), (10, 8), (9, 7), (8, 7), (7, 7), (6, 8), (5, 8)]:
        px[(x, y)] = BARK[1]
        px[(x + 1, y)] = BARK[0]


def leafy(ramp, broad=1.0):
    def draw(px):
        clod_and_stem(px)
        for cx, cy, rx, ry in [(4.5, 8.0, 2.6, 1.5), (11.0, 7.5, 2.6, 1.5),
                               (5.5, 4.5, 2.2, 1.4), (10.5, 4.0, 2.2, 1.4),
                               (8.5, 2.2, 1.4, 1.4)]:
            oval(px, ramp, cx, cy, rx * broad, ry * broad)
    return draw


def pine(px):
    clod_and_stem(px)
    for row, half in [(2, 1), (3, 1), (4, 2), (5, 2), (6, 3), (7, 3), (8, 4), (9, 4), (10, 2)]:
        for x in range(8 - half, 9 + half):
            u = (x - 8.5) / (half + 0.5)
            px[(x, row)] = NEEDLE[lit_tone(u, (row - 6) / 4)]


def palm(px):
    clod_and_stem(px)
    for ang in (-2.6, -2.0, -1.2, -0.5, 0.2):
        for k in range(1, 6):
            x = round(8.5 + math.cos(ang) * k)
            y = round(4 + math.sin(ang) * k * 0.6 + k * k * 0.12)
            px[(x, y)] = JUNGLE[3 if k < 3 else 2 if k < 5 else 1]


def acacia(px):
    clod_and_stem(px)
    oval(px, OLIVE, 8.5, 3.5, 6.0, 1.8)


def willow(px):
    clod_and_stem(px)
    oval(px, SWAMP, 8.5, 3.5, 4.5, 2.0)
    for x in (4, 6, 11, 13):
        for y in range(4, 9 + (x % 3)):
            px[(x, y)] = SWAMP[1 if y > 6 else 2]


def cactus(px):
    for y in range(12, 15):
        for x in range(5, 11):
            px[(x, y)] = EARTH[2 if x + y < 19 else 0]
    for y in range(2, 12):
        for x in range(6, 10):
            px[(x, y)] = CACTUS[3 if x == 6 else 2 if x == 7 else 1 if x == 8 else 0]
    for y in range(5, 9):
        px[(4, y)] = CACTUS[2]
        px[(11, y - 1)] = CACTUS[1]
    px[(5, 8)] = CACTUS[1]
    px[(10, 7)] = CACTUS[1]


def frond(px, ramp=JUNGLE, size=16, x0=8.0, y0=14.0, length=12.0, lean=-0.35):
    for k in range(int(length)):
        t = k / length
        x = x0 + lean * k
        y = y0 - k
        px[(round(x), round(y))] = BARK[1] if size == 16 else ramp[0]
        reach = 4.0 * math.sin(math.pi * min(1.0, t * 1.1)) * (size / 16)
        for s in (-1, 1):
            for j in range(1, int(reach) + 1):
                px[(round(x + s * j), round(y - j * 0.4))] = ramp[3 if j == 1 else 2 if s < 0 else 1]


def fern_icon(px):
    frond(px)


def grass_seed(px):
    for i, (x, y) in enumerate([(5, 9), (7, 8), (9, 9), (11, 8), (6, 11), (8, 10), (10, 11), (8, 12), (6, 7), (10, 6)]):
        px[(x, y)] = SEED[i % 3]
        px[(x + 1, y)] = SEED[(i + 1) % 3]
    for y in range(2, 8):
        px[(8, y)] = GREEN[2]
    px[(7, 3)] = GREEN[3]
    px[(9, 4)] = GREEN[1]


ICONS = {
    "oak-sapling": leafy(GREEN, 1.1),
    "birch-sapling": leafy(BIRCH, 0.85),
    "kapok-sapling": leafy(JUNGLE, 1.2),
    "palm-sapling": palm,
    "acacia-sapling": acacia,
    "pine-sapling": pine,
    "willow-sapling": willow,
    "cactus-cutting": cactus,
    "fern-frond": fern_icon,
    "grass-seed": grass_seed,
}


def icon(draw):
    px = {}
    draw(px)
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for (x, y), c in px.items():
        if 0 <= x < 16 and 0 <= y < 16:
            img.putpixel((x, y), c + (255,))
    for y in range(16):
        for x in range(16):
            if (x, y) in px:
                continue
            if any((x + dx, y + dy) in px for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                img.putpixel((x, y), OUTLINE + (255,))
    return img


def sprite(draw):
    px = {}
    draw(px)
    img = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    for (x, y), c in px.items():
        if 0 <= x < 32 and 0 <= y < 32:
            img.putpixel((x, y), c + (255,))
    return img


def fern_clump(px):
    for x0, lean, length in [(16.0, -0.45, 26), (14.0, -0.8, 20), (18.0, 0.5, 24), (16.0, 0.1, 28), (20.0, 0.9, 18)]:
        frond(px, GREEN, 32, x0, 31.0, length, lean)


def grass_cover(px):
    for i in range(14):
        x0 = 2 + i * 2.1
        h = 10 + (i * 7) % 13
        lean = ((i * 5) % 7 - 3) * 0.12
        for k in range(h):
            x = round(x0 + lean * k)
            px[(x, 31 - k)] = GREEN[3 if k > h - 3 else 2 if k > h / 2 else 1]


SPRITES = {"fern": fern_clump, "grass": grass_cover}


def outputs():
    for code, draw in ICONS.items():
        yield GOODS / f"{code}.png", icon(draw)
    for code, draw in SPRITES.items():
        yield PLANTS / f"{code}.png", sprite(draw)


def main():
    check = "--check" in sys.argv
    bad = False
    for path, img in outputs():
        if check:
            old = Image.open(path).convert("RGBA")
            if list(old.getdata()) != list(img.getdata()):
                print(path, "differs from the script")
                bad = True
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        img.save(path)
        print("wrote", path)
    if bad:
        sys.exit(1)


if __name__ == "__main__":
    main()
