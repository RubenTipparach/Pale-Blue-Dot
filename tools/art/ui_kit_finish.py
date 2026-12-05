"""Finish the UI kit after `ui_panels_blend.py` (ui-cleanup, tasks 1 to 3).

Run after every Blender render of the kit, from the repository root:

    python3 tools/art/ui_kit_finish.py

It does three things the render does not, and is safe to run again:

1. **The square close and key pieces** (ui-cleanup design 1.1, 4.5). A small
   control is never a wide plaque squeezed narrow, so these are pieces of
   their own size: 16 x 16 native, cut from the plaque render of each state
   by a block map (its bevel, an 11 x 11 face of the plaque's own face, its
   shadow), with the render's background ring left transparent. The close
   carries the kit's `icon-close` inlaid in the face (sunk one pixel when
   pressed); the key is the same square, 9-sliced so it grows with a key's
   name. Written beside the plaques, at the render's 8 texels a native pixel:
   `assets/ui/<set>/close-<state>.png` and `assets/ui/<set>/key.png`.
2. **Detailed sides tile** (design 1.2 C): every sliced piece whose side
   strip is measured as not plain (`plain_sides_changed_px` at or over
   `TILE_FROM`) gets `"sides": "tile"`, which the game's slicer reads.
3. **Content insets** (design 1.3): where each frame's face starts, measured
   off the art, as `"inset"` in native px.
4. **No cross-marks at the corners** (design 10): the stone frame's quoin
   joints and the step a corner draws where it meets its side are healed,
   each strip blended along its side from the texels just outside it, so the
   grooves and the bevel run straight into the corner. It reads the raw
   render in `docs/mockups/ui/rendered/hires/` and writes the piece, so a
   second run changes nothing; no other texel moves.

5. **Stone title boards** (design 11): the carved wood title board is the
   oak set's `oak/lintel`; `stone/lintel` is made from it, recoloured into
   the STONE ramp by luminance, so the stone panels carry a stone board.

`slices.json` is rewritten with the same layout `ui_panels_blend.py` writes.
"""

import json
import os
import sys

import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
UI = os.path.join(ROOT, "assets", "ui")
HIRES = os.path.join(ROOT, "docs", "mockups", "ui", "rendered", "hires")
K = 8  # render texels a native pixel

# The close's states; it is never a menu's default choice, so it has no focus.
STATES = ["idle", "hover", "pressed", "disabled"]

# The 16 x 16 square as rows and columns of the 48 x 22 plaque: the ring
# (transparent), two of the plaque's bevel, eleven of its plain face (clear of
# the studs and the inner groove), then its dark lower bevel and shadow. None
# is transparent.
ROWS = [None, 1, 2] + [8, 9, 10, 11, 12, 13, 8, 9, 10, 11, 12] + [19, 20]
COLS = [None, 1, 2] + list(range(14, 25)) + [45, 46]
SIZE = 16
# The key's slice: the bevel and ring on the top and left, the lower bevel on
# the bottom and right (top, right, bottom, left).
KEY_SLICE = [3, 2, 2, 3]
# Where the 11 x 11 icon's top-left lands: its drawn pixels (1..10) on
# 4..13 of the face's 3..13.
ICON_AT = 3

# A side strip that changed this many native px against a plain strip tiles.
TILE_FROM = 10

# Where each frame's face starts, native px, measured on the render's middle
# row and column (moulding, then the groove inside it).
INSETS = {"frame": 13, "oak/frame": 13, "tooltip": 6, "oak/tooltip": 6, "map-frame": 22}


# The quoin joints of the stone frame (`r_frame`): native 12.5 and 35.5 on
# both axes, across the moulding. Each strip runs, along its side, from the
# texel outside the joint to the slice line, and across the moulding only:
# render (lo, hi) along the side, blended between lo - 1 and hi + 1.
FRAME_JOINTS = [(95, 111), (272, 288)]
MOULDING = 76  # render texels from the outer edge: the moulding and its seam
# A join between a corner slice and its side band draws a mark when one of
# the corner's first three lines is far off both the band beside it and the
# corner five texels in, while the band and the corner five in agree: a line,
# not the edge of a feature that starts in the corner. Luminance 0..255, the
# 80th percentile over the opaque texels of the line.
STEP_FROM = 15.0
FEATURE_UNDER = 10.0
HEAL_PX = 4


def blend_along(a: np.ndarray, axis: int, lo: int, hi: int, across: slice) -> None:
    """Texels lo..hi (inclusive) along `axis`, within `across` on the other
    axis, become the linear blend of texels lo - 1 and hi + 1. Alpha stays."""
    n = hi - lo + 2
    for i, k in enumerate(range(lo, hi + 1), start=1):
        t = i / n
        if axis == 1:
            a0, a1 = a[across, lo - 1, :3].astype(np.float32), a[across, hi + 1, :3].astype(np.float32)
            a[across, k, :3] = (a0 * (1 - t) + a1 * t).round().astype(np.uint8)
        else:
            a0, a1 = a[lo - 1, across, :3].astype(np.float32), a[hi + 1, across, :3].astype(np.float32)
            a[k, across, :3] = (a0 * (1 - t) + a1 * t).round().astype(np.uint8)


