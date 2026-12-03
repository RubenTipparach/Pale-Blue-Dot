"""The hex ship's block goods' icons (vehicle-yards task 11.1).

Each of the 28 blocks a ship is built of is a good in the pack,
`ship-<block>` (pbd_core::vehicle::hex_ship::Block::good). These are its
16 x 16 UI icons in the item set's manner: a ramp lit from the top left
and the 1 px dark outline that UI icons keep (CLAUDE.md keeps outlines to
UI icons). The structural blocks are drawn as a hex cell seen from above
and the side, in their material; the fittings and machinery as what they
are.

    python3 tools/art/ship_block_icons.py

Writes assets/items/goods/ship-<block>.png.
"""

from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "assets/items/goods"
OUTLINE = (42, 26, 16, 255)

C = {
    "W": (200, 149, 92), "w": (154, 106, 60), "v": (107, 70, 38),  # wood
    "D": (222, 182, 120), "d": (176, 132, 78),  # deck planks
    "S": (214, 208, 196), "s": (155, 149, 138), "z": (102, 97, 90),  # stone
    "I": (184, 192, 200), "i": (122, 132, 144), "j": (74, 82, 92),  # iron
    "K": (232, 150, 92), "k": (190, 100, 52), "q": (130, 64, 34),  # copper
    "F": (246, 238, 220), "f": (214, 200, 172),  # canvas
    "T": (40, 34, 30), "t": (70, 60, 52),  # tar, coal
    "O": (255, 214, 96), "o": (240, 150, 40), "e": (255, 246, 190),  # light
    "R": (196, 72, 52), "r": (140, 46, 36),  # red paint
    "G": (110, 170, 90), "g": (70, 120, 60),  # green
    "A": (110, 180, 240), "a": (60, 120, 200),  # glass, charge
    "Y": (230, 200, 70), "y": (170, 140, 40),  # warning yellow
    "H": (150, 98, 60), "h": (104, 66, 40),  # rope
}


def px(d, pts, col):
    for x, y in pts:
        d.point((x, y), fill=C[col] + (255,))


def line(d, a, b, col, w=1):
    d.line([a, b], fill=C[col] + (255,), width=w)


def poly(d, pts, col):
    d.polygon(pts, fill=C[col] + (255,))


def rect(d, box, col):
    d.rectangle(box, fill=C[col] + (255,))


def ell(d, box, col):
    d.ellipse(box, fill=C[col] + (255,))


def outlined(im):
    a = im.split()[3]
    out = Image.new("RGBA", im.size, (0, 0, 0, 0))
    w, h = im.size
    pa = a.load()
    po = out.load()
    for y in range(h):
        for x in range(w):
            if pa[x, y]:
                continue
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                X, Y = x + dx, y + dy
                if 0 <= X < w and 0 <= Y < h and pa[X, Y]:
                    po[x, y] = OUTLINE
                    break
    out.alpha_composite(im)
    return out


def cell(d, top, side, dark, tall=5):
    """A hex cell from above and the side: its top face and its two front
    faces, lit from the top left."""
    y0 = 3
    poly(d, [(3, y0 + 3), (8, y0), (13, y0 + 3), (8, y0 + 6)], top)
    poly(d, [(3, y0 + 3), (8, y0 + 6), (8, y0 + 6 + tall), (3, y0 + 3 + tall)], side)
    poly(d, [(8, y0 + 6), (13, y0 + 3), (13, y0 + 3 + tall), (8, y0 + 6 + tall)], dark)


def keel(d):
    cell(d, "W", "w", "v")
    line(d, (3, 11), (8, 14), "I")
    line(d, (8, 14), (13, 11), "i")
    px(d, [(5, 7), (8, 5)], "D")


def hull(d):
    cell(d, "W", "w", "v")
    line(d, (3, 8), (8, 11), "v")
    line(d, (8, 11), (13, 8), "q")
    px(d, [(6, 6)], "D")


def ballast(d):
    cell(d, "S", "s", "z")
    px(d, [(6, 5), (9, 6), (7, 7)], "z")
    px(d, [(5, 10), (11, 10)], "S")


