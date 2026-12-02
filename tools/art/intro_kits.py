#!/usr/bin/env python3
"""Bake the intro cutscene's world kits (`intro-cutscene` design 9, 14 and
23q): the ground the saucer flies low over at Sequoia and at the three far
worlds, and the far worlds' planet maps.

CLAUDE.md, "Models are baked, not built in code". A port of M41's own kits
(docs/mockups/intro-cutscene/kits.js `K.sequoia`, `K.dead`, `K.city`,
`K.green`), built from the game's pieces: the hex cell (2.833 m across, a
metre a layer), the game's tree, its settlement textures (tinted where M41
tints them) and the new city blocks of `city_blocks_art.py`. Each kit is
bent onto its world's sphere as M41's `bend` does, so it sits on the ground
the game draws round it.

Writes:
- assets/models/props/intro_kits.glb: one mesh a kit and material, named
  `<kit>_<material>`;
- assets/models/props/intro_kits.ron: each mesh's row (its kit, texture,
  tint, glow, alpha);
- assets/models/props/intro_kit_props.ron: the game's baked props placed in
  a kit (the dead world's rusted windmill, the green world's mills);
- assets/textures/bodies/map_necromoria.png, map_metropoline.png,
  map_metropoline_glow.png, map_solaria.png: the far worlds' maps, M41's
  `K.MAPS` painted from the game's atlas tiles.

    python3 tools/art/intro_kits.py            # write the files
    python3 tools/art/intro_kits.py --check    # fail if any differs

Deterministic: M41's hash, emulated bit for bit (JavaScript's doubles).
"""

import io
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
PROPS = ROOT / "assets" / "models" / "props"
OUT = PROPS / "intro_kits.glb"
TABLE = PROPS / "intro_kits.ron"
PLACED = PROPS / "intro_kit_props.ron"
BODIES = ROOT / "assets" / "textures" / "bodies"
ATLAS = ROOT / "assets" / "tilesets" / "atlas.png"

W = 2.833
R = W / math.sqrt(3)
ROW = 1.5 * R

# each world's radius, m (assets/config/intro_worlds.ron; Sequoia's the catalog's)
RADIUS = {"sequoia": 4800.0, "dead": 1200.0, "city": 2400.0, "green": 1200.0}


def i32(v):
    v = int(math.fmod(math.trunc(v), 4294967296.0)) if math.isfinite(v) else 0
    v &= 0xFFFFFFFF
    return v - 0x100000000 if v & 0x80000000 else v


def u32(v):
    return v & 0xFFFFFFFF


def hash2(x, y):
    """M41's `PBD.hash2`, as JavaScript computes it in doubles."""
    h = i32(float(x) * 374761393.0 + float(y) * 668265263.0)
    h = i32(float(h ^ (u32(h) >> 13)) * 1274126177.0)
    return u32(h ^ (u32(h) >> 16)) / 4294967296.0


def n2(x, y, s, k=0):
    return hash2(math.floor(x / s) + 3 + k, math.floor(y / s) + 9 - k)


def noise(x, y):
    return n2(x, y, 4) * 0.5 + n2(x, y, 2, 1) * 0.3 + n2(x, y, 1, 2) * 0.2


def par(r):
    return ((r % 2) + 2) % 2


def cell_xz(c, r, s=1.0):
    return (W * s * (c + 0.5 * par(r)), ROW * s * r)


def hex_pts(x, z, s=1.0):
    return [(x + R * s * math.cos(math.pi / 6 + i * math.pi / 3), z + R * s * math.sin(math.pi / 6 + i * math.pi / 3)) for i in range(6)]


def srgb(h):
    return ((h >> 16 & 255) / 255.0, (h >> 8 & 255) / 255.0, (h & 255) / 255.0)


