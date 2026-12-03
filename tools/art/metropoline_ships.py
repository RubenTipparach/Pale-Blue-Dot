#!/usr/bin/env python3
"""Bake Metropoline's traffic (`intro-cutscene` design 29, the owner: "I want
other random low poly spaceships (not flying saucers) to be transiting
around the planet like a proper city planet"): five ships in
assets/models/props/metropoline_ships.glb and its table
metropoline_ships.ron, and their texture metro_ship.png with its glow twin
metro_ship_glow.png in assets/textures/settlement, with their manifest rows.

CLAUDE.md, "Models are baked, not built in code": each ship is made once
here and the game only flies it (`pbd_app::traffic`). Each is ONE lofted
hull, a ring of twelve points at each station along it, the ring a
superellipse whose sides draw out into wings where the ship has them (the
wing is the hull's own section flaring, never a slab stuck on), closed to a
point at the nose and by a flat engine face at the stern. Normals are
smooth round the hull and along it, hard only at the engine face. Low poly
on purpose: twelve sides and a handful of stations.

The texture is unwrapped round the hull (its u, 32 px: the right wing's
tip, the top, the left tip, the belly) and along it (its v, 64 px: the
nose to the stern), so one texture serves all five: plating in
Metropoline's bronze and umber with panel lines, a row of windows down each
upper flank, the cockpit's glass at the nose, the running lights (red on
the right tip, green on the left, a white strobe on the spine) and the
engine's teal at the stern. The glow twin is black but for the windows, the
lights and the engine: the game burns it at night.

    python3 tools/art/metropoline_ships.py            # write the files
    python3 tools/art/metropoline_ships.py --check    # fail if any differs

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
OUT = ROOT / "assets" / "models" / "props" / "metropoline_ships.glb"
TABLE = ROOT / "assets" / "models" / "props" / "metropoline_ships.ron"
TEX = ROOT / "assets" / "textures" / "settlement"
MANIFEST = TEX / "manifest.ron"

N = 12  # points round a ring
TW, TH = 32, 64  # the texture: round the hull, along it

# Each ship: its stations from the stern (x = 0) to the nose (+x), each
# (x, half width, half height, wing, lift): the ring's half extents, how far
# its sides draw out into a wing, and how high its middle rides. `p` is the
# superellipse's power (2 round, higher squarer).
SHIPS = {
    "shuttle": (2.6, [
        (0.0, 1.3, 1.1, 0.0, 0.0), (2.0, 1.6, 1.3, 0.5, 0.0), (6.0, 1.7, 1.4, 0.9, 0.1),
        (9.5, 1.4, 1.2, 0.3, 0.2), (12.5, 0.8, 0.7, 0.0, 0.1), (14.0, 0.15, 0.12, 0.0, 0.0),
    ]),
    "courier": (2.2, [
        (0.0, 0.9, 0.7, 0.0, 0.0), (2.5, 1.1, 0.8, 1.6, 0.0), (6.0, 1.0, 0.8, 2.4, 0.0),
        (10.0, 0.9, 0.7, 0.8, 0.1), (15.0, 0.6, 0.5, 0.0, 0.1), (18.0, 0.1, 0.1, 0.0, 0.0),
    ]),
    "hauler": (4.5, [
        (0.0, 3.4, 3.2, 0.0, 0.0), (3.0, 4.0, 3.8, 0.15, 0.0), (14.0, 4.2, 4.0, 0.2, 0.0),
        (26.0, 4.0, 3.8, 0.15, 0.2), (31.0, 2.8, 2.6, 0.0, 0.4), (34.0, 0.6, 0.6, 0.0, 0.4),
    ]),
    "lifter": (3.0, [
        (0.0, 4.0, 1.4, 0.0, 0.0), (3.0, 5.5, 1.9, 0.4, 0.0), (11.0, 6.2, 2.1, 0.7, 0.0),
        (19.0, 5.2, 1.9, 0.3, 0.1), (24.0, 2.6, 1.2, 0.0, 0.2), (26.0, 0.4, 0.3, 0.0, 0.2),
    ]),
    "liner": (2.4, [
        (0.0, 3.6, 3.0, 0.0, 0.0), (5.0, 4.4, 3.6, 0.5, 0.0), (20.0, 4.6, 3.8, 1.1, 0.0),
        (38.0, 4.4, 3.6, 0.6, 0.2), (50.0, 3.4, 2.8, 0.1, 0.4), (57.0, 1.6, 1.3, 0.0, 0.4),
        (60.0, 0.2, 0.2, 0.0, 0.3),
    ]),
}


def ring(w, h, wing, lift, p):
    """A ring's points (y, z) round from the right tip (+z) over the top."""
    pts = []
    for k in range(N):
        a = 2.0 * math.pi * k / N
        c, s = math.cos(a), math.sin(a)
        z = math.copysign(abs(c) ** (2.0 / p), c) * w
        y = math.copysign(abs(s) ** (2.0 / p), s) * h
        flare = wing * abs(c) ** 6
        z *= 1.0 + flare
        y /= 1.0 + 0.6 * flare
        pts.append((y + lift, z))
    return pts


def normalize(v):
    ln = math.sqrt(sum(c * c for c in v)) or 1.0
    return tuple(c / ln for c in v)


