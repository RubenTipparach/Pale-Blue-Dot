#!/usr/bin/env python3
"""Bake Tenebris's classic rockets for the vortex (`intro-cutscene` design
33, round 7b): assets/models/props/tenebris_rockets.glb and its table
tenebris_rockets.ron, and their sheets in the settlement set.

The owner, 2026-12-03: "definitely need to show the tenebris classic rockets
and shuttles". The parts are Tenebris JS's own (RubenTipparach/tenebris, MIT,
pinned at cc4dac54a5b1b3bc2dc6146e86f2344310a7df94), as M21's Tenebris tab
draws them: `tools/art/tenebris_ship_art.py` copied their sheets byte for
byte into docs/mockups/ship-tiers/tenebris/ and converted their OBJ models
(`public/models/command_module.obj`, `medium_fuel_tank.obj`,
`medium_rocket_nozzlel.obj`) into `models.js`; the nose module's sheet is
that script's too. This script reads those files, nothing from Tenebris's
checkout, and:

- copies the six sheets the stacks wear into assets/textures/settlement/ as
  `ten_<sheet>.png`, byte for byte, with manifest rows (mapped once a part,
  `repeat_m: 0`);
- stacks three of M21's `TEN_DESIGNS` as `tenColumn` stacks them: each part
  Tenebris's radius-1, 2 m hex prism scaled evenly by the game's cell radius
  (HR = 2.833 / sqrt 3), turned -60 degrees about y so its window face looks
  at the viewer, side columns at `hexXZ(q, r)`:
  - `classic`: Tenebris classic, "ETTTC";
  - `twostage`: the two-stage orbiter, "ETTDVTC";
  - `tricore`: the tri-core heavy, "ETTTTC" between two "ETTTN".

A rocket's meshes are `<rocket>__<sheet>`, y up, its foot at the origin.

    python3 tools/art/tenebris_rockets.py            # write the files
    python3 tools/art/tenebris_rockets.py --check    # fail if any differs
"""

import json
import math
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "docs" / "mockups" / "ship-tiers" / "tenebris"
OUT = ROOT / "assets" / "models" / "props" / "tenebris_rockets.glb"
TABLE = ROOT / "assets" / "models" / "props" / "tenebris_rockets.ron"
TEX = ROOT / "assets" / "textures" / "settlement"
MANIFEST = TEX / "manifest.ron"

HW = 2.833
HR = HW / math.sqrt(3)
# M21's TEN_PART: a letter's model and sheet
PART = {
    "E": ("engine", "medium_engine"),
    "V": ("engine", "vacuum_engine"),
    "T": ("tank", "medium_fuel_tank"),
    "D": ("tank", "stage_separator"),
    "C": ("capsule", "command_module"),
    "N": ("capsule", "nose_module"),
}
ROCKETS = [
    ("classic", [(0, 0, "ETTTC")]),
    ("twostage", [(0, 0, "ETTDVTC")]),
    ("tricore", [(0, 0, "ETTTTC"), (1, 0, "ETTTN"), (-1, 0, "ETTTN")]),
]


class Mesh:
    def __init__(self, name, texture, part):
        self.name, self.texture, self.part, self.glow = name, texture, part, None
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []


def models():
    text = (SRC / "models.js").read_text()
    return json.loads(text[text.index("{"):text.rindex("}") + 1])


def bake():
    geo = models()
    turn = -math.pi / 3
    c, s = math.cos(turn), math.sin(turn)

    def rot(x, z):
        # three.js's rotation.y: x' = x cos + z sin, z' = -x sin + z cos
        return x * c + z * s, -x * s + z * c

    out = []
    for name, cols in ROCKETS:
        meshes = {}
        for q, r, parts in cols:
            cx, cz = HW * (q + r / 2), HR * 1.5 * r
            y = 0.0
            for ch in parts:
                model, sheet = PART[ch]
                g = geo[model]
                m = meshes.setdefault(sheet, Mesh("%s__ten_%s" % (name, sheet), "ten_" + sheet, name))
                p, n, u = g["p"], g["n"], g["u"]
                for k in range(len(p) // 3):
                    px, py, pz = p[3 * k] * HR, p[3 * k + 1] * HR, p[3 * k + 2] * HR
                    rx, rz = rot(px, pz)
                    nx, nz = rot(n[3 * k], n[3 * k + 2])
                    m.pos.append((round(rx + cx, 5), round(py + y, 5), round(rz + cz, 5)))
                    m.nrm.append((round(nx, 5), round(n[3 * k + 1], 5), round(nz, 5)))
                    m.uv.append((round(u[2 * k], 5), round(1.0 - u[2 * k + 1], 5)))  # three.js v up, glTF v down
                    m.idx.append(len(m.pos) - 1)
                y += 2 * HR
        out += sorted(meshes.values(), key=lambda m: m.name)
    return out


def sheets():
    return sorted({sheet for _, sheet in PART.values()})


def table(ms):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: None, height_m: %.3f),\n'
        % (m.name, m.part, m.texture, max(p[1] for p in m.pos))
        for m in ms
    )
    return (
        "// Tenebris's classic rockets (tools/art/tenebris_rockets.py; Tenebris JS, MIT, cc4dac54):\n"
        "// each mesh's name in tenebris_rockets.glb, its rocket, its sheet and its top, m.\n"
        "// Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def manifest_text(text):
    from PIL import Image

    def size(s):
        return Image.open(SRC / (s + ".png")).size

    rows = "".join(
        "    (name: \"ten_%s\", width: %d, height: %d, repeat_m: 0.0),\n" % ((s,) + size(s)) for s in sheets()
    )
    # in place where they stand, so the other scripts' rows keep their order
    lines = text.splitlines(keepends=True)
    mine = [k for k, line in enumerate(lines) if line.startswith('    (name: "ten_')]
    if mine:
        rest = [line for k, line in enumerate(lines) if k not in mine]
        return "".join(rest[:mine[0]]) + rows + "".join(rest[mine[0]:])
    at = text.rindex("  ],")
    return text[:at] + rows + text[at:]


def main():
    check = "--check" in sys.argv
    ms = bake()
    data, text = glb(ms), table(ms)
    bad = []
    for s in sheets():
        src, dst = SRC / (s + ".png"), TEX / ("ten_%s.png" % s)
        if check:
            if not dst.exists() or dst.read_bytes() != src.read_bytes():
                bad.append(dst)
        else:
            dst.write_bytes(src.read_bytes())
    man = MANIFEST.read_text()
    want = manifest_text(man)
    if check:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            bad.append(OUT)
        if want != man:
            bad.append(MANIFEST)
        if bad:
            sys.exit("differs: %s" % ", ".join(str(p.relative_to(ROOT)) for p in bad))
        return
    OUT.write_bytes(data)
    TABLE.write_text(text)
    MANIFEST.write_text(want)
    print(OUT.relative_to(ROOT), len(data), "bytes,", len(ms), "meshes")


if __name__ == "__main__":
    main()
