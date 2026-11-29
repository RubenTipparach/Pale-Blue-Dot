#!/usr/bin/env python3
"""The new crops' and fruit trees' art (`openspec/changes/more-crops`
design 6).

Icons, 16 x 16 with the icons' 1 px outline, under `assets/items/goods/`:
seeds and produce of strawberry, potato, onion and tomato; orange and
lemon; the apple, orange and lemon saplings; baked potato and garden stew.

World sprites, no outline (they stand in the world), in the crops' own
palette: each crop's four stages, 32 x 32, under `assets/items/crops/`
(`<code>_<stage>.png`, as `farm::stage_sprite` names them), and the fruit
hanging on a planted tree, 16 x 16, under `assets/items/plants/`.

Deterministic.

    python3 tools/art/more_crops_art.py            # write them
    python3 tools/art/more_crops_art.py --check    # fail if any differs
"""

import math
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
GOODS = ROOT / "assets" / "items" / "goods"
CROPS = ROOT / "assets" / "items" / "crops"
PLANTS = ROOT / "assets" / "items" / "plants"

OUTLINE = (22, 22, 18)
GREEN = [(5, 88, 45), (41, 117, 55), (85, 150, 66), (155, 182, 117)]
BARK = [(65, 50, 44), (114, 82, 68), (171, 132, 101)]
EARTH = [(65, 50, 44), (141, 69, 38), (114, 82, 68)]
RED = [(132, 28, 29), (209, 45, 65), (250, 58, 100)]
TOMATO = [(166, 30, 31), (220, 60, 50), (250, 120, 90)]
ORANGE = [(197, 109, 37), (251, 144, 47), (250, 175, 92)]
LEMON = [(190, 160, 40), (235, 210, 70), (250, 240, 150)]
APPLE = [(166, 30, 31), (209, 45, 65), (250, 58, 100)]
POTATO = [(120, 85, 50), (171, 132, 101), (210, 180, 130)]
ONION = [(150, 90, 60), (205, 150, 100), (235, 205, 160)]
STEW = [(110, 60, 35), (160, 95, 50), (200, 140, 80)]
BOWL = [(65, 50, 44), (114, 82, 68), (171, 132, 101)]
SEED = [(114, 82, 68), (171, 132, 101), (210, 180, 120)]


def tone(u, v, n=3):
    lit = -(u + v)
    if n == 3:
        return 2 if lit > 0.6 else 1 if lit > -0.6 else 0
    return 3 if lit > 0.9 else 2 if lit > 0.0 else 1 if lit > -0.9 else 0


def blob(px, ramp, cx, cy, rx, ry, size=16):
    for y in range(size):
        for x in range(size):
            u, v = (x - cx) / rx, (y - cy) / ry
            if u * u + v * v <= 1.0:
                px[(x, y)] = ramp[tone(u, v, len(ramp))]


def leaf_tuft(px, cx, top, n=3):
    for k in range(n):
        x = cx - 1 + k
        for y in range(top, top + 3 - abs(k - 1)):
            px[(x, y)] = GREEN[2 if k == 1 else 1]


def seeds(ramp):
    def draw(px):
        for i, (x, y) in enumerate([(5, 6), (9, 5), (7, 9), (11, 9), (4, 11), (8, 12), (12, 12)]):
            px[(x, y)] = ramp[i % 3]
            px[(x + 1, y)] = ramp[(i + 1) % 3]
            px[(x, y + 1)] = ramp[(i + 2) % 3]
    return draw


def strawberry(px):
    for y in range(4, 14):
        half = max(0.5, 4.5 - (y - 6) * 0.55) if y >= 6 else 3.5 + (y - 4) * 0.5
        for x in range(16):
            u = (x - 7.5) / half
            if abs(u) <= 1.0:
                px[(x, y)] = RED[tone(u, (y - 8) / 5)]
    for x, y in [(6, 7), (9, 8), (7, 10), (5, 9), (10, 6), (8, 12)]:
        px[(x, y)] = (250, 230, 150)
    for x in range(5, 11):
        px[(x, 3)] = GREEN[1 + (x % 2)]
    px[(7, 2)] = GREEN[2]


def runners(px):
    for x in range(2, 14):
        px[(x, 10 + round(math.sin(x * 0.7)))] = GREEN[1]
    blob(px, GREEN, 4.5, 6.5, 2.2, 2.0)
    blob(px, GREEN, 11.0, 7.0, 2.4, 2.0)
    px[(7, 12)] = RED[1]


def potato(px):
    blob(px, POTATO, 7.5, 8.5, 6.0, 4.5)
    for x, y in [(5, 7), (9, 10), (10, 6)]:
        px[(x, y)] = POTATO[0]


def seed_potato(px):
    blob(px, POTATO, 7.5, 9.5, 5.0, 4.0)
    for x, y in [(6, 5), (9, 6)]:
        px[(x, y)] = GREEN[2]
        px[(x, y - 1)] = GREEN[3]


def onion(px):
    blob(px, ONION, 7.5, 9.5, 5.0, 4.5)
    for y in range(2, 6):
        px[(7, y)] = GREEN[1]
        px[(8, y)] = GREEN[2]
    for x in range(6, 10):
        px[(x, 14)] = BARK[2]


def onion_set(px):
    blob(px, ONION, 5.0, 10.0, 2.8, 2.6)
    blob(px, ONION, 11.0, 10.5, 2.8, 2.6)
    blob(px, ONION, 8.0, 6.0, 2.6, 2.4)


def tomato(px):
    blob(px, TOMATO, 7.5, 9.0, 6.0, 5.0)
    leaf_tuft(px, 8, 3)


