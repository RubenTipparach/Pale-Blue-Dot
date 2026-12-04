"""The aircraft parts' goods icons (vehicle-yards design 15, task 8.3).

Each of the 21 parts an aircraft or airship is built of is a good in the
pack, `part-<code>` (pbd_core::vehicle::aircraft::PlanePart::good). Their
16 x 16 UI icons are the M24 page's own 32 x 32 part icons
(docs/mockups/hangar/<icon>.png, drawn by tools/art/hangar_art.py in the
livery's base colour) reduced by half: each 2 x 2 block takes its most
common opaque colour when at least two of its pixels are opaque, and the
UI icons' 1 px dark outline (CLAUDE.md keeps outlines to UI icons) is drawn
again round the result. The two materials the parts need, rubber and the
control board, are drawn here in the same manner.

    python3 tools/art/aircraft_part_icons.py

Writes assets/items/goods/part-<code>.png, rubber.png and control-board.png.
"""

from collections import Counter
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "docs/mockups/hangar"
OUT = ROOT / "assets/items/goods"
OUTLINE = (42, 26, 16, 255)

# The good's code and the page's icon it is reduced from.
PARTS = [
    ("cockpit", "cockpit"),
    ("fuselage", "fuselage"),
    ("prop-engine", "prop"),
    ("jet", "jet"),
    ("wing", "wing"),
    ("tailplane", "tailplane"),
    ("fin", "fin"),
    ("rotor-mast", "rotor"),
    ("tail-rotor", "tail-rotor"),
    ("tilt-nacelle", "nacelle"),
    ("landing-gear", "gear"),
    ("float", "float"),
    ("fuel-tank", "fuel"),
    ("cargo-pod", "cargo"),
    ("utility-pod", "utility"),
    ("gas-cell", "gas-cell"),
    ("gondola", "gondola"),
    ("engine-pod", "engine-pod"),
    ("airship-fin", "airship-fin"),
    ("ballast-tank", "ballast"),
    ("mooring-cone", "mooring-cone"),
]


def dark(c):
    """The page's own outline pixels: near black."""
    return c[3] > 0 and sum(c[:3]) < 160


def reduce(src):
    """Halve a 32 px icon: each 2 x 2 block's most common opaque fill
    colour (outline pixels set aside), then the outline drawn again."""
    src = src.convert("RGBA")
    w, h = src.size
    out = Image.new("RGBA", (w // 2, h // 2), (0, 0, 0, 0))
    px = src.load()
    for y in range(h // 2):
        for x in range(w // 2):
            block = [px[2 * x + i, 2 * y + j] for i in (0, 1) for j in (0, 1)]
            opaque = [c for c in block if c[3] > 0]
            if len(opaque) < 2:
                continue
            fill = [c for c in opaque if not dark(c)] or opaque
            out.putpixel((x, y), Counter(fill).most_common(1)[0][0])
    return outline(out)


def outline(img):
    """A 1 px outline round the opaque pixels: a transparent pixel beside
    one, and any opaque pixel on the icon's rim."""
    w, h = img.size
    px = img.load()
    solid = {(x, y) for y in range(h) for x in range(w) if px[x, y][3] > 0}
    edge = set()
    for (x, y) in solid:
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (x + dx, y + dy)
            if n not in solid:
                if 0 <= n[0] < w and 0 <= n[1] < h:
                    edge.add(n)
                else:
                    edge.add((x, y))
    for p in edge:
        px[p] = OUTLINE
    return img


def rubber():
    """A coiled black rubber sheet, lit from the top left."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse((2, 3, 13, 13), fill=(62, 58, 56, 255))
    d.ellipse((4, 5, 11, 11), fill=(40, 37, 36, 255))
    d.ellipse((6, 7, 9, 9), fill=(86, 80, 76, 255))
    d.arc((2, 3, 13, 13), 200, 290, fill=(120, 112, 104, 255))
    return outline(img)


def control_board():
    """A green board with copper traces and a dark chip."""
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rectangle((2, 3, 13, 12), fill=(70, 130, 70, 255))
    d.line((2, 3, 13, 3), fill=(110, 170, 90, 255))
    d.rectangle((6, 6, 9, 9), fill=(40, 34, 30, 255))
    for y in (5, 8, 11):
        d.line((3, y, 5, y), fill=(232, 150, 92, 255))
        d.line((10, y, 12, y), fill=(232, 150, 92, 255))
    d.point((7, 6), fill=(122, 132, 144, 255))
    return outline(img)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for code, icon in PARTS:
        reduce(Image.open(SRC / f"{icon}.png")).save(OUT / f"part-{code}.png")
    rubber().save(OUT / "rubber.png")
    control_board().save(OUT / "control-board.png")
    print(f"wrote {len(PARTS) + 2} icons to {OUT}")


if __name__ == "__main__":
    main()
