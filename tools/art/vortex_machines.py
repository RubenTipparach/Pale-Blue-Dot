#!/usr/bin/env python3
"""The vortex's six machines that are not forms of revolution
(`intro-cutscene` design 12 and 23r): the car, the steam train, the
sailing ship, the aeroplane, the jet and the antimatter ship, after M41's
tech kit (M38's car and tank engine, the drydock's three-master, the
hangar's Sharky and Dart, ship tiers' antimatter lander).

Each machine is a few smooth shapes, every one a profile turned round an
axis and then laid, stretched or swept into place (a hull, a boiler, a
fuselage, a wing, a wheel, a billowed sail), so no part is a box stuck on:
the normals are carried through the same stretch (inverse transpose), so a
stretched hull stays smooth. A machine's meshes are named
`<machine>__<texture>`; the game flies the parts of one machine together.
Each machine's largest size is 1 m; the game scales it.

Used by tools/art/vortex_model.py, which writes them into vortex.glb.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from saucer_model import Lathe  # noqa: E402


def ellipse(rx, ry, cy=0.0, n=12):
    """Half an ellipse from the bottom pole to the top, round y."""
    return [(rx * math.sin(math.pi * i / n), cy - ry * math.cos(math.pi * i / n)) for i in range(n + 1)]


def torus(r, t, n=10):
    return [(r + t * math.cos(2 * math.pi * i / n), t * math.sin(2 * math.pi * i / n)) for i in range(n + 1)]


def capsule(r, half, n=6):
    """A rounded rod round y, from -half - r to half + r."""
    lo = [(r * math.sin(math.pi / 2 * i / n), -half - r * math.cos(math.pi / 2 * i / n)) for i in range(n + 1)]
    hi = [(r * math.cos(math.pi / 2 * i / n), half + r * math.sin(math.pi / 2 * i / n)) for i in range(n + 1)]
    return lo + hi


def mat_mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def inv3(m):
    a, b, c = m
    det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    cof = [[(b[1] * c[2] - b[2] * c[1]), -(b[0] * c[2] - b[2] * c[0]), (b[0] * c[1] - b[1] * c[0])],
           [-(a[1] * c[2] - a[2] * c[1]), (a[0] * c[2] - a[2] * c[0]), -(a[0] * c[1] - a[1] * c[0])],
           [(a[1] * b[2] - a[2] * b[1]), -(a[0] * b[2] - a[2] * b[0]), (a[0] * b[1] - a[1] * b[0])]]
    return [[cof[j][i] / det for j in range(3)] for i in range(3)]


def scale(x, y, z):
    return [[x, 0, 0], [0, y, 0], [0, 0, z]]


ALONG_X = [[0, 1, 0], [-1, 0, 0], [0, 0, 1]]  # the turned axis (y) laid along x
ALONG_Z = [[1, 0, 0], [0, 0, -1], [0, 1, 0]]  # the turned axis (y) laid along z
UPRIGHT = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]


def sweep(k):
    """x moves back by k for every metre out along z (a swept wing)."""
    return [[1, 0, -k], [0, 1, 0], [0, 0, 1]]


class Part:
    """A lathed shape, laid by `m` (applied last first) and moved to `at`."""

    def __init__(self, texture, profile, segments, m, at, u=4, v=0.5, sweep_k=0.0):
        self.texture = texture
        self.lathe = Lathe("p", texture, None, "x", profile, segments, u, v)
        self.m, self.at, self.sweep_k = m, at, sweep_k


def place(part):
    """The part's points, normals, uvs and triangles, laid out. A sweep is
    by |z| (both wings swept back)."""
    m = part.m
    nm = [list(r) for r in zip(*inv3(m))]  # inverse transpose
    pos, nrm = [], []
    for p, n in zip(part.lathe.pos, part.lathe.nrm):
        q = [sum(m[i][k] * p[k] for k in range(3)) for i in range(3)]
        k = part.sweep_k
        sz = 1.0 if q[2] >= 0 else -1.0
        q[0] -= k * abs(q[2])
        w = [sum(nm[i][j] * n[j] for j in range(3)) for i in range(3)]
        if k:
            w[2] += k * sz * w[0]
        ln = math.sqrt(sum(c * c for c in w)) or 1.0
        pos.append(tuple(q[i] + part.at[i] for i in range(3)))
        nrm.append(tuple(c / ln for c in w))
    det = (m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
           + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]))
    idx = list(part.lathe.idx)
    if det < 0:
        idx = [i for t in range(0, len(idx), 3) for i in (idx[t], idx[t + 2], idx[t + 1])]
    return pos, nrm, list(part.lathe.uv), idx


def wheel(texture, x, z, r, w=0.05):
    """A wheel round z: a tyre and its disc, one turned profile."""
    prof = [(0.0, -w * 0.6), (r * 0.7, -w * 0.6), (r * 0.85, -w), (r, -w * 0.6), (r * 1.02, 0.0), (r, w * 0.6),
            (r * 0.85, w), (r * 0.7, w * 0.6), (0.0, w * 0.6)]
    return Part(texture, prof, 20, ALONG_Z, (x, r, z), u=2, v=0.3)


def car():
    body = capsule(0.1, 0.2, 6)
    return [
        Part("plank", body, 24, mat_mul(ALONG_X, scale(1.0, 1.0, 1.1)), (0.0, 0.2, 0.0), u=4, v=0.4),
        Part("linen", ellipse(0.16, 0.12, 0.0, 8)[6:], 20, scale(1.3, 1.0, 1.0), (-0.06, 0.27, 0.0), u=3, v=0.3),
        Part("iron", capsule(0.05, 0.05, 4), 16, ALONG_X, (0.33, 0.2, 0.0), u=2, v=0.2),
        wheel("iron", 0.2, 0.13, 0.085), wheel("iron", 0.2, -0.13, 0.085),
        wheel("iron", -0.2, 0.13, 0.085), wheel("iron", -0.2, -0.13, 0.085),
    ]


def steam_train():
    parts = [
        Part("iron", capsule(0.09, 0.2, 6), 24, ALONG_X, (0.12, 0.2, 0.0), u=4, v=0.4),
        Part("iron", [(0.0, 0.0), (0.035, 0.0), (0.03, 0.1), (0.055, 0.16), (0.0, 0.16)], 16, UPRIGHT, (0.33, 0.26, 0.0)),
        Part("timber", ellipse(0.11, 0.09, 0.0, 8)[4:], 4, scale(1.0, 1.6, 1.0), (-0.16, 0.22, 0.0), u=2, v=0.3),
        Part("plank", capsule(0.1, 0.12, 6), 24, mat_mul(ALONG_X, scale(1.0, 1.1, 1.0)), (-0.42, 0.21, 0.0), u=4, v=0.4),
    ]
    for x in (0.28, 0.12, -0.04, -0.36, -0.5):
        parts += [wheel("iron", x, 0.08, 0.06, 0.03), wheel("iron", x, -0.08, 0.06, 0.03)]
    return parts


def sheet(texture, w, h, bulge, at, n=6):
    """A billowed sail: a thin lathed disc stretched to w x h, bowed forward."""
    return Part(texture, [(0.0, 0.004), (0.5, 0.002), (0.5, -0.002), (0.0, -0.004)], n * 4,
                mat_mul(ALONG_X, scale(h, 1.0, w)), at, u=1, v=0.5)


def sailing_ship():
    hull = [(0.0, -0.5), (0.06, -0.47), (0.11, -0.3), (0.13, 0.0), (0.12, 0.3), (0.08, 0.45), (0.0, 0.52)]
    parts = [Part("plank", hull, 24, mat_mul(ALONG_X, scale(1.0, 0.9, 1.0)), (0.0, 0.12, 0.0), u=6, v=0.3)]
    for x, tall in ((0.22, 0.62), (0.0, 0.72), (-0.22, 0.56)):
        parts.append(Part("timber", capsule(0.01, tall / 2, 3), 8, UPRIGHT, (x, 0.12 + tall / 2, 0.0), u=1, v=0.3))
        for k, (hh, ww) in enumerate(((0.18, 0.24), (0.15, 0.2), (0.11, 0.15))):
            y = 0.24 + k * 0.17
            if y + hh / 2 < 0.12 + tall:
                parts.append(sheet("sailcloth", ww, hh, 0.03, (x + 0.01, y + hh / 2, 0.0)))
    return parts


def plane(jet):
    fus = ([(0.0, -0.5), (0.05, -0.42), (0.075, -0.1), (0.07, 0.2), (0.04, 0.42), (0.0, 0.5)] if jet else
           [(0.0, -0.45), (0.06, -0.38), (0.08, -0.15), (0.075, 0.15), (0.05, 0.35), (0.03, 0.45), (0.0, 0.47)])
    wing = ellipse(0.5, 0.012, 0.0, 10)
    k = 0.55 if jet else 0.0
    parts = [
        Part("iron" if jet else "linen", fus, 24, ALONG_X, (0.0, 0.1, 0.0), u=4, v=0.4),
        # the wings: a flat ellipse round its span, chord stretched, swept back on the jet
        Part("iron" if jet else "linen", wing, 20, scale(0.12 if jet else 0.14, 1.0, 1.0 if jet else 0.85),
             (0.04, 0.09, 0.0), u=2, v=0.3, sweep_k=k),
        Part("iron" if jet else "linen", ellipse(0.16, 0.008, 0.0, 8), 16, scale(0.07, 1.0, 1.0),
             (-0.43, 0.12, 0.0), u=2, v=0.3, sweep_k=k * 0.6),
        Part("iron" if jet else "linen", ellipse(0.12, 0.008, 0.0, 8), 16, [[0.07, 0, 0], [0, 0, 1.0], [0, 1.0, 0]],
             (-0.42, 0.2, 0.0), u=2, v=0.3),
    ]
    if not jet:
        parts.append(Part("timber", ellipse(0.13, 0.006, 0.0, 8), 12, [[0, 1.0, 0], [0.12, 0, 0], [0, 0, 1.0]],
                          (0.475, 0.1, 0.0), u=1, v=0.3))
    else:
        parts.append(Part("alien_panel", [(0.0, 0.0), (0.05, 0.0), (0.06, 0.06), (0.0, 0.06)], 16, ALONG_X,
                          (-0.5, 0.1, 0.0), u=2, v=0.3))
    return parts


def antimatter_ship():
    hull = [(0.0, 0.0), (0.16, 0.0), (0.2, 0.08), (0.12, 0.2), (0.1, 0.6), (0.06, 0.85), (0.0, 0.95)]
    parts = [
        Part("alien_panel", hull, 32, UPRIGHT, (0.0, 0.0, 0.0), u=6, v=0.4),
        Part("iron", torus(0.3, 0.025), 40, UPRIGHT, (0.0, 0.32, 0.0), u=8, v=0.2),
    ]
    for a in range(4):
        th = a * math.pi / 2
        c, s = math.cos(th), math.sin(th)
        # a strut from the hull to the ring, one rod laid out along its spoke
        parts.append(Part("iron", capsule(0.012, 0.1, 3), 8, [[0, c, -s], [1.0, 0, 0], [0, s, c]],
                          (c * 0.2, 0.32, s * 0.2), u=1, v=0.2))
        parts.append(Part("iron", [(0.0, 0.0), (0.03, 0.0), (0.02, 0.2), (0.0, 0.2)], 10, UPRIGHT,
                          (c * 0.16, -0.0, s * 0.16), u=1, v=0.2))
    return parts


MACHINES = [
    ("car", "era1", car),
    ("steam_train", "era1", steam_train),
    ("sailing_ship", "era1", sailing_ship),
    ("aeroplane", "era2", lambda: plane(False)),
    ("jet", "era2", lambda: plane(True)),
    ("antimatter_ship", "era4", antimatter_ship),
]


class Baked:
    def __init__(self, name, texture, part):
        self.name, self.texture, self.part, self.glow = name, texture, part, None
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []


def machines():
    """Each machine's meshes, one a texture, fitted to 1 m and stood on y 0."""
    out = []
    for name, era, make in MACHINES:
        parts = [place(p) + (p.texture,) for p in make()]
        allp = [q for pos, *_ in parts for q in pos]
        lo = [min(q[i] for q in allp) for i in range(3)]
        hi = [max(q[i] for q in allp) for i in range(3)]
        s = 1.0 / max(hi[i] - lo[i] for i in range(3))
        cx, cz = (lo[0] + hi[0]) / 2, (lo[2] + hi[2]) / 2
        by_tex = {}
        for pos, nrm, uv, idx, tex in parts:
            m = by_tex.setdefault(tex, Baked(f"{name}__{tex}", tex, era))
            base = len(m.pos)
            m.pos += [(round((q[0] - cx) * s, 5), round((q[1] - lo[1]) * s, 5), round((q[2] - cz) * s, 5)) for q in pos]
            m.nrm += [tuple(round(c, 5) for c in n) for n in nrm]
            m.uv += [(round(a, 5), round(b, 5)) for a, b in uv]
            m.idx += [base + i for i in idx]
        out += [by_tex[t] for t in sorted(by_tex)]
    return out
