#!/usr/bin/env python3
"""Bake early automation's models (`early-automation` design 2, 16, 17):
assets/models/props/automation_props.glb and its table automation_props.ron.

CLAUDE.md, "Models are baked, not built in code": the hopper, the bin, the
chute, the saw bench, the noria and its flume, the feed hopper, the fish
trap, the daylight switch, the lever, the electric fence, the belt cell and
its drive, the aqueduct's loader, unloader and gate, and the aqueduct's
little boat are made once by this script and loaded by the game, which only
places them, turns the noria's wheel by a transform and scrolls the belt's
slats in its shader. An aqueduct's channel, piers and arches are planner
pieces cut in code (a structure built from cells); its trestle is baked in
tools/art/wall_props.py beside the palisade's logs.

    python3 tools/art/automation_props.py            # write the files
    python3 tools/art/automation_props.py --check    # fail if they differ

Each model is one or more meshes, each in one of the settlement set's
textures, sampled nearest and laid at the manifest's `repeat_m`, so its
texels match the walls beside it; its detail (grain, bands, rivets) is the
texture's. Bodies are bevelled at their corners and smooth round their
curves, hard only at real creases. Every model stands on its foot at the
origin, +y up and +z its front; the noria's wheel turns about +x at its own
origin. Deterministic: fixed numbers, sorted JSON keys.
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


def bevel_box(m, cx, cz, hx, hz, h0, h1, bevel=0.06, top=True):
    """A body with its four upright edges bevelled (an octagon in plan, its
    long sides hx and hz from the middle): what a bin, a housing or a bench
    is, its corners eased so it is one shaped form."""
    b = min(bevel, hx * 0.5, hz * 0.5)
    pts = [
        (cx + hx - b, cz - hz), (cx + hx, cz - hz + b), (cx + hx, cz + hz - b), (cx + hx - b, cz + hz),
        (cx - hx + b, cz + hz), (cx - hx, cz + hz - b), (cx - hx, cz - hz + b), (cx - hx + b, cz - hz),
    ]
    rep = m.rep
    run = 0.0
    for k in range(8):
        (ax, az), (bx, bz) = pts[k], pts[(k + 1) % 8]
        nx, nz = (bz - az), -(bx - ax)
        if nx * ((ax + bx) / 2 - cx) + nz * ((az + bz) / 2 - cz) < 0:
            nx, nz = -nx, -nz
        ln = math.hypot(ax - bx, az - bz)
        v = [
            m.vert((ax, h0, az), (nx, 0, nz), (run / rep, -h0 / rep)),
            m.vert((bx, h0, bz), (nx, 0, nz), ((run + ln) / rep, -h0 / rep)),
            m.vert((bx, h1, bz), (nx, 0, nz), ((run + ln) / rep, -h1 / rep)),
            m.vert((ax, h1, az), (nx, 0, nz), (run / rep, -h1 / rep)),
        ]
        m.quad(v[0], v[3], v[2], v[1])
        run += ln
    if top:
        t = [m.vert((px, h1, pz), (0, 1, 0), (px / rep, pz / rep)) for px, pz in pts]
        for k in range(1, 7):
            m.tri(t[0], t[k + 1], t[k])
    bottom = [m.vert((px, h0, pz), (0, -1, 0), (px / rep, pz / rep)) for px, pz in pts]
    for k in range(1, 7):
        m.tri(bottom[0], bottom[k], bottom[k + 1])


def funnel(m, rings, sides=4, phase=math.pi / 4, x=0.0, z=0.0):
    """A hopper's funnel: a round body of few sides, its normals smooth
    round its corners so its planks read as one tapered form."""
    round_body(m, rings, sides, x=x, z=z, phase=phase)
    # Its inside, so it reads from above.
    rep = m.rep
    for (h0, r0), (h1, r1) in zip(rings, rings[1:]):
        band = []
        for k in range(sides + 1):
            a = phase + 2.0 * math.pi * k / sides
            ca, sa = math.cos(a), math.sin(a)
            band.append([
                m.vert((x + r * 0.94 * ca, h, z + r * 0.94 * sa), (-ca, 0.3, -sa), (2.0 * r * k / rep, -h / rep))
                for h, r in ((h0, r0), (h1, r1))
            ])
        for k in range(sides):
            a, b = band[k]
            c, d = band[k + 1]
            m.quad(a, b, d, c)


def trough(m, z0, z1, y0, y1, half, depth, wall=0.04):
    """A U-section trough along z from (z0, y0) to (z1, y1): its floor and
    two sides, inside and out, the bend between them eased."""
    rep = m.rep
    steps = 6
    # The section's points across x, outside then inside, with normals.
    section = []
    for k in range(steps + 1):
        a = math.pi * k / steps
        sx, sy = -math.cos(a), -math.sin(a)
        section.append((half * sx, depth * (1.0 + sy) - depth, sx, sy))
    for outer in (True, False):
        rows = []
        for t in (0.0, 1.0):
            z = z0 + (z1 - z0) * t
            y = y0 + (y1 - y0) * t
            row = []
            for i, (px, py, nx, ny) in enumerate(section):
                s = 1.0 if outer else (half - wall) / half
                p = (px * s, y + depth + py * s, z)
                n = (nx, ny, 0.0) if outer else (-nx, -ny, 0.0)
                row.append(m.vert(p, n, (i * 0.15 / rep * 4, z / rep)))
            rows.append(row)
        for i in range(steps):
            a, b = rows[0][i], rows[0][i + 1]
            c, d = rows[1][i + 1], rows[1][i]
            if outer:
                m.quad(a, b, c, d)
            else:
                m.quad(a, d, c, b)


def legs(m, points, h0_of, half=0.05):
    for x, z, h1 in points:
        post(m, x, z, half, h0_of(x, z), h1, 0.3)


def hopper():
    """A hopper: a tapered plank funnel on four short legs, set over a
    station's top."""
    m = Mesh("hopper", "plank")
    funnel(m, [(0.25, 0.18), (0.55, 0.42), (0.75, 0.48)])
    frame = Mesh("hopper_frame", "timber")
    for x in (-0.3, 0.3):
        for z in (-0.3, 0.3):
            post(frame, x, z, 0.04, 0.0, 0.7, 0.3)
    return [m, frame]


