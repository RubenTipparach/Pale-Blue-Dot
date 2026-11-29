"""Stand-in item icons for M33's INFRASTRUCTURE tab (docs/mockups/mission-tree.html#infrastructure).

The game has no icon yet for infrastructure-missions' new goods, stations and
works (design 3): the town walls' blueprints (a palisade, a stone wall, a gate
and a tower; the civil works were dropped, owner 2026-11-29), a well, a plot,
a blueprint sheet, a market stall, a signpost for a road between towns, and a town that grows a tier. These are 16 x 16 UI icons in the
item set's manner, drawn with early_power_icons.py's kit (a ramp lit from the
top left and the 1 px dark outline UI icons keep; CLAUDE.md keeps outlines to
UI icons), for the mockup only and labelled there as stand-ins; the game's own
come from tools/gen_item_icons.py when the things are built.

    python3 tools/art/infrastructure_icons.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from early_power_icons import C, draw, ell, line, poly, px, rect  # noqa: E402

C.update({
    "B": (92, 140, 214), "b": (58, 96, 170), "n": (36, 62, 120),  # blueprint
    "R": (204, 92, 70), "r": (150, 58, 44),  # awning red
    "D": (150, 120, 84), "d": (110, 86, 58),  # dirt
})


def well(d):
    rect(d, (2, 9, 13, 14), "s")
    for x in (2, 6, 10):
        line(d, (x, 11), (x + 3, 11), "z")
    line(d, (2, 9), (13, 9), "S")
    rect(d, (3, 3, 4, 9), "w")
    rect(d, (11, 3, 12, 9), "w")
    poly(d, [(1, 4), (8, 0), (14, 4)], "t")
    line(d, (8, 4), (8, 8), "v")
    rect(d, (7, 7, 9, 9), "i")
    px(d, [(5, 13), (10, 12)], "A")


def palisade(d):
    poly(d, [(0, 15), (2, 12), (14, 12), (15, 15)], "D")
    for i, x in enumerate(range(1, 15, 3)):
        top = 2 + (i % 2)
        rect(d, (x, top + 2, x + 1, 13), "W")
        line(d, (x + 1, top + 2), (x + 1, 13), "w")
        px(d, [(x, top + 1), (x + 1, top + 1)], "w")
        px(d, [(x, top)], "v")
    line(d, (0, 7), (15, 7), "v")


def stone_wall(d):
    for x in (1, 5, 9, 13):
        rect(d, (x, 2, x + 1, 4), "S")
    rect(d, (0, 4, 15, 15), "S")
    for y, off in ((6, 0), (9, 2), (12, 0)):
        line(d, (0, y), (15, y), "s")
        for x in range(1 + off, 15, 4):
            line(d, (x, y - 2), (x, y), "z")
    line(d, (0, 15), (15, 15), "z")


def wall_gate(d):
    rect(d, (0, 3, 15, 15), "S")
    for x in (0, 4, 8, 12):
        rect(d, (x, 1, x + 1, 3), "S")
    line(d, (0, 7), (15, 7), "s")
    poly(d, [(4, 15), (4, 9), (6, 7), (9, 7), (11, 9), (11, 15)], "W")
    line(d, (7, 8), (7, 15), "v")
    line(d, (4, 11), (11, 11), "j")
    px(d, [(6, 12), (9, 12)], "i")


def wall_tower(d):
    rect(d, (0, 9, 15, 15), "s")
    rect(d, (4, 5, 11, 15), "S")
    line(d, (4, 9), (11, 9), "s")
    line(d, (4, 12), (11, 12), "s")
    poly(d, [(3, 5), (7, 0), (8, 0), (12, 5)], "j")
    line(d, (8, 1), (11, 5), "i")
    rect(d, (7, 7, 8, 8), "O")
    rect(d, (6, 12, 9, 15), "v")


def plot(d):
    poly(d, [(0, 9), (8, 5), (15, 9), (8, 14)], "G")
    poly(d, [(3, 9), (8, 7), (12, 9), (8, 12)], "D")
    for a, b in (((3, 9), (8, 7)), ((8, 7), (12, 9)), ((12, 9), (8, 12)), ((8, 12), (3, 9))):
        line(d, a, b, "f")
    for x, y in ((3, 9), (8, 7), (12, 9), (8, 12)):
        rect(d, (x, y - 4, x, y), "W")
        px(d, [(x, y - 4)], "R")


def blueprint(d):
    rect(d, (1, 2, 14, 13), "b")
    rect(d, (1, 2, 14, 3), "B")
    for a, b in (((3, 6), (12, 6)), ((3, 6), (3, 11)), ((12, 6), (12, 11)), ((3, 11), (12, 11)), ((7, 6), (7, 11))):
        line(d, a, b, "c")
    poly(d, [(3, 6), (7, 4), (12, 6)], "B")
    rect(d, (0, 12, 15, 14), "f")
    line(d, (0, 14), (15, 14), "t")


def market(d):
    rect(d, (2, 8, 13, 14), "W")
    line(d, (2, 8), (13, 8), "T")
    rect(d, (3, 9, 12, 10), "L")
    px(d, [(4, 9), (7, 9), (10, 9)], "G")
    rect(d, (2, 10, 3, 15), "w")
    rect(d, (12, 10, 13, 15), "w")
    for i, x in enumerate(range(1, 15, 3)):
        poly(d, [(x, 3), (x + 3, 3), (x + 3, 7), (x, 7)], "R" if i % 2 == 0 else "F")
    line(d, (1, 7), (15, 7), "r")
    rect(d, (7, 1, 8, 3), "v")


def signpost(d):
    rect(d, (7, 4, 8, 15), "w")
    poly(d, [(1, 3), (11, 3), (14, 5), (11, 7), (1, 7)], "W")
    line(d, (2, 5), (10, 5), "v")
    poly(d, [(14, 8), (4, 8), (1, 10), (4, 12), (14, 12)], "W")
    line(d, (5, 10), (13, 10), "v")
    rect(d, (5, 14, 10, 15), "s")


def town_tier(d):
    poly(d, [(0, 9), (4, 6), (8, 9)], "r")
    rect(d, (1, 9, 7, 15), "S")
    rect(d, (3, 11, 4, 15), "w")
    poly(d, [(7, 7), (11, 3), (15, 7)], "r")
    rect(d, (8, 7, 14, 15), "W")
    rect(d, (10, 9, 11, 10), "O")
    rect(d, (10, 12, 12, 15), "v")
    poly(d, [(2, 3), (4, 0), (6, 3)], "O")
    rect(d, (3, 3, 5, 5), "O")


ICONS = {
    "palisade": palisade,
    "stone-wall": stone_wall,
    "wall-gate": wall_gate,
    "wall-tower": wall_tower,
    "well": well,
    "plot": plot,
    "blueprint": blueprint,
    "market": market,
    "signpost": signpost,
    "town-tier": town_tier,
}

if __name__ == "__main__":
    out = Path(__file__).resolve().parents[2] / "docs/mockups/mission-tree/items"
    for name, fn in ICONS.items():
        draw(name, fn)
    print(f"{len(ICONS)} icons in {out}")
