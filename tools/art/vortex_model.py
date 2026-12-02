#!/usr/bin/env python3
"""Bake the vortex of technology (`intro-cutscene` design 12; design 23n):
assets/models/props/vortex.glb and its table vortex.ron.

CLAUDE.md, "Models are baked, not built in code". The tunnel the player
falls down after the dish fires, and stand-ins for the eras' machines the
game has no baked model of yet, each one lathed form in the game's own
textures (the first tools' era flies the game's own baked props):

- vortex_tunnel (part `tunnel`): a tube 6 m round and 100 m long round y,
  seen from inside, its streaks painted (`vortex_streaks`, saucer_art.py);
- era 1, mass transport: airship (an envelope of sailcloth);
- era 2, flight and industry: coal_plant (a brick chimney), refinery (an
  iron tank and column);
- era 3, nuclear and rocketry: reactor (a cooling tower), rocket;
- era 4, space: station (a ring), fusion_ship (a hull with its drive bell).

The car, the steam train, the sailing ship, the aeroplane, the jet and
the antimatter ship come from `vortex_machines.py` (design 23r): turned
shapes laid, stretched and swept into place, a mesh a texture, named
`<machine>__<texture>`. Each machine's largest size is 1 m; the game
scales it.

    python3 tools/art/vortex_model.py            # write the files
    python3 tools/art/vortex_model.py --check    # fail if either differs
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from saucer_model import Lathe  # noqa: E402
from wall_props import glb  # noqa: E402
from vortex_machines import machines  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "vortex.glb"
TABLE = ROOT / "assets" / "models" / "props" / "vortex.ron"


def ellipse(rx, ry, cy, n=12):
    """Half an ellipse from the bottom pole to the top, round y."""
    return [(rx * math.sin(math.pi * i / n), cy - ry * math.cos(math.pi * i / n)) for i in range(n + 1)]


def torus(r, t, n=12):
    return [(r + t * math.cos(2 * math.pi * i / n), t * math.sin(2 * math.pi * i / n)) for i in range(n + 1)]


def tower(n=10):
    """A cooling tower's waist: a hyperboloid, wider at its foot."""
    pts = []
    for i in range(n + 1):
        y = i / n
        pts.append((0.32 + 0.14 * ((y - 0.7) / 0.7) ** 2, y))
    return list(reversed(pts))


PARTS = [
    # name, texture, part (the era), profile, u repeats, v metres
    ("vortex_tunnel", "vortex_streaks", "tunnel", [(6.0, 50.0), (6.0, -50.0)], 6, 25.0),
    ("airship", "sailcloth", "era1", ellipse(0.17, 0.5, 0.5), 4, 0.5),
    ("coal_plant", "brick", "era2", [(0.0, 1.0), (0.09, 1.0), (0.1, 0.95), (0.14, 0.0)], 4, 0.5),
    ("refinery", "iron", "era2", [(0.0, 0.62), (0.3, 0.6), (0.32, 0.55), (0.32, 0.0)], 6, 0.5),
    ("reactor", "fieldstone", "era3", tower(), 6, 0.5),
    ("rocket", "iron", "era3", [(0.0, 1.0), (0.05, 0.9), (0.08, 0.75), (0.08, 0.12), (0.14, 0.0)], 4, 0.5),
    ("station", "iron", "era4", torus(0.42, 0.07), 12, 0.3),
    ("fusion_ship", "alien_panel", "era4", [(0.0, 1.0), (0.07, 0.85), (0.1, 0.3), (0.06, 0.2), (0.16, 0.0)], 4, 0.5),
]


# M41's eras' order (tech-kit.js `TECH.ERAS`): each era's machines fly in this order
ORDER = ["vortex_tunnel", "car", "steam_train", "sailing_ship", "airship", "aeroplane", "jet", "coal_plant",
         "refinery", "reactor", "rocket", "station", "fusion_ship", "antimatter_ship"]


def parts():
    out = []
    for name, texture, part, profile, u, v in PARTS:
        segments = 72 if part == "tunnel" else 32
        out.append(Lathe(name, texture, None, part, profile, segments, u, v))
    out += machines()
    return sorted(out, key=lambda m: ORDER.index(m.name.split("__")[0]))


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: %s, height_m: %.3f),\n'
        % (m.name, m.part, m.texture, ('Some("%s")' % m.glow) if m.glow else "None", max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// The vortex of technology (tools/art/vortex_model.py): each mesh's name in\n"
        "// vortex.glb, its part (`tunnel`, or the era it flies with), its settlement\n"
        "// texture, and its top, m. Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = parts()
    data, text = glb(meshes), table(meshes)
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            sys.exit("differs: %s" % OUT)
        return
    OUT.write_bytes(data)
    TABLE.write_text(text)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
