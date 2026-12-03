#!/usr/bin/env python3
"""Bake M38 Land Transport's early car, small truck and tank engine
(`intro-cutscene` design 33): assets/models/props/land_transport.glb and its
table land_transport.ron.

CLAUDE.md, "Models are baked, not built in code". The game has no car or
engine yet; M38 (docs/mockups/land-transport.html, version 2, approved by
the owner on 2026-11-22) is the design. Each machine follows M38's
`carVehicle`, `truckVehicle` and `locoCar` piece by piece, at its sizes and
places, in its paints (`land_transport_art.py`, `lt_*`) and the game's own
`plank`, `boards` and `iron`, with two changes the game's rules require:

- each of M38's boxes is a chamfered block, its twelve edges bevelled and
  its corners cut, so no part reads as a primitive stuck on (the carts did
  the same with M38's carts, `land-transport` design 12); its faces keep
  hard normals at the bevels, which are real creases;
- each round part (a boiler, a smokebox, a chimney, a dome, a lamp, a
  barrel, a tyre) is turned, smooth round its axis, its ends rounded.

A wheel's face is M38's painted cap on a disc (spokes painted, not
modelled). The people M38 seats in them are left out: the vortex flies
machines. Every machine faces +x, its origin on the ground between its
axles, as M38's do. A machine's meshes are `<machine>__<texture>`.

    python3 tools/art/land_transport_models.py            # write the files
    python3 tools/art/land_transport_models.py --check    # fail if either differs
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from saucer_model import Lathe  # noqa: E402
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "land_transport.glb"
TABLE = ROOT / "assets" / "models" / "props" / "land_transport.ron"

# M38's texture scale: 32 px over 2 m.
REPEAT_M = 2.0


class Mesh:
    def __init__(self, name, texture, part):
        self.name, self.texture, self.part, self.glow = name, texture, part, None
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []

    def add(self, pos, nrm, uv, idx):
        base = len(self.pos)
        self.pos += pos
        self.nrm += nrm
        self.uv += uv
        self.idx += [base + i for i in idx]


def rot_xyz(rx, ry, rz):
    """three.js's Euler 'XYZ': Rx * Ry * Rz."""
    cx, sx, cy, sy, cz, sz = math.cos(rx), math.sin(rx), math.cos(ry), math.sin(ry), math.cos(rz), math.sin(rz)
    rxm = [[1, 0, 0], [0, cx, -sx], [0, sx, cx]]
    rym = [[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]
    rzm = [[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]
    return mul(mul(rxm, rym), rzm)


def mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def apply(m, p):
    return tuple(sum(m[i][k] * p[k] for k in range(3)) for i in range(3))


def unit(v):
    ln = math.sqrt(sum(c * c for c in v)) or 1.0
    return tuple(c / ln for c in v)


def sub(a, b):
    return tuple(a[i] - b[i] for i in range(3))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return sum(a[i] * b[i] for i in range(3))


def planar_uv(p, n):
    """Metres over M38's repeat on the face's own plane (M38's `boxGeo`
    lays u along the box's width or depth and v up it)."""
    ax = max(range(3), key=lambda k: abs(n[k]))
    if ax == 0:
        return (p[2] / REPEAT_M, p[1] / REPEAT_M)
    if ax == 1:
        return (p[0] / REPEAT_M, p[2] / REPEAT_M)
    return (p[0] / REPEAT_M, p[1] / REPEAT_M)


def chamfered(w, h, d, bevel=None):
    """A w x h x d block centred on the origin, its edges bevelled by
    `bevel` (a fifth of its thinnest side, at most 4 cm): six faces, twelve
    edge strips and eight corner triangles, each flat."""
    hx, hy, hz = w / 2, h / 2, d / 2
    b = bevel if bevel is not None else min(0.04, 0.2 * min(w, h, d))
    half = (hx, hy, hz)
    polys = []

    def pt(signs, inset):
        return tuple(signs[k] * (half[k] - (b if inset[k] else 0.0)) for k in range(3))

    for a in range(3):
        o = [k for k in range(3) if k != a]
        for s in (-1, 1):
            quad = []
            for s1, s2 in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                sg = [0, 0, 0]
                ins = [True, True, True]
                sg[a], sg[o[0]], sg[o[1]] = s, s1, s2
                ins[a] = False
                quad.append(pt(sg, ins))
            polys.append(quad)
    for c in range(3):
        a, bb = [k for k in range(3) if k != c]
        for sa in (-1, 1):
            for sb in (-1, 1):
                quad = []
                for sc in (-1, 1):
                    for on_a in (True, False):
                        sg = [0, 0, 0]
                        sg[a], sg[bb], sg[c] = sa, sb, sc
                        ins = [True, True, True]
                        ins[a if on_a else bb] = False
                        quad.append(pt(sg, ins))
                polys.append([quad[0], quad[1], quad[3], quad[2]])
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                sg = (sx, sy, sz)
                polys.append([pt(sg, [k != j for k in range(3)]) for j in range(3)])
    pos, nrm, idx = [], [], []
    for poly in polys:
        cen = tuple(sum(p[k] for p in poly) / len(poly) for k in range(3))
        n = unit(cross(sub(poly[1], poly[0]), sub(poly[2], poly[0])))
        if dot(n, cen) < 0:
            poly = list(reversed(poly))
            n = tuple(-c for c in n)
        base = len(pos)
        for p in poly:
            pos.append(p)
            nrm.append(n)
        for k in range(1, len(poly) - 1):
            idx += [base, base + k, base + k + 1]
    return pos, nrm, idx


class Machine:
    def __init__(self, name):
        self.name = name
        self.meshes = {}

    def mesh(self, texture):
        if texture not in self.meshes:
            self.meshes[texture] = Mesh("%s__%s" % (self.name, texture), texture, self.name)
        return self.meshes[texture]

    def bx(self, tex, w, h, d, x, y, z, rx=0.0, ry=0.0, rz=0.0):
        """M38's `bx`: a box w x h x d at (x, y, z), turned by Euler XYZ."""
        pos, nrm, idx = chamfered(w, h, d)
        m = rot_xyz(rx, ry, rz)
        at = (x, y, z)
        wp = [tuple(c + at[k] for k, c in enumerate(apply(m, p))) for p in pos]
        wn = [apply(m, n) for n in nrm]
        # uv in the box's own frame, so a turned box keeps its grain
        uv = [planar_uv(p, n) for p, n in zip(pos, nrm)]
        self.mesh(tex).add(wp, wn, uv, idx)

    def lathe(self, tex, profile, m, at, segments=16):
        """A profile [(r, y)] turned round y, laid by `m`, moved to `at`; u
        round it in M38's repeats, v along it by metres."""
        r_max = max(r for r, _ in profile)
        u = max(1, round(2 * math.pi * r_max / REPEAT_M))
        lat = Lathe("p", tex, None, "x", profile, segments, u, REPEAT_M)
        pos = [tuple(c + at[k] for k, c in enumerate(apply(m, p))) for p in lat.pos]
        nrm = [unit(apply(m, n)) for n in lat.nrm]
        det = (m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
               + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]))
        idx = list(lat.idx)
        if det < 0:
            idx = [i for t in range(0, len(idx), 3) for i in (idx[t], idx[t + 2], idx[t + 1])]
        self.mesh(tex).add(pos, nrm, list(lat.uv), idx)

    def cyl(self, tex, r, h, x, y, z, r2=None, n=12):
        """M38's `cyl`: upright, its foot at y, r at the foot and r2 at the
        top; its rims rounded."""
        top = r if r2 is None else r2
        e = min(0.03, 0.2 * min(r, top), 0.2 * h)
        prof = [(0.0, 0.0), (r - e, 0.0), (r, e), (top, h - e), (top - e, h), (0.0, h)]
        self.lathe(tex, prof, IDENT, (x, y, z), max(n, 12))

    def cyl_x(self, tex, r, length, x, y, z, n=16):
        """M38's `cylX`: along x, centred; its ends rounded."""
        e = min(0.04, 0.2 * r, 0.2 * length)
        hl = length / 2
        prof = [(0.0, -hl), (r - e, -hl), (r, -hl + e), (r, hl - e), (r - e, hl), (0.0, hl)]
        self.lathe(tex, prof, ALONG_X, (x, y, z), max(n, 16))

    def wheel(self, r, w, cap, tyre, x, y, z, axis_x=False):
        """M38's `wheel`: a tyre turned round the axle and its painted cap
        on both faces (spokes painted, not modelled)."""
        e = min(0.03, w * 0.3)
        hw = w / 2
        prof = [(r * 0.8, -hw), (r - e, -hw), (r, -hw + e), (r, hw - e), (r - e, hw), (r * 0.8, hw)]
        m = ALONG_X if axis_x else ALONG_Z
        self.lathe(tyre, prof, m, (x, y, z), 24)
        for side in (-1, 1):
            n = 24
            centre = (0.0, 0.0, side * (hw + 0.002))
            pos, nrm, uv, idx = [], [], [], []
            nn = (0.0, 0.0, float(side))
            pos.append(centre)
            nrm.append(nn)
            uv.append((0.5, 0.5))
            for k in range(n + 1):
                a = 2 * math.pi * k / n
                pos.append((r * 0.99 * math.cos(a), r * 0.99 * math.sin(a), centre[2]))
                nrm.append(nn)
                uv.append((0.5 + 0.5 * math.cos(a), 0.5 - 0.5 * math.sin(a)))
            for k in range(n):
                tri = [0, 1 + k, 2 + k]
                if side < 0:
                    tri = [0, 2 + k, 1 + k]
                idx += tri
            turn = [[0, 0, 1], [0, 1, 0], [-1, 0, 0]] if axis_x else IDENT
            wp = [tuple(c + (x, y, z)[k] for k, c in enumerate(apply(turn, p))) for p in pos]
            wn = [apply(turn, q) for q in nrm]
            self.mesh(cap).add(wp, wn, uv, idx)


