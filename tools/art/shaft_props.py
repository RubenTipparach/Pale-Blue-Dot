#!/usr/bin/env python3
"""Bake shaft power's models (`early-power` design 15.3 and 16.2):
assets/models/props/shaft_props.glb and its table shaft_props.ron.

CLAUDE.md, "Models are baked, not built in code": the wooden shaft, its
saddle, the trestle, the gearbox (the tower, its roof, the crown wheel and
a pinion) and the water wheel's frame are made once by this script and
loaded by the game, which only places them and turns the parts that turn
(the shafts, the crown and the pinions) by a transform.

    python3 tools/art/shaft_props.py            # write the files
    python3 tools/art/shaft_props.py --check    # fail if they differ

The gearbox is the layout the owner settled on M20's Shafts tab: a crown
wheel lying flat on an upright axle, and a pinion on a stub axle out
through each side that has a shaft. They are bevel gears whose pitch cones
share their apex at the cell's centre at shaft height, so they touch along
one line: the crown has 36 cogs and a pinion 12, the pinion turns three
times for the crown's once, and each body is set back from its pitch cone
so a cog of one sits in a gap of the other and never in its body. The
`--check` run also proves that: no cog of the crown is inside a pinion's
body or cog at any of seven phases of a turn.

Every mesh is in one of the settlement set's textures, sampled nearest and
laid at the manifest's `repeat_m`. Round bodies are smooth round their
curves and hard only at real creases. A model stands on its foot at the
origin, +y up; a shaft lies along +x with its axis `SHAFT_Y` over its foot,
and a pinion's stub axle runs out along +x. Deterministic: fixed numbers,
sorted JSON keys.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from power_props import glb  # noqa: E402
from wall_props import Mesh, post  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"

# A shaft's axis over the foot of its block, m: it lies in a saddle's notch.
SHAFT_Y = 0.42
SHAFT_R = 0.12
# A cell is 2.833 m across on the gold standard; a shaft spans its cell.
SHAFT_HALF = 1.42

# The bevel pair (see the module's words): cogs, pitch cone half-angles
# from each gear's own axis, the cone distances the cogs run between, and
# how far a body sits back from its pitch cone and a cog stands from it.
CROWN_COGS, PINION_COGS = 36, 12
PINION_HALF = math.atan(PINION_COGS / CROWN_COGS)
CROWN_HALF = math.pi / 2 - PINION_HALF
D0, D1 = 0.50, 0.74
SET_BACK, COG = 0.03, 0.045
# A cog's half-width as a share of its pitch, at its root and at its tip:
# narrower than the gap beside it, so one gear's cog clears the other's.
COG_ROOT, COG_TIP = 0.25, 0.14


def lathe(m, profile, sides, axis="y", at=(0.0, 0.0, 0.0), phase=0.0):
    """A body of revolution through `profile`, (radius, height) pairs
    taken counter-clockwise (out along the bottom, up the outside, in
    along the top), smooth round its axis and creased between segments."""
    rep = m.rep
    for (r0, h0), (r1, h1) in zip(profile, profile[1:]):
        nr, nh = (h1 - h0), -(r1 - r0)
        ln = math.hypot(nr, nh) or 1.0
        nr, nh = nr / ln, nh / ln
        band = []
        for k in range(sides + 1):
            a = phase + 2.0 * math.pi * k / sides
            ca, sa = math.cos(a), math.sin(a)
            row = []
            for r, h in ((r0, h0), (r1, h1)):
                if axis == "y":
                    p = (at[0] + r * ca, at[1] + h, at[2] + r * sa)
                    n = (nr * ca, nh, nr * sa)
                else:
                    p = (at[0] + h, at[1] + r * ca, at[2] + r * sa)
                    n = (nh, nr * ca, nr * sa)
                u = 2.0 * math.pi * max(r0, r1, 0.05) * k / sides / rep
                row.append(m.vert(p, n, (u, -(h + r) / rep)))
            band.append(row)
        for k in range(sides):
            a, b = band[k]
            c, d = band[k + 1]
            m.quad(a, c, d, b)


# A round timber is turned a little about its own length, so no flat of its
# twelve sides faces straight up or straight to the side.
TURNED = math.radians(15)


def along(r, h0, h1, parts=4):
    """A round timber's side from `h0` to `h1` at radius `r`, in `parts`
    lengths: its grain is laid in runs, as its texture repeats."""
    return [(r, h0 + (h1 - h0) * k / parts) for k in range(parts + 1)]


def beam(m, a, b, wide, thick):
    """A sawn timber from `a` to `b`: `wide` across (level) and `thick`
    the other way, its four faces hard-edged and both ends closed."""
    rep = m.rep
    d = [b[k] - a[k] for k in range(3)]
    ln = math.sqrt(sum(c * c for c in d))
    d = [c / ln for c in d]
    ref = (0.0, 1.0, 0.0) if abs(d[1]) < 0.9 else (1.0, 0.0, 0.0)
    s = (d[1] * ref[2] - d[2] * ref[1], d[2] * ref[0] - d[0] * ref[2], d[0] * ref[1] - d[1] * ref[0])
    sl = math.sqrt(sum(c * c for c in s))
    s = [c / sl for c in s]
    t = (s[1] * d[2] - s[2] * d[1], s[2] * d[0] - s[0] * d[2], s[0] * d[1] - s[1] * d[0])
    corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]

    def at(p, cs, ct):
        return tuple(p[k] + s[k] * cs * wide / 2 + t[k] * ct * thick / 2 for k in range(3))

    for i in range(4):
        (s0, t0), (s1, t1) = corners[i], corners[(i + 1) % 4]
        n = tuple(s[k] * (s0 + s1) / 2 + t[k] * (t0 + t1) / 2 for k in range(3))
        run = (wide if t0 == t1 else thick) / rep
        v = [
            m.vert(at(a, s0, t0), n, (0.0, 0.0)),
            m.vert(at(a, s1, t1), n, (run, 0.0)),
            m.vert(at(b, s1, t1), n, (run, ln / rep)),
            m.vert(at(b, s0, t0), n, (0.0, ln / rep)),
        ]
        m.quad(v[0], v[1], v[2], v[3])
    for p, sign in ((a, -1.0), (b, 1.0)):
        n = tuple(c * sign for c in d)
        v = [m.vert(at(p, cs, ct), n, ((cs + 1) * wide / 2 / rep, (ct + 1) * thick / 2 / rep)) for cs, ct in corners]
        m.quad(v[0], v[1], v[2], v[3])


def slab(m, radius, y0, y1, sides=6, phase=0.0):
    """A flat many-sided slab, its rim hard-edged: a boarded deck or lid."""
    rep = m.rep
    pts = [(radius * math.cos(phase + 2 * math.pi * k / sides), radius * math.sin(phase + 2 * math.pi * k / sides)) for k in range(sides)]
    for k in range(sides):
        (ax, az), (bx, bz) = pts[k], pts[(k + 1) % sides]
        n = ((ax + bx) / 2, 0.0, (az + bz) / 2)
        seg = math.hypot(bx - ax, bz - az)
        v = [
            m.vert((ax, y0, az), n, (0.0, -y0 / rep)),
            m.vert((bx, y0, bz), n, (seg / rep, -y0 / rep)),
            m.vert((bx, y1, bz), n, (seg / rep, -y1 / rep)),
            m.vert((ax, y1, az), n, (0.0, -y1 / rep)),
        ]
        m.quad(v[0], v[1], v[2], v[3])
    for y, sign in ((y1, 1.0), (y0, -1.0)):
        ring = [m.vert((x, y, z), (0.0, sign, 0.0), (x / rep, z / rep)) for x, z in pts]
        for k in range(1, sides - 1):
            m.tri(ring[0], ring[k], ring[k + 1])


def shaft():
    """A wooden shaft along x through its cell: one round timber, smooth
    round, its two iron bands lying on its skin."""
    wood = Mesh("wooden_shaft", "timber")
    r = SHAFT_R
    lathe(wood, [(0.0, -SHAFT_HALF)] + along(r, -SHAFT_HALF, SHAFT_HALF) + [(0.0, SHAFT_HALF)], 12, axis="x", phase=TURNED)
    bands = Mesh("wooden_shaft_bands", "iron")
    for x in (-1.05, 1.05):
        lathe(bands, [(r, x - 0.045), (r + 0.012, x - 0.035), (r + 0.012, x + 0.035), (r, x + 0.045)], 12, axis="x", phase=TURNED)
    return [wood, bands]


def upright():
    """An upright shaft through one layer: the same timber stood on end."""
    wood = Mesh("shaft_upright", "timber")
    r = 0.09
    lathe(wood, [(0.0, 0.0)] + along(r, 0.0, 1.0) + [(0.0, 1.0)], 12, phase=TURNED)
    bands = Mesh("shaft_upright_bands", "iron")
    lathe(bands, [(r, 0.455), (r + 0.012, 0.465), (r + 0.012, 0.535), (r, 0.545)], 12, phase=TURNED)
    return [wood, bands]


def saddle():
    """The bearing block a shaft lies in: a timber block with a half-round
    notch at shaft height, its sides leaning in. One piece: the notch is
    cut smooth into the block's top, not a part set on it."""
    m = Mesh("shaft_saddle", "timber")
    rep = m.rep
    half_x = 0.15
    notch_r = SHAFT_R + 0.008
    arc = [(notch_r * math.cos(t), SHAFT_Y + notch_r * math.sin(t)) for t in [-math.pi * k / 10 for k in range(11)]]
    # (z, y) round the block, from the bottom's middle: the ends fan from it.
    profile = [(0.0, 0.0), (0.3, 0.0), (0.22, SHAFT_Y)] + arc + [(-0.22, SHAFT_Y), (-0.3, 0.0)]
    smooth = set(range(3, 3 + len(arc)))
    n = len(profile)

    def normal(i, j):
        (az, ay), (bz, by) = profile[i], profile[j]
        nz, ny = (by - ay), -(bz - az)
        ln = math.hypot(nz, ny) or 1.0
        return (0.0, ny / ln, nz / ln)

    run = 0.0
    for k in range(n):
        j = (k + 1) % n
        (az, ay), (bz, by) = profile[k], profile[j]
        flat = normal(k, j)
        # Round the notch the normals come from the shaft's own centre.
        na = (0.0, SHAFT_Y - ay, -az) if k in smooth and j in smooth else flat
        nb = (0.0, SHAFT_Y - by, -bz) if k in smooth and j in smooth else flat
        seg = math.hypot(bz - az, by - ay)
        v = [
            m.vert((-half_x, ay, az), na, (run / rep, 0.0)),
            m.vert((-half_x, by, bz), nb, ((run + seg) / rep, 0.0)),
            m.vert((half_x, by, bz), nb, ((run + seg) / rep, 2 * half_x / rep)),
            m.vert((half_x, ay, az), na, (run / rep, 2 * half_x / rep)),
        ]
        m.quad(v[0], v[1], v[2], v[3])
        run += seg
    for x, sign in ((half_x, 1.0), (-half_x, -1.0)):
        ring = [m.vert((x, y, z), (sign, 0.0, 0.0), (z / rep, -y / rep)) for z, y in profile]
        for k in range(1, n - 1):
            m.tri(ring[0], ring[k], ring[k + 1])
    return [m]


