#!/usr/bin/env python3
"""Bake the bucket and the watering can held in hand (`crop-water` design
12): assets/models/props/held_vessels.glb.

CLAUDE.md, "Models are baked, not built in code": the game loads these and
only shows the one the selected good names. Each mesh is one fitted form in
one of the settlement set's textures, sampled nearest:

- `bucket`: the coopered body as one lathed shell, out up the staves, over
  the rim's lip, down the inside and across the floor, the staves and two
  iron hoops from `barrel` mapped twice round and once up, so the hoops sit
  where the icon has them. Smooth round its curve, hard at the lip, the
  floor and the base.
- `bucket_bail`: the rope bail, one tube swept over the mouth, its ends
  sunk into the staves under the rim (`rope`).
- `bucket_water`, `bucket_sea`: the water standing a little under the rim,
  one disc each (`still_water`, `sea_water`); the empty bucket shows
  neither.
- `can`: the watering can's coopered body (`barrel`), its shoulder rounded
  in to a filling hole, its lip and a short neck inside.
- `can_handle`: the carry handle arched over the top, its feet sunk into
  the shoulder (`timber`).
- `can_spout`: the spout, a tube tapering from inside the body low on its
  side up past the rim (`plank`); `can_rose`: the rose flaring from the
  spout's end on the same ring and capped (`iron`).
- `can_water`: the water in the filling hole of a full can (`still_water`).

    python3 tools/art/vessel_models.py            # write the file
    python3 tools/art/vessel_models.py --check    # fail if it differs

Metres. The origin is where the fist closes on the bail or the handle, x
along it, y up, z out of the drawing; the vessel hangs under it. A can's
spout points along +z, across its handle. Deterministic: fixed numbers, sorted JSON keys.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import Mesh, glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "held_vessels.glb"

SIDES = 20


def lathe(m, bands, sides=SIDES, u_turns=2.0):
    """A body of revolution about +y. `bands` is a list of profiles, each a
    list of (radius, y, v): one smooth band whose normals follow its own
    slope; a new band is a hard crease. u runs `u_turns` times round."""
    for profile in bands:
        rings = []
        for i, (r, y, v) in enumerate(profile):
            # The profile's tangent here, for the normal (out of the body
            # where the profile runs up the outside).
            a = profile[max(i - 1, 0)]
            b = profile[min(i + 1, len(profile) - 1)]
            dr, dy = b[0] - a[0], b[1] - a[1]
            # Normal of the profile curve in (r, y): (dy, -dr) turned out.
            nr, ny = dy, -dr
            ring = []
            for k in range(sides + 1):
                t = 2.0 * math.pi * k / sides
                c, s = math.cos(t), math.sin(t)
                ring.append(m.vert((r * c, y, r * s), (nr * c, ny, nr * s), (u_turns * k / sides, v)))
            rings.append(ring)
        for j in range(len(rings) - 1):
            for k in range(sides):
                a, b = rings[j][k], rings[j][k + 1]
                c, d = rings[j + 1][k + 1], rings[j + 1][k]
                # Wound by `Mesh.tri` from the normals.
                m.quad(a, b, c, d)


def disc(m, y, r, up=True, sides=SIDES, planar=None):
    """A flat disc at `y`, mapped once across (the water's texture is a disc
    drawn across its tile) or by `planar` metres a repeat."""
    n = (0.0, 1.0 if up else -1.0, 0.0)

    def uv(x, z):
        if planar:
            return (x / planar + 0.5, z / planar + 0.5)
        return (0.5 + x / (2 * r), 0.5 + z / (2 * r))

    centre = m.vert((0.0, y, 0.0), n, uv(0.0, 0.0))
    ring = []
    for k in range(sides):
        t = 2.0 * math.pi * k / sides
        x, z = r * math.cos(t), r * math.sin(t)
        ring.append(m.vert((x, y, z), n, uv(x, z)))
    for k in range(sides):
        m.tri(centre, ring[k], ring[(k + 1) % sides])


def sweep(m, path, radii, sides=8, rep=0.25):
    """A tube along `path` (points), its radius `radii` at each, smooth
    round and along; v runs along its length a repeat each `rep` m."""
    n = len(path)
    run = 0.0
    rings = []
    for i, p in enumerate(path):
        a = path[max(i - 1, 0)]
        b = path[min(i + 1, n - 1)]
        tng = [b[k] - a[k] for k in range(3)]
        ln = math.sqrt(sum(c * c for c in tng)) or 1.0
        tng = [c / ln for c in tng]
        # A side perpendicular to the tangent, kept steady: +z unless the
        # tube runs along z.
        ref = (0.0, 0.0, 1.0) if abs(tng[2]) < 0.9 else (1.0, 0.0, 0.0)
        side = [ref[1] * tng[2] - ref[2] * tng[1], ref[2] * tng[0] - ref[0] * tng[2], ref[0] * tng[1] - ref[1] * tng[0]]
        sl = math.sqrt(sum(c * c for c in side)) or 1.0
        side = [c / sl for c in side]
        up = [tng[1] * side[2] - tng[2] * side[1], tng[2] * side[0] - tng[0] * side[2], tng[0] * side[1] - tng[1] * side[0]]
        if i > 0:
            run += math.dist(path[i - 1], p)
        ring = []
        for k in range(sides + 1):
            t = 2.0 * math.pi * k / sides
            c, s = math.cos(t), math.sin(t)
            nrm = [c * side[j] + s * up[j] for j in range(3)]
            pos = tuple(p[j] + radii[i] * nrm[j] for j in range(3))
            ring.append(m.vert(pos, tuple(nrm), (k / sides, run / rep)))
        rings.append(ring)
    for j in range(n - 1):
        for k in range(sides):
            m.quad(rings[j][k], rings[j][k + 1], rings[j + 1][k + 1], rings[j + 1][k])
    return rings


def arc(half, drop, steps=24):
    """The bail's or handle's arch: from (-half, -drop) over the origin to
    (half, -drop), in the x-y plane."""
    pts = []
    for i in range(steps + 1):
        t = math.pi * i / steps
        pts.append((-half * math.cos(t), -drop + drop * math.sin(t), 0.0))
    return pts


# ------------------------------------------------------------- the bucket

B_RIM, B_FOOT = -0.15, -0.37          # the rim's and the base's height
B_TOP_R, B_FOOT_R = 0.125, 0.100      # outside radius at rim and base
B_WALL = 0.013                        # the staves' thickness at the rim
B_FLOOR = B_FOOT + 0.016              # the floor board inside
B_WATER = B_RIM - 0.035               # the water's surface


def bucket_inner_r(y):
    """The inside wall's radius at height `y`."""
    k = (B_RIM - y) / (B_RIM - B_FLOOR)
    return (B_TOP_R - B_WALL) + k * ((B_FOOT_R - 0.012) - (B_TOP_R - B_WALL))


