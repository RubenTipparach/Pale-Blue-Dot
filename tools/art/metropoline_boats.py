#!/usr/bin/env python3
"""Bake Metropoline's boats and buoys (`intro-cutscene` design 52, the owner:
"maybe some buoys boats on the ocean so its not completely dark"): three
boats and three channel buoys in assets/models/props/metropoline_boats.glb
and its table metropoline_boats.ron, and their textures metro_boat.png and
metro_buoy.png with glow twins in assets/textures/settlement, with their
manifest rows.

CLAUDE.md, "Models are baked, not built in code": each is made once here and
the game only places it on the sea (`pbd_core::ecumenopolis::craft`,
`pbd_app::ecumenopolis`).

A boat is ONE lofted hull: a ring of twelve points at each station from the
stern (x = 0) to the bow (+x), the ring's lower half the hull under the
waterline (y = 0), its upper half the topsides, and where the boat has a
deckhouse the ring's top rising and drawing in (the cabin is the section
growing, never a box set on a deck). Normals are smooth round and along the
hull, hard only at the transom. A buoy is ONE lathed body: the float, its
shoulder narrowing into the mast, the mast flaring into the lamp's housing.

The textures are unwrapped round the body (u) and along it (v): a boat's
plating in the city's bronze and umber with a pale boot top and a dark
bottom, the deckhouse cream with a row of windows, the running lights (red
to port, green to starboard, a white masthead and stern light); a buoy's
float in its colour with a pale band, the mast dark, the lamp lit in its
colour. The glow twins are black but for the windows and the lights.

    python3 tools/art/metropoline_boats.py            # write the files
    python3 tools/art/metropoline_boats.py --check    # fail if any differs

Deterministic: fixed numbers, a fixed hash.
"""

import math
import re
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import metropoline_art as art  # noqa: E402
from wall_props import Mesh, glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "metropoline_boats.glb"
TABLE = ROOT / "assets" / "models" / "props" / "metropoline_boats.ron"
TEX = ROOT / "assets" / "textures" / "settlement"
MANIFEST = TEX / "manifest.ron"

N = 12  # points round a ring
BW, BH = 32, 64  # the boat texture: round the hull, along it
UW, UH = 48, 32  # the buoy texture: three buoys of 16 columns, top to foot

# Each boat: its stations from the stern (x = 0) to the bow, each
# (x, half beam, draught, freeboard, cabin): the hull's half width, how deep
# it sits, how high its sheer stands over the water, and how far its
# deckhouse rises over the sheer there. `p` is the section's squareness.
BOATS = {
    "boat_ferry": (3.0, [
        (0.0, 3.4, 1.6, 2.2, 0.0), (2.0, 3.9, 1.9, 2.3, 2.6), (9.0, 4.1, 2.0, 2.4, 5.2),
        (19.0, 4.0, 2.0, 2.5, 5.0), (24.0, 3.4, 1.8, 2.7, 2.4), (28.0, 1.9, 1.3, 3.0, 0.0),
        (30.0, 0.25, 0.4, 3.1, 0.0),
    ]),
    "boat_work": (2.6, [
        (0.0, 2.2, 1.4, 1.3, 0.0), (1.5, 2.5, 1.6, 1.4, 0.0), (5.0, 2.6, 1.7, 1.5, 2.8),
        (8.5, 2.4, 1.7, 1.7, 3.0), (11.5, 1.6, 1.4, 2.0, 0.0), (14.0, 0.2, 0.5, 2.2, 0.0),
    ]),
    "boat_cruiser": (2.2, [
        (0.0, 2.3, 0.9, 1.2, 0.0), (2.0, 2.6, 1.1, 1.3, 0.0), (6.0, 2.8, 1.2, 1.4, 1.6),
        (12.0, 2.6, 1.2, 1.5, 1.8), (16.0, 1.9, 1.0, 1.7, 0.6), (19.0, 0.9, 0.7, 1.9, 0.0),
        (20.5, 0.15, 0.3, 2.0, 0.0),
    ]),
}