def round_fruit(ramp, rx=5.5, ry=5.5):
    def draw(px):
        blob(px, ramp, 7.5, 9.0, rx, ry)
        px[(8, 3)] = BARK[1]
        px[(9, 3)] = GREEN[2]
        px[(10, 2)] = GREEN[3]
    return draw


def sapling_with(ramp):
    def draw(px):
        for y in range(12, 15):
            for x in range(4, 12):
                if y in (12, 14) and x in (4, 11):
                    continue
                px[(x, y)] = EARTH[2 if x + y < 19 else 1 if x + y < 22 else 0]
        for y, x in [(11, 8), (10, 8), (9, 7), (8, 7), (7, 7), (6, 8), (5, 8)]:
            px[(x, y)] = BARK[1]
            px[(x + 1, y)] = BARK[0]
        blob(px, GREEN, 8.0, 5.0, 5.0, 3.5)
        for x, y in [(5, 5), (10, 4), (8, 7)]:
            px[(x, y)] = ramp[2]
            px[(x + 1, y)] = ramp[1]
    return draw


def baked_potato(px):
    blob(px, POTATO, 7.5, 9.0, 6.5, 4.0)
    for x in range(5, 11):
        px[(x, 8)] = (240, 225, 170)
    px[(7, 7)] = (250, 240, 200)


def garden_stew(px):
    for y in range(8, 14):
        for x in range(2, 14):
            u = (x - 7.5) / 6.0
            if u * u + ((y - 8) / 6.0) ** 2 <= 1.0:
                px[(x, y)] = BOWL[tone(u, (y - 10) / 3)]
    for x in range(3, 13):
        px[(x, 8)] = STEW[1]
    for x, c in [(4, TOMATO[1]), (6, POTATO[2]), (8, GREEN[2]), (10, ONION[2]), (11, TOMATO[2])]:
        px[(x, 7)] = c


ICONS = {
    "strawberry-runners": runners,
    "strawberry": strawberry,
    "seed-potato": seed_potato,
    "potato": potato,
    "onion-set": onion_set,
    "onion": onion,
    "tomato-seed": seeds([(200, 170, 90), (230, 205, 120), (170, 140, 70)]),
    "tomato": tomato,
    "orange": round_fruit(ORANGE),
    "lemon": round_fruit(LEMON, 6.0, 4.5),
    "apple-sapling": sapling_with(APPLE),
    "orange-sapling": sapling_with(ORANGE),
    "lemon-sapling": sapling_with(LEMON),
    "baked-potato": baked_potato,
    "garden-stew": garden_stew,
}


def to_image(px, size, outline):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    for (x, y), c in px.items():
        if 0 <= x < size and 0 <= y < size:
            img.putpixel((x, y), c + (255,))
    if outline:
        for y in range(size):
            for x in range(size):
                if (x, y) in px:
                    continue
                if any((x + dx, y + dy) in px for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                    img.putpixel((x, y), OUTLINE + (255,))
    return img


# ---- the crops' stages, 32 x 32, no outline ----

def leaves(px, cx, base, height, spread, ramp=GREEN):
    for k in range(-spread, spread + 1):
        lean = k * 1.6
        h = height - abs(k) * 2
        for j in range(max(h, 2)):
            x = round(cx + lean * j / max(h, 1) * 2)
            px[(x, base - j)] = ramp[3 if j > h - 2 else 2 if j > h / 2 else 1]


def mound(px):
    for x in range(8, 24):
        for y in range(28, 32):
            if abs(x - 15.5) < 8 - (y - 28):
                px[(x, y)] = EARTH[2 if y == 28 else 1]


def stage_sprite(fruit, kind):
    """Stage 0 a sown mound, 1 a sprout, 2 a leafy plant, 3 ripe."""
    def at(stage):
        px = {}
        mound(px)
        if stage == 0:
            return px
        height = [0, 6, 12, 15][stage]
        spread = [0, 1, 3, 4][stage]
        leaves(px, 15.5, 28, height, spread)
        if stage == 3:
            if kind == "berry":
                for x, y in [(10, 24), (21, 23), (14, 22), (18, 25)]:
                    blob(px, fruit, x, y, 1.6, 1.8, 32)
            elif kind == "vine":
                for x, y in [(11, 18), (20, 16), (15, 21), (19, 22)]:
                    blob(px, fruit, x, y, 2.2, 2.2, 32)
            else:  # a root showing at the soil
                for x in (11, 16, 21):
                    blob(px, fruit, x, 28.5, 2.6, 1.8, 32)
        return px
    return at


STAGES = {
    "strawberry": stage_sprite(RED, "berry"),
    "potato": stage_sprite(POTATO, "root"),
    "onion": stage_sprite(ONION, "root"),
    "tomato": stage_sprite(TOMATO, "vine"),
}


def outputs():
    for code, draw in ICONS.items():
        px = {}
        draw(px)
        yield GOODS / f"{code}.png", to_image(px, 16, True)
    for code, at in STAGES.items():
        for stage in range(4):
            yield CROPS / f"{code}_{stage}.png", to_image(at(stage), 32, False)
    for code, ramp in [("apple", APPLE), ("orange", ORANGE), ("lemon", LEMON)]:
        px = {}
        blob(px, ramp, 7.5, 8.5, 5.5, 5.5)
        px[(8, 2)] = BARK[1]
        yield PLANTS / f"fruit-{code}.png", to_image(px, 16, False)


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
    if bad:
        sys.exit(1)
    if not check:
        print("wrote the more-crops art")


if __name__ == "__main__":
    main()