IDENT = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]
ALONG_X = [[0, 1, 0], [-1, 0, 0], [0, 0, 1]]  # the turned axis (y) laid along x
ALONG_Z = [[1, 0, 0], [0, 0, -1], [0, 1, 0]]  # the turned axis (y) laid along z


def car():
    """M38's `carVehicle`: the early car."""
    g = Machine("early_car")
    for x in (-1.2, 1.2):
        for z in (-0.68, 0.68):
            g.wheel(0.38, 0.12, "lt_wheelcar", "lt_rubber", x, 0.38, z)
    g.bx("lt_black", 3.3, 0.14, 0.9, 0, 0.5, 0)
    g.bx("lt_green", 0.9, 0.5, 0.74, 1.22, 0.84, 0)
    g.bx("lt_brass", 0.08, 0.6, 0.72, 1.7, 0.86, 0)
    g.bx("lt_green", 0.18, 0.62, 1.28, 0.7, 0.92, 0)
    g.bx("lt_green", 1.95, 0.58, 1.28, -0.4, 0.88, 0)
    g.bx("lt_leather", 0.5, 0.18, 1.1, 0.25, 1.1, 0)
    g.bx("lt_leather", 0.12, 0.45, 1.1, 0.0, 1.35, 0)
    g.bx("lt_leather", 0.6, 0.18, 1.1, -0.85, 1.1, 0)
    g.bx("lt_leather", 0.12, 0.5, 1.1, -1.18, 1.38, 0)
    g.bx("lt_brass", 0.04, 0.5, 1.1, 0.68, 1.45, 0)
    for x, z in ((0.62, 0.6), (0.62, -0.6), (-1.3, 0.6), (-1.3, -0.6)):
        g.bx("lt_black", 0.04, 0.72, 0.04, x, 1.55, z)
    g.bx("lt_canvas", 2.05, 0.05, 1.3, -0.34, 1.92, 0)
    g.bx("lt_black", 2.05, 0.04, 1.32, -0.34, 1.89, 0)
    for x in (-1.2, 1.2):
        for z in (-0.7, 0.7):
            g.bx("lt_black", 0.86, 0.04, 0.26, x, 0.83, z, 0, 0, -0.15 if x > 0 else 0.15)
    for z in (-0.74, 0.74):
        g.bx("lt_black", 1.5, 0.04, 0.22, 0, 0.45, z)
    g.wheel(0.38, 0.12, "lt_wheelcar", "lt_rubber", -1.78, 0.9, 0, axis_x=True)
    for z in (-0.45, 0.45):
        g.cyl_x("lt_brass", 0.11, 0.2, 1.62, 1.12, z, 8)
        g.bx("lt_glass", 0.02, 0.16, 0.16, 1.73, 1.12, z)
    g.bx("lt_red", 0.04, 0.08, 0.08, -1.72, 0.95, 0.5)
    return g