class Geo:
    def __init__(self):
        self.pos, self.nrm, self.idx = [], [], []

    def face(self, pts, n):
        l = math.sqrt(sum(c * c for c in n)) or 1.0
        n = tuple(c / l for c in n)
        # wound so its front faces the way its normal does (the game draws
        # both sides, and lights a back face with its normal turned over)
        a, b, c = pts[0], pts[1], pts[2]
        u = [b[k] - a[k] for k in range(3)]
        v = [c[k] - a[k] for k in range(3)]
        g = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        if sum(g[k] * n[k] for k in range(3)) < 0:
            pts = list(reversed(pts))
        base = len(self.pos)
        for p in pts:
            self.pos.append(tuple(p))
            self.nrm.append(n)
        for k in range(1, len(pts) - 1):
            self.idx += [base, base + k, base + k + 1]


class Mesh:
    def __init__(self, name, pos, nrm, uv, idx):
        self.name, self.pos, self.nrm, self.uv, self.idx = name, pos, nrm, uv, idx


class GeoSet:
    """M41's GeoSet: geometry by material key."""

    def __init__(self):
        self.g = {}

    def geo(self, m):
        return self.g.setdefault(m, Geo())

    def box(self, m, x, y0, z, sx, sy, sz, ang=0.0):
        ca, sa = math.cos(ang), math.sin(ang)
        ex, ez = (ca, 0.0, sa), (-sa, 0.0, ca)
        hx, hz = sx / 2, sz / 2

        def P(a, b, h):
            return (x + ex[0] * a + ez[0] * b, y0 + h, z + ex[2] * a + ez[2] * b)

        neg = lambda v: tuple(-c for c in v)  # noqa: E731
        g = self.geo(m)
        g.face([P(hx, hz, 0), P(hx, -hz, 0), P(hx, -hz, sy), P(hx, hz, sy)], ex)
        g.face([P(-hx, -hz, 0), P(-hx, hz, 0), P(-hx, hz, sy), P(-hx, -hz, sy)], neg(ex))
        g.face([P(-hx, hz, 0), P(hx, hz, 0), P(hx, hz, sy), P(-hx, hz, sy)], ez)
        g.face([P(hx, -hz, 0), P(-hx, -hz, 0), P(-hx, -hz, sy), P(hx, -hz, sy)], neg(ez))
        g.face([P(-hx, -hz, sy), P(hx, -hz, sy), P(hx, hz, sy), P(-hx, hz, sy)], (0, 1, 0))
        g.face([P(-hx, -hz, 0), P(hx, -hz, 0), P(hx, hz, 0), P(-hx, hz, 0)], (0, -1, 0))

    def prism(self, top, side, pts, y0, y1, bottom=None):
        cx = sum(p[0] for p in pts) / len(pts)
        cz = sum(p[1] for p in pts) / len(pts)
        if top:
            self.geo(top).face([(p[0], y1, p[1]) for p in pts], (0, 1, 0))
        if bottom:
            self.geo(bottom).face([(p[0], y0, p[1]) for p in reversed(pts)], (0, -1, 0))
        if side:
            for i in range(len(pts)):
                a, b = pts[i], pts[(i + 1) % len(pts)]
                self.geo(side).face([(a[0], y0, a[1]), (b[0], y0, b[1]), (b[0], y1, b[1]), (a[0], y1, a[1])],
                                    ((a[0] + b[0]) / 2 - cx, 0, (a[1] + b[1]) / 2 - cz))

    def column(self, top, side, x, z, y0, y1, s=1.0):
        pts = hex_pts(x, z, s)
        self.prism(top, side, pts, y0, y1)
        return pts

    def tree(self, pts, x, z, y, tid, wood, leaf):
        """The game's tree (M41's `PBD.tree`): a trunk of 0.2 cell, 3 or 4 m,
        two 1 m layers of leaves."""
        def shrink(s):
            return [(x + (p[0] - x) * s, z + (p[1] - z) * s) for p in pts]

        trunk = 3 + (0 if hash2(tid, 7) < 0.5 else 1)
        self.prism(wood, wood, shrink(0.2), y, y + trunk, bottom=wood)
        self.prism(leaf, leaf, shrink(0.65 + 0.35 * hash2(tid, 1)), y + trunk, y + trunk + 1, bottom=leaf)
        self.prism(leaf, leaf, shrink(0.65 + 0.35 * hash2(tid, 2)), y + trunk + 1, y + trunk + 2, bottom=leaf)


