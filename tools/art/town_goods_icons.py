"""Item icons for the town's building goods (`town-growth` design 14.5):
cloth (a folded bolt of linen), glass (a pane in a lead came) and iron
fittings (a strap hinge and a bracket; no nails, owner G26).

16 x 16 UI icons in the item set's manner: a ramp lit from the top left and
the 1 px dark outline UI icons keep (CLAUDE.md keeps outlines to UI icons).
Drawn into the game's item set, assets/items/goods.

    python3 tools/art/town_goods_icons.py
"""

from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "assets/items/goods"
OUTLINE = (42, 26, 16, 255)

C = {
    "F": (246, 238, 220), "f": (214, 200, 172), "d": (170, 152, 120),  # linen
    "A": (200, 232, 248), "a": (140, 190, 222), "c": (240, 252, 255),  # glass
    "L": (110, 112, 120), "l": (74, 76, 84),  # lead came
    "I": (184, 192, 200), "i": (122, 132, 144), "j": (74, 82, 92),  # iron
}


def rect(d, box, col):
    d.rectangle(box, fill=C[col] + (255,))


def px(d, pts, col):
    for p in pts:
        d.point(p, fill=C[col] + (255,))


def outlined(im):
    a = im.split()[3].load()
    out = Image.new("RGBA", im.size, (0, 0, 0, 0))
    po = out.load()
    w, h = im.size
    for y in range(h):
        for x in range(w):
            if a[x, y]:
                continue
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                X, Y = x + dx, y + dy
                if 0 <= X < w and 0 <= Y < h and a[X, Y]:
                    po[x, y] = OUTLINE
                    break
    out.alpha_composite(im)
    return out


def cloth():
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    # A folded bolt: three layers stepping down to the right.
    rect(d, (2, 4, 13, 6), "F")
    rect(d, (2, 7, 13, 9), "f")
    rect(d, (2, 10, 13, 12), "F")
    px(d, [(13, 6), (13, 9), (13, 12), (2, 9)], "d")
    for x in range(3, 13, 3):
        px(d, [(x, 5), (x + 1, 8), (x, 11)], "d")
    return outlined(im)


def glass():
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    rect(d, (3, 2, 12, 13), "L")
    rect(d, (4, 3, 11, 12), "A")
    rect(d, (8, 3, 8, 12), "l")
    rect(d, (4, 8, 11, 8), "l")
    px(d, [(5, 4), (6, 4), (5, 5), (9, 9), (10, 9)], "c")
    px(d, [(11, 12), (7, 12), (11, 7)], "a")
    return outlined(im)


def fittings():
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    # A strap hinge across the top, a bracket below.
    rect(d, (1, 3, 12, 5), "I")
    rect(d, (12, 2, 14, 6), "i")
    px(d, [(3, 4), (7, 4), (10, 4)], "j")
    px(d, [(1, 5), (2, 5), (11, 5)], "i")
    rect(d, (3, 8, 5, 14), "I")
    rect(d, (3, 12, 12, 14), "I")
    px(d, [(5, 9), (5, 10), (5, 11), (12, 14), (4, 14), (6, 13), (10, 13)], "i")
    px(d, [(4, 10), (8, 13)], "j")
    return outlined(im)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, draw in (("cloth", cloth), ("glass", glass), ("iron-fittings", fittings)):
        draw().save(OUT / f"{name}.png")
        print("wrote", OUT / f"{name}.png")


if __name__ == "__main__":
    main()
