"""Art for M20's SMELTING tab (docs/mockups/industry.html#smelting).

`openspec/changes/advanced-smelting`: steel from iron and coal, glass from
sand, plate, wire, cloth, tar, rubber, control boards and the lifting gases.

Writes docs/mockups/industry/smelting/:
  - game/<name>.png: the game's own art, copied byte for byte (settlement
    textures and item icons), listed in game/README.md;
  - <name>.png: new 16 px icons for what the game has no picture of yet
    (steel, plate, glass, cloth, tar, rubber, boards, gases, the new
    stations), in the item set's manner: a ramp lit from the top left and
    the 1 px dark outline only UI icons keep (CLAUDE.md);
  - tex_<name>.png: new 32 px tiling textures, no outlines, for the new
    stations' surfaces (steel plate, tar, glass melt, coal, rubber).
Everything is mockup-only, drawn in the game's palette.

    python3 tools/art/smelting_art.py
"""

import shutil
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs/mockups/industry/smelting"
OUTLINE = (42, 26, 16, 255)

C = {
    "W": (200, 149, 92), "w": (154, 106, 60), "v": (107, 70, 38),  # wood
    "S": (214, 208, 196), "s": (155, 149, 138), "z": (102, 97, 90),  # stone
    "I": (184, 192, 200), "i": (122, 132, 144), "j": (74, 82, 92),  # iron
    "N": (206, 216, 228), "n": (138, 152, 170), "m": (86, 98, 116),  # steel, blue-grey
    "K": (232, 150, 92), "k": (190, 100, 52), "q": (130, 64, 34),  # copper
    "G": (196, 232, 240), "g": (140, 196, 214), "h": (92, 150, 176),  # glass
    "F": (240, 228, 204), "f": (206, 188, 156), "e": (164, 144, 112),  # cloth
    "T": (58, 52, 50), "t": (34, 30, 30), "u": (92, 84, 78),  # tar, rubber
    "B": (96, 150, 80), "b": (60, 104, 54), "y": (230, 196, 90),  # board, solder
    "R": (210, 80, 60), "r": (150, 50, 40),  # red band
    "Y": (250, 214, 90), "o": (220, 160, 50),  # yellow band, flame
    "A": (110, 180, 240), "a": (60, 120, 200),  # water
    "D": (176, 92, 64), "d": (128, 62, 44), "x": (92, 46, 34),  # fire brick
    "O": (255, 196, 96), "P": (255, 140, 60),  # glow
    "L": (226, 214, 176), "l": (190, 172, 126),  # sand
}


def img():
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    return im, ImageDraw.Draw(im)


def P(d, box, col):
    d.rectangle(box, fill=C[col] + (255,))


def E(d, box, col):
    d.ellipse(box, fill=C[col] + (255,))


def Q(d, pts, col):
    d.polygon(pts, fill=C[col] + (255,))


def L(d, a, b, col, w=1):
    d.line([a, b], fill=C[col] + (255,), width=w)


def dot(d, x, y, col):
    d.point((x, y), fill=C[col] + (255,))


def outlined(im):
    a = im.split()[3]
    out = Image.new("RGBA", im.size, (0, 0, 0, 0))
    w, h = im.size
    pa, po = a.load(), out.load()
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


def ingot(d, hi, mid, lo):
    Q(d, [(2, 9), (5, 6), (14, 6), (11, 9)], hi)
    Q(d, [(2, 9), (11, 9), (11, 13), (2, 13)], mid)
    Q(d, [(11, 9), (14, 6), (14, 10), (11, 13)], lo)
    L(d, (4, 8), (10, 8), hi)


def icon_steel_ingot():
    im, d = img()
    ingot(d, "N", "n", "m")
    dot(d, 5, 7, "N")
    return im


def icon_steel_plate():
    im, d = img()
    Q(d, [(1, 10), (6, 5), (15, 5), (10, 10)], "N")
    Q(d, [(1, 10), (10, 10), (10, 12), (1, 12)], "n")
    Q(d, [(10, 10), (15, 5), (15, 7), (10, 12)], "m")
    for x, y in ((5, 8), (8, 6), (11, 7)):
        dot(d, x, y, "m")
    return im


def icon_glass():
    im, d = img()
    P(d, (3, 2, 12, 13), "g")
    P(d, (4, 3, 11, 12), "G")
    L(d, (5, 10), (9, 4), "g")
    L(d, (7, 11), (10, 7), "g")
    P(d, (3, 13, 12, 13), "h")
    return im