def bulkhead(d):
    cell(d, "W", "w", "v")
    rect(d, (7, 4, 8, 14), "T")
    px(d, [(5, 6)], "D")


def deck(d):
    cell(d, "D", "d", "w", tall=3)
    for x in (5, 8, 11):
        line(d, (x - 1, 4 + (abs(8 - x) // 2)), (x + 1, 6 + (abs(8 - x) // 2)), "d")


def hold(d):
    cell(d, "w", "W", "v")
    rect(d, (6, 6, 10, 8), "T")
    px(d, [(6, 6)], "t")


def cabin(d):
    cell(d, "W", "w", "v")
    rect(d, (4, 9, 6, 11), "O")
    rect(d, (10, 9, 12, 11), "o")
    poly(d, [(3, 6), (8, 2), (13, 6), (8, 8)], "R")


def hatch(d):
    cell(d, "D", "d", "w", tall=3)
    poly(d, [(5, 6), (8, 4), (11, 6), (8, 8)], "v")
    px(d, [(8, 6)], "I")


def mast(d):
    rect(d, (7, 1, 8, 15), "W")
    line(d, (8, 1), (8, 15), "w")
    line(d, (3, 4), (12, 4), "v")
    px(d, [(7, 1), (8, 1)], "D")


def sail(d):
    line(d, (3, 2), (13, 2), "v")
    poly(d, [(3, 3), (13, 3), (12, 13), (4, 13)], "F")
    poly(d, [(9, 3), (13, 3), (12, 13), (9, 13)], "f")
    line(d, (4, 13), (12, 13), "f")
    line(d, (6, 6), (6, 11), "f")


def rudder(d):
    rect(d, (7, 1, 8, 6), "v")
    poly(d, [(5, 5), (11, 5), (12, 14), (6, 14)], "W")
    line(d, (11, 5), (12, 14), "w")
    px(d, [(8, 7), (8, 10)], "I")


def helm(d):
    ell(d, (3, 3, 13, 13), "w")
    ell(d, (5, 5, 11, 11), "v")
    ell(d, (6, 6, 10, 10), "W")
    ell(d, (7, 7, 9, 9), "I")
    for a, b in (((8, 1), (8, 15)), ((1, 8), (15, 8)), ((3, 3), (13, 13)), ((13, 3), (3, 13))):
        line(d, a, b, "w")
    ell(d, (7, 7, 9, 9), "I")


def capstan(d):
    rect(d, (5, 5, 11, 13), "w")
    rect(d, (5, 5, 7, 13), "W")
    ell(d, (4, 3, 12, 7), "W")
    line(d, (1, 5), (15, 5), "v")
    line(d, (5, 9), (11, 9), "H")


def rail(d):
    line(d, (1, 6), (15, 6), "W", 2)
    for x in (2, 6, 10, 14):
        line(d, (x, 7), (x, 13), "w")
    line(d, (1, 13), (15, 13), "v")


def lantern(d):
    line(d, (8, 1), (8, 3), "j")
    poly(d, [(5, 3), (11, 3), (12, 5), (4, 5)], "i")
    rect(d, (5, 5, 11, 12), "O")
    rect(d, (6, 6, 8, 10), "e")
    rect(d, (4, 12, 12, 13), "i")
    line(d, (5, 5), (5, 12), "j")
    line(d, (11, 5), (11, 12), "j")


def oar_bench(d):
    rect(d, (2, 8, 13, 10), "W")
    line(d, (2, 10), (13, 10), "w")
    rect(d, (3, 11, 4, 14), "v")
    rect(d, (11, 11, 12, 14), "v")
    line(d, (1, 3), (14, 8), "D")
    poly(d, [(12, 7), (15, 8), (14, 10)], "d")


def gangway(d):
    poly(d, [(1, 13), (13, 3), (15, 5), (3, 15)], "D")
    for k in range(3, 13, 3):
        line(d, (k, 14 - k + 1), (k + 2, 14 - k + 3), "d")
    line(d, (1, 11), (13, 1), "H")


def boiler(d):
    rect(d, (2, 4, 13, 13), "i")
    rect(d, (2, 4, 13, 6), "I")
    ell(d, (1, 4, 4, 13), "I")
    rect(d, (7, 8, 10, 11), "o")
    px(d, [(8, 9)], "e")
    rect(d, (10, 1, 11, 4), "j")


def turbine(d):
    rect(d, (1, 6, 14, 11), "j")
    poly(d, [(2, 4), (12, 6), (12, 11), (2, 13)], "I")
    poly(d, [(2, 4), (12, 6), (12, 7), (2, 6)], "S")
    for x in (4, 7, 10):
        line(d, (x, 6), (x, 11), "i")


def coal_bunker(d):
    cell(d, "i", "j", "j")
    poly(d, [(4, 6), (8, 3), (12, 6), (8, 8)], "T")
    px(d, [(6, 5), (9, 5), (8, 6)], "t")


def funnel(d):
    poly(d, [(5, 2), (11, 2), (12, 15), (4, 15)], "R")
    poly(d, [(9, 2), (11, 2), (12, 15), (10, 15)], "r")
    rect(d, (5, 2, 11, 4), "T")
    line(d, (4, 8), (12, 8), "T")


def diesel(d):
    rect(d, (2, 6, 13, 13), "G")
    rect(d, (2, 6, 13, 7), "g")
    for x in (4, 7, 10):
        rect(d, (x, 2, x + 1, 6), "i")
    rect(d, (13, 9, 15, 10), "j")
    px(d, [(3, 11), (12, 11)], "g")


def oil_tank(d):
    rect(d, (3, 3, 12, 14), "j")
    ell(d, (3, 1, 12, 5), "i")
    rect(d, (3, 7, 12, 9), "Y")
    rect(d, (6, 12, 9, 13), "t")


def reactor(d):
    ell(d, (2, 2, 13, 13), "i")
    ell(d, (4, 4, 11, 11), "Y")
    ell(d, (6, 6, 9, 9), "T")
    for p in ((7, 4), (4, 9), (10, 9)):
        px(d, [p], "y")
    px(d, [(3, 4)], "S")


def shielding(d):
    cell(d, "s", "z", "j")
    for y in (8, 11):
        line(d, (3, y), (8, y + 3), "i")
    px(d, [(6, 5), (10, 6)], "S")


def battery(d):
    rect(d, (2, 4, 13, 14), "j")
    rect(d, (2, 4, 13, 5), "i")
    rect(d, (4, 2, 5, 4), "K")
    rect(d, (10, 2, 11, 4), "i")
    rect(d, (5, 7, 10, 12), "a")
    rect(d, (5, 7, 7, 9), "A")


def motor(d):
    rect(d, (2, 4, 12, 12), "i")
    rect(d, (2, 4, 12, 5), "I")
    for x in (4, 6, 8, 10):
        line(d, (x, 6), (x, 11), "K")
    line(d, (12, 8), (15, 8), "I", 2)
    rect(d, (1, 12, 13, 14), "j")


def propeller(d):
    ell(d, (6, 6, 10, 10), "k")
    poly(d, [(8, 8), (4, 1), (2, 3)], "K")
    poly(d, [(8, 8), (15, 6), (14, 9)], "K")
    poly(d, [(8, 8), (5, 15), (8, 14)], "k")
    px(d, [(8, 8)], "q")
    px(d, [(4, 2)], "e")


BLOCKS = {
    "keel": keel, "hull": hull, "ballast": ballast, "bulkhead": bulkhead,
    "deck": deck, "hold": hold, "cabin": cabin, "hatch": hatch, "mast": mast,
    "sail": sail, "rudder": rudder, "helm": helm, "capstan": capstan,
    "rail": rail, "lantern": lantern, "oar-bench": oar_bench,
    "boiler": boiler, "turbine": turbine, "coal-bunker": coal_bunker,
    "funnel": funnel, "diesel": diesel, "oil-tank": oil_tank,
    "reactor": reactor, "shielding": shielding, "battery": battery,
    "motor": motor, "propeller": propeller, "gangway": gangway,
}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, fn in BLOCKS.items():
        im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
        fn(ImageDraw.Draw(im))
        outlined(im).save(OUT / f"ship-{name}.png")
    print(f"{len(BLOCKS)} icons in {OUT}")


if __name__ == "__main__":
    main()
