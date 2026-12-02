#!/usr/bin/env python3
"""Bake the town walls' and wells' props (`building-planner` design 17, 18):
assets/models/props/wall_props.glb and its table wall_props.ron.

CLAUDE.md, "Models are baked, not built in code": the palisade's logs and
the well's windlass are props, made once by this script and loaded by the
game, which only places them (`building::cut::Prop`). The wall's runs, the
towers and the well's lining and parapet are planner pieces and stay cut in
code, as houses are.

    python3 tools/art/wall_props.py            # write the files
    python3 tools/art/wall_props.py --check    # fail if they differ

Each model is one mesh in one of the settlement set's textures, sampled
nearest and laid at the manifest's `repeat_m`, so its texels match the walls
beside it; its detail is the texture's. Curved bodies are smooth across
their round and hard only at real creases (a log's cut tip, a post's edge).
Every model stands on its foot at the origin, +y up and +z its front.
Deterministic: fixed numbers, sorted JSON keys.
"""

import json
import math
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"
MANIFEST = ROOT / "assets" / "textures" / "settlement" / "manifest.ron"

# The palisade's logs are baked at the palisade preset's height (4 layers)
# plus the 0.2 m sunk in the bank; the game scales them a little taller.
LOG_HEIGHT_M = 4.2


def repeat_m(name):
    text = MANIFEST.read_text()
    m = re.search(r'name: "%s",[^)]*repeat_m: ([0-9.]+)' % re.escape(name), text)
    r = float(m.group(1)) if m else 2.0
    return r if r > 0 else 2.0


class Mesh:
    def __init__(self, name, texture):
        self.name = name
        self.texture = texture
        self.rep = repeat_m(texture)
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []

    def vert(self, p, n, uv):
        self.pos.append(p)
        ln = math.sqrt(sum(c * c for c in n)) or 1.0
        self.nrm.append(tuple(c / ln for c in n))
        self.uv.append(uv)
        return len(self.pos) - 1

    def tri(self, a, b, c):
        # Wound counter-clockwise seen from the side its normals face.
        pa, pb, pc = self.pos[a], self.pos[b], self.pos[c]
        u = [pb[k] - pa[k] for k in range(3)]
        v = [pc[k] - pa[k] for k in range(3)]
        f = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        n = [self.nrm[a][k] + self.nrm[b][k] + self.nrm[c][k] for k in range(3)]
        if sum(f[k] * n[k] for k in range(3)) < 0:
            b, c = c, b
        self.idx += [a, b, c]

    def quad(self, a, b, c, d):
        self.tri(a, b, c)
        self.tri(a, c, d)


def round_body(m, rings, sides, x=0.0, z=0.0, axis="y", phase=0.0):
    """A round body through `rings` of (height, radius), smooth round its
    sides, a hard crease between rings whose slope changes: each ring pair
    is its own band with normals from its own slope."""
    rep = m.rep
    for (h0, r0), (h1, r1) in zip(rings, rings[1:]):
        band = []
        slope = (r0 - r1) / max(abs(h1 - h0), 1e-6)
        for k in range(sides + 1):
            a = phase + 2.0 * math.pi * k / sides
            ca, sa = math.cos(a), math.sin(a)
            row = []
            for h, r in ((h0, r0), (h1, r1)):
                if axis == "y":
                    p = (x + r * ca, h, z + r * sa)
                    n = (ca, slope, sa)
                else:
                    p = (h, x + r * ca, z + r * sa)
                    n = (slope, ca, sa)
                u = (2.0 * math.pi * max(r0, r1) * k / sides) / rep
                row.append(m.vert(p, n, (u, -h / rep)))
            band.append(row)
        for k in range(sides):
            a, b = band[k]
            c, d = band[k + 1]
            m.quad(a, c, d, b)


def cap(m, h, r, sides, up, x=0.0, z=0.0, axis="y"):
    rep = m.rep
    n = (0, 1 if up else -1, 0) if axis == "y" else (1 if up else -1, 0, 0)
    centre = m.vert((x, h, z) if axis == "y" else (h, x, z), n, (0.5, 0.5))
    ring = []
    for k in range(sides):
        a = 2.0 * math.pi * k / sides
        p = (x + r * math.cos(a), h, z + r * math.sin(a)) if axis == "y" else (h, x + r * math.cos(a), z + r * math.sin(a))
        ring.append(m.vert(p, n, (p[0] / rep, p[2] / rep)))
    for k in range(sides):
        a, b = ring[k], ring[(k + 1) % sides]
        if up:
            m.tri(centre, b, a)
        else:
            m.tri(centre, a, b)


