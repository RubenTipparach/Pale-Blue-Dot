#!/usr/bin/env python3
"""The aliens' console (`intro-cutscene` design 57): one solid, bevelled
desk round the cabin's far side, and its pixel textures.

The owner, 2026-12-04, on the cabin: "this console needs work. its missing
sides lol", "maybe add some more scifi tech details". The console was one
closed profile turned through 126 degrees with nothing at its two ends, so
from the player's place its ends showed as a thin open strip, and its top
was a glyph film 15 mm over a deck that sloped away from the room.

Now it is one form, built here and baked into cabin.glb by
tools/art/cabin_model.py (CLAUDE.md, "Models are baked, not built in code"):

- **The body** is a bridge station's profile turned round y through the
  same arc: a recessed toe with a lit kick strip, a fascia leaning in, a
  rolled lip, a deck sloping up toward the operator, a riser of screens
  tilted back and a rolled hood over them, then the plain back and the
  base. Nine bays across the arc; the middle one is behind the aliens.
- **Its relief is the surface itself**, never a box on it (CLAUDE.md, "No
  obvious primitives"; Fleet Command's instrument-panel method, design
  57): every screen is a well sunk 25 mm into the riser behind a raised
  bezel, each with 45-degree chamfered walls one texel wide; the deck has
  a sunk key tray and two proud knobs, or a sunk gauge and a slider slot;
  the fascia has a sunk vent; a V seam runs between the bays. Each is a
  displacement of the turned surface along its normal on a grid whose
  lines fall on the feature's edges, so the well, its chamfer and the
  panel round it are one mesh.
- **Its ends are closed**: the profile chamfers 25 mm in and is capped,
  so the console is a solid with two finished ends.
- **Normals** are smooth across the turned curve and the rolled edges, and
  hard only at real creases (a chamfer's foot, the deck meeting the riser).

The textures are drawn from the same feature table, so every painted
detail sits on its modelled shape:

- cabin_console (64 x H): two bays side by side (A: one wide screen, the
  key tray and two knobs; B: two screens, a gauge and a slider), in the
  saucer's palette (the alien panel's grey-green, its dark frame and trim),
  with the keys, the gauge's ring, the vent's slats, studs, the bays'
  plate glyphs and the panel seams painted in;
- cabin_console_glow: its emissive map: the screens' readouts (a mint
  trace, amber bars, a radar sweep, rows of glyphs) on a faint backlight,
  the lit keys, the indicator row, the lip's line and the kick strip.

    python3 tools/art/cabin_console.py            # write the textures and manifest rows
    python3 tools/art/cabin_console.py --check    # fail if any differs

y up, the floor at y 0, the console at -z. Deterministic.
"""

import math
import sys
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import city_blocks_art as city  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
TEX = ROOT / "assets" / "textures" / "settlement"
MANIFEST = TEX / "manifest.ron"

h, mul = city.h, city.mul

# --- the form ---------------------------------------------------------------

# The arc it spans (as the old desk's): centred on -z, 126 degrees.
ARC0, ARC = -0.5 * math.pi - 0.35 * math.pi, 0.7 * math.pi
BAYS = 9
BAY_PX = 32  # texels across a bay
SUB = 8  # turned segments a bay, besides the features' own lines
CREASE_DEG = 35.0
END_BEVEL = 0.025  # m, the ends' chamfer

# The profile, walked so each segment's (dy, -dr) faces out of the solid:
# along the base outward, up the back, over the hood, down the screens,
# across the deck to the lip, down the fascia and in at the toe. Named runs.
PROFILE = [
    ("bottom", [(3.40, 0.00), (4.25, 0.00)]),
    ("back", [(4.25, 0.00), (4.25, 1.22)]),
    ("hoodback", [(4.25, 1.22), (4.235, 1.33), (4.20, 1.41), (4.16, 1.455)]),
    ("hood", [(4.16, 1.455), (4.03, 1.48)]),
    ("hoodroll", [(4.03, 1.48), (3.99, 1.47), (3.965, 1.445)]),
    ("riser", [(3.965, 1.445), (3.845, 1.10)]),
    ("deck", [(3.845, 1.10), (3.30, 0.955)]),
    ("lip", [(3.30, 0.955), (3.255, 0.94), (3.225, 0.915), (3.215, 0.88), (3.23, 0.85)]),
    ("fascia", [(3.23, 0.85), (3.30, 0.17)]),
    ("kick", [(3.30, 0.17), (3.40, 0.15), (3.40, 0.00)]),
]

