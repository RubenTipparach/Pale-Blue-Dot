#!/usr/bin/env python3
"""Bake early power's models (`early-power` design 4 to 8, 14):
assets/models/props/power_props.glb and its table power_props.ron.

CLAUDE.md, "Models are baked, not built in code": the windmill, the water
mill, the power pole, the electric lamp, the stove and the boiler are made
once by this script and loaded by the game, which only places them and
turns the parts that turn (the sails, the wheel) by a transform. The wire
between two poles spans two points and stays generated in code.

    python3 tools/art/power_props.py            # write the files
    python3 tools/art/power_props.py --check    # fail if they differ

Each model is one or more meshes, each in one of the settlement set's
textures (the mills' sailcloth and millwheel are drawn by
tools/art/early_power_art.py --game), sampled nearest and laid at the
manifest's `repeat_m`, so its texels match the walls beside it; its detail
is the texture's. Curved bodies are smooth round their curves and hard only
at real creases. Every model stands on its foot at the origin, +y up and +z
its front; a turning part turns about its own origin (the sails about +z,
the wheel about +x). Deterministic: fixed numbers, sorted JSON keys.
"""

import json
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import Mesh, cap, post, round_body  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"


def round_z(m, rings, sides):
    """A round body along z through `rings` of (z, radius), smooth round
    its sides: the sails' hub, which turns about z."""
    rep = m.rep
    for (h0, r0), (h1, r1) in zip(rings, rings[1:]):
        slope = (r0 - r1) / max(abs(h1 - h0), 1e-6)
        band = []
        for k in range(sides + 1):
            a = 2.0 * math.pi * k / sides
            ca, sa = math.cos(a), math.sin(a)
            band.append([
                m.vert((r * ca, r * sa, h), (ca, sa, slope), (2.0 * math.pi * max(r0, r1) * k / sides / rep, -h / rep))
                for h, r in ((h0, r0), (h1, r1))
            ])
        for k in range(sides):
            a, b = band[k]
            c, d = band[k + 1]
            m.quad(a, c, d, b)


def ring_x(m, x0, x1, r, sides, y, z):
    """A round bar along x at height y, depth z, capped both ends."""
    round_body(m, [(x0, r), (x1, r)], sides, x=y, z=z, axis="x")
    cap(m, x0, r, sides, up=False, x=y, z=z, axis="x")
    cap(m, x1, r, sides, up=True, x=y, z=z, axis="x")


def windmill_tower():
    """A tapered timber tower, eight-sided and smooth round, on a
    fieldstone foot, its cap thatched; the sails' hub at the front of the
    cap, 4.1 m up."""
    tower = Mesh("windmill_tower", "timber")
    round_body(tower, [(0.6, 1.15), (2.2, 1.0), (3.8, 0.82)], 8, phase=math.pi / 8)
    foot = Mesh("windmill_foot", "fieldstone")
    round_body(foot, [(0.0, 1.32), (0.35, 1.28), (0.6, 1.2)], 10)
    cap(foot, 0.0, 1.32, 10, up=False)
    roof = Mesh("windmill_cap", "thatch")
    round_body(roof, [(3.7, 0.98), (4.3, 0.86), (4.9, 0.45), (5.15, 0.05)], 10)
    cap(roof, 3.7, 0.98, 10, up=False)
    return [tower, foot, roof]


def sails():
    """Four sails on a hub, about +z: each a lattice of laths under cloth,
    cambered so the cloth bellies a little, smooth across the belly."""
    m = Mesh("windmill_sails", "sailcloth")
    rep = m.rep
    length, inner, width = 4.4, 0.45, 0.9
    steps = 8
    for k in range(4):
        a = k * math.pi / 2
        ca, sa = math.cos(a), math.sin(a)
        rows = []
        for i in range(steps + 1):
            t = i / steps
            r = inner + (length - inner) * t
            row = []
            for j in range(3):
                s = (j / 2.0 - 0.5) * width
                belly = 0.06 * (1 - (2 * j / 2.0 - 1) ** 2)
                px, py = r * ca - s * sa, r * sa + s * ca
                # The belly's slope across the sail gives the normal its lean.
                n = (-0.12 * (j - 1) * -sa, -0.12 * (j - 1) * ca, 1.0)
                row.append(m.vert((px, py, belly), n, (s / rep + 0.5, r / rep)))
            rows.append(row)
        for i in range(steps):
            for j in range(2):
                m.quad(rows[i][j], rows[i + 1][j], rows[i + 1][j + 1], rows[i][j + 1])
                # The back face, so the sail reads from behind.
        back = []
        for i in range(steps + 1):
            t = i / steps
            r = inner + (length - inner) * t
            row = []
            for j in range(3):
                s = (j / 2.0 - 0.5) * width
                belly = 0.06 * (1 - (2 * j / 2.0 - 1) ** 2) - 0.02
                px, py = r * ca - s * sa, r * sa + s * ca
                n = (0.12 * (j - 1) * -sa, 0.12 * (j - 1) * ca, -1.0)
                row.append(m.vert((px, py, belly), n, (s / rep + 0.5, r / rep)))
            back.append(row)
        for i in range(steps):
            for j in range(2):
                m.quad(back[i][j], back[i][j + 1], back[i + 1][j + 1], back[i + 1][j])
    hub = Mesh("windmill_hub", "timber")
    round_z(hub, [(-0.45, 0.1), (-0.25, 0.2), (0.0, 0.3), (0.25, 0.2), (0.32, 0.02)], 12)
    return [m, hub]


