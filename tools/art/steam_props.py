#!/usr/bin/env python3
"""Bake steam power's models (`steam-and-coal-power` task 4.1):
assets/models/props/steam_props.glb and its table steam_props.ron.

CLAUDE.md, "Models are baked, not built in code": the steam boiler, the
steam engine, its flywheel and the boiler's smoke puffs are made once by
this script and loaded by the game, which places them on their cells, turns
the flywheel by a transform and moves the puffs.

    python3 tools/art/steam_props.py            # write the files
    python3 tools/art/steam_props.py --check    # fail if they differ

Each mesh is in one of the settlement set's textures (brickdark, iron,
timber, fieldstone), sampled nearest and laid at the manifest's `repeat_m`,
so its texels match the walls beside it. Round bodies are smooth round
their curves and hard only at real creases. The boiler and the engine stand
on their foot at the origin, +y up and +z their front, inside their cell.
The flywheel is baked about its own axle at the origin, so the game turns
it about z and stands it at its row's `at`. A smoke puff is a pair of
crossed cards about the origin, one mesh for each frame of
textures/fire/smoke.png; the game stands them at the chimney's mouth (their
rows' `at`) and lifts them from there.
Deterministic: fixed numbers, sorted JSON keys.
"""

import json
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from automation_props import bevel_box  # noqa: E402
from wall_props import Mesh, cap, round_body  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"

# Where the chimney's mouth is, and where the flywheel's axle runs.
CHIMNEY = (-0.5, 2.62, -0.45)
AXLE = (0.42, 0.72, 0.0)
# The smoke sheet's frames, side by side.
SMOKE_FRAMES = 4


def turn_x(m, first=0):
    """Turn the vertices from `first` on a quarter about x: what was built
    about +y now runs along +z."""
    for i in range(first, len(m.pos)):
        x, y, z = m.pos[i]
        m.pos[i] = (x, -z, y)
        x, y, z = m.nrm[i]
        m.nrm[i] = (x, -z, y)


def move(m, by, first=0):
    for i in range(first, len(m.pos)):
        m.pos[i] = tuple(m.pos[i][k] + by[k] for k in range(3))


def inner_band(m, h0, h1, r, sides):
    """The inside of a ring: a round wall facing its own axis."""
    first, idx = len(m.pos), len(m.idx)
    round_body(m, [(h0, r), (h1, r)], sides)
    for i in range(first, len(m.nrm)):
        m.nrm[i] = tuple(-c for c in m.nrm[i])
    for t in range(idx, len(m.idx), 3):
        m.idx[t + 1], m.idx[t + 2] = m.idx[t + 2], m.idx[t + 1]


def ring_face(m, h, r0, r1, sides, up):
    """A flat ring between two radii at height `h`."""
    n = (0, 1 if up else -1, 0)
    rep = m.rep
    rows = []
    for k in range(sides + 1):
        a = 2.0 * math.pi * k / sides
        ca, sa = math.cos(a), math.sin(a)
        rows.append([m.vert((r * ca, h, r * sa), n, (r * ca / rep, r * sa / rep)) for r in (r0, r1)])
    for k in range(sides):
        a, b = rows[k]
        c, d = rows[k + 1]
        m.quad(a, b, d, c)


def spoke(m, angle, r0, r1, w0, w1, t0, t1):
    """One spoke of the wheel, lying flat before the wheel is turned: wide
    and thick at the hub, narrowing to the rim it runs into."""
    ca, sa = math.cos(angle), math.sin(angle)
    rep = m.rep

    def at(r, w, y):
        return (r * ca - w * sa, y, r * sa + w * ca)

    for side, n in ((1, (-sa, 0, ca)), (-1, (sa, 0, -ca))):
        v = [
            m.vert(at(r0, side * w0, -t0), n, (r0 / rep, -t0 / rep)),
            m.vert(at(r1, side * w1, -t1), n, (r1 / rep, -t1 / rep)),
            m.vert(at(r1, side * w1, t1), n, (r1 / rep, t1 / rep)),
            m.vert(at(r0, side * w0, t0), n, (r0 / rep, t0 / rep)),
        ]
        m.quad(v[0], v[1], v[2], v[3])
    for side in (1, -1):
        n = (0, side, 0)
        v = [
            m.vert(at(r0, -w0, side * t0), n, (r0 / rep, -w0 / rep)),
            m.vert(at(r1, -w1, side * t1), n, (r1 / rep, -w1 / rep)),
            m.vert(at(r1, w1, side * t1), n, (r1 / rep, w1 / rep)),
            m.vert(at(r0, w0, side * t0), n, (r0 / rep, w0 / rep)),
        ]
        m.quad(v[0], v[1], v[2], v[3])


