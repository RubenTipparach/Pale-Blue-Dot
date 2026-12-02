#!/usr/bin/env python3
"""New textures for M41's planet kits (`intro-cutscene` design 7 and 9): 32 px
tiles in the game's ramps, sampled nearest, the way `bedroll_texture.py`
draws its tile. They are mockup art until those worlds are built; then they
move to assets/textures/settlement with their manifest rows.

- city_facade: a tower's face, a storey a tile: a window band (dark glass
  with a mullion every 8 texels), a spandrel of grey panel, a cornice line;
- city_facade_glow: the same windows lit at night, about half of them, warm
  and a few cool (the emissive map of city_facade);
- city_panel: smooth grey cladding in 16 px plates with a seam;
- city_pad: a landing pad's deck, plates with a yellow chevron edge;
- city_roof: roof plant, gravel with a vent grille and a hatch;
- city_vent: a vent stack's louvres;
- solar_panel: dark blue cells in a silver frame, for the green world;
- alien_panel: the saucer's ribbed wall, a cool green-grey with a rib every
  8 texels and a faint light seam;
- alien_glyph: the console's lit glyphs (emissive), mint on black.

    python3 tools/art/city_blocks_art.py            # write them
    python3 tools/art/city_blocks_art.py --check    # fail if any differs
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "mockups" / "intro-cutscene" / "game"
# The game's copies (`intro-cutscene` design 23q): the tiles the intro's far worlds' kits are
# baked in, with their manifest rows. The mockup's copies are unchanged.
GAME = ROOT / "assets" / "textures" / "settlement"
IN_GAME = ["city_facade", "city_facade_glow", "city_panel", "city_pad", "city_roof", "city_vent", "solar_panel"]
M32 = 0xFFFFFFFF


def h(x, y, s=0):
    v = (x * 374761393 + y * 668265263 + s * 2246822519) & M32
    v = ((v ^ (v >> 13)) * 1274126177) & M32
    return ((v ^ (v >> 16)) & M32) / 4294967296.0


def mul(c, v):
    return tuple(max(0, min(255, int(round(a * v)))) for a in c)


GLASS = (38, 52, 70)
PANEL = (150, 156, 162)
DARK = (60, 66, 74)
WARM = (255, 206, 120)
COOL = (150, 236, 214)
YELLOW = (230, 184, 60)
SILVER = (196, 204, 210)
CELL = (34, 58, 112)
ALIEN = (112, 140, 128)
MINT = (159, 247, 208)


def facade(x, y, glow=False):
    # one storey: glass y 3..19, spandrel 20..29, cornice 30..31, a head 0..2
    bay = x // 8
    if 3 <= y <= 19 and x % 8 != 0:
        lit = h(bay, 0, 41) > 0.45
        if glow:
            if not lit:
                return (0, 0, 0)
            return mul(WARM if h(bay, 0, 42) > 0.2 else COOL, 0.85 + 0.15 * h(x, y, 43))
        return mul(GLASS, 0.9 + 0.2 * h(x, y, 44) + (0.25 if y < 8 and x % 8 < 3 else 0))
    if glow:
        return (0, 0, 0)
    if x % 8 == 0 and 3 <= y <= 19:
        return mul(DARK, 1.0)
    if y >= 30 or y <= 2:
        return mul(PANEL, 0.78 if y in (31, 0) else 1.05)
    return mul(PANEL, 0.92 + 0.08 * h(x >> 1, y >> 1, 45))


def panel(x, y):
    seam = x % 16 == 0 or y % 16 == 0
    return mul(PANEL, (0.72 if seam else 0.96 + 0.06 * h(x >> 2, y >> 2, 46)))


def pad(x, y):
    if x < 3 or x > 28:
        return YELLOW if ((y // 4) % 2 == 0) else mul(DARK, 0.9)
    seam = x % 8 == 3 or y % 8 == 0
    return mul(DARK, 0.85 if seam else 1.15 + 0.1 * h(x, y, 47))


def roof(x, y):
    if 8 <= x <= 23 and 8 <= y <= 23:
        # the vent grille
        return mul(DARK, 0.6 if y % 3 == 0 else 1.0)
    if 25 <= x <= 30 and 2 <= y <= 7:
        return mul(PANEL, 0.85)
    return mul((128, 124, 118), 0.85 + 0.25 * h(x, y, 48))


def vent(x, y):
    louvre = y % 6
    return mul(PANEL, 0.6 if louvre == 0 else 0.8 + 0.05 * louvre)


def solar(x, y):
    if x % 16 in (0, 15) or y % 16 in (0, 15):
        return SILVER
    line = x % 4 == 0 or y % 4 == 0
    return mul(CELL, 1.35 if line else 0.95 + 0.15 * h(x, y, 49))


def alien(x, y):
    rib = x % 8
    v = 1.18 if rib == 0 else 0.82 if rib == 1 else 0.98 + 0.05 * h(x >> 1, y >> 2, 50)
    c = mul(ALIEN, v)
    if y == 16 and rib > 1:
        c = tuple(min(255, a + 40) for a in c)
    return c


def glyph(x, y):
    # rows of small lit marks on black
    if y % 6 in (0, 5) or x % 6 in (0, 5):
        return (0, 0, 0)
    on = h(x // 6, y // 6, 51) > 0.45 and h(x, y, 52) > 0.25
    return mul(MINT, 0.9) if on else (0, 0, 0)


TILES = {
    "city_facade": lambda x, y: facade(x, y),
    "city_facade_glow": lambda x, y: facade(x, y, glow=True),
    "city_panel": panel,
    "city_pad": pad,
    "city_roof": roof,
    "city_vent": vent,
    "solar_panel": solar,
    "alien_panel": alien,
    "alien_glyph": glyph,
}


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
        paths = [OUT / f"{name}.png"] + ([GAME / f"{name}.png"] if name in IN_GAME else [])
        for path in paths:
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
