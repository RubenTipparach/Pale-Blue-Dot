"""Bake Sequoia's and Solaria's tree species to glTF (`intro-cutscene` design 23y).

Six species, four seeded variants each, the way the tree kit carries every
species (`pbd_core::tree_kit::VARIANTS`):

  Sequoia (after M41's `K.sequoia`):
    redwood  - the giant: a flared bole about two cells across at its foot,
               bare for 16 to 24 m, then a rust crown in five tapering tiers
    spire    - the young redwood, 7 to 11 m, rust tiers from low on the trunk
    glowcap  - a giant pale mushroom (2.5 to 4 m) and two smaller beside it,
               their pink caps glowing at night (the kit's glow flag)
  Solaria (after M41's `K.green`; yellow-green by the owner's word):
    orchard  - a round yellow-green fruit tree
    blossom  - a spreading garden tree, yellow-green with lilac and white flowers
    parasol  - a tall slender garden tree with a flat yellow-green canopy

Each file is `assets/models/flora/<species>.glb`: one mesh per variant
(`v0`..`v3`), each with a bark primitive and a crown primitive. Bark is
tubes with smooth normals round the bole (hard only where a branch meets
it); the crown is the kit's leaf cards, or for a mushroom its cap, a smooth
dome. Besides POSITION, NORMAL and TEXCOORD_0 every vertex carries the
kit's own attributes: `_CARD` (the card's id, 0..1, zero on bark), `_AO`
(root-to-tip occlusion) and `_CARDUP` (the card's own facing up the tree).
The mesh's extras hold the fruit anchors. The textures are the sheets' own
32 px tiles (`tools/art/flora_sheets.py`), named on the materials and bound
by `pbd_core::tree_kit::look`.

    python3 tools/art/flora_kits.py
"""

import json
import math
import struct
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "flora"
VARIANTS = 4


class Rng:
    """A small LCG, so a variant is the same tree on every machine."""

    def __init__(self, seed):
        self.s = (seed * 2654435761 + 12345) & 0xFFFFFFFF

    def f(self):
        self.s = (self.s * 1664525 + 1013904223) & 0xFFFFFFFF
        return self.s / 4294967296.0


def norm(v):
    v = np.asarray(v, dtype=np.float64)
    n = np.linalg.norm(v)
    return v / n if n > 1e-12 else v


class Geo:
    def __init__(self):
        self.p, self.n, self.uv, self.card, self.ao, self.up = [], [], [], [], [], []

    def vert(self, p, n, uv, card, ao, up=None):
        self.p.append(np.asarray(p, float))
        self.n.append(norm(n))
        self.uv.append(uv)
        self.card.append(card)
        self.ao.append(ao)
        self.up.append(norm(n)[1] if up is None else up)

    def tri(self, a, b, c):
        for v in (a, b, c):
            self.vert(*v)

    def quad(self, a, b, c, d):
        self.tri(a, b, c)
        self.tri(a, c, d)


def frame(axis):
    axis = norm(axis)
    t1 = norm(np.cross(axis, [0, 1, 0]) if abs(axis[1]) < 0.95 else np.cross(axis, [1, 0, 0]))
    t2 = np.cross(axis, t1)
    return t1, t2


def sweep(g, path, radii, sides, v_scale=1.2, ao=(0.6, 1.0), wobble=None):
    """A tube along `path` with smooth normals round it: one ring per path
    point, each ring's normal the radial direction (so a bole is round, not
    faceted), uv u round it and v up its length."""
    path = [np.asarray(p, float) for p in path]
    rings = []
    length = 0.0
    total = sum(np.linalg.norm(path[i + 1] - path[i]) for i in range(len(path) - 1)) or 1.0
    for i, p in enumerate(path):
        if i == 0:
            d = path[1] - path[0]
        elif i == len(path) - 1:
            d = path[-1] - path[-2]
        else:
            d = path[i + 1] - path[i - 1]
        if i > 0:
            length += np.linalg.norm(path[i] - path[i - 1])
        t1, t2 = frame(d)
        ring = []
        for k in range(sides + 1):
            a = k / sides * math.tau
            r = radii[i] * (1.0 + (wobble(i, k % sides) if wobble else 0.0))
            out = t1 * math.cos(a) + t2 * math.sin(a)
            ring.append((p + out * r, out, (k / sides, length / v_scale), length / total))
        rings.append(ring)
    for i in range(len(rings) - 1):
        for k in range(sides):
            a, b = rings[i][k], rings[i][k + 1]
            c, d = rings[i + 1][k + 1], rings[i + 1][k]

            def v(q):
                return (q[0], q[1], q[2], 0.0, ao[0] + (ao[1] - ao[0]) * q[3])

            g.quad(v(a), v(b), v(c), v(d))