# material key -> (settlement texture, tint, glow texture or None, emissive rgb or None, alpha)
MATS = {
    # Sequoia: tan sod, silt banks, a green river, redwoods, glowing mushroom caps
    "sq_sod": ("dirt", 0xE8C890, None, None, 1.0),
    "sq_sodside": ("dirt", 0xD8B890, None, None, 1.0),
    "sq_water": ("still_water", 0x86C47E, None, None, 1.0),
    "sq_silt": ("sand", 0xB89A74, None, None, 1.0),
    "sq_bark": ("bark", 0xC07A5A, None, None, 1.0),
    "sq_crown": ("leaves", 0xFF5A36, None, None, 1.0),
    "sq_stalk": ("plaster", 0xF0E4D8, None, None, 1.0),
    "sq_cap": ("plaster", 0xE89AAA, None, 0x5A1E2C, 1.0),
    # the dead world: lunar cells (the game's grey rock), basalt, scree, a dead town
    "l0": ("rubble", 0x8E8A86, None, None, 1.0),
    "l1": ("scree", 0x8A8682, None, None, 1.0),
    "l2": ("stone", 0x7E7A78, None, None, 1.0),
    "l3": ("gravel", 0x8A8580, None, None, 1.0),
    "basalt": ("basalt", 0xFFFFFF, None, None, 1.0),
    "scree": ("scree", 0xFFFFFF, None, None, 1.0),
    "bark": ("bark", 0xFFFFFF, None, None, 1.0),
    "fieldstone": ("fieldstone", 0xFFFFFF, None, None, 1.0),
    "brick": ("brick", 0xFFFFFF, None, None, 1.0),
    "stone": ("stone", 0xFFFFFF, None, None, 1.0),
    "brickdark": ("brickdark", 0xFFFFFF, None, None, 1.0),
    "slate": ("slate", 0xFFFFFF, None, None, 1.0),
    "rubble": ("rubble", 0xFFFFFF, None, None, 1.0),
    "iron": ("iron", 0xFFFFFF, None, None, 1.0),
    "beacon": ("iron", 0xFF4A30, None, 0xFF4A30, 1.0),
    # the city: its blocks, lit at night
    "city_pad": ("city_pad", 0xFFFFFF, None, None, 1.0),
    "city_panel": ("city_panel", 0xFFFFFF, None, None, 1.0),
    "city_roof": ("city_roof", 0xFFFFFF, None, None, 1.0),
    "city_vent": ("city_vent", 0xFFFFFF, None, None, 1.0),
    "city_facade": ("city_facade", 0xFFFFFF, "city_facade_glow", 0xFFFFFF, 1.0),
    "city_ground": ("bodies:map_metropoline", 0xFFFFFF, "bodies:map_metropoline_glow", 0xFFFFFF, 1.0),
    # the green world
    "still_water": ("still_water", 0xFFFFFF, None, None, 1.0),
    "grassside": ("dirt", 0xFFFFFF, None, None, 1.0),
    "grass": ("grass", 0xFFFFFF, None, None, 1.0),
    "meadow": ("meadow", 0xFFFFFF, None, None, 1.0),
    "leaves": ("leaves", 0xFFFFFF, None, None, 1.0),
    "timber": ("timber", 0xFFFFFF, None, None, 1.0),
    "whitewash": ("whitewash", 0xFFFFFF, None, None, 1.0),
    "poles": ("poles", 0xFFFFFF, None, None, 1.0),
    "solar_panel": ("solar_panel", 0xFFFFFF, None, None, 1.0),
    "glass": ("ice", 0xBFE8E0, None, None, 0.28),
}