def bin_():
    """A bin: a plank box with eased corners and an iron band round its
    lip."""
    m = Mesh("bin", "plank")
    bevel_box(m, 0.0, 0.0, 0.42, 0.42, 0.0, 0.7, 0.08, top=False)
    floor = Mesh("bin_band", "iron")
    bevel_box(floor, 0.0, 0.0, 0.44, 0.44, 0.62, 0.7, 0.08, top=False)
    bevel_box(floor, 0.0, 0.0, 0.4, 0.4, 0.04, 0.08, 0.08, top=True)
    return [m, floor]


def chute():
    """A chute: a plank trough falling from the bin's lip to the hopper
    below it, on one leg."""
    m = Mesh("chute", "plank")
    trough(m, -0.5, 0.5, 0.7, 0.15, 0.16, 0.12)
    leg = Mesh("chute_leg", "timber")
    post(leg, 0.0, 0.0, 0.04, 0.0, 0.45, 0.3)
    return [m, leg]


def saw_bench():
    """The saw bench: a timber bench, its round iron blade standing through
    the top, and a motor housing under it."""
    bench = Mesh("saw_bench", "timber")
    bevel_box(bench, 0.0, 0.0, 0.7, 0.35, 0.72, 0.84, 0.06)
    for x in (-0.6, 0.6):
        for z in (-0.28, 0.28):
            post(bench, x, z, 0.05, 0.0, 0.72, 0.3)
    blade = Mesh("saw_blade", "iron")
    # A disc about x, standing through the top.
    rep = blade.rep
    sides = 20
    for face in (1, -1):
        c = blade.vert((0.015 * face, 0.84, 0.0), (face, 0, 0), (0.5, 0.5))
        ring = []
        for k in range(sides):
            a = 2 * math.pi * k / sides
            p = (0.015 * face, 0.84 + 0.28 * math.sin(a), 0.28 * math.cos(a))
            ring.append(blade.vert(p, (face, 0, 0), (p[2] / rep, p[1] / rep)))
        for k in range(sides):
            blade.tri(c, ring[k], ring[(k + 1) % sides])
    round_body(blade, [(-0.015, 0.28), (0.015, 0.28)], sides, x=0.84, axis="x")
    motor = Mesh("saw_motor", "iron")
    round_body(motor, [(-0.2, 0.14), (0.2, 0.14)], 14, x=0.4, z=0.0, axis="x")
    cap(motor, -0.2, 0.14, 14, up=False, x=0.4, axis="x")
    cap(motor, 0.2, 0.14, 14, up=True, x=0.4, axis="x")
    return [bench, blade, motor]


