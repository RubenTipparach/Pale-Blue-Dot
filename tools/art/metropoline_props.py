#!/usr/bin/env python3
"""Bake Metropoline's city (`intro-cutscene` design 23y, Metropoline the
ecumenopolis): assets/models/props/metropoline_props.glb and its table
metropoline_props.ron.

CLAUDE.md, "Models are baked, not built in code": the ten buildings
(`pbd_core::ecumenopolis::PROTOTYPES`), the street lamp and the skyway's
tube are made once here; the game only places them on the lots, scales a
building across by the local cell width and sets a tube from one wall to
the next.

Each building is ONE loft up the zigzag outline of its cluster of hex
cells (every cell within k steps of its lot's, cells 2.833 m flat to flat,
a flat side toward each neighbour, the first neighbour along +x): sections
scaled about the centre at their foot and head, so a taper, a chamfer or a
setback continues the same faces, a setback's ledge a deck between the two
outlines. Normals are hard only at the outline's real corners and where a
band's slope changes; a spire's needle is lathed smooth. Its foot runs on
down 24 m in its podium texture, its plinth, so on a slope it stands on its
highest corner with no gap under it. A mesh per texture, named
`<building>_<texture>`: the podium, the glass or hab panels, the fin
texture on every other edge of a tower's shaft (the fins are the
texture's, never boxes), the crown and the roof.

A wall texture is 12 m across and 24 m up (four storeys by eight, its
storeys 3 m), so a storey line falls on a whole 3 m; the roof's and the
deck's are 3 m.

    python3 tools/art/metropoline_props.py            # write the files
    python3 tools/art/metropoline_props.py --check    # fail if they differ

Deterministic: fixed numbers, sorted JSON keys.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import Mesh  # noqa: E402
import solaria_props  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"

CELL = 2.833
WALL_U, WALL_V = 12.0, 24.0
PLINTH = 24.0
SQ3 = math.sqrt(3.0)

# pbd_core::ecumenopolis::PROTOTYPES, in order: (name, kind, k, height m).
PROTOTYPES = [
    ("hab_k2_24", "hab", 2, 24.0),
    ("hab_k3_36", "hab", 3, 36.0),
    ("hab_k2_48", "hab", 2, 48.0),
    ("hab_k3_60", "hab", 3, 60.0),
    ("tower_k3_72", "tower", 3, 72.0),
    ("tower_k3_111", "tower", 3, 111.0),
    ("tower_k3_150", "tower", 3, 150.0),
    ("tower_k3_186", "tower", 3, 186.0),
    ("spire_k4_204", "spire", 4, 204.0),
    ("spire_k5_282", "spire", 5, 282.0),
]
NEEDLE = 36.0


def storeys(y):
    return round(y / 3.0) * 3.0


def outline(k):
    """The cluster's outline, counter-clockwise seen from above (+y), as
    (x, z) corners: the boundary sides of its cells, chained."""
    cells = {(q, r) for q in range(-k, k + 1) for r in range(-k, k + 1) if abs(q + r) <= k}
    dirs = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)]
    rad = CELL / SQ3
    edges = {}
    for q, r in cells:
        cx, cz = CELL * (q + r / 2.0), CELL * SQ3 / 2.0 * r
        for n, (dq, dr) in enumerate(dirs):
            if (q + dq, r + dr) in cells:
                continue
            # the side facing neighbour n: its corners at n*60 -+ 30 degrees
            a0 = math.radians(60 * n - 30)
            a1 = math.radians(60 * n + 30)
            p0 = (cx + rad * math.cos(a0), cz + rad * math.sin(a0))
            p1 = (cx + rad * math.cos(a1), cz + rad * math.sin(a1))
            key = lambda p: (round(p[0], 4), round(p[1], 4))  # noqa: E731
            edges[key(p0)] = (p0, key(p1))
    start = min(edges)
    loop, at = [], start
    while True:
        p, nxt = edges[at]
        loop.append(p)
        at = nxt
        if at == start:
            break
    assert len(loop) == 6 * (2 * k + 1), (k, len(loop))
    # +z in a glTF is the model's front; seen from +y with x right and z
    # down the turn is clockwise, so reverse for counter-clockwise in (x, -z)
    return loop


class Loft:
    """A building's meshes by texture."""

    def __init__(self, name):
        self.name = name
        self.meshes = {}

    def mesh(self, texture):
        if texture not in self.meshes:
            self.meshes[texture] = Mesh("%s_%s" % (self.name, texture), texture)
        return self.meshes[texture]

    def band(self, ring, y0, y1, s0, s1, texture, fin=None, every=2):
        """A band of walls up the outline from scale s0 at y0 to s1 at y1;
        every `every`th edge in `fin`'s texture. Each edge its own flat
        face: the outline's corners are real creases."""
        run = 0.0
        n = len(ring)
        for e in range(n):
            (ax, az), (bx, bz) = ring[e], ring[(e + 1) % n]
            p = [(ax * s0, y0, az * s0), (bx * s0, y0, bz * s0), (bx * s1, y1, bz * s1), (ax * s1, y1, az * s1)]
            ux, uy, uz = (p[1][i] - p[0][i] for i in range(3))
            vx, vy, vz = (p[3][i] - p[0][i] for i in range(3))
            nrm = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
            # outward: away from the axis
            mx, mz = (ax + bx) / 2, (az + bz) / 2
            if nrm[0] * mx + nrm[2] * mz < 0:
                nrm = tuple(-c for c in nrm)
            length = math.hypot(bx - ax, bz - az) * (s0 + s1) / 2
            tex = fin if fin and e % every == 0 else texture
            m = self.mesh(tex)
            uv = [(run, y0), (run + length, y0), (run + length, y1), (run, y1)]
            v = [m.vert(p[i], nrm, (uv[i][0] / WALL_U, -uv[i][1] / WALL_V)) for i in range(4)]
            m.quad(*v)
            run += length

    def ring_face(self, ring, y, s_out, s_in, texture, up=True):
        """A level ring between the outline at s_out and at s_in (s_in 0: a
        cap to the centre), facing up or down."""
        m = self.mesh(texture)
        rep = m.rep
        nrm = (0, 1 if up else -1, 0)
        n = len(ring)
        if s_in <= 0:
            c = m.vert((0, y, 0), nrm, (0, 0))
            pts = [m.vert((x * s_out, y, z * s_out), nrm, (x * s_out / rep, z * s_out / rep)) for x, z in ring]
            for e in range(n):
                m.tri(c, pts[e], pts[(e + 1) % n])
            return
        outer = [m.vert((x * s_out, y, z * s_out), nrm, (x * s_out / rep, z * s_out / rep)) for x, z in ring]
        inner = [m.vert((x * s_in, y, z * s_in), nrm, (x * s_in / rep, z * s_in / rep)) for x, z in ring]
        for e in range(n):
            f = (e + 1) % n
            m.quad(outer[e], outer[f], inner[f], inner[e])

    def sections(self, ring, secs, roof):
        """`secs`: (y0, y1, s0, s1, texture, fin, every) up the building; a
        step in scale between two is a ledge of deck; the last is roofed."""
        for i, (y0, y1, s0, s1, tex, fin, every) in enumerate(secs):
            if i > 0:
                prev = secs[i - 1]
                if abs(prev[3] - s0) > 1e-6:
                    self.ring_face(ring, y0, prev[3], s0, "metro_deck")
            self.band(ring, y0, y1, s0, s1, tex, fin, every)
        last = secs[-1]
        if roof:
            self.ring_face(ring, last[1], last[3], 0.0, roof)