def card(g, rnd, root, direction, length, w, cid, face=(0, 1, 0), n_out=None, twist=0.9):
    """The kit's `leaf_card`: a card rooted at `root`, running out along
    `direction`, its root edge half its tip's width, uv v = 0 at the root."""
    d = norm(direction)
    side = np.cross(face, d)
    if np.linalg.norm(side) < 1e-3:
        side = np.cross([1, 0, 0], d)
    side = norm(side)
    ang = (rnd.f() - 0.5) * twist
    side = norm(side * math.cos(ang) + np.cross(d, side) * math.sin(ang))
    n = norm(np.cross(d, side))
    if n[1] < 0:
        n = -n
    nn = norm(0.6 * np.asarray(n_out) + 0.4 * n) if n_out is not None else n
    root = np.asarray(root, float)
    tip = root + d * length
    a, b = root - side * w * 0.25, root + side * w * 0.25
    c, e = tip + side * w * 0.5, tip - side * w * 0.5
    up = n[1]
    g.quad((a, nn, (0.25, 0.0), cid, 0.7, up), (b, nn, (0.75, 0.0), cid, 0.7, up),
           (c, nn, (1.0, 1.0), cid, 1.0, up), (e, nn, (0.0, 1.0), cid, 1.0, up))


# ---- Sequoia ----


def bole_wobble(seed):
    def w(i, k):
        # buttress ridges at the foot, fading up the bole
        fade = max(0.0, 1.0 - i / 3.0)
        return fade * 0.18 * math.cos(k * 2.0 + seed) + 0.03 * math.sin(k * 3.1 + i * 1.7 + seed)
    return w


def tiered_conifer(rnd, bark, crown, base_y, top_y, tiers, r_lo, r_hi, cid0, trunk_r, droop=0.25):
    """A crown in tiers: each tier a ring of short branches out from the
    trunk, carrying needle-spray cards that droop out and down, and a cap
    of cards over it. Tiers taper from `r_lo` to `r_hi`."""
    span = top_y - base_y
    for t in range(tiers):
        f = t / max(tiers - 1, 1)
        y = base_y + span * f
        r = r_lo + (r_hi - r_lo) * f
        n = max(5, int(6 + r * 2.2))
        for k in range(n):
            az = k / n * math.tau + rnd.f() * 0.5 + t * 0.7
            out = np.array([math.cos(az), 0.0, math.sin(az)])
            start = np.array([0.0, y, 0.0]) + out * trunk_r * (1 - f * 0.7) * 0.8
            end = start + out * r * (0.75 + rnd.f() * 0.3) + np.array([0, -r * droop * 0.4, 0])
            sweep(bark, [start, end], [max(0.05, 0.12 * r / r_lo + 0.03), 0.03], 4, ao=(0.55, 0.8))
            cid = (cid0 + rnd.f() * 0.9) % 1.0 + 0.05
            for j in range(3):
                at = start + (end - start) * (0.25 + 0.3 * j)
                for s in (-1, 1):
                    side = np.cross(out, [0, 1, 0])
                    # sprays tilt up and down as well as out, so a tier is a
                    # layer of foliage a metre or so deep, not a flat disc
                    lift = (0.45 if (j + (s > 0)) % 2 else -0.35) + (rnd.f() - 0.5) * 0.3
                    dirv = norm(out * 0.8 + side * s * 0.55 + np.array([0, lift - droop, 0]))
                    card(crown, rnd, at, dirv, r * 0.42 + 0.25, r * 0.42 + 0.3, min(cid, 0.999),
                         n_out=norm(at - np.array([0, y + r * 0.3, 0])))
            card(crown, rnd, end, norm(out + np.array([0, -droop, 0])), r * 0.35 + 0.3, r * 0.4 + 0.3,
                 min(cid, 0.999), n_out=norm(end - np.array([0, y, 0])))
        # a cap of cards lying over the tier, so it reads as a mass from above
        for k in range(max(3, int(r * 1.5))):
            az = rnd.f() * math.tau
            at = np.array([math.cos(az) * r * 0.3, y + 0.35, math.sin(az) * r * 0.3])
            dirv = norm(np.array([math.cos(az), -0.25, math.sin(az)]))
            card(crown, rnd, at, dirv, r * 0.55, r * 0.5, min((cid0 + rnd.f()) % 1.0 + 0.02, 0.999),
                 n_out=np.array([0, 1.0, 0]))
    # the leader
    tip = np.array([0, top_y + 1.0, 0])
    for s in range(3):
        az = s / 3 * math.tau
        card(crown, rnd, np.array([0, top_y - 0.6, 0]), norm([math.cos(az) * 0.3, 1, math.sin(az) * 0.3]),
             1.6, 0.8, 0.5, n_out=np.array([0, 1.0, 0]))
    return tip