def noria():
    """A noria's frame: two timber uprights carrying the wheel's axle; and
    the wheel, about +x, its buckets round its rim."""
    frame = Mesh("noria_frame", "timber")
    for x in (-0.55, 0.55):
        post(frame, x, 0.0, 0.08, 0.0, 2.1, 0.3)
    wheel = Mesh("noria_wheel", "millwheel")
    radius, half, sides = 1.8, 0.4, 28
    for x in (-half, half):
        band = []
        for k in range(sides + 1):
            a = 2 * math.pi * k / sides
            ca, sa = math.cos(a), math.sin(a)
            band.append([
                wheel.vert((xx, r * ca, r * sa), (0.0, ca, sa), (2 * math.pi * r * k / sides / wheel.rep, xx / wheel.rep))
                for xx, r in ((x - 0.05, radius), (x + 0.05, radius))
            ])
        for k in range(sides):
            a, b = band[k]
            c, d = band[k + 1]
            wheel.quad(a, c, d, b)
    for k in range(8):
        a = 2 * math.pi * k / 8
        # A spoke as a slim round body along its radius.
        ca, sa = math.cos(a), math.sin(a)
        steps = [(0.0, 0.04), (radius, 0.03)]
        for x in (-half, half):
            spoke = []
            for h, r in steps:
                row = []
                for j in range(6 + 1):
                    b = 2 * math.pi * j / 6
                    off = (math.cos(b) * r, math.sin(b) * r)
                    p = (x + off[0], h * ca - off[1] * sa, h * sa + off[1] * ca)
                    n = (math.cos(b), -math.sin(b) * sa, math.sin(b) * ca)
                    row.append(wheel.vert(p, n, (j / 6.0, h / wheel.rep)))
                spoke.append(row)
            for j in range(6):
                wheel.quad(spoke[0][j], spoke[1][j], spoke[1][j + 1], spoke[0][j + 1])
    buckets = Mesh("noria_buckets", "plank")
    for k in range(12):
        a = 2 * math.pi * (k + 0.5) / 12
        ca, sa = math.cos(a), math.sin(a)
        r = radius + 0.12
        cy, cz = r * ca, r * sa
        # A small round bucket, its mouth turned along the rim.
        rings = [(-half + 0.05, 0.11), (half - 0.05, 0.13)]
        round_body(buckets, rings, 10, x=cy, z=cz, axis="x")
        cap(buckets, -half + 0.05, 0.11, 10, up=False, x=cy, z=cz, axis="x")
    axle = Mesh("noria_axle", "timber")
    round_body(axle, [(-0.65, 0.09), (0.65, 0.09)], 10, axis="x")
    cap(axle, -0.65, 0.09, 10, up=False, axis="x")
    cap(axle, 0.65, 0.09, 10, up=True, axis="x")
    return [frame], [wheel, buckets, axle]


def flume():
    """A flume cell: a plank trough level on two legs."""
    m = Mesh("flume", "plank")
    trough(m, -0.7, 0.7, 0.85, 0.82, 0.2, 0.14)
    leg = Mesh("flume_legs", "timber")
    for z in (-0.5, 0.5):
        post(leg, 0.0, z, 0.045, 0.0, 0.85, 0.3)
    return [m, leg]


def feed_hopper():
    """A feed hopper: a funnel over a short trough, on its legs."""
    m = Mesh("feed_hopper", "plank")
    funnel(m, [(0.6, 0.15), (0.95, 0.38), (1.1, 0.42)])
    trough(m, -0.45, 0.45, 0.05, 0.05, 0.22, 0.16)
    frame = Mesh("feed_hopper_frame", "timber")
    for x in (-0.28, 0.28):
        for z in (-0.28, 0.28):
            post(frame, x, z, 0.035, 0.0, 1.05, 0.3)
    return [m, frame]


def fish_trap():
    """A fish trap: a woven reed cone lying along z, its mouth upstream,
    staked to the bed."""
    m = Mesh("fish_trap", "reed")
    rings = [(-0.6, 0.02), (-0.3, 0.18), (0.2, 0.26), (0.55, 0.28)]
    round_body(m, [(h, r) for h, r in rings], 12, x=0.28, z=0.0, axis="x")
    # Turn the body to lie along z: swap x and z of every vertex.
    m.pos = [(p[2], p[1], p[0]) for p in m.pos]
    m.nrm = [(n[2], n[1], n[0]) for n in m.nrm]
    m.idx = [m.idx[i + j] for i in range(0, len(m.idx), 3) for j in (0, 2, 1)]
    stake = Mesh("fish_trap_stakes", "timber")
    for z in (-0.4, 0.4):
        post(stake, 0.0, z, 0.03, 0.0, 0.6, 0.3)
    return [m, stake]


