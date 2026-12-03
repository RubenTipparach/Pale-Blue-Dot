#!/usr/bin/env python3
"""Bake the intro cutscene's fire pit (`intro-cutscene` design 30):
assets/models/props/fire_pit.glb and its table fire_pit.ron.

M41's camp (docs/mockups/intro-cutscene.html, "the camp"): seven stones
round a 0.6 m ring, logs crossed in it and a flame. CLAUDE.md, "Models are
baked, not built in code": made once by this script and loaded by the game,
which only places the pit and moves its flame.

- `fire_pit_stones` (scree): each stone one lump, out of round, its foot
  sunk a little into the ground, smooth across its body; no two alike.
- `fire_pit_coals` (embers): the bed of coals between them, a low mound
  whose edge runs into the ground.
- `fire_pit_logs` (bark): three logs crossed over the coals, round and
  smooth along their length, tapering to their burnt ends.
- `fire_pit_flame` (forgefire, cut by its alpha, drawn unlit): three
  ribbons crossed at 60 degrees, each narrowing to its top and leaning a
  little, as the smithy's forge's flame is (`townsfolk` design 26b).

Textures are the settlement set's, laid at the manifest's `repeat_m` so the
texels match the ground's; the flame's is mapped once over each ribbon.

    python3 tools/art/fire_pit_model.py            # write the files
    python3 tools/art/fire_pit_model.py --check    # fail if they differ

x and z across, y up, the pit's middle at the origin on the ground.
Deterministic: fixed numbers, sorted JSON keys.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import Mesh, glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"

# The ring of stones (M41's: seven, 0.6 m out).
STONES = 7
RING_M = 0.6
# The flame: its height, its width at the root and the top, its rows.
FLAME_H = 0.78
FLAME_ROOT_W = 0.46
FLAME_TOP_W = 0.14
FLAME_ROWS = 6
FLAME_ROOT_Y = 0.06


def hash1(*k):
    """A fixed value in 0..1 from integers."""
    h = 2166136261
    for v in k:
        h = ((h ^ (int(v) & 0xFFFFFFFF)) * 16777619) & 0xFFFFFFFF
    h ^= h >> 13
    h = (h * 0x5BD1E995) & 0xFFFFFFFF
    h ^= h >> 15
    return h / 0xFFFFFFFF


def sub(a, b):
    return [a[i] - b[i] for i in range(3)]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def norm(v):
    ln = math.sqrt(sum(c * c for c in v)) or 1.0
    return [c / ln for c in v]


def surface(m, grid, uv, closed_top=None):
    """A smooth surface through `grid[i][k]` (rows i, round k, wrapping in
    k): each point's normal the sum of the faces round it, so the surface is
    smooth everywhere. `uv(i, k)` maps a point; the seam is a duplicated
    column. `closed_top`, when given, is the point the last row closes to."""
    rows, sides = len(grid), len(grid[0])
    acc = [[[0.0, 0.0, 0.0] for _ in range(sides)] for _ in range(rows)]
    for i in range(rows - 1):
        for k in range(sides):
            a, b = grid[i][k], grid[i][(k + 1) % sides]
            c, d = grid[i + 1][(k + 1) % sides], grid[i + 1][k]
            for (p, q, r), at in (((a, b, c), (i, k)), ((a, c, d), (i, k))):
                f = cross(sub(q, p), sub(r, p))
                for ii, kk in ((i, k), (i, (k + 1) % sides), (i + 1, (k + 1) % sides), (i + 1, k)):
                    for c3 in range(3):
                        acc[ii][kk][c3] += f[c3]
    if closed_top is not None:
        top_n = [0.0, 0.0, 0.0]
        i = rows - 1
        for k in range(sides):
            f = cross(sub(grid[i][(k + 1) % sides], closed_top), sub(grid[i][k], closed_top))
            for c3 in range(3):
                acc[i][k][c3] += f[c3]
                acc[i][(k + 1) % sides][c3] += f[c3]
                top_n[c3] += f[c3]
    # Faces wound so the sum points outward: flip where it points in.
    centre = [sum(grid[i][k][c] for i in range(rows) for k in range(sides)) / (rows * sides) for c in range(3)]
    ids = []
    for i in range(rows):
        row = []
        for k in range(sides + 1):
            p = grid[i][k % sides]
            n = acc[i][k % sides]
            if sum((p[c] - centre[c]) * n[c] for c in range(3)) < 0:
                n = [-c for c in n]
            row.append(m.vert(tuple(p), tuple(n), uv(i, k)))
        ids.append(row)
    for i in range(rows - 1):
        for k in range(sides):
            m.quad(ids[i][k], ids[i][k + 1], ids[i + 1][k + 1], ids[i + 1][k])
    if closed_top is not None:
        n = norm(sub(closed_top, centre))
        t = m.vert(tuple(closed_top), tuple(n), uv(rows, 0))
        for k in range(sides):
            m.tri(ids[rows - 1][k], ids[rows - 1][k + 1], t)


def stones():
    """Seven lumps round the ring, each out of round and leaning a little,
    their feet sunk up to 9 cm into the ground."""
    m = Mesh("fire_pit_stones", "scree")
    rep = m.rep
    sides = 14
    # (height, radius) up a stone, as a share of its own height and width.
    profile = [(-0.18, 0.9), (0.0, 1.0), (0.3, 1.02), (0.6, 0.9), (0.84, 0.66), (0.97, 0.32)]
    for s in range(STONES):
        a0 = 2.0 * math.pi * s / STONES + 0.2 * (hash1(s, 1) - 0.5)
        r_ring = RING_M + 0.05 * (hash1(s, 2) - 0.5)
        cx, cz = r_ring * math.cos(a0), r_ring * math.sin(a0)
        h = 0.16 + 0.06 * hash1(s, 3)
        w = 0.15 + 0.03 * hash1(s, 4)
        # long along the ring, shorter across it
        along, across = 1.1 + 0.15 * hash1(s, 5), 0.85
        turn = a0 + math.pi / 2 + 0.3 * (hash1(s, 6) - 0.5)
        lean = 0.06 * (hash1(s, 7) - 0.5)
        grid = []
        for i, (fh, fr) in enumerate(profile):
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                # a slow lobe and a little grain, fixed per stone
                lobe = 1.0 + 0.14 * math.cos(2.0 * a + 6.0 * hash1(s, 8)) + 0.08 * math.cos(3.0 * a + 4.0 * hash1(s, 9)) + 0.04 * math.cos(5.0 * a + 2.0 * hash1(s, 10))
                grain = 1.0 + 0.04 * (hash1(s, i, k) - 0.5)
                rr = w * fr * lobe * grain
                lx, lz = rr * math.cos(a) * along, rr * math.sin(a) * across
                y = h * fh
                lx += lean * y / h
                x = cx + lx * math.cos(turn) - lz * math.sin(turn)
                z = cz + lx * math.sin(turn) + lz * math.cos(turn)
                ring.append([x, y - 0.04, z])
            grid.append(ring)
        top = [cx + lean * 0.9, h - 0.04, cz]
        surface(
            m,
            grid,
            lambda i, k, w=w: ((2.0 * math.pi * w * k / sides) / rep, -(profile[min(i, len(profile) - 1)][0] * 0.25) / rep),
            closed_top=top,
        )
    return m


def coals():
    """The bed of coals: a low mound inside the ring, its edge into the
    ground, a little uneven."""
    m = Mesh("fire_pit_coals", "embers")
    rep = m.rep
    sides = 24
    radii = [0.48, 0.42, 0.33, 0.22, 0.11]
    grid = []
    for i, r in enumerate(radii):
        ring = []
        for k in range(sides):
            a = 2.0 * math.pi * k / sides
            rr = r * (1.0 + 0.06 * math.cos(3.0 * a + 1.3))
            t = r / radii[0]
            y = 0.07 * (1.0 - t * t) - 0.012 + 0.012 * (hash1(i, k, 31) - 0.5) * (i > 0)
            ring.append([rr * math.cos(a), y, rr * math.sin(a)])
        grid.append(ring)
    top = [0.0, 0.075, 0.0]

    def uv(i, k):
        if i >= len(grid):
            return (0.0, 0.0)
        p = grid[i][k % sides]
        return (p[0] / rep, p[2] / rep)

    surface(m, grid, uv, closed_top=top)
    return m


def logs():
    """Three logs crossed over the coals, each round along its length and
    tapering to its burnt ends; one end on the coals, one on a stone."""
    m = Mesh("fire_pit_logs", "bark")
    rep = m.rep
    sides = 10
    specs = [
        # turn about y, length, radius, the low end's and the high end's height
        (0.25, 0.98, 0.078, 0.06, 0.2),
        (2.35, 0.92, 0.07, 0.07, 0.17),
        (4.3, 0.9, 0.074, 0.05, 0.19),
    ]
    for n, (turn, length, radius, y0, y1) in enumerate(specs):
        # along the log: (share of its length, share of its radius)
        stations = [(0.0, 0.0), (0.02, 0.55), (0.07, 0.9), (0.2, 1.0), (0.5, 0.97), (0.8, 1.02), (0.93, 0.86), (0.985, 0.45), (1.0, 0.0)]
        ax = [math.cos(turn), 0.0, math.sin(turn)]
        start = [-ax[0] * length * 0.5, y0, -ax[2] * length * 0.5]
        end = [ax[0] * length * 0.5, y1, ax[2] * length * 0.5]
        d = norm(sub(end, start))
        side = norm(cross(d, [0.0, 1.0, 0.0]))
        upv = cross(side, d)
        grid = []
        for j, (f, fr) in enumerate(stations[1:-1], start=1):
            c = [start[q] + (end[q] - start[q]) * f for q in range(3)]
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                wob = 1.0 + 0.05 * (hash1(n, j, k, 77) - 0.5)
                rr = radius * fr * wob
                ring.append([c[q] + (side[q] * math.cos(a) + upv[q] * math.sin(a)) * rr for q in range(3)])
            grid.append(ring)
        # the two tips close the body: the far end by the surface's own
        # top, the near end as a fan
        tip_far = end
        surface(
            m,
            grid,
            lambda i, k, length=length, radius=radius: ((2.0 * math.pi * radius * k / sides) / rep, -(length * stations[min(i + 1, len(stations) - 1)][0]) / rep),
            closed_top=tip_far,
        )
        # the near tip: a fan from its point to the first ring, smooth with it
        first = grid[0]
        near = start
        base = len(m.pos)
        ring_ids = []
        for k in range(sides + 1):
            p = first[k % sides]
            nrm = norm([p[q] - (near[q] + d[q] * 0.03) for q in range(3)])
            nrm = norm([nrm[q] - d[q] * 0.6 for q in range(3)])
            ring_ids.append(m.vert(tuple(p), tuple(nrm), ((2.0 * math.pi * radius * k / sides) / rep, 0.0)))
        tip = m.vert(tuple(near), tuple([-c for c in d]), (0.0, 0.0))
        for k in range(sides):
            m.tri(ring_ids[k], ring_ids[k + 1], tip)
        del base
    return m


def flame():
    """Three ribbons crossed at 60 degrees through the middle, each a strip
    of rows narrowing to its top and leaning a little, its tongues the
    texture's alpha; every other mapped the other way round."""
    m = Mesh("fire_pit_flame", "forgefire")
    ribbons = [(FLAME_H, 0.05, 0.02), (FLAME_H * 0.86, -0.04, 0.05), (FLAME_H * 0.93, 0.01, -0.05)]
    for r, (h, lean_x, lean_z) in enumerate(ribbons):
        a = r * math.pi / 3.0 + 0.26
        dx, dz = math.cos(a), math.sin(a)
        flip = r % 2 == 1
        n = (-dz, 0.0, dx)
        rows = []
        for k in range(FLAME_ROWS + 1):
            f = k / FLAME_ROWS
            half = (FLAME_ROOT_W + (FLAME_TOP_W - FLAME_ROOT_W) * f) / 2.0
            cx, cz = lean_x * f ** 1.5, lean_z * f ** 1.5
            y = FLAME_ROOT_Y + h * f
            v = 0.985 - 0.975 * f
            u0, u1 = (1.0, 0.0) if flip else (0.0, 1.0)
            left = m.vert((cx - dx * half, y, cz - dz * half), n, (u0, v))
            right = m.vert((cx + dx * half, y, cz + dz * half), n, (u1, v))
            rows.append((left, right))
        for k in range(FLAME_ROWS):
            (l0, r0), (l1, r1) = rows[k], rows[k + 1]
            m.idx += [l0, r0, r1, l0, r1, l1]
    return m


PARTS = {
    "fire_pit_stones": "pit",
    "fire_pit_coals": "coals",
    "fire_pit_logs": "pit",
    "fire_pit_flame": "flame",
}


def models():
    return [stones(), coals(), logs(), flame()]


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: None, height_m: %.3f),\n'
        % (m.name, PARTS[m.name], m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// The intro cutscene's fire pit (tools/art/fire_pit_model.py): each mesh's\n"
        "// name in fire_pit.glb, its part (pit lit as the ground, coals and flame\n"
        "// drawn unlit), its settlement texture and its top, metres. Written by\n"
        "// the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    files = {OUT / "fire_pit.glb": glb(meshes), OUT / "fire_pit.ron": table(meshes).encode()}
    if "--check" in sys.argv:
        bad = [p for p, b in files.items() if not p.exists() or p.read_bytes() != b]
        if bad:
            sys.exit("differs: " + ", ".join(str(p) for p in bad))
        return
    OUT.mkdir(parents=True, exist_ok=True)
    for p, b in files.items():
        p.write_bytes(b)
        print(p.relative_to(ROOT), len(b), "bytes")


if __name__ == "__main__":
    main()