# A buoy's profile (radius, height) from its foot to its lamp's top, m.
BUOY = [
    (0.0, -0.9), (0.7, -0.75), (1.15, -0.25), (1.2, 0.0), (1.1, 0.55), (0.6, 1.0),
    (0.28, 1.5), (0.17, 2.4), (0.17, 3.4), (0.42, 3.6), (0.40, 4.1), (0.0, 4.25),
]
BUOY_COLOURS = {
    "buoy_red": ((176, 52, 40), (255, 70, 54)),
    "buoy_green": ((44, 128, 70), (70, 255, 120)),
    "buoy_yellow": ((196, 160, 48), (255, 222, 90)),
}


def normalize(v):
    ln = math.sqrt(sum(c * c for c in v)) or 1.0
    return tuple(c / ln for c in v)


def ring(w, below, above, cabin, p):
    """A ring's points (y, z) round from starboard at the waterline (+z),
    over the deck to port and under the keel."""
    pts = []
    for k in range(N):
        a = 2.0 * math.pi * k / N
        c, s = math.cos(a), math.sin(a)
        z = math.copysign(abs(c) ** (2.0 / p), c) * w
        if s >= 0:
            y = above * s ** (2.0 / p) + cabin * s ** 4
            # the deckhouse draws in as it rises: the section's own top
            z *= 1.0 - 0.38 * (cabin / (above + cabin + 1e-6)) * s * s
        else:
            y = -below * (-s) ** (2.0 / p)
        pts.append((y, z))
    return pts


def boat(name, p, stations):
    m = Mesh(name, "metro_boat")
    length = stations[-1][0]
    rings = [[(x, y, z) for y, z in ring(w, d, f, c, p)] for x, w, d, f, c in stations]
    rows = len(rings)
    acc = [[[0.0, 0.0, 0.0] for _ in range(N)] for _ in range(rows)]
    for j in range(rows - 1):
        for k in range(N):
            a, b = rings[j][k], rings[j][(k + 1) % N]
            c, d = rings[j + 1][(k + 1) % N], rings[j + 1][k]
            e1 = [c[i] - a[i] for i in range(3)]
            e2 = [d[i] - b[i] for i in range(3)]
            n = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
            mid = [(a[i] + c[i]) / 2.0 for i in range(3)]
            if n[1] * mid[1] + n[2] * mid[2] < 0:
                n = tuple(-q for q in n)
            for jj, kk in ((j, k), (j, (k + 1) % N), (j + 1, k), (j + 1, (k + 1) % N)):
                for i in range(3):
                    acc[jj][kk][i] += n[i]
    ids = []
    for j in range(rows):
        row = []
        v = (1.0 - rings[j][0][0] / length) * (BH - 1.5) / BH + 0.5 / BH
        for k in range(N + 1):
            row.append(m.vert(rings[j][k % N], normalize(acc[j][k % N]), (k / N, v)))
        ids.append(row)
    for j in range(rows - 1):
        for k in range(N):
            m.quad(ids[j][k], ids[j][k + 1], ids[j + 1][k + 1], ids[j + 1][k])
    # the stem: the last ring drawn in to a point, smooth
    tip = m.vert((length + 0.6, stations[-1][3] * 0.6, 0.0), (1.0, 0.0, 0.0), (0.25, 0.25 / BH))
    for k in range(N):
        m.tri(ids[-1][k], ids[-1][k + 1], tip)
    # the transom: a flat face, its own hard normal
    centre = m.vert((0.0, 0.0, 0.0), (-1.0, 0.0, 0.0), (0.25, (BH - 0.5) / BH))
    face = [m.vert(rings[0][k % N], (-1.0, 0.0, 0.0), (k / N, (BH - 0.5) / BH)) for k in range(N + 1)]
    for k in range(N):
        m.tri(face[k], face[k + 1], centre)
    m.part = name
    return m