def bucket():
    m = Mesh("bucket", "barrel")
    h = B_RIM - B_FOOT
    out = [(B_FOOT_R + (B_TOP_R - B_FOOT_R) * i / 6, B_FOOT + h * i / 6, 1.0 - i / 6) for i in range(7)]
    lip = [(B_TOP_R, B_RIM, 0.0), (B_TOP_R - B_WALL * 0.5, B_RIM + 0.003, 0.01), (B_TOP_R - B_WALL, B_RIM, 0.02)]
    inner = [(bucket_inner_r(B_RIM - (B_RIM - B_FLOOR) * i / 6), B_RIM - (B_RIM - B_FLOOR) * i / 6, i / 6 * 0.95)
             for i in range(7)]
    lathe(m, [out, lip, inner])
    # The floor board inside, and the base under it.
    disc(m, B_FLOOR, bucket_inner_r(B_FLOOR), up=True, planar=0.4)
    disc(m, B_FOOT, B_FOOT_R, up=False, planar=0.4)
    return m


def bucket_bail():
    m = Mesh("bucket_bail", "rope")
    # Its ends sink into the staves a little under the rim.
    drop = -(B_RIM - 0.02)
    path = arc(B_TOP_R + 0.002, drop)
    radii = [0.0075] * len(path)
    sweep(m, path, radii, sides=8, rep=0.2)
    return m


def bucket_water(name, texture):
    m = Mesh(name, texture)
    disc(m, B_WATER, bucket_inner_r(B_WATER) + 0.002)
    return m


# ---------------------------------------------------------------- the can

C_FOOT, C_TOP = -0.36, -0.15          # the base and where the shoulder starts
C_FOOT_R, C_TOP_R = 0.090, 0.082
C_HOLE_R, C_HOLE_Y = 0.036, -0.118    # the filling hole and its lip's height
C_WATER = C_HOLE_Y - 0.018


def can_shoulder(t):
    """The shoulder from the staves' top (t 0) in to the hole (t 1): a
    quarter round, (radius, y)."""
    a = t * math.pi / 2
    r = C_HOLE_R + (C_TOP_R - C_HOLE_R) * math.cos(a)
    y = C_TOP + (C_HOLE_Y - C_TOP) * math.sin(a)
    return r, y


