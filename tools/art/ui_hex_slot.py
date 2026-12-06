"""The UI kit's hex slot wells (`debug-mode`, the ship builder's hex grid):
a pointy-top hex 24 x 28 native px, the game's hex cell as the builder
shows it, in the stone slot's palette with the stone ink for its 1 px
outline, flat tones lit from the top left, no anti-aliasing. Three states:
`slot-hex-idle` (an empty cell), `slot-hex-hover` (under the cursor, the
square slot's hover rim) and `slot-hex-filled` (a cell holding a block, the
square slot's selected rim).

The hexes tessellate at 24 px across and 21 px down, odd rows 12 px along:
each slanted row's half width is round(12 * (d + 0.5) / 7) for d rows from
the tip, so a row's half and its neighbour's add to 12.

Written at the kit's 8 render px a native px, as every stone piece is, and
listed in `assets/ui/slices.json`.

    python3 tools/art/ui_hex_slot.py
"""

import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "ui" / "stone"
SLICES = ROOT / "assets" / "ui" / "slices.json"
PER_NATIVE = 8

W, H, TIP = 24, 28, 7

# The square slot's tones (assets/ui/stone/slot-*.png) and the kit's ink.
INK = "#011c34"
WELL = {"deep": "#0f151e", "floor": "#1c2530", "lip": "#28303c"}
RIMS = {
    "idle": {"light": "#4b6276", "mid": "#415466", "shade": "#394d5e"},
    "hover": {"light": "#99aab9", "mid": "#8593a0", "shade": "#75828d"},
    "filled": {"light": "#b1ffef", "mid": "#a6ffe1", "shade": "#9effd7"},
}


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5)) + (255,)


def half_width(y, inset=0):
    """Half the hex's width on row y, `inset` px in from its edge."""
    d = min(y, H - 1 - y)
    if d >= TIP:
        hw = W // 2
    else:
        hw = int(12 * (d + 0.5) / TIP + 0.5)
    return hw - inset


def inside(x, y, inset=0):
    # Inset rows too: a ring `inset` deep is the mask shrunk on every side.
    if y < inset or y > H - 1 - inset:
        return False
    for dy in range(-inset, inset + 1):
        yy = y + dy
        if yy < 0 or yy >= H:
            return False
        hw = half_width(yy)
        if not (W // 2 - hw + inset <= x < W // 2 + hw - inset):
            return False
    return True


def draw(state):
    rim = RIMS[state]
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    for y in range(H):
        for x in range(W):
            if not inside(x, y):
                continue
            if not inside(x, y, 1):
                c = INK
            elif not inside(x, y, 3):
                # The rim, lit from the top left.
                lit = (x - W / 2) + (y - H / 2) * 0.9
                c = rim["light"] if lit < -4 else rim["shade"] if lit > 4 else rim["mid"]
            elif not inside(x, y, 4):
                c = INK
            else:
                # The well: its upper lip in shadow, its floor lighter below.
                c = WELL["deep"] if not inside(x, y - 2, 4) else WELL["floor"]
                if state == "filled" and inside(x, y, 6):
                    c = WELL["lip"]
            img.putpixel((x, y), rgb(c))
    return img


def main():
    slices = json.loads(SLICES.read_text())
    for state in RIMS:
        name = f"slot-hex-{state}"
        draw(state).resize((W * PER_NATIVE, H * PER_NATIVE), Image.NEAREST).save(OUT / f"{name}.png")
        slices["pieces"][name] = {
            "w": W,
            "h": H,
            "note": f"ship builder hex cell, {state}, 16 px icon at 4,6 (tools/art/ui_hex_slot.py)",
        }
    SLICES.write_text(json.dumps(slices, indent=1) + "\n")


if __name__ == "__main__":
    main()