def hab(h):
    return [
        (-PLINTH, 3.0, 1.0, 1.0, "metro_podium", None, 2),
        (3.0, h, 1.0, 1.0, "metro_hab", "metro_fin", 6),
    ]


def tower(h):
    return [
        (-PLINTH, 3.0, 1.0, 1.0, "metro_podium", None, 2),
        (3.0, h - 6.0, 0.92, 0.86, "metro_glass", "metro_fin", 2),
        (h - 6.0, h, 0.84, 0.84, "metro_crown", None, 2),
    ]


def spire(h):
    a = storeys(h * 0.55)
    b = storeys(h * 0.88)
    return [
        (-PLINTH, 6.0, 1.0, 1.0, "metro_podium", None, 2),
        (6.0, a, 0.86, 0.8, "metro_glass", "metro_fin", 3),
        (a, a + 6.0, 0.8, 0.64, "metro_glass", None, 2),
        (a + 6.0, b, 0.64, 0.58, "metro_glass", "metro_fin", 3),
        (b, b + 9.0, 0.58, 0.58, "metro_crown", None, 2),
        (b + 9.0, h, 0.58, 0.12, "metro_fin", None, 2),
    ]


def needle(loft, k, h):
    """The spire's needle: lathed, smooth round, from the top's last scale
    to a point NEEDLE m over it."""
    m = loft.mesh("metro_fin")
    r0 = 0.12 * CELL * (k + 0.5)
    solaria_props.lathe(m, [(r0, h), (r0 * 0.45, h + NEEDLE * 0.6), (0.06, h + NEEDLE)], 10)


def building(name, kind, k, h):
    loft = Loft(name)
    ring = outline(k)
    if kind == "hab":
        loft.sections(ring, hab(h), "metro_roof")
    elif kind == "tower":
        loft.sections(ring, tower(h), "metro_roof")
    else:
        loft.sections(ring, spire(h), None)
        needle(loft, k, h)
    return [loft.meshes[t] for t in sorted(loft.meshes)]