def icon_cloth():
    im, d = img()
    P(d, (2, 4, 13, 12), "f")
    P(d, (2, 4, 13, 7), "F")
    E(d, (10, 4, 14, 12), "e")
    E(d, (11, 6, 13, 10), "f")
    for y in (8, 10):
        L(d, (3, y), (9, y), "e")
    return im


def icon_tar():
    im, d = img()
    P(d, (3, 5, 12, 13), "j")
    P(d, (4, 6, 11, 12), "i")
    E(d, (3, 3, 12, 7), "t")
    E(d, (5, 4, 9, 5), "u")
    L(d, (3, 9), (12, 9), "j")
    return im


def icon_rubber():
    im, d = img()
    Q(d, [(2, 8), (6, 4), (14, 4), (10, 8)], "u")
    Q(d, [(2, 8), (10, 8), (10, 13), (2, 13)], "T")
    Q(d, [(10, 8), (14, 4), (14, 9), (10, 13)], "t")
    return im


def icon_board():
    im, d = img()
    P(d, (1, 3, 14, 12), "b")
    P(d, (2, 4, 13, 11), "B")
    for x0, y0, x1, y1 in ((3, 5, 8, 5), (8, 5, 8, 9), (4, 9, 12, 9), (11, 6, 11, 9)):
        L(d, (x0, y0), (x1, y1), "K")
    P(d, (5, 6, 7, 8), "t")
    P(d, (9, 6, 10, 7), "j")
    for x, y in ((3, 5), (12, 9), (8, 9)):
        dot(d, x, y, "y")
    return im


def tank(band):
    im, d = img()
    P(d, (4, 3, 11, 14), "i")
    P(d, (5, 3, 8, 14), "I")
    E(d, (4, 1, 11, 5), "I")
    P(d, (6, 0, 9, 2), "j")
    P(d, (4, 7, 11, 9), band)
    return im


def icon_hot_air():
    im, d = img()
    E(d, (2, 0, 13, 10), "R")
    for x in (5, 8, 11):
        L(d, (x, 1), (x - 1 if x < 8 else x + 1 if x > 8 else x, 9), "Y")
    Q(d, [(5, 9), (10, 9), (9, 11), (6, 11)], "r")
    L(d, (6, 11), (6, 13), "w")
    L(d, (9, 11), (9, 13), "w")
    P(d, (5, 13, 10, 15), "W")
    return im


def icon_coke():
    im, d = img()
    # porous grey lumps: coal baked, lighter and pitted
    E(d, (1, 7, 8, 14), "s")
    E(d, (6, 5, 14, 13), "z")
    E(d, (4, 9, 11, 15), "s")
    for x, y in ((3, 10), (5, 12), (8, 7), (10, 9), (12, 10), (7, 12), (9, 13)):
        dot(d, x, y, "t")
    for x, y in ((2, 9), (7, 6), (5, 10)):
        dot(d, x, y, "S")
    return im


def icon_steel_bar():
    im, d = img()
    # three long bars, stacked
    for i, y in enumerate((10, 7, 4)):
        x0 = 1 + i
        Q(d, [(x0, y + 2), (x0 + 2, y), (x0 + 13, y), (x0 + 11, y + 2)], "N")
        P(d, (x0, y + 2, x0 + 11, y + 3), "n")
        L(d, (x0 + 11, y + 2), (x0 + 13, y), "m")
    return im


def icon_coke_oven():
    im, d = img()
    # a brick beehive with a glowing door
    E(d, (1, 3, 14, 18), "d")
    E(d, (2, 4, 13, 17), "D")
    for y in (7, 10, 13):
        L(d, (3, y), (12, y), "x")
    P(d, (5, 10, 10, 15), "j")
    P(d, (6, 11, 9, 15), "P")
    dot(d, 7, 12, "O")
    P(d, (7, 1, 8, 4), "x")
    return im


def icon_blast_furnace():
    im, d = img()
    # a tapered stone stack, a tap hole glowing, a bellows at its foot
    Q(d, [(3, 15), (12, 15), (10, 2), (5, 2)], "z")
    Q(d, [(4, 15), (11, 15), (9, 3), (6, 3)], "s")
    P(d, (5, 0, 10, 2), "z")
    for y in (5, 9):
        L(d, (5, y), (10, y), "z")
    P(d, (6, 11, 9, 14), "j")
    P(d, (7, 12, 8, 14), "P")
    Q(d, [(0, 11), (4, 12), (4, 14), (0, 15)], "w")
    L(d, (0, 13), (3, 13), "v")
    return im