def sequoia():
    GS = GeoSet()

    def river(c, r):
        return abs(r - round_js(math.sin(c * 0.22) * 3) - 4) <= 1

    def bank(c, r):
        return not river(c, r) and (river(c, r - 1) or river(c, r + 1))

    def hgt(c, r):
        return -1 if river(c, r) else math.floor(n2(c, r, 6) * 2)

    groves = []
    for r in range(-20, 21):
        for c in range(-20, 21):
            x, z = cell_xz(c, r)
            if math.hypot(x, z) > 56:
                continue
            y = hgt(c, r)
            if river(c, r):
                GS.column("sq_water", "sq_silt", x, z, y - 3, y)
                continue
            GS.column("sq_silt" if bank(c, r) else "sq_sod", "sq_sodside", x, z, y - 3, y)
            k = hash2(c * 7, r * 13)
            if not bank(c, r) and k > 0.955 and math.hypot(x, z) > 6:
                groves.append((x, z, y, c * 41 + r))
            elif not bank(c, r) and 0.9 < k < 0.92:
                h = 1.5 + hash2(c, r) * 2.5
                GS.column(None, "sq_stalk", x, z, y, y + h, 0.16)
                GS.column("sq_cap", "sq_cap", x, z, y + h, y + h + 0.6, 0.62)
                GS.prism(None, None, hex_pts(x, z, 0.62), y + h, y + h, bottom="sq_cap")
    for x, z, y, tid in groves:
        tall = 16 + math.floor(hash2(tid, 3) * 8)
        GS.column(None, "sq_bark", x, z, y, y + tall, 0.62)
        yy = y + tall - 4
        for sc, hh in [(1.9, 2), (1.6, 2), (1.25, 2), (0.85, 2), (0.45, 1.5)]:
            GS.prism("sq_crown", "sq_crown", hex_pts(x, z, sc), yy, yy + hh, bottom="sq_crown")
            yy += hh
    # where Quo stops (design 17): cell (0, 6); checked against intro_worlds.ron's spot
    px, pz = cell_xz(0, 6)
    assert (px, hgt(0, 6), round(pz, 4)) == (0.0, 1, 14.7207), (px, hgt(0, 6), pz)
    return GS, []


def round_js(v):
    return math.floor(v + 0.5)


def dead():
    GS = GeoSet()
    CR = [(-22, 14, 9), (26, -18, 12), (-8, -30, 6)]

    def hgt(x, z):
        y = math.floor(n2(x, z, 9) * 3)
        for cx, cz, r in CR:
            d = math.hypot(x - cx, z - cz) / r
            if d < 1:
                y -= round_js(3 * (1 - d * d))
            elif d < 1.35:
                y += 1
        return y

    for r in range(-22, 23):
        for c in range(-22, 23):
            x, z = cell_xz(c, r)
            if math.hypot(x, z) > 58:
                continue
            y = hgt(x, z)
            GS.column(["l0", "l1", "l2", "l3"][math.floor(hash2(c, r) * 3.99)], "basalt" if hash2(c * 3, r) > 0.5 else "scree", x, z, y - 4, y)
            if hash2(c * 7, r * 5) > 0.96 and math.hypot(x, z) > 12:
                tall = 3.5 if hash2(c, r * 3) > 0.5 else 1.4
                GS.prism("bark", "bark", hex_pts(x, z, 0.2), y, y + tall)
    houses = [(4, 6, 0.2, "fieldstone"), (12, 2, -0.4, "brick"), (7, -6, 0.9, "stone"), (-4, -10, 0.3, "brickdark"), (16, -8, 1.3, "fieldstone")]
    for hx, hz, ang, m in houses:
        y = hgt(hx, hz)
        L, Wd, t = 6, 4.5, 0.45
        ca, sa = math.cos(ang), math.sin(ang)
        walls = [(0, Wd / 2, L, t), (0, -Wd / 2, L, t), (L / 2, 0, t, Wd), (-L / 2, 0, t, Wd)]
        for i, (ox, oz, sx, sz) in enumerate(walls):
            segs = 4
            for k in range(segs):
                f = (k + 0.5) / segs - 0.5
                lx = ox + (f * sx if sx > sz else 0)
                lz = oz + (f * sz if sz > sx else 0)
                wx, wz = hx + lx * ca - lz * sa, hz + lx * sa + lz * ca
                top = 0.6 + hash2(i * 9 + k, hx) * 3.4
                GS.box(m, wx, y, wz, sx / segs if sx > sz else t, top, sz / segs if sz > sx else t, ang)
        GS.box("slate", hx + 0.6, y, hz - 0.4, 3, 0.12, 2.2, ang + 0.4)
        GS.prism("rubble", "rubble", hex_pts(hx - 1, hz + 0.6, 0.35), y, y + 0.5)
    for bx, bz in [(0, 0), (18, -12)]:
        y = hgt(bx, bz)
        GS.prism("iron", "iron", hex_pts(bx, bz, 0.07), y, y + 5)
        GS.prism("beacon", "beacon", hex_pts(bx, bz + 0.0, 0.13), y + 5.0, y + 5.35, bottom="beacon")
    rust = 0x9A7A66
    props = [
        ("power", "windmill", -14, -4, 0, 0.6, 1.35, 0.4, rust),
        *[("power", "power_pole", -6 + i * 7, 22 - i * 2, 0.0, 0.3, (hash2(i, 4) - 0.5) * 0.9, 0.0, rust) for i in range(5)],
        ("power", "water_mill", 22, 8, 0.15, -0.8, 0.1, -0.6, rust),
        ("automation", "saw", 10, 4, 0, 1.0, 1.3, 0.3, rust),
    ]
    return GS, [(f, pre, x, hgt(x, z) + dy, z, rx, ry, rz, tint) for f, pre, x, z, rx, ry, rz, dy, tint in props]