PX_PER_M = 36.0  # texels a metre along the profile (about the bays' across)


def profile_points():
    """The profile's points, each with its run's name and length along it (m)."""
    pts, v = [], 0.0
    for name, run in PROFILE:
        for i, p in enumerate(run):
            if pts and i == 0:
                continue
            if pts:
                q = pts[-1][0]
                v += math.hypot(p[0] - q[0], p[1] - q[1])
            pts.append((p, name, v))
    return pts


POINTS = profile_points()
LENGTH_M = POINTS[-1][2]
H_PX = int(math.ceil(LENGTH_M * PX_PER_M / 8.0)) * 8
V_SCALE = H_PX / LENGTH_M  # texels a metre along the profile, exactly


def run_span(name):
    """A run's start and end, texels along the profile."""
    vs = [v for (_, n, v) in POINTS if n == name]
    first = [i for i, (_, n, _) in enumerate(POINTS) if n == name][0]
    start = POINTS[first - 1][2] if first > 0 else 0.0
    return start * V_SCALE, vs[-1] * V_SCALE


def at(name, s):
    """Texel row `s` into a run (negative: from its end), whole texels."""
    a, b = run_span(name)
    return float(round(a + s)) if s >= 0 else float(round(b + s))


class Feature:
    """A rectangle of the surface sunk (depth < 0) or raised, its walls
    chamfered over `cham` texels: u across the bay (texels, 0..32), v
    along the profile (texels). `kind` names what it is for the painter."""

    def __init__(self, kind, bay, u0, u1, v0, v1, depth, cham=1.0):
        self.kind, self.bay = kind, bay
        self.u0, self.u1, self.v0, self.v1 = u0, u1, v0, v1
        self.depth, self.cham = depth, cham

    def weight(self, u, v):
        d = min(u - self.u0, self.u1 - u, v - self.v0, self.v1 - v)
        return max(0.0, min(1.0, d / self.cham))


def features():
    f = []
    # the screens: a raised bezel and the sunk wells in it
    for bay in "AB":
        f.append(Feature("bezel", bay, 2, 30, at("riser", 1), at("riser", -1), 0.010))
    f.append(Feature("screen", "A", 4, 28, at("riser", 2), at("riser", -2), -0.035))
    f.append(Feature("screen", "B", 4, 15, at("riser", 2), at("riser", -2), -0.035))
    f.append(Feature("screen2", "B", 17, 28, at("riser", 2), at("riser", -2), -0.035))
    # the deck: A, the key tray and two knobs; B, the gauge and the slider
    f.append(Feature("tray", "A", 3, 19, at("deck", 5), at("deck", 16), -0.015))
    f.append(Feature("knob", "A", 22, 27, at("deck", 5), at("deck", 10), 0.025))
    f.append(Feature("knob", "A", 22, 27, at("deck", 12), at("deck", 17), 0.025))
    f.append(Feature("gauge", "B", 3, 14, at("deck", 5), at("deck", 16), -0.015))
    f.append(Feature("slot", "B", 17, 29, at("deck", 12), at("deck", 15), -0.012, 1.5))
    # the fascia's vent
    for bay in "AB":
        f.append(Feature("vent", bay, 5, 27, at("fascia", 6), at("fascia", 15), -0.02))
    return f


FEATURES = features()
SEAM_DEPTH = -0.008


def bay_kind(k):
    return "AB"[k % 2]


def displacement(k, u, v):
    """Metres along the outward normal at texel (u, v) of bay k."""
    d = 0.0
    kind = bay_kind(k)
    for f in FEATURES:
        if f.bay == kind:
            d += f.depth * f.weight(u, v)
    # the V seams between bays (none at the console's two ends)
    if k > 0 and u < 1.0:
        d += SEAM_DEPTH * (1.0 - u)
    if k < BAYS - 1 and u > BAY_PX - 1.0:
        d += SEAM_DEPTH * (u - (BAY_PX - 1.0))
    return d