def icon_adv_blast_furnace():
    im, d = img()
    # a tall brick-lined stack with two domed hot-blast stoves beside it
    Q(d, [(4, 15), (10, 15), (9, 1), (5, 1)], "d")
    Q(d, [(5, 15), (9, 15), (8, 2), (6, 2)], "D")
    for y in (4, 7, 10):
        L(d, (5, y), (9, y), "x")
    P(d, (6, 12, 8, 14), "P")
    for x0 in (10, 13):
        P(d, (x0, 6, x0 + 2, 15), "i")
        E(d, (x0, 4, x0 + 2, 8), "I")
    P(d, (0, 10, 3, 15), "j")
    E(d, (0, 10, 3, 13), "i")
    dot(d, 1, 11, "Y")
    return im


def icon_hydro_dam():
    im, d = img()
    # a battered stone wall holding water, the spill below, a power mast
    P(d, (0, 2, 15, 6), "a")
    L(d, (0, 2), (15, 2), "A")
    Q(d, [(0, 6), (15, 6), (15, 10), (0, 10)], "s")
    Q(d, [(0, 10), (15, 10), (15, 12), (0, 12)], "z")
    for x in (3, 7, 11):
        L(d, (x, 6), (x, 11), "z")
    P(d, (0, 12, 15, 15), "A")
    L(d, (6, 12), (6, 15), "G")
    L(d, (9, 12), (9, 15), "G")
    P(d, (12, 0, 12, 6), "j")
    L(d, (10, 1), (14, 1), "Y")
    return im


def icon_power():
    im, d = img()
    Q(d, [(9, 0), (3, 9), (7, 9), (5, 15), (13, 5), (9, 5), (11, 0)], "Y")
    L(d, (9, 1), (5, 8), "y")
    return im


def icon_river():
    im, d = img()
    P(d, (0, 4, 15, 12), "a")
    for y in (5, 8, 11):
        for x in range(0, 16, 4):
            L(d, (x + (y % 2), y), (x + 2 + (y % 2), y - 1), "A")
    L(d, (0, 4), (15, 4), "b")
    L(d, (0, 12), (15, 12), "b")
    return im


def icon_coal_plant():
    im, d = img()
    # a steel shed with a chimney and a smoke puff, a power mast
    P(d, (1, 8, 11, 15), "n")
    P(d, (1, 8, 11, 9), "N")
    for x in (3, 6, 9):
        P(d, (x, 11, x + 1, 12), "O")
    P(d, (8, 2, 10, 8), "j")
    E(d, (7, 0, 12, 3), "u")
    P(d, (13, 4, 13, 15), "j")
    L(d, (12, 5), (14, 5), "Y")
    P(d, (1, 14, 11, 15), "m")
    return im


def icon_glass_kiln():
    im, d = img()
    E(d, (2, 2, 13, 16), "d")
    E(d, (3, 3, 12, 15), "D")
    E(d, (5, 9, 10, 15), "O")
    E(d, (6, 11, 9, 15), "P")
    P(d, (6, 0, 9, 3), "x")
    return im


def icon_rolling_mill():
    im, d = img()
    P(d, (1, 2, 3, 14), "j")
    P(d, (12, 2, 14, 14), "j")
    E(d, (3, 3, 12, 8), "i")
    E(d, (3, 8, 12, 13), "i")
    L(d, (4, 5), (11, 5), "I")
    L(d, (4, 10), (11, 10), "I")
    P(d, (0, 7, 15, 8), "N")
    Q(d, [(13, 0), (15, 0), (14, 2), (15, 2), (12, 5), (13, 3), (12, 3)], "Y")
    return im


def icon_wire_drawer():
    im, d = img()
    P(d, (1, 9, 14, 13), "w")
    P(d, (2, 9, 13, 10), "W")
    E(d, (8, 2, 14, 8), "k")
    E(d, (10, 4, 12, 6), "q")
    P(d, (2, 6, 5, 9), "j")
    L(d, (5, 7), (9, 5), "K")
    return im


def icon_loom():
    im, d = img()
    for x in (2, 13):
        P(d, (x, 1, x + 1, 15), "w")
    P(d, (2, 1, 14, 2), "v")
    P(d, (2, 12, 14, 13), "v")
    for x in range(4, 13, 2):
        L(d, (x, 3), (x, 11), "f")
    P(d, (4, 7, 12, 11), "F")
    return im


