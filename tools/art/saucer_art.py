#!/usr/bin/env python3
"""The saucer's and the cabin's textures (`intro-cutscene` design 13, 19 and
23, step 3): tiles in the game's palette, sampled nearest, written to
assets/textures/settlement with their manifest rows.

- alien_panel, alien_glyph: M41's own tiles (tools/art/city_blocks_art.py
  draws them for the mockup; the same functions draw the game's copies);
- saucer_dome (96 x 32): the dome seen from outside, the alien panel's
  green-grey with a rib every 8 texels, a ring of six round portholes, each
  in its dark frame with a glint, and the lit cap band along the top (v 0
  is the apex);
- saucer_dome_glow: the dome's emissive map: the portholes warm and the cap
  mint, black elsewhere;
- saucer_lamps (32 x 8): the rim band: dark trim with four mint lamps;
  its own emissive map (the lamps lit, the trim black) is saucer_lamps_glow.

Detail is painted here, never modelled (CLAUDE.md, "Every model is
textured").

    python3 tools/art/saucer_art.py            # write them
    python3 tools/art/saucer_art.py --check    # fail if any differs
"""

import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import city_blocks_art as city  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "textures" / "settlement"

h, mul = city.h, city.mul
PANEL = (122, 148, 138)
FRAME = (62, 74, 70)
PORT = (255, 216, 146)
GLINT = (255, 243, 208)
MINT = city.MINT
TRIM = (28, 42, 38)
LAMP = (200, 255, 240)


def porthole(x, y):
    """Distance from the nearest porthole's centre, in texels (six across)."""
    cx = (x // 16) * 16 + 8
    cy = 19
    return ((x + 0.5 - cx) ** 2 + (y + 0.5 - cy) ** 2) ** 0.5, x - (cx - 8), y


def dome(x, y, glow=False):
    if y < 3:
        return mul(MINT, 0.9) if glow else mul((200, 255, 240), 0.95 + 0.05 * h(x, y, 60))
    d, _, _ = porthole(x, y)
    if d < 4.6:
        if glow:
            return mul(PORT, 0.85)
        glint = d < 2.2 and (x % 16) < 8 and y < 19
        return GLINT if glint else mul(PORT, 0.92 + 0.08 * h(x, y, 61))
    if glow:
        return (0, 0, 0)
    if d < 6.0:
        return mul(FRAME, 0.9 + 0.1 * h(x, y, 62))
    rib = x % 8
    v = 1.14 if rib == 0 else 0.84 if rib == 1 else 0.98 + 0.05 * h(x >> 1, y >> 2, 63)
    return mul(PANEL, v)


def lamps(x, y, glow=False):
    on = 2 <= x % 8 <= 5 and 2 <= y <= 5
    if glow:
        return mul(LAMP, 0.9) if on else (0, 0, 0)
    if on:
        return LAMP
    return mul(TRIM, 0.9 + 0.2 * h(x, y, 64))


TILES = {
    "alien_panel": (32, 32, city.alien),
    "alien_glyph": (32, 32, city.glyph),
    "saucer_dome": (96, 32, lambda x, y: dome(x, y)),
    "saucer_dome_glow": (96, 32, lambda x, y: dome(x, y, glow=True)),
    "saucer_lamps": (32, 8, lambda x, y: lamps(x, y)),
    "saucer_lamps_glow": (32, 8, lambda x, y: lamps(x, y, glow=True)),
}


def draw(w, hgt, fn):
    im = Image.new("RGB", (w, hgt))
    im.putdata([tuple(fn(x, y)) for y in range(hgt) for x in range(w)])
    return im


def main():
    check = "--check" in sys.argv
    bad = []
    for name, (w, hgt, fn) in TILES.items():
        im = draw(w, hgt, fn)
        path = OUT / f"{name}.png"
        if check:
            if not path.exists() or list(Image.open(path).convert("RGB").getdata()) != list(im.getdata()):
                bad.append(name)
        else:
            im.save(path)
    if bad:
        print("differs:", ", ".join(bad))
        sys.exit(1)
    print("ok" if check else f"wrote {len(TILES)} tiles to {OUT}")


if __name__ == "__main__":
    main()
