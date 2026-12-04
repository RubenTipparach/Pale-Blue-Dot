#!/usr/bin/env python3
"""Bake the owner's space shuttle for the vortex (`intro-cutscene` design 33,
round 7b): assets/models/props/shuttle.glb and its table shuttle.ron, and
its textures in the settlement set.

The owner, 2026-12-03: "the tenbris classic rockets are in, use those and my
spacehshuttle". The design is M21's Shuttle tab (docs/mockups/ship-tiers.html,
`shuStack`, `shuMountPlane`, `planeMesh("orbiter")`, `partMesh` "tank" and
"srb"; the tab as committed in 9ed6d370 and 316dca38, with the cradle the
owner moved up: "shuttle mount shoudl be higher, the upper connector isnt
connected to the shuttle"). Followed piece by piece, at its sizes:

- the external tank: twenty hex cells of `tank` (one game cell across, 1 m
  each) from 2 m up, its nose cone 2.2 m on top;
- two boosters at the hex beside it either way, sixteen cells of `srb`
  (0.78 of a cell across), a red cone on top and a bell under;
- the cradle's two forged arms off the tank's face, tapering into the
  orbiter's hardpoints at a fifth and four fifths of its length;
- the orbiter (10.5 m, 1.05 m round): its lathed hull, its double-delta
  wing and its fin (outlines extruded with their rounded bevel), its canopy
  (a teardrop faired into the hull's top), its three bells; nose up, belly
  to the tank, hung 5 m up.

Its textures: M21's own `tex-tank`, `tex-booster`, `tex-fin` and
`tex-engine` (docs/mockups/ship-tiers/, made by tools/art/ship_tiers_art.py)
copied byte for byte as `shu_tank`, `shu_booster`, `shu_fin` and
`shu_engine`; the orbiter's 16 px tile sheet `shuTiles` redrawn texel for
texel as `shu_tiles`; its belly, which M21 darkens by vertex colour where the
surface faces down, as `shu_belly`, the same sheet at M21's 0.16, worn by
the faces that face down; the canopy's glass as `shu_glass`. Repeats are
M21's (`tex(name, rx, ry)`) baked into the UVs.

y up, the stack's foot at the origin, the orbiter on its +z side. Meshes are
`shuttle__<texture>`.

    python3 tools/art/shuttle_model.py            # write the files
    python3 tools/art/shuttle_model.py --check    # fail if any differs
"""

import math
import re
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "docs" / "mockups" / "ship-tiers"
OUT = ROOT / "assets" / "models" / "props" / "shuttle.glb"
TABLE = ROOT / "assets" / "models" / "props" / "shuttle.ron"
TEX = ROOT / "assets" / "textures" / "settlement"
MANIFEST = TEX / "manifest.ron"

HW = 2.833
HR = HW / math.sqrt(3)
# PLANES.orbiter
L, R = 10.5, 1.05
WING = [(7.4, 0.9), (5.6, 1.5), (3.0, 2.6), (0.9, 4.9), (0.15, 4.9), (0.0, 0.9)]
TAIL = [(0.2, 0.7), (2.9, 0.7), (1.3, 3.7), (0.35, 3.7)]
COPIES = {"shu_tank": "tex-tank", "shu_booster": "tex-booster", "shu_fin": "tex-fin", "shu_engine": "tex-engine"}


# ---- vectors -------------------------------------------------------------------------

def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def unit(v):
    ln = math.sqrt(dot(v, v)) or 1.0
    return (v[0] / ln, v[1] / ln, v[2] / ln)