def buoy(name, col):
    """A lathed buoy about +y, its waterline at y = 0; u round it within its
    third of the texture, v from the lamp's top (0) to its foot (1)."""
    m = Mesh(name, "metro_buoy")
    sides = 10
    top, foot = BUOY[-1][1], BUOY[0][1]
    segs = list(zip(BUOY, BUOY[1:]))

    def seg_n(a, b):
        dr, dy = b[0] - a[0], b[1] - a[1]
        ln = math.hypot(dr, dy) or 1.0
        return (dy / ln, -dr / ln)

    ns = [seg_n(a, b) for a, b in segs]
    # smooth along the profile but at the lamp housing's rim (a real crease)
    hard = {9}
    pn = []
    for i in range(len(BUOY)):
        if i == 0:
            pn.append(ns[0])
        elif i == len(BUOY) - 1:
            pn.append(ns[-1])
        else:
            n0, n1 = ns[i - 1], ns[i]
            pn.append(normalize((n0[0] + n1[0], n0[1] + n1[1])))
    u0 = col * 16 / UW
    for s, (a, b) in enumerate(segs):
        band = []
        for i, (r, y) in ((s, a), (s + 1, b)):
            n = ns[s] if i in hard else pn[i]
            v = ((top - y) / (top - foot)) * (UH - 1.0) / UH + 0.5 / UH
            row = []
            for k in range(sides + 1):
                t = 2.0 * math.pi * k / sides
                ct, st = math.cos(t), math.sin(t)
                row.append(m.vert((r * ct, y, r * st), (n[0] * ct, n[1], n[0] * st),
                                  (u0 + (k / sides) * 15.0 / UW + 0.5 / UW, v)))
            band.append(row)
        for k in range(sides):
            m.quad(band[0][k], band[0][k + 1], band[1][k + 1], band[1][k])
    m.part = name
    return m


def models():
    out = [boat(name, p, st) for name, (p, st) in BOATS.items()]
    out += [buoy(name, i) for i, name in enumerate(BUOY_COLOURS)]
    return out


# ---- the textures -------------------------------------------------------------

RED = (255, 60, 50)
GREEN = (60, 255, 110)
WHITE = (255, 250, 236)
CREAM = (196, 182, 156)
BOTTOM = (82, 44, 38)


