#!/usr/bin/env python3
"""Bake the vortex's tunnel (`intro-cutscene` design 12, 23n and 33):
assets/models/props/vortex.glb and its table vortex.ron.

CLAUDE.md, "Models are baked, not built in code". The tunnel the player
falls down after the dish fires: a tube 6 m round and 100 m long round y,
seen from inside. It carries no painted texture; `assets/shaders/vortex.wgsl`
draws its streaks, its colours and its core (design 33). What flies through
it is the game's own models (design 33), not baked here; the made-up era
stand-ins this file once baked are withdrawn.

    python3 tools/art/vortex_model.py            # write the files
    python3 tools/art/vortex_model.py --check    # fail if either differs
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from saucer_model import Lathe  # noqa: E402
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "vortex.glb"
TABLE = ROOT / "assets" / "models" / "props" / "vortex.ron"


def parts():
    # the texture name is the material's key only; the shader paints it
    return [Lathe("vortex_tunnel", "vortex", None, "tunnel", [(6.0, 50.0), (6.0, -50.0)], 72, 1, 100.0)]


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: %s, height_m: %.3f),\n'
        % (m.name, m.part, m.texture, ('Some("%s")' % m.glow) if m.glow else "None", max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// The vortex's tunnel (tools/art/vortex_model.py): its mesh's name in\n"
        "// vortex.glb, its part, its material key (vortex.wgsl draws it), and its\n"
        "// top, m. Written by the script; do not edit.\n"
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