def switch_box(name, handle):
    """A switch on its post: a short post, an iron box on it, and its
    handle or its sun-cell."""
    pole = Mesh(name + "_post", "poles")
    round_body(pole, [(0.0, 0.09), (1.5, 0.08)], 10)
    cap(pole, 1.5, 0.08, 10, up=True)
    box = Mesh(name, "iron")
    bevel_box(box, 0.0, 0.12, 0.14, 0.06, 1.0, 1.32, 0.03)
    if handle:
        round_body(box, [(1.16, 0.02), (1.16 + 0.22, 0.018)], 8, x=0.0, z=0.2)
        round_body(box, [(1.36, 0.035), (1.42, 0.035)], 8, x=0.0, z=0.2)
        cap(box, 1.42, 0.035, 8, up=True, x=0.0, z=0.2)
    else:
        cell = Mesh(name + "_cell", "copperwire")
        round_body(cell, [(1.32, 0.06), (1.36, 0.05)], 12, x=0.0, z=0.12)
        cap(cell, 1.36, 0.05, 12, up=True, x=0.0, z=0.12)
        return [pole, box, cell]
    return [pole, box]


def fence():
    """An electric fence cell: a post at its middle with three insulated
    runs of wire across the cell."""
    pole = Mesh("electric_fence_post", "poles")
    round_body(pole, [(0.0, 0.06), (1.2, 0.05)], 10)
    cap(pole, 1.2, 0.05, 10, up=True)
    wire = Mesh("electric_fence_wire", "copperwire")
    for y in (0.35, 0.7, 1.05):
        round_body(wire, [(-0.9, 0.012), (0.9, 0.012)], 6, x=y, z=0.07, axis="x")
    return [pole, wire]


def belt():
    """A belt cell: a slatted rope-and-plank bed on a low timber frame; the
    slats' motion is the texture's, scrolled in its shader."""
    bed = Mesh("belt", "rope")
    rep = bed.rep
    w, y = 0.35, 0.45
    v = [
        bed.vert((-w, y, -0.7), (0, 1, 0), (0.0, 0.0)),
        bed.vert((w, y, -0.7), (0, 1, 0), (2 * w / rep, 0.0)),
        bed.vert((w, y, 0.7), (0, 1, 0), (2 * w / rep, 1.4 / rep)),
        bed.vert((-w, y, 0.7), (0, 1, 0), (0.0, 1.4 / rep)),
    ]
    bed.quad(v[0], v[3], v[2], v[1])
    frame = Mesh("belt_frame", "timber")
    for x in (-w - 0.04, w + 0.04):
        bevel_box(frame, x, 0.0, 0.04, 0.7, 0.32, 0.5, 0.02)
        for z in (-0.55, 0.55):
            post(frame, x, z, 0.035, 0.0, 0.34, 0.3)
    for z in (-0.7, 0.7):
        round_body(frame, [(-w, 0.06), (w, 0.06)], 10, x=y - 0.06, z=z, axis="x")
    return [bed, frame]


def belt_drive():
    """A belt's drive: an iron motor housing, eased at its corners, beside
    its drum."""
    m = Mesh("belt_drive", "iron")
    bevel_box(m, 0.0, 0.0, 0.3, 0.25, 0.0, 0.5, 0.06)
    round_body(m, [(-0.25, 0.16), (0.25, 0.16)], 16, x=0.65, z=0.3, axis="x")
    cap(m, -0.25, 0.16, 16, up=False, x=0.65, z=0.3, axis="x")
    cap(m, 0.25, 0.16, 16, up=True, x=0.65, z=0.3, axis="x")
    coil = Mesh("belt_drive_coil", "copperwire")
    round_body(coil, [(-0.2, 0.18), (0.2, 0.18)], 16, x=0.25, z=0.0, axis="x")
    return [m, coil]


def loader(name):
    """An aqueduct's loader or unloader: a plank box with a sloped lip over
    the channel and an iron hasp."""
    m = Mesh(name, "plank")
    bevel_box(m, 0.0, 0.0, 0.4, 0.35, 0.0, 0.75, 0.07, top=False)
    trough(m, 0.3, 0.75, 0.62, 0.42, 0.16, 0.08)
    hasp = Mesh(name + "_band", "iron")
    bevel_box(hasp, 0.0, 0.0, 0.42, 0.37, 0.68, 0.75, 0.07, top=False)
    return [m, hasp]