def trestle():
    """A trestle, one layer tall: a bevelled post between two splayed legs
    under a cap beam, a brace tying each leg to the post. A shaft's saddle
    stands on the beam."""
    m = Mesh("shaft_trestle", "timber")
    post(m, 0.0, 0.0, 0.085, 0.0, 0.87, 0.3)
    for s in (-1.0, 1.0):
        beam(m, (0.0, 0.0, s * 0.52), (0.0, 0.88, s * 0.16), 0.13, 0.11)
        beam(m, (0.0, 0.40, 0.0), (0.0, 0.60, s * 0.27), 0.08, 0.07)
    beam(m, (0.0, 0.93, -0.40), (0.0, 0.93, 0.40), 0.34, 0.14)
    return [m]


def cone(d, half):
    """The point at cone distance `d` on a pitch cone of half-angle `half`,
    as (along the gear's axis from the apex, out from the axis)."""
    return d * math.cos(half), d * math.sin(half)


def crown():
    """The crown wheel, about +y: a dished wooden wheel on its upright
    axle, its cogs standing from a face set back from the pitch cone. The
    apex of its cone is at (0, SHAFT_Y, 0); its cog 0 is centred toward +x.
    """
    body = Mesh("gearbox_crown", "plank")
    # Its face: the root cone, SET_BACK below the pitch cone.
    def face(d):
        a, r = cone(d, CROWN_HALF)
        return r - SET_BACK * math.cos(CROWN_HALF), SHAFT_Y - a - SET_BACK * math.sin(CROWN_HALF)
    (r0, y0), (r1, y1) = face(D0 - 0.03), face(D1 + 0.02)
    lathe(body, [
        (0.0, 0.17), (0.14, 0.17), (0.2, 0.13), (r1, y1 - 0.075), (r1, y1),
        (r0, y0), (0.2, y0 + 0.02), (0.14, 0.36), (0.09, 0.36),
    ], 36)
    axle = Mesh("gearbox_crown_axle", "timber")
    lathe(axle, [(0.09, 0.36), (0.09, 1.0), (0.0, 1.0)], 12)
    cogs = Mesh("gearbox_crown_cogs", "timber")
    for k in range(CROWN_COGS):
        cog(cogs, 2 * math.pi * k / CROWN_COGS, CROWN_COGS, crown_point)
    return [body, axle, cogs]


