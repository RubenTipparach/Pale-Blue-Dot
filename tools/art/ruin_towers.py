#!/usr/bin/env python3
"""Bake Necromoria's broken towers and walls (`intro-cutscene` design 29, "I
can't see any wreckage", "more ruins please"): assets/models/props/
ruin_towers.glb and its table ruin_towers.ron.

CLAUDE.md, "Models are baked, not built in code": a dead civilisation's
round masonry tower, made once here, broken: its stump still standing (three
heights, a battered plinth and string courses so it reads as built), two
lengths of its shaft lying where they fell; and broken walls, an L of a
house's and a great hall's shell, each one wall with a jagged, breached top
and real creases only at its corners. The game only places them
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
ROW_M = 0.75  # the wall's rows: a jagged rim never makes a long sliver, the profile reads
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


def profile(y, plinth):
    """The tower's outline up its height, a share of its radius: a battered
    plinth flaring out at its foot, and a soft string course every 6 m, so the
    stump reads as built masonry, never a plain round shaft."""
    p = 1.0 - TAPER * max(y, 0.0)
    if plinth:
        t = min(max((2.6 - y) / 2.6, 0.0), 1.0)
        p *= 1.0 + 0.2 * t * t * (3.0 - 2.0 * t)
    band = (y % 6.0) - 4.5
    p *= 1.0 + 0.045 * math.exp(-band * band / 0.18)
    return p


def eroded(k, inner):
    """Each side's stones a little in or out: weathered, not turned."""
    return 1.0 if inner else 1.0 - 0.035 * h(k, 77)


def radius_at(y, inner, plinth=False, k=0):
    return (RADIUS - (WALL if inner else 0.0)) * profile(y, plinth and not inner) * eroded(k, inner)


def tube(name, bottom, top, lie=False, from_y=0.0, plinth=False):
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
                r = radius_at(y, inner, plinth, k % SIDES)
                # the outline's slope tips the normal up or down
                dr = (radius_at(y + 0.05, inner, plinth, k % SIDES) - radius_at(y - 0.05, inner, plinth, k % SIDES)) / 0.1
                n = (-c, dr, -s) if inner else (c, -dr, s)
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
                    r = radius_at(y, inner, plinth, kk % SIDES)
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


def wall(name, path, base, spread, seed, notches, thick=0.9):
    """A broken masonry wall along `path` [(x, z), ...]: its two faces and
    its jagged top, its corners real creases, its foot 0.8 m in the ground,
    its ends broken off square. Heights come from a smoothed hash along its
    length with a few breaches dropped deep."""
    m = Mesh(name, TEXTURE)
    rep = m.rep
    total = sum(math.dist(a, b) for a, b in zip(path, path[1:]))
    n = int(math.ceil(total))
    raw = [base + spread * (h(i, seed) - 0.5) for i in range(n + 1)]
    top = [(raw[max(i - 1, 0)] + 2.0 * raw[i] + raw[min(i + 1, n)]) / 4.0 for i in range(n + 1)]
    for k in range(notches):
        i = 2 + int(h(k, seed + 5) * (n - 4))
        for j, f in ((i - 1, 0.5), (i, 1.0), (i + 1, 0.5)):
            top[j] = max(0.6, top[j] - f * base * (0.55 + 0.3 * h(k, seed + 6)))
    height = lambda d: top[min(int(d), n - 1)] + (top[min(int(d) + 1, n)] - top[min(int(d), n - 1)]) * (d - int(d))
    foot = -0.8
    d0 = 0.0
    ends = []
    for (ax, az), (bx, bz) in zip(path, path[1:]):
        ln = math.dist((ax, az), (bx, bz))
        dx, dz = (bx - ax) / ln, (bz - az) / ln
        nx, nz = dz, -dx  # its right side
        cols = max(1, int(math.ceil(ln)))
        for side in (1.0, -1.0):
            ox, oz = nx * side * thick / 2, nz * side * thick / 2
            prev = None
            for c in range(cols + 1):
                f = c / cols
                x, z, d = ax + (bx - ax) * f + ox, az + (bz - az) * f + oz, d0 + ln * f
                y = height(d)
                u = d / rep
                lo = m.vert((x, foot, z), (nx * side, 0.0, nz * side), (u, (y - foot) / rep))
                hi = m.vert((x, y, z), (nx * side, 0.0, nz * side), (u, 0.0))
                if prev:
                    m.quad(prev[0], lo, hi, prev[1])
                prev = (lo, hi)
        # the top: the wall's thickness across its broken head
        prev = None
        for c in range(cols + 1):
            f = c / cols
            d = d0 + ln * f
            y = height(d)
            px, pz = ax + (bx - ax) * f, az + (bz - az) * f
            a = m.vert((px + nx * thick / 2, y, pz + nz * thick / 2), (0.0, 1.0, 0.0), (d / rep, 0.0))
            b = m.vert((px - nx * thick / 2, y, pz - nz * thick / 2), (0.0, 1.0, 0.0), (d / rep, thick / rep))
            if prev:
                m.quad(prev[0], a, b, prev[1])
            prev = (a, b)
        ends.append(((ax, az), (dx, dz), (nx, nz), d0))
        d0 += ln
    # the broken ends
    (ax, az), (dx, dz), (nx, nz), _ = ends[0]
    lx, lz = path[-1]
    (_, _), (ex, ez), (mx, mz), _ = ends[-1]
    for (px, pz), (tx, tz), (sx, sz), y in (((ax, az), (-dx, -dz), (nx, nz), height(0.0)),
                                            ((lx, lz), (ex, ez), (mx, mz), height(total))):
        q = [m.vert((px + sx * w * thick / 2, yy, pz + sz * w * thick / 2), (tx, 0.0, tz), (w * thick / rep, yy / rep))
             for w, yy in ((1.0, foot), (-1.0, foot), (-1.0, y), (1.0, y))]
        m.quad(*q)
    return m


def models():
    stump = tube("tower_stump", [-1.0] * SIDES, jagged(11.0, 4.0, 11, 2), plinth=True)
    tall = tube("tower_stump_tall", [-1.0] * SIDES, jagged(21.0, 6.0, 41, 3), plinth=True)
    low = tube("tower_stump_low", [-1.0] * SIDES, jagged(4.5, 2.5, 51, 2), plinth=True)
    # a shaft fallen whole, broken at both ends
    long = tube("tower_shaft_long", jagged(0.0, 2.2, 21, 1), jagged(13.0, 2.6, 23, 2), lie=True)
    # and a shorter length further on
    short = tube("tower_shaft_short", jagged(0.0, 1.8, 31, 1), jagged(6.5, 2.4, 33, 1), lie=True)
    # broken walls: an L of a house's walls, and a great hall's shell, open on one side
    wall_l = wall("ruin_wall_l", [(0.0, 0.0), (10.0, 0.0), (10.0, 7.0)], 5.0, 3.0, 61, 1)
    hall = wall("ruin_hall", [(-4.0, 8.0), (-12.0, 8.0), (-12.0, -8.0), (12.0, -8.0), (12.0, 8.0), (5.0, 8.0)],
                8.0, 5.0, 71, 3, thick=1.2)
    return [stump, tall, low, long, short, wall_l, hall]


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
