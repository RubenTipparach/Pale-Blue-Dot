"""Broken-tool icons (`survival-mode` design 11, run 10): every wearer's
broken item, 16 px, made from its own slot icon so it reads as the same
tool: a dark crack zig-zagging across its opaque pixels, the pixels either
side of it a step darker, and the outline kept (icons are UI, CLAUDE.md).
The hammers keep the broken looks `hammer_icons.py` already draws.

The roster is the game's: the rod, shovel, pickaxe and axe at every tier
(steel draws from iron, the rod from its one icon), each melee weapon, the
bow, the straw, the mallet and each hammer. Writes
`assets/items/goods/broken-<tier>-<tool>.png` and `broken-<code>.png`.

    python tools/art/broken_icons.py
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
TOOLS = ROOT / "assets" / "items" / "tools"
GOODS = ROOT / "assets" / "items" / "goods"

TIERS = ["stone", "bronze", "iron", "steel"]
TOOLS_ROSTER = ["rod", "shovel", "pickaxe", "axe"]
GOODS_ROSTER = [
    "stone-spear",
    "bronze-spear",
    "iron-spear",
    "bronze-hunting-axe",
    "iron-hunting-axe",
    "bronze-sword",
    "iron-sword",
    "bow",
    "straw",
    "mallet",
    "stone-hammer",
    "bronze-hammer",
    "iron-hammer",
]
CRACK = (28, 26, 22, 255)
# The crack's path: from the top right to the bottom left, a step aside
# every two rows, so it crosses a diagonal tool's shaft and head.
PATH = [(11, 1), (11, 2), (10, 3), (10, 4), (9, 5), (8, 6), (8, 7), (7, 8),
        (7, 9), (6, 10), (5, 11), (5, 12), (4, 13), (4, 14)]


def darker(c, k=0.72):
    return (int(c[0] * k), int(c[1] * k), int(c[2] * k), c[3])


def crack(src: Image.Image) -> Image.Image:
    im = src.convert("RGBA").copy()
    px = im.load()
    for x, y in PATH:
        if px[x, y][3] == 0:
            continue
        px[x, y] = CRACK
        for dx in (-1, 1):
            nx = x + dx
            if 0 <= nx < 16 and px[nx, y][3] and px[nx, y] != CRACK:
                px[nx, y] = darker(px[nx, y])
    return im


def tool_source(tool: str, tier: str) -> Path:
    if tool == "rod":
        return TOOLS / "rod.png"
    return TOOLS / f"{'iron' if tier == 'steel' else tier}-{tool}.png"


def main() -> None:
    for tool in TOOLS_ROSTER:
        for tier in TIERS:
            out = GOODS / f"broken-{tier}-{tool}.png"
            crack(Image.open(tool_source(tool, tier))).save(out)
    for code in GOODS_ROSTER:
        drawn = GOODS / f"{code}-broken.png"
        src = Image.open(drawn) if drawn.exists() else crack(Image.open(GOODS / f"{code}.png"))
        src.convert("RGBA").save(GOODS / f"broken-{code}.png")


if __name__ == "__main__":
    main()
