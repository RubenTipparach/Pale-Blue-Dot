#!/usr/bin/env python3
"""Sea water in a bucket held in hand (`crop-water` design 12): one 16 px
tile in the game's palette, sampled nearest, written to
assets/textures/settlement/sea_water.png with its manifest row. It is the
sea's own grey-green (the sea bucket's icon, `survival-mode` design 15),
greyer and darker than the still's fresh water (`still_water`), with a pale
rime of salt at the rim. Mapped once across the water's disc, as
`still_water` is.

    python3 tools/art/vessel_art.py            # write it
    python3 tools/art/vessel_art.py --check    # fail if it differs
"""

import math
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "textures" / "settlement" / "sea_water.png"
M32 = 0xFFFFFFFF


def h(x, y, s=0):
    v = (x * 374761393 + y * 668265263 + s * 2246822519) & M32
    v = ((v ^ (v >> 13)) * 1274126177) & M32
    return ((v ^ (v >> 16)) & M32) / 4294967296.0


SEA = (63, 111, 106)
RIME = (216, 226, 214)


def texel(x, y):
    r = math.hypot(x - 7.5, y - 7.5) / 7.5
    v = 1.0 - 0.32 * min(r, 1.0) ** 2 + 0.06 * (h(x >> 1, y >> 1, 51) - 0.5)
    c = tuple(k * v for k in SEA)
    # The salt's rime at the rim, broken.
    if 0.86 < r < 1.02 and h(x, y, 52) > 0.45:
        c = RIME
    elif h(x, y, 53) > 0.95 and r < 0.7:
        c = (150, 182, 172)
    return c


def render():
    im = Image.new("RGBA", (16, 16))
    px = im.load()
    for y in range(16):
        for x in range(16):
            px[x, y] = tuple(max(0, min(255, int(round(k)))) for k in texel(x, y)) + (255,)
    return im


def main():
    im = render()
    if "--check" in sys.argv:
        if not OUT.exists() or Image.open(OUT).convert("RGBA").tobytes() != im.tobytes():
            print(f"{OUT} differs from tools/art/vessel_art.py")
            sys.exit(1)
        print("sea water texture matches")
        return
    im.save(OUT)
    print("sea water texture written")


if __name__ == "__main__":
    main()
