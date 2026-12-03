#!/usr/bin/env python3
"""Bake the shipyard's props (`vehicle-yards` design 11.1):
assets/models/props/shipyard_props.glb and its table shipyard_props.ron.

CLAUDE.md, "Models are baked, not built in code": the caisson gate, the
keel blocks, the pump house, the yard office, the gantry crane and the
coping lamps are made once by this script and loaded by the game, which
only places them and moves the crane's trolley and hook by transforms.

    python3 tools/art/shipyard_props.py            # write the files
    python3 tools/art/shipyard_props.py --check    # fail if they differ

Each prop is a root node named by its id (`caisson_gate`, `keel_block`,
`pump_house`, `yard_office`, `gantry_crane`, `coping_lamp`), standing on
its foot at the origin, +y up and +z its front. Under it hang its meshes,
one node each, one material each: a settlement texture sampled nearest
and laid at the manifest's `repeat_m`, so its texels match the walls
beside it, or a texture mapped once over a face (a door, a window, an
end grain). Every prop's first mesh is named by the prop's id.

The gantry crane's moving parts are their own nodes under `gantry_crane`:
`gantry_trolley` (riding the girders' rails, moved along x) and
`gantry_hook` (moved up and down), and `gantry_rope` under the trolley, a
rope one metre long hanging from the drum that the game scales in y to
reach the hook. The crane's origin is between its legs at rail height.

Windows and the lamp's glass are their own meshes whose material carries
an emissive map (`yard_window_glow`, `lantern_glass_glow`) at factor 0:
the game raises it at night. Their rows in the table name the glow.

Detail (boards, grain, end checks, the tide line, rope turns, the sign's
anchor) is the texture's, never a modelled box. Round and bowed bodies
are smooth across their curves and hard only at real creases (a board's
edge, a beam's chamfer, a roof's ridge). Deterministic: fixed numbers,
sorted JSON keys.
"""

import json
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import Mesh, cap, post, repeat_m, round_body  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"

# The dock's numbers (assets/config/blueprints.ron's shipyard row,
# pbd_core::building::cut_yard): the gate is 12.8 m across and as tall as
# `basin_layers + coping_layers`, the sea 7 m over its foot; the crane's
# rails run on the coping's long rows, 6 hex rows of 2.453 m apart.
GATE_W = 12.8
GATE_H = 8.0
SEA_Y = 7.0
SPAN = 14.72

# --- vector helpers ---------------------------------------------------------


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def length(a):
    return math.sqrt(dot(a, a))


def unit(a):
    ln = length(a)
    return mul(a, 1.0 / ln) if ln > 1e-12 else (0.0, 0.0, 0.0)


def lerp(a, b, t):
    return add(a, mul(sub(b, a), t))


# --- builders ---------------------------------------------------------------


class Part:
    """A node: its meshes, its child nodes, where it sits in its parent."""

    def __init__(self, name, meshes=None, children=None, at=(0.0, 0.0, 0.0), scale=None):
        self.name = name
        self.meshes = meshes or []
        self.children = children or []
        self.at = at
        self.scale = scale


def M(name, texture, glow=None):
    m = Mesh(name, texture)
    m.glow = glow
    return m


def grid(m, P, UV, N=None, wrap=False, smooth_i=True, smooth_k=True, hard_i=(), hard_k=(), outward=None):
    """A surface through rows P[i][k] (i along, k across), each quad its
    own four corners. Normals are `N` where given, else smoothed over the
    quads that share a corner unless a crease (`hard_i` rows, `hard_k`
    columns, or every row or column when not smooth) parts them. `wrap`:
    the last column is the first again. `outward`: a point the surface
    faces away from, to settle which side is out."""
    ni, nk = len(P), len(P[0])
    F = []
    for i in range(ni - 1):
        row = []
        for k in range(nk - 1):
            a = sub(P[i + 1][k + 1], P[i][k])
            b = sub(P[i][k + 1], P[i + 1][k])
            row.append(unit(cross(a, b)))
        F.append(row)
    if outward is not None:
        score = 0.0
        for i in range(ni - 1):
            for k in range(nk - 1):
                c = mul(add(add(P[i][k], P[i + 1][k + 1]), add(P[i][k + 1], P[i + 1][k])), 0.25)
                score += dot(F[i][k], sub(c, outward(c) if callable(outward) else outward))
        if score < 0:
            F = [[mul(f, -1.0) for f in row] for row in F]
    cols = nk - 1

    def vn(qi, qk, ci, ck):
        acc = (0.0, 0.0, 0.0)
        for qi2 in (ci - 1, ci):
            if not 0 <= qi2 < ni - 1:
                continue
            if qi2 != qi and (not smooth_i or ci in hard_i):
                continue
            for qk2 in (ck - 1, ck):
                kk = qk2 % cols if wrap else qk2
                if not 0 <= kk < cols:
                    continue
                if kk != qk:
                    col = ck % cols if wrap else ck
                    if not smooth_k or col in hard_k:
                        continue
                acc = add(acc, F[qi2][kk])
        n = unit(acc)
        return n if length(n) > 0 else F[qi][qk]

    for i in range(ni - 1):
        for k in range(nk - 1):
            if length(F[i][k]) == 0:
                continue
            vs = []
            for ci, ck in ((i, k), (i, k + 1), (i + 1, k + 1), (i + 1, k)):
                n = N[ci][ck] if N is not None else vn(i, k, ci, ck)
                vs.append(m.vert(P[ci][ck], n, UV[ci][ck]))
            m.quad(*vs)


def frames(path, up, closed=False):
    """Tangent, side and up at each point of a path, the up carried along
    it (projected off each new tangent)."""
    n = len(path)
    T = []
    for i in range(n):
        if closed:
            a, b = path[(i - 1) % n], path[(i + 1) % n]
        else:
            a, b = path[max(i - 1, 0)], path[min(i + 1, n - 1)]
        T.append(unit(sub(b, a)))
    out = []
    u = up
    for i in range(n):
        u = sub(u, mul(T[i], dot(u, T[i])))
        if length(u) < 1e-6:
            u = (1.0, 0.0, 0.0) if abs(T[i][0]) < 0.9 else (0.0, 0.0, 1.0)
            u = sub(u, mul(T[i], dot(u, T[i])))
        u = unit(u)
        out.append((T[i], unit(cross(u, T[i])), u))
    return out


def sweep(m, section, path, up=(0.0, 1.0, 0.0), scales=None, closed_path=False, hard_k="all",
          hard_i=(), smooth_i=True, caps=None, along="v", u_rep=None, v_rep=None, cap_once=None):
    """A closed `section` (x across, y up, counter-clockwise) swept along
    `path`, scaled per point by `scales` ((sx, sy) or one number). Corners
    of the section listed in `hard_k` (or all) are creases; path points in
    `hard_i` are too. Its ends are capped into `caps` (a mesh, or None for
    open ends), mapped once over the section when that mesh's texture is
    mapped once. `along`: the texture's v (or u) runs down the path."""
    rep_u = u_rep or m.rep
    rep_v = v_rep or m.rep
    fr = frames(path, up, closed_path)
    n = len(path)
    if scales is None:
        scales = [1.0] * n
    scales = [(s, s) if isinstance(s, (int, float)) else s for s in scales]
    pts = list(range(len(section) + 1))
    rows = []
    for i in range(n + (1 if closed_path else 0)):
        j = i % n
        T, X, Y = fr[j]
        sx, sy = scales[j]
        rows.append([add(path[j], add(mul(X, section[k % len(section)][0] * sx), mul(Y, section[k % len(section)][1] * sy))) for k in pts])
    # Lengths for the texture.
    run = [0.0]
    for i in range(1, len(rows)):
        run.append(run[-1] + length(sub(path[i % n], path[(i - 1) % n])))
    around = [0.0]
    for k in range(1, len(pts)):
        a, b = section[(k - 1) % len(section)], section[k % len(section)]
        around.append(around[-1] + math.hypot(b[0] - a[0], b[1] - a[1]) * max(scales[0]))
    UV = []
    for i in range(len(rows)):
        if along == "v":
            UV.append([(around[k] / rep_u, -run[i] / rep_v) for k in pts])
        else:
            UV.append([(run[i] / rep_u, -around[k] / rep_v) for k in pts])
    hk = set(range(len(section))) if hard_k == "all" else set(hard_k)
    hi = set(range(n)) if hard_i == "all" else set(hard_i)
    centres = path

    def out_from(c):
        # The nearest path point: the section faces away from it.
        return min(centres, key=lambda p: dot(sub(p, c), sub(p, c)))

    grid(m, rows, UV, wrap=True, hard_k=hk, hard_i=hi, smooth_i=smooth_i, outward=out_from)
    if caps is not None and not closed_path:
        for end, sign in ((0, -1.0), (n - 1, 1.0)):
            T, X, Y = fr[end]
            nrm = mul(T, sign)
            sx, sy = scales[end]
            ring = [add(path[end], add(mul(X, x * sx), mul(Y, y * sy))) for x, y in section]
            xs = [x for x, _ in section]
            ys = [y for _, y in section]
            once = cap_once if cap_once is not None else repeat_m(caps.texture) <= 0 or caps.texture in ONCE
            vs = []
            for (x, y), p in zip(section, ring):
                if once:
                    uv = ((x - min(xs)) / (max(xs) - min(xs)), (max(ys) - y) / (max(ys) - min(ys)))
                else:
                    uv = (x * sx / caps.rep, -y * sy / caps.rep)
                vs.append(caps.vert(p, nrm, uv))
            cx = sum(p[0] for p in ring) / len(ring)
            cy = sum(p[1] for p in ring) / len(ring)
            cz = sum(p[2] for p in ring) / len(ring)
            mx = sum(x for x, _ in section) / len(section)
            my = sum(y for _, y in section) / len(section)
            if once:
                cuv = ((mx - min(xs)) / (max(xs) - min(xs)), (max(ys) - my) / (max(ys) - min(ys)))
            else:
                cuv = (mx * sx / caps.rep, -my * sy / caps.rep)
            centre = caps.vert((cx, cy, cz), nrm, cuv)
            for k in range(len(vs)):
                caps.tri(centre, vs[k], vs[(k + 1) % len(vs)])