def truck():
    """M38's `truckVehicle`: the small truck."""
    g = Machine("small_truck")
    for x in (-1.5, 1.5):
        for z in (-0.78, 0.78):
            g.wheel(0.45, 0.16, "lt_disc", "lt_rubber", x, 0.45, z)
    g.bx("lt_black", 4.5, 0.16, 1.0, 0, 0.62, 0)
    g.bx("lt_oxide", 0.95, 0.62, 0.86, 1.95, 1.02, 0)
    g.bx("lt_black", 0.08, 0.72, 0.84, 2.45, 1.02, 0)
    g.bx("lt_oxide", 1.15, 1.25, 1.75, 0.95, 1.33, 0)
    g.bx("lt_glass", 0.02, 0.48, 1.4, 1.53, 1.62, 0)
    for z in (-0.88, 0.88):
        g.bx("lt_glass", 0.6, 0.45, 0.02, 1.0, 1.62, z)
    g.bx("lt_roof", 1.3, 0.07, 1.85, 0.95, 1.99, 0)
    for x in (-1.5, 1.5):
        for z in (-0.82, 0.82):
            g.bx("lt_black", 1.0, 0.05, 0.3, x, 0.98, z)
    g.bx("plank", 2.75, 0.1, 1.9, -0.9, 1.02, 0)
    for z in (-0.93, 0.93):
        g.bx("boards", 2.75, 0.32, 0.05, -0.9, 1.22, z)
    g.bx("boards", 0.05, 0.32, 1.9, -2.26, 1.22, 0)
    for x, z in ((-0.1, 0.45), (-0.1, -0.45), (-1.0, 0.45)):
        g.bx("lt_crate", 0.8, 0.7, 0.8, x, 1.42, z)
    g.bx("lt_sack", 0.7, 0.45, 0.6, -1.0, 1.3, -0.4)
    for z in (0.4, -0.3):
        g.cyl("barrel", 0.26, 0.66, -1.8, 1.07, z)
    for z in (-0.6, 0.6):
        g.cyl_x("lt_black", 0.12, 0.2, 2.35, 1.38, z, 8)
        g.bx("lt_glass", 0.02, 0.18, 0.18, 2.46, 1.38, z)
    g.bx("lt_red", 0.04, 0.08, 0.08, -2.29, 1.0, 0.7)
    return g


