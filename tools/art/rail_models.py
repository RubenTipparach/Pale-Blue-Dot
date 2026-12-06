#!/usr/bin/env python3
"""Bake the railway's cars, wheels and buffer stop (`land-transport` design
21): assets/models/props/rail_props.glb and its table rail_props.ron.

CLAUDE.md, "Models are baked, not built in code". The track itself spans
two points and is generated in code (`pbd_core::rail::span`); everything
that stands or runs on it is baked here. M38 (docs/mockups/land-transport.html,
approved by the owner on 2026-11-22) is the design: the tank engine is its
`locoCar`, the coach its `coachCar`, the wagon its `wagonCar`, piece by
piece, at its sizes, in its paints (`lt_*`) and the game's own `boards`,
`plank`, `timber` and `iron`. As `land_transport_models.py` does, every box
is a chamfered block and every round part is turned, smooth round its axis.

What differs from the vortex's `tank_engine` in land_transport.glb:

- the wheels are not part of a car. A wheelset (two wheels on their axle)
  is its own model, turned round the origin, so the game spins it by its
  transform: `rail_wheel_drive` (0.42 m) and `rail_wheel_carry` (0.30 m);
- a car's origin is on the rail's top between its axles, facing +x;
- the wagon is empty (its load is its hold, not a model) and M38's seated
  driver is left out.

A car's meshes are `<car>__<texture>`.

    python3 tools/art/rail_models.py            # write the files
    python3 tools/art/rail_models.py --check    # fail if either differs
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from land_transport_models import ALONG_Z, REPEAT_M, Machine, unit  # noqa: E402
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "rail_props.glb"
TABLE = ROOT / "assets" / "models" / "props" / "rail_props.ron"

# The rails' inner faces are `rail.ron`'s gauge apart; a wheel runs on each.
HALF_GAUGE_M = 0.5


def wheelset(name, r):
    """Two wheels and their axle, the axle along z through the origin."""
    g = Machine(name)
    for z in (-HALF_GAUGE_M, HALF_GAUGE_M):
        g.wheel(r, 0.1, "lt_trainwheel", "iron", 0.0, 0.0, z)
    e = 0.02
    hl = HALF_GAUGE_M - 0.03
    prof = [(0.0, -hl), (0.06 - e, -hl), (0.06, -hl + e), (0.06, hl - e), (0.06 - e, hl), (0.0, hl)]
    g.lathe("iron", prof, ALONG_Z, (0.0, 0.0, 0.0), 12)
    return g


def buffers(g, x, y):
    """A buffer beam's two buffers, pointing out from the car's end."""
    for z in (-0.55, 0.55):
        g.cyl_x("iron", 0.08, 0.2, x + math.copysign(0.15, x), y, z, 8)


def arched_roof(g, tex, length, half_w, rise, y):
    """A roof arched across the car, smooth over its curve, hard at its two
    ends (M38's half cylinder, flattened)."""
    n = 14
    hl = length / 2
    pos, nrm, uv, idx = [], [], [], []
    for k in range(n + 1):
        a = math.pi * k / n
        z, h = half_w * math.cos(a), rise * math.sin(a)
        nn = unit((0.0, math.sin(a) / rise, math.cos(a) / half_w))
        for x in (-hl, hl):
            pos.append((x, y + h, z))
            nrm.append(nn)
            uv.append((x / REPEAT_M, half_w * a / REPEAT_M))
    for k in range(n):
        a, b, c, d = 2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3
        idx += [a, b, c, b, d, c]
    for side in (-1, 1):
        base = len(pos)
        nn = (float(side), 0.0, 0.0)
        pos.append((side * hl, y, 0.0))
        nrm.append(nn)
        uv.append((0.0, 0.0))
        for k in range(n + 1):
            a = math.pi * k / n
            z, h = half_w * math.cos(a), rise * math.sin(a)
            pos.append((side * hl, y + h, z))
            nrm.append(nn)
            uv.append((z / REPEAT_M, h / REPEAT_M))
        for k in range(n):
            tri = [base, base + 2 + k, base + 1 + k] if side > 0 else [base, base + 1 + k, base + 2 + k]
            idx += tri
    # an eave under the arch, so the roof has a thickness where it overhangs
    g.mesh(tex).add(pos, nrm, uv, idx)
    g.bx(tex, length, 0.05, 2 * half_w, 0.0, y - 0.02, 0.0)


def engine():
    """M38's `locoCar` without its wheels: the metre-gauge tank engine."""
    g = Machine("rail_engine")
    for z in (-0.57, 0.57):
        g.bx("iron", 2.3, 0.06, 0.04, 0, 0.42, z)
    g.bx("lt_black", 4.8, 0.3, 1.5, 0, 0.75, 0)
    for x in (-2.5, 2.5):
        g.bx("lt_red", 0.12, 0.35, 1.7, x, 0.78, 0)
        buffers(g, x, 0.78)
    g.cyl_x("lt_green", 0.58, 2.6, 0.75, 1.5, 0, 16)
    g.cyl_x("lt_black", 0.62, 0.55, 2.2, 1.5, 0, 16)
    g.cyl("lt_black", 0.15, 0.85, 2.2, 1.95, 0, 0.2, 12)
    g.cyl("lt_brass", 0.22, 0.45, 0.85, 1.95, 0, 0.16, 12)
    for z in (-0.64, 0.64):
        g.bx("lt_green", 2.1, 0.85, 0.36, 0.55, 1.33, z)
    g.bx("lt_green", 1.45, 1.6, 1.6, -1.55, 1.7, 0)
    for z in (-0.81, 0.81):
        g.bx("lt_glass", 0.5, 0.5, 0.02, -1.35, 2.1, z)
    g.bx("lt_glass", 0.02, 0.4, 0.5, -0.82, 2.15, 0.4)
    g.bx("lt_glass", 0.02, 0.4, 0.5, -0.82, 2.15, -0.4)
    arched_roof(g, "lt_roof", 1.65, 0.9, 0.14, 2.52)
    g.bx("lt_coal", 0.5, 0.6, 1.2, -2.25, 1.2, 0)
    # The lamp on the smokebox door (design 30): the light is cast from
    # its glass, `rail::fx::LAMP`.
    g.cyl_x("lt_brass", 0.11, 0.2, 2.56, 1.95, 0, 8)
    g.bx("lt_glass", 0.02, 0.16, 0.16, 2.67, 1.95, 0)
    return g


def coach():
    """M38's `coachCar` without its wheels: a maroon coach on two bogies."""
    g = Machine("rail_coach")
    for x in (-1.5, 1.5):
        g.bx("lt_black", 1.3, 0.2, 1.2, x, 0.42, 0)
    g.bx("lt_black", 4.5, 0.2, 1.5, 0, 0.6, 0)
    g.bx("lt_oxide", 4.4, 1.55, 1.78, 0, 1.47, 0)
    g.bx("lt_canvas", 4.42, 0.1, 1.8, 0, 1.72, 0)
    arched_roof(g, "lt_roof", 4.5, 0.95, 0.3, 2.26)
    for z in (-0.9, 0.9):
        for k in range(4):
            g.bx("lt_glass", 0.7, 0.5, 0.02, -1.5 + k, 1.95, z)
    for x in (-2.27, 2.27):
        buffers(g, x, 0.62)
    return g


def wagon():
    """M38's `wagonCar` without its wheels and its load: an open wagon."""
    g = Machine("rail_wagon")
    g.bx("lt_black", 3.9, 0.2, 1.4, 0, 0.6, 0)
    g.bx("boards", 3.8, 0.08, 1.7, 0, 0.74, 0)
    for z in (-0.85, 0.85):
        g.bx("boards", 3.8, 0.8, 0.06, 0, 1.15, z)
        for x in (-1.3, 0.0, 1.3):
            g.bx("iron", 0.08, 0.84, 0.03, x, 1.15, z + math.copysign(0.035, z))
    for x in (-1.9, 1.9):
        g.bx("boards", 0.06, 0.8, 1.7, x, 1.15, 0)
        buffers(g, x + math.copysign(0.12, x), 0.62)
    return g


def buffer_stop():
    """The end of a track: two raked timber posts, a beam across them at
    buffer height and a red board. Its origin is on the rail's top at the
    track's end, +x the way a train comes from."""
    g = Machine("buffer_stop")
    for z in (-0.5, 0.5):
        g.bx("timber", 0.18, 1.1, 0.18, 0.0, 0.5, z)
        g.bx("timber", 0.14, 1.25, 0.14, -0.42, 0.45, z, 0, 0, -0.75)
        g.bx("iron", 0.2, 0.05, 0.2, 0.0, 0.02, z)
    g.bx("timber", 0.22, 0.26, 1.7, 0.06, 0.78, 0)
    g.bx("lt_red", 0.05, 0.2, 1.5, 0.19, 0.78, 0)
    return g


def meshes():
    out = []
    for machine in (
        engine(),
        coach(),
        wagon(),
        wheelset("rail_wheel_drive", 0.42),
        wheelset("rail_wheel_carry", 0.30),
        buffer_stop(),
    ):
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
        "// The railway's cars, wheelsets and buffer stop (tools/art/rail_models.py):\n"
        "// each mesh's name in rail_props.glb, its model, its settlement texture\n"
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