def heal_frame_joints(a: np.ndarray) -> None:
    """The four corners' joints, on the top and bottom bands (columns) and the
    side bands (rows), across the moulding."""
    h, w = a.shape[:2]
    for lo, hi in FRAME_JOINTS:
        for across in (slice(0, MOULDING), slice(h - MOULDING, h)):
            blend_along(a, 1, lo, hi, across)
        for across in (slice(0, MOULDING), slice(w - MOULDING, w)):
            blend_along(a, 0, lo, hi, across)


def lum(px: np.ndarray) -> np.ndarray:
    return px[..., :3].astype(np.float32).mean(-1)


def corner_joins(a: np.ndarray, sl: list) -> list:
    """The eight joins between a corner slice and its side band: (axis along
    the side, the band's last line, the corner's first line, the step into
    the corner, the range across, a name)."""
    t, r, b, l = [v * K for v in sl]
    h, w = a.shape[:2]
    return [
        (1, l, l - 1, -1, slice(0, t), "top-left, top"),
        (1, w - r - 1, w - r, 1, slice(0, t), "top-right, top"),
        (1, l, l - 1, -1, slice(h - b, h), "bottom-left, bottom"),
        (1, w - r - 1, w - r, 1, slice(h - b, h), "bottom-right, bottom"),
        (0, t, t - 1, -1, slice(0, l), "top-left, left"),
        (0, h - b - 1, h - b, 1, slice(0, l), "bottom-left, left"),
        (0, t, t - 1, -1, slice(w - r, w), "top-right, right"),
        (0, h - b - 1, h - b, 1, slice(w - r, w), "bottom-right, right"),
    ]


def join_mark(a: np.ndarray, axis: int, band: int, first: int, step: int, across: slice) -> float:
    """How strongly a join draws a line (0 if it reads as a feature's edge)."""
    line = (lambda i: lum(a[across, i])) if axis == 1 else (lambda i: lum(a[i, across]))
    solid = a[across, band, 3] > 0 if axis == 1 else a[band, across, 3] > 0
    if not solid.any():
        return 0.0
    p80 = lambda v: float(np.percentile(np.abs(v)[solid], 80))
    bd, inner = line(band), line(first + step * 5)
    off_band = max(p80(line(first + step * k) - bd) for k in range(3))
    off_inner = max(p80(line(first + step * k) - inner) for k in range(3))
    if off_band >= STEP_FROM and off_inner >= 0.7 * off_band and p80(bd - inner) <= FEATURE_UNDER:
        return off_band
    return 0.0


def heal_corner_steps(a: np.ndarray, sl: list) -> list:
    """Each join that draws a line: the corner's first HEAL_PX lines blended
    from the band's line into the corner. Returns what was healed."""
    healed = []
    for axis, band, first, step, across, name in corner_joins(a, sl):
        mark = join_mark(a, axis, band, first, step, across)
        if not mark:
            continue
        end = first + step * (HEAL_PX - 1)
        blend_along(a, axis, min(first, end), max(first, end), across)
        healed.append(f"{name} ({mark:.0f})")
    return healed


def heal(name: str, raw: np.ndarray, p: dict) -> tuple:
    a = raw.copy()
    notes = []
    if name == "frame":
        heal_frame_joints(a)
        notes.append("quoin joints")
    elif "slice" in p:
        s = p["slice"]
        notes += heal_corner_steps(a, s if isinstance(s, list) else [s] * 4)
    return a, notes


def square(plaque: np.ndarray) -> np.ndarray:
    out = np.zeros((SIZE * K, SIZE * K, 4), np.uint8)
    for i, r in enumerate(ROWS):
        for j, c in enumerate(COLS):
            if r is None or c is None:
                continue
            out[i * K:(i + 1) * K, j * K:(j + 1) * K] = plaque[r * K:(r + 1) * K, c * K:(c + 1) * K]
    return out


def inlay(base: np.ndarray, icon: np.ndarray, dx: int, dy: int, dim: float) -> np.ndarray:
    out = base.astype(np.float32)
    h, w = icon.shape[:2]
    x0, y0 = dx * K, dy * K
    x1, y1 = min(x0 + w, out.shape[1]), min(y0 + h, out.shape[0])
    ic = icon[: y1 - y0, : x1 - x0].astype(np.float32)
    a = ic[..., 3:4] / 255.0 * dim
    region = out[y0:y1, x0:x1]
    region[..., :3] = region[..., :3] * (1 - a) + ic[..., :3] * a
    out[y0:y1, x0:x1] = region
    return out.round().clip(0, 255).astype(np.uint8)


def save(arr: np.ndarray, path: str) -> None:
    Image.fromarray(arr, "RGBA").save(path, optimize=True)