# Textures mapped once over a face whatever their manifest says.
ONCE = {"oak_end", "door", "yard_window", "lantern_glass", "yard_sign"}


def chamfer_rect(w, h, b):
    """A w by h rectangle with its corners chamfered by b, counter-clockwise
    about its middle."""
    x, y = w / 2, h / 2
    return [(x, -y + b), (x, y - b), (x - b, y), (-x + b, y), (-x, y - b), (-x, -y + b), (-x + b, -y), (x - b, -y)]


def round_rect(w, h, r, seg=3):
    x, y = w / 2 - r, h / 2 - r
    out = []
    for cx, cy, a0 in ((x, -y, -90), (x, y, 0), (-x, y, 90), (-x, -y, 180)):
        for s in range(seg + 1):
            a = math.radians(a0 + 90 * s / seg)
            out.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return out


def circle(r, n):
    return [(r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n)) for k in range(n)]


def beam(m, p0, p1, w, h, b=0.03, up=(0.0, 1.0, 0.0), ends=None, along="v"):
    """A squared timber from p0 to p1, w across and h deep, every edge
    chamfered by b (its ends too), its grain down its length, its end
    grain in `ends`."""
    d = unit(sub(p1, p0))
    ln = length(sub(p1, p0))
    b2 = min(b, ln / 4)
    path = [p0, add(p0, mul(d, b2)), sub(p1, mul(d, b2)), p1]
    sx, sy = (w - 2 * b2) / w, (h - 2 * b2) / h
    sweep(m, chamfer_rect(w, h, b), path, up=up, scales=[(sx, sy), 1.0, 1.0, (sx, sy)], hard_i="all",
          caps=ends if ends is not None else m, along=along)


def rod(m, p0, p1, r, sides=8, caps=True):
    """A round bar from p0 to p1, smooth round."""
    up = (0.0, 1.0, 0.0) if abs(unit(sub(p1, p0))[1]) < 0.9 else (1.0, 0.0, 0.0)
    sweep(m, circle(r, sides), [p0, p1], up=up, hard_k=(), hard_i=(), caps=m if caps else None)


def band(m, p0, p1, w, h, b, proud, up=(0.0, 1.0, 0.0)):
    """An iron strap wrapped round a squared timber: the timber's section
    a little larger, its edges chamfered, over a short run."""
    beam(m, p0, p1, w + 2 * proud, h + 2 * proud, b + proud * 0.5, up=up)


def quad(m, a, b, c, d, uv=None, n=None):
    """One flat face a-b-c-d, its normal `n` or from its corners."""
    if n is None:
        n = unit(cross(sub(b, a), sub(d, a)))
    uv = uv or ((0, 1), (1, 1), (1, 0), (0, 0))
    v = [m.vert(p, n, t) for p, t in zip((a, b, c, d), uv)]
    m.quad(*v)


def poly(m, pts, n, uv_of):
    """A flat convex face, fanned from its first corner."""
    v = [m.vert(p, n, uv_of(p)) for p in pts]
    for k in range(1, len(v) - 1):
        m.tri(v[0], v[k], v[k + 1])


def wall(m, o, ux, w, y0, y1, n, holes=(), u0=0.0):
    """A flat wall face from `o` along `ux` for `w`, from y0 to y1, facing
    `n`, cut by rectangular `holes` (u0, u1, y0, y1): the face is split on
    every hole's edges and the cells inside a hole left out. Its texture
    is laid in metres: u along the wall, v down from the top."""
    us = sorted({0.0, w, *[h[0] for h in holes], *[h[1] for h in holes]})
    ys = sorted({y0, y1, *[h[2] for h in holes], *[h[3] for h in holes]})
    us = [u for u in us if 0.0 <= u <= w]
    ys = [y for y in ys if y0 <= y <= y1]
    rep = m.rep
    for a, b in zip(us, us[1:]):
        for c, d in zip(ys, ys[1:]):
            mu, my = (a + b) / 2, (c + d) / 2
            if any(h[0] <= mu <= h[1] and h[2] <= my <= h[3] for h in holes):
                continue
            pts = [add(o, add(mul(ux, uu), (0.0, yy, 0.0))) for uu, yy in ((a, c), (b, c), (b, d), (a, d))]
            uvs = [((u0 + uu) / rep, -yy / rep) for uu, yy in ((a, c), (b, c), (b, d), (a, d))]
            v = [m.vert(p, n, t) for p, t in zip(pts, uvs)]
            m.quad(*v)


def reveal(m, o, ux, n, hole, depth, u0=0.0, sill=True):
    """The jambs, head and sill of a hole in a wall, `depth` deep into it."""
    a, b, c, d = hole
    inn = mul(n, -depth)
    rep = m.rep

    def P(u, y, k):
        return add(add(o, add(mul(ux, u), (0.0, y, 0.0))), inn if k else (0.0, 0.0, 0.0))

    faces = [
        ((a, c), (a, d), unit(ux)),
        ((b, d), (b, c), mul(unit(ux), -1.0)),
        ((a, d), (b, d), (0.0, -1.0, 0.0)),
    ]
    if sill:
        faces.append(((b, c), (a, c), (0.0, 1.0, 0.0)))
    for (u1, y1), (u2, y2), nn in faces:
        pts = [P(u1, y1, 0), P(u2, y2, 0), P(u2, y2, 1), P(u1, y1, 1)]
        uvs = [((u0 + u1) / rep, -y1 / rep), ((u0 + u2) / rep, -y2 / rep),
               ((u0 + u2) / rep, -(y2 + depth) / rep), ((u0 + u1) / rep, -(y1 + depth) / rep)]
        v = [m.vert(p, nn, t) for p, t in zip(pts, uvs)]
        m.quad(*v)


def pane(m, o, ux, n, hole, inset, flip=False):
    """A window's glass (or a door's leaf) across a hole, `inset` into the
    wall, its texture mapped once."""
    a, b, c, d = hole
    sh = mul(n, -inset)
    pts = [add(add(o, add(mul(ux, u), (0.0, y, 0.0))), sh) for u, y in ((a, c), (b, c), (b, d), (a, d))]
    uv = [(0, 1), (1, 1), (1, 0), (0, 0)]
    v = [m.vert(p, n, t) for p, t in zip(pts, uv)]
    m.quad(*v)


def slab_roof(top, under, edges, ridge_a, ridge_b, eave_a, eave_b, thick):
    """One plane of a pitched roof: its top in shingle, its soffit and its
    edges in boards, from the ridge line ridge_a-ridge_b down to the eave
    line eave_a-eave_b (both on the roof's underside), `thick` thick.
    Shingle courses run along the eave, counted down from the ridge."""
    down = unit(sub(eave_a, ridge_a))
    along = unit(sub(ridge_b, ridge_a))
    n = unit(cross(along, down))
    if n[1] < 0:
        n = mul(n, -1.0)
    lift = mul(n, thick)
    ra, rb, ea, eb = ridge_a, ridge_b, eave_a, eave_b
    ta, tb, tea, teb = add(ra, lift), add(rb, lift), add(ea, lift), add(eb, lift)
    w = length(sub(rb, ra))
    s = length(sub(ea, ra))
    rep = top.rep
    v = [top.vert(p, n, uv) for p, uv in ((ta, (0, 0)), (tb, (w / rep, 0)), (teb, (w / rep, s / rep)), (tea, (0, s / rep)))]
    top.quad(*v)
    rep = under.rep
    nn = mul(n, -1.0)
    v = [under.vert(p, nn, uv) for p, uv in ((ra, (0, 0)), (rb, (w / rep, 0)), (eb, (w / rep, s / rep)), (ea, (0, s / rep)))]
    under.quad(*v)
    rep = edges.rep
    # The eave's fascia and the two verges (barge boards).
    for p, q, pt, qt in ((ea, eb, tea, teb), (ra, ea, ta, tea), (eb, rb, teb, tb)):
        en = unit(cross(sub(q, p), sub(pt, p)))
        mid = mul(add(p, q), 0.5)
        centre = mul(add(add(ra, rb), add(ea, eb)), 0.25)
        if dot(en, sub(mid, centre)) < 0:
            en = mul(en, -1.0)
        L = length(sub(q, p))
        v = [edges.vert(x, en, uv) for x, uv in ((p, (0, thick / rep)), (q, (L / rep, thick / rep)), (qt, (L / rep, 0)), (pt, (0, 0)))]
        edges.quad(*v)


