"""Art for M40's LOOM tab (docs/mockups/multiplayer.html#loom).

`openspec/changes/clothing`: the loom, the wardrobe and the dye station's
painter. Drawn with the balatro-pixel-art kit
(.claude/skills/balatro-pixel-art/scripts/pixelkit.py) in its Sweaft-64
palette, the palette the painter's colours come from.

Writes docs/mockups/multiplayer/clothing/:
  - <name>.png: 16 px UI icons (goods, garments, stations, the painter's
    tools, the lock), lit from the top left, with the 1 px dark outline only
    UI icons keep (CLAUDE.md, "No outlines in the world");
  - tex_<name>.png: 32 px tiling textures for the loom's warp and the woven
    cloth on its beam, no outlines;
  - sheet.png: a contact sheet of all of it, to judge it by.

    python3 tools/art/clothing_art.py
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / ".claude/skills/balatro-pixel-art/scripts"))
from pixelkit import RAMPS, Sprite, save, sheet  # noqa: E402

OUT = ROOT / "docs/mockups/multiplayer/clothing"

CLOTH = ["#a09f91", "#cfaa81", "#eab798", "#fffefe"]  # undyed cloth, cream
WOOL = ["#92a3b2", "#bfcad7", "#fffefe"]
FIBRE = ["#725244", "#ab8465", "#cfaa81"]


def icon():
    return Sprite(16, 16)


def cloth():
    sp = icon()
    # a folded bolt: two layers of cloth, the top fold lit
    sp.part(sp.poly([(2, 7), (13, 5), (14, 11), (3, 13)]), CLOTH, "rim")
    sp.part(sp.poly([(2, 5), (13, 3), (13, 7), (2, 9)]), CLOTH, "rim")
    sp.plots([(4, 10), (7, 9), (10, 9)], "#ab8465")
    sp.outline()
    return sp


def wool():
    sp = icon()
    m = sp.circle(6, 9, 4) | sp.circle(10, 8, 4) | sp.circle(8, 6, 3)
    sp.part(m, WOOL, "rim")
    sp.plots([(6, 5), (9, 7), (5, 9)], "#fffefe")
    sp.plots([(7, 11), (11, 10)], "#92a3b2")
    sp.outline()
    return sp


def fibre():
    sp = icon()
    # a twist of plant fibre, tied in the middle
    for x0, x1 in [(2, 13), (5, 10), (8, 7), (11, 4), (14, 1)]:
        sp.part(sp.line([(x0, 14), (8, 8), (x1, 2)], 1), FIBRE, "flat", seam=False)
    sp.part(sp.rect(5, 7, 10, 9), ["#2c2c25", "#434137", "#a09f91"], "rim")
    sp.outline()
    return sp


def shirt(ramp=CLOTH):
    sp = icon()
    body = sp.poly([(4, 4), (6, 2), (9, 2), (11, 4), (11, 14), (4, 14)])
    sleeves = sp.poly([(4, 4), (1, 7), (2, 9), (4, 8)]) | sp.poly([(11, 4), (14, 7), (13, 9), (11, 8)])
    sp.part(sleeves, ramp, "rim")
    sp.part(body, ramp, "rim")
    sp.plots([(7, 3), (8, 3), (7, 4)], ramp[0])
    sp.outline()
    return sp


def trousers(ramp=CLOTH):
    sp = icon()
    sp.part(sp.poly([(3, 3), (12, 3), (13, 14), (9, 14), (8, 7), (7, 7), (6, 14), (2, 14)]), ramp, "rim")
    sp.part(sp.rect(3, 2, 12, 3), RAMPS["wood"], "flat")
    sp.outline()
    return sp


def loom():
    sp = icon()
    wood = RAMPS["wood"]
    sp.part(sp.rect(2, 2, 3, 14) | sp.rect(12, 2, 13, 14), wood, "cyl_v")
    sp.part(sp.rect(4, 3, 11, 9), ["#a09f91", "#cfaa81", "#eab798"], "flat")  # the warp
    for x in range(5, 11, 2):
        sp.fill(sp.rect(x, 3, x, 9), "#ab8465")
    sp.part(sp.rect(2, 2, 13, 3), wood, "rim")
    sp.part(sp.rect(3, 9, 12, 11), ["#841c1d", "#d4462b", "#fb902f"], "rim")  # woven cloth on the beam
    sp.part(sp.rect(2, 13, 13, 14), wood, "rim")
    sp.outline()
    return sp


def dye_vat():
    sp = icon()
    sp.part(sp.poly([(2, 6), (13, 6), (12, 14), (3, 14)]), RAMPS["wood"], "cyl_v")
    for y in (8, 12):
        sp.fill(sp.rect(3, y, 12, y), "#434137")
    sp.part(sp.ellipse(2, 4, 13, 7), ["#191954", "#15578a", "#1096c3"], "flat")
    sp.part(sp.taper(10, 1, 7, 6, 1, 1), RAMPS["wood"], "flat")  # the stirring paddle
    sp.outline()
    return sp


def chili():
    sp = icon()
    sp.part(sp.taper(5, 5, 12, 13, 5, 1), RAMPS["red"], "rim")
    sp.part(sp.rect(3, 3, 5, 5), RAMPS["green"], "rim")
    sp.plot(6, 7, "#fa3a64")
    sp.outline()
    return sp


def straw():
    sp = icon()
    for dx in (-2, 0, 2):
        sp.part(sp.line([(5 + dx, 14), (8 + dx, 2)], 1), ["#8d4526", "#c56d25", "#faaf5c"], "flat", seam=False)
    sp.part(sp.rect(4, 8, 11, 9), RAMPS["wood"], "flat")
    sp.outline()
    return sp


def fern():
    sp = icon()
    sp.part(sp.line([(8, 14), (8, 2)], 1), RAMPS["green"], "flat", seam=False)
    for y, w in [(4, 2), (6, 3), (8, 4), (10, 4), (12, 3)]:
        sp.part(sp.line([(8, y + 1), (8 - w, y - 1)], 1) | sp.line([(8, y + 1), (8 + w, y - 1)], 1), RAMPS["green"], "flat", seam=False)
    sp.outline()
    return sp


def kelp():
    sp = icon()
    sp.part(sp.poly([(6, 14), (5, 9), (7, 5), (6, 2), (8, 2), (9, 6), (7, 10), (8, 14)]), ["#003227", "#05582d", "#53998b"], "rim")
    sp.part(sp.poly([(9, 14), (10, 10), (12, 7), (13, 8), (11, 11), (10, 14)]), ["#003227", "#05582d", "#53998b"], "rim")
    sp.outline()
    return sp


def charcoal():
    sp = icon()
    sp.part(sp.poly([(3, 9), (7, 5), (13, 7), (12, 12), (5, 13)]), RAMPS["soot"], "rim")
    sp.plots([(7, 7), (10, 8)], "#a09f91")
    sp.outline()
    return sp


def chalk():
    sp = icon()  # white stone: a lump of chalk
    sp.part(sp.poly([(2, 12), (4, 6), (9, 3), (14, 7), (13, 13)]), ["#5d778d", "#92a3b2", "#bfcad7"], "rim")
    sp.part(sp.poly([(4, 6), (9, 3), (14, 7), (8, 8)]), ["#bfcad7", "#fffefe"], "flat")
    sp.outline()
    return sp


def lock():
    sp = icon()
    sp.part(sp.ellipse(5, 2, 10, 9) & ~sp.ellipse(7, 4, 8, 8), RAMPS["steel"], "rim")
    sp.part(sp.rect(4, 7, 11, 14), RAMPS["brass"], "rim")
    sp.fill(sp.rect(7, 9, 8, 12), "#2e0d06")
    sp.outline()
    return sp


def pencil():
    sp = icon()
    sp.part(sp.taper(12, 3, 5, 10, 3, 3), ["#8d4526", "#c56d25", "#faaf5c"], "rim")
    sp.part(sp.taper(5, 10, 2, 13, 3, 1), ["#ab8465", "#cfaa81"], "flat")
    sp.plot(2, 13, "#161612")
    sp.part(sp.taper(13, 2, 12, 3, 3, 3), RAMPS["red"], "flat")
    sp.outline()
    return sp


def bucket():
    sp = icon()  # fill: a tipped pail pouring
    sp.part(sp.poly([(3, 4), (10, 4), (11, 11), (4, 11)]), RAMPS["steel"], "cyl_v")
    sp.part(sp.poly([(11, 8), (13, 9), (14, 14), (11, 14)]), ["#191954", "#15578a", "#1096c3"], "flat")
    sp.outline()
    return sp


def picker():
    sp = icon()  # a dropper
    sp.part(sp.taper(4, 12, 10, 6, 2, 2), ["#53998b", "#84e3b5", "#c1f1d8"], "rim")
    sp.part(sp.ellipse(9, 2, 13, 7), RAMPS["red"], "rim")
    sp.plot(3, 13, "#15578a")
    sp.outline()
    return sp


def eraser():
    sp = icon()
    sp.part(sp.poly([(2, 10), (8, 4), (13, 9), (7, 14)]), ["#a61e1f", "#d12d41", "#fa3a64"], "rim")
    sp.part(sp.poly([(2, 10), (5, 7), (10, 12), (7, 14)]), CLOTH, "rim")
    sp.outline()
    return sp


def undo():
    sp = icon()
    arc = sp.ellipse(3, 3, 13, 13) & ~sp.ellipse(6, 6, 10, 10)
    arc &= ~sp.rect(0, 9, 7, 15)
    sp.part(arc, RAMPS["bone"], "rim")
    sp.part(sp.poly([(1, 9), (7, 9), (4, 13)]), RAMPS["bone"], "flat")
    sp.outline()
    return sp


def mirror():
    sp = icon()
    sp.part(sp.poly([(7, 3), (7, 13), (2, 13)]), RAMPS["bone"], "rim")
    sp.part(sp.poly([(9, 3), (9, 13), (14, 13)]), ["#191954", "#15578a", "#1096c3"], "rim")
    sp.fill(sp.rect(8, 1, 8, 14), "#a09f91")
    sp.outline()
    return sp


def warp_tex():
    """32 px: the loom's warp, threads running down, a darker gap every other pixel. No outline."""
    a = np.zeros((32, 32, 3), np.uint8)
    lite, mid, dark = (234, 183, 152), (207, 170, 129), (171, 132, 101)
    for x in range(32):
        c = (lite if x % 4 == 0 else mid) if x % 2 == 0 else dark
        a[:, x] = c
    for y in range(0, 32, 8):  # a slub here and there
        a[y, (y * 7) % 32] = lite
    return Image.fromarray(a, "RGB").convert("RGBA")


