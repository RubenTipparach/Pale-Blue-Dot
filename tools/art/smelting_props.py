#!/usr/bin/env python3
"""Bake advanced smelting's station models (`advanced-smelting` task 2.1d):
assets/models/props/smelting_props.glb and its table smelting_props.ron.

CLAUDE.md, "Models are baked, not built in code": the coke oven, the blast
furnace, the advanced blast furnace, the rolling mill, the glass kiln, the
loom and the tar kiln are made once by this script and loaded by the game,
which only places them on their cells.

    python3 tools/art/smelting_props.py            # write the files
    python3 tools/art/smelting_props.py --check    # fail if they differ

Each model is a few meshes, each in one of the settlement set's textures
(brick, fieldstone, iron, timber, plank, cloth, barrel), sampled nearest and
laid at the manifest's `repeat_m`, so its texels match the walls beside it;
its detail (courses, grain, rivets) is the texture's. Round bodies are
smooth round their curves and hard only at real creases. Every model stands
on its foot at the origin, +y up and +z its front, inside its cell.
Deterministic: fixed numbers, sorted JSON keys.
"""

import json
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from automation_props import bevel_box  # noqa: E402
from wall_props import Mesh, cap, post, round_body  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props"


def dome(m, r, h, base=0.0, steps=6, x=0.0, z=0.0, sides=16, top=0.0):
    """A beehive: a round body whose radius falls from `r` at its foot to
    `top` at its crown, `h` above, on a sine, smooth all round."""
    import math

    rings = []
    for i in range(steps + 1):
        t = i / steps
        rings.append((base + h * t, top + (r - top) * math.cos(t * math.pi / 2)))
    round_body(m, rings, sides, x=x, z=z)
    if top > 0:
        cap(m, base + h, top, sides, up=True, x=x, z=z)


def coke_oven():
    """A brick beehive on a fieldstone plinth, an iron door at its front
    and a short flue at its crown."""
    body = Mesh("coke_oven", "brick")
    dome(body, 0.95, 1.35, base=0.18, top=0.12)
    plinth = Mesh("coke_oven_plinth", "fieldstone")
    round_body(plinth, [(0.0, 1.05), (0.18, 1.02)], 16)
    cap(plinth, 0.18, 1.02, 16, up=True)
    door = Mesh("coke_oven_door", "iron")
    bevel_box(door, 0.0, 0.86, 0.28, 0.05, 0.22, 0.78, 0.04)
    flue = Mesh("coke_oven_flue", "brick")
    round_body(flue, [(1.4, 0.14), (1.75, 0.12)], 10)
    cap(flue, 1.75, 0.12, 10, up=True)
    return [body, plinth, door, flue]


def blast_furnace():
    """A tapered fieldstone stack, banded in iron, a hand bellows of planks
    at its foot."""
    stack = Mesh("blast_furnace", "fieldstone")
    round_body(stack, [(0.0, 0.85), (0.3, 0.82), (1.9, 0.5), (2.2, 0.46)], 12)
    cap(stack, 2.2, 0.46, 12, up=True)
    bands = Mesh("blast_furnace_bands", "iron")
    for h in (0.6, 1.4):
        r = 0.85 - (h - 0.3) * 0.2 + 0.03
        round_body(bands, [(h, r), (h + 0.08, r - 0.01)], 12)
    bellows = Mesh("blast_furnace_bellows", "plank")
    bevel_box(bellows, 0.0, 0.95, 0.24, 0.3, 0.1, 0.42, 0.05)
    for x in (-0.18, 0.18):
        post(bellows, x, 1.15, 0.03, 0.0, 0.1, 0.3)
    return [stack, bands, bellows]


def advanced_blast_furnace():
    """A tall brick-lined stack with two iron hot-blast stoves beside it,
    domed, and the blowers' housing at the back."""
    stack = Mesh("adv_blast_furnace", "brickdark")
    round_body(stack, [(0.0, 0.62), (0.4, 0.6), (2.6, 0.38), (3.0, 0.36)], 14)
    cap(stack, 3.0, 0.36, 14, up=True)
    stoves = Mesh("adv_blast_furnace_stoves", "iron")
    for x in (-0.85, 0.85):
        round_body(stoves, [(0.0, 0.3), (1.9, 0.3)], 14, x=x, z=-0.2)
        dome(stoves, 0.3, 0.3, base=1.9, steps=4, x=x, z=-0.2, sides=14, top=0.04)
    blower = Mesh("adv_blast_furnace_blower", "iron")
    bevel_box(blower, 0.0, -0.95, 0.32, 0.18, 0.0, 0.55, 0.06)
    return [stack, stoves, blower]