def wheel(m, centre, axis, R, tube, spokes, hub_r, hub_w, sides=20):
    """A spoked iron hand wheel: a round rim, a hub, spokes between."""
    a = unit(axis)
    ref = (0.0, 1.0, 0.0) if abs(a[1]) < 0.9 else (1.0, 0.0, 0.0)
    e1 = unit(cross(a, ref))
    e2 = unit(cross(a, e1))
    ring = [add(centre, add(mul(e1, R * math.cos(2 * math.pi * k / sides)), mul(e2, R * math.sin(2 * math.pi * k / sides)))) for k in range(sides)]
    sweep(m, circle(tube, 8), ring, up=a, closed_path=True, hard_k=(), caps=None)
    rod(m, sub(centre, mul(a, hub_w / 2)), add(centre, mul(a, hub_w / 2)), hub_r, 10)
    for s in range(spokes):
        t = 2 * math.pi * (s + 0.5) / spokes
        d = add(mul(e1, math.cos(t)), mul(e2, math.sin(t)))
        rod(m, add(centre, mul(d, hub_r * 0.8)), add(centre, mul(d, R)), tube * 0.7, 6, caps=False)


# --- the caisson gate -------------------------------------------------------

BODY_X = GATE_W / 2 - 0.45
BOW = 0.35


def zc(x):
    t = max(-1.0, min(1.0, x / BODY_X))
    return -BOW * (1.0 - t * t)


def dzc(x):
    if abs(x) > BODY_X:
        return 0.0
    return BOW * 2.0 * x / (BODY_X * BODY_X)


def half_t(y):
    """The caisson's half thickness: broad at its foot on the sill, drawn
    in to its walkway."""
    s = 1.0 - min(max(y / GATE_H, 0.0), 1.0)
    return 0.5 + 0.35 * s * s


def dhalf_t(y):
    s = 1.0 - min(max(y / GATE_H, 0.0), 1.0)
    return -0.7 * s / GATE_H


def gate_face(m, side, x0, x1, y0, y1, nx, ny, v_of, off=0.0):
    """One face (side +1 the basin's, -1 the sea's) of the caisson's body
    between x0..x1 and y0..y1, `off` proud of it, normals from the shape
    itself so the bands of different textures meet smooth."""
    P, N, UV = [], [], []
    for j in range(ny + 1):
        y = y0 + (y1 - y0) * j / ny
        prow, nrow, uvrow = [], [], []
        for i in range(nx + 1):
            x = x0 + (x1 - x0) * i / nx
            n = unit((-dzc(x) * side, -dhalf_t(y), 1.0)) if side > 0 else unit((dzc(x), -dhalf_t(y), -1.0))
            p = (x, y, zc(x) + side * half_t(y))
            p = add(p, mul(n, off))
            prow.append(p)
            nrow.append(n)
            uvrow.append(((x * side) / m.rep, v_of(y)))
        P.append(prow)
        N.append(nrow)
        UV.append(uvrow)
    grid(m, P, UV, N=N)


def raised_plate(m, side, x0, x1, y0, y1, proud, bev, nx=4, ny=4):
    """An iron plate fitted to the caisson's face: its rim bevelled down
    into the boards, its face following the bow."""
    xs = [x0, x0 + bev] + [x0 + bev + (x1 - x0 - 2 * bev) * i / nx for i in range(1, nx)] + [x1 - bev, x1]
    ys = [y0, y0 + bev] + [y0 + bev + (y1 - y0 - 2 * bev) * j / ny for j in range(1, ny)] + [y1 - bev, y1]
    P, UV = [], []
    for j, y in enumerate(ys):
        row, uvr = [], []
        for i, x in enumerate(xs):
            rim = i in (0, len(xs) - 1) or j in (0, len(ys) - 1)
            n = unit((-dzc(x) * side, -dhalf_t(y), 1.0)) if side > 0 else unit((dzc(x), -dhalf_t(y), -1.0))
            p = add((x, y, zc(x) + side * half_t(y)), mul(n, 0.0 if rim else proud))
            row.append(p)
            uvr.append((x * side / m.rep, -y / m.rep))
        P.append(row)
        UV.append(uvr)
    hard = {1, len(xs) - 2}
    hardy = {1, len(ys) - 2}
    grid(m, P, UV, hard_k=hard, hard_i=hardy, outward=lambda c: (c[0], c[1], zc(c[0])))


def caisson_gate():
    boards = M("caisson_gate", "boards_weathered")
    wet = M("caisson_gate_wet", "caisson_wet")
    tide = M("caisson_gate_tide", "caisson_tide")
    heel = M("caisson_gate_heel", "timber_weathered")
    iron = M("caisson_gate_iron", "iron")
    deck = M("caisson_gate_deck", "plank_weathered")
    rail = M("caisson_gate_rail", "timber_weathered")
    tide_lo, tide_hi = SEA_Y - 0.5, SEA_Y + 0.5
    deck_lo = GATE_H - 0.12
    nx = 26
    for side in (1, -1):
        gate_face(wet, side, -BODY_X, BODY_X, 0.0, tide_lo, nx, 10, lambda y: -y / 2.0)
        gate_face(tide, side, -BODY_X, BODY_X, tide_lo, tide_hi, nx, 2, lambda y: (tide_hi - y) / 1.0)
        gate_face(boards, side, -BODY_X, BODY_X, tide_hi, deck_lo, nx, 1, lambda y: -y / 2.0)
        # Iron straps round the body, fitted to its bow and tucked into
        # the heel posts at its ends.
        for yb in (0.9, 2.5, 4.1, 5.7):
            P, UV = [], []
            prof = [(0.0, -0.12), (0.05, -0.09), (0.05, 0.09), (0.0, 0.12)]
            for i in range(nx + 1):
                x = -BODY_X + 2 * BODY_X * i / nx
                row, uvr = [], []
                for k, (o, dy) in enumerate(prof):
                    y = yb + dy
                    n = unit((-dzc(x) * side, -dhalf_t(y), 1.0)) if side > 0 else unit((dzc(x), -dhalf_t(y), -1.0))
                    row.append(add((x, y, zc(x) + side * half_t(y)), mul(n, o)))
                    uvr.append((x / iron.rep, -y / iron.rep))
                P.append(row)
                UV.append(uvr)
            grid(iron, P, UV, hard_k={1, 2}, outward=lambda c: (c[0], c[1], zc(c[0])))
        # The sluices' doors at the culverts' mouths.
        for xs in (-3.75, 3.75):
            raised_plate(iron, side, xs - 0.6, xs + 0.6, 0.45, 1.65, 0.05, 0.05)
    # The heel posts the gate turns against the dock's quoins.
    for sgn in (-1.0, 1.0):
        x = sgn * BODY_X
        rings = [(y, half_t(y) + 0.06) for y in (0.0, 2.0, 4.0, 6.0, deck_lo)]
        round_body(heel, rings, 14, x=x, z=zc(x))
    # The walkway: planks laid along the gate on its top, their edges eased.
    path = [(x, GATE_H - 0.06, zc(x)) for x in [-GATE_W / 2 + GATE_W * i / 24 for i in range(25)]]
    sweep(deck, chamfer_rect(2 * (half_t(deck_lo) + 0.12), 0.12, 0.03), path, hard_k="all", hard_i=(),
          caps=deck, along="u")
    # Its rails: bevelled posts, a round top rail and a mid rail each side.
    for side in (1, -1):
        off = side * (half_t(deck_lo) + 0.02)
        for k in range(9):
            x = -6.0 + 1.5 * k
            post(rail, x, zc(x) + off, 0.055, GATE_H, GATE_H + 1.02, 0.3)
        for y, w, h in ((GATE_H + 1.0, 0.11, 0.08), (GATE_H + 0.52, 0.07, 0.06)):
            path = [(x, y, zc(x) + off) for x in [-6.05 + 12.1 * i / 24 for i in range(25)]]
            sweep(rail, round_rect(w, h, min(w, h) * 0.45, 2), path, hard_k=(), caps=rail)
    # The sluice wheels on their headstocks, beside the basin's rail.
    for xs in (-3.75, 3.75):
        z0 = zc(xs) + half_t(deck_lo) - 0.2
        round_body(iron, [(GATE_H, 0.15), (GATE_H + 0.06, 0.14), (GATE_H + 0.1, 0.09), (GATE_H + 0.62, 0.065),
                          (GATE_H + 0.7, 0.1), (GATE_H + 0.86, 0.1), (GATE_H + 0.9, 0.06)], 12, x=xs, z=z0)
        cap(iron, GATE_H + 0.9, 0.06, 12, up=True, x=xs, z=z0)
        hub = (xs, GATE_H + 0.78, z0 - 0.16)
        rod(iron, (xs, GATE_H + 0.78, z0 - 0.08), hub, 0.025, 8)
        wheel(iron, hub, (0.0, 0.0, 1.0), 0.3, 0.022, 5, 0.045, 0.07)
    return Part("caisson_gate", [boards, wet, tide, heel, iron, deck, rail])