def mill_house():
    """The mill house on the bank: a plank body with bevelled corner posts
    of timber, under a thatched roof whose ridge runs along x."""
    body = Mesh("water_mill_house", "plank")
    w, d, h = 1.25, 1.1, 2.1
    rep = body.rep
    # Four walls, each bevelled into its neighbours by the corner posts.
    for (ax, az, bx, bz) in ((-w, d, w, d), (w, d, w, -d), (w, -d, -w, -d), (-w, -d, -w, d)):
        nx, nz = (bz - az), -(bx - ax)
        ln = math.hypot(nx, nz)
        nx, nz = nx / ln, nz / ln
        if nx * (ax + bx) + nz * (az + bz) < 0:
            nx, nz = -nx, -nz
        L = math.hypot(bx - ax, bz - az)
        v = [
            body.vert((ax, 0.0, az), (nx, 0, nz), (0, 0)),
            body.vert((bx, 0.0, bz), (nx, 0, nz), (L / rep, 0)),
            body.vert((bx, h, bz), (nx, 0, nz), (L / rep, -h / rep)),
            body.vert((ax, h, az), (nx, 0, nz), (0, -h / rep)),
        ]
        body.quad(v[0], v[3], v[2], v[1])
    frame = Mesh("water_mill_frame", "timber")
    for x in (-w, w):
        for z in (-d, d):
            post(frame, x, z, 0.13, 0.0, h + 0.05, 0.35)
    roof = Mesh("water_mill_roof", "thatch")
    rr = roof.rep
    eave, ridge = h, h + 1.0
    over = 0.25
    for side in (1, -1):
        n = (0.0, 0.7, 0.7 * side)
        a = roof.vert((-w - over, eave, side * (d + over)), n, (0, 0))
        b = roof.vert((w + over, eave, side * (d + over)), n, (2 * (w + over) / rr, 0))
        c = roof.vert((w + over, ridge, 0.0), n, (2 * (w + over) / rr, -1.4 / rr))
        e = roof.vert((-w - over, ridge, 0.0), n, (0, -1.4 / rr))
        roof.quad(a, b, c, e)
        # Its underside, so the eave reads from below.
        n2 = (0.0, -0.7, -0.7 * side)
        a = roof.vert((-w - over, eave - 0.05, side * (d + over)), n2, (0, 0))
        b = roof.vert((w + over, eave - 0.05, side * (d + over)), n2, (2 * (w + over) / rr, 0))
        c = roof.vert((w + over, ridge - 0.05, 0.0), n2, (2 * (w + over) / rr, -1.4 / rr))
        e = roof.vert((-w - over, ridge - 0.05, 0.0), n2, (0, -1.4 / rr))
        roof.quad(a, e, c, b)
    # The gables, plank, under the roof.
    for x in (-w, w):
        n = (1.0 if x > 0 else -1.0, 0, 0)
        a = body.vert((x, eave, -d), n, (0, 0))
        b = body.vert((x, eave, d), n, (2 * d / rep, 0))
        c = body.vert((x, ridge, 0.0), n, (d / rep, -1.0 / rep))
        body.tri(a, b, c)
    return [body, frame, roof]


