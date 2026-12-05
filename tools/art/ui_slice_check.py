"""Lay the kit's sliced pieces out as the game does and crop every joint
(ui-cleanup design 10, a measurement instrument; it changes no art).

    python3 tools/art/ui_slice_check.py [--before DIR] [--out DIR]

For each sliced piece in `assets/ui/slices.json` it:

1. bakes the piece for UI scale 2 as `ui_kit::bake` does: premultiplied,
   resampled from 8 texels a native pixel to 2 (a box filter here, where the
   game uses Catmull-Rom: the joins are what is looked at, not the filter),
   with the outermost native pixel cleared;
2. lays it out at 60 x 40, 200 x 110 and 600 x 300 native as `slicer_at`
   does: corners at their native size, sides tiled at their own length where
   `"sides": "tile"` (the last tile cut) or stretched, the centre stretched;
3. writes, per piece, one sheet of the four corners of each layout, each a
   crop of the corner slice plus 8 native px of its sides, magnified 4x,
   nearest.

With `--export DIR` it writes every piece baked for UI scale 2 (the M29
mockup's Screens tab draws these). With `--before DIR` (a copy of `assets/ui` from before a change) it also
writes, per changed piece, the texels that changed (white on black) and
their count, `diff.txt`.
"""

import argparse
import json
import os

import numpy as np
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
UI = os.path.join(ROOT, "assets", "ui")
K = 8
SCALE = 2
SIZES = [(60, 40), (200, 110), (600, 300)]
ZOOM = 4


def path_of(name: str, base: str = UI) -> str:
    return os.path.join(base, name if "/" in name else f"stone/{name}") + ".png"


def bake(a: np.ndarray, trim: bool = True) -> np.ndarray:
    """`ui_kit::bake` for UI scale 2: premultiplied, Catmull-Rom (Pillow's
    bicubic is the same kernel, widened when it shrinks, as the image crate's
    is), un-premultiplied; a sliced piece's outermost native pixel cleared."""
    f = a.astype(np.float32) / 255.0
    f[..., :3] *= f[..., 3:4]
    h, w = a.shape[0] // K * SCALE, a.shape[1] // K * SCALE
    chans = [np.asarray(Image.fromarray(f[..., c], "F").resize((w, h), Image.BICUBIC)) for c in range(4)]
    out = np.clip(np.dstack(chans), 0, 1)
    nz = out[..., 3:4] > 1e-4
    out[..., :3] = np.where(nz, out[..., :3] / np.maximum(out[..., 3:4], 1e-4), 0)
    if trim:
        s = SCALE
        out[:s, :] = 0
        out[-s:, :] = 0
        out[:, :s] = 0
        out[:, -s:] = 0
    return (np.clip(out, 0, 1) * 255).round().astype(np.uint8)