def city():
    GS = GeoSet()

    def storeys(c, r):
        d = math.hypot(c, r * 0.87)
        core = max(0.0, 1 - d / 26)
        return 1 + math.floor((hash2(c, r) * 0.6 + core) * 14)

    for r in range(-14, 15):
        for c in range(-14, 15):
            x, z = cell_xz(c, r)
            d = math.hypot(x, z)
            if d > 30:
                continue
            kind, n = hash2(c * 5, r * 3), storeys(c, r)
            if d < 4.5:
                GS.column("city_pad", "city_panel", x, z, -2, 0.2)
                continue
            if kind < 0.12:
                GS.column("city_pad", "city_panel", x, z, -2, 6)
                continue
            if kind < 0.2:
                GS.column("city_roof", "city_vent", x, z, -2, 4 + n)
                continue
            if kind < 0.3:
                GS.column("city_roof", "city_facade", x, z, -2, 6)
                continue
            top = 3 * n
            GS.column("city_roof", "city_facade", x, z, -2, top)
            if n > 9 and kind > 0.8:
                GS.column("city_roof", "city_facade", x, z, top, top + 9, 0.62)
                GS.column("city_panel", "city_panel", x, z, top + 9, top + 16, 0.25)
    for r in range(-12, 13, 2):
        for c in range(-12, 13, 3):
            x, z = cell_xz(c, r)
            x2, _ = cell_xz(c + 1, r)
            if math.hypot(x, z) > 28 or math.hypot(x, z) < 6:
                continue
            y = 3 * min(storeys(c, r), storeys(c + 1, r)) - 4
            if y < 10:
                continue
            GS.box("city_facade", (x + x2) / 2, y, z, W, 2.4, 1.6)
    for i in range(-10, 11):
        x, z = i * 3, 33
        GS.box("city_panel", x, 9, z, 3.05, 0.5, 1.4)
        if i % 3 == 0:
            GS.prism("city_panel", "city_panel", hex_pts(x, z, 0.12), -2, 9)
    # the middle tier: districts of seven cells merged into one mass each
    for r in range(-18, 19):
        for c in range(-18, 19):
            x, z = cell_xz(c, r, 2.6)
            d = math.hypot(x, z)
            if d < 28 or d > 140:
                continue
            n = 2 + math.floor(hash2(c, r * 7) * 8 + max(0.0, 1 - d / 140) * 6)
            GS.column("city_roof", "city_facade", x, z, -2, 3 * n, 2.55)
    # the far tier: the night-light map on the ground out to 900 m
    g = GS.geo("city_ground")
    rings, segs = [130.0, 260.0, 420.0, 640.0, 900.0], 64
    for a0 in range(segs):
        t0, t1 = 2 * math.pi * a0 / segs, 2 * math.pi * (a0 + 1) / segs
        for r0, r1 in zip(rings, rings[1:]):
            g.face([(math.cos(t0) * r0, 0.2, math.sin(t0) * r0), (math.cos(t0) * r1, 0.2, math.sin(t0) * r1),
                    (math.cos(t1) * r1, 0.2, math.sin(t1) * r1), (math.cos(t1) * r0, 0.2, math.sin(t1) * r0)][::-1], (0, 1, 0))
    return GS, []