def steam_boiler():
    """A dark brick firebox with an iron drum bedded into its top, a brick
    chimney rising out of its back corner and an iron fire door in front."""
    box = Mesh("steam_boiler_firebox", "brickdark")
    bevel_box(box, 0.0, 0.0, 0.95, 0.68, 0.0, 0.74, 0.08)
    # The drum lies along x, its ends dished, sunk into the brickwork.
    drum = Mesh("steam_boiler_drum", "iron")
    y, z, r = 1.0, 0.14, 0.4
    rings = [
        (-0.9, 0.1), (-0.86, 0.24), (-0.78, 0.34), (-0.66, r),
        (0.66, r), (0.78, 0.34), (0.86, 0.24), (0.9, 0.1),
    ]
    round_body(drum, rings, 18, x=y, z=z, axis="x")
    cap(drum, -0.9, 0.1, 18, up=False, x=y, z=z, axis="x")
    cap(drum, 0.9, 0.1, 18, up=True, x=y, z=z, axis="x")
    # The steam dome on its crown, running into the drum's curve.
    crown = y + r - 0.05
    steps = 5
    dome = [(crown, 0.17)] + [
        (crown + 0.1 + 0.16 * math.sin(i / steps * math.pi / 2), 0.03 + 0.14 * math.cos(i / steps * math.pi / 2))
        for i in range(steps + 1)
    ]
    round_body(drum, dome, 12, x=0.28, z=z)
    cap(drum, dome[-1][0], 0.03, 12, up=True, x=0.28, z=z)
    # The straps that hold the drum to the brick.
    straps = Mesh("steam_boiler_straps", "iron")
    for x in (-0.42, 0.42):
        round_body(
            straps,
            [(x - 0.05, r + 0.005), (x - 0.035, r + 0.025), (x + 0.035, r + 0.025), (x + 0.05, r + 0.005)],
            18, x=y, z=z, axis="x",
        )
    door = Mesh("steam_boiler_door", "iron")
    bevel_box(door, 0.1, 0.69, 0.26, 0.03, 0.14, 0.56, 0.02)
    # The chimney: a wide foot grown out of the firebox, a long taper and a
    # corbelled mouth.
    cx, top, cz = CHIMNEY
    stack = Mesh("steam_boiler_chimney", "brick")
    round_body(
        stack,
        [(0.5, 0.3), (0.74, 0.27), (1.0, 0.21), (top - 0.2, 0.15), (top - 0.12, 0.19), (top, 0.18)],
        12, x=cx, z=cz,
    )
    ring_face(stack, top, 0.12, 0.18, 12, up=True)
    move(stack, (cx, 0.0, cz), first=len(stack.pos) - 2 * 13)
    inner_band(stack, top - 0.3, top, 0.12, 12)
    move(stack, (cx, 0.0, cz), first=len(stack.pos) - 2 * 13)
    cap(stack, top - 0.3, 0.12, 12, up=True, x=cx, z=cz)
    return [box, drum, straps, door, stack]