def rolling_mill():
    """Two iron housings on a timber bed carrying a pair of rolls across,
    one over the other, and the motor at the side."""
    bed = Mesh("rolling_mill_bed", "timber")
    bevel_box(bed, 0.0, 0.0, 1.0, 0.45, 0.0, 0.3, 0.06)
    housings = Mesh("rolling_mill_housings", "iron")
    for x in (-0.6, 0.6):
        bevel_box(housings, x, 0.0, 0.1, 0.32, 0.3, 1.35, 0.04)
    rolls = Mesh("rolling_mill_rolls", "iron")
    for y in (0.68, 1.02):
        round_body(rolls, [(-0.55, 0.16), (0.55, 0.16)], 16, x=y, axis="x")
    motor = Mesh("rolling_mill_motor", "iron")
    round_body(motor, [(0.72, 0.18), (1.05, 0.18)], 14, x=0.5, axis="x")
    cap(motor, 1.05, 0.18, 14, up=True, x=0.5, axis="x")
    return [bed, housings, rolls, motor]


def glass_kiln():
    """A buff brick dome, wider and lower than the coke oven's, with an
    iron flue and a mouth at its front."""
    body = Mesh("glass_kiln", "brickbuff")
    dome(body, 0.9, 1.15, base=0.0, top=0.16)
    mouth = Mesh("glass_kiln_mouth", "iron")
    bevel_box(mouth, 0.0, 0.84, 0.24, 0.05, 0.2, 0.55, 0.04)
    flue = Mesh("glass_kiln_flue", "iron")
    round_body(flue, [(1.1, 0.13), (1.7, 0.11)], 12)
    cap(flue, 1.7, 0.11, 12, up=True)
    return [body, mouth, flue]


def loom():
    """A timber frame: four posts, the beams across, the breast beam at
    the front and the warp of cloth stretched between."""
    frame = Mesh("loom", "timber")
    for x in (-0.65, 0.65):
        for z in (-0.35, 0.35):
            post(frame, x, z, 0.05, 0.0, 1.45 if z < 0 else 0.9, 0.3)
    for z, h in ((-0.35, 1.4), (0.35, 0.86), (-0.35, 0.1), (0.35, 0.1)):
        bevel_box(frame, 0.0, z, 0.7, 0.04, h - 0.04, h + 0.04, 0.02)
    warp = Mesh("loom_warp", "cloth")
    v = [
        warp.vert((-0.6, 1.36, -0.33), (0, 0.6, 1), (0.0, 0.0)),
        warp.vert((0.6, 1.36, -0.33), (0, 0.6, 1), (1.0, 0.0)),
        warp.vert((0.6, 0.86, 0.33), (0, 0.6, 1), (1.0, 1.0)),
        warp.vert((-0.6, 0.86, 0.33), (0, 0.6, 1), (0.0, 1.0)),
    ]
    warp.quad(v[0], v[1], v[2], v[3])
    back = [warp.vert(warp.pos[i], (0, -0.6, -1), warp.uv[i]) for i in v]
    warp.quad(back[0], back[3], back[2], back[1])
    return [frame, warp]


def tar_kiln():
    """A fieldstone cone over the burn, with a barrel at its foot to take
    the tar."""
    cone = Mesh("tar_kiln", "fieldstone")
    round_body(cone, [(0.0, 0.9), (0.2, 0.86), (1.3, 0.3), (1.45, 0.2)], 12)
    cap(cone, 1.45, 0.2, 12, up=True)
    barrel = Mesh("tar_kiln_barrel", "barrel")
    round_body(barrel, [(0.0, 0.2), (0.25, 0.24), (0.5, 0.2)], 12, x=0.0, z=1.05)
    cap(barrel, 0.5, 0.2, 12, up=True, x=0.0, z=1.05)
    return [cone, barrel]


def models():
    return (
        coke_oven() + blast_furnace() + advanced_blast_furnace() + rolling_mill()
        + glass_kiln() + loom() + tar_kiln()
    )


# Which block each mesh belongs to: the game places every mesh of a part
# under the block's root.
BLOCK = {
    "coke_oven": ["coke_oven", "coke_oven_plinth", "coke_oven_door", "coke_oven_flue"],
    "blast_furnace": ["blast_furnace", "blast_furnace_bands", "blast_furnace_bellows"],
    "advanced_blast_furnace": ["adv_blast_furnace", "adv_blast_furnace_stoves", "adv_blast_furnace_blower"],
    "rolling_mill": ["rolling_mill_bed", "rolling_mill_housings", "rolling_mill_rolls", "rolling_mill_motor"],
    "glass_kiln": ["glass_kiln", "glass_kiln_mouth", "glass_kiln_flue"],
    "loom": ["loom", "loom_warp"],
    "tar_kiln": ["tar_kiln", "tar_kiln_barrel"],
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
        "asset": {"generator": "tools/art/smelting_props.py", "version": "2.0"},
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
        "// Advanced smelting's baked models (tools/art/smelting_props.py):\n"
        "// each mesh's name in smelting_props.glb, the part it is drawn as,\n"
        "// its settlement texture and its height as baked, metres. Written by\n"
        "// the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = models()
    files = {OUT / "smelting_props.glb": glb(meshes), OUT / "smelting_props.ron": table(meshes).encode()}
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