def ramp_rgb(ramp: list) -> np.ndarray:
    return np.array([[int(h[i : i + 2], 16) for i in (1, 3, 5)] for h in ramp], dtype=np.float64)


def restone(wood: np.ndarray, wood_ramp: list, stone_ramp: list) -> np.ndarray:
    """The wood board in stone (design 11): each texel's luminance placed
    between the WOOD ramp's darkest and lightest, and read off the STONE
    ramp at the same place, linearly between its steps. Alpha is kept."""
    w = ramp_rgb(wood_ramp)
    st = ramp_rgb(stone_ramp)
    wl = w @ [0.299, 0.587, 0.114]
    rgb = wood[..., :3].astype(np.float64)
    t = (rgb @ [0.299, 0.587, 0.114] - wl.min()) / (wl.max() - wl.min())
    t = np.clip(t, 0.0, 1.0) * (len(st) - 1)
    i = np.minimum(np.floor(t).astype(int), len(st) - 2)
    f = (t - i)[..., None]
    out = wood.copy()
    out[..., :3] = np.round(st[i] * (1 - f) + st[i + 1] * f).astype(np.uint8)
    return out


def main() -> int:
    meta_path = os.path.join(UI, "slices.json")
    with open(meta_path) as f:
        report = json.load(f)
    pieces = report["pieces"]
    # The wood title board is the oak set's (design 11). Before the first
    # run it is the stone set's file, which was wood.
    oak_lintel = os.path.join(UI, "oak", "lintel.png")
    if not os.path.exists(oak_lintel):
        Image.open(os.path.join(UI, "stone", "lintel.png")).save(oak_lintel)
    for name, p in pieces.items():
        if "slice" not in p:
            continue
        src = os.path.join(HIRES, f"{name}.png")
        dst = os.path.join(UI, name if "/" in name else f"stone/{name}") + ".png"
        if name == "lintel":
            dst = oak_lintel  # the render's board is wood (design 11)
        if not (os.path.exists(src) and os.path.exists(dst)):
            continue  # cut here (the key) or not drawn by the game
        raw = np.array(Image.open(src).convert("RGBA"))
        if raw.shape != np.array(Image.open(dst)).shape:
            continue
        out, notes = heal(name, raw, p)
        if (out != np.array(Image.open(dst).convert("RGBA"))).any():
            save(out, dst)
            print(f"healed {name}: {', '.join(notes)}; {int((out != raw).any(-1).sum())} texels")
    for set_dir, prefix, icon_path in [
        ("stone", "", os.path.join(HIRES, "icon-close.png")),
        ("oak", "oak/", os.path.join(HIRES, "oak", "icon-close.png")),
    ]:
        icon = np.array(Image.open(icon_path).convert("RGBA"))
        for state in STATES:
            plaque = np.array(Image.open(os.path.join(UI, set_dir, f"button-{state}.png")).convert("RGBA"))
            base = square(plaque)
            sink = 1 if state == "pressed" else 0
            dim = 0.5 if state == "disabled" else 1.0
            save(inlay(base, icon, ICON_AT, ICON_AT + sink, dim), os.path.join(UI, set_dir, f"close-{state}.png"))
            pieces[f"{prefix}close-{state}"] = {
                "w": SIZE,
                "h": SIZE,
                "note": "square close: the plaque's bevel and face with icon-close inlaid (ui_kit_finish.py)",
            }
            if state == "idle":
                save(base, os.path.join(UI, set_dir, "key.png"))
                pieces[f"{prefix}key"] = {
                    "w": SIZE,
                    "h": SIZE,
                    "slice": KEY_SLICE,
                    "sides": "stretch",
                    "centre": "stretch",
                    "note": "key cap: the square plaque, grown along x with a key's name (ui_kit_finish.py)",
                }
    wood = np.array(Image.open(oak_lintel).convert("RGBA"))
    save(restone(wood, report["ramps"]["WOOD"], report["ramps"]["STONE"]), os.path.join(UI, "stone", "lintel.png"))
    pieces["oak/lintel"] = dict(pieces["lintel"], note="carved oak title board over a timber menu")
    pieces["lintel"]["note"] = "the title board in stone, made from oak/lintel (ui_kit_finish.py, design 11)"
    changed = report.get("plain_sides_changed_px", {})
    for name, p in pieces.items():
        if "slice" in p and p.get("sides") in ("stretch", "tile"):
            p["sides"] = "tile" if changed.get(name, 0) >= TILE_FROM else "stretch"
        if name in INSETS:
            p["inset"] = INSETS[name]
    pieces["oak/lintel"]["sides"] = pieces["lintel"]["sides"]  # the same board
    with open(meta_path, "w") as f:
        json.dump(report, f, indent=1)
    tiled = sorted(n for n, p in pieces.items() if p.get("sides") == "tile")
    print("tiled sides:", ", ".join(tiled))
    return 0


if __name__ == "__main__":
    sys.exit(main())