class Part:
    """A triangle soup: points, normals, uvs (three.js's v up)."""

    def __init__(self):
        self.tris = []  # [(p, n, uv) * 3]

    def tri(self, ps, ns, uvs):
        self.tris.append(list(zip(ps, ns, uvs)))

    def flat(self, ps, uvs, outward=None):
        n = unit(cross(sub(ps[1], ps[0]), sub(ps[2], ps[0])))
        if outward is not None and dot(n, outward) < 0:
            ps, uvs = [ps[0], ps[2], ps[1]], [uvs[0], uvs[2], uvs[1]]
            n = (-n[0], -n[1], -n[2])
        self.tri(ps, [n, n, n], uvs)

    def map(self, f, fn=None):
        """Move every point by f and every normal by fn (default f's linear part)."""
        out = Part()
        for t in self.tris:
            out.tris.append([(f(p), unit((fn or f)(n)) if fn else unit(sub(f(n), f((0, 0, 0)))), uv) for p, n, uv in t])
        return out


def rot_x(a):
    c, s = math.cos(a), math.sin(a)
    return lambda p: (p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c)


def moved(part, f, at=(0, 0, 0)):
    """Points through f then moved by at; normals through f."""
    out = Part()
    for t in part.tris:
        out.tris.append([(tuple(f(p)[k] + at[k] for k in range(3)), unit(f(n)), uv) for p, n, uv in t])
    return out


# ---- three.js's geometries -------------------------------------------------------------

def lathe(prof, segments, ru=1.0, rv=1.0):
    """three's LatheGeometry: (r, y) turned round y, u = i/segments, v by profile
    index; smooth normals round the axis and along the profile."""
    part = Part()
    n = len(prof)
    # profile normals: averaged segment normals (dy, -dr), as computeVertexNormals gives
    seg_n = []
    for (r0, y0), (r1, y1) in zip(prof, prof[1:]):
        d = (y1 - y0, -(r1 - r0))
        ln = math.hypot(*d) or 1.0
        seg_n.append((d[0] / ln, d[1] / ln))
    pn = []
    for j in range(n):
        a = seg_n[max(0, j - 1)]
        b = seg_n[min(len(seg_n) - 1, j)]
        v = (a[0] + b[0], a[1] + b[1])
        ln = math.hypot(*v) or 1.0
        pn.append((v[0] / ln, v[1] / ln))

    def vert(i, j):
        phi = 2 * math.pi * i / segments
        s, c = math.sin(phi), math.cos(phi)
        r, y = prof[j]
        nr, ny = pn[j]
        return (r * s, y, r * c), (nr * s, ny, nr * c), (i / segments * ru, j / (n - 1) * rv)

    for i in range(segments):
        for j in range(n - 1):
            a, b, c2, d = vert(i, j), vert(i + 1, j), vert(i + 1, j + 1), vert(i, j + 1)
            for tri in ((a, b, d), (b, c2, d)):
                ps = [t[0] for t in tri]
                face = cross(sub(ps[1], ps[0]), sub(ps[2], ps[0]))
                if dot(face, face) < 1e-12:
                    continue
                if dot(face, tri[0][1]) < 0:
                    tri = (tri[0], tri[2], tri[1])
                part.tri([t[0] for t in tri], [t[1] for t in tri], [t[2] for t in tri])
    return part