def crown_point(d, angle, lift):
    """A point of the crown: at cone distance `d`, turned `angle` about +y
    from +x, `lift` off its root face toward the pinion."""
    a, r = cone(d, CROWN_HALF)
    off = lift - SET_BACK
    r += off * math.cos(CROWN_HALF)
    y = SHAFT_Y - a + off * math.sin(CROWN_HALF)
    return (r * math.cos(angle), y, -r * math.sin(angle))


def pinion_point(d, angle, lift):
    """A point of a pinion on +x: at cone distance `d`, turned `angle`
    about +x from straight down, `lift` off its root face."""
    a, r = cone(d, PINION_HALF)
    off = lift - SET_BACK
    r += off * math.cos(PINION_HALF)
    x = a - off * math.sin(PINION_HALF)
    return (x, SHAFT_Y - r * math.cos(angle), -r * math.sin(angle))


def cog(m, centre, count, point):
    """One cog: a wedge standing from the root face, narrower at its tip
    than at its root and narrower than the gap beside it."""
    pitch = 2 * math.pi / count
    rep = m.rep
    root, tip = COG_ROOT * pitch, COG_TIP * pitch
    quads = []
    base = [point(d, centre + s * root, 0.0) for d in (D0, D1) for s in (-1, 1)]
    top = [point(d, centre + s * tip, COG) for d in (D0, D1) for s in (-1, 1)]
    quads.append([top[0], top[1], top[3], top[2]])
    quads.append([base[0], top[0], top[2], base[2]])
    quads.append([base[1], base[3], top[3], top[1]])
    quads.append([base[0], base[1], top[1], top[0]])
    quads.append([base[2], top[2], top[3], base[3]])
    mid = [sum(p[k] for p in base + top) / 8 for k in range(3)]
    for q in quads:
        u = [q[1][k] - q[0][k] for k in range(3)]
        v = [q[3][k] - q[0][k] for k in range(3)]
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        c = [sum(p[k] for p in q) / 4 for k in range(3)]
        if sum(n[k] * (c[k] - mid[k]) for k in range(3)) < 0:
            n = [-x for x in n]
        ids = [m.vert(p, tuple(n), ((p[0] + p[2]) / rep, p[1] / rep)) for p in q]
        m.quad(ids[0], ids[1], ids[2], ids[3])