def fill(src: np.ndarray, n: int, axis: int, tile: bool) -> np.ndarray:
    """A strip grown to n texels along `axis`: tiled (the last tile cut) or stretched."""
    m = src.shape[axis]
    if m == 0 or n <= 0:
        shape = list(src.shape)
        shape[axis] = max(n, 0)
        return np.zeros(shape, src.dtype)
    if tile:
        reps = -(-n // m)
        return np.take(np.concatenate([src] * reps, axis=axis), range(n), axis=axis)
    idx = np.minimum((np.arange(n) * m / n).astype(int), m - 1)
    return np.take(src, idx, axis=axis)


def layout(img: np.ndarray, sl: list, tile: bool, w: int, h: int) -> np.ndarray:
    t, r, b, l = [v * SCALE for v in sl]
    H, W = img.shape[:2]
    mw, mh = w * SCALE - l - r, h * SCALE - t - b
    ys = [slice(0, t), slice(t, H - b), slice(H - b, H)]
    xs = [slice(0, l), slice(l, W - r), slice(W - r, W)]
    rows = []
    for i, yy in enumerate(ys):
        row = []
        for j, xx in enumerate(xs):
            cell = img[yy, xx]
            if j == 1:  # top, centre or bottom column: grows along x
                cell = fill(cell, mw, 1, tile and i != 1)
            if i == 1:  # left, centre or right row: grows along y
                cell = fill(cell, mh, 0, tile and j != 1)
            row.append(cell)
        rows.append(np.concatenate(row, axis=1))
    return np.concatenate(rows, axis=0)


def corners(lay: np.ndarray, sl: list) -> list:
    t, r, b, l = [(v + 8) * SCALE for v in sl]
    H, W = lay.shape[:2]
    t, b = min(t, H // 2), min(b, H // 2)
    l, r = min(l, W // 2), min(r, W // 2)
    return [lay[:t, :l], lay[:t, W - r:], lay[H - b:, :l], lay[H - b:, W - r:]]


def on_bg(a: np.ndarray) -> Image.Image:
    bg = Image.new("RGBA", (a.shape[1], a.shape[0]), (24, 20, 30, 255))
    bg.alpha_composite(Image.fromarray(a, "RGBA"))
    return bg.convert("RGB")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--before", default="")
    ap.add_argument("--out", default=os.path.join(ROOT, "docs", "screenshots", "ui-cleanup", "joints"))
    ap.add_argument("--only", default="")
    ap.add_argument("--export", default="", help="write every piece baked for UI scale 2 here")
    args = ap.parse_args()
    if args.export:
        os.makedirs(args.export, exist_ok=True)
        pieces = json.load(open(os.path.join(UI, "slices.json")))["pieces"]
        for name, p in pieces.items():
            if not os.path.exists(path_of(name)):
                continue
            a = np.array(Image.open(path_of(name)).convert("RGBA"))
            if a.shape[0] != p["h"] * K:
                continue  # drawn at its native size (the fills): not a render
            out = os.path.join(args.export, name.replace("/", "-") + ".png")
            Image.fromarray(bake(a, "slice" in p), "RGBA").save(out, optimize=True)
        print("baked for scale", SCALE, "into", args.export)
        return 0
    os.makedirs(args.out, exist_ok=True)
    pieces = json.load(open(os.path.join(UI, "slices.json")))["pieces"]
    lines = []
    for name, p in pieces.items():
        if "slice" not in p or not os.path.exists(path_of(name)):
            continue
        if args.only and name not in args.only.split(","):
            continue
        s = p["slice"]
        sl = s if isinstance(s, list) else [s] * 4
        a = np.array(Image.open(path_of(name)).convert("RGBA"))
        img = bake(a)
        tile = p.get("sides") == "tile"
        crops = []
        for w, h in SIZES:
            w, h = max(w, p["w"]), max(h, p["h"])
            lay = layout(img, sl, tile, w, h)
            crops.append(((w, h), [Image.fromarray(c, "RGBA") for c in corners(lay, sl)]))
        cw = max(c.width for _, cs in crops for c in cs) * ZOOM
        ch = max(c.height for _, cs in crops for c in cs) * ZOOM
        sheet = Image.new("RGB", (4 * (cw + 8) + 8, len(crops) * (ch + 22) + 4), (12, 12, 16))
        d = ImageDraw.Draw(sheet)
        for i, ((w, h), cs) in enumerate(crops):
            y = 4 + i * (ch + 22)
            d.text((8, y), f"{name} at {w} x {h} native, UI scale {SCALE}, corners x{ZOOM}", fill=(230, 230, 230))
            for j, c in enumerate(cs):
                big = on_bg(np.array(c)).resize((c.width * ZOOM, c.height * ZOOM), Image.NEAREST)
                sheet.paste(big, (8 + j * (cw + 8), y + 16))
        sheet.save(os.path.join(args.out, name.replace("/", "-") + ".png"), optimize=True)
        if args.before:
            b = np.array(Image.open(path_of(name, args.before)).convert("RGBA"))
            ch_ = (a != b).any(-1)
            n = int(ch_.sum())
            if n:
                Image.fromarray((ch_ * 255).astype(np.uint8)).save(
                    os.path.join(args.out, "diff-" + name.replace("/", "-") + ".png"), optimize=True)
                ys, xs = np.nonzero(ch_)
                lines.append(f"{name}: {n} texels changed of {ch_.size}, rows {ys.min()}..{ys.max()}, "
                             f"columns {xs.min()}..{xs.max()}")
    if args.before:
        with open(os.path.join(args.out, "diff.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        print("\n".join(lines))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