def prism(r_bottom, r_top, h, y0=0.0, x=0.0, z=0.0, ru=6.0, rv=1.0, sides=6):
    """three's CylinderGeometry (radialSegments `sides`), its foot at y0, flat
    faces (a hex cell), u round it at `ru` repeats, v up it at `rv`."""
    part = Part()
    for i in range(sides):
        t0, t1 = 2 * math.pi * i / sides, 2 * math.pi * (i + 1) / sides
        b0 = (x + r_bottom * math.sin(t0), y0, z + r_bottom * math.cos(t0))
        b1 = (x + r_bottom * math.sin(t1), y0, z + r_bottom * math.cos(t1))
        a0 = (x + r_top * math.sin(t0), y0 + h, z + r_top * math.cos(t0))
        a1 = (x + r_top * math.sin(t1), y0 + h, z + r_top * math.cos(t1))
        mid = (math.sin((t0 + t1) / 2), 0.0, math.cos((t0 + t1) / 2))
        u0, u1 = i / sides * ru, (i + 1) / sides * ru
        part.flat([b0, b1, a1], [(u0, 0), (u1, 0), (u1, rv)], mid)
        part.flat([b0, a1, a0], [(u0, 0), (u1, rv), (u0, rv)], mid)
        for y, r, up in ((y0, r_bottom, -1.0), (y0 + h, r_top, 1.0)):
            if r <= 0.0:
                continue
            c = (x, y, z)
            p0 = (x + r * math.sin(t0), y, z + r * math.cos(t0))
            p1 = (x + r * math.sin(t1), y, z + r * math.cos(t1))
            uv = lambda p: (0.5 + (p[0] - x) / (2 * r), 0.5 + (p[2] - z) / (2 * r))
            part.flat([c, p0, p1], [uv(c), uv(p0), uv(p1)], (0.0, up, 0.0))
    return part


def ears(poly):
    """Ear clipping of a simple polygon [(x, y)], counter-clockwise."""
    area = sum(poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1] for i in range(len(poly)))
    idx = list(range(len(poly)))
    if area < 0:
        idx.reverse()
    out = []

    def inside(p, a, b, c):
        def s(p1, p2, p3):
            return (p1[0] - p3[0]) * (p2[1] - p3[1]) - (p2[0] - p3[0]) * (p1[1] - p3[1])
        d1, d2, d3 = s(p, a, b), s(p, b, c), s(p, c, a)
        return not ((d1 < 0 or d2 < 0 or d3 < 0) and (d1 > 0 or d2 > 0 or d3 > 0))

    guard = 0
    while len(idx) > 3 and guard < 1000:
        guard += 1
        for k in range(len(idx)):
            i0, i1, i2 = idx[k - 1], idx[k], idx[(k + 1) % len(idx)]
            a, b, c = poly[i0], poly[i1], poly[i2]
            if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) <= 0:
                continue
            if any(inside(poly[j], a, b, c) for j in idx if j not in (i0, i1, i2)):
                continue
            out.append((i0, i1, i2))
            idx.pop(k)
            break
    out.append(tuple(idx))
    return out


def offset(poly, d):
    """Each corner moved out by d along its corners' mitred normal."""
    n = len(poly)
    area = sum(poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1] for i in range(n))
    sign = 1.0 if area > 0 else -1.0
    out = []
    for i in range(n):
        p, a, b = poly[i], poly[i - 1], poly[(i + 1) % n]
        e0 = (p[0] - a[0], p[1] - a[1])
        e1 = (b[0] - p[0], b[1] - p[1])
        n0 = (e0[1] * sign, -e0[0] * sign)
        n1 = (e1[1] * sign, -e1[0] * sign)
        l0, l1 = math.hypot(*n0) or 1, math.hypot(*n1) or 1
        m = (n0[0] / l0 + n1[0] / l1, n0[1] / l0 + n1[1] / l1)
        lm = math.hypot(*m) or 1
        m = (m[0] / lm, m[1] / lm)
        k = d / max(0.3, (m[0] * n0[0] / l0 + m[1] * n0[1] / l0))
        out.append((p[0] + m[0] * k, p[1] + m[1] * k))
    return out