def pinion():
    """A pinion on its stub axle, along +x from the gearbox's centre: the
    bevel wheel, its cogs, and the axle out to the cell's edge, where the
    shaft takes over. Its cog 0 is centred straight down."""
    body = Mesh("gearbox_pinion", "plank")

    def face(d):
        a, r = cone(d, PINION_HALF)
        return r - SET_BACK * math.cos(PINION_HALF), a + SET_BACK * math.sin(PINION_HALF)
    (r0, x0), (r1, x1) = face(D0 - 0.03), face(D1 + 0.02)
    lathe(body, [(0.0, x0 - 0.02), (r0, x0), (r1, x1), (r1, x1 + 0.07), (SHAFT_R, x1 + 0.12)], 24, axis="x", at=(0.0, SHAFT_Y, 0.0))
    axle = Mesh("gearbox_pinion_axle", "timber")
    lathe(axle, [(SHAFT_R, x1 + 0.12), (SHAFT_R, SHAFT_HALF), (0.0, SHAFT_HALF)], 12, axis="x", at=(0.0, SHAFT_Y, 0.0))
    cogs = Mesh("gearbox_pinion_cogs", "timber")
    for k in range(PINION_COGS):
        cog(cogs, 2 * math.pi * k / PINION_COGS, PINION_COGS, pinion_point)
    return [body, axle, cogs]


