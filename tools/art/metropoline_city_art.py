#!/usr/bin/env python3
"""Metropoline's city textures for the game (`intro-cutscene` design 23y,
Metropoline the ecumenopolis): the game's copies of decision 24's tiles,
drawn by `metropoline_art.py`'s own tile rules into
assets/textures/settlement, with their rows in its manifest.ron.

A wall texture is four storeys across and eight high (128 by 256 px, 12 by
24 m; a storey is 3 m, a 32 px tile), each storey drawn with its own hash,
so which windows are lit changes from storey to storey and bay to bay and
the repeat does not show on a tower's face. Each lit face has a `_glow`
twin, black where unlit: the game burns it at night. The roof and deck are
one storey's tile (32 px, 3 m). The lamp's hood is a pale amber light.

    python3 tools/art/metropoline_city_art.py            # write them
    python3 tools/art/metropoline_city_art.py --check    # fail if any differs
"""

import re
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import metropoline_art as art  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "textures" / "settlement"
MANIFEST = OUT / "manifest.ron"

# A wall texture's storeys across and up.
ACROSS, UP = 4, 8

# A glass bay burns at night when its hash is over this (`intro-cutscene`
# design 50: the mockup's 0.3 lit 70 % of the bays, so a tower read as a gold
# slab; at 0.75 a glass face burns about as much as a crown's). The glow map
# only: the glass by day is the mockup's.
GLASS_LIT_OVER = 0.75


def glass(x, y, glow=False):
    if not glow or y >= 28 or x % 8 == 0:
        return art.glass(x, y, glow)
    bay = x // 8
    if art.h(bay, 3, 63) <= GLASS_LIT_OVER:
        return art.BLACK
    dim = 0.55 if art.h(bay, 5, 64) < 0.25 and y < 9 else 1.0
    return art.mul(art.lit_colour(bay, x, y), dim)


WALLS = ["metro_glass", "metro_fin", "metro_hab", "metro_podium", "metro_crown", "metro_tube"]
FNS = {
    "metro_glass": glass,
    "metro_fin": art.fin,
    "metro_hab": art.hab,
    "metro_podium": art.podium,
    "metro_crown": art.crown,
    "metro_tube": art.tube,
}

_h = art.h

# The game's lit windows: teal one in fifty (the mockup's one in twelve read as
# too many across a city; `intro-cutscene` design 28), the rest as drawn.
TEAL_SHARE = 0.02


def lit_colour(k, x, y):
    r = art.h(k, 7, 61)
    c = art.TEAL if r < TEAL_SHARE else art.PALE if r < 0.35 else art.AMBER
    return art.mul(c, 0.82 + 0.18 * art.h(x, y, 62))


art.lit_colour = lit_colour


def storey(fn, tx, ty, glow):
    """One 32 px storey of a wall at tile (tx, ty), its hash its own."""
    k = 1 + tx + ACROSS * ty
    art.h = lambda x, y, s=0: _h(x + 977 * k, y + 1931 * k, s)
    try:
        return [tuple(fn(x, y, glow=glow)) for y in range(32) for x in range(32)]
    finally:
        art.h = _h


def wall(name, glow):
    im = Image.new("RGB", (32 * ACROSS, 32 * UP))
    for ty in range(UP):
        for tx in range(ACROSS):
            tile = Image.new("RGB", (32, 32))
            tile.putdata(storey(FNS[name], tx, ty, glow))
            im.paste(tile, (32 * tx, 32 * ty))
    return im


def tile(fn):
    im = Image.new("RGB", (32, 32))
    im.putdata([tuple(fn(x, y)) for y in range(32) for x in range(32)])
    return im


def lamp(x, y, glow=False):
    # a lamp's hood: a pale warm diffuser, brighter at its middle
    d = abs(x - 15.5) + abs(y - 15.5)
    v = 1.0 - d / 48.0
    return art.mul(art.PALE if d < 14 else art.AMBER, v if glow else 0.7 * v + 0.2)


def images():
    out = {}
    for name in WALLS:
        out[name] = wall(name, False)
        out[name + "_glow"] = wall(name, True)
    out["metro_roof"] = tile(art.roof)
    out["metro_deck"] = tile(art.deck)
    out["metro_lamp"] = tile(lambda x, y: lamp(x, y))
    out["metro_lamp_glow"] = tile(lambda x, y: lamp(x, y, True))
    return out


def rows(out):
    """The manifest rows: a wall's repeat is its 12 m across."""
    return [
        (name, im.width, im.height, 12.0 if im.width == 32 * ACROSS else 3.0)
        for name, im in sorted(out.items())
    ]


def manifest_with(out):
    text = MANIFEST.read_text()
    # the rows where they stand, else at the end
    first = re.search(r'\n    \(name: "metro_', text)
    text = re.sub(r'\n    \(name: "metro_[a-z_]+",[^\n]*', "", text)
    add = "".join(
        '\n    (name: "%s", width: %d, height: %d, repeat_m: %.1f),' % r for r in rows(out)
    )
    i = first.start() if first else text.rindex("\n  ],")
    return text[:i] + add + text[i:]


def main():
    check = "--check" in sys.argv
    out = images()
    bad = []
    for name, im in out.items():
        path = OUT / f"{name}.png"
        if check:
            if not path.exists() or list(Image.open(path).convert("RGB").getdata()) != list(im.getdata()):
                bad.append(str(path.relative_to(ROOT)))
        else:
            im.save(path)
    manifest = manifest_with(out)
    if check:
        if MANIFEST.read_text() != manifest:
            bad.append(str(MANIFEST.relative_to(ROOT)))
    else:
        MANIFEST.write_text(manifest)
    if bad:
        print("differs:", ", ".join(bad))
        sys.exit(1)
    print("ok" if check else f"wrote {len(out)} textures to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