# --- keel blocks ------------------------------------------------------------


def keel_block():
    oak = M("keel_block", "timber")
    ends = M("keel_block_ends", "oak_end")
    cap_m = M("keel_block_cap", "plank")
    jit = [(0.012, -0.01, 0.02), (-0.015, 0.008, -0.03), (0.006, 0.014, 0.0), (-0.01, -0.006, 0.025),
           (0.014, 0.0, -0.015), (-0.004, 0.012, 0.01), (0.0, -0.012, -0.02)]
    j = 0
    # Courses: (y0, y1, along x?, offsets across, length, width)
    courses = [
        (0.0, 0.28, True, (-0.19, 0.19), 1.72, 0.34),
        (0.28, 0.56, False, (-0.56, 0.0, 0.56), 1.2, 0.3),
        (0.56, 0.84, True, (-0.18, 0.18), 1.52, 0.32),
    ]
    for y0, y1, along_x, offs, ln, w in courses:
        for o in offs:
            dx, dz, dl = jit[j % len(jit)]
            j += 1
            L = ln / 2 + dl
            if along_x:
                p0, p1 = (-L + dx, (y0 + y1) / 2, o + dz), (L + dx, (y0 + y1) / 2, o + dz)
            else:
                p0, p1 = (o + dx, (y0 + y1) / 2, -L + dz), (o + dx, (y0 + y1) / 2, L + dz)
            beam(oak, p0, p1, w, y1 - y0 - 0.004, 0.028, ends=ends)
    # Folding wedges on top: two tapered hardwood wedges laid tip to tail, so
    # driving them together lifts the keel.
    y0 = 0.84
    for lo, hi, x0, x1, top0, top1, bot0, bot1 in (
        (True, False, -0.66, 0.56, 0.98, 0.86, y0, y0),
        (False, True, -0.56, 0.66, 1.02, 1.02, 0.98 - 0.012, 0.86 - 0.012),
    ):
        hw = 0.15
        a0, a1 = x0, x1

        def at(x, top):
            t = (x - a0) / (a1 - a0)
            return (top0 + (top1 - top0) * t) if top else (bot0 + (bot1 - bot0) * t)

        c = {}
        for xi in (a0, a1):
            for zi in (-hw, hw):
                c[(xi, zi, 0)] = (xi, at(xi, False), zi)
                c[(xi, zi, 1)] = (xi, at(xi, True), zi)
        # The wedges are a paler, harder wood than the courses, so the
        # pair reads as driven in, not as a broken course.
        wrep = cap_m.rep

        def face(ps, uvs, mesh):
            n = unit(cross(sub(ps[1], ps[0]), sub(ps[3], ps[0])))
            cen = (0.0, 0.93, 0.0)
            mid = mul(add(add(ps[0], ps[1]), add(ps[2], ps[3])), 0.25)
            if dot(n, sub(mid, cen)) < 0:
                n = mul(n, -1.0)
            v = [mesh.vert(p, n, t) for p, t in zip(ps, uvs)]
            mesh.quad(*v)

        for zi in (-hw, hw):  # the side grain, running along the wedge
            ps = [c[(a0, zi, 0)], c[(a1, zi, 0)], c[(a1, zi, 1)], c[(a0, zi, 1)]]
            face(ps, [(p[0] / wrep, -p[1] / wrep) for p in ps], cap_m)
        for top in (0, 1):
            ps = [c[(a0, -hw, top)], c[(a1, -hw, top)], c[(a1, hw, top)], c[(a0, hw, top)]]
            face(ps, [(p[0] / wrep, -p[2] / wrep) for p in ps], cap_m)
        for xi in (a0, a1):  # the ends
            ps = [c[(xi, -hw, 0)], c[(xi, hw, 0)], c[(xi, hw, 1)], c[(xi, -hw, 1)]]
            h = ps[3][1] - ps[0][1]
            if h > 0.01:
                face(ps, [(0, 1), (1, 1), (1, 1 - h / 0.3), (0, 1 - h / 0.3)], ends)
    # The softwood cap the keel beds on, its top eased.
    beam(cap_m, (-0.42, 1.06, 0.0), (0.42, 1.06, 0.0), 0.36, 0.08, 0.02, ends=ends, along="u")
    return Part("keel_block", [oak, ends, cap_m])


# --- the pump house ---------------------------------------------------------