def extrude(poly, depth, bt, bs, segs, ruv):
    """three's ExtrudeGeometry with a bevel: the shape at z = -bt and
    depth + bt, grown by bs round its middle, the bevel in `segs` steps;
    flat faces; uv the shape's own x, y (caps) and perimeter, z (sides)."""
    part = Part()
    rings = []
    for k in range(segs + 1):
        a = k / segs * math.pi / 2
        rings.append((-bt * math.cos(a), bs * math.sin(a)))
    for k in range(segs, -1, -1):
        a = k / segs * math.pi / 2
        rings.append((depth + bt * math.cos(a), bs * math.sin(a)))
    loops = [[(x, y, z) for x, y in offset(poly, grow)] for z, grow in rings]
    n = len(poly)
    centre = (sum(p[0] for p in poly) / n, sum(p[1] for p in poly) / n, depth / 2)
    per = [0.0]
    for i in range(n):
        a, b = poly[i], poly[(i + 1) % n]
        per.append(per[-1] + math.hypot(b[0] - a[0], b[1] - a[1]))
    for r in range(len(loops) - 1):
        lo, hi = loops[r], loops[r + 1]
        for i in range(n):
            j = (i + 1) % n
            q = [lo[i], lo[j], hi[j], hi[i]]
            uv = [(per[i] * ruv, lo[i][2] * ruv), (per[i + 1] * ruv, lo[j][2] * ruv),
                  (per[i + 1] * ruv, hi[j][2] * ruv), (per[i] * ruv, hi[i][2] * ruv)]
            mid = tuple(sum(p[k] for p in q) / 4 for k in range(3))
            out = sub(mid, (centre[0], centre[1], mid[2]))
            out = (out[0], out[1], mid[2] - centre[2])
            part.flat([q[0], q[1], q[2]], [uv[0], uv[1], uv[2]], out)
            part.flat([q[0], q[2], q[3]], [uv[0], uv[2], uv[3]], out)
    for loop, up in ((loops[0], -1.0), (loops[-1], 1.0)):
        for a, b, c in ears([(p[0], p[1]) for p in loop]):
            ps = [loop[a], loop[b], loop[c]]
            part.flat(ps, [(p[0] * ruv, p[1] * ruv) for p in ps], (0.0, 0.0, up))
    return part


# ---- M21's shuttle stack ----------------------------------------------------------------

def mirror_wing():
    return WING + [(a, -b) for a, b in reversed(WING)]


def orbiter():
    """planeMesh("orbiter"): parts by texture, in the plane's own frame (nose
    to -z, up +y)."""
    out = {"shu_tiles": Part(), "shu_belly": Part(), "shu_glass": Part(), "shu_engine": Part()}

    def tiles(part):
        # the belly: faces that face down wear the dark sheet (M21's bellyColours)
        for t in part.tris:
            ny = sum(n[1] for _, n, _ in t) / 3
            (out["shu_belly"] if ny < -0.25 else out["shu_tiles"]).tris.append(t)

    prof = [(0, 0), (0.62, 0), (0.9 * R, 0.12), (R, 0.9), (R, L - 3.4), (0.95 * R, L - 2.0), (0.78 * R, L - 1.05),
            (0.5 * R, L - 0.42), (0.22 * R, L - 0.1), (0, L)]
    tiles(moved(lathe(prof, 32, 8, 10), rot_x(-math.pi / 2)))
    # the wing: [0, -1, 0; 0, 0, 1; -1, 0, 0] on the shape's (x, y, z)
    wing = extrude(mirror_wing(), 0.14, 0.1, 0.12, 3, 0.5)
    wing = moved(wing, lambda p: (p[0], p[1], p[2] - 0.07))
    tiles(moved(wing, lambda p: (-p[1], p[2], -p[0]), (0.0, -0.5 * R, 0.0)))
    fin = extrude(TAIL, 0.1, 0.06, 0.08, 3, 0.5)
    fin = moved(fin, lambda p: (p[0], p[1], p[2] - 0.05))
    tiles(moved(fin, lambda p: (p[2], p[1], -p[0]), (0.0, 0.15, 0.0)))
    cp = lathe([(0, 0), (0.32, 0.25), (0.42, 0.8), (0.3, 1.7), (0, 2.4)], 16)
    cp = moved(cp, rot_x(-math.pi / 2))
    sq = lambda p: (p[0], p[1] * 0.55, p[2])
    cp2 = Part()
    for t in cp.tris:
        cp2.tris.append([(sq(p), unit((n[0], n[1] / 0.55, n[2])), uv) for p, n, uv in t])
    out["shu_glass"].tris += moved(cp2, lambda p: p, (0.0, 0.8 * R, -(L - 4.0))).tris
    bell = moved(lathe([(0.16, 0.05), (0.2, 0), (0.26, -0.18), (0.36, -0.5), (0.4, -0.72)], 16, 6, 1), rot_x(-math.pi / 2))
    for x, y in ((0, 0.35), (-0.42, -0.25), (0.42, -0.25)):
        b = moved(bell, lambda p: p, (x, y, 0.05))
        # double sided: the inside too
        out["shu_engine"].tris += b.tris
        out["shu_engine"].tris += [[(p, (-n[0], -n[1], -n[2]), uv) for p, n, uv in reversed(t)] for t in b.tris]
    return out