def lamp():
    """A street lamp: one shaft tapering up and flaring into its lit hood."""
    shaft = Mesh("lamp_shaft", "metro_fin")
    solaria_props.lathe(shaft, [(0.16, 0.0), (0.14, 0.4), (0.08, 6.3), (0.30, 6.75)], 10, hard=(1,))
    hood = Mesh("lamp_hood", "metro_lamp")
    solaria_props.lathe(hood, [(0.30, 6.75), (0.34, 6.82), (0.26, 6.95), (0.0, 7.0)], 10)
    return [shaft, hood]


def skyway():
    """A skyway's tube, a metre long along +z: six-sided, 6 m wide and
    4.5 m high, its floor at y = 0, glass sides and a deck roof and belly."""
    w, hgt = 3.0, 4.5
    sec = [(-w, 1.0), (-w * 0.75, 0.0), (w * 0.75, 0.0), (w, 1.0 + 0.0), (w * 0.75, hgt), (-w * 0.75, hgt)]
    sec = [(-w, 1.5), (-w * 0.7, 0.0), (w * 0.7, 0.0), (w, 1.5), (w * 0.7, hgt), (-w * 0.7, hgt)]
    side = Mesh("skyway_tube", "metro_tube")
    deck = Mesh("skyway_deck", "metro_deck")
    for e in range(6):
        (ax, ay), (bx, by) = sec[e], sec[(e + 1) % 6]
        flat = abs(ay - by) < 1e-6
        m = deck if flat else side
        nx, ny = (by - ay), -(bx - ax)
        cx, cy = (ax + bx) / 2, (ay + by) / 2 - hgt / 2
        if nx * cx + ny * cy < 0:
            nx, ny = -nx, -ny
        if flat:
            uv = [(ax / 3.0, 0.0), (bx / 3.0, 0.0), (bx / 3.0, 1 / 3.0), (ax / 3.0, 1 / 3.0)]
        else:
            # the tube texture's rows run up its side: deck lip, glass, lit strip, belly
            top = max(ay, by)
            v0 = -(0.0 if ay == top else 3.0) / WALL_V
            v1 = -(0.0 if by == top else 3.0) / WALL_V
            uv = [(0.0, v0), (0.0, v1), (1.0 / WALL_U, v1), (1.0 / WALL_U, v0)]
        v = [
            m.vert((ax, ay, 0.0), (nx, ny, 0), uv[0]),
            m.vert((bx, by, 0.0), (nx, ny, 0), uv[1]),
            m.vert((bx, by, 1.0), (nx, ny, 0), uv[2]),
            m.vert((ax, ay, 1.0), (nx, ny, 0), uv[3]),
        ]
        m.quad(*v)
    return [side, deck]


def models():
    out = []
    for p in PROTOTYPES:
        out += building(*p)
    return out + lamp() + skyway()


def part_of(name):
    for p in PROTOTYPES:
        if name.startswith(p[0] + "_"):
            return p[0]
    return "lamp" if name.startswith("lamp") else "skyway"


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", height_m: %.3f),\n'
        % (m.name, part_of(m.name), m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// Metropoline's city (tools/art/metropoline_props.py): each mesh's name in\n"
        "// metropoline_props.glb, the building (pbd_core::ecumenopolis::PROTOTYPES),\n"
        "// lamp or skyway it is part of, its settlement texture and its height as\n"
        "// baked, metres. Written by the script; do not edit.\n"
        + "[\n" + rows + "]\n"
    )


def named(glb):
    """The glTF's `asset.generator` set to this script: the JSON chunk
    re-padded and the lengths written again."""
    import json
    import struct

    jlen = struct.unpack_from("<I", glb, 12)[0]
    doc = json.loads(glb[20:20 + jlen])
    doc["asset"]["generator"] = "tools/art/metropoline_props.py"
    js = json.dumps(doc, sort_keys=True, separators=(",", ":")).encode()
    while len(js) % 4:
        js += b" "
    rest = glb[20 + jlen:]
    return struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + len(rest)) + struct.pack("<II", len(js), 0x4E4F534A) + js + rest


def main():
    meshes = models()
    glb = named(solaria_props.glb(meshes))
    files = {OUT / "metropoline_props.glb": glb, OUT / "metropoline_props.ron": table(meshes).encode()}
    if "--check" in sys.argv:
        bad = [p for p, b in files.items() if not p.exists() or p.read_bytes() != b]
        if bad:
            sys.exit("differs: " + ", ".join(str(p) for p in bad))
        return
    for p, b in files.items():
        p.write_bytes(b)
        print(p.relative_to(ROOT), len(b), "bytes")
    print(sum(len(m.pos) for m in meshes), "vertices in", len(meshes), "meshes")


if __name__ == "__main__":
    main()