def redwood(v):
    rnd = Rng(1001 + v * 31)
    bark, crown = Geo(), Geo()
    bole = 16 + rnd.f() * 8          # bare for 16 to 24 m
    crown_lo = bole - 4
    crown_hi = bole + 5.5
    foot = 2.05
    heights = [0, 0.5, 1.2, 2.2, 4, 7, 10, bole * 0.8, crown_lo + 2, crown_hi, crown_hi + 1.2]
    radii = [foot, foot * 0.86, foot * 0.74, foot * 0.66, 1.25, 1.12, 1.02, 0.85, 0.62, 0.28, 0.05]
    lean = (rnd.f() - 0.5) * 0.25
    path = [(lean * (h / 30) ** 2, h, 0.0) for h in heights]
    sweep(bark, path, radii, 14, v_scale=2.4, ao=(0.5, 1.0), wobble=bole_wobble(v))
    tiered_conifer(rnd, bark, crown, crown_lo, crown_hi, 5, 4.2, 1.1, rnd.f(), 0.9)
    return bark, crown, []


def spire(v):
    rnd = Rng(1201 + v * 31)
    bark, crown = Geo(), Geo()
    h = 7 + rnd.f() * 4
    path = [(0, y, 0) for y in (0, 0.4, h * 0.3, h * 0.65, h + 0.8)]
    radii = [0.42, 0.34, 0.27, 0.16, 0.03]
    sweep(bark, path, radii, 8, v_scale=1.6, ao=(0.55, 1.0), wobble=bole_wobble(v + 3))
    tiered_conifer(rnd, bark, crown, 1.8, h, 6, 2.4, 0.55, rnd.f(), 0.3, droop=0.35)
    return bark, crown, []


