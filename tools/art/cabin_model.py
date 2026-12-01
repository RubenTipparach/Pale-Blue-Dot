#!/usr/bin/env python3
"""Bake the aliens' cabin (`intro-cutscene` design 7 and 19; design 23i):
assets/models/props/cabin.glb and its table cabin.ron.

CLAUDE.md, "Models are baked, not built in code": M41's round cabin under
the dome (docs/mockups/intro-cutscene/kits.js, `K.cabin`), 6 m out and
3.4 m to the dome's spring, each part one surface of revolution round y,
seen from inside:

- cabin_wall: the ring of wall panels, the alien panel's ribs with a round
  window in every other one, painted in (`cabin_wall`, saucer_art.py);
- cabin_dome: the ribbed dome over it, a flattened quarter ellipse;
- cabin_floor: the floor's plates, from the beam well's lip to the wall;
- cabin_well: the beam well in the floor's middle, lit;
- cabin_console: the curved desk across the cabin from the well, at -z;
- cabin_glyphs: the desk's sloped top, its glyphs lit;
- cabin_halo: the lit ring round the dome's crown;
- cabin_dish (part `dish`): the knowledge dish (design 11), one lathed form,
  its arm, bowl and emitter in one profile, M41's at 0.6 scale, its top at
  the arm's end (y 0 at the emitter's tip is -0.34);
- cabin_dish_ring (part `dish_ring`): a charge ring, 1 m across, scaled by
  the game as it charges;
- cabin_hatch (part `hatch`): the lit disc of the hatch in the dome the dish
  drops through.

The player stands at +z by the well facing -z, the aliens between them and
the console. Normals face into the room and are smooth but at creases.

    python3 tools/art/cabin_model.py            # write the files
    python3 tools/art/cabin_model.py --check    # fail if either differs

y up, the floor at y 0. Deterministic.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from saucer_model import Lathe  # noqa: E402
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "cabin.glb"
TABLE = ROOT / "assets" / "models" / "props" / "cabin.ron"

RAD, HT, DOME_H = 6.0, 3.4, 2.7


def dome_profile(n=10):
    """From the crown down to the spring: inward normals."""
    pts = []
    for i in range(n + 1):
        a = 0.5 * math.pi * i / n
        pts.append((RAD * math.sin(a), HT + DOME_H * math.cos(a)))
    return pts


def ring_profile(r, y, rad=0.06, n=8):
    return [(r + rad * math.cos(2 * math.pi * i / n), y + rad * math.sin(2 * math.pi * i / n)) for i in range(n + 1)]


DISH = [(r * 0.6, y * 0.6) for r, y in [
    (0, 7.4), (0.11, 7.4), (0.11, 1.0), (0.16, 0.9), (0.09, 0.8), (0.09, 0.3), (0.3, 0.18), (0.62, 0.02),
    (0.8, -0.16), (0.76, -0.2), (0.5, -0.08), (0.22, 0.02), (0.08, 0.0), (0.06, -0.2), (0.03, -0.5), (0, -0.56)]]

DESK = [(3.4, 0.0), (4.1, 0.0), (4.2, 0.9), (3.5, 1.05), (3.4, 0.0)]
GLYPHS = [(4.21, 0.915), (3.505, 1.065)]
ARC = (-0.5 * math.pi - 0.35 * math.pi, 0.7 * math.pi)


def parts():
    return [
        Lathe("cabin_wall", "cabin_wall", None, "hull", [(RAD, HT), (RAD, 0.0)], 72, 6, HT, v_from_end=True),
        Lathe("cabin_dome", "alien_panel", None, "hull", dome_profile(), 72, 18, 2.0),
        Lathe("cabin_floor", "cabin_floor", None, "hull", [(RAD, 0.0), (0.9, 0.0)], 72, 20, 1.6),
        Lathe("cabin_well", "alien_panel", "alien_panel", "hull",
              [(0.9, 0.0), (0.85, -0.05), (0.85, -0.6), (0.0, -0.6)], 32, 4, 2.0),
        Lathe("cabin_console", "alien_panel", None, "hull", DESK, 40, 6, 2.0, arc=ARC),
        Lathe("cabin_glyphs", "alien_glyph", "alien_glyph", "hull", GLYPHS, 40, 10, 0.75, arc=ARC),
        Lathe("cabin_halo", "alien_panel", "alien_panel", "hull", ring_profile(3.72, HT + 1.6), 64, 16, 0.4),
        Lathe("cabin_dish", "alien_panel", None, "dish", DISH, 40, 4, 1.0),
        Lathe("cabin_dish_ring", "alien_panel", "alien_panel", "dish_ring", ring_profile(0.5, 0.0, 0.012), 40, 4, 0.1),
        Lathe("cabin_hatch", "alien_panel", "alien_panel", "hatch", [(0.5, HT + 2.55), (0.0, HT + 2.55)], 32, 2, 1.0),
    ]


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: %s, height_m: %.3f),\n'
        % (m.name, m.part, m.texture, ('Some("%s")' % m.glow) if m.glow else "None", max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// The aliens' cabin (tools/art/cabin_model.py): each mesh's name in\n"
        "// cabin.glb, its part, its settlement texture, its emissive map if it is\n"
        "// lit, and its top, metres. Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = parts()
    data, text = glb(meshes), table(meshes)
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            sys.exit("differs: %s" % OUT)
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(data)
    TABLE.write_text(text)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
