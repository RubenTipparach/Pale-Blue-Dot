#!/usr/bin/env python3
"""Bake Necromoria's broken towers (`intro-cutscene` design 29, "I can't see
any wreckage"): assets/models/props/ruin_towers.glb and its table
ruin_towers.ron.

CLAUDE.md, "Models are baked, not built in code": a dead civilisation's
round masonry tower, made once here, broken: its stump still standing and
two lengths of its shaft lying where they fell. The game only places them
(`pbd_core::ruins::Kind::Tower`) and tints them with the ruins' dust.

Each piece is ONE hollow tube of the tower's wall, sixteen sides round so
it reads round, its normals smooth round the tube and hard only at the
broken rims (the wall's thickness shows there). A broken end is jagged: each
side of the rim at its own height, the heights smoothed between neighbours
with a few deep notches, so it reads as masonry that snapped, never as a cut
cylinder. The wall tapers a little upward. The shafts are baked lying along
+x on the ground (their lowest point at y = 0), the stump standing with its
foot 1 m under y = 0, so it sits sunk in the dust on uneven ground.

The texture is the settlement set's `stone` at its manifest scale.

    python3 tools/art/ruin_towers.py            # write the files
    python3 tools/art/ruin_towers.py --check    # fail if either differs

Deterministic: fixed numbers, a fixed hash.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import Mesh, glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "ruin_towers.glb"
TABLE = ROOT / "assets" / "models" / "props" / "ruin_towers.ron"

SIDES = 16
RADIUS = 3.2
WALL = 0.6
TAPER = 0.010  # radius lost a metre up
ROW_M = 1.5  # the wall's rows, so a jagged rim never makes a long sliver
TEXTURE = "stone"


def h(i, s):
    """A fixed hash in 0..1."""
    x = (i * 747796405 + s * 2891336453 + 12345) & 0xFFFFFFFF
    x ^= x >> 16
    x = (x * 0x7FEB352D) & 0xFFFFFFFF
    x ^= x >> 15
    x = (x * 0x846CA68B) & 0xFFFFFFFF
    x ^= x >> 16
    return x / 0xFFFFFFFF


def jagged(base, spread, seed, notches):
    """A broken rim's heights round the tube: noise smoothed once between
    neighbours, then a few sides notched deep."""
    raw = [base + spread * (h(k, seed) - 0.5) for k in range(SIDES)]
    rim = [(raw[k - 1] + 2.0 * raw[k] + raw[(k + 1) % SIDES]) / 4.0 for k in range(SIDES)]
    for n in range(notches):
        k = int(h(n, seed + 7) * SIDES) % SIDES
        depth = spread * (0.8 + 0.8 * h(n, seed + 9))
        rim[k] -= depth
        rim[(k + 1) % SIDES] -= depth * 0.45
        rim[k - 1] -= depth * 0.45
    return rim


def radius_at(y, inner):
    return (RADIUS - (WALL if inner else 0.0)) * (1.0 - TAPER * max(y, 0.0))


def tube(name, bottom, top, lie=False, from_y=0.0):
    """The wall between two rims (heights per side), outer and inner faces
    smooth round the tube, the broken rims' faces hard. `lie` turns it onto
    its side along +x, resting on y = 0."""
    m = Mesh(name, TEXTURE)
    rep = m.rep
    pts = []  # (pos, normal, uv) before the turn
    tris = []

    def add(p, n, uv):
        pts.append((p, n, uv))
        return len(pts) - 1

    for inner in (False, True):
        # rows up each side from its bottom to its top
        lo, hi = min(bottom), max(top)
        rows = max(2, int(math.ceil((hi - lo) / ROW_M)) + 1)
        grid = []
        for k in range(SIDES + 1):
            a = 2.0 * math.pi * k / SIDES
            c, s = math.cos(a), math.sin(a)
            b, t = bottom[k % SIDES], top[k % SIDES]
            col = []
            for j in range(rows):
                y = b + (t - b) * j / (rows - 1)
                r = radius_at(y, inner)
                n = (-c, 0.0, -s) if inner else (c, 0.0, s)
                col.append(add((r * c, y, r * s), n, (RADIUS * a / rep, (y - from_y) / rep)))
            grid.append(col)
        for k in range(SIDES):
            for j in range(rows - 1):
                tris.append((grid[k][j], grid[k + 1][j], grid[k + 1][j + 1]))
                tris.append((grid[k][j], grid[k + 1][j + 1], grid[k][j + 1]))
    # the broken rims: the wall's thickness, a band from outer to inner
    for rim, up in ((top, 1.0), (bottom, -1.0)):
        for k in range(SIDES):
            quad = []
            for kk in (k, k + 1):
                a = 2.0 * math.pi * kk / SIDES
                c, s = math.cos(a), math.sin(a)
                y = rim[kk % SIDES]
                for inner in (False, True):
                    r = radius_at(y, inner)
                    # the rim's own slope between this side and the next, tipped out a little
                    quad.append(((r * c, y, r * s), (0.25 * c * up, up, 0.25 * s * up),
                                 ((RADIUS - (WALL if inner else 0.0)) * a / rep, (y - from_y) / rep)))
            ids = [add(*q) for q in quad]
            tris.append((ids[0], ids[2], ids[3]))
            tris.append((ids[0], ids[3], ids[1]))
    # turned onto its side: y up becomes +x, resting on the ground
    if lie:
        turned = []
        for (x, y, z), (nx, ny, nz), uv in pts:
            turned.append(((y, x, z), (ny, nx, nz), uv))
        low = min(p[1] for p, _, _ in turned)
        pts = [((p[0], p[1] - low, p[2]), n, uv) for p, n, uv in turned]
    for p, n, uv in pts:
        m.vert(p, n, uv)
    for a, b, c in tris:
        m.tri(a, b, c)
    return m


def models():
    stump = tube("tower_stump", [-1.0] * SIDES, jagged(11.0, 4.0, 11, 2))
    # a shaft fallen whole, broken at both ends
    long = tube("tower_shaft_long", jagged(0.0, 2.2, 21, 1), jagged(13.0, 2.6, 23, 2), lie=True)
    # and a shorter length further on
    short = tube("tower_shaft_short", jagged(0.0, 1.8, 31, 1), jagged(6.5, 2.4, 33, 1), lie=True)
    return [stump, long, short]


def table(meshes):
    rows = "".join(
        '    (model: "%s", texture: "%s", height_m: %.3f),\n'
        % (m.name, m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// Necromoria's broken towers (tools/art/ruin_towers.py): each mesh's\n"
        "// name in ruin_towers.glb, its settlement texture and its height as\n"
        "// baked, metres. Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    data, text = glb(meshes), table(meshes)
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            sys.exit("differs: %s" % OUT)
        return
    OUT.write_bytes(data)
    TABLE.write_text(text)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