def tower():
    """The gearbox's tower: six corner posts on a boarded deck, the
    crown's step bearing on the deck, open on every side."""
    posts = Mesh("gearbox_posts", "timber")
    for k in range(6):
        a = math.radians(30 + 60 * k)
        post(posts, 1.12 * math.cos(a), 1.12 * math.sin(a), 0.075, 0.0, 1.26, 0.3)
    deck = Mesh("gearbox_deck", "boards")
    slab(deck, 1.2, 0.0, 0.07, phase=math.radians(30))
    step = Mesh("gearbox_step", "timber")
    lathe(step, [(0.3, 0.07), (0.24, 0.13), (0.16, 0.17), (0.0, 0.17)], 12)
    return [posts, deck, step]


def roof():
    """The gearbox's lid and shingle cap, left off where an upright shaft
    goes on up through it."""
    lid = Mesh("gearbox_lid", "boards")
    slab(lid, 1.24, 1.26, 1.33, phase=math.radians(30))
    cap = Mesh("gearbox_cap", "shingle")
    lathe(cap, [(1.34, 1.33), (0.8, 1.66), (0.1, 1.92), (0.0, 1.92)], 6, phase=math.radians(30))
    return [lid, cap]


def wheel_frame():
    """The water wheel's frame: an A-frame each side of the wheel on a
    sill, each carrying the axle in a bearing block, tied by a beam over
    the wheel. The wheel hangs between them at x = 1.8 and turns about +x;
    the frame's landward foot is the block's own cell."""
    m = Mesh("water_wheel_frame", "timber")
    top = 0.9
    for x, foot in ((0.72, 0.0), (2.88, -0.9)):
        for s in (-1.0, 1.0):
            beam(m, (x, foot, s * 0.62), (x, top - 0.05, s * 0.1), 0.16, 0.13)
        beam(m, (x, foot + (top - foot) * 0.45, -0.34), (x, foot + (top - foot) * 0.45, 0.34), 0.1, 0.09)
        # The bearing block on the legs' meeting, bevelled into them.
        post(m, x, 0.0, 0.14, top - 0.13, top + 0.02, 0.35)
    for s in (-1.0, 1.0):
        beam(m, (0.5, 0.06, s * 0.62), (1.05, 0.06, s * 0.62), 0.16, 0.12)
    axle = Mesh("water_wheel_axle", "timber")
    lathe(axle, [(0.0, -1.42)] + along(0.1, -1.42, 3.0) + [(0.0, 3.0)], 12, axis="x", phase=TURNED)
    return [m], [axle]


