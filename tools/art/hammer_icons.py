"""Hammer icons (`hammers` design 12): the 16 px slot icons of the stone,
bronze and iron hammers, and each one's broken look, in the planner icons'
style (`planner_icons.py`, whose mallet they stand beside): flat tones lit
from the top left, a 1 px dark outline (icons are UI, CLAUDE.md), no
anti-aliasing. One drawing, held head up on the diagonal as the mallet is,
its head in each tier's ramp: the stone hammer a rounded hammerstone lashed
on with cord, the bronze and iron hammers a forged head with a worn bright
face and a cross peen. A broken hammer is the same with a crack through its
head and a split in its handle.

    python3 tools/art/hammer_icons.py            # writes the icons
    python3 tools/art/hammer_icons.py --sheet X  # also a contact sheet
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
GOODS = ROOT / "assets" / "items" / "goods"

OUTLINE = (22, 22, 18)
# The handle: the planks' ramp, as the mallet's.
WOOD = {
    "0": (65, 50, 44),
    "1": (114, 82, 68),
    "2": (171, 132, 101),
    "3": (207, 170, 129),
}
# Each head's ramp, dark to bright, and its worn face: stone's greys, the
# bronze ingot's warm gold-orange, the iron tools' greys.
HEADS = {
    "stone-hammer": [(74, 72, 68), (112, 110, 104), (150, 147, 140), (186, 183, 174)],
    "bronze-hammer": [(110, 62, 22), (170, 98, 34), (214, 138, 46), (250, 214, 128)],
    "iron-hammer": [(52, 56, 64), (98, 104, 112), (150, 156, 160), (214, 220, 222)],
}
# The stone hammer's cord lashing.
CORD = {"c": (156, 134, 94), "d": (185, 162, 122)}
CRACK = (28, 26, 22)

# A forged hammer, held head up: the face to the top right, the peen to the
# bottom left, the handle running down to the bottom left. `a` to `d` the
# head's ramp, dark to bright; `0` to `3` the handle's.
FORGED = [
    "................",
    "......dc........",
    ".....dbcc.......",
    ".....abbcc......",
    "......abbcc.....",
    ".......abbcc....",
    "......12abbc....",
    ".....12...ab....",
    "....12..........",
    "...12...........",
    "..12............",
    ".012............",
    ".01.............",
    "................",
    "................",
    "................",
]
# The stone hammer: a rounded hammerstone, its face paler, on the same
# handle, lashed with cord where the handle meets it.
STONE = [
    "................",
    ".......bcd......",
    "......bccdd.....",
    ".....abbccdc....",
    ".....abbbccc....",
    ".....aabbbcb....",
    "......aabbb.....",
    "......12aa......",
    ".....12.........",
    "....12..........",
    "...12...........",
    "..12............",
    ".012............",
    ".01.............",
    "................",
    "................",
]
# The crack through a broken head and the split in its handle, the same
# pixels on every tier.
CRACK_AT = [(8, 2), (8, 3), (9, 4), (9, 5), (3, 10), (2, 11)]


def paint(rows, head, cord):
    pal = dict(WOOD)
    pal.update({k: head[i] for i, k in enumerate("abcd")})
    if cord:
        # The lashing's cord in the stone hammer's waist, two tones.
        pal["d"] = head[3]
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    for y, row in enumerate(rows):
        assert len(row) == 16, (y, row)
        for x, ch in enumerate(row):
            if ch in pal:
                im.putpixel((x, y), pal[ch] + (255,))
    if cord:
        for x, y, ch in ((6, 7, "c"), (7, 7, "d"), (5, 8, "d"), (6, 8, "c")):
            im.putpixel((x, y), CORD[ch] + (255,))
    return im


def outline(im):
    """The 1 px outline round everything drawn."""
    px = im.load()
    out = im.copy()
    for y in range(16):
        for x in range(16):
            if px[x, y][3]:
                continue
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                u, v = x + dx, y + dy
                if 0 <= u < 16 and 0 <= v < 16 and px[u, v][3] and px[u, v][:3] != OUTLINE:
                    out.putpixel((x, y), OUTLINE + (255,))
                    break
    return out


def broken(im):
    """The broken look: a crack through the head and a split in the handle,
    drawn in the outline's dark where the icon has a pixel."""
    out = im.copy()
    for x, y in CRACK_AT:
        if out.getpixel((x, y))[3]:
            out.putpixel((x, y), CRACK + (255,))
    return out


def made():
    icons = {}
    for code, head in HEADS.items():
        stone = code == "stone-hammer"
        im = outline(paint(STONE if stone else FORGED, head, stone))
        icons[code] = im
        icons[f"{code}-broken"] = broken(im)
    return icons


def main(argv):
    icons = made()
    for name, im in icons.items():
        im.save(GOODS / f"{name}.png")
    if "--sheet" in argv:
        path = argv[argv.index("--sheet") + 1]
        mallet = Image.open(GOODS / "mallet.png").convert("RGBA")
        row = [mallet] + list(icons.values())
        sheet = Image.new("RGBA", (len(row) * 136, 136), (40, 38, 34, 255))
        for k, im in enumerate(row):
            big = im.resize((128, 128), Image.NEAREST)
            sheet.paste(big, (k * 136 + 4, 4), big)
        sheet.save(path)


if __name__ == "__main__":
    main(sys.argv[1:])
