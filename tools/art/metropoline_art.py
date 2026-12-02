#!/usr/bin/env python3
"""Metropoline's high-tech city textures for M41's METROPOLINE tab
(`intro-cutscene` design 24): 32 px tiles, sampled nearest, in one palette
drawn for a world under a hazy brown sky. Bronze and umber metal, smoked
bronze glass, warm amber light and a little cool teal. Every lit face has a
matching `_glow` tile, its emissive map at night (black where unlit).

One tile is one storey: 3 m high and 3 m across (repeat_m 3), so a window
bay is 0.75 m and the slab band sits on the storey line, the game's 1 m
layers three to a storey.

- metro_glass: a tower's curtain wall: smoked bronze glass in 0.75 m bays,
  bronze mullions, a slab band; most bays lit at night;
- metro_fin: a tower's spine and corners: vertical bronze fins with a light
  channel down the middle;
- metro_terrace: an arcology's stepped face: a planter lip with leaves at
  the top, a glass rail, recessed lit flats behind;
- metro_hab: the mid-rise hab blocks that fill the city: umber panels with
  a grid of small windows;
- metro_podium: the street storey: shopfront glass and a sign band;
- metro_deck: skyway decks, roofs and plazas: bronze-grey plates with
  seams and studs;
- metro_tube: a skyway's side: a band of glass with a lit strip under it;
- metro_street: the street: dark paving plates with amber lane studs;
- metro_roof: roof plant: umber gravel, a grille and a hatch;
- metro_crown: a tower's crown: bronze louvres over a band of light.

    python3 tools/art/metropoline_art.py            # write them
    python3 tools/art/metropoline_art.py --check    # fail if any differs
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "mockups" / "intro-cutscene" / "game"
M32 = 0xFFFFFFFF


def h(x, y, s=0):
    v = (x * 374761393 + y * 668265263 + s * 2246822519) & M32
    v = ((v ^ (v >> 13)) * 1274126177) & M32
    return ((v ^ (v >> 16)) & M32) / 4294967296.0


def mul(c, v):
    return tuple(max(0, min(255, int(round(a * v)))) for a in c)


# The palette: one ramp each, picked to sit under a brown sky.
GLASS = (46, 40, 38)       # smoked bronze glass
GLASS_HI = (96, 78, 62)    # its sky reflection
BRONZE = (150, 108, 66)    # mullions, fins, trim
BRONZE_DK = (92, 64, 42)
UMBER = (122, 106, 90)     # panels, slabs, concrete
UMBER_DK = (70, 60, 52)
PLATE = (88, 82, 76)       # decks and paving
LEAF = (70, 96, 52)
LEAF_DK = (44, 64, 38)
AMBER = (255, 190, 104)    # lit windows, lamps
PALE = (255, 230, 186)
TEAL = (112, 222, 206)
BLACK = (0, 0, 0)


def lit_colour(k, x, y):
    # a lit window's colour: mostly amber, some pale, a few teal; a little grain
    r = h(k, 7, 61)
    c = TEAL if r < 0.08 else PALE if r < 0.35 else AMBER
    return mul(c, 0.82 + 0.18 * h(x, y, 62))


def glass(x, y, glow=False):
    # slab band y 28..31, mullion every 8 texels, glass y 0..27
    bay = x // 8
    if y >= 28:
        return BLACK if glow else mul(UMBER, 0.75 if y == 28 else 0.95)
    if x % 8 == 0:
        return BLACK if glow else mul(BRONZE, 0.9 if y % 4 else 1.05)
    lit = h(bay, 3, 63) > 0.3
    if glow:
        if not lit:
            return BLACK
        # blinds drawn in a few: the top third dim
        dim = 0.55 if h(bay, 5, 64) < 0.25 and y < 9 else 1.0
        return mul(lit_colour(bay, x, y), dim)
    sheen = 1.0 + (0.5 if (x % 8 + y) % 13 < 2 and y < 20 else 0)
    base = GLASS_HI if y < 4 else GLASS
    return mul(base, (0.92 + 0.14 * h(x, y, 65)) * sheen)


def fin(x, y, glow=False):
    if 14 <= x <= 17:
        if glow:
            return mul(PALE if x in (15, 16) else AMBER, 0.95 if y % 8 else 0.7)
        return mul(BRONZE_DK, 0.7)
    if glow:
        return BLACK
    f = x % 7
    v = 1.18 if f == 0 else 0.72 if f == 6 else 0.96 + 0.06 * h(x, y >> 2, 66)
    return mul(BRONZE, v)


def terrace(x, y, glow=False):
    # planter lip y 0..5 with leaves, a glass rail y 6..8, recessed flats y 9..27, slab 28..31
    if y <= 5:
        if glow:
            return BLACK
        if y == 5:
            return mul(UMBER, 0.8)
        leafy = h(x, y, 67) > 0.25 + 0.1 * y
        return mul(LEAF if h(x, y, 68) > 0.4 else LEAF_DK, 0.9 + 0.2 * h(x, y, 69)) if leafy else mul(UMBER, 0.9)
    if y <= 8:
        if glow:
            return mul(AMBER, 0.6) if y == 8 else BLACK
        return mul(GLASS_HI, 1.2 if y == 6 else 1.0)
    if y >= 28:
        return BLACK if glow else mul(UMBER, 0.78 if y == 28 else 0.98)
    bay = x // 16
    if x % 16 in (0, 1):
        return BLACK if glow else mul(UMBER_DK, 1.0)
    lit = h(bay, 9, 70) > 0.25
    if glow:
        return lit_colour(bay + 40, x, y) if lit and 11 <= y <= 25 and x % 16 not in (2, 15) else BLACK
    return mul(GLASS, 0.85 + 0.1 * h(x, y, 71))


def hab(x, y, glow=False):
    # four windows across a storey, 4x10 texels each, in umber panels
    wx, wy = x % 8, y
    win = 2 <= wx <= 5 and 6 <= wy <= 17
    k = x // 8
    if win:
        lit = h(k, 11, 72) > 0.4
        if glow:
            return lit_colour(k + 80, x, y) if lit else BLACK
        return mul(GLASS, 0.9 + 0.1 * h(x, y, 73))
    if glow:
        return BLACK
    if y >= 29:
        return mul(UMBER_DK, 1.1)
    seam = x % 16 == 0
    return mul(UMBER, 0.78 if seam else 0.9 + 0.1 * h(x >> 1, y >> 1, 74))


def podium(x, y, glow=False):
    # a sign band y 0..7, shopfront glass y 8..27, a kerb y 28..31
    if y <= 7:
        sign = 2 <= y <= 5 and 3 <= x <= 28 and h(x // 4, 1, 75) > 0.3
        if glow:
            return (TEAL if h(0, 0, 76) > 0.5 else AMBER) if sign and x // 13 == 0 else (mul(AMBER, 0.9) if sign else BLACK)
        return mul(BRONZE, 0.6) if sign else mul(BRONZE_DK, 0.95)
    if y >= 28:
        return BLACK if glow else mul(UMBER, 0.85)
    if x % 16 == 0:
        return BLACK if glow else mul(BRONZE, 0.9)
    if glow:
        return mul(PALE if y > 14 else AMBER, 0.75 + 0.2 * h(x, y, 77))
    return mul(GLASS_HI, 0.8 + 0.15 * h(x, y, 78))


def deck(x, y):
    seam = x % 16 == 0 or y % 16 == 0
    stud = x % 16 in (3, 12) and y % 16 in (3, 12)
    if stud:
        return mul(BRONZE, 0.95)
    return mul(PLATE, 0.7 if seam else 0.92 + 0.12 * h(x >> 1, y >> 1, 79))


def tube(x, y, glow=False):
    # deck lip y 0..3, glass y 4..21 with a rib every 16, a lit strip y 22..23, the belly y 24..31
    if 4 <= y <= 21:
        if x % 16 == 0:
            return BLACK if glow else mul(BRONZE, 1.0)
        if glow:
            return mul(PALE, 0.35) if y > 12 else BLACK
        return mul(GLASS_HI if y < 8 else GLASS, 0.9 + 0.15 * h(x, y, 80))
    if 22 <= y <= 23:
        return mul(AMBER, 1.0) if glow else mul(BRONZE_DK, 1.2)
    if glow:
        return BLACK
    return mul(BRONZE if y <= 3 else PLATE, 0.85 + 0.1 * h(x, y, 81))


def street(x, y, glow=False):
    seam = x % 16 == 0 or y % 16 == 0
    stud = (x % 16 == 8) and (y % 8 == 4)
    if glow:
        return mul(AMBER, 0.9) if stud else BLACK
    if stud:
        return mul(AMBER, 0.8)
    return mul(PLATE, 0.62 if seam else 0.74 + 0.1 * h(x, y, 82))


def roof(x, y):
    if 6 <= x <= 25 and 6 <= y <= 15:
        return mul(UMBER_DK, 0.6 if y % 3 == 0 else 1.0)
    if 20 <= x <= 27 and 20 <= y <= 27:
        return mul(BRONZE, 0.75 if x in (20, 27) or y in (20, 27) else 0.95)
    return mul(UMBER, 0.78 + 0.22 * h(x, y, 83))


def crown(x, y, glow=False):
    # louvres y 0..19, a light band y 20..25, a lip y 26..31
    if 20 <= y <= 25:
        return mul(PALE if 22 <= y <= 23 else AMBER, 1.0) if glow else mul(BRONZE_DK, 0.8)
    if glow:
        return BLACK
    if y <= 19:
        return mul(BRONZE, 0.66 if y % 4 == 3 else 1.0 + 0.04 * (y % 4))
    return mul(UMBER, 0.85 if y == 26 else 1.0)


def pair(fn):
    return {"": lambda x, y: fn(x, y), "_glow": lambda x, y: fn(x, y, glow=True)}


TILES = {}
for name, fn in [("metro_glass", glass), ("metro_fin", fin), ("metro_terrace", terrace), ("metro_hab", hab),
                 ("metro_podium", podium), ("metro_tube", tube), ("metro_street", street), ("metro_crown", crown)]:
    for suffix, f in pair(fn).items():
        TILES[name + suffix] = f
TILES["metro_deck"] = deck
TILES["metro_roof"] = roof


def draw(fn):
    im = Image.new("RGB", (32, 32))
    im.putdata([tuple(fn(x, y)) for y in range(32) for x in range(32)])
    return im


def main():
    check = "--check" in sys.argv
    OUT.mkdir(parents=True, exist_ok=True)
    bad = []
    for name, fn in TILES.items():
        im = draw(fn)
        path = OUT / f"{name}.png"
        if check:
            if not path.exists() or list(Image.open(path).convert("RGB").getdata()) != list(im.getdata()):
                bad.append(str(path.relative_to(ROOT)))
        else:
            im.save(path)
    if bad:
        print("differs:", ", ".join(bad))
        sys.exit(1)
    print("ok" if check else f"wrote {len(TILES)} tiles to {OUT}")


if __name__ == "__main__":
    main()