def stack():
    parts = {k: Part() for k in ("shu_tank", "shu_booster", "shu_fin", "shu_engine", "shu_arm")}
    # the tank: twenty cells from y 2, its nose cone (shuCone) at 23.1, 2.2 m tall
    for y in range(2, 22):
        parts["shu_tank"].tris += prism(HR, HR, 1.0, y).tris
    parts["shu_tank"].tris += prism(HR, 0.05, 2.2, 22.0).tris
    for q in (1, -1):
        x = HW * q
        for y in range(16):
            parts["shu_booster"].tris += prism(HR * 0.78, HR * 0.78, 1.0, y, x).tris
        # the top's red cone, 1 m, centred 1.5 over the top cell's foot
        parts["shu_fin"].tris += prism(HR * 0.78, 0.05, 1.0, 15 + 1.0, x).tris
        # the bell under the bottom cell
        parts["shu_engine"].tris += prism(HR * 0.5, HR * 0.35, 0.3, -0.3, x, 0.0, 6, 1).tris
    # the orbiter: put() turns it a quarter about x (nose up, belly to the tank) and hangs it 5 m up
    y0 = 5.0
    zp = HR + 1.3 + R
    plane = orbiter()
    turn = rot_x(math.pi / 2)
    for k, part in plane.items():
        parts.setdefault(k, Part()).tris += moved(part, turn, (0.0, y0, zp)).tris
    # the cradle's arms: CylinderGeometry(0.16, 0.34, 1.5, 8) laid along z, stretched to the reach
    reach = HR + 1.3 + R - (R * 0.92) - HR
    sz = max(0.6, reach / 1.5)
    arm = prism(0.34, 0.16, 1.5, -0.75, 0, 0, 1, 1, sides=8)
    arm = moved(arm, rot_x(math.pi / 2))
    for y in (y0 + L * 0.2, y0 + L * 0.78):
        parts["shu_arm"].tris += moved(arm, lambda p: (p[0], p[1], p[2] * sz), (0.0, y, HR + reach / 2)).tris
    return parts


# ---- textures ----------------------------------------------------------------------------

def tiles(dark=1.0):
    """M21's `shuTiles`, texel for texel; `dark` is bellyColours' 0.16."""
    pal = [(0xE4, 0xE9, 0xEE), (0xDF, 0xE6, 0xEE), (0xD4, 0xDC, 0xE4)]
    im = Image.new("RGB", (16, 16))
    px = im.load()
    for ty in range(2):
        for tx in range(2):
            c = pal[(tx * 2 + ty * 3) % 3]
            for y in range(8):
                for x in range(8):
                    px[tx * 8 + x, ty * 8 + y] = c
    for i in range(16):
        for p in ((i, 0), (i, 8), (0, i), (8, i)):
            px[p] = (0xA9, 0xB6, 0xC2)
    px[2, 2] = (0xF4, 0xF7, 0xFA)
    px[10, 11] = (0xF4, 0xF7, 0xFA)
    if dark != 1.0:
        for y in range(16):
            for x in range(16):
                r, g, b = px[x, y]
                px[x, y] = (round(r * dark), round(g * dark), min(255, round(b * dark * 1.04)))
    return im