def green():
    GS = GeoSet()

    def water(c, r):
        return (abs(r - 3) <= 0 and abs(c) < 20) or (abs(c + 5) <= 0 and -18 < r < 3)

    def hgt(c, r):
        return -1 if water(c, r) else math.floor(n2(c, r, 5) * 2)

    for r in range(-20, 21):
        for c in range(-20, 21):
            x, z = cell_xz(c, r)
            if math.hypot(x, z) > 56:
                continue
            y = hgt(c, r)
            if water(c, r):
                GS.column("still_water", "grassside", x, z, y - 3, y)
                continue
            k = hash2(c * 3, r * 11)
            GS.column("meadow" if k > 0.75 else "grass", "grassside", x, z, y - 3, y)
            if k > 0.93 and math.hypot(x, z) > 9:
                GS.tree(hex_pts(x, z), x, z, y, c * 31 + r, "bark", "leaves")
    for tx, tz, n in [(10, -10, 7), (-14, -6, 9), (18, 12, 5), (-8, 16, 6)]:
        for s in range(n):
            y, sc = s * 3, 1.5 - s * 0.08
            GS.column(None, "timber" if s % 2 else "whitewash", tx, tz, y, y + 3, sc)
            GS.prism("leaves", "leaves", hex_pts(tx, tz, sc + 0.35), y + 2.6, y + 3, bottom="leaves")
            if s == n - 1:
                GS.tree(hex_pts(tx, tz, sc), tx, tz, y + 3, tx * 7 + s, "bark", "leaves")
    for i in range(6):
        x, z = -26 + i * 4.2, -22
        for dx in (-1.6, 1.6):
            GS.prism("poles", "poles", hex_pts(x + dx, z, 0.06), 0, 2.4)
        GS.box("solar_panel", x, 2.4, z, 4, 0.12, 2.6, 0.0)
    for i in range(28):
        a = i / 28 * math.pi * 2
        x, z = math.cos(a) * 40, math.sin(a) * 40
        GS.box("city_panel", x, 7, z, 9.2, 0.5, 1.0, a + math.pi / 2)
        if i % 2 == 0:
            GS.prism("city_panel", "city_panel", hex_pts(x, z, 0.1), -1, 7)
    # glass domes over orchards: one lathed half-sphere each, the orchard under it
    for dx, dz, r in [(-22, 10, 7), (6, 24, 5)]:
        g = GS.geo("glass")
        n, m = 24, 8
        for i in range(n):
            for j in range(m):
                def p(ii, jj):
                    th, ph = 2 * math.pi * ii / n, (math.pi / 2) * jj / m
                    return (dx + r * math.cos(ph) * math.cos(th), r * math.sin(ph), dz + r * math.cos(ph) * math.sin(th))
                a, b, c2, d = p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)
                mid = [(a[k] + c2[k]) / 2 for k in range(3)]
                g.face([a, d, c2, b], (mid[0] - dx, mid[1], mid[2] - dz))
        for k in range(4):
            ax, az = dx + math.cos(k * 1.6) * r * 0.45, dz + math.sin(k * 1.6) * r * 0.45
            GS.tree(hex_pts(ax, az), ax, az, 0, k * 13 + dx, "bark", "leaves")
    props = [("power", "windmill", 26, -20, 0, 0.4, 0, 0, None), ("power", "windmill", 32, -8, 0, 0.9, 0, 0, None),
             ("power", "water_mill", -14, 8.6, 0, 0, 0, -1, None), ("automation", "noria", -4, 8.6, 0, math.pi / 2, 0, -1, None)]
    props += [("automation", "flume", -30 + i * 3.2, -32, 0, 0, 0, 3.3, None) for i in range(6)]
    return GS, [(f, pre, x, dy, z, rx, ry, rz, tint) for f, pre, x, z, rx, ry, rz, dy, tint in props]


