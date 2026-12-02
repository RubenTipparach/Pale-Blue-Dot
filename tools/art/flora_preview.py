"""A contact sheet of the baked flora (`intro-cutscene` design 23y).

Draws every variant of a world's species from its glTF
(`assets/models/flora/*.glb`, `tools/art/flora_kits.py`) with the game's own
tiles out of `assets/tilesets/atlas.png`, cut by the kit's card masks
(`pbd_core::tree_kit::leaf_mask`), lit from the upper left with a sky fill,
side by side on one strip at one scale, so their sizes compare. A software
rasteriser: it shows the models and their textures, not the game's lighting
(the in-game shots do that).

    python3 tools/art/flora_preview.py sequoia out.png
    python3 tools/art/flora_preview.py solaria out.png
    python3 tools/art/flora_preview.py solaria out.png --atlas other.png
"""

import json
import math
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
WORLDS = {
    "sequoia": (["redwood", "spire", "glowcap"], (0xC8, 0xA0, 0x78), (0x9A, 0x74, 0x50)),
    "solaria": (["orchard", "blossom", "parasol"], (0xC6, 0xBF, 0xEA), (0x68, 0x8C, 0x3A)),
}
MASKS = {"redwood": 2, "spire": 2, "glowcap": 5, "orchard": 1, "blossom": 1, "parasol": 4}
GLOW = {"glowcap"}


def sheet_names():
    return sorted(p.stem for p in (ROOT / "assets" / "tilesets").glob("*.png") if p.stem != "atlas")


# `--atlas <png>` draws from another atlas (the greens comparison).
_ATLAS = sys.argv[sys.argv.index("--atlas") + 1] if "--atlas" in sys.argv else ROOT / "assets" / "tilesets" / "atlas.png"
ATLAS = np.asarray(Image.open(_ATLAS).convert("RGB"), dtype=np.float64) / 255.0


def tile_of(desc):
    """`umber_grove (2,1) bark` -> the 32 x 32 tile."""
    name, rest = desc.split(" ", 1)
    col, row = (int(v) for v in rest.split(")")[0].strip("(").split(","))
    slot = sheet_names().index(name)
    x0, y0 = (slot % 4) * 128 + col * 32, (slot // 4) * 128 + row * 32
    return ATLAS[y0:y0 + 32, x0:x0 + 32]


def leaf_mask(u, v, m):
    """`tree_kit::leaf_mask` on arrays of uv."""
    qx = (np.floor(np.clip(u, 0, 0.999) * 32) + 0.5) / 32
    y = (np.floor(np.clip(v, 0, 0.999) * 32) + 0.5) / 32
    x = qx - 0.5
    ax = np.abs(x)
    if m == 5:
        return np.ones_like(u, bool)
    if m == 1:
        out = (ax < 0.04) & (y < 0.8)
        for k in range(5):
            s = (k % 2) * 2.0 - 1.0
            if k == 4:
                c, a2 = (0.0, 0.8), (0.0, 1.0)
            else:
                n = math.sqrt(s * s * 0.64 + 1)
                c, a2 = (s * 0.2 * (1 - k * 0.1), 0.2 + k * 0.14), (s * 0.8 / n, 1 / n)
            dx, dy = x - c[0], y - c[1]
            a = dx * a2[0] + dy * a2[1]
            b = -dx * a2[1] + dy * a2[0]
            wd = 0.11 * (1 - np.abs(a) / 0.17 * 0.7)
            out |= (np.abs(a) < 0.17) & (np.abs(b) < wd)
        return out
    if m == 2:
        stem = (ax < 0.035) & (y < 0.95)
        inside = ~((ax > 0.46 * (1 - y * 0.8)) | (y > 0.95))
        return stem | (inside & (np.mod(y * 10 - ax * 1.8, 1.0) >= 0.45))
    env = 0.46 * np.sin(np.pi * np.clip(y, 0, 1)) ** 0.7
    stem = (ax < 0.035) & (y < 0.97)
    return stem | ((ax <= env) & (np.mod(y * 12 - ax * 2.5, 1.0) >= 0.35))


def read_glb(path):
    data = path.read_bytes()
    jlen = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + jlen])
    bin_ = data[20 + jlen + 8:]

    def acc(i, w):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        arr = np.frombuffer(bin_, np.float32, a["count"] * w, v.get("byteOffset", 0))
        return arr.reshape(-1, w) if w > 1 else arr

    meshes = []
    for m in doc["meshes"]:
        prims = []
        for p in m["primitives"]:
            at = p["attributes"]
            prims.append(dict(
                leaf=p["material"] == 1,
                tile=doc["materials"][p["material"]]["extras"]["tile"],
                p=acc(at["POSITION"], 3), n=acc(at["NORMAL"], 3), uv=acc(at["TEXCOORD_0"], 2),
                ao=acc(at["_AO"], 1)))
        meshes.append(prims)
    return meshes