def images():
    out = {"shu_tiles": tiles(), "shu_belly": tiles(0.16), "shu_glass": Image.new("RGB", (16, 16), (0x1C, 0x3A, 0x5A))}
    arm = Image.open(SRC / "tex-engine.png").convert("RGB")
    # M21's `dark`: tex-engine times 0x7a8890
    k = (0x7A / 255, 0x88 / 255, 0x90 / 255)
    out["shu_arm"] = Image.eval(arm, lambda v: v).copy()
    px = out["shu_arm"].load()
    for y in range(arm.height):
        for x in range(arm.width):
            r, g, b = px[x, y]
            px[x, y] = (round(r * k[0]), round(g * k[1]), round(b * k[2]))
    return out


class Mesh:
    def __init__(self, name, texture):
        self.name, self.texture, self.part, self.glow = name, texture, "shuttle", None
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []


def meshes():
    out = []
    for texture, part in sorted(stack().items()):
        if not part.tris:
            continue
        m = Mesh("shuttle__" + texture, texture)
        for t in part.tris:
            for p, n, uv in t:
                m.pos.append(tuple(round(c, 5) for c in p))
                m.nrm.append(tuple(round(c, 5) for c in n))
                # three.js's v up, glTF's down
                m.uv.append((round(uv[0], 5), round(1.0 - uv[1], 5)))
                m.idx.append(len(m.idx))
        out.append(m)
    return out


def table(ms):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: None, height_m: %.3f),\n'
        % (m.name, m.part, m.texture, max(p[1] for p in m.pos))
        for m in ms
    )
    return (
        "// The owner's space shuttle, M21's Shuttle tab (tools/art/shuttle_model.py): each mesh's\n"
        "// name in shuttle.glb, its part, its settlement texture and its top, m. Written by the\n"
        "// script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def manifest_text(text, sizes):
    rows = "".join("    (name: \"%s\", width: %d, height: %d, repeat_m: 0.0),\n" % (n, w, h) for n, (w, h) in sorted(sizes.items()))
    # in place where they stand, so the other scripts' rows keep their order
    lines = text.splitlines(keepends=True)
    mine = [k for k, line in enumerate(lines) if line.startswith('    (name: "shu_')]
    if mine:
        rest = [line for k, line in enumerate(lines) if k not in mine]
        return "".join(rest[:mine[0]]) + rows + "".join(rest[mine[0]:])
    at = text.rindex("  ],")
    return text[:at] + rows + text[at:]


def main():
    check = "--check" in sys.argv
    bad = []
    sizes = {}
    for name, src in COPIES.items():
        data = (SRC / (src + ".png")).read_bytes()
        dst = TEX / (name + ".png")
        sizes[name] = Image.open(SRC / (src + ".png")).size
        if check:
            if not dst.exists() or dst.read_bytes() != data:
                bad.append(dst)
        else:
            dst.write_bytes(data)
    for name, im in images().items():
        dst = TEX / (name + ".png")
        sizes[name] = im.size
        if check:
            if not dst.exists() or list(Image.open(dst).convert("RGB").getdata()) != list(im.getdata()):
                bad.append(dst)
        else:
            im.save(dst)
    ms = meshes()
    data, text = glb(ms), table(ms)
    man = MANIFEST.read_text()
    want = manifest_text(man, sizes)
    if check:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            bad.append(OUT)
        if want != man:
            bad.append(MANIFEST)
        if bad:
            sys.exit("differs: %s" % ", ".join(str(p.relative_to(ROOT)) for p in bad))
        return
    OUT.write_bytes(data)
    TABLE.write_text(text)
    MANIFEST.write_text(want)
    print(OUT.relative_to(ROOT), len(data), "bytes,", len(ms), "meshes")


if __name__ == "__main__":
    main()