KITS = {"sequoia": sequoia, "dead": dead, "city": city, "green": green}


def manifest_repeat():
    text = (ROOT / "assets" / "textures" / "settlement" / "manifest.ron").read_text()
    out = {}
    for line in text.splitlines():
        if 'name: "' in line and "repeat_m:" in line:
            name = line.split('name: "')[1].split('"')[0]
            out[name] = float(line.split("repeat_m:")[1].split(")")[0].split(",")[0])
    return out


def build(kit, GS):
    """Each material's geometry as a mesh: world-placed UVs at the texture's
    repeat (M41's `Geo.build`), bent onto the sphere."""
    radius = RADIUS[kit]
    reps = manifest_repeat()
    meshes, rows = [], []
    for key in sorted(GS.g):
        g = GS.g[key]
        tex, tint, glow, emissive, alpha = MATS[key]
        rep = reps.get(tex, 2.0) or 2.0
        if tex.startswith("bodies:"):
            rep = 300.0
        pos, uv = [], []
        for (x, y, z), (nx, ny, nz) in zip(g.pos, g.nrm):
            if abs(ny) > 0.7:
                uv.append((x / rep, z / rep))
            else:
                l = math.hypot(nx, nz) or 1.0
                uv.append(((x * -nz + z * nx) / l / rep, -y / rep))
            drop = math.sqrt(max(0.0, radius * radius - x * x - z * z)) - radius
            pos.append((round(x, 4), round(y + drop, 4), round(z, 4)))
        nrm = [tuple(round(c, 4) for c in n) for n in g.nrm]
        uv = [(round(u, 4), round(v, 4)) for u, v in uv]
        name = f"{kit}_{key}"
        meshes.append(Mesh(name, pos, nrm, uv, g.idx))
        top = max(p[1] for p in pos)
        rows.append((name, kit, tex, tint, glow, emissive, alpha, top))
    return meshes, rows


def rgb(h):
    r, g, b = srgb(h)
    return f"({r:.3f}, {g:.3f}, {b:.3f})"


def table(rows):
    out = ["// The intro's world kits (tools/art/intro_kits.py): each mesh's name in intro_kits.glb, its",
           "// kit (`part`), its texture (a settlement tile, or `bodies:` a body map), its sRGB tint, its",
           "// glow map and glow colour, its opacity and its top, m. Written by the script; do not edit.",
           "["]
    for name, kit, tex, tint, glow, emissive, alpha, top in rows:
        g = f'Some("{glow}")' if glow else "None"
        e = f"Some({rgb(emissive)})" if emissive is not None else "None"
        out.append(f'    (model: "{name}", part: "{kit}", texture: "{tex}", glow: {g}, height_m: {top:.3f}, '
                   f"tint: Some({rgb(tint)}), emissive: {e}, alpha: {alpha:.2f}),")
    out.append("]")
    return "\n".join(out) + "\n"


def props_table(placed):
    out = ["// The game's baked props placed in the intro's kits (tools/art/intro_kits.py): the kit, the",
           "// props file (`power` or `automation`), the parts' prefix, where (the kit's frame before it is",
           "// bent, m), its turn (radians, x then y then z) and its sRGB tint. Written by the script.",
           "["]
    for kit, (f, pre, x, y, z, rx, ry, rz, tint) in placed:
        drop = math.sqrt(max(0.0, RADIUS[kit] ** 2 - x * x - z * z)) - RADIUS[kit]
        t = f"Some({rgb(tint)})" if tint is not None else "None"
        out.append(f'    (kit: "{kit}", file: "{f}", prefix: "{pre}", at: ({x:.3f}, {y + drop:.3f}, {z:.3f}), '
                   f"turn: ({rx:.4f}, {ry:.4f}, {rz:.4f}), tint: {t}),")
    out.append("]")
    return "\n".join(out) + "\n"