def pump_house():
    stone = M("pump_house", "fieldstone")
    dressed = M("pump_house_dressed", "stone")
    roof = M("pump_house_roof", "shingle_weathered")
    under = M("pump_house_soffit", "plank_weathered")
    brick = M("pump_house_chimney", "brick")
    iron = M("pump_house_iron", "iron")
    beam_m = M("pump_house_beam", "timber")
    ends = M("pump_house_beam_ends", "oak_end")
    door = M("pump_house_door", "door")
    glass = M("pump_house_windows", "yard_window", glow="yard_window_glow")
    floor = M("pump_house_floor", "flag")
    X0, X1, Z0, Z1 = -1.05, 1.05, -1.25, 1.05
    EAVE, RIDGE, T = 3.0, 4.1, 0.3
    # Each wall: origin, along, length, outward normal, holes.
    door_h = (0.95, 1.85, 0.12, 2.05)
    walls = [
        ((X0, 0, Z1), (1, 0, 0), X1 - X0, (0, 0, 1), [(0.75, 1.35, 0.95, 1.7), (0.75, 1.35, 2.2, 2.85)]),
        ((X1, 0, Z0), (-1, 0, 0), X1 - X0, (0, 0, -1), [(0.75, 1.35, 1.1, 2.1)]),
        ((X1, 0, Z1), (0, 0, -1), Z1 - Z0, (1, 0, 0), [door_h]),
        ((X0, 0, Z0), (0, 0, 1), Z1 - Z0, (-1, 0, 0), [(0.85, 1.45, 1.0, 2.2)]),
    ]
    for o, ux, w, n, holes in walls:
        wall(stone, o, ux, w, 0.3, EAVE, n, [(a, b, max(c, 0.3), d) for a, b, c, d in holes])
        # Inside, the same wall a wall's thickness in.
        oi = add(add(o, mul(n, -T)), mul(ux, T))
        hi = [(a - T, b - T, max(c, 0.3), d) for a, b, c, d in holes]
        wall(stone, oi, ux, w - 2 * T, 0.3, EAVE, mul(n, -1.0), hi)
        for h in holes:
            reveal(stone, o, ux, n, (h[0], h[1], max(h[2], 0.3), h[3]), T, sill=h[2] > 0.3)
            # The dressed stone lintel over it and the sill under a window.
            a, b, c, d = h
            mid = add(o, mul(ux, (a + b) / 2))
            out = mul(n, 0.03)
            beam(dressed, add(add(mid, mul(ux, -(b - a) / 2 - 0.12)), add(out, (0, d + 0.1, 0))),
                 add(add(mid, mul(ux, (b - a) / 2 + 0.12)), add(out, (0, d + 0.1, 0))), T + 0.06, 0.2, 0.03,
                 up=(0, 1, 0))
            if c > 0.3:
                beam(dressed, add(add(mid, mul(ux, -(b - a) / 2 - 0.06)), add(mul(n, 0.05), (0, c - 0.04, 0))),
                     add(add(mid, mul(ux, (b - a) / 2 + 0.06)), add(mul(n, 0.05), (0, c - 0.04, 0))), T + 0.1, 0.08,
                     0.02)
        for h in holes:
            if h is door_h:
                pane(door, o, ux, n, (h[0], h[1], max(h[2], 0.3), h[3]), 0.12)
            elif h[3] < 2.8 or n[2] < 0.5:
                pane(glass, o, ux, n, h, 0.1)
    # The plinth: dressed stone, a little proud, its top weathered off.
    ring = [(X0 - 0.06, Z0 - 0.06), (X1 + 0.06, Z0 - 0.06), (X1 + 0.06, Z1 + 0.06), (X0 - 0.06, Z1 + 0.06)]
    for k in range(4):
        (ax, az), (bx, bz) = ring[k], ring[(k + 1) % 4]
        d = unit((bx - ax, 0, bz - az))
        n = (d[2], 0, -d[0])
        centre = (0, 0, (Z0 + Z1) / 2)
        if dot(n, sub((ax, 0, az), centre)) < 0:
            n = mul(n, -1.0)
        L = math.hypot(bx - ax, bz - az)
        holes = []
        if n[0] > 0.5:  # the door's step through the plinth
            holes = [(door_h[0] + 0.06, door_h[1] + 0.06, 0.0, 0.3)]
        wall(dressed, (ax, 0, az), d, L, 0.0, 0.24, n, holes)
        inset = mul(n, -0.06)
        for a, b in ([(0.0, L)] if not holes else [(0.0, holes[0][0]), (holes[0][1], L)]):
            pa = add((ax, 0.24, az), mul(d, a))
            pb = add((ax, 0.24, az), mul(d, b))
            slope_n = unit(add(n, (0, 1.2, 0)))
            quad(dressed, pa, pb, add(add(pb, inset), (0, 0.06, 0)), add(add(pa, inset), (0, 0.06, 0)),
                 uv=((a / 2, 0), (b / 2, 0), (b / 2, 0.03), (a / 2, 0.03)), n=slope_n)
    # The door's step, a worn stone block.
    beam(dressed, (X1 + 0.18, 0.06, Z1 - door_h[0] - 0.05), (X1 + 0.18, 0.06, Z1 - door_h[1] + 0.05), 0.36, 0.12, 0.03)
    # The gables, inside and out.
    for z, nz in ((Z1, 1.0), (Z0, -1.0)):
        for zz, sgn, inset in ((z, nz, 0.0), (z - nz * T, -nz, T)):
            pts = [(X0 + inset, EAVE, zz), (X1 - inset, EAVE, zz), (0.0, RIDGE - inset * 1.05, zz)]
            if sgn < 0:
                pts = pts[::-1]
            poly(stone, pts, (0, 0, sgn), lambda p: (p[0] * nz / stone.rep, -p[1] / stone.rep))
    # The floor inside.
    quad(floor, (X0 + T, 0.12, Z1 - T), (X1 - T, 0.12, Z1 - T), (X1 - T, 0.12, Z0 + T), (X0 + T, 0.12, Z0 + T),
         uv=((0, 0), (0.6, 0), (0.6, 0.7), (0, 0.7)), n=(0, 1, 0))
    # The roof: two planes from the ridge over the eaves, overhanging.
    over_x, over_z = 0.22, 0.16
    slope = (RIDGE - EAVE) / X1
    for sgn in (-1.0, 1.0):
        ex = sgn * (X1 + over_x)
        ey = EAVE - over_x * slope
        za, zb = (Z0 - over_z, Z1 + over_z) if sgn < 0 else (Z1 + over_z, Z0 - over_z)
        slab_roof(roof, under, under, (0.0, RIDGE, za), (0.0, RIDGE, zb), (ex, ey, za), (ex, ey, zb), 0.1)
    # The ridge roll, rounded, so the two planes meet in one line.
    sweep(roof, [(0.09 * math.cos(a), 0.09 * math.sin(a)) for a in [math.pi * k / 6 for k in range(7)]] + [(0.0, -0.02)],
          [(0.0, RIDGE + 0.1, Z0 - over_z - 0.02), (0.0, RIDGE + 0.1, Z1 + over_z + 0.02)], hard_k={0, 6, 7},
          caps=roof, along="u")
    # The chimney: brick, set against the back wall, drawn in as it rises,
    # an oversailing course under its top, its flue open.
    cx, cz = -0.55, Z0 - 0.26
    H = 5.7
    for (y0, y1, h0, h1) in ((0.0, 4.9, 0.3, 0.24), (4.9, 5.05, 0.24, 0.29), (5.05, 5.2, 0.29, 0.29),
                             (5.2, 5.3, 0.29, 0.24), (5.3, H, 0.24, 0.23)):
        sweep(brick, [(h0, -h0), (h0, h0), (-h0, h0), (-h0, -h0)], [(cx, y0, cz), (cx, y1, cz)], up=(0, 0, 1),
              scales=[1.0, h1 / h0], hard_k="all", hard_i="all", caps=None)
    sweep(iron, [(0.15, -0.15), (0.15, 0.15), (-0.15, 0.15), (-0.15, -0.15)], [(cx, H, cz), (cx, H - 0.4, cz)],
          up=(0, 0, 1), hard_k="all", caps=iron)
    # The lip between the stack and its flue.
    h = 0.23
    for k in range(4):
        a = [(h, -h), (h, h), (-h, h), (-h, -h)]
        b = [(0.15, -0.15), (0.15, 0.15), (-0.15, 0.15), (-0.15, -0.15)]
        p0, p1 = a[k], a[(k + 1) % 4]
        q0, q1 = b[k], b[(k + 1) % 4]
        quad(brick, (cx + p0[0], H, cz + p0[1]), (cx + p1[0], H, cz + p1[1]), (cx + q1[0], H, cz + q1[1]),
             (cx + q0[0], H, cz + q0[1]), uv=((0, 0), (0.23, 0), (0.2, 0.04), (0.03, 0.04)), n=(0, 1, 0))
    # The walking beam: pivoted on the bob wall, out through its opening,
    # strapped in iron, its pump rod down to the pump barrel.
    piv = (0.0, 2.47, Z1 - 0.15)
    tilt = math.radians(5)
    dirv = (0.0, -math.sin(tilt), math.cos(tilt))
    inner = sub(piv, mul(dirv, 1.4))
    outer = add(piv, mul(dirv, 1.35))
    beam(beam_m, inner, outer, 0.2, 0.32, 0.035, ends=ends)
    for t in (-1.0, -0.45, 0.35, 0.95):
        c = add(piv, mul(dirv, t))
        band(iron, sub(c, mul(dirv, 0.04)), add(c, mul(dirv, 0.04)), 0.2, 0.32, 0.035, 0.02)
    rod(iron, (-0.19, piv[1], piv[2]), (0.19, piv[1], piv[2]), 0.05, 10)
    for sx in (-1.0, 1.0):
        beam(iron, (sx * 0.2, 2.2, piv[2] - 0.12), (sx * 0.2, 2.2, piv[2] + 0.12), 0.1, 0.22, 0.03)
    tip = add(outer, (0.0, -0.17, -0.06))
    rod(iron, tip, (0.0, 0.55, tip[2]), 0.035, 8)
    round_body(iron, [(0.0, 0.17), (0.08, 0.17), (0.1, 0.14), (0.48, 0.14), (0.5, 0.18), (0.58, 0.18)], 14,
               z=tip[2])
    cap(iron, 0.58, 0.18, 14, up=True, z=tip[2])
    # Its spout, bent out and down to the drain.
    spout = [(0.0, 0.42, tip[2])]
    for k in range(1, 7):
        a = math.pi / 2 * k / 6
        spout.append((0.12 + 0.2 * math.sin(a), 0.42 - 0.2 * (1 - math.cos(a)), tip[2]))
    sweep(iron, circle(0.045, 8), spout, up=(0, 0, 1), hard_k=(), caps=iron)
    return Part("pump_house", [stone, dressed, roof, under, brick, iron, beam_m, ends, door, glass, floor])


# --- the yard office --------------------------------------------------------