def models():
    frame, axle = wheel_frame()
    return shaft() + upright() + saddle() + trestle() + tower() + roof() + crown() + pinion() + frame + axle


# Which part each mesh is drawn as: the game places every mesh of a part
# under one transform, and turns the parts that turn.
PART = {
    "shaft": ["wooden_shaft", "wooden_shaft_bands"],
    "shaft_upright": ["shaft_upright", "shaft_upright_bands"],
    "shaft_saddle": ["shaft_saddle"],
    "shaft_trestle": ["shaft_trestle"],
    "gearbox": ["gearbox_posts", "gearbox_deck", "gearbox_step"],
    "gearbox_roof": ["gearbox_lid", "gearbox_cap"],
    "gearbox_crown": ["gearbox_crown", "gearbox_crown_axle", "gearbox_crown_cogs"],
    "gearbox_pinion": ["gearbox_pinion", "gearbox_pinion_axle", "gearbox_pinion_cogs"],
    "water_wheel": ["water_wheel_frame"],
    "water_wheel_axle": ["water_wheel_axle"],
}


def table(meshes):
    part = {m: b for b, ms in PART.items() for m in ms}
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", height_m: %.3f),\n'
        % (m.name, part[m.name], m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// Shaft power's baked models (tools/art/shaft_props.py): each mesh's\n"
        "// name in shaft_props.glb, the part it is drawn as, its settlement\n"
        "// texture and its height as baked, metres. Written by the script; do\n"
        "// not edit.\n"
        "[\n" + rows + "]\n"
    )


def meshing():
    """Whether the crown's and a pinion's cogs ever pass through each
    other or the other's body: at seven phases of a cog's pass, every
    crown cog's corners against a pinion on +x. Returns the least distance
    a crown cog's corner keeps from the pinion's root face where it is
    inside the pinion's reach, and whether any corner is inside a cog."""
    pitch_c = 2 * math.pi / CROWN_COGS
    pitch_p = 2 * math.pi / PINION_COGS
    worst, inside = 1e9, 0
    for step in range(7):
        turn = pitch_c * step / 7
        # The pinion turns three times as fast, half a pitch out of step:
        # a gap of its own where the crown has a cog.
        spin = 3 * turn + pitch_p / 2
        for k in range(CROWN_COGS):
            centre = 2 * math.pi * k / CROWN_COGS + turn
            for d in (D0, (D0 + D1) / 2, D1):
                for s in (-COG_TIP, 0.0, COG_TIP):
                    for lift in (COG * 0.5, COG):
                        x, y, z = crown_point(d, centre + s * pitch_c, lift)
                        # In the pinion's own terms: along +x, out from it.
                        rho = math.hypot(y - SHAFT_Y, z)
                        dist = math.hypot(x, rho)
                        if not (D0 - 0.02 <= dist <= D1 + 0.02):
                            continue
                        # Its height over the pinion's root cone.
                        over = dist * math.sin(math.atan2(rho, x) - PINION_HALF) + SET_BACK
                        if over > COG + 0.004:
                            continue
                        worst = min(worst, over)
                        # Where round the pinion it is, from straight down.
                        ang = (math.atan2(-z, -(y - SHAFT_Y)) - spin) % pitch_p
                        off = min(ang, pitch_p - ang)
                        half = (COG_ROOT + (COG_TIP - COG_ROOT) * max(0.0, min(1.0, over / COG))) * pitch_p
                        if off < half:
                            inside += 1
    return worst, inside


def main():
    meshes = models()
    files = {OUT / "shaft_props.glb": glb(meshes), OUT / "shaft_props.ron": table(meshes).encode()}
    worst, inside = meshing()
    print("cogs: least height over the pinion's root face %.4f m, corners inside a cog: %d" % (worst, inside))
    if worst < 0.0 or inside:
        sys.exit("the gears pass through each other")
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