def mushroom(bark, crown, rnd, at, height, cap_r, cid):
    """One mushroom: a pale stalk with a flared foot (bark), and its cap a
    smooth dome (the crown, cut by the solid mask), the gills under it pale."""
    at = np.asarray(at, float)
    bend = np.array([(rnd.f() - 0.5) * 0.4, 0, (rnd.f() - 0.5) * 0.4]) * height * 0.15
    ys = [0, 0.08, 0.25, 0.5, 0.75, 1.0]
    path = [at + np.array([0, height * y, 0]) + bend * y * y for y in ys]
    r0 = cap_r * 0.16
    radii = [r0 * 1.9, r0 * 1.35, r0 * 1.05, r0, r0 * 0.95, r0 * 0.9]
    sweep(bark, path, radii, 10, v_scale=1.0, ao=(0.55, 0.85))
    top = path[-1]
    # the cap: rings of a squashed dome, smooth normals off the ellipsoid
    rings, segs = 7, 18
    hgt = cap_r * 0.55
    pts = []
    for i in range(rings + 1):
        th = (i / rings) * (math.pi / 2) * 0.98
        row = []
        for k in range(segs + 1):
            a = k / segs * math.tau
            r = cap_r * math.cos(th)
            y = hgt * math.sin(th)
            # the rim curls down a little
            curl = -0.18 * cap_r * (1 - math.sin(th)) ** 3
            p = top + np.array([r * math.cos(a), y + curl, r * math.sin(a)])
            nrm = norm([math.cos(th) * math.cos(a) / cap_r, math.sin(th) / hgt, math.cos(th) * math.sin(a) / cap_r])
            row.append((p, nrm, (k / segs * 2.0 % 1.0001, i / rings)))
        pts.append(row)
    for i in range(rings):
        for k in range(segs):
            a, b = pts[i][k], pts[i][k + 1]
            c, d = pts[i + 1][k + 1], pts[i + 1][k]

            def vv(q, ring):
                ao = 0.75 + 0.25 * ring / rings
                return (q[0], q[1], q[2], cid, ao, q[1][1])

            crown.quad(vv(a, i), vv(b, i), vv(c, i + 1), vv(d, i + 1))
    # the gills: a shallow cone under the cap, pale, from the rim to the stalk
    under = []
    for k in range(segs + 1):
        a = k / segs * math.tau
        rim = pts[0][k][0]
        inner = top + np.array([r0 * math.cos(a), -0.02, r0 * math.sin(a)])
        under.append((rim, inner, a))
    for k in range(segs):
        (r1, i1, a1), (r2, i2, a2) = under[k], under[k + 1]
        n = np.array([0, -1.0, 0])
        bark.quad((r1, n, (k / segs, 0), 0.0, 0.6), (i1, n, (k / segs, 0.5), 0.0, 0.45),
                  (i2, n, ((k + 1) / segs, 0.5), 0.0, 0.45), (r2, n, ((k + 1) / segs, 0), 0.0, 0.6))


def glowcap(v):
    rnd = Rng(1401 + v * 31)
    bark, crown = Geo(), Geo()
    h = 2.5 + rnd.f() * 1.5
    mushroom(bark, crown, rnd, (0, 0, 0), h, 1.1 + rnd.f() * 0.5, 0.3 + rnd.f() * 0.4)
    for k in range(2):
        az = rnd.f() * math.tau
        d = 1.4 + rnd.f() * 0.6
        mushroom(bark, crown, rnd, (math.cos(az) * d, 0, math.sin(az) * d), 0.8 + rnd.f() * 0.8,
                 0.45 + rnd.f() * 0.3, 0.1 + rnd.f() * 0.8)
    return bark, crown, []


# ---- Solaria ----


