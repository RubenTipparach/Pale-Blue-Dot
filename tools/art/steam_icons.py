#!/usr/bin/env python3
"""The steam boiler's and the steam engine's item icons
(`steam-and-coal-power` design 9): 16 x 16, in advanced smelting's ramps
(`tools/art/smelting_art.py`), lit from the top left, with the 1 px dark
outline that UI icons keep (CLAUDE.md keeps outlines to UI icons and
dropped items).

    python3 tools/art/steam_icons.py           # write the game's icons
    python3 tools/art/steam_icons.py --check   # fail if they differ or
                                               # leave the palette
"""

import io
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import smelting_art as art  # noqa: E402
from smelting_art import E, L, P, Q, dot, img  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


def icon_steam_boiler():
    """A riveted iron drum lying on a brick firebox, its door glowing, a
    stack rising behind with a wisp of smoke."""
    im, d = img()
    # the stack, behind the drum
    P(d, (11, 1, 13, 8), "j")
    P(d, (11, 1, 11, 8), "i")
    P(d, (10, 0, 14, 1), "j")
    # the firebox
    P(d, (1, 10, 14, 15), "d")
    P(d, (1, 10, 14, 10), "D")
    for x in (4, 9, 13):
        dot(d, x, 12, "x")
    for x in (2, 7, 11):
        dot(d, x, 14, "x")
    # the fire door
    P(d, (5, 11, 9, 15), "j")
    P(d, (6, 12, 8, 14), "P")
    dot(d, 7, 12, "O")
    # the drum
    E(d, (1, 3, 14, 11), "i")
    E(d, (2, 3, 12, 8), "I")
    L(d, (2, 9), (13, 9), "j")
    for x in (4, 8, 12):
        L(d, (x, 4), (x, 10), "j")
    dot(d, 3, 5, "N")
    dot(d, 4, 4, "N")
    return im


def icon_steam_engine():
    """A spoked flywheel on a timber bed, the cylinder and its rod beside
    it."""
    im, d = img()
    # the bed
    P(d, (0, 13, 15, 15), "w")
    P(d, (0, 13, 15, 13), "W")
    dot(d, 4, 15, "v")
    dot(d, 11, 15, "v")
    # the cylinder and its rod
    P(d, (0, 7, 5, 12), "i")
    P(d, (0, 7, 5, 8), "I")
    P(d, (0, 10, 5, 10), "j")
    L(d, (6, 9), (10, 7), "N")
    # the flywheel
    E(d, (6, 1, 15, 12), "j")
    E(d, (7, 2, 14, 11), "i")
    E(d, (8, 3, 13, 10), "T")
    L(d, (7, 6), (14, 6), "I")
    L(d, (10, 2), (10, 11), "I")
    L(d, (8, 4), (13, 9), "i")
    L(d, (13, 4), (8, 9), "i")
    P(d, (10, 6, 11, 7), "N")
    return im


# A station's file is its block's English name, hyphenated, as the slots
# read it (`material_id`).
ICONS = {
    "items/stations/steam-boiler.png": icon_steam_boiler,
    "items/stations/steam-engine.png": icon_steam_engine,
}

PALETTE = {c for c in art.C.values()} | {art.OUTLINE[:3]}


def render(fn):
    im = art.outlined(fn())
    buf = io.BytesIO()
    im.save(buf, format="PNG")
    return im, buf.getvalue()


def main():
    out = {}
    for rel, fn in ICONS.items():
        im, data = render(fn)
        assert im.size == (16, 16), rel
        bad = [
            (x, y)
            for y in range(16)
            for x in range(16)
            if im.getpixel((x, y))[3] and im.getpixel((x, y))[:3] not in PALETTE
        ]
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
