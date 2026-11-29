#!/usr/bin/env python3
"""The withered crop cards (`openspec/changes/crop-water` design 3).

A crop dry for a day withers: its fifth stage, `<code>_4.png` under
`assets/items/crops/` (as `farm::stage_sprite` names it). Each is drawn from
that crop's own growing card (`<code>_2.png`), the same silhouette, with its
colours mapped by brightness onto a dry ramp from the tilled soil's and the
dry grass's palette, and the top rows thinned so it reads as fallen over.
No outline, as every card standing in the world (CLAUDE.md).

Deterministic.

    python3 tools/art/withered_crops.py            # write them
    python3 tools/art/withered_crops.py --check    # fail if any differs
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
CROPS = ROOT / "assets" / "items" / "crops"

# Dark to light: tilled earth to dry straw (the ground's own palette).
DRY = [(65, 50, 44), (114, 82, 68), (141, 112, 74), (171, 132, 101), (196, 170, 116)]

CODES = ["wheat", "turnip", "frost_kale", "chili", "strawberry", "potato", "onion", "tomato"]


def withered(card: Image.Image) -> Image.Image:
    src = card.convert("RGBA")
    w, h = src.size
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    px, dst = src.load(), out.load()
    top = next((y for y in range(h) if any(px[x, y][3] >= 128 for x in range(w))), h)
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a < 128:
                continue
            # The upper third thins: every other texel, in a fixed checker,
            # so the card droops rather than stands.
            if y < top + (h - top) // 3 and (x + y) % 2 == 0:
                continue
            lum = (r * 299 + g * 587 + b * 114) / 1000
            k = min(len(DRY) - 1, int(lum / 256 * len(DRY)))
            dst[x, y] = DRY[k] + (255,)
    return out


def main() -> int:
    check = "--check" in sys.argv
    bad = 0
    for code in CODES:
        card = Image.open(CROPS / f"{code}_2.png")
        made = withered(card)
        path = CROPS / f"{code}_4.png"
        if check:
            have = Image.open(path).convert("RGBA") if path.exists() else None
            if have is None or have.tobytes() != made.tobytes():
                print(f"differs: {path.relative_to(ROOT)}")
                bad += 1
        else:
            made.save(path)
            print(f"wrote {path.relative_to(ROOT)}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
