#!/usr/bin/env python3
"""The maps of the worlds the engine draws, as seen from afar (`intro-cutscene` design 23t).

While the intro cutscene's camera is not near a world, the world is a basic sphere in a map
(design 23c). For Tenebris and the worlds the engine's planet becomes on a visit, the map is made
from the world's own generator, so the sphere seen from afar is the planet the saucer comes down
to: `crates/pbd-core/examples/body_map.rs` lays the biome and altitude of each cell of a 128 x 64
equirectangular grid, and this colours it from the ground tile of the sheet each biome draws from
(`assets/config/world_looks.ron`; Tenebris's own sheets), darker with depth under the sea and
lighter with height. Writes `assets/textures/bodies/map_<name>.png`.

    python3 tools/art/world_maps.py
"""
import os
import re
import struct
import subprocess
import tempfile

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
W, H = 128, 64
TENEBRIS = ("ocean", "beach", "fields", "desert", "jungle", "swamp", "mountains", "tundra")
# name, generator, sheets (None: from world_looks.ron), the sea's colour seen from afar
WORLDS = [
    ("home", 16, TENEBRIS, (38, 74, 112)),
    ("sequoia_v1", 1001, None, (42, 102, 85)),
    ("necromoria_v1", 2001, None, (38, 74, 112)),
    ("solaria_v1", 3001, None, (36, 78, 122)),
    ("metropoline_v1", 4001, None, (38, 74, 112)),
]


def looks():
    text = open(os.path.join(ROOT, "assets/config/world_looks.ron")).read()
    out = {}
    for m in re.finditer(r"generator:\s*(\d+),\s*sheets:\s*\(([^)]*)\)", text):
        out[int(m.group(1))] = tuple(s.strip().strip('"') for s in m.group(2).split(","))
    return out


def ground_colour(sheet):
    """The mean colour of a sheet's ground tile, its (0,0) of a 4 x 4 grid."""
    im = Image.open(os.path.join(ROOT, "assets/tilesets", sheet + ".png")).convert("RGB")
    w, h = im.size
    tile = im.crop((0, 0, w // 4, h // 4)).resize((1, 1), Image.BOX)
    return tile.getpixel((0, 0))


def main():
    sheets_of = looks()
    for name, generator, sheets, sea in WORLDS:
        sheets = sheets or sheets_of[generator]
        palette = [ground_colour(s) for s in sheets]
        with tempfile.TemporaryDirectory() as tmp:
            grid = os.path.join(tmp, "grid.bin")
            subprocess.run(
                ["cargo", "run", "-q", "--profile", "fast", "-p", "pbd-core", "--example", "body_map", "--",
                 str(generator), str(W), str(H), grid],
                cwd=ROOT, check=True)
            data = open(grid, "rb").read()
        im = Image.new("RGB", (W, H))
        for i in range(W * H):
            biome = data[i * 5]
            alt = struct.unpack("<f", data[i * 5 + 1:i * 5 + 5])[0]
            r, g, b = sea if alt < 0 else palette[biome]
            if alt < 0:
                k = max(0.35, 1.0 + alt / 400.0)
            else:
                k = min(1.25, 1.0 + alt / 600.0)
            im.putpixel((i % W, i // W), tuple(min(255, int(c * k)) for c in (r, g, b)))
        out = os.path.join(ROOT, "assets/textures/bodies", f"map_{name}.png")
        im.save(out)
        print("wrote", out)


if __name__ == "__main__":
    main()