def branching(rnd, bark, crown, p, anchors):
    """The kit's `branchTree` in spirit: a trunk, a crown of branches that
    split `depth` times, and leaf cards along every last branch."""
    twigs = []
    top = np.array([0.0, p["trunk_h"], 0.0])
    sweep(bark, [(0, 0, 0), (0, 0.3, 0), (0, p["trunk_h"] * 0.6, 0), top],
          [p["trunk_r"] * 1.35, p["trunk_r"] * 1.05, p["trunk_r"] * 0.9, p["trunk_r"] * 0.72], 8,
          ao=(0.55, 0.9))

    def br(at, d, length, r, depth):
        end = at + d * length
        mid = at + d * length * 0.5 + np.array([0, length * 0.05, 0])
        sweep(bark, [at, mid, end], [r, r * 0.85, r * p["taper"]], 5 if depth else 4, ao=(0.7, 0.9))
        if depth <= 1:
            twigs.append((at, end, d))
        if depth == 0:
            return
        for k in range(p["kids"]):
            t = 0.55 + 0.45 * (k + 1) / p["kids"]
            start = at + d * length * t
            az = rnd.f() * math.tau + k * 2.1
            side = np.array([math.cos(az), 0, math.sin(az)])
            nd = norm(d * math.cos(p["spread"]) + side * math.sin(p["spread"]) * (0.7 + rnd.f() * 0.6))
            nd = norm(nd + np.array([0, p["up"], 0]))
            br(start, nd, length * p["shrink"] * (0.8 + rnd.f() * 0.4), r * p["taper"] * 0.85, depth - 1)

    for k in range(p["crown"]):
        az = k / p["crown"] * math.tau + rnd.f()
        d = norm([math.cos(az) * math.sin(p["spread"]), math.cos(p["spread"]) + p["up"], math.sin(az) * math.sin(p["spread"])])
        at = top - np.array([0, rnd.f() * p["trunk_h"] * 0.2, 0])
        br(at, d, p["len"], p["trunk_r"] * 0.6, p["depth"])
    centre = np.array([0, p["trunk_h"] + p["len"] * 0.8, 0])
    for a, b, d in twigs:
        cid = 0.05 + rnd.f() * 0.94
        for c in range(p["cards"]):
            t = 0.3 + 0.7 * (c + 0.5) / p["cards"]
            root = a + (b - a) * t
            side = norm(np.cross(d, [0, 1, 0]))
            s = 1 if c % 2 else -1
            fan = d + side * s * p["fan"] * (0.6 + rnd.f() * 0.6)
            dirv = norm(fan + np.array([0, -p["droop"] + (rnd.f() - 0.5) * 0.3, 0]))
            card(crown, rnd, root, dirv, p["leaf"] * (0.8 + rnd.f() * 0.4), p["leaf"] * 0.8, cid,
                 n_out=norm(root - centre))
        card(crown, rnd, b, norm(d + np.array([0, 0.2, 0])), p["leaf"], p["leaf"] * 0.8, cid,
             n_out=norm(b - centre))
        anchors.append(list(b))
        anchors.append(list(a + (b - a) * 0.6))


def orchard(v):
    rnd = Rng(3001 + v * 31)
    bark, crown, anchors = Geo(), Geo(), []
    p = dict(trunk_h=1.6 + rnd.f() * 0.6, trunk_r=0.16, crown=6, len=1.4, depth=2, kids=2,
             spread=0.9, up=0.3, shrink=0.72, taper=0.7, leaf=0.8, cards=8, fan=0.9, droop=0.1)
    branching(rnd, bark, crown, p, anchors)
    return bark, crown, anchors


def blossom(v):
    rnd = Rng(3201 + v * 31)
    bark, crown, anchors = Geo(), Geo(), []
    p = dict(trunk_h=1.8 + rnd.f() * 0.8, trunk_r=0.2, crown=6, len=1.9, depth=2, kids=2,
             spread=1.05, up=0.2, shrink=0.7, taper=0.68, leaf=0.85, cards=8, fan=1.0, droop=0.2)
    branching(rnd, bark, crown, p, anchors)
    return bark, crown, []


def parasol(v):
    rnd = Rng(3401 + v * 31)
    bark, crown = Geo(), Geo()
    h = 6 + rnd.f() * 2.5
    lean = np.array([(rnd.f() - 0.5) * 0.8, 0, (rnd.f() - 0.5) * 0.8])
    path = [np.array([0, y, 0]) + lean * (y / h) ** 2 for y in np.linspace(0, h, 6)]
    sweep(bark, path, [0.26, 0.19, 0.16, 0.14, 0.12, 0.09], 8, ao=(0.55, 0.95))
    top = path[-1]
    n = 9
    for k in range(n):
        az = k / n * math.tau + rnd.f() * 0.4
        out = np.array([math.cos(az), 0, math.sin(az)])
        reach = 2.6 + rnd.f() * 0.9
        mid = top + out * reach * 0.5 + np.array([0, 0.35, 0])
        end = top + out * reach + np.array([0, 0.1, 0])
        sweep(bark, [top - np.array([0, 0.4, 0]), mid, end], [0.08, 0.05, 0.025], 4, ao=(0.7, 0.9))
        cid = 0.05 + rnd.f() * 0.94
        for j in range(4):
            at = top + out * reach * (0.25 + 0.22 * j) + np.array([0, 0.3, 0])
            for s in (-1, 1):
                side = np.cross(out, [0, 1, 0])
                dirv = norm(out * 0.5 + side * s + np.array([0, -0.12, 0]))
                card(crown, rnd, at, dirv, 1.2, 0.9, cid, n_out=np.array([0, 1.0, 0]), twist=0.4)
        card(crown, rnd, end, norm(out + np.array([0, -0.2, 0])), 1.0, 0.8, cid, n_out=np.array([0, 1.0, 0]))
    return bark, crown, []


