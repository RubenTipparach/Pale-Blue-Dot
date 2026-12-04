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


def main() -> int:
    meta_path = os.path.join(UI, "slices.json")
    with open(meta_path) as f:
        report = json.load(f)
    pieces = report["pieces"]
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
    changed = report.get("plain_sides_changed_px", {})
    for name, p in pieces.items():
        if "slice" in p and p.get("sides") in ("stretch", "tile"):
            p["sides"] = "tile" if changed.get(name, 0) >= TILE_FROM else "stretch"
        if name in INSETS:
            p["inset"] = INSETS[name]
    with open(meta_path, "w") as f:
        json.dump(report, f, indent=1)
    tiled = sorted(n for n, p in pieces.items() if p.get("sides") == "tile")
    print("tiled sides:", ", ".join(tiled))
    return 0


if __name__ == "__main__":
    sys.exit(main())