def steam_engine():
    """A timber bed on stone footings carrying an iron cylinder, its rod
    out to the crank, and the bearing blocks the flywheel's axle runs in."""
    foot = Mesh("steam_engine_footing", "fieldstone")
    bevel_box(foot, 0.0, 0.0, 0.98, 0.4, 0.0, 0.12, 0.06)
    bed = Mesh("steam_engine_bed", "timber")
    bevel_box(bed, 0.0, 0.0, 0.92, 0.3, 0.12, 0.3, 0.05)
    ax, ay, _ = AXLE
    iron = Mesh("steam_engine_cylinder", "iron")
    # The cylinder along x, flanged at both ends, its back end dished.
    r = 0.2
    rings = [
        (-0.88, 0.08), (-0.85, 0.16), (-0.8, r + 0.03), (-0.76, r + 0.03), (-0.75, r),
        (-0.3, r), (-0.29, r + 0.03), (-0.25, r + 0.03), (-0.24, 0.07),
        # The rod out of the gland, to the crosshead.
        (-0.14, 0.05), (-0.13, 0.03), (0.25, 0.03),
    ]
    round_body(iron, rings, 14, x=0.56, z=0.0, axis="x")
    cap(iron, -0.88, 0.08, 14, up=False, x=0.56, z=0.0, axis="x")
    cap(iron, 0.25, 0.03, 14, up=True, x=0.56, z=0.0, axis="x")
    # The valve chest on top, eased into the barrel.
    bevel_box(iron, -0.52, 0.0, 0.2, 0.09, 0.7, 0.84, 0.03)
    # The saddles the cylinder sits in, wide at the bed.
    for x in (-0.68, -0.36):
        first = len(iron.pos)
        round_body(iron, [(0.3, 0.17), (0.44, 0.1)], 4, phase=math.pi / 4)
        move(iron, (x, 0.0, 0.0), first=first)
    # The bearing blocks either side of the crank, tapering up to the axle.
    for z in (-0.2, 0.2):
        first = len(iron.pos)
        round_body(iron, [(0.3, 0.15), (ay - 0.06, 0.09), (ay + 0.07, 0.08)], 4, phase=math.pi / 4)
        cap(iron, ay + 0.07, 0.08, 4, up=True)
        move(iron, (ax, 0.0, z), first=first)
    return [foot, bed, iron]


def flywheel():
    """The flywheel about its own axle at the origin: a heavy rim, six
    spokes narrowing into it, the hub, the axle through and the crank."""
    m = Mesh("steam_flywheel", "iron")
    z, sides = 0.44, 24
    # Built lying flat about +y, then turned so the axle runs along z.
    rim = [(z - 0.07, 0.5), (z - 0.05, 0.56), (z + 0.05, 0.56), (z + 0.07, 0.5)]
    round_body(m, rim, sides)
    inner_band(m, z - 0.07, z + 0.07, 0.47, sides)
    ring_face(m, z + 0.07, 0.47, 0.5, sides, up=True)
    ring_face(m, z - 0.07, 0.47, 0.5, sides, up=False)
    for k in range(6):
        first = len(m.pos)
        spoke(m, k * math.pi / 3, 0.07, 0.48, 0.05, 0.028, 0.045, 0.03)
        move(m, (0.0, z, 0.0), first=first)
    # The hub and the axle through both bearings, as one turned body.
    round_body(
        m,
        [(-0.3, 0.035), (-0.03, 0.035), (-0.02, 0.15), (0.02, 0.15), (0.03, 0.035),
         (z - 0.09, 0.035), (z - 0.07, 0.1), (z + 0.07, 0.1), (z + 0.09, 0.04), (z + 0.12, 0.035)],
        12,
    )
    cap(m, -0.3, 0.035, 12, up=False)
    cap(m, z + 0.12, 0.035, 12, up=True)
    # The crank's pin, off the axle, where the rod takes hold.
    round_body(m, [(-0.05, 0.022), (0.05, 0.022)], 8, x=0.12)
    cap(m, 0.05, 0.022, 8, up=True, x=0.12)
    cap(m, -0.05, 0.022, 8, up=False, x=0.12)
    turn_x(m)
    return [m]


def smoke():
    """A puff for each frame of the smoke sheet: two crossed cards, one
    metre across, about the origin."""
    out = []
    for f in range(SMOKE_FRAMES):
        m = Mesh("steam_smoke_%d" % f, "brick")
        u0, u1 = f / SMOKE_FRAMES, (f + 1) / SMOKE_FRAMES
        for dx, dz in ((1.0, 0.0), (0.0, 1.0)):
            n = (-dz, 0.0, dx)
            v = [
                m.vert((-0.5 * dx, -0.5, -0.5 * dz), n, (u0, 1.0)),
                m.vert((0.5 * dx, -0.5, 0.5 * dz), n, (u1, 1.0)),
                m.vert((0.5 * dx, 0.5, 0.5 * dz), n, (u1, 0.0)),
                m.vert((-0.5 * dx, 0.5, -0.5 * dz), n, (u0, 0.0)),
            ]
            m.quad(v[0], v[1], v[2], v[3])
        m.texture = "smoke"
        out.append(m)
    return out


