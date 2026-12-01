#!/usr/bin/env python3
"""Tenebris JS's rocket parts for the ship-tiers mockup's Tenebris tab (M21).

The owner, 2026-12-01: "I'd like our spaceship designs to look CLOSER to
TENEBRIS JS spaceships designs". Tenebris JS (RubenTipparach/tenebris, MIT,
pinned at ef9865166349c7a3c4ae09acdd20640daf85b4fd) builds its rockets from
three hex-prism models stacked in 2 m segments: a command module, a medium
fuel tank and a medium engine, each with a 64 px pixel texture. This script:

- copies those textures and the launch tower's byte for byte into
  docs/mockups/ship-tiers/tenebris/;
- paints one new texture, `nose_module.png`, the command module's sheet with
  its blue window filled with the hull's own panel grey, for side cores and
  outer columns that carry no crew;
- converts the three OBJ models to `models.js` (flat triangle lists with
  their own UVs and normals), so the page draws Tenebris's own geometry.

Usage: tools/art/tenebris_ship_art.py <tenebris checkout>
"""

import json
import shutil
import sys
from pathlib import Path

from PIL import Image

PIN = "ef9865166349c7a3c4ae09acdd20640daf85b4fd"
OUT = Path(__file__).resolve().parents[2] / "docs/mockups/ship-tiers/tenebris"

COPIES = {
    "public/textures/rocket_parts/command_module.png": "command_module.png",
    "public/textures/rocket_parts/command_module_face.png": "command_module_face.png",
    "public/textures/rocket_parts/medium_fuel_tank.png": "medium_fuel_tank.png",
    "public/textures/rocket_parts/medium_fuel_tank_face.png": "medium_fuel_tank_face.png",
    "public/textures/rocket_parts/medium_engine.png": "medium_engine.png",
    "public/textures/rocket_parts/medium_engine_face.png": "medium_engine_face.png",
    "public/textures/technology/launch_tower.png": "launch_tower.png",
    "public/textures/technology/launch_tower_face.png": "launch_tower_face.png",
}
MODELS = {
    "capsule": "public/models/command_module.obj",
    "tank": "public/models/medium_fuel_tank.obj",
    "engine": "public/models/medium_rocket_nozzlel.obj",
}


def nose(src: Path, dst: Path) -> None:
    """The command module's sheet with its window painted out in panel grey."""
    im = Image.open(src).convert("RGBA")
    px = im.load()
    # The hull's mid panel grey, the commonest opaque grey on the sheet.
    counts = {}
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a > 200 and abs(r - g) < 8 and abs(g - b) < 8 and 110 < r < 200:
                counts[(r, g, b, a)] = counts.get((r, g, b, a), 0) + 1
    grey = max(counts, key=counts.get)
    # The window sits on the cone's front face, the sheet's top-right panel
    # (x 38-63, y 0-23); the hex end caps' blue frames below it stay.
    for y in range(24):
        for x in range(38, im.width):
            r, g, b, a = px[x, y]
            if a > 0 and b > r + 40 and b > g + 20:
                px[x, y] = grey
    im.save(dst)


def obj_to_tris(path: Path) -> dict:
    v, vt, vn = [], [], []
    pos, uv, nor = [], [], []
    for line in path.read_text().splitlines():
        p = line.split()
        if not p:
            continue
        if p[0] == "v":
            v.append([float(c) for c in p[1:4]])
        elif p[0] == "vt":
            vt.append([float(c) for c in p[1:3]])
        elif p[0] == "vn":
            vn.append([float(c) for c in p[1:4]])
        elif p[0] == "f":
            corners = []
            for c in p[1:]:
                i = c.split("/")
                corners.append(
                    (int(i[0]) - 1, int(i[1]) - 1 if len(i) > 1 and i[1] else None, int(i[2]) - 1 if len(i) > 2 else None)
                )
            for k in range(1, len(corners) - 1):
                for vi, ti, ni in (corners[0], corners[k], corners[k + 1]):
                    pos += [round(c, 5) for c in v[vi]]
                    uv += [round(c, 5) for c in (vt[ti] if ti is not None else [0, 0])]
                    nor += [round(c, 4) for c in (vn[ni] if ni is not None else [0, 1, 0])]
    return {"p": pos, "u": uv, "n": nor}


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    src = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    for a, b in COPIES.items():
        shutil.copyfile(src / a, OUT / b)
    nose(src / "public/textures/rocket_parts/command_module.png", OUT / "nose_module.png")
    models = {k: obj_to_tris(src / p) for k, p in MODELS.items()}
    (OUT / "models.js").write_text(
        "// Tenebris JS's rocket part models (RubenTipparach/tenebris @ "
        + PIN[:10]
        + ", public/models), as triangle lists:\n"
        "// written by tools/art/tenebris_ship_art.py. Each is a hex prism 2 m tall, radius 1.\n"
        "window.TEN_MODELS = " + json.dumps(models, separators=(",", ":")) + ";\n"
    )
    (OUT / "README.md").write_text(
        "# Tenebris JS rocket parts\n\n"
        "Copied byte for byte from [RubenTipparach/tenebris](https://github.com/RubenTipparach/tenebris)"
        f" at `{PIN}` (MIT) by `tools/art/tenebris_ship_art.py`:\n\n"
        + "".join(f"- `{b}`: `{a}`\n" for a, b in COPIES.items())
        + "\nMade here by the same script:\n\n"
        "- `nose_module.png`: `command_module.png` with its blue window painted in the hull's panel grey.\n"
        "- `models.js`: `public/models/command_module.obj`, `medium_fuel_tank.obj` and"
        " `medium_rocket_nozzlel.obj` as triangle lists with their own UVs and normals.\n"
    )
    print("wrote", OUT)


if __name__ == "__main__":
    main()