def engine():
    """M38's `locoCar`: the metre-gauge tank engine."""
    g = Machine("tank_engine")
    for x in (-1.1, 0.0, 1.1):
        for z in (-0.5, 0.5):
            g.wheel(0.42, 0.1, "lt_trainwheel", "iron", x, 0.42, z)
    for z in (-0.57, 0.57):
        g.bx("iron", 2.3, 0.06, 0.04, 0, 0.42, z)
    g.bx("lt_black", 4.8, 0.3, 1.5, 0, 0.75, 0)
    for x in (-2.5, 2.5):
        g.bx("lt_red", 0.12, 0.35, 1.7, x, 0.78, 0)
        for z in (-0.55, 0.55):
            g.cyl_x("iron", 0.08, 0.2, x + math.copysign(0.15, x), 0.78, z, 6)
    g.cyl_x("lt_green", 0.58, 2.6, 0.75, 1.5, 0, 12)
    g.cyl_x("lt_black", 0.62, 0.55, 2.2, 1.5, 0, 12)
    g.cyl("lt_black", 0.15, 0.85, 2.2, 1.95, 0, 0.2, 8)
    g.cyl("lt_brass", 0.22, 0.45, 0.85, 1.95, 0, 0.16, 8)
    for z in (-0.64, 0.64):
        g.bx("lt_green", 2.1, 0.85, 0.36, 0.55, 1.33, z)
    g.bx("lt_green", 1.45, 1.6, 1.6, -1.55, 1.7, 0)
    for z in (-0.81, 0.81):
        g.bx("lt_glass", 0.5, 0.5, 0.02, -1.35, 2.1, z)
    g.bx("lt_glass", 0.02, 0.4, 0.5, -0.82, 2.15, 0.4)
    g.bx("lt_glass", 0.02, 0.4, 0.5, -0.82, 2.15, -0.4)
    g.bx("lt_roof", 1.65, 0.08, 1.8, -1.55, 2.54, 0)
    g.bx("lt_coal", 0.5, 0.6, 1.2, -2.25, 1.2, 0)
    g.bx("lt_black", 0.18, 0.3, 0.3, 2.5, 1.55, 0)
    g.bx("lt_glass", 0.02, 0.18, 0.18, 2.6, 1.55, 0)
    return g


def meshes():
    out = []
    for machine in (car(), truck(), engine()):
        out += sorted(machine.meshes.values(), key=lambda m: m.name)
    for m in out:
        m.pos = [tuple(round(c, 5) for c in p) for p in m.pos]
        m.nrm = [tuple(round(c, 5) for c in p) for p in m.nrm]
        m.uv = [tuple(round(c, 5) for c in p) for p in m.uv]
    return out


def table(ms):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: None, height_m: %.3f),\n'
        % (m.name, m.part, m.texture, max(p[1] for p in m.pos))
        for m in ms
    )
    return (
        "// M38's early car, small truck and tank engine (tools/art/land_transport_models.py):\n"
        "// each mesh's name in land_transport.glb, its machine, its settlement texture\n"
        "// and its top, m. Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    ms = meshes()
    data, text = glb(ms), table(ms)
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            sys.exit("differs: %s" % OUT)
        return
    OUT.write_bytes(data)
    TABLE.write_text(text)
    print(OUT.relative_to(ROOT), len(data), "bytes,", len(ms), "meshes")


if __name__ == "__main__":
    main()