def ship(name, p, stations):
    m = Mesh("ship_" + name, "metro_ship")
    length = stations[-1][0]
    rings = [[(x, y, z) for y, z in ring(w, h, wing, lift, p)] for x, w, h, wing, lift in stations]
    rows = len(rings)
    # smooth normals: each grid point's from the faces round it
    acc = [[[0.0, 0.0, 0.0] for _ in range(N)] for _ in range(rows)]
    for j in range(rows - 1):
        for k in range(N):
            a, b = rings[j][k], rings[j][(k + 1) % N]
            c, d = rings[j + 1][(k + 1) % N], rings[j + 1][k]
            e1 = [c[i] - a[i] for i in range(3)]
            e2 = [d[i] - b[i] for i in range(3)]
            n = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
            # outward: away from the hull's axis
            mid = [(a[i] + c[i]) / 2.0 for i in range(3)]
            if n[1] * mid[1] + n[2] * mid[2] < 0:
                n = tuple(-q for q in n)
            for jj, kk in ((j, k), (j, (k + 1) % N), (j + 1, k), (j + 1, (k + 1) % N)):
                for i in range(3):
                    acc[jj][kk][i] += n[i]
    ids = []
    for j in range(rows):
        row = []
        v = (1.0 - rings[j][0][0] / length) * (TH - 1.5) / TH + 0.5 / TH
        for k in range(N + 1):
            pt = rings[j][k % N]
            row.append(m.vert(pt, normalize(acc[j][k % N]), (k / N, v)))
        ids.append(row)
    for j in range(rows - 1):
        for k in range(N):
            m.quad(ids[j][k], ids[j][k + 1], ids[j + 1][k + 1], ids[j + 1][k])
    # the nose: the last ring drawn in to its middle, smooth
    nx = length + 0.4 * (stations[-1][1] + 0.2)
    tip = m.vert((nx, stations[-1][4], 0.0), (1.0, 0.0, 0.0), (0.5, 0.25 / TH))
    for k in range(N):
        m.tri(ids[-1][k], ids[-1][k + 1], tip)
    # the stern: a flat engine face, its own hard normal, in the engine's teal
    centre = m.vert((0.0, stations[0][4], 0.0), (-1.0, 0.0, 0.0), (0.5, (TH - 0.5) / TH))
    face = [m.vert(rings[0][k % N], (-1.0, 0.0, 0.0), (k / N, (TH - 0.5) / TH)) for k in range(N + 1)]
    for k in range(N):
        m.tri(face[k], face[k + 1], centre)
    m.part = name
    return m


def models():
    return [ship(name, p, st) for name, (p, st) in SHIPS.items()]


# ---- the texture --------------------------------------------------------------


def pixel(x, y, glow):
    """Round the hull x (0 the right tip, 8 the top, 16 the left tip, 24 the
    belly), along it y (0 the nose, 63 the stern)."""
    h = art.h(x, y, 91)
    belly = 18 <= x <= 30
    base = art.UMBER_DK if belly else (art.UMBER if (x // 4 + y // 8) % 2 else art.PLATE)
    if y % 8 == 0 or x % 8 == 4:
        base = art.mul(base, 0.78)  # panel lines
    base = art.mul(base, 0.92 + 0.1 * h)
    lit = None
    # the cockpit's glass at the nose, over the top
    if 3 <= y <= 7 and 5 <= x <= 11:
        base, lit = art.GLASS_HI if (x + y) % 3 == 0 else art.GLASS, art.mul(art.PALE, 0.55)
    # a row of windows down each upper flank, every other pixel
    elif 12 <= y <= 50 and x in (4, 12) and y % 2 == 0:
        r = art.h(x, y, 97)
        c = art.TEAL if r < 0.02 else art.PALE if r < 0.35 else art.AMBER
        base, lit = art.GLASS, (c if r < 0.85 else None)
    # the running lights: red on the right tip, green on the left, a white strobe on the spine
    elif 38 <= y <= 41 and x in (0, 31):
        base = lit = (255, 60, 50)
    elif 38 <= y <= 41 and x in (15, 16):
        base = lit = (60, 255, 110)
    elif 46 <= y <= 47 and x in (7, 8):
        base = lit = (255, 255, 255)
    # the engine's teal at the stern
    elif y >= 61:
        base = art.mul(art.TEAL, 0.6)
        lit = art.TEAL
    if glow:
        return lit if lit else art.BLACK
    return base


def images():
    out = {}
    for name, glow in (("metro_ship", False), ("metro_ship_glow", True)):
        im = Image.new("RGB", (TW, TH))
        im.putdata([tuple(int(c) for c in pixel(x, y, glow)) for y in range(TH) for x in range(TW)])
        out[name] = im
    return out


def manifest_with(names):
    text = MANIFEST.read_text()
    text = re.sub(r'\n    \(name: "metro_ship[a-z_]*",[^\n]*', "", text)
    add = "".join('\n    (name: "%s", width: %d, height: %d, repeat_m: 16.0),' % (n, TW, TH) for n in sorted(names))
    i = text.rindex("\n  ],")
    return text[:i] + add + text[i:]


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "metro_ship", glow: Some("metro_ship_glow"), length_m: %.3f),\n'
        % (m.name, m.part, max(p[0] for p in m.pos))
        for m in meshes
    )
    return (
        "// Metropoline's traffic (tools/art/metropoline_ships.py): each ship's\n"
        "// mesh in metropoline_ships.glb, the ship it is, its texture and glow\n"
        "// map, and its length as baked (forward +x), metres. Written by the\n"
        "// script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    check = "--check" in sys.argv
    meshes = models()
    data, text = glb(meshes), table(meshes)
    ims = images()
    manifest = manifest_with(ims)
    bad = []
    if check:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            bad.append(str(OUT))
        for name, im in ims.items():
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
    for name, im in ims.items():
        im.save(TEX / f"{name}.png")
    MANIFEST.write_text(manifest)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