def icon_tar_kiln():
    im, d = img()
    Q(d, [(1, 15), (5, 3), (10, 3), (14, 15)], "s")
    Q(d, [(3, 15), (6, 5), (9, 5), (12, 15)], "S")
    P(d, (6, 11, 9, 15), "t")
    P(d, (11, 12, 14, 15), "T")
    return im


def icon_electrolyser():
    im, d = img()
    P(d, (1, 7, 9, 14), "g")
    P(d, (2, 8, 8, 13), "A")
    for x in (3, 6):
        P(d, (x, 2, x + 1, 10), "j")
    L(d, (4, 2), (12, 2), "K")
    P(d, (10, 4, 14, 14), "i")
    P(d, (10, 8, 14, 9), "R")
    return im


def icon_gas_well():
    im, d = img()
    Q(d, [(3, 15), (7, 1), (8, 1), (12, 15)], "j")
    Q(d, [(5, 15), (7, 4), (8, 4), (10, 15)], "i")
    P(d, (1, 13, 14, 15), "s")
    P(d, (6, 10, 9, 13), "Y")
    return im


def icon_mixed_ore():
    im, d = img()
    E(d, (2, 4, 13, 14), "z")
    E(d, (3, 5, 12, 13), "s")
    for x, y, c in ((5, 7, "K"), (9, 9, "I"), (6, 11, "q"), (10, 6, "t")):
        P(d, (x, y, x + 1, y + 1), c)
    return im


def icon_sand():
    im, d = img()
    Q(d, [(1, 13), (6, 6), (9, 5), (14, 13)], "l")
    Q(d, [(3, 13), (7, 7), (9, 7), (12, 13)], "L")
    for x, y in ((6, 10), (9, 9), (10, 12)):
        dot(d, x, y, "l")
    return im


def icon_part(kind):
    im, d = img()
    if kind == "aircraft":
        Q(d, [(1, 8), (14, 6), (14, 9), (1, 10)], "n")
        Q(d, [(6, 2), (9, 2), (10, 14), (5, 14)], "N")
        P(d, (6, 4, 9, 6), "G")
    elif kind == "airship":
        E(d, (1, 3, 14, 10), "F")
        E(d, (2, 4, 13, 8), "f")
        P(d, (6, 10, 9, 13), "W")
    else:
        Q(d, [(1, 6), (15, 6), (12, 12), (4, 12)], "W")
        P(d, (1, 6, 15, 7), "v")
        P(d, (7, 1, 8, 6), "v")
        Q(d, [(8, 1), (13, 5), (8, 5)], "F")
    return im


ICONS = {
    "steel-ingot": icon_steel_ingot, "steel-plate": icon_steel_plate, "glass": icon_glass,
    "cloth": icon_cloth, "tar": icon_tar, "rubber": icon_rubber, "control-board": icon_board,
    "hydrogen": lambda: tank("R"), "helium": lambda: tank("Y"), "hot-air": icon_hot_air,
    "coke": icon_coke, "steel-bar": icon_steel_bar, "coke-oven": icon_coke_oven,
    "blast-furnace": icon_blast_furnace, "adv-blast-furnace": icon_adv_blast_furnace,
    "hydro-dam": icon_hydro_dam, "coal-plant": icon_coal_plant, "power": icon_power, "river": icon_river, "glass-kiln": icon_glass_kiln, "rolling-mill": icon_rolling_mill,
    "wire-drawer": icon_wire_drawer, "loom": icon_loom, "tar-kiln": icon_tar_kiln,
    "electrolyser": icon_electrolyser, "gas-well": icon_gas_well, "mixed-ore": icon_mixed_ore,
    "sand": icon_sand, "aircraft-parts": lambda: icon_part("aircraft"),
    "airship-parts": lambda: icon_part("airship"), "ship-blocks": lambda: icon_part("ship"),
}


def hashn(x, y, s):
    v = (x * 374761393 + y * 668265263 + s * 2246822519) & 0xFFFFFFFF
    v = ((v ^ (v >> 13)) * 1274126177) & 0xFFFFFFFF
    return (v ^ (v >> 16)) / 0xFFFFFFFF