def gate():
    """An aqueduct gate: two timber posts in grooves and the plank board
    let down between them, a crank on top."""
    posts = Mesh("aqueduct_gate_posts", "timber")
    for x in (-0.45, 0.45):
        post(posts, x, 0.0, 0.07, 0.0, 1.4, 0.3)
    round_body(posts, [(-0.52, 0.06), (0.52, 0.06)], 10, x=1.4, z=0.0, axis="x")
    board = Mesh("aqueduct_gate", "plank")
    bevel_box(board, 0.0, 0.0, 0.38, 0.04, 0.1, 0.9, 0.02)
    return [posts, board]


def boat():
    """The aqueduct's boat: a little punt of planks, its sides raked out and
    its ends swept up, smooth round its chine."""
    m = Mesh("aqueduct_boat", "plank")
    rep = m.rep
    n = 10
    sections = []
    for i in range(n + 1):
        t = i / n
        z = -0.55 + 1.1 * t
        rise = 0.08 * (2 * t - 1) ** 4
        half = 0.22 * (1 - 0.35 * (2 * t - 1) ** 2)
        sections.append((z, rise, half))
    rows = []
    for z, rise, half in sections:
        row = []
        # Across: gunwale, side, chine, bottom, chine, side, gunwale.
        prof = [(-half - 0.04, 0.2), (-half, 0.06), (-half * 0.85, 0.0), (0.0, -0.01),
                (half * 0.85, 0.0), (half, 0.06), (half + 0.04, 0.2)]
        for j, (x, y) in enumerate(prof):
            nx = -1.0 if j < 3 else (1.0 if j > 3 else 0.0)
            ny = 0.4 if j in (0, 6) else (-1.0 if j == 3 else -0.4)
            row.append(m.vert((x, y + rise, z), (nx, ny, 0.0), (x / rep + 0.5, z / rep)))
        rows.append(row)
    for i in range(n):
        for j in range(6):
            m.quad(rows[i][j], rows[i][j + 1], rows[i + 1][j + 1], rows[i + 1][j])
    # The inside: the floor boards, seen from above.
    inner = []
    for z, rise, half in sections:
        inner.append([m.vert((x, 0.03 + rise, z), (0, 1, 0), (x / rep, z / rep)) for x in (-half * 0.85, half * 0.85)])
    for i in range(n):
        m.quad(inner[i][0], inner[i + 1][0], inner[i + 1][1], inner[i][1])
    return [m]


def models():
    frame, wheel = noria()
    return (
        hopper() + bin_() + chute() + saw_bench() + frame + wheel + flume() + feed_hopper()
        + fish_trap() + switch_box("daylight_switch", False) + switch_box("lever", True)
        + fence() + belt() + belt_drive() + loader("aqueduct_loader") + loader("aqueduct_unloader")
        + gate() + boat()
    )


# Which block each mesh belongs to: the game places every mesh of a part
# under the block's root, and turns a turning one.
BLOCK = {
    "hopper": ["hopper", "hopper_frame"],
    "bin": ["bin", "bin_band"],
    "chute": ["chute", "chute_leg"],
    "saw_bench": ["saw_bench", "saw_blade", "saw_motor"],
    "noria": ["noria_frame"],
    "noria_wheel": ["noria_wheel", "noria_buckets", "noria_axle"],
    "flume": ["flume", "flume_legs"],
    "feed_hopper": ["feed_hopper", "feed_hopper_frame"],
    "fish_trap": ["fish_trap", "fish_trap_stakes"],
    "daylight_switch": ["daylight_switch_post", "daylight_switch", "daylight_switch_cell"],
    "lever": ["lever_post", "lever"],
    "electric_fence": ["electric_fence_post", "electric_fence_wire"],
    "belt": ["belt", "belt_frame"],
    "belt_drive": ["belt_drive", "belt_drive_coil"],
    "aqueduct_loader": ["aqueduct_loader", "aqueduct_loader_band"],
    "aqueduct_unloader": ["aqueduct_unloader", "aqueduct_unloader_band"],
    "aqueduct_gate": ["aqueduct_gate_posts", "aqueduct_gate"],
    "aqueduct_boat": ["aqueduct_boat"],
}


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
        "asset": {"generator": "tools/art/automation_props.py", "version": "2.0"},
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


def table(meshes):
    part = {m: b for b, ms in BLOCK.items() for m in ms}
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", height_m: %.3f),\n'
        % (m.name, part[m.name], m.texture, max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// Early automation's baked models (tools/art/automation_props.py):\n"
        "// each mesh's name in automation_props.glb, the part it is drawn as,\n"
        "// its settlement texture and its height as baked, metres. Written by\n"
        "// the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    files = {OUT / "automation_props.glb": glb(meshes), OUT / "automation_props.ron": table(meshes).encode()}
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