def columns():
    """Every column: (bay, u texels in the bay)."""
    breaks = set(float(i * BAY_PX / SUB) for i in range(SUB + 1)) | {1.0, BAY_PX - 1.0}
    per = {}
    for kind in "AB":
        b = set(breaks)
        for f in FEATURES:
            if f.bay == kind:
                b |= {f.u0, f.u0 + f.cham, f.u1 - f.cham, f.u1}
        per[kind] = sorted(b)
    cols = []
    for k in range(BAYS):
        for u in per[bay_kind(k)]:
            if cols and u == 0.0:
                continue  # shared with the bay before
            cols.append((k, u))
    return cols


def rows():
    """Every row: texels along the profile, the profile's own points and
    each feature's edges and chamfer feet."""
    vs = {round(v * V_SCALE, 6) for (_, _, v) in POINTS}
    for f in FEATURES:
        vs |= {f.v0, f.v0 + f.cham, f.v1 - f.cham, f.v1}
    return sorted(vs)


def seg_normal(a, b):
    dr, dy = b[0] - a[0], b[1] - a[1]
    ln = math.hypot(dr, dy)
    return (dy / ln, -dr / ln)


def on_profile(vpx):
    """The profile's point at texel row vpx and its outward normal there
    (mitred at the profile's own corners)."""
    v = vpx / V_SCALE
    for i in range(1, len(POINTS)):
        (a, _, va), (b, _, vb) = POINTS[i - 1], POINTS[i]
        if v <= vb + 1e-9:
            t = 0.0 if vb == va else (v - va) / (vb - va)
            t = max(0.0, min(1.0, t))
            p = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
            n = seg_normal(a, b)
            corner = None
            # the profile is closed: its last point is its first
            if t >= 1.0 - 1e-9:
                corner = seg_normal(b, POINTS[i + 1][0]) if i + 1 < len(POINTS) else seg_normal(
                    POINTS[0][0], POINTS[1][0])
            elif t <= 1e-9:
                corner = seg_normal(POINTS[i - 2][0], a) if i > 1 else seg_normal(
                    POINTS[-2][0], POINTS[-1][0])
            if corner:
                m = (n[0] + corner[0], n[1] + corner[1])
                ln = math.hypot(*m)
                cos_half = ln / 2.0
                n = (m[0] / ln / max(cos_half, 0.3), m[1] / ln / max(cos_half, 0.3))
            return p, n
    return POINTS[-1][0], seg_normal(POINTS[-2][0], POINTS[-1][0])


class Built:
    """A mesh as wall_props.glb wants it."""

    def __init__(self, name, texture, glow, part):
        self.name, self.texture, self.glow, self.part = name, texture, glow, part
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _unit(a):
    ln = math.sqrt(_dot(a, a)) or 1.0
    return (a[0] / ln, a[1] / ln, a[2] / ln)


def smooth(points, uvs, tris, crease_deg):
    """Per-corner normals: each corner takes the area-weighted normals of
    the faces round its point that are within the crease of its own face;
    corners alike are shared. Returns pos, nrm, uv, idx."""
    fn = []
    for a, b, c in tris:
        fn.append(_cross(_sub(points[b], points[a]), _sub(points[c], points[a])))
    around = [[] for _ in points]
    for i, t in enumerate(tris):
        for p in t:
            around[p].append(i)
    cos_c = math.cos(math.radians(crease_deg))
    pos, nrm, uv, idx, seen = [], [], [], [], {}
    for i, t in enumerate(tris):
        own = _unit(fn[i])
        for p in t:
            s = (0.0, 0.0, 0.0)
            for j in around[p]:
                if _dot(_unit(fn[j]), own) >= cos_c:
                    s = (s[0] + fn[j][0], s[1] + fn[j][1], s[2] + fn[j][2])
            n = _unit(s)
            key = (p, round(n[0], 4), round(n[1], 4), round(n[2], 4))
            if key not in seen:
                seen[key] = len(pos)
                pos.append(points[p])
                nrm.append(n)
                uv.append(uvs[p])
            idx.append(seen[key])
    return pos, nrm, uv, idx


