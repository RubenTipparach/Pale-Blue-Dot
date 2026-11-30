"""Item icons for M33's TOWN tab, Carpentry's tools and two paths (version 14).

The owner, 2026-11-29: "add hammer/mallet crafting before we start carpentry.
Also two carpentry paths, one stone and the other wood" (`hammers` design 13,
`town-missions-tree` design 14). The tab needs a hammer for "Make a hammer"
and a laid course of stone for "Lay stone". These are 16 x 16 UI icons in the
item set's manner, drawn with early_power_icons.py's kit (a ramp lit from the
top left and the 1 px dark outline UI icons keep; CLAUDE.md keeps outlines to
UI icons), for the mockup only and labelled there as stand-ins: the game's
own stone hammer comes from `tools/art/hammer_icons.py` (`hammers` design 12)
when it is built.

The mallet is the game's own icon (`assets/items/goods/mallet.png`, drawn by
planner_icons.py), copied into the mockup's item folder unchanged. The well,
the water bucket, the stone wall and the wall tower are already there
(infrastructure_icons.py and the game's set).

    python3 tools/art/carpentry_paths_icons.py
"""

import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from early_power_icons import OUT, draw, line, px, rect  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


HAMMER = [
    "................",
    "......Ss........",
    ".....SSss.......",
    "....SSsssz......",
    "....SsssszZ.....",
    ".....sssTzzZ....",
    "......sTtzzZ....",
    ".......tWzZ.....",
    "......Wv.zZ.....",
    ".....Wv.........",
    "....Wv..........",
    "...Wv...........",
    "..Wv............",
    ".Wv.............",
    ".v..............",
    "................",
]


def stone_hammer(d):
    # a stone head lashed with rope across a planks' wood handle, lit from the top left
    for y, row in enumerate(HAMMER):
        for x, ch in enumerate(row):
            if ch == "Z":
                px(d, [(x, y)], "z")
            elif ch != ".":
                px(d, [(x, y)], ch)


def stone_course(d):
    # a course of dressed stone laid on its bed, and the next course begun
    rect(d, (1, 8, 14, 14), "s")
    rect(d, (1, 8, 14, 10), "S")
    line(d, (1, 11), (14, 11), "z")
    line(d, (1, 14), (14, 14), "z")
    for x in (5, 10):
        line(d, (x, 8), (x, 10), "z")
    for x in (3, 8, 12):
        line(d, (x, 12), (x, 13), "z")
    rect(d, (2, 3, 10, 7), "S")
    line(d, (2, 7), (10, 7), "z")
    line(d, (6, 3), (6, 7), "z")
    line(d, (10, 4), (10, 7), "s")
    px(d, [(3, 4), (7, 4), (2, 9), (6, 9), (11, 9)], "f")


ICONS = {
    "stone-hammer": stone_hammer,
    "stone-course": stone_course,
}

if __name__ == "__main__":
    for name, fn in ICONS.items():
        draw(name, fn)
    shutil.copyfile(ROOT / "assets/items/goods/mallet.png", OUT / "mallet.png")
    print(f"{len(ICONS)} icons and the game's mallet in {OUT}")