def models():
    return steam_boiler() + steam_engine() + flywheel() + smoke()


# Which part each mesh is drawn as, and where the game stands it.
PART = {
    "steam_boiler_firebox": ("steam_boiler", (0.0, 0.0, 0.0)),
    "steam_boiler_drum": ("steam_boiler", (0.0, 0.0, 0.0)),
    "steam_boiler_straps": ("steam_boiler", (0.0, 0.0, 0.0)),
    "steam_boiler_door": ("steam_boiler", (0.0, 0.0, 0.0)),
    "steam_boiler_chimney": ("steam_boiler", (0.0, 0.0, 0.0)),
    "steam_engine_footing": ("steam_engine", (0.0, 0.0, 0.0)),
    "steam_engine_bed": ("steam_engine", (0.0, 0.0, 0.0)),
    "steam_engine_cylinder": ("steam_engine", (0.0, 0.0, 0.0)),
    "steam_flywheel": ("flywheel", AXLE),
}
for _f in range(SMOKE_FRAMES):
    PART["steam_smoke_%d" % _f] = ("smoke", CHIMNEY)


def glb(meshes):
    blob = bytearray()
    views, accessors, gmeshes, nodes = [], [], [], []

    def view(data, target):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), "target": target})
        blob.extend(data)
        return len(views) - 1

    for i, m in enumerate(meshes):
        def floats(vals, ty, extra=None):
            data = b"".join(struct.pack("<%df" % len(v), *v) for v in vals)
            acc = {"bufferView": view(data, 34962), "componentType": 5126, "count": len(vals), "type": ty}
            acc.update(extra or {})
            accessors.append(acc)
            return len(accessors) - 1

        lo = [min(p[k] for p in m.pos) for k in range(3)]
        hi = [max(p[k] for p in m.pos) for k in range(3)]
        p = floats([tuple(round(c, 6) for c in v) for v in m.pos], "VEC3", {"min": lo, "max": hi})
        n = floats([tuple(round(c, 6) for c in v) for v in m.nrm], "VEC3")
        t = floats([tuple(round(c, 6) for c in v) for v in m.uv], "VEC2")
        idata = struct.pack("<%dI" % len(m.idx), *m.idx)
        accessors.append({"bufferView": view(idata, 34963), "componentType": 5125, "count": len(m.idx), "type": "SCALAR"})
        gmeshes.append({
            "name": m.name,
            "primitives": [{"attributes": {"NORMAL": n, "POSITION": p, "TEXCOORD_0": t}, "indices": len(accessors) - 1}],
        })
        nodes.append({"mesh": i, "name": m.name})
    while len(blob) % 4:
        blob.append(0)
    doc = {
        "accessors": accessors,
        "asset": {"generator": "tools/art/steam_props.py", "version": "2.0"},
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
        "meshes": gmeshes,
        "nodes": nodes,
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
    }
    js = json.dumps(doc, sort_keys=True, separators=(",", ":")).encode()
    while len(js) % 4:
        js += b" "
    out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob))
    out += struct.pack("<II", len(js), 0x4E4F534A) + js
    out += struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    return out


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", at: (%.3f, %.3f, %.3f)),\n'
        % ((m.name, PART[m.name][0], m.texture) + tuple(PART[m.name][1]))
        for m in meshes
    )
    return (
        "// Steam power's baked models (tools/art/steam_props.py): each mesh's\n"
        "// name in steam_props.glb, the part it is drawn as, its texture (a\n"
        "// settlement texture, or `smoke` for the fire's smoke sheet) and where\n"
        "// the game stands it in its block, metres. Written by the script; do\n"
        "// not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    files = {OUT / "steam_props.glb": glb(meshes), OUT / "steam_props.ron": table(meshes).encode()}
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
