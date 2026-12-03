#!/usr/bin/env python3
"""Advanced smelting's item icons (`advanced-smelting` tasks 2.1a and 2.1d):
the goods coke, steel ingot, steel bar, steel plate, glass, cloth and tar,
and the station blocks the coke oven, the blast furnace, the advanced blast
furnace, the rolling mill, the glass kiln, the loom and the tar kiln.

The pictures are the approved mockup art of M20's Smelting tab
(`tools/art/smelting_art.py`, docs/mockups/industry/smelting/), drawn by
the same functions at the game's 16 x 16 instead of the mockup's doubled
32: a ramp lit from the top left and the 1 px dark outline that UI icons
keep (CLAUDE.md keeps outlines to UI icons and dropped items).

    python3 tools/art/smelting_icons.py           # write the game's icons
    python3 tools/art/smelting_icons.py --check   # fail if they differ or
                                                  # leave the palette
"""

import io
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import smelting_art as art  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]

# Each icon's file under assets/, and the mockup's drawing of it. A
# station's file is its block's English name, hyphenated, as the slots read
# it (`material_id`).
ICONS = {
    "items/goods/coke.png": art.icon_coke,
    "items/goods/steel-ingot.png": art.icon_steel_ingot,
    "items/goods/steel-bar.png": art.icon_steel_bar,
    "items/goods/steel-plate.png": art.icon_steel_plate,
    "items/goods/glass.png": art.icon_glass,
    "items/goods/cloth.png": art.icon_cloth,
    "items/goods/tar.png": art.icon_tar,
    "items/stations/coke-oven.png": art.icon_coke_oven,
    "items/stations/blast-furnace.png": art.icon_blast_furnace,
    "items/stations/advanced-blast-furnace.png": art.icon_adv_blast_furnace,
    "items/stations/rolling-mill.png": art.icon_rolling_mill,
    "items/stations/glass-kiln.png": art.icon_glass_kiln,
    "items/stations/loom.png": art.icon_loom,
    "items/stations/tar-kiln.png": art.icon_tar_kiln,
}

# The palette: the mockup's ramps and the UI outline, nothing else.
PALETTE = {c for c in art.C.values()} | {art.OUTLINE[:3]}


def render(fn):
    im = art.outlined(fn())
    buf = io.BytesIO()
    im.save(buf, format="PNG")
    return im, buf.getvalue()


def off_palette(im):
    """The opaque pixels whose colour is not the palette's."""
    return [
        (x, y)
        for y in range(im.height)
        for x in range(im.width)
        if im.getpixel((x, y))[3] and im.getpixel((x, y))[:3] not in PALETTE
    ]


def main():
    out = {}
    for rel, fn in ICONS.items():
        im, data = render(fn)
        assert im.size == (16, 16), rel
        bad = off_palette(im)
        if bad:
            sys.exit(f"{rel}: {len(bad)} pixels off the palette, first {bad[0]}")
        out[ROOT / "assets" / rel] = data
    if "--check" in sys.argv:
        bad = [str(p) for p, b in out.items() if not p.exists() or p.read_bytes() != b]
        if bad:
            sys.exit("differs: " + ", ".join(bad))
        print(f"{len(out)} icons match, in the palette")
        return
    for p, b in out.items():
        p.write_bytes(b)
    print(f"{len(out)} icons in assets/items")


if __name__ == "__main__":
    main()