def woven_tex(ramp):
    """32 px: plain weave in a ramp's three tones, over and under. No outline."""
    from pixelkit import rgb
    c = [rgb(h) for h in ramp]
    a = np.zeros((32, 32, 3), np.uint8)
    for y in range(32):
        for x in range(32):
            over = (x // 2 + y // 2) % 2 == 0
            a[y, x] = c[1] if over else c[0]
            if over and (x + y) % 4 == 0:
                a[y, x] = c[2]
    return Image.fromarray(a, "RGB").convert("RGBA")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    icons = {
        "loom": loom(), "dye_vat": dye_vat(), "cloth": cloth(), "wool": wool(), "fibre": fibre(),
        "shirt": shirt(), "trousers": trousers(),
        "dye_red": chili(), "dye_yellow": straw(), "dye_green": fern(), "dye_blue": kelp(),
        "dye_black": charcoal(), "dye_white": chalk(), "lock": lock(),
        "t_pencil": pencil(), "t_fill": bucket(), "t_picker": picker(), "t_eraser": eraser(),
        "t_undo": undo(), "t_mirror": mirror(),
    }
    items = []
    for name, sp in icons.items():
        im = sp.image()
        save(im, OUT / f"{name}.png", "tools/art/clothing_art.py")
        items.append((name, im))
    tex = {"tex_warp": warp_tex(), "tex_woven": woven_tex(["#841c1d", "#d4462b", "#fb902f"])}
    for name, im in tex.items():
        save(im, OUT / f"{name}.png", "tools/art/clothing_art.py")
        items.append((name, im))
    sheet(items, scale=6, cols=8).save(OUT / "sheet.png")


if __name__ == "__main__":
    main()