SPECIES = {
    "redwood": (redwood, "umber_grove (2,1) bark", "umber_grove (0,2) rust crown"),
    "spire": (spire, "umber_grove (2,1) bark", "umber_grove (0,2) rust crown"),
    "glowcap": (glowcap, "umber_grove (1,1) stalk", "umber_grove (1,2) glowing cap"),
    "orchard": (orchard, "verdigris_garden (2,1) bark", "verdigris_garden (0,2) yellow-green leaves"),
    "blossom": (blossom, "verdigris_garden (2,1) bark", "verdigris_garden (1,2) blossom"),
    "parasol": (parasol, "verdigris_garden (2,1) bark", "verdigris_garden (0,2) yellow-green leaves"),
}


def write_glb(path, variants, materials):
    """A GLB of `variants` meshes, each [bark Geo, crown Geo], non-indexed."""
    blob = bytearray()
    views, accessors, meshes = [], [], []

    def add(arr, kind):
        arr = np.ascontiguousarray(arr, dtype=np.float32)
        while len(blob) % 4:
            blob.append(0)
        off = len(blob)
        blob.extend(arr.tobytes())
        views.append({"buffer": 0, "byteOffset": off, "byteLength": arr.nbytes})
        acc = {"bufferView": len(views) - 1, "componentType": 5126, "count": int(arr.shape[0]), "type": kind}
        if kind == "VEC3" and arr.shape[0]:
            acc["min"] = arr.min(axis=0).tolist()
            acc["max"] = arr.max(axis=0).tolist()
        accessors.append(acc)
        return len(accessors) - 1

    for vi, (bark, crown, anchors) in enumerate(variants):
        prims = []
        for mi, g in enumerate((bark, crown)):
            if not g.p:
                continue
            attrs = {
                "POSITION": add(np.array(g.p), "VEC3"),
                "NORMAL": add(np.array(g.n), "VEC3"),
                "TEXCOORD_0": add(np.array(g.uv), "VEC2"),
                "_CARD": add(np.array(g.card), "SCALAR"),
                "_AO": add(np.array(g.ao), "SCALAR"),
                "_CARDUP": add(np.array(g.up), "SCALAR"),
            }
            prims.append({"attributes": attrs, "material": mi, "mode": 4})
        meshes.append({"name": f"v{vi}", "primitives": prims,
                       "extras": {"anchors": [[round(float(c), 4) for c in a] for a in anchors]}})
    doc = {
        "asset": {"version": "2.0", "generator": "tools/art/flora_kits.py"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(meshes)))}],
        "nodes": [{"mesh": i, "name": f"v{i}"} for i in range(len(meshes))],
        "meshes": meshes,
        "materials": [{"name": "bark", "extras": {"tile": materials[0]}},
                      {"name": "crown", "extras": {"tile": materials[1]}}],
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    js = json.dumps(doc, separators=(",", ":")).encode()
    while len(js) % 4:
        js += b" "
    while len(blob) % 4:
        blob.append(0)
    total = 12 + 8 + len(js) + 8 + len(blob)
    out = struct.pack("<III", 0x46546C67, 2, total)
    out += struct.pack("<II", len(js), 0x4E4F534A) + js
    out += struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    path.write_bytes(out)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (fn, bark_tile, crown_tile) in SPECIES.items():
        variants = [fn(v) for v in range(VARIANTS)]
        write_glb(OUT / f"{name}.glb", variants, (bark_tile, crown_tile))
        counts = [len(b.p) + len(c.p) for b, c, _ in variants]
        print(f"assets/models/flora/{name}.glb: vertices per variant {counts}")
