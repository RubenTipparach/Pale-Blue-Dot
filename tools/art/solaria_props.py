#!/usr/bin/env python3
"""Bake Solaria's settlement models (`intro-cutscene` design 23y, Solaria's
settlements): assets/models/props/solaria_props.glb and its table
solaria_props.ron.

CLAUDE.md, "Models are baked, not built in code": the tall windmill, the
solar array, the aqueduct's bay, the terraced garden tower, the glass dome
and the monorail's pylon and beam are made once by this script and loaded
by the game, which only places them, turns the sails by a transform, and
sets each beam from one pylon's head to the next.

    python3 tools/art/solaria_props.py            # write the files
    python3 tools/art/solaria_props.py --check    # fail if they differ

Every mesh is in one of the settlement set's textures, sampled nearest and
laid at the manifest's `repeat_m`; its detail (the panel's cells, the
dome's glazing bars, the hedge's leaves, the ashlar's courses) is the
texture's. Curved bodies are smooth round their curves and along a lathed
profile, hard only at real creases (a chamfer, a slab's edge, an arch's
arris). Each model stands on its foot at the origin, +y up and +z its
front, except the aqueduct's bay, whose deck is at y = 0 with its length
along x, and the beam, which runs from its origin along +z for a metre.
Deterministic: fixed numbers, sorted JSON keys.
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


def lathe(m, profile, sides, phase=0.0, hard=()):
    """A body of revolution about y through `profile`, a list of (radius,
    height) from its foot round to its top. Normals are smooth along the
    profile (each point's the mean of its two segments' normals) except at
    the indices in `hard`, where each segment keeps its own: a crease."""
    rep = m.rep
    segs = list(zip(profile, profile[1:]))

    def seg_normal(a, b):
        (r0, y0), (r1, y1) = a, b
        dr, dy = r1 - r0, y1 - y0
        ln = math.hypot(dr, dy) or 1.0
        return (dy / ln, -dr / ln)  # outward in (r, y)

    normals = [seg_normal(a, b) for a, b in segs]
    # Arc length along the profile, for v.
    run = [0.0]
    for a, b in segs:
        run.append(run[-1] + math.hypot(b[0] - a[0], b[1] - a[1]))
    rmax = max(r for r, _ in profile)
    for s, (a, b) in enumerate(segs):
        ends = []
        for i, (r, y) in ((s, a), (s + 1, b)):
            if i in hard or i == 0 or i == len(profile) - 1:
                n = normals[s]
            else:
                n0, n1 = normals[i - 1], normals[i]
                n = (n0[0] + n1[0], n0[1] + n1[1])
            ends.append((r, y, n, run[i]))
        band = []
        for k in range(sides + 1):
            ang = phase + 2.0 * math.pi * k / sides
            ca, sa = math.cos(ang), math.sin(ang)
            row = []
            for r, y, n, v in ends:
                row.append(m.vert((r * ca, y, r * sa), (n[0] * ca, n[1], n[0] * sa),
                                  (2.0 * math.pi * rmax * k / sides / rep, -v / rep)))
            band.append(row)
        for k in range(sides):
            p, q = band[k]
            u, w = band[k + 1]
            m.quad(p, u, w, q)


def block(m, c, half, bevel):
    """A box about `c` of half sizes `half` with every edge chamfered by
    `bevel`: hard at each chamfer, as a dressed block is."""
    cx, cy, cz = c
    hx, hy, hz = half
    b = bevel
    rep = m.rep
    # The three main pairs of faces, each inset by the bevel, then the
    # chamfers between them.
    def face(n, pts):
        uvs = []
        ax = [i for i in range(3) if n[i] == 0]
        for p in pts:
            uvs.append((p[ax[0]] / rep, -p[ax[1]] / rep))
        v = [m.vert(p, n, uv) for p, uv in zip(pts, uvs)]
        m.quad(*v)

    for s in (1, -1):
        face((s, 0, 0), [(cx + s * hx, cy - hy + b, cz - hz + b), (cx + s * hx, cy + hy - b, cz - hz + b),
                         (cx + s * hx, cy + hy - b, cz + hz - b), (cx + s * hx, cy - hy + b, cz + hz - b)])
        face((0, s, 0), [(cx - hx + b, cy + s * hy, cz - hz + b), (cx + hx - b, cy + s * hy, cz - hz + b),
                         (cx + hx - b, cy + s * hy, cz + hz - b), (cx - hx + b, cy + s * hy, cz + hz - b)])
        face((0, 0, s), [(cx - hx + b, cy - hy + b, cz + s * hz), (cx + hx - b, cy - hy + b, cz + s * hz),
                         (cx + hx - b, cy + hy - b, cz + s * hz), (cx - hx + b, cy + hy - b, cz + s * hz)])
    # Chamfers along x (between y and z faces), along y and along z.
    for sy in (1, -1):
        for sz in (1, -1):
            n = (0, sy, sz)
            face_pts = [(cx - hx + b, cy + sy * hy, cz + sz * (hz - b)), (cx + hx - b, cy + sy * hy, cz + sz * (hz - b)),
                        (cx + hx - b, cy + sy * (hy - b), cz + sz * hz), (cx - hx + b, cy + sy * (hy - b), cz + sz * hz)]
            v = [m.vert(p, n, (p[0] / rep, p[1] / rep)) for p in face_pts]
            m.quad(*v)
    for sx in (1, -1):
        for sz in (1, -1):
            n = (sx, 0, sz)
            face_pts = [(cx + sx * hx, cy - hy + b, cz + sz * (hz - b)), (cx + sx * hx, cy + hy - b, cz + sz * (hz - b)),
                        (cx + sx * (hx - b), cy + hy - b, cz + sz * hz), (cx + sx * (hx - b), cy - hy + b, cz + sz * hz)]
            v = [m.vert(p, n, (p[2] / rep, -p[1] / rep)) for p in face_pts]
            m.quad(*v)
    for sx in (1, -1):
        for sy in (1, -1):
            n = (sx, sy, 0)
            face_pts = [(cx + sx * hx, cy + sy * (hy - b), cz - hz + b), (cx + sx * hx, cy + sy * (hy - b), cz + hz - b),
                        (cx + sx * (hx - b), cy + sy * hy, cz + hz - b), (cx + sx * (hx - b), cy + sy * hy, cz - hz + b)]
            v = [m.vert(p, n, (p[2] / rep, p[0] / rep)) for p in face_pts]
            m.quad(*v)
    # The corners: one triangle each.
    for sx in (1, -1):
        for sy in (1, -1):
            for sz in (1, -1):
                n = (sx, sy, sz)
                pts = [(cx + sx * hx, cy + sy * (hy - b), cz + sz * (hz - b)),
                       (cx + sx * (hx - b), cy + sy * hy, cz + sz * (hz - b)),
                       (cx + sx * (hx - b), cy + sy * (hy - b), cz + sz * hz)]
                v = [m.vert(p, n, (0.5, 0.5)) for p in pts]
                m.tri(*v)


# ---- the tall windmill ------------------------------------------------------------------------

HUB_Y, HUB_Z = 13.8, 1.45


def tall_windmill():
    """A whitewashed tower 13 m tall, eight-sided and smooth round, tapering
    from its fieldstone foot to a shingled cap; a timber gallery round it
    at 6.5 m. The sails' hub at the cap's front, 13.8 m up."""
    foot = Mesh("tall_windmill_foot", "fieldstone")
    lathe(foot, [(2.25, 0.0), (2.2, 0.7), (2.05, 1.1), (1.9, 1.25)], 12, hard=(1,))
    cap(foot, 0.0, 2.25, 12, up=False)
    tower = Mesh("tall_windmill_tower", "whitewash")
    lathe(tower, [(1.9, 1.2), (1.7, 5.0), (1.48, 9.0), (1.22, 13.0)], 8, phase=math.pi / 8)
    gallery = Mesh("tall_windmill_gallery", "timber")
    # A deck ring with a rounded nosing, and its rail round the outside.
    lathe(gallery, [(1.62, 6.35), (2.5, 6.3), (2.6, 6.42), (2.5, 6.55), (1.62, 6.5)], 16, hard=(1, 4))
    lathe(gallery, [(2.42, 7.4), (2.5, 7.45), (2.58, 7.4), (2.5, 7.35)], 16)
    for k in range(8):
        a = 2.0 * math.pi * (k + 0.5) / 8
        round_body(gallery, [(6.5, 0.045), (7.4, 0.04)], 6, x=2.5 * math.cos(a), z=2.5 * math.sin(a))
    roof = Mesh("tall_windmill_cap", "shingle")
    lathe(roof, [(1.0, 12.85), (1.45, 12.95), (1.42, 13.6), (1.1, 14.5), (0.55, 15.1), (0.05, 15.35)], 14, hard=(1,))
    return [foot, tower, gallery, roof]


def tall_sails():
    """Four sails 7 m long on the hub, about +z: lath-framed sailcloth with a
    little belly, smooth across it, back faces so they read from behind."""
    m = Mesh("tall_windmill_sails", "sailcloth")
    rep = m.rep
    length, inner, width, steps = 7.0, 0.7, 1.4, 10
    for k in range(4):
        a = k * math.pi / 2 + math.pi / 4
        ca, sa = math.cos(a), math.sin(a)
        for face in (1, -1):
            rows = []
            for i in range(steps + 1):
                r = inner + (length - inner) * i / steps
                row = []
                for j in range(3):
                    s = (j / 2.0 - 0.5) * width
                    belly = 0.09 * (1 - (j - 1) ** 2) - (0.0 if face > 0 else 0.025)
                    px, py = r * ca - s * sa, r * sa + s * ca
                    n = (-0.12 * (j - 1) * -sa * face, -0.12 * (j - 1) * ca * face, float(face))
                    row.append(m.vert((px, py, belly), n, (s / rep + 0.5, r / rep)))
                rows.append(row)
            for i in range(steps):
                for j in range(2):
                    m.quad(rows[i][j], rows[i + 1][j], rows[i + 1][j + 1], rows[i][j + 1])
    hub = Mesh("tall_windmill_hub", "timber")
    # About z: a round boss, smooth round.
    rep = hub.rep
    rings = [(-0.6, 0.15), (-0.35, 0.32), (0.0, 0.42), (0.3, 0.3), (0.42, 0.03)]
    for (h0, r0), (h1, r1) in zip(rings, rings[1:]):
        slope = (r0 - r1) / max(abs(h1 - h0), 1e-6)
        band = []
        for k in range(15):
            ang = 2.0 * math.pi * k / 14
            ca, sa = math.cos(ang), math.sin(ang)
            band.append([hub.vert((r * ca, r * sa, h), (ca, sa, slope), (k / 14 * 2, -h / rep)) for h, r in ((h0, r0), (h1, r1))])
        for k in range(14):
            p, q = band[k]
            u, w = band[k + 1]
            hub.quad(p, u, w, q)
    return [m, hub]


# ---- the solar array --------------------------------------------------------------------------

TILT = math.radians(25.0)


def solar_array():
    """A 4 by 2 m panel tilted 25 degrees toward its front (+z), on an iron
    frame: four bevelled posts and two rails under the panel."""
    panel = Mesh("solar_array_panel", "solar_panel")
    frame = Mesh("solar_array_frame", "iron")
    hw, hd, t = 2.0, 1.0, 0.05
    base_y = 1.25
    ct, st = math.cos(TILT), math.sin(TILT)

    def tilt(x, y, z):
        # About x, the front (+z) edge down.
        return (x, base_y + y * ct - z * st, y * st + z * ct)

    rep = panel.rep
    top_n = (0.0, ct, st)
    bot_n = (0.0, -ct, -st)
    corners = [(-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)]
    for y, n in ((t, top_n), (-t, bot_n)):
        v = [panel.vert(tilt(x, y, z), n, ((x + hw) / rep, (z + hd) / rep)) for x, z in corners]
        panel.quad(*v)
    # Its edges, the frame's silver band of the texture.
    for (x0, z0), (x1, z1) in zip(corners, corners[1:] + corners[:1]):
        nx, nz = (z1 - z0), -(x1 - x0)
        ln = math.hypot(nx, nz)
        nx, nz = nx / ln, nz / ln
        if nx * (x0 + x1) + nz * (z0 + z1) < 0:
            nx, nz = -nx, -nz
        n = tilt(nx, 0.0, nz)
        n = (n[0], n[1] - base_y, n[2])
        v = [panel.vert(tilt(x, y, z), n, (0.02, 0.02)) for x, y, z in ((x0, -t, z0), (x1, -t, z1), (x1, t, z1), (x0, t, z0))]
        panel.quad(*v)
    # The posts: their tops meet the underside of the tilted panel.
    for x in (-1.5, 1.5):
        for z in (-0.6, 0.6):
            top = tilt(x, -t, z / ct)[1] - 0.02
            post(frame, x, z, 0.05, 0.0, top, 0.3)
    for z in (-0.6, 0.6):
        y = tilt(0.0, -t, z / ct)[1] - 0.05
        round_body(frame, [(-1.8, 0.035), (1.8, 0.035)], 8, x=y, z=z, axis="x")
    return [panel, frame]


# ---- the aqueduct's bay -----------------------------------------------------------------------

BAY = 6.0
HALF_Z = 1.4
CHANNEL_Z = 0.7
DEPTH = 27.0
# Each tier's opening: its foot, where its arch springs, and its half span.
TIERS = [(-9.0, -3.0, 2.1), (-18.0, -12.0, 2.1), (-27.5, -21.0, 2.1)]


def arch_top(x, spring, half):
    if abs(x) >= half:
        return None
    return spring + math.sqrt(half * half - x * x)


def aqueduct_bay():
    """One bay of a stone arcade 6 m long (along x), its channel's deck at
    y = 0 and its parapet 0.6 m over it; under it three tiers of arches
    down 27 m, the lower ones for a deep valley (under the ground where it
    is not). Each face is one wall pierced by its arches; the arches'
    soffits are smooth round their curve; the piers are shared with the
    next bay at each end."""
    m = Mesh("aqueduct_bay", "stone")
    rep = m.rep
    cols = 36
    xs = [-BAY / 2 + BAY * i / cols for i in range(cols + 1)]

    def solid(x):
        """The solid spans of the face at x, bottom to top."""
        cuts = []
        for foot, spring, half in TIERS:
            top = arch_top(x, spring, half)
            if top is not None:
                cuts.append((foot, top))
        spans, y = [], -DEPTH
        for lo, hi in sorted(cuts):
            if lo > y:
                spans.append((y, lo))
            y = max(y, hi)
        spans.append((y, 0.6))
        return spans

    for s in (1, -1):
        z = s * HALF_Z
        n = (0, 0, s)
        for x0, x1 in zip(xs, xs[1:]):
            a, b = solid(x0), solid(x1)
            if len(a) != len(b):
                # An opening's edge falls inside this column: take the
                # narrower side's spans on both edges.
                a = b = solid((x0 + x1) / 2)
            for (y0a, y1a), (y0b, y1b) in zip(a, b):
                v = [m.vert((x0, y0a, z), n, (x0 / rep, -y0a / rep)), m.vert((x1, y0b, z), n, (x1 / rep, -y0b / rep)),
                     m.vert((x1, y1b, z), n, (x1 / rep, -y1b / rep)), m.vert((x0, y1a, z), n, (x0 / rep, -y1a / rep))]
                m.quad(*v)
    # The openings' insides: the soffit, smooth round its curve, and the
    # jambs and the sill, hard.
    for foot, spring, half in TIERS:
        steps = 16
        for i in range(steps):
            a0, a1 = math.pi * i / steps, math.pi * (i + 1) / steps
            p0 = (half * math.cos(a0), spring + half * math.sin(a0))
            p1 = (half * math.cos(a1), spring + half * math.sin(a1))
            n0 = (-math.cos(a0), -math.sin(a0), 0)
            n1 = (-math.cos(a1), -math.sin(a1), 0)
            u0, u1 = half * a0 / rep, half * a1 / rep
            v = [m.vert((p0[0], p0[1], -HALF_Z), n0, (u0, -HALF_Z / rep)), m.vert((p0[0], p0[1], HALF_Z), n0, (u0, HALF_Z / rep)),
                 m.vert((p1[0], p1[1], HALF_Z), n1, (u1, HALF_Z / rep)), m.vert((p1[0], p1[1], -HALF_Z), n1, (u1, -HALF_Z / rep))]
            m.quad(*v)
        for sx in (1, -1):
            x = sx * half
            n = (-sx, 0, 0)
            v = [m.vert((x, foot, -HALF_Z), n, (-HALF_Z / rep, -foot / rep)), m.vert((x, foot, HALF_Z), n, (HALF_Z / rep, -foot / rep)),
                 m.vert((x, spring, HALF_Z), n, (HALF_Z / rep, -spring / rep)), m.vert((x, spring, -HALF_Z), n, (-HALF_Z / rep, -spring / rep))]
            m.quad(*v)
        n = (0, 1, 0)
        v = [m.vert((-half, foot, -HALF_Z), n, (-half / rep, -HALF_Z / rep)), m.vert((half, foot, -HALF_Z), n, (half / rep, -HALF_Z / rep)),
             m.vert((half, foot, HALF_Z), n, (half / rep, HALF_Z / rep)), m.vert((-half, foot, HALF_Z), n, (-half / rep, HALF_Z / rep))]
        m.quad(*v)
    # The channel: its parapets' tops, its inner walls and its bed.
    for s in (1, -1):
        n = (0, 1, 0)
        za, zb = s * CHANNEL_Z, s * HALF_Z
        v = [m.vert((-BAY / 2, 0.6, za), n, (-BAY / 2 / rep, za / rep)), m.vert((BAY / 2, 0.6, za), n, (BAY / 2 / rep, za / rep)),
             m.vert((BAY / 2, 0.6, zb), n, (BAY / 2 / rep, zb / rep)), m.vert((-BAY / 2, 0.6, zb), n, (-BAY / 2 / rep, zb / rep))]
        m.quad(*v)
        n = (0, 0, -s)
        v = [m.vert((-BAY / 2, -0.6, za), n, (-BAY / 2 / rep, 0.6 / rep)), m.vert((BAY / 2, -0.6, za), n, (BAY / 2 / rep, 0.6 / rep)),
             m.vert((BAY / 2, 0.6, za), n, (BAY / 2 / rep, -0.6 / rep)), m.vert((-BAY / 2, 0.6, za), n, (-BAY / 2 / rep, -0.6 / rep))]
        m.quad(*v)
    n = (0, 1, 0)
    v = [m.vert((-BAY / 2, -0.6, -CHANNEL_Z), n, (0, 0)), m.vert((BAY / 2, -0.6, -CHANNEL_Z), n, (BAY / rep, 0)),
         m.vert((BAY / 2, -0.6, CHANNEL_Z), n, (BAY / rep, 0.7)), m.vert((-BAY / 2, -0.6, CHANNEL_Z), n, (0, 0.7))]
    m.quad(*v)
    # The ends: a pier's section round the channel, so a run's last bay is
    # closed.
    for sx in (1, -1):
        x = sx * BAY / 2
        n = (sx, 0, 0)
        for (z0, z1, y0, y1) in ((-HALF_Z, -CHANNEL_Z, -DEPTH, 0.6), (CHANNEL_Z, HALF_Z, -DEPTH, 0.6), (-CHANNEL_Z, CHANNEL_Z, -DEPTH, -0.6)):
            v = [m.vert((x, y0, z0), n, (z0 / rep, -y0 / rep)), m.vert((x, y0, z1), n, (z1 / rep, -y0 / rep)),
                 m.vert((x, y1, z1), n, (z1 / rep, -y1 / rep)), m.vert((x, y1, z0), n, (z0 / rep, -y1 / rep))]
            m.quad(*v)
    water = Mesh("aqueduct_water", "still_water")
    n = (0, 1, 0)
    v = [water.vert((-BAY / 2, 0.35, -CHANNEL_Z), n, (0, 0)), water.vert((BAY / 2, 0.35, -CHANNEL_Z), n, (3, 0)),
         water.vert((BAY / 2, 0.35, CHANNEL_Z), n, (3, 0.7)), water.vert((-BAY / 2, 0.35, CHANNEL_Z), n, (0, 0.7))]
    water.quad(*v)
    return [m, water]


# ---- the terraced garden tower ----------------------------------------------------------------

TIERS_TOWER = 5
TIER_M = 3.0


def surface(m, rows, sides, inside_out=False):
    """One smooth surface of revolution whose radius may change with the
    angle: `rows` is a list of functions of the angle giving (radius,
    height), foot to top. Every normal is the surface's own, from its
    neighbours round and along, so the form is smooth across every row."""
    rep = m.rep
    grid = []
    for row in rows:
        ring = []
        for k in range(sides):
            a = 2.0 * math.pi * k / sides
            r, y = row(a)
            ring.append((r * math.cos(a), y, r * math.sin(a)))
        grid.append(ring)
    n_rows = len(grid)

    def sub(p, q):
        return (p[0] - q[0], p[1] - q[1], p[2] - q[2])

    def cross(u, v):
        return (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])

    # Each column's own length along the surface, so the texels keep
    # their size where a lobe stretches down.
    run = [[0.0] * sides for _ in range(n_rows)]
    for j in range(1, n_rows):
        for k in range(sides):
            run[j][k] = run[j - 1][k] + math.dist(grid[j - 1][k], grid[j][k])
    rmax = max(math.hypot(p[0], p[2]) for ring in grid for p in ring)
    idx = []
    for j in range(n_rows):
        row = []
        for k in range(sides + 1):
            kk = k % sides
            p = grid[j][kk]
            along = sub(grid[min(j + 1, n_rows - 1)][kk], grid[max(j - 1, 0)][kk])
            round_ = sub(grid[j][(kk + 1) % sides], grid[j][(kk - 1) % sides])
            # Outward: for rows that climb the outside with the body on
            # their inner side; `inside_out` for rows whose body lies on
            # their other side (a heap traversed from the wall over its top).
            n = cross(along, round_)
            if inside_out:
                n = (-n[0], -n[1], -n[2])
            row.append(m.vert(p, n, (2.0 * math.pi * rmax * k / sides / rep, -run[j][kk] / rep)))
        idx.append(row)
    for j in range(n_rows - 1):
        for k in range(sides):
            m.quad(idx[j][k], idx[j][k + 1], idx[j + 1][k + 1], idx[j + 1][k])


def wobble(a, seed, amp):
    """A smooth irregularity round the angle: three waves, fixed per seed."""
    return amp * (0.5 * math.sin(3 * a + seed * 1.7) + 0.3 * math.sin(5 * a + seed * 2.9) + 0.2 * math.sin(7 * a + seed * 0.6))


def lobes(a, seed, amp):
    """Broad, rounded lobes round the angle (a tongue of leaves, not a
    spike): two low waves, only their crests, eased in."""
    w = 0.6 * math.sin(3 * a + seed * 1.3) + 0.4 * math.sin(4 * a + seed * 2.1)
    w = max(0.0, w)
    return amp * w * w * (3.0 - 2.0 * w) if w < 1.0 else amp


def tier_r(i):
    return 3.3 - 0.45 * i


TOWER_TOP = TIERS_TOWER * TIER_M + 0.4


def garden_tower():
    """A terraced garden tower: one whitewashed body that rises storey on
    storey, each storey's wall swelling out under its top into a corbelled
    planter shelf and drawing back in to the next, the whole wall a little
    irregular round; out of each shelf greenery grows, tucked into the wall
    behind it, heaped over the shelf and spilling over its lip in uneven
    lobes that taper back under the corbel; a garden on the top. A
    fieldstone foot flares into the ground. No part is a ring set on
    another: the body is one surface, and the leaves grow from it."""
    body = Mesh("garden_tower_white", "whitewash")
    foot = Mesh("garden_tower_foot", "fieldstone")
    hedge = Mesh("garden_tower_hedge", "solaria_hedge")
    sides = 40
    r0 = tier_r(0)
    surface(foot, [lambda a: (r0 + 0.55 + wobble(a, 9, 0.12), -0.3), lambda a: (r0 + 0.45 + wobble(a, 9, 0.1), 0.25),
                   lambda a: (r0 + 0.18 + wobble(a, 9, 0.05), 0.75), lambda a: (r0 + 0.02, 1.0)], sides)
    rows = [lambda a: (r0 + 0.04, 0.9)]
    for i in range(TIERS_TOWER):
        r, y0 = tier_r(i), TIER_M * i
        rn = tier_r(i + 1) if i + 1 < TIERS_TOWER else tier_r(i) * 0.55
        w = lambda a, i=i, amp=0.05: wobble(a, i, amp)  # noqa: E731
        lip = lambda a, i=i: wobble(a, i + 20, 0.14)  # noqa: E731
        rows += [
            lambda a, r=r, y0=y0, w=w: (r + w(a), y0 + 1.2),
            lambda a, r=r, y0=y0, w=w: (r * 0.985 + w(a), y0 + 1.9),
            lambda a, r=r, y0=y0, w=w, lip=lip: (r + 0.25 + w(a) + 0.5 * lip(a), y0 + 2.35),
            lambda a, r=r, y0=y0, lip=lip: (r + 0.6 + lip(a), y0 + 2.6),
            lambda a, r=r, y0=y0, lip=lip: (r + 0.52 + lip(a), y0 + 2.75),
            lambda a, rn=rn, y0=y0: (rn + 0.2, y0 + 2.85),
        ]
        if i + 1 < TIERS_TOWER:
            rows.append(lambda a, rn=rn, y0=y0, i=i: (rn + 0.04 + wobble(a, i + 1, 0.05), y0 + TIER_M + 0.3))
    rows.append(lambda a: (0.02, TOWER_TOP - 0.3))
    surface(body, rows, sides)
    # The greenery of each shelf, growing from the wall behind it: tucked
    # into the wall and climbing it in creeping lobes, heaped unevenly over
    # the shelf, and spilling over the lip in uneven tongues that taper back
    # under the corbel. Nowhere the same height or width twice round.
    for i in range(TIERS_TOWER):
        r, y0 = tier_r(i), TIER_M * i
        rn = tier_r(i + 1) if i + 1 < TIERS_TOWER else 0.0
        lip = lambda a, i=i: wobble(a, i + 20, 0.14)  # noqa: E731
        heap = lambda a, i=i: wobble(a, i + 40, 1.0)  # noqa: E731
        spill = lambda a, i=i: lobes(a, i + 60, 1.5)  # noqa: E731
        climb = lambda a, i=i: lobes(a, i + 80, 1.6)  # noqa: E731
        if i + 1 < TIERS_TOWER:
            inner = [
                lambda a, rn=rn, y0=y0, climb=climb: (rn - 0.08, y0 + 3.0 + 1.3 * climb(a)),
                lambda a, rn=rn, y0=y0, climb=climb: (rn + 0.06, y0 + 3.0 + 1.1 * climb(a)),
                lambda a, rn=rn, y0=y0, heap=heap, climb=climb: (rn + 0.25, y0 + 3.1 + 0.15 * heap(a) + 0.5 * climb(a)),
            ]
        else:
            inner = [
                lambda a, y0=y0: (0.02, y0 + 3.5),
                lambda a, rn=r * 0.45, y0=y0, heap=heap: (rn, y0 + 3.3 + 0.1 * heap(a)),
            ]
        rows = inner + [
            lambda a, r=r, rn=rn, y0=y0, heap=heap, lip=lip: (0.5 * (r + 0.6 + rn) + lip(a), y0 + 3.15 + 0.3 * heap(a)),
            lambda a, r=r, y0=y0, lip=lip, heap=heap: (r + 0.75 + lip(a) + 0.1 * heap(a), y0 + 2.8 + 0.15 * heap(a)),
            lambda a, r=r, y0=y0, lip=lip, spill=spill: (r + 0.78 + lip(a) + 0.12 * spill(a), y0 + 2.4 - 0.9 * spill(a)),
            lambda a, r=r, y0=y0, lip=lip, spill=spill: (r + 0.4 + 0.6 * lip(a) - 0.1 * spill(a), y0 + 2.25 - 1.0 * spill(a)),
            lambda a, r=r, y0=y0, lip=lip, spill=spill: (r + 0.05 + 0.3 * lip(a), y0 + 2.15 - 0.9 * spill(a)),
        ]
        surface(hedge, rows, sides, inside_out=True)
    return [body, foot, hedge]


# ---- the glass dome ---------------------------------------------------------------------------

DOME_R = 7.0


def glass_dome():
    """A glass dome 7 m round over an orchard, on a fieldstone plinth ring:
    one hemisphere, smooth, its glazing bars painted in the texture."""
    plinth = Mesh("glass_dome_plinth", "fieldstone")
    lathe(plinth, [(DOME_R + 0.45, 0.0), (DOME_R + 0.4, 0.5), (DOME_R - 0.1, 0.55), (DOME_R - 0.15, 0.0)], 32, hard=(1, 2))
    glass = Mesh("glass_dome_glass", "glasshouse")
    rings = 10
    prof = [(DOME_R * math.cos(0.5 * math.pi * i / rings), 0.5 + DOME_R * math.sin(0.5 * math.pi * i / rings)) for i in range(rings + 1)]
    prof[-1] = (0.02, prof[-1][1])
    lathe(glass, prof, 32)
    return [plinth, glass]


# ---- the monorail -----------------------------------------------------------------------------

PYLON_TOP = 7.0


def monorail():
    """A pylon 7 m tall: a whitewashed column flared at its foot and under
    its head, smooth round, carrying a chamfered iron saddle; and the beam,
    a metre of rounded box girder along +z that the game sets from one
    saddle to the next."""
    pylon = Mesh("monorail_pylon", "whitewash")
    lathe(pylon, [(0.62, 0.0), (0.5, 0.35), (0.34, 1.2), (0.3, 5.6), (0.42, 6.25), (0.6, 6.6)], 12, hard=(0,))
    cap(pylon, 6.6, 0.6, 12, up=True)
    saddle = Mesh("monorail_saddle", "iron")
    block(saddle, (0.0, 6.8, 0.0), (0.55, 0.2, 0.7), 0.06)
    beam = Mesh("monorail_beam", "city_panel")
    rep = beam.rep
    # The girder's section: a rounded box 0.8 wide and 0.9 deep, smooth round
    # its rounded corners, extruded along +z.
    sec = []
    w, d, rr = 0.4, 0.9, 0.16
    for cx, cy, a0 in ((w - rr, d - rr, 0.0), (-w + rr, d - rr, 0.5 * math.pi), (-w + rr, rr, math.pi), (w - rr, rr, 1.5 * math.pi)):
        for k in range(4):
            a = a0 + 0.5 * math.pi * k / 3
            sec.append((cx + rr * math.cos(a), cy + rr * math.sin(a), math.cos(a), math.sin(a)))
    run = 0.0
    for i in range(len(sec)):
        p, q = sec[i], sec[(i + 1) % len(sec)]
        ln = math.hypot(q[0] - p[0], q[1] - p[1])
        v = [beam.vert((p[0], PYLON_TOP + p[1], 0.0), (p[2], p[3], 0), (run / rep, 0)),
             beam.vert((q[0], PYLON_TOP + q[1], 0.0), (q[2], q[3], 0), ((run + ln) / rep, 0)),
             beam.vert((q[0], PYLON_TOP + q[1], 1.0), (q[2], q[3], 0), ((run + ln) / rep, -8.0 / rep)),
             beam.vert((p[0], PYLON_TOP + p[1], 1.0), (p[2], p[3], 0), (run / rep, -8.0 / rep))]
        beam.quad(*v)
        run += ln
    return [pylon, saddle, beam]


def models():
    return tall_windmill() + tall_sails() + solar_array() + aqueduct_bay() + garden_tower() + glass_dome() + monorail()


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
        "asset": {"generator": "tools/art/solaria_props.py", "version": "2.0"},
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


# Which model each mesh belongs to: the game places every mesh of a model
# under its root, and turns the sails about their hub.
BLOCK = {
    "tall_windmill": ["tall_windmill_foot", "tall_windmill_tower", "tall_windmill_gallery", "tall_windmill_cap"],
    "tall_windmill_sails": ["tall_windmill_sails", "tall_windmill_hub"],
    "solar_array": ["solar_array_panel", "solar_array_frame"],
    "aqueduct_bay": ["aqueduct_bay", "aqueduct_water"],
    "garden_tower": ["garden_tower_white", "garden_tower_foot", "garden_tower_hedge"],
    "glass_dome": ["glass_dome_plinth", "glass_dome_glass"],
    "monorail_pylon": ["monorail_pylon", "monorail_saddle"],
    "monorail_beam": ["monorail_beam"],
}


def table(meshes):
    part = {m: b for b, ms in BLOCK.items() for m in ms}
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", height_m: %.3f),\n'
        % (m.name, part[m.name], m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// Solaria's settlement models (tools/art/solaria_props.py): each mesh's\n"
        "// name in solaria_props.glb, the part it is drawn as, its settlement\n"
        "// texture and its height as baked, metres. The sails turn about\n"
        "// (0, %.2f, %.2f). Written by the script; do not edit.\n" % (HUB_Y, HUB_Z)
        + "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    files = {OUT / "solaria_props.glb": glb(meshes), OUT / "solaria_props.ron": table(meshes).encode()}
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