# ---- the far worlds' maps (M41's K.MAPS), painted from the atlas's own tiles
TILE = {"grass": (4, 0, 0), "sand": (4, 1, 1), "dirt": (4, 2, 0), "stone": (4, 3, 0), "leaves": (4, 0, 2),
        "lunar": (7, 0, 0), "lunar2": (7, 1, 0), "lunar3": (7, 2, 0), "lunar4": (7, 3, 0)}


def paint(tw, th, pick, after=None):
    atlas = Image.open(ATLAS).convert("RGBA")
    im = Image.new("RGBA", (tw * 32, th * 32), (0, 0, 0, 255))
    for y in range(th):
        for x in range(tw):
            t = pick(x, y, tw, th)
            if t.startswith("#"):
                im.paste(Image.new("RGBA", (32, 32), "#" + t[1:]), (x * 32, y * 32))
                continue
            s, tx, ty = TILE[t]
            sx, sy = (s % 4) * 128 + tx * 32, (s // 4) * 128 + ty * 32
            im.paste(atlas.crop((sx, sy, sx + 32, sy + 32)), (x * 32, y * 32))
    if after:
        after(im)
    return im.convert("RGB")


def city_lights(im, base_dark):
    w, h = im.size
    if base_dark:
        over = Image.new("RGBA", (w, h), (10, 12, 20, int(0.82 * 255)))
        im.alpha_composite(over)
    px = im.load()
    for i in range(9000):
        x, y = math.floor(hash2(i, 5) * w), math.floor(hash2(i, 6) * h)
        lane = x % 32 < 2 or y % 32 < 2
        col = (0xFF, 0xCF, 0x6A) if lane else ((0xFF, 0xD9, 0x9A) if hash2(i, 7) > 0.35 else (0x8F, 0xF0, 0xC8))
        for dx in range(2 if lane else 1):
            for dy in range(2 if lane else 1):
                if x + dx < w and y + dy < h:
                    px[x + dx, y + dy] = col + (255,)


def dead_map():
    def after(im):
        d = ImageDraw.Draw(im, "RGBA")
        for i in range(26):
            x, y, r = hash2(i, 1) * 1024, hash2(i, 2) * 512, 8 + hash2(i, 3) * 30
            d.ellipse((x - r, y - r, x + r, y + r), outline=(20, 16, 14, 140), width=3)
    return paint(32, 16, lambda x, y, w, h: ["lunar", "lunar2", "lunar3", "lunar4"][math.floor(noise(x, y) * 3.99)], after)


def green_map():
    def pick(x, y, w, h):
        lat = abs(y + 0.5 - h / 2) / (h / 2)
        if lat > 0.88:
            return "#eef6f2"
        n = noise(x, y)
        return "leaves" if n > 0.58 else "grass" if n > 0.5 else "sand" if n > 0.46 else "#2f8aa0"
    return paint(32, 16, pick)


MAPS = {
    "map_necromoria": dead_map,
    "map_metropoline": lambda: paint(32, 16, lambda *a: "stone", lambda im: city_lights(im, True)),
    "map_metropoline_glow": lambda: paint(32, 16, lambda *a: "#000000", lambda im: city_lights(im, False)),
    "map_solaria": green_map,
}


def main():
    check = "--check" in sys.argv
    meshes, rows, placed = [], [], []
    for kit, make in KITS.items():
        GS, props = make()
        m, r = build(kit, GS)
        meshes += m
        rows += r
        placed += [(kit, p) for p in props]
    files = {OUT: glb(meshes), TABLE: table(rows).encode(), PLACED: props_table(placed).encode()}
    for name, make in MAPS.items():
        buf = io.BytesIO()
        make().save(buf, format="PNG", optimize=True)
        files[BODIES / f"{name}.png"] = buf.getvalue()
    bad = []
    for path, data in files.items():
        if check:
            if not path.exists() or path.read_bytes() != data:
                bad.append(str(path.relative_to(ROOT)))
        else:
            path.write_bytes(data)
    if bad:
        print("differs:", ", ".join(bad))
        sys.exit(1)
    tris = sum(len(m.idx) // 3 for m in meshes)
    print("ok" if check else f"wrote {len(meshes)} meshes ({tris} triangles), {len(placed)} props, {len(MAPS)} maps")


if __name__ == "__main__":
    main()