def post(m, x, z, half, h0, h1, bevel):
    """A square post with its four edges bevelled: an octagon in plan."""
    pts = []
    for k in range(8):
        a = math.pi / 8 + k * math.pi / 4
        rr = half / math.cos(math.pi / 8) if k % 2 == 0 else half / math.cos(math.pi / 8) * (1 - bevel)
        pts.append((x + rr * math.cos(a), z + rr * math.sin(a)))
    rep = m.rep
    run = 0.0
    for k in range(8):
        (ax, az), (bx, bz) = pts[k], pts[(k + 1) % 8]
        nx, nz = (bz - az), -(bx - ax)
        if nx * ((ax + bx) / 2 - x) + nz * ((az + bz) / 2 - z) < 0:
            nx, nz = -nx, -nz
        ln = math.hypot(ax - bx, az - bz)
        v = [
            m.vert((ax, h0, az), (nx, 0, nz), (run / rep, -h0 / rep)),
            m.vert((bx, h0, bz), (nx, 0, nz), ((run + ln) / rep, -h0 / rep)),
            m.vert((bx, h1, bz), (nx, 0, nz), ((run + ln) / rep, -h1 / rep)),
            m.vert((ax, h1, az), (nx, 0, nz), (run / rep, -h1 / rep)),
        ]
        m.quad(v[0], v[3], v[2], v[1])
        run += ln
    top = [m.vert((px, h1, pz), (0, 1, 0), (px / rep, pz / rep)) for px, pz in pts]
    for k in range(1, 7):
        m.tri(top[0], top[k + 1], top[k])


def log(name, radius, tip, lean_tip, sides, knot):
    """A sharpened palisade log: a slightly irregular round trunk, a bulge
    at its knot, cut to a point above `tip` of its height."""
    m = Mesh(name, "bark")
    h = LOG_HEIGHT_M
    t = h * tip
    rings = [
        (0.0, radius * 1.04),
        (knot, radius * 1.07),
        (knot + 0.35, radius),
        (t, radius * 0.97),
    ]
    round_body(m, rings, sides, phase=lean_tip)
    # The cut tip: hard at its crease with the trunk, a short point.
    round_body(m, [(t, radius * 0.97), (h - 0.08, radius * 0.18), (h, 0.01)], sides, phase=lean_tip)
    cap(m, 0.0, radius * 1.04, sides, up=False)
    return m


def windlass():
    """The well's posts and windlass: two bevelled posts, the roller across
    their heads with its crank, the rope wound on it down to the bucket."""
    m = Mesh("windlass", "timber")
    for x in (-0.62, 0.62):
        post(m, x, 0.0, 0.07, 0.0, 1.25, 0.3)
    # The roller, smooth round, between the posts' heads.
    round_body(m, [(-0.58, 0.075), (0.58, 0.075)], 12, x=1.1, z=0.0, axis="x")
    cap(m, -0.58, 0.075, 12, up=False, x=1.1, axis="x")
    cap(m, 0.58, 0.075, 12, up=True, x=1.1, axis="x")
    # The crank's arm and grip past the right post.
    round_body(m, [(0.69, 0.025), (0.80, 0.025)], 8, x=1.1, axis="x")
    round_body(m, [(0.9, 0.02), (1.1, 0.02)], 8, x=0.79, z=0.0)
    # The rope down from the roller, and the bucket hung on it.
    round_body(m, [(0.62, 0.012), (1.03, 0.012)], 6)
    round_body(m, [(0.34, 0.12), (0.62, 0.15)], 14)
    cap(m, 0.34, 0.12, 14, up=False)
    return m


