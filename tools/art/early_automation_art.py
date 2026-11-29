"""Textures for M20's EARLY GRID and AUTOMATION tabs
(docs/mockups/industry.html#early-grid, #automation; early-power design 13,
early-automation design 14).

Copies, unchanged, the settlement set's textures the two scenes are built of
from assets/textures/settlement (at the manifest's repeat_m), and the four
the MILLS tab drew for the mills (sailcloth, millwheel, riverwater,
copperwire) from docs/mockups/mission-tree/tex, which
tools/art/early_power_art.py writes. Draws the few the sets have no match
for, 32 x 32, a ramp lit from the top left and no outline (these are world
textures, CLAUDE.md "No outlines in the world"), in the palette of the
ground they sit on:

- wheat: a ripe wheat stalk with its ear, transparent round it, for the
  field's crossed cards;
- grain: loose wheat grain heaped in a hopper;
- flour: flour in a bin, a pale heap with its shadowed folds;
- mash: feed mash in a trough, wheat and turnip, green and gold;
- motor: a motor's casing, iron bands over copper windings;
- tilled: tilled soil in furrows, the field's dirt turned.

It also copies the stand-in item icons of M33 (docs/mockups/mission-tree/items,
tools/art/early_power_icons.py and the item set) that the tabs' hotbar, tab
buttons and readout show, as icon-<name>.png, unchanged.

Everything lands in docs/mockups/industry/early with manifest.json naming
each file's repeat_m and source.

    python3 tools/art/early_automation_art.py
"""

import json
import random
import shutil
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SET = ROOT / "assets/textures/settlement"
MILLS = ROOT / "docs/mockups/mission-tree/tex"
OUT = ROOT / "docs/mockups/industry/early"

# name: repeat_m (the settlement manifest's own value; 0 there means "per piece", given here)
COPIED = {
    "thatch": 2.0, "poles": 2.0, "reed": 2.0, "rope": 1.0, "linen": 1.0, "hide": 0.6,
    "shingle": 2.0, "plaster": 2.0, "gravel": 2.0, "barrel": 1.0, "net": 1.0, "turf": 2.0,
    "plank": 2.0, "timber": 1.0, "fieldstone": 2.0, "iron": 1.0, "boards": 2.0, "cobble": 2.0,
    "stone": 2.0, "bark": 1.0, "embers": 1.0, "still_water": 1.0, "litter": 2.0, "leaves": 2.0,
}
ICONS = ["grinder", "mixer", "bellows", "electric-lamp", "power-pole", "copper-wire", "motor", "water-mill",
         "windmill", "crate", "planks", "wheel", "water-bucket", "feed-mash", "perch", "flour", "crushed-stone",
         "gravel", "water-drop"]
ITEMS = ROOT / "docs/mockups/mission-tree/items"
FROM_MILLS = {"sailcloth": 2.0, "millwheel": 1.0, "riverwater": 4.0, "copperwire": 0.25}


def ramp(base, k):
    return tuple(max(0, min(255, int(c * k))) for c in base) + (255,)


def wheat(rng):
    im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    p = im.load()
    stalk, ear = (196, 168, 86), (226, 190, 98)
    for n in range(5):
        x0 = 3 + n * 6 + rng.randint(-1, 1)
        top = 6 + rng.randint(0, 5)
        for y in range(top + 6, 32):
            x = x0 + (1 if y < 14 and n % 2 else 0)
            p[x, y] = ramp(stalk, 0.75 + 0.25 * (32 - y) / 32)
        for y in range(top, top + 7):
            for dx in (-1, 0, 1):
                if dx and (y + dx) % 2:
                    continue
                k = 1.05 - 0.12 * (dx + 1) - 0.02 * (y - top)
                p[x0 + dx + 1, y] = ramp(ear, k)
    return im


def heap(base, rng, fold=0.18, speck=None):
    im = Image.new("RGBA", (32, 32))
    p = im.load()
    for y in range(32):
        for x in range(32):
            k = 0.95 + 0.08 * rng.random() - 0.12 * (x + y) / 62
            if (x * 3 + y * 5) % 17 < 3:
                k -= fold
            c = ramp(base, k)
            if speck and rng.random() < 0.08:
                c = ramp(speck, 0.9 + 0.2 * rng.random())
            p[x, y] = c
    return im


def motor(rng):
    im = Image.new("RGBA", (32, 32))
    p = im.load()
    cu, fe = (184, 108, 62), (104, 110, 120)
    for y in range(32):
        for x in range(32):
            band = x % 16 in (0, 1, 2)
            if band:
                c = ramp(fe, 1.05 - 0.25 * (x % 16) / 2 - 0.15 * y / 32)
            else:
                c = ramp(cu, 0.78 + 0.32 * ((y % 3) / 2) - 0.1 * y / 32 + 0.04 * rng.random())
            p[x, y] = c
    return im


def tilled(rng):
    im = Image.new("RGBA", (32, 32))
    p = im.load()
    soil = (112, 80, 52)
    for y in range(32):
        for x in range(32):
            ridge = (y % 8) / 7
            k = 0.7 + 0.45 * (1 - abs(ridge - 0.35) * 1.6) + 0.06 * rng.random()
            p[x, y] = ramp(soil, max(0.55, k))
    return im


DRAWN = {
    "wheat": (wheat, 1.0),
    "grain": (lambda r: heap((214, 178, 92), r, 0.16, (170, 130, 60)), 0.5),
    "flour": (lambda r: heap((236, 228, 206), r, 0.12), 0.5),
    "mash": (lambda r: heap((150, 150, 70), r, 0.2, (210, 168, 80)), 0.5),
    "motor": (motor, 0.5),
    "tilled": (tilled, 2.0),
}

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    manifest = {}
    for name, rep in COPIED.items():
        shutil.copyfile(SET / f"{name}.png", OUT / f"{name}.png")
        manifest[name] = {"repeat_m": rep, "from": f"assets/textures/settlement/{name}.png"}
    for name, rep in FROM_MILLS.items():
        shutil.copyfile(MILLS / f"{name}.png", OUT / f"{name}.png")
        manifest[name] = {"repeat_m": rep, "from": f"docs/mockups/mission-tree/tex/{name}.png (tools/art/early_power_art.py)"}
    for name, (fn, rep) in DRAWN.items():
        fn(random.Random(name)).save(OUT / f"{name}.png")
        manifest[name] = {"repeat_m": rep, "from": "tools/art/early_automation_art.py"}
    for name in ICONS:
        shutil.copyfile(ITEMS / f"{name}.png", OUT / f"icon-{name}.png")
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
    print(f"{len(manifest)} textures in {OUT}")