def boat_pixel(x, y, glow):
    """Round the hull x (0 starboard at the waterline, 8 the deck's middle,
    16 port, 24 the keel), along it y (0 the bow, 63 the stern)."""
    hh = art.h(x, y, 53)
    under = 18 <= x <= 30
    if under:
        base = art.mul(BOTTOM, 0.9 + 0.1 * hh)
    elif x in (1, 15):
        base = (168, 150, 120)  # the boot top, a pale band at the water
    elif 4 <= x <= 12:
        base = art.mul(CREAM, 0.9 + 0.1 * hh)  # deck and deckhouse
    else:
        base = art.BRONZE if (y // 8) % 2 else art.mul(art.BRONZE, 0.86)
        base = art.mul(base, 0.92 + 0.1 * hh)
    if y % 8 == 0 and not under:
        base = art.mul(base, 0.8)  # plate seams
    lit = None
    # a row of windows down each side of the deckhouse
    if x in (5, 11) and 14 <= y <= 50 and y % 2 == 0:
        r = art.h(x, y, 59)
        base = art.GLASS
        lit = art.PALE if r < 0.3 else art.AMBER if r < 0.8 else None
    # the bridge's glass, over the deck at the deckhouse's fore end
    elif 6 <= x <= 10 and 12 <= y <= 13:
        base, lit = art.GLASS_HI, art.mul(art.PALE, 0.6)
    # side lights: green to starboard, red to port, fore of the beam
    elif x in (2, 3) and 16 <= y <= 18:
        base = lit = GREEN
    elif x in (13, 14) and 16 <= y <= 18:
        base = lit = RED
    # the masthead light over the deckhouse, and the stern light
    elif x in (8,) and 20 <= y <= 21:
        base = lit = WHITE
    elif 6 <= x <= 10 and y >= 62:
        base = lit = WHITE
    if glow:
        return lit if lit else art.BLACK
    return base


def buoy_pixel(x, y, glow):
    """Three buoys side by side, 16 columns each, rows from the lamp's top
    (0) to the float's foot (31)."""
    name = list(BUOY_COLOURS)[x // 16]
    body, lamp = BUOY_COLOURS[name]
    hh = art.h(x, y, 61)
    lit = None
    if y <= 2:
        base = lit = lamp  # the lamp, all round
    elif y <= 4:
        base = art.mul(art.BRONZE_DK, 0.8)  # its housing's rim
    elif y <= 11:
        base = art.mul(art.UMBER_DK, 0.9 + 0.1 * hh)  # the mast
    elif y in (17, 18):
        base = (222, 214, 196)  # a pale band on the float
    elif y <= 24:
        base = art.mul(body, 0.88 + 0.12 * hh)
    else:
        base = art.mul(BOTTOM, 0.9)  # under the water
    if glow:
        return lit if lit else art.BLACK
    return base


def images():
    out = {}
    for name, glow in (("metro_boat", False), ("metro_boat_glow", True)):
        im = Image.new("RGB", (BW, BH))
        im.putdata([tuple(int(c) for c in boat_pixel(x, y, glow)) for y in range(BH) for x in range(BW)])
        out[name] = (im, BW, BH)
    for name, glow in (("metro_buoy", False), ("metro_buoy_glow", True)):
        im = Image.new("RGB", (UW, UH))
        im.putdata([tuple(int(c) for c in buoy_pixel(x, y, glow)) for y in range(UH) for x in range(UW)])
        out[name] = (im, UW, UH)
    return out


def manifest_with(ims):
    text = MANIFEST.read_text()
    text = re.sub(r'\n    \(name: "metro_(boat|buoy)[a-z_]*",[^\n]*', "", text)
    add = "".join('\n    (name: "%s", width: %d, height: %d, repeat_m: 16.0),' % (n, w, h)
                  for n, (_, w, h) in sorted(ims.items()))
    # before the traffic's rows (metropoline_ships.py appends its own last),
    # so each script leaves the other's rows where it found them
    i = text.find('\n    (name: "metro_ship')
    if i < 0:
        i = text.rindex("\n  ],")
    return text[:i] + add + text[i:]


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: Some("%s_glow"), length_m: %.3f),\n'
        % (m.name, m.part, m.texture, m.texture, max(p[0] for p in m.pos) - min(p[0] for p in m.pos))
        for m in meshes
    )
    return (
        "// Metropoline's boats and buoys (tools/art/metropoline_boats.py): each\n"
        "// one's mesh in metropoline_boats.glb, its name, its texture and glow\n"
        "// map, and its length as baked (a boat's bow +x, a buoy's across),\n"
        "// metres; the waterline at y = 0. Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    check = "--check" in sys.argv
    meshes = models()
    data, text = glb(meshes), table(meshes)
    ims = images()
    manifest = manifest_with(ims)
    if check:
        bad = []
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            bad.append(str(OUT))
        for name, (im, _, _) in ims.items():
            path = TEX / f"{name}.png"
            if not path.exists() or list(Image.open(path).convert("RGB").getdata()) != list(im.getdata()):
                bad.append(str(path))
        if MANIFEST.read_text() != manifest:
            bad.append(str(MANIFEST))
        if bad:
            sys.exit("differs: " + ", ".join(bad))
        return
    OUT.write_bytes(data)
    TABLE.write_text(text)
    for name, (im, _, _) in ims.items():
        im.save(TEX / f"{name}.png")
    MANIFEST.write_text(manifest)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