def can():
    m = Mesh("can", "barrel")
    h = C_TOP - C_FOOT
    out = [(C_FOOT_R + (C_TOP_R - C_FOOT_R) * i / 6, C_FOOT + h * i / 6, 1.0 - 0.82 * i / 6) for i in range(7)]
    # The shoulder continues the staves smoothly into the hole's lip.
    shoulder = [(r, y, 0.18 - 0.16 * i / 6) for i, (r, y) in ((i, can_shoulder(i / 6)) for i in range(7))]
    lathe(m, [out[:-1] + shoulder])
    neck = [(C_HOLE_R, C_HOLE_Y, 0.02), (C_HOLE_R - 0.005, C_HOLE_Y - 0.004, 0.03),
            (C_HOLE_R - 0.007, C_HOLE_Y - 0.04, 0.1)]
    lathe(m, [neck])
    disc(m, C_HOLE_Y - 0.04, C_HOLE_R - 0.007, up=True, planar=0.4)
    disc(m, C_FOOT, C_FOOT_R, up=False, planar=0.4)
    return m


def can_handle():
    m = Mesh("can_handle", "timber")
    # The feet sink into the shoulder at a third of its way in.
    foot_r, foot_y = can_shoulder(0.62)
    path = arc(foot_r - 0.004, -(foot_y - 0.006))
    # Thicker where it is held, tapering a little to its feet.
    radii = [0.010 + 0.003 * math.sin(math.pi * i / (len(path) - 1)) for i in range(len(path))]
    sweep(m, path, radii, sides=10, rep=0.5)
    return m


# Across the handle, along +z: held in the right hand with the handle
# running from the eye, the spout points ahead and to the left, in view.
SPOUT = [(0.0, -0.30, 0.04), (0.0, -0.27, 0.10), (0.0, -0.22, 0.16), (0.0, -0.165, 0.21),
         (0.0, -0.125, 0.245)]


def spout_path(steps=14):
    """The spout's centre line, a smooth curve through `SPOUT`."""
    pts = []
    n = len(SPOUT) - 1
    for i in range(steps + 1):
        t = i / steps * n
        j = min(int(t), n - 1)
        f = t - j
        p0, p1 = SPOUT[max(j - 1, 0)], SPOUT[j]
        p2, p3 = SPOUT[j + 1], SPOUT[min(j + 2, n)]
        pts.append(tuple(
            0.5 * (2 * p1[k] + (-p0[k] + p2[k]) * f + (2 * p0[k] - 5 * p1[k] + 4 * p2[k] - p3[k]) * f * f
                   + (-p0[k] + 3 * p1[k] - 3 * p2[k] + p3[k]) * f ** 3)
            for k in range(3)))
    return pts


SPOUT_TIP_R = 0.010


def can_spout():
    m = Mesh("can_spout", "plank")
    path = spout_path()
    n = len(path) - 1
    # From inside the body, swelling where it leaves the staves, tapering up.
    radii = [0.022 - (0.022 - SPOUT_TIP_R) * (i / n) ** 0.7 for i in range(n + 1)]
    sweep(m, path, radii, sides=10, rep=0.3)
    return m


def can_rose():
    m = Mesh("can_rose", "iron")
    path = spout_path()
    tip, before = path[-1], path[-2]
    d = [tip[k] - before[k] for k in range(3)]
    ln = math.sqrt(sum(c * c for c in d))
    d = [c / ln for c in d]
    # It flares from the spout's last ring to its face, and is capped.
    steps = 5
    pts = [tuple(tip[k] + d[k] * 0.032 * i / steps for k in range(3)) for i in range(steps + 1)]
    radii = [SPOUT_TIP_R + 0.022 * math.sin(0.5 * math.pi * i / steps) ** 1.5 for i in range(steps + 1)]
    rings = sweep(m, pts, radii, sides=10, rep=0.1)
    face = rings[-1][:-1]
    centre = m.vert(pts[-1], tuple(d), (0.5, 0.5))
    for k in range(len(face)):
        a, b = face[k], face[(k + 1) % len(face)]
        pa, pb = m.pos[a], m.pos[b]
        na = m.vert(pa, tuple(d), (0.5 + (pa[0] - pts[-1][0]) * 12, 0.5 + (pa[1] - pts[-1][1]) * 12))
        nb = m.vert(pb, tuple(d), (0.5 + (pb[0] - pts[-1][0]) * 12, 0.5 + (pb[1] - pts[-1][1]) * 12))
        m.tri(centre, na, nb)
    return m


def can_water():
    m = Mesh("can_water", "still_water")
    disc(m, C_WATER, C_HOLE_R - 0.006)
    return m


def models():
    return [
        bucket(),
        bucket_bail(),
        bucket_water("bucket_water", "still_water"),
        bucket_water("bucket_sea", "sea_water"),
        can(),
        can_handle(),
        can_spout(),
        can_rose(),
        can_water(),
    ]


def main():
    data = glb(models())
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_bytes() != data:
            sys.exit("differs: %s" % OUT)
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(data)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