def wheel():
    """The water wheel, about +x: a round rim each side, smooth round, and
    the paddle boards between them; its axle through the middle."""
    m = Mesh("water_mill_wheel", "millwheel")
    radius, half = 1.25, 0.35
    sides = 24
    rep = m.rep
    for x in (-half, half):
        # A rim: a ring of square section, smooth round the wheel.
        for (r0, r1, x0, x1) in ((radius, radius, x - 0.05, x + 0.05), (radius - 0.12, radius, x + 0.05, x + 0.05),
                                 (radius - 0.12, radius - 0.12, x + 0.05, x - 0.05), (radius, radius - 0.12, x - 0.05, x - 0.05)):
            band = []
            for k in range(sides + 1):
                a = 2 * math.pi * k / sides
                ca, sa = math.cos(a), math.sin(a)
                row = []
                for r, xx in ((r0, x0), (r1, x1)):
                    n = (xx - x, ca * (r - radius + 0.06), sa * (r - radius + 0.06))
                    if r0 == r1:
                        n = (0.0, ca * (1 if r0 == radius else -1), sa * (1 if r0 == radius else -1))
                    row.append(m.vert((xx, r * ca, r * sa), n, (2 * math.pi * r * k / sides / rep, xx / rep)))
                band.append(row)
            for k in range(sides):
                a, b = band[k]
                c, d = band[k + 1]
                m.quad(a, c, d, b)
    # Paddles: each a board across the rims, leaning back a little.
    paddles = 12
    for k in range(paddles):
        a = 2 * math.pi * (k + 0.5) / paddles
        ca, sa = math.cos(a), math.sin(a)
        ta, tb = -sa, ca
        for face in (1, -1):
            off = 0.03 * face
            n = (0.0, ta * face, tb * face)
            v = []
            for (x, r) in ((-half, radius - 0.45), (half, radius - 0.45), (half, radius + 0.05), (-half, radius + 0.05)):
                v.append(m.vert((x, r * ca + ta * off, r * sa + tb * off), n, ((x + half) / rep, r / rep)))
            if face > 0:
                m.quad(v[0], v[1], v[2], v[3])
            else:
                m.quad(v[0], v[3], v[2], v[1])
    axle = Mesh("water_mill_axle", "timber")
    ring_x(axle, -half - 0.6, half + 0.2, 0.1, 10, 0.0, 0.0)
    return [m, axle]


def pole():
    """A power pole: a tapered round post 4 m tall, a crossarm near the
    top, an insulator at each end and in the middle."""
    m = Mesh("power_pole", "poles")
    round_body(m, [(0.0, 0.14), (2.0, 0.12), (4.0, 0.1)], 10)
    cap(m, 4.0, 0.1, 10, up=True)
    arm = Mesh("power_pole_arm", "timber")
    ring_x(arm, -0.9, 0.9, 0.06, 8, 3.7, 0.0)
    ins = Mesh("power_pole_insulators", "iron")
    for x in (-0.75, 0.0, 0.75):
        round_body(ins, [(3.75, 0.05), (3.85, 0.06), (3.95, 0.035)], 8, x=x, z=0.0)
        cap(ins, 3.95, 0.035, 8, up=True, x=x, z=0.0)
    return [m, arm, ins]


def lamp():
    """An electric lamp on a short iron post: a flared shade over the
    bulb, the post bevelled."""
    m = Mesh("electric_lamp", "iron")
    post(m, 0.0, 0.0, 0.05, 0.0, 1.9, 0.3)
    round_body(m, [(1.85, 0.06), (1.95, 0.2), (2.1, 0.3), (2.16, 0.31)], 14)
    round_body(m, [(2.16, 0.31), (2.2, 0.08), (2.26, 0.03)], 14)
    cap(m, 1.85, 0.06, 14, up=False)
    return [m]


def stove():
    """The electric stove: an iron range, its corners bevelled, two round
    plates on its top and a door in its front painted by the texture."""
    m = Mesh("electric_stove", "iron")
    # The body as a bevelled post wide enough to be a range.
    post(m, 0.0, 0.0, 0.45, 0.0, 0.9, 0.18)
    for x in (-0.2, 0.2):
        round_body(m, [(0.9, 0.17), (0.94, 0.16)], 14, x=x, z=0.05)
        cap(m, 0.94, 0.16, 14, up=True, x=x, z=0.05)
    return [m]


def boiler():
    """The hot water boiler: a round copper-riveted tank on three legs,
    smooth round, its domed top and a pipe out to one side."""
    m = Mesh("boiler", "iron")
    round_body(m, [(0.3, 0.42), (0.34, 0.45), (1.4, 0.45), (1.45, 0.42)], 18)
    round_body(m, [(1.45, 0.42), (1.6, 0.32), (1.68, 0.12), (1.7, 0.02)], 18)
    cap(m, 0.3, 0.42, 18, up=False)
    for k in range(3):
        a = 2 * math.pi * k / 3
        round_body(m, [(0.0, 0.05), (0.32, 0.04)], 8, x=0.3 * math.cos(a), z=0.3 * math.sin(a))
    pipe = Mesh("boiler_pipe", "copperwire")
    ring_x(pipe, 0.4, 0.75, 0.05, 8, 1.1, 0.0)
    return [m, pipe]