def yard_office():
    boards = M("yard_office", "boards_weathered")
    trim = M("yard_office_trim", "timber_weathered")
    foot = M("yard_office_footing", "fieldstone")
    roof = M("yard_office_roof", "shingle")
    under = M("yard_office_soffit", "plank_weathered")
    deck = M("yard_office_porch", "plank_weathered")
    door = M("yard_office_door", "door")
    glass = M("yard_office_windows", "yard_window", glow="yard_window_glow")
    sign = M("yard_office_sign", "yard_sign")
    iron = M("yard_office_iron", "iron")
    F = 0.22  # the footing's top
    # The main room and the side room's walls: (x0, x1, z0, z1, eave).
    MX0, MX1, MZ0, MZ1, ME = -1.35, 0.35, -1.15, 0.75, 2.6
    SX0, SX1, SZ0, SZ1 = 0.35, 1.35, -1.15, 0.45
    SHI, SLO = 2.36, 2.02
    door_h = (0.95, 1.6, F, 2.12)
    T = 0.12
    walls = [
        # Main room: front (with the door), back, left.
        ((MX0, 0, MZ1), (1, 0, 0), MX1 - MX0, (0, 0, 1), [(0.18, 0.78, 1.05, 1.85), door_h], ME, ME),
        ((MX1, 0, MZ0), (-1, 0, 0), MX1 - MX0, (0, 0, -1), [(0.55, 1.15, 1.1, 1.85)], ME, ME),
        ((MX0, 0, MZ0), (0, 0, 1), MZ1 - MZ0, (-1, 0, 0), [(0.65, 1.25, 1.1, 1.85)], ME, ME),
        # The main room's right wall, above the side room's roof.
        ((MX1, 0, MZ1), (0, 0, -1), MZ1 - MZ0, (1, 0, 0), [], ME, ME),
        # Side room: front, back, right.
        ((SX0, 0, SZ1), (1, 0, 0), SX1 - SX0, (0, 0, 1), [(0.25, 0.75, 1.05, 1.75)], SHI, SLO),
        ((SX1, 0, SZ0), (-1, 0, 0), SX1 - SX0, (0, 0, -1), [], SLO, SHI),
        ((SX1, 0, SZ1), (0, 0, -1), SZ1 - SZ0, (1, 0, 0), [(0.65, 1.15, 1.05, 1.75)], SLO, SLO),
    ]
    for o, ux, w, n, holes, h0, h1 in walls:
        if abs(h0 - h1) < 1e-6:
            wall(boards, o, ux, w, F, h0, n, holes)
        else:
            # A wall under the lean-to's slope: square to its low end, the
            # rest a slope-topped piece.
            lo = min(h0, h1)
            wall(boards, o, ux, w, F, lo, n, holes)
            a = add(o, (0, lo, 0))
            b = add(add(o, mul(ux, w)), (0, lo, 0))
            c = add(add(o, mul(ux, w)), (0, h1, 0))
            d = add(o, (0, h0, 0))
            poly(boards, [a, b, c, d], n, lambda p, o=o, ux=ux: (dot(sub(p, o), ux) / boards.rep, -p[1] / boards.rep))
        for h in holes:
            reveal(trim, o, ux, n, h, T, sill=h[2] > F)
            a, b, c, d = h
            # The architrave round it: four eased timbers, proud of the boards.
            P = lambda u, y, o=o, ux=ux, n=n: add(add(o, mul(ux, u)), add((0, y, 0), mul(n, 0.025)))
            beam(trim, P(a - 0.07, d + 0.04), P(b + 0.07, d + 0.04), 0.08, 0.08, 0.015, up=n)
            beam(trim, P(a - 0.035, c - (0.0 if c <= F else 0.06)), P(a - 0.035, d), 0.07, 0.05, 0.012, up=n)
            beam(trim, P(b + 0.035, c - (0.0 if c <= F else 0.06)), P(b + 0.035, d), 0.07, 0.05, 0.012, up=n)
            if c > F:
                beam(trim, P(a - 0.09, c - 0.04), P(b + 0.09, c - 0.04), 0.1, 0.07, 0.015, up=n)
                pane(glass, o, ux, n, h, 0.07)
            else:
                pane(door, o, ux, n, h, 0.08)
    # The main room's gables, with the side room's slope against the right one.
    zr = (MZ0 + MZ1) / 2
    RIDGE = ME + (MZ1 - zr) * 0.72
    for x, nx in ((MX0, -1.0), (MX1, 1.0)):
        pts = [(x, ME, MZ0), (x, ME, MZ1), (x, RIDGE, zr)] if nx < 0 else [(x, ME, MZ1), (x, ME, MZ0), (x, RIDGE, zr)]
        poly(boards, pts, (nx, 0, 0), lambda p, nx=nx: (-p[2] * nx / boards.rep, -p[1] / boards.rep))
    # Corner boards at every outside corner.
    for x, z, top in ((MX0, MZ0, ME), (MX0, MZ1, ME), (MX1, MZ1, ME), (MX1, MZ0, ME), (SX1, SZ0, SLO), (SX1, SZ1, SLO),
                      (SX0 + 0.0, SZ1, SHI)):
        post(trim, x, z, 0.065, F - 0.02, top, 0.35)
    # The footing under it all and the porch, fieldstone, its top eased.
    def footing(x0, x1, z0, z1, y1):
        beam(foot, ((x0 + x1) / 2, y1 / 2, z0 - 0.04), ((x0 + x1) / 2, y1 / 2, z1 + 0.04), x1 - x0 + 0.08, y1, 0.04,
             along="u")
    footing(MX0, MX1, MZ0, MZ1, F)
    footing(SX0 - 0.02, SX1, SZ0, SZ1, F)
    footing(MX0, MX1 - 0.05, MZ1, 1.62, F - 0.1)
    # The porch: its deck, two posts with braces, a beam and a lean-to roof.
    PZ = 1.55
    beam(deck, (MX0 + 0.02, F - 0.05, (MZ1 + 1.62) / 2), (MX1 - 0.07, F - 0.05, (MZ1 + 1.62) / 2), 1.62 - MZ1, 0.1,
         0.02, ends=deck, along="u")
    PT = 2.12
    for x in (MX0 + 0.1, MX1 - 0.15):
        post(trim, x, PZ, 0.065, F - 0.06, PT, 0.35)
    beam(trim, (MX0 - 0.05, PT + 0.07, PZ), (MX1 + 0.0, PT + 0.07, PZ), 0.12, 0.15, 0.02)
    for x, s in ((MX0 + 0.1, 1.0), (MX1 - 0.15, -1.0)):
        beam(trim, (x + s * 0.04, PT - 0.32, PZ), (x + s * 0.34, PT + 0.0, PZ), 0.06, 0.07, 0.012)
    slab_roof(roof, under, under, (MX0 - 0.15, 2.44, MZ1), (MX1 + 0.05, 2.44, MZ1), (MX0 - 0.15, PT + 0.15, PZ + 0.2),
              (MX1 + 0.05, PT + 0.15, PZ + 0.2), 0.07)
    # The main roof, ridge along x, eaves over front and back.
    ox, oz = 0.16, 0.2
    slope = (RIDGE - ME) / (MZ1 - zr)
    for sgn in (1.0, -1.0):
        ez = (MZ1 + oz) if sgn > 0 else (MZ0 - oz)
        ey = ME - oz * slope
        ra, rb = (MX0 - ox, RIDGE, zr), (MX1 + ox, RIDGE, zr)
        ea, eb = (MX0 - ox, ey, ez), (MX1 + ox, ey, ez)
        slab_roof(roof, under, under, ra, rb, ea, eb, 0.09)
    sweep(roof, [(0.08 * math.cos(a), 0.08 * math.sin(a)) for a in [math.pi * k / 6 for k in range(7)]] + [(0.0, -0.02)],
          [(MX0 - ox - 0.02, RIDGE + 0.09, zr), (MX1 + ox + 0.02, RIDGE + 0.09, zr)], up=(0, 1, 0), hard_k={0, 6, 7},
          caps=roof, along="u")
    # The side room's lean-to roof, from under the main eaves down to its wall.
    slab_roof(roof, under, under, (SX0, SHI, SZ1 + 0.18), (SX0, SHI, SZ0 - 0.18), (SX1 + 0.16, SLO - 0.05, SZ1 + 0.18),
              (SX1 + 0.16, SLO - 0.05, SZ0 - 0.18), 0.08)
    # The sign, hung from an arm off the porch's left post, square to the
    # path in, its anchor on both faces.
    ax = MX0 + 0.1
    beam(trim, (ax - 0.02, PT - 0.1, PZ), (ax - 0.78, PT - 0.1, PZ), 0.07, 0.09, 0.015)
    beam(trim, (ax - 0.04, PT - 0.5, PZ), (ax - 0.42, PT - 0.13, PZ), 0.05, 0.06, 0.01)
    sx0, sx1, sy0, sy1 = ax - 0.74, ax - 0.14, PT - 0.58, PT - 0.28
    for xh in (sx0 + 0.06, sx1 - 0.06):
        rod(iron, (xh, PT - 0.14, PZ), (xh, sy1 - 0.01, PZ), 0.012, 6)
    st = 0.04
    for zf, nz in ((PZ + st / 2, 1.0), (PZ - st / 2, -1.0)):
        a, b = (sx0, sy0, zf), (sx1, sy0, zf)
        c, d = (sx1, sy1, zf), (sx0, sy1, zf)
        if nz > 0:
            quad(sign, a, b, c, d, uv=((0, 1), (1, 1), (1, 0), (0, 0)), n=(0, 0, 1))
        else:
            quad(sign, b, a, d, c, uv=((0, 1), (1, 1), (1, 0), (0, 0)), n=(0, 0, -1))
    for (x0, y0), (x1, y1), n in (((sx0, sy0), (sx1, sy0), (0, -1, 0)), ((sx1, sy1), (sx0, sy1), (0, 1, 0)),
                                  ((sx0, sy1), (sx0, sy0), (-1, 0, 0)), ((sx1, sy0), (sx1, sy1), (1, 0, 0))):
        quad(trim, (x0, y0, PZ - st / 2), (x1, y1, PZ - st / 2), (x1, y1, PZ + st / 2), (x0, y0, PZ + st / 2),
             uv=((0, 0), (0.6, 0), (0.6, 0.04), (0, 0.04)), n=n)
    return Part("yard_office", [boards, trim, foot, roof, under, deck, door, glass, sign, iron])


# --- the gantry crane -------------------------------------------------------


def flanged_wheel(m, x, y, z, r):
    """A crane wheel: its tread on the rail, a flange on its inner face."""
    rings = [(-0.08, r - 0.02), (-0.06, r), (0.04, r), (0.05, r + 0.05), (0.08, r + 0.05)]
    s = 1.0 if x < 0 else -1.0  # the flange on the side toward the dock
    rings = [(x + s * h, rr) for h, rr in rings]
    if s < 0:
        rings = rings[::-1]
    round_body(m, rings, 20, x=y, z=z, axis="x")
    lo, hi = rings[0][0], rings[-1][0]
    cap(m, lo, rings[0][1], 20, up=False, x=y, z=z, axis="x")
    cap(m, hi, rings[-1][1], 20, up=True, x=y, z=z, axis="x")