def trestle():
    """A wooden aqueduct's trestle (`early-automation` design 16.2): two
    splayed timber legs under a cap beam, braced across, a metre tall; the
    game stretches it to the channel's bed."""
    m = Mesh("aqueduct_trestle", "timber")
    rep = m.rep
    for x0, x1 in ((-0.42, -0.3), (0.42, 0.3)):
        # A leg leaning in from its foot to the cap: a bevelled post's
        # section swept up the lean.
        sides = 8
        ring = lambda y, cx: [  # noqa: E731
            (cx + 0.06 * math.cos(math.pi / 8 + k * math.pi / 4), y, 0.06 * math.sin(math.pi / 8 + k * math.pi / 4))
            for k in range(sides)
        ]
        lo, hi = ring(0.0, x0), ring(0.92, x1)
        for k in range(sides):
            a, b = lo[k], lo[(k + 1) % sides]
            c, d = hi[(k + 1) % sides], hi[k]
            ang = math.pi / 8 + (k + 0.5) * math.pi / 4
            n = (math.cos(ang), 0.0, math.sin(ang))
            v = [m.vert(p, n, (k * 0.05 / rep * 8, p[1] / rep)) for p in (a, b, c, d)]
            m.quad(v[0], v[3], v[2], v[1])
    # The cap beam the channel rests on, its ends eased.
    round_body(m, [(-0.5, 0.06), (-0.44, 0.08), (0.44, 0.08), (0.5, 0.06)], 8, x=0.96, z=0.0, axis="x")
    cap(m, -0.5, 0.06, 8, up=False, x=0.96, axis="x")
    cap(m, 0.5, 0.06, 8, up=True, x=0.96, axis="x")
    # A brace across the legs.
    round_body(m, [(-0.36, 0.035), (0.36, 0.035)], 6, x=0.45, z=0.0, axis="x")
    return m


def boundary_stone():
    """A town claim's boundary stone (`town-growth` design 1, task 4.4): one
    squat dressed stone, wider at its foot where it is sunk, its shoulders
    rounded into a domed head, a little out of round so no two faces read
    alike. Smooth round its body, one piece, in the settlement set's stone."""
    m = Mesh("boundary_stone", "stone")
    rep = m.rep
    sides = 14
    # (height, radius, how far out of round) up the stone.
    rings = [
        (-0.15, 0.24, 0.02),
        (0.0, 0.23, 0.025),
        (0.25, 0.2, 0.02),
        (0.48, 0.18, 0.015),
        (0.58, 0.15, 0.01),
        (0.64, 0.09, 0.006),
        (0.67, 0.0, 0.0),
    ]

    def ring_at(h, r, wobble, k):
        a = 2.0 * math.pi * k / sides
        # Out of round: a slow lobe, and flatter front and back faces.
        flat = 0.86 if abs(math.sin(a)) > 0.7 else 1.0
        rr = r * (1.0 + wobble * 4.0 * math.cos(2.0 * a + 0.7)) * flat
        return (rr * math.cos(a), h, rr * math.sin(a))

    grid = [[ring_at(h, r, w, k) for k in range(sides)] for h, r, w in rings]

    def normal(i, k):
        # Smooth: from the neighbours round and up the body.
        p = grid[i][k]
        if i == len(grid) - 1:
            return (0.0, 1.0, 0.0)
        left, right = grid[i][(k - 1) % sides], grid[i][(k + 1) % sides]
        down = grid[max(i - 1, 0)][k]
        up = grid[min(i + 1, len(grid) - 1)][k]
        t = [right[c] - left[c] for c in range(3)]
        s = [up[c] - down[c] for c in range(3)]
        n = (t[1] * s[2] - t[2] * s[1], t[2] * s[0] - t[0] * s[2], t[0] * s[1] - t[1] * s[0])
        if n[0] * p[0] + n[2] * p[2] < 0:
            n = tuple(-c for c in n)
        return n

    verts = []
    for i in range(len(grid)):
        row = []
        for k in range(sides + 1):
            p = grid[i][k % sides]
            u = (2.0 * math.pi * 0.22 * k / sides) / rep
            row.append(m.vert(p, normal(i, k % sides), (u, -p[1] / rep)))
        verts.append(row)
    for i in range(len(grid) - 1):
        for k in range(sides):
            a, b = verts[i][k], verts[i][k + 1]
            c, d = verts[i + 1][k + 1], verts[i + 1][k]
            m.quad(a, b, c, d)
    return m


def models():
    return [
        log("palisade_log_a", 0.17, 0.90, 0.0, 10, 1.3),
        log("palisade_log_b", 0.15, 0.92, 0.3, 9, 2.1),
        log("palisade_log_c", 0.19, 0.89, 0.6, 11, 0.8),
        windlass(),
        trestle(),
        boundary_stone(),
    ]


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
        "asset": {"generator": "tools/art/wall_props.py", "version": "2.0"},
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
        '    (model: "%s", texture: "%s", height_m: %.3f),\n'
        % (m.name, m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// The town walls' and wells' baked props (tools/art/wall_props.py):\n"
        "// each mesh's name in wall_props.glb, its settlement texture and its\n"
        "// height as baked, metres. Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    files = {OUT / "wall_props.glb": glb(meshes), OUT / "wall_props.ron": table(meshes).encode()}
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