def motor():
    """A motor fitted to a grinder or a mixer (design, "Fittings"): an iron
    drum along x, smooth round, its copper windings a band round its middle,
    and a timber pulley on its shaft that turns about x at the share. It
    sits on its foot beside the station's side."""
    m = Mesh("motor", "iron")
    round_body(m, [(-0.28, 0.16), (-0.24, 0.2), (0.24, 0.2), (0.28, 0.16)], 16, x=0.22, z=0.0, axis="x")
    cap(m, -0.28, 0.16, 16, up=False, x=0.22, z=0.0, axis="x")
    cap(m, 0.28, 0.16, 16, up=True, x=0.22, z=0.0, axis="x")
    post(m, 0.0, 0.0, 0.17, 0.0, 0.06, 0.3)
    wind = Mesh("motor_windings", "copperwire")
    round_body(wind, [(-0.12, 0.205), (-0.1, 0.215), (0.1, 0.215), (0.12, 0.205)], 16, x=0.22, z=0.0, axis="x")
    pulley = Mesh("motor_pulley", "timber")
    # About its own origin, so it turns about x by a transform.
    round_body(pulley, [(-0.05, 0.1), (-0.03, 0.12), (0.03, 0.12), (0.05, 0.1)], 14, x=0.0, z=0.0, axis="x")
    cap(pulley, -0.05, 0.1, 14, up=False, x=0.0, z=0.0, axis="x")
    cap(pulley, 0.05, 0.1, 14, up=True, x=0.0, z=0.0, axis="x")
    return [m, wind, pulley]


def bellows():
    """Bellows fitted to a forge: a leather bag between two planked boards,
    the bag one smooth body tapering to the nozzle, the boards bevelled. The
    upper board rises and falls by a transform at the share."""
    bag = Mesh("bellows", "hide")
    round_body(bag, [(-0.4, 0.05), (-0.3, 0.16), (0.1, 0.2), (0.3, 0.12), (0.42, 0.04)], 14, x=0.3, z=0.0, axis="x")
    cap(bag, -0.4, 0.05, 14, up=False, x=0.3, z=0.0, axis="x")
    cap(bag, 0.42, 0.04, 14, up=True, x=0.3, z=0.0, axis="x")
    board = Mesh("bellows_boards", "plank")
    post(board, -0.05, 0.0, 0.24, 0.07, 0.11, 0.35)
    top = Mesh("bellows_lid", "plank")
    post(top, -0.05, 0.0, 0.22, 0.0, 0.04, 0.35)
    return [bag, board, top]


def models():
    tower = windmill_tower()
    return (
        tower + sails() + mill_house() + wheel() + pole() + lamp() + stove() + boiler()
        + motor() + bellows()
    )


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
        p = floats(m.pos, "VEC3", {"min": lo, "max": hi})
        n = floats(m.nrm, "VEC3")
        t = floats(m.uv, "VEC2")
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
        "asset": {"generator": "tools/art/power_props.py", "version": "2.0"},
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


# Which block each mesh belongs to, and whether it turns: the game places
# every mesh of a block under its root, and turns a turning one.
BLOCK = {
    "windmill": ["windmill_tower", "windmill_foot", "windmill_cap"],
    "windmill_sails": ["windmill_sails", "windmill_hub"],
    "water_mill": ["water_mill_house", "water_mill_frame", "water_mill_roof"],
    "water_mill_wheel": ["water_mill_wheel", "water_mill_axle"],
    "power_pole": ["power_pole", "power_pole_arm", "power_pole_insulators"],
    "electric_lamp": ["electric_lamp"],
    "electric_stove": ["electric_stove"],
    "boiler": ["boiler", "boiler_pipe"],
    "motor": ["motor", "motor_windings"],
    "motor_pulley": ["motor_pulley"],
    "bellows": ["bellows", "bellows_boards"],
    "bellows_lid": ["bellows_lid"],
}


def table(meshes):
    part = {m: b for b, ms in BLOCK.items() for m in ms}
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", height_m: %.3f),\n'
        % (m.name, part[m.name], m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// Early power's baked models (tools/art/power_props.py): each mesh's\n"
        "// name in power_props.glb, the part it is drawn as, its settlement\n"
        "// texture and its height as baked, metres. Written by the script; do\n"
        "// not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    files = {OUT / "power_props.glb": glb(meshes), OUT / "power_props.ron": table(meshes).encode()}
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