def gantry_crane():
    wood = M("gantry_crane", "timber_weathered")
    ends = M("gantry_crane_ends", "oak_end")
    iron = M("gantry_crane_iron", "iron")
    XL = SPAN / 2
    GY0, GY1 = 8.75, 9.45
    for sx in (-1.0, 1.0):
        x = sx * XL
        # The bogie: a sill beam on two flanged wheels in iron cheeks.
        beam(wood, (x, 0.6, -1.65), (x, 0.6, 1.65), 0.38, 0.36, 0.04, ends=ends)
        for z in (-1.15, 1.15):
            flanged_wheel(iron, x, 0.28, z, 0.28)
            # Iron cheeks hung from the sill, tapering to the axle's boss.
            for side in (-1.0, 1.0):
                sweep(iron, chamfer_rect(0.035, 0.36, 0.01), [(x + side * 0.15, 0.6, z), (x + side * 0.15, 0.28, z)],
                      up=(0, 0, 1), scales=[(1.0, 1.0), (1.0, 0.45)], hard_k="all", caps=iron)
                sweep(iron, circle(0.07, 12), [(x + side * 0.13, 0.28, z), (x + side * 0.19, 0.28, z)],
                      up=(0, 1, 0), hard_k=(), caps=iron)
            rod(iron, (x - 0.2, 0.28, z), (x + 0.2, 0.28, z), 0.04, 10)
        # The legs: an A-frame from the sill's ends to the cap.
        legs = []
        for z0, z1 in ((-1.3, -0.3), (1.3, 0.3)):
            p0, p1 = (x, 0.72, z0), (x, 8.45, z1)
            legs.append((p0, p1))
            beam(wood, p0, p1, 0.3, 0.3, 0.04, up=(1, 0, 0), ends=ends)
            for t in (0.06, 0.52, 0.97):
                c = lerp(p0, p1, t)
                d = unit(sub(p1, p0))
                band(iron, sub(c, mul(d, 0.05)), add(c, mul(d, 0.05)), 0.3, 0.3, 0.04, 0.018, up=(1, 0, 0))
        # A tie across at half height, and iron rods crossed above and below it.
        ty = 4.3

        def leg_z(y, left):
            (p0, p1) = legs[0] if left else legs[1]
            t = (y - p0[1]) / (p1[1] - p0[1])
            return p0[2] + (p1[2] - p0[2]) * t

        beam(wood, (x, ty, leg_z(ty, True) - 0.1), (x, ty, leg_z(ty, False) + 0.1), 0.24, 0.24, 0.03, up=(0, 1, 0),
             ends=ends)
        for (ya, yb) in ((0.95, ty - 0.2), (ty + 0.2, 8.1)):
            za0, za1 = leg_z(ya, True) + 0.12, leg_z(ya, False) - 0.12
            zb0, zb1 = leg_z(yb, True) + 0.12, leg_z(yb, False) - 0.12
            for dx in (-0.17, 0.17):
                rod(iron, (x + dx, ya, za0), (x + dx, yb, zb1), 0.028, 8)
                rod(iron, (x + dx, ya, za1), (x + dx, yb, zb0), 0.028, 8)
        # The cap the girders rest on.
        beam(wood, (x, 8.6, -0.78), (x, 8.6, 0.78), 0.4, 0.3, 0.04, up=(0, 1, 0), ends=ends)
        # Knee braces from the legs up under each girder.
        for z in (-0.36, 0.36):
            beam(wood, (x - sx * 0.12, 6.9, z * 0.9), (x - sx * 1.55, GY0 + 0.02, z), 0.2, 0.2, 0.03, up=(0, 0, 1),
                 ends=ends)
    # The girders across the dock, strapped, each with its iron rail.
    for z in (-0.36, 0.36):
        beam(wood, (-XL - 0.45, (GY0 + GY1) / 2, z), (XL + 0.45, (GY0 + GY1) / 2, z), 0.26, GY1 - GY0, 0.04, ends=ends)
        n = 11
        for k in range(n):
            x = -XL + 2 * XL * k / (n - 1)
            band(iron, (x - 0.05, (GY0 + GY1) / 2, z), (x + 0.05, (GY0 + GY1) / 2, z), 0.26, GY1 - GY0, 0.04, 0.016)
        beam(iron, (-XL - 0.4, GY1 + 0.03, z), (XL + 0.4, GY1 + 0.03, z), 0.09, 0.06, 0.015)
    # The trolley: two iron side frames on four wheels on the rails, a
    # rope drum between them, a brake wheel outside.
    t_iron = M("gantry_trolley_iron", "iron")
    t_drum = M("gantry_trolley_drum", "rope")
    RT = GY1 + 0.06
    for z in (-0.36, 0.36):
        for x in (-0.42, 0.42):
            sweep(t_iron, circle(0.12, 16), [(x, 0.12, z - 0.045), (x, 0.12, z + 0.045)], up=(0, 1, 0), hard_k=(),
                  caps=t_iron)
    for z in (-0.47, 0.47):
        beam(t_iron, (-0.6, 0.25, z), (0.6, 0.25, z), 0.04, 0.34, 0.015, up=(0, 1, 0))
        for x in (-0.42, 0.42):  # the wheels' axles through the frame
            rod(t_iron, (x, 0.12, z - (0.11 if z > 0 else -0.11)), (x, 0.12, z), 0.025, 8)
    for x in (-0.55, 0.55):
        beam(t_iron, (x, 0.4, -0.49), (x, 0.4, 0.49), 0.1, 0.08, 0.015)
    drum_y = 0.3
    sweep(t_drum, circle(0.16, 18), [(0.0, drum_y, -0.32), (0.0, drum_y, 0.32)], up=(0, 1, 0), hard_k=(), caps=None,
          along="u", u_rep=0.5, v_rep=0.5)
    for z in (-0.34, 0.34):
        sweep(t_iron, circle(0.22, 18), [(0.0, drum_y, z - 0.02), (0.0, drum_y, z + 0.02)], up=(0, 1, 0), hard_k=(),
              caps=t_iron)
    rod(t_iron, (0.0, drum_y, -0.52), (0.0, drum_y, 0.62), 0.03, 8)
    wheel(t_iron, (0.0, drum_y, 0.6), (0.0, 0.0, 1.0), 0.26, 0.02, 6, 0.05, 0.06)
    # The rope: one metre, hung from the drum's side; the game scales it to
    # the hook.
    rope = M("gantry_rope", "rope")
    sweep(rope, circle(0.022, 8), [(0.0, 0.0, 0.0), (0.0, -1.0, 0.0)], up=(1, 0, 0), hard_k=(), caps=None,
          u_rep=0.25, v_rep=0.25)
    # The hook: a rounded sheave block, a swivel, and a forged hook that
    # tapers to its point.
    h_iron = M("gantry_hook", "iron")
    sweep(h_iron, round_rect(0.26, 0.34, 0.11, 3), [(0.0, -0.2, -0.07), (0.0, -0.2, 0.07)], up=(0, 1, 0),
          hard_k=(), caps=h_iron)
    sweep(h_iron, round_rect(0.3, 0.38, 0.13, 3), [(0.0, -0.2, -0.04), (0.0, -0.2, 0.04)], up=(0, 1, 0),
          hard_k=(), caps=h_iron)
    rod(h_iron, (0.0, -0.37, 0.0), (0.0, -0.5, 0.0), 0.035, 10)
    round_body(h_iron, [(-0.52, 0.03), (-0.5, 0.055), (-0.44, 0.055), (-0.42, 0.03)], 10)
    R = 0.1
    cxh, cyh = 0.1, -0.72
    # A J: down the shank, round the bowl, up to the point.
    hook = [(0.0, -0.52, 0.0), (0.0, -0.64, 0.0)]
    for k in range(1, 15):
        a = math.radians(180 + 250 * k / 14)
        hook.append((cxh + R * math.cos(a), cyh + R * math.sin(a) * -1.0, 0.0))
    radii = [0.04, 0.04] + [0.04 - 0.026 * (k / 14) ** 1.5 for k in range(1, 15)]
    sweep(h_iron, circle(1.0, 10), hook, up=(0, 0, 1), scales=radii, hard_k=(), caps=h_iron)
    hook_y = 4.6
    rope_x = 0.16
    trolley = Part("gantry_trolley", [t_iron, t_drum], at=(0.0, RT, 0.0), children=[
        Part("gantry_rope", [rope], at=(rope_x, drum_y, 0.0), scale=(1.0, RT + drum_y - hook_y, 1.0)),
    ])
    hook_part = Part("gantry_hook", [h_iron], at=(rope_x, hook_y, 0.0))
    return Part("gantry_crane", [wood, ends, iron], children=[trolley, hook_part])


# --- the coping lamp --------------------------------------------------------