def tex(name, base, alt, dark, s, size=32, streak=False):
    im = Image.new("RGBA", (size, size))
    p = im.load()
    for y in range(size):
        for x in range(size):
            n = hashn(x // (1 if streak else 2), y // 2 if streak else y // 2, s)
            c = base if n < 0.6 else alt if n < 0.88 else dark
            p[x, y] = C[c] + (255,)
    return im


def tex_steel():
    im = tex("steel", "n", "N", "m", 1)
    d = ImageDraw.Draw(im)
    for y in (0, 16):
        d.line([(0, y), (31, y)], fill=C["m"] + (255,))
    for x, y in ((2, 3), (29, 3), (2, 19), (29, 19), (15, 3), (15, 19)):
        d.point((x, y), fill=C["N"] + (255,))
        d.point((x + 1, y + 1), fill=C["m"] + (255,))
    return im


def tex_tar():
    im = tex("tar", "T", "t", "t", 2)
    d = ImageDraw.Draw(im)
    for x, y in ((6, 5), (20, 12), (11, 24), (26, 27)):
        d.point((x, y), fill=C["u"] + (255,))
    return im


def tex_glassmelt():
    return tex("glassmelt", "O", "P", "o", 3)


def tex_coal():
    im = Image.new("RGBA", (32, 32))
    p = im.load()
    for y in range(32):
        for x in range(32):
            n = hashn(x // 3, y // 3, 4)
            k = hashn(x, y, 5)
            c = (40, 38, 40) if n < 0.5 else (58, 56, 60) if n < 0.85 else (24, 22, 26)
            if k > 0.97:
                c = (96, 96, 104)
            p[x, y] = c + (255,)
    return im


def tex_rubber():
    return tex("rubber", "u", "T", "t", 6)


TEXTURES = {"tex_steel": tex_steel, "tex_tar": tex_tar, "tex_glassmelt": tex_glassmelt, "tex_coal": tex_coal, "tex_rubber": tex_rubber}

# The game's own art, copied byte for byte.
GAME = {
    "brickdark": "assets/textures/settlement/brickdark.png",
    "iron": "assets/textures/settlement/iron.png",
    "anvil": "assets/textures/settlement/anvil.png",
    "forgefire": "assets/textures/settlement/forgefire.png",
    "embers": "assets/textures/settlement/embers.png",
    "cloth": "assets/textures/settlement/cloth.png",
    "cloth2": "assets/textures/settlement/cloth2.png",
    "sailcloth": "assets/textures/settlement/sailcloth.png",
    "wool": "assets/textures/settlement/wool.png",
    "linen": "assets/textures/settlement/linen.png",
    "sand": "assets/textures/settlement/sand.png",
    "clay": "assets/textures/settlement/clay.png",
    "plaster": "assets/textures/settlement/plaster.png",
    "plank": "assets/textures/settlement/plank.png",
    "timber": "assets/textures/settlement/timber.png",
    "rope": "assets/textures/settlement/rope.png",
    "hide": "assets/textures/settlement/hide.png",
    "still_water": "assets/textures/settlement/still_water.png",
    "basalt": "assets/textures/settlement/basalt.png",
    "fieldstone": "assets/textures/settlement/fieldstone.png",
    "cobble": "assets/textures/settlement/cobble.png",
    "boards": "assets/textures/settlement/boards.png",
    "icon-iron-ingot": "assets/items/goods/iron-ingot.png",
    "icon-copper-ingot": "assets/items/goods/copper-ingot.png",
    "icon-coal": "assets/items/goods/coal.png",
    "icon-wool": "assets/items/goods/wool.png",
    "icon-fibre": "assets/items/goods/fibre.png",
    "icon-log": "assets/items/goods/log.png",
    "icon-leather": "assets/items/goods/leather.png",
    "icon-copper-wire": "assets/items/goods/copper-wire.png",
    "icon-tin-ore": "assets/items/goods/tin-ore.png",
    "icon-bronze-ingot": "assets/items/goods/bronze-ingot.png",
    "icon-water-bucket": "assets/items/goods/water-bucket.png",
    "icon-forge": "assets/items/stations/forge.png",
    "icon-workbench": "assets/items/stations/workbench.png",
}


def main():
    (OUT / "game").mkdir(parents=True, exist_ok=True)
    for name, f in ICONS.items():
        outlined(f()).resize((32, 32), Image.NEAREST).save(OUT / f"{name}.png")
    for name, f in TEXTURES.items():
        f().save(OUT / f"{name}.png")
    lines = ["# The game's own art, copied byte for byte by tools/art/smelting_art.py", ""]
    for name, src in GAME.items():
        shutil.copyfile(ROOT / src, OUT / "game" / f"{name}.png")
        lines.append(f"- `{name}.png` from `{src}`")
    (OUT / "game" / "README.md").write_text("\n".join(lines) + "\n")
    print(f"{len(ICONS)} icons, {len(TEXTURES)} textures, {len(GAME)} game copies in {OUT}")


if __name__ == "__main__":
    main()