def render(prims, mask, glow, scale, size, yaw=0.6, pitch=0.18):
    W, H = size
    col = np.zeros((H, W, 3))
    alpha = np.zeros((H, W), bool)
    zbuf = np.full((H, W), 1e9)
    cy, sy, cp, sp = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch)

    def view(p):
        x = p[:, 0] * cy - p[:, 2] * sy
        z = p[:, 0] * sy + p[:, 2] * cy
        y = p[:, 1] * cp - z * sp
        z2 = p[:, 1] * sp + z * cp
        return np.stack([W / 2 + x * scale, H - 12 - y * scale, z2], 1)

    sun = np.array([-0.55, 0.7, 0.45])
    sun /= np.linalg.norm(sun)
    for pr in prims:
        tex = tile_of(pr["tile"])
        v = view(pr["p"])
        nrm = pr["n"]
        nv = np.stack([nrm[:, 0] * cy - nrm[:, 2] * sy, nrm[:, 1], nrm[:, 0] * sy + nrm[:, 2] * cy], 1)
        for t in range(0, len(v), 3):
            a, b, c = v[t], v[t + 1], v[t + 2]
            xmin, xmax = int(max(min(a[0], b[0], c[0]), 0)), int(min(max(a[0], b[0], c[0]) + 1, W))
            ymin, ymax = int(max(min(a[1], b[1], c[1]), 0)), int(min(max(a[1], b[1], c[1]) + 1, H))
            if xmin >= xmax or ymin >= ymax:
                continue
            den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
            if abs(den) < 1e-9:
                continue
            ys, xs = np.mgrid[ymin:ymax, xmin:xmax] + 0.5
            w0 = ((b[1] - c[1]) * (xs - c[0]) + (c[0] - b[0]) * (ys - c[1])) / den
            w1 = ((c[1] - a[1]) * (xs - c[0]) + (a[0] - c[0]) * (ys - c[1])) / den
            w2 = 1 - w0 - w1
            inside = (w0 >= 0) & (w1 >= 0) & (w2 >= 0)
            if not inside.any():
                continue
            z = w0 * a[2] + w1 * b[2] + w2 * c[2]
            uv = w0[..., None] * pr["uv"][t] + w1[..., None] * pr["uv"][t + 1] + w2[..., None] * pr["uv"][t + 2]
            keep = inside
            if pr["leaf"]:
                keep = keep & leaf_mask(uv[..., 0], uv[..., 1], mask)
            sub = zbuf[ymin:ymax, xmin:xmax]
            keep = keep & (z < sub)
            if not keep.any():
                continue
            tx = (np.floor(np.mod(uv[..., 0], 1) * 32).astype(int)) % 32
            ty = (np.floor(np.mod(1 - uv[..., 1], 1) * 32).astype(int)) % 32
            texel = tex[ty, tx] ** 2.2
            n = nv[t] * w0[..., None] + nv[t + 1] * w1[..., None] + nv[t + 2] * w2[..., None]
            n = n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-6)
            lam = np.abs(n @ sun) if pr["leaf"] else np.maximum(n @ sun, 0)
            ao = pr["ao"][t] * w0 + pr["ao"][t + 1] * w1 + pr["ao"][t + 2] * w2
            light = (0.35 + 0.85 * lam) * (0.45 + 0.55 * ao)
            rgb = texel * light[..., None]
            sub[keep] = z[keep]
            col[ymin:ymax, xmin:xmax][keep] = rgb[keep]
            alpha[ymin:ymax, xmin:xmax][keep] = True
    out = np.clip(col, 0, 1) ** (1 / 2.2)
    return out, alpha


def main():
    world, out = sys.argv[1], Path(sys.argv[2])
    species, sky, ground = WORLDS[world]
    models = {s: read_glb(ROOT / "assets" / "models" / "flora" / f"{s}.glb") for s in species}
    tallest = max(float(np.max(p["p"][:, 1])) for m in models.values() for v in m[:2] for p in v)
    H = 900
    scale = (H - 70) / (tallest * 1.05)
    panels = []
    for s in species:
        for v in (0, 1):
            prims = models[s][v]
            reach = max(float(np.max(np.abs(p["p"][:, [0, 2]]))) for p in prims)
            w = int(max(2 * reach * scale * 1.15, 120))
            img, alpha = render(prims, MASKS[s], s in GLOW, scale, (w, H - 40))
            panels.append((s, v, img, alpha))
    total = sum(p[2].shape[1] for p in panels) + 20 * (len(panels) + 1)
    sheet = Image.new("RGB", (total, H), sky)
    d = ImageDraw.Draw(sheet)
    d.rectangle([0, H - 52, total, H], fill=ground)
    x = 20
    for s, v, img, alpha in panels:
        rgb = (img * 255).astype(np.uint8)
        tile = Image.fromarray(rgb)
        m = Image.fromarray((alpha * 255).astype(np.uint8))
        sheet.paste(tile, (x, 0), m)
        d.text((x + 4, H - 34), f"{s} v{v}", fill=(255, 255, 255))
        x += img.shape[1] + 20
    sheet.save(out)
    print(f"wrote {out} ({sheet.size[0]} x {sheet.size[1]})")


if __name__ == "__main__":
    main()