def earclip(poly):
    """Triangles of a simple polygon [(x, y)], counter-clockwise or not."""
    area = sum(poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1]
               for i in range(len(poly)))
    order = list(range(len(poly)))
    if area < 0:
        order.reverse()

    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    def inside(p, a, b, c):
        return cross(a, b, p) > 1e-12 and cross(b, c, p) > 1e-12 and cross(c, a, p) > 1e-12

    out = []
    guard = 0
    while len(order) > 3 and guard < 100000:
        guard += 1
        n = len(order)
        for i in range(n):
            ia, ib, ic = order[i - 1], order[i], order[(i + 1) % n]
            a, b, c = poly[ia], poly[ib], poly[ic]
            if cross(a, b, c) < -1e-12:
                continue
            if any(inside(poly[j], a, b, c) for j in order if j not in (ia, ib, ic)):
                continue
            out.append((ia, ib, ic))
            order.pop(i)
            break
        else:
            break
    if len(order) == 3:
        out.append(tuple(order))
    return out


def body():
    """The console: one solid, its relief, its chamfered and capped ends."""
    cols, rs = columns(), rows()
    nrow = len(rs)
    span_px = BAYS * BAY_PX
    prof = [on_profile(v) for v in rs]
    points, uvs = [], []

    def angle(k, u):
        return ARC0 + ARC * (k * BAY_PX + u) / span_px

    for k, u in cols:
        a = angle(k, u)
        c, s = math.cos(a), math.sin(a)
        for j, v in enumerate(rs):
            (r, y), (nr, ny) = prof[j]
            d = displacement(k, u, v)
            rr, yy = r + nr * d, y + ny * d
            points.append((rr * c, yy, rr * s))
            # two bays to the texture's width: A then B
            uvs.append(((k % 2) * 0.5 + u / (2 * BAY_PX), v / H_PX))
    tris = []

    def outward(k, u, j):
        a = angle(k, u)
        nr, ny = prof[j][1]
        return (nr * math.cos(a), ny, nr * math.sin(a))

    for i in range(len(cols) - 1):
        for j in range(nrow - 1):
            a, b = i * nrow + j, i * nrow + j + 1
            c, d = (i + 1) * nrow + j, (i + 1) * nrow + j + 1
            dd = [displacement(*cols[i], rs[j]), displacement(*cols[i], rs[j + 1]),
                  displacement(*cols[i + 1], rs[j]), displacement(*cols[i + 1], rs[j + 1])]
            # fold along the diagonal the relief changes most along: a well's mitre
            if abs(dd[0] - dd[3]) >= abs(dd[1] - dd[2]):
                pair = [(a, c, d), (a, d, b)]
            else:
                pair = [(a, c, b), (b, c, d)]
            want = outward(*cols[i], j)
            for t in pair:
                n = _cross(_sub(points[t[1]], points[t[0]]), _sub(points[t[2]], points[t[0]]))
                tris.append(t if _dot(n, want) >= 0 else (t[0], t[2], t[1]))
    # The ends: a ring of the profile chamfered in by END_BEVEL a little past
    # the arc's end, and the cap over it.
    cap_v0, cap_v1 = run_span("back")
    for side in (0, 1):
        i = 0 if side == 0 else len(cols) - 1
        k, u = cols[i]
        a0 = angle(k, u)
        step = (END_BEVEL / 3.9) * (-1 if side == 0 else 1)
        a = a0 + step
        c, s = math.cos(a), math.sin(a)
        ring = []
        flat = []
        for j in range(nrow):
            (r, y), (nr, ny) = prof[j]
            rr, yy = r - nr * END_BEVEL, y - ny * END_BEVEL
            flat.append((rr, yy))
            ring.append(len(points))
            points.append((rr * c, yy, rr * s))
            # the cap and its chamfer take the back's plain plating
            uvs.append(((rr - 3.2) / 1.05 * 0.5, (cap_v0 + (cap_v1 - cap_v0) * yy / 1.5) / H_PX))
        tangent = (-math.sin(a0), 0.0, math.cos(a0))
        out = tangent if side == 1 else (-tangent[0], 0.0, -tangent[2])
        for j in range(nrow - 1):
            e0, e1 = i * nrow + j, i * nrow + j + 1
            f0, f1 = ring[j], ring[j + 1]
            want = _unit(tuple(out[q] + outward(k, u, j)[q] for q in range(3)))
            for t in [(e0, f0, f1), (e0, f1, e1)]:
                n = _cross(_sub(points[t[1]], points[t[0]]), _sub(points[t[2]], points[t[0]]))
                tris.append(t if _dot(n, want) >= 0 else (t[0], t[2], t[1]))
        # the profile's last row is its first, so the cap's outline drops it
        for t in earclip(flat[:-1]):
            t = (ring[t[0]], ring[t[1]], ring[t[2]])
            n = _cross(_sub(points[t[1]], points[t[0]]), _sub(points[t[2]], points[t[0]]))
            tris.append(t if _dot(n, out) >= 0 else (t[0], t[2], t[1]))
    m = Built("cabin_console", "cabin_console", "cabin_console_glow", "hull")
    m.pos, m.nrm, m.uv, m.idx = smooth(points, uvs, tris, CREASE_DEG)
    return m