def coping_lamp():
    base = M("coping_lamp", "granite")
    iron = M("coping_lamp_iron", "iron")
    glass = M("coping_lamp_glass", "lantern_glass", glow="lantern_glass_glow")
    # A dressed stone foot, rounded into its shaft.
    round_body(base, [(0.0, 0.24), (0.1, 0.24), (0.14, 0.2), (0.36, 0.17), (0.42, 0.13), (0.46, 0.1)], 14)
    cap(base, 0.46, 0.1, 14, up=True)
    # The post: iron, drawn in as it rises, with a collar and a neck.
    round_body(iron, [(0.44, 0.09), (0.5, 0.09), (0.54, 0.065), (1.3, 0.055), (1.34, 0.07), (1.4, 0.07),
                      (1.44, 0.052), (2.38, 0.042), (2.44, 0.07), (2.5, 0.1)], 12)
    # The lantern: a square body widening upward, iron corner bars, a hood.
    y0, y1 = 2.5, 2.92
    h0, h1 = 0.12, 0.155
    sq = [(1, -1), (1, 1), (-1, 1), (-1, -1)]
    sweep(iron, [(0.13 * a, 0.13 * b) for a, b in sq], [(0, y0 - 0.04, 0), (0, y0, 0)], up=(0, 0, 1), hard_k="all",
          caps=iron)
    for k in range(4):
        a, b = sq[k], sq[(k + 1) % 4]
        p0 = (h0 * a[0], y0, h0 * a[1])
        p1 = (h0 * b[0], y0, h0 * b[1])
        p2 = (h1 * b[0], y1, h1 * b[1])
        p3 = (h1 * a[0], y1, h1 * a[1])
        quad(glass, p0, p1, p2, p3, uv=((0, 1), (1, 1), (1, 0), (0, 0)))
        # The corner bar up this corner.
        rod(iron, (h0 * a[0] * 1.02, y0, h0 * a[1] * 1.02), (h1 * a[0] * 1.02, y1, h1 * a[1] * 1.02), 0.014, 6)
    # The glass has its back faces too, so it reads lit from every side.
    # The hood: a four-sided cap swept in to a neck and a ring to hang by.
    sweep(iron, [(a, b) for a, b in sq], [(0, y1, 0), (0, y1 + 0.03, 0), (0, y1 + 0.17, 0), (0, y1 + 0.22, 0)],
          up=(0, 0, 1), scales=[0.17, 0.2, 0.06, 0.035], hard_k="all", hard_i={1, 2}, caps=iron)
    ring = [(0.05 * math.cos(2 * math.pi * k / 14), y1 + 0.29 + 0.05 * math.sin(2 * math.pi * k / 14), 0.0)
            for k in range(14)]
    sweep(iron, circle(0.012, 6), ring, up=(0, 0, 1), closed_path=True, hard_k=(), caps=None)
    return Part("coping_lamp", [base, iron, glass])


def props():
    return [caisson_gate(), keel_block(), pump_house(), yard_office(), gantry_crane(), coping_lamp()]


# --- writing ----------------------------------------------------------------


def walk(part, parent=None):
    yield part, parent
    for c in part.children:
        yield from walk(c, part)


def glb(parts, generator="tools/art/shipyard_props.py"):
    blob = bytearray()
    views, accessors, gmeshes, nodes, materials, images, textures = [], [], [], [], [], [], []
    tex_index, mat_index = {}, {}

    def view(data, target):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), "target": target})
        blob.extend(data)
        return len(views) - 1

    def texture(name):
        if name not in tex_index:
            images.append({"uri": "../../textures/settlement/%s.png" % name})
            textures.append({"sampler": 0, "source": len(images) - 1})
            tex_index[name] = len(textures) - 1
        return tex_index[name]

    def material(m):
        key = (m.texture, m.glow)
        if key not in mat_index:
            mat = {
                "name": m.texture,
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": texture(m.texture)},
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.6 if m.texture == "iron" else 0.92,
                },
            }
            if m.glow:
                mat["emissiveTexture"] = {"index": texture(m.glow)}
                mat["emissiveFactor"] = [0.0, 0.0, 0.0]
                mat["name"] = m.texture + "+" + m.glow
            materials.append(mat)
            mat_index[key] = len(materials) - 1
        return mat_index[key]

    def mesh(m):
        def floats(vals, ty, extra=None):
            data = b"".join(struct.pack("<%df" % len(v), *v) for v in vals)
            acc = {"bufferView": view(data, 34962), "componentType": 5126, "count": len(vals), "type": ty}
            acc.update(extra or {})
            accessors.append(acc)
            return len(accessors) - 1

        pos = [tuple(round(c, 5) for c in p) for p in m.pos]
        lo = [min(p[k] for p in pos) for k in range(3)]
        hi = [max(p[k] for p in pos) for k in range(3)]
        p = floats(pos, "VEC3", {"min": lo, "max": hi})
        n = floats([tuple(round(c, 5) for c in v) for v in m.nrm], "VEC3")
        t = floats([tuple(round(c, 5) for c in v) for v in m.uv], "VEC2")
        idata = struct.pack("<%dI" % len(m.idx), *m.idx)
        accessors.append({"bufferView": view(idata, 34963), "componentType": 5125, "count": len(m.idx), "type": "SCALAR"})
        gmeshes.append({
            "name": m.name,
            "primitives": [{"attributes": {"NORMAL": n, "POSITION": p, "TEXCOORD_0": t}, "indices": len(accessors) - 1,
                            "material": material(m)}],
        })
        return len(gmeshes) - 1

    def node(part):
        idx = len(nodes)
        nodes.append(None)
        kids = []
        for m in part.meshes:
            nodes.append({"mesh": mesh(m), "name": m.name})
            kids.append(len(nodes) - 1)
        for c in part.children:
            kids.append(node(c))
        n = {"name": part.name, "children": kids}
        if any(part.at):
            n["translation"] = [round(c, 5) for c in part.at]
        if part.scale:
            n["scale"] = [round(c, 5) for c in part.scale]
        nodes[idx] = n
        return idx

    roots = [node(p) for p in parts]
    while len(blob) % 4:
        blob.append(0)
    doc = {
        "accessors": accessors,
        "asset": {"generator": generator, "version": "2.0"},
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
        "images": images,
        "materials": materials,
        "meshes": gmeshes,
        "nodes": nodes,
        "samplers": [{"magFilter": 9728, "minFilter": 9728, "wrapS": 10497, "wrapT": 10497}],
        "scene": 0,
        "scenes": [{"nodes": roots}],
        "textures": textures,
    }
    js = json.dumps(doc, sort_keys=True, separators=(",", ":")).encode()
    while len(js) % 4:
        js += b" "
    out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(blob))
    out += struct.pack("<II", len(js), 0x4E4F534A) + js
    out += struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    return out


def table(parts):
    out = [
        "// The shipyard's baked props (tools/art/shipyard_props.py, `vehicle-yards`",
        "// design 11.1). `parts`: each prop's root node in shipyard_props.glb and its",
        "// height as baked, metres (the gate's is its walkway, the coping's height,",
        "// which the game stretches it to). `nodes`: the nodes the game moves, each",
        "// under its parent, where it rests. `meshes`: each mesh, the node it hangs",
        "// under, its settlement texture, its emissive map lit at night if any, and",
        "// its height as baked. Written by the script; do not edit.",
        "(",
        "    parts: [",
    ]
    for p in parts:
        h = GATE_H if p.name == "caisson_gate" else max(
            q[1] + (part.at[1] if part is not p else 0.0) for part, _ in walk(p) for m in part.meshes for q in m.pos
        )
        out.append('        (id: "%s", height_m: %.3f),' % (p.name, h))
    out.append("    ],")
    out.append("    nodes: [")
    for p in parts:
        for part, parent in walk(p):
            if parent is not None:
                out.append('        (name: "%s", parent: "%s", at: (%.3f, %.3f, %.3f)%s),' % (
                    part.name, parent.name, *part.at,
                    (", scale: (%.3f, %.3f, %.3f)" % part.scale) if part.scale else ""))
    out.append("    ],")
    out.append("    meshes: [")
    for p in parts:
        for part, _ in walk(p):
            for m in part.meshes:
                out.append('        (model: "%s", part: "%s", node: "%s", texture: "%s", glow: %s, height_m: %.3f),' % (
                    m.name, p.name, part.name, m.texture, ('Some("%s")' % m.glow) if m.glow else "None",
                    max(q[1] for q in m.pos)))
    out.append("    ],")
    out.append(")")
    return "\n".join(out) + "\n"


def main():
    parts = props()
    files = {OUT / "shipyard_props.glb": glb(parts), OUT / "shipyard_props.ron": table(parts).encode()}
    if "--check" in sys.argv:
        bad = [p for p, b in files.items() if not p.exists() or p.read_bytes() != b]
        if bad:
            sys.exit("differs: " + ", ".join(str(p) for p in bad))
        return
    OUT.mkdir(parents=True, exist_ok=True)
    for p, b in files.items():
        p.write_bytes(b)
        print(p.relative_to(ROOT), len(b), "bytes")
    for p in parts:
        tris = sum(len(m.idx) // 3 for part, _ in walk(p) for m in part.meshes)
        print("  %-14s %6d triangles" % (p.name, tris))


if __name__ == "__main__":
    main()
