#!/usr/bin/env python3
"""Solaria's garden rings for M41's GARDEN RINGS tab (`intro-cutscene`
design 25): 32 px tiles, sampled nearest, in the green world's palette (pale
panels, warm timber trim, leaf greens), the way metropoline_art.py draws
Metropoline's. A tile is 3 m across, a storey high.

- ring_hull: the station's skin and the inside of its walls: pale ceramic
  plates with a timber band and a row of two windows a storey;
- ring_hull_glow: those windows lit at night, warm;
- ring_glass: the glazing over the gardens: a triangulated frame of pale
  metal (the panes see-through, alpha 40 of 255), the light through it
  falls on the beds.

    python3 tools/art/garden_ring_art.py            # write them
    python3 tools/art/garden_ring_art.py --check    # fail if any differs
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "mockups" / "intro-cutscene" / "game"
# The game's copies (intro-cutscene design 26), with their manifest rows in
# assets/textures/settlement/manifest.ron: the same tiles.
GAME = ROOT / "assets" / "textures" / "settlement"
M32 = 0xFFFFFFFF


def h(x, y, s=0):
    v = (x * 374761393 + y * 668265263 + s * 2246822519) & M32
    v = ((v ^ (v >> 13)) * 1274126177) & M32
    return ((v ^ (v >> 16)) & M32) / 4294967296.0


def mul(c, v):
    return tuple(max(0, min(255, int(round(a * v)))) for a in c)


PLATE = (214, 216, 200)    # pale ceramic
SEAM = (150, 156, 140)
TIMBER = (150, 104, 62)
GLASS = (42, 62, 66)
FRAME = (196, 204, 190)
WARM = (255, 214, 140)
PANE = (150, 210, 200)


def hull(x, y, glow=False):
    # a timber band y 26..29, windows x 4..11 and 20..27 at y 8..19, plates in 16 px with seams
    win = (4 <= x % 16 <= 11) and 8 <= y <= 19
    if win:
        if glow:
            # every window lit here; the page's shader leaves a share of tiles dark
            dim = 0.6 if x // 16 == 1 and y < 12 else 1.0
            return mul(WARM, (0.85 + 0.15 * h(x, y, 91)) * dim)
        return mul(GLASS, 0.9 + 0.2 * (y < 11))
    if glow:
        return (0, 0, 0)
    if 26 <= y <= 29:
        return mul(TIMBER, 0.85 if y in (26, 29) else 1.0 + 0.08 * h(x >> 2, y, 92))
    if x % 16 == 0 or y in (0, 31) or (win is False and (4 <= x % 16 <= 11) and y in (7, 20)):
        return mul(SEAM, 1.0)
    return mul(PLATE, 0.93 + 0.07 * h(x >> 1, y >> 1, 93))


def glass(x, y):
    # frame lines: verticals every 16 and the two diagonals of slope 2, which tile in 32
    on = x % 16 == 0 or (2 * x + y) % 32 == 0 or (2 * x - y) % 32 == 0
    if on:
        return FRAME + (255,)
    return mul(PANE, 0.9 + 0.15 * h(x, y, 94)) + (40,)


TILES = {
    "ring_hull": (lambda x, y: hull(x, y), "RGB"),
    "ring_hull_glow": (lambda x, y: hull(x, y, glow=True), "RGB"),
    "ring_glass": (glass, "RGBA"),
}


def draw(fn, mode):
    im = Image.new(mode, (32, 32))
    im.putdata([tuple(fn(x, y)) for y in range(32) for x in range(32)])
    return im


def main():
    check = "--check" in sys.argv
    OUT.mkdir(parents=True, exist_ok=True)
    bad = []
    for name, (fn, mode) in TILES.items():
        im = draw(fn, mode)
        for path in (OUT / f"{name}.png", GAME / f"{name}.png"):
            if check:
                if not path.exists() or list(Image.open(path).convert(mode).getdata()) != list(im.getdata()):
                    bad.append(str(path.relative_to(ROOT)))
            else:
                im.save(path)
    if bad:
        print("differs:", ", ".join(bad))
        sys.exit(1)
    print("ok" if check else f"wrote {len(TILES)} tiles to {OUT} and {GAME}")


if __name__ == "__main__":
    main()