# --- the textures -----------------------------------------------------------

PANEL = city.ALIEN  # the alien panel's grey-green
FRAME = (62, 74, 70)
TRIM = (28, 42, 38)
GLASS = (14, 30, 32)
MINT = city.MINT
AMBER = (255, 184, 72)
RED = (240, 84, 64)
CYAN = (120, 220, 255)
BLACK = (0, 0, 0)


def run_at(v):
    """The run a texel row is on, and how far into it (texels)."""
    for name, _ in PROFILE:
        a, b = run_span(name)
        if v < b or name == PROFILE[-1][0]:
            return name, v - a, b - a
    return PROFILE[-1][0], 0.0, 0.0


def feature_at(kind, u, v):
    """The feature under texel (u, v) of a bay kind, and where in it."""
    for f in FEATURES:
        if f.bay == kind and f.u0 <= u < f.u1 and f.v0 <= v < f.v1:
            if f.kind == "bezel":
                continue
            return f
    for f in FEATURES:
        if f.bay == kind and f.kind == "bezel" and f.u0 <= u < f.u1 and f.v0 <= v < f.v1:
            return f
    return None


def readout(f, x, y, w, hgt, k):
    """A screen's lit readout at (x, y) of a w x hgt screen floor (y from the
    screen's top), or None: a mint trace and amber bars (A), a radar sweep
    (B's first), rows of glyphs (B's second)."""
    if f.kind == "screen":
        if x < w * 0.58:
            # a trace across, with a faint grid
            yy = hgt * 0.5 - (hgt * 0.32) * math.sin(x * 0.9 + 1.3) * (0.6 + 0.4 * math.sin(x * 0.31))
            if abs(y + 0.5 - yy) < 0.75:
                return mul(MINT, 1.0)
            if x % 4 == 0 and y % 2 == 0:
                return mul(MINT, 0.28)
            return None
        bar = int((x - int(w * 0.58)) // 2)
        if (x - int(w * 0.58)) % 2 == 1:
            return None
        top = int(hgt * (0.25 + 0.6 * h(bar, k, 81)))
        if y >= top:
            return mul(AMBER if y > hgt - 3 else (AMBER if h(bar, 1, 82) > 0.4 else MINT), 0.95)
        return None
    if f.kind == "screen2":
        # rows of glyphs, the last one amber
        if y % 2 == 1 or x % 3 == 2:
            return None
        on = h(x // 3, y // 2 + k, 83) > 0.35
        if not on:
            return None
        return mul(AMBER if y // 2 == (hgt - 1) // 2 else CYAN, 0.9)
    return None


def radar(x, y, w, hgt):
    cx, cy = (w - 1) / 2.0, (hgt - 1) / 2.0
    d = math.hypot((x - cx), (y - cy) * 1.1)
    ang = math.atan2(y - cy, x - cx)
    if abs(d - min(cx, cy)) < 0.6 or abs(d - min(cx, cy) * 0.5) < 0.5:
        return mul(MINT, 0.7)
    if 0.0 < ang < 0.9 and d < min(cx, cy):
        return mul(MINT, 0.35 + 0.5 * (1.0 - ang / 0.9))
    if (round(x), round(y)) in ((round(cx + 2), round(cy - 1)),):
        return AMBER
    return None


def texel(x, y, glow=False):
    kind = "A" if x < BAY_PX else "B"
    k = 0 if kind == "A" else 1
    u, v = (x % BAY_PX) + 0.5, y + 0.5
    run, s, ln = run_at(v)
    off = BLACK
    # panel seams down the bay's edges
    if u < 1.0 or u > BAY_PX - 1.0:
        return off if glow else mul(TRIM, 1.4)
    f = feature_at(kind, u, v)
    if f is not None:
        cham = min(u - f.u0, f.u1 - u, v - f.v0, f.v1 - v) < f.cham
        if f.kind == "bezel":
            # the screens' frame: dark trim, its top edge caught by the lamp
            lit = v - f.v0 < 1.0
            return off if glow else mul(FRAME, 1.25 if lit else 0.9 + 0.08 * h(x, y, 84))
        if cham:
            # a well's wall (or a knob's side): dark, the top and left lit
            lit = (v - f.v0 < f.cham) or (u - f.u0 < f.cham)
            if f.depth > 0:
                lit = not lit
            return off if glow else mul(TRIM if f.depth < 0 else FRAME, 1.5 if lit else 0.85)
        fx, fy = int(u - f.u0 - f.cham), int(v - f.v0 - f.cham)
        fw, fh = int(f.u1 - f.u0 - 2 * f.cham), int(f.v1 - f.v0 - 2 * f.cham)
        if f.kind in ("screen", "screen2"):
            # the riser runs downward in v: the screen's top is its far end
            sy = fh - 1 - fy
            lit = radar(fx, sy, fw, fh) if (f.kind == "screen" and kind == "B") else readout(f, fx, sy, fw, fh, k)
            if glow:
                return lit if lit else mul(CYAN if f.kind == "screen2" else MINT, 0.10)
            if lit:
                return lit
            return mul(GLASS, 0.9 + 0.2 * h(x, y, 85) + (0.35 if fx + sy < 3 else 0.0))
        if f.kind == "tray":
            # three rows of five keys, lit in their colours
            kx, ky = fx - 1, fy - 1
            key = 0 <= kx < 12 and 0 <= ky < 8 and kx % 3 != 2 and ky % 3 != 2
            if key:
                col = [AMBER, MINT, RED, MINT, AMBER][(kx // 3 + ky // 3 * 2) % 5]
                on = h(kx // 3, ky // 3, 86) > 0.3
                if glow:
                    return mul(col, 0.85) if on else off
                return mul(col, 0.95) if on else mul(FRAME, 1.4 if (kx % 3 == 0 and ky % 3 == 0) else 1.1)
            return off if glow else mul(TRIM, 1.2 + 0.1 * h(x, y, 87))
        if f.kind == "knob":
            # a proud knob's top: light metal, a lit pointer
            if glow:
                return mul(AMBER, 0.8) if (fx == fw // 2 and fy <= fh // 2) else off
            return mul((176, 186, 180), 1.08 if fx + fy < 2 else 0.95)
        if f.kind == "gauge":
            cx, cy = (fw - 1) / 2.0, (fh - 1) / 2.0
            d = math.hypot(fx - cx, fy - cy)
            r = min(cx, cy)
            ring = abs(d - r) < 0.7
            ang = math.atan2(fy - cy, fx - cx)
            needle = d < r - 0.5 and abs(ang - (-2.3)) < 0.28
            ticks = abs(d - (r - 1.3)) < 0.5 and int((ang + math.pi) * 8 / math.pi) % 2 == 0 and fy < cy
            if glow:
                if needle:
                    return mul(RED, 0.9)
                if ring or ticks:
                    return mul(AMBER, 0.6)
                return mul(AMBER, 0.06) if d < r else off
            if needle:
                return RED
            if ring or ticks:
                return mul(AMBER, 0.9)
            return mul(GLASS, 1.1) if d < r else mul(TRIM, 1.2)
        if f.kind == "slot":
            # the slider's slot with its lit tab
            if glow:
                return mul(MINT, 0.9) if 5 <= fx <= 6 else off
            return mul(MINT, 0.9) if 5 <= fx <= 6 else mul(TRIM, 0.7)
        if f.kind == "vent":
            # slats: a dark gap under each lit lip
            if glow:
                return off
            band = fy % 2
            return mul(FRAME, 1.15) if band == 0 else mul(TRIM, 0.6)
    # plain plating by run, with what is painted on it
    base = mul(PANEL, 0.96 + 0.06 * h(x >> 1, y >> 2, 88))
    if run == "kick":
        lit = ln - s < 3.0 and ln - s >= 1.0
        if glow:
            return mul(AMBER, 0.9) if lit and s > 1 else off
        return mul(AMBER, 0.95) if lit and s > 1 else mul(TRIM, 1.0)
    if run in ("lip", "hoodroll"):
        # the rolled lips: a lit line along the lip, trim on the hood
        line = run == "lip" and 1.0 <= s < 2.0
        if glow:
            return mul(MINT, 0.85) if line else off
        return mul(MINT, 0.95) if line else mul(PANEL, 1.12)
    if glow:
        if run == "deck" and 1.0 <= s < 2.0 and int(u) % 4 == 2:
            return mul([MINT, AMBER, MINT, RED][(int(u) // 4 + k) % 4], 0.9)
        if run == "hood" and 1.0 <= s < 2.0 and int(u) % 6 in (2, 3):
            return mul(MINT, 0.6)
        return off
    if run == "deck" and 1.0 <= s < 2.0 and int(u) % 4 == 2:
        return mul([MINT, AMBER, MINT, RED][(int(u) // 4 + k) % 4], 0.95)
    if run == "hood" and 1.0 <= s < 2.0 and int(u) % 6 in (2, 3):
        return mul(MINT, 0.8)
    if run == "fascia":
        # studs at the corners and the bay's plate glyph under the vent
        if (abs(u - 3.5) < 0.6 or abs(u - 28.5) < 0.6) and (abs(s - 2.5) < 0.6 or abs(s - (ln - 3.5)) < 0.6):
            return mul(PANEL, 1.35)
        if (abs(u - 4.5) < 0.6 or abs(u - 29.5) < 0.6) and (abs(s - 3.5) < 0.6 or abs(s - (ln - 2.5)) < 0.6):
            return mul(TRIM, 1.2)
        if 18.0 <= s < 21.0 and 11.0 <= u < 21.0:
            g = city.glyph(int(u) + 6 * k, int(s) + 1)
            return mul(TRIM, 1.0) if g != (0, 0, 0) else base
    if run in ("back", "bottom"):
        if int(s) in (12, 30):
            return mul(PANEL, 0.7)
    rib = int(u) % 8 == 4 and run in ("back", "fascia")
    return mul(base, 0.92) if rib else base


def draw(glow):
    im = Image.new("RGB", (2 * BAY_PX, H_PX))
    im.putdata([texel(x, y, glow) for y in range(H_PX) for x in range(2 * BAY_PX)])
    return im


ROWS = [
    "    (name: \"cabin_console\", width: %d, height: %d, repeat_m: 0.0),\n" % (2 * BAY_PX, H_PX),
    "    (name: \"cabin_console_glow\", width: %d, height: %d, repeat_m: 0.0),\n" % (2 * BAY_PX, H_PX),
]
ANCHOR = "    (name: \"cabin_floor\","


def manifest(text):
    """The manifest with the console's rows after the cabin floor's."""
    lines = [ln for ln in text.splitlines(keepends=True)
             if "\"cabin_console" not in ln and "tools/art/cabin_console.py" not in ln]
    out = []
    for ln in lines:
        out.append(ln)
        if ln.startswith(ANCHOR):
            out.append("    // design 57: the cabin's console, drawn by tools/art/cabin_console.py.\n")
            out += ROWS
    return "".join(out)


def main():
    check = "--check" in sys.argv
    bad = []
    for name, glow in (("cabin_console", False), ("cabin_console_glow", True)):
        im = draw(glow)
        path = TEX / f"{name}.png"
        if check:
            if not path.exists() or list(Image.open(path).convert("RGB").getdata()) != list(im.getdata()):
                bad.append(name)
        else:
            im.save(path)
    text = MANIFEST.read_text()
    want = manifest(text)
    if check:
        if text != want:
            bad.append("manifest.ron")
    else:
        MANIFEST.write_text(want)
    if bad:
        sys.exit("differs: " + ", ".join(bad))
    print("ok" if check else "wrote cabin_console (%d x %d) and its glow" % (2 * BAY_PX, H_PX))


if __name__ == "__main__":
    main()
