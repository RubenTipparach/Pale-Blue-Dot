"""The pump house panel's pictures (`vehicle-yards` design 17; the owner,
2026-12-05: "needs a custom pump image, not the scrollbar lol"): a cast-iron
hand pump on a stone plinth with its spout, its long oak handle drawn apart
in three frames so it moves with the pull, and the dock's basin as a stone
well cut open, filled layer by layer with a tick at every layer.

Pixel art in the kit's ramps (`slices.json` `ramps`: STONE, IRON, WOOD,
BREATH) with the stone ink for the 1 px outline, flat tones lit from the
top left, no anti-aliasing. Written at the kit's 8 render px a native px,
as every stone piece is, and listed in `assets/ui/slices.json`:

- `pump-body` (32 x 48): plinth, iron column, cap, spout, the handle's pin;
- `pump-handle-up`, `pump-handle-mid`, `pump-handle-down` (32 x 48, the
  body's canvas): the handle alone, drawn over the body;
- `pump-tank-0` .. `pump-tank-7` (24 x 48): the basin with 0 to 7 of its
  7 layers of water.

    python3 tools/art/ui_pump.py [--sheet out.png]
"""

import json
import math
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "ui" / "stone"
SLICES = ROOT / "assets" / "ui" / "slices.json"
PER_NATIVE = 8

INK = "#011c34"
STONE = ["#011c34", "#1f3b52", "#3e586e", "#92a3b2", "#bfcad7"]
IRON = ["#010000", "#161612", "#2c2c25", "#434137", "#a09f91"]
WOOD = ["#2f1525", "#41322c", "#725244", "#ab8465", "#cfaa81"]
BREATH = ["#0c2f44", "#15578a", "#1096c3", "#74effe"]

PW, PH = 32, 48
PIVOT = (16, 12)
TW, TH = 24, 48
LAYERS = 7


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5)) + (255,)


class Canvas:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.px = {}

    def put(self, x, y, c):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[(x, y)] = c

    def rect(self, x0, y0, x1, y1, c):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.put(x, y, c)

    def outline(self):
        """A 1 px ink ring round everything drawn."""
        ring = set()
        for (x, y) in self.px:
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                p = (x + dx, y + dy)
                if p not in self.px and 0 <= p[0] < self.w and 0 <= p[1] < self.h:
                    ring.add(p)
        for p in ring:
            self.px[p] = INK

    def image(self):
        img = Image.new("RGBA", (self.w, self.h), (0, 0, 0, 0))
        for (x, y), c in self.px.items():
            img.putpixel((x, y), rgb(c))
        return img


def lit(x, x0, x1, ramp, lo=1):
    """A column's tone across it, lit from the left."""
    t = (x - x0) / max(1, x1 - x0)
    if t < 0.25:
        return ramp[lo + 2]
    if t < 0.7:
        return ramp[lo + 1]
    return ramp[lo]


def body():
    c = Canvas(PW, PH)
    # The plinth: dressed stone, two courses.
    for y in range(40, 46):
        for x in range(5, 27):
            tone = STONE[3] if y == 40 else STONE[2] if y < 43 else STONE[1]
            if y == 43 or (y < 43 and x in (12, 21)) or (y > 43 and x in (8, 17, 24)):
                tone = STONE[1]
            c.put(x, y, tone)
    # The column: cast iron, banded.
    for y in range(17, 40):
        for x in range(12, 21):
            c.put(x, y, lit(x, 12, 20, IRON))
    for y in (22, 33):
        for x in range(11, 22):
            c.put(x, y, IRON[4] if x < 14 else IRON[3])
    # The foot flares onto the plinth.
    for x in range(10, 23):
        c.put(x, 39, lit(x, 10, 22, IRON))
    # The cap and its dome, the handle's pin on it.
    for y in range(13, 17):
        for x in range(10, 23):
            c.put(x, y, IRON[3] if y == 13 else lit(x, 10, 22, IRON))
    for y in range(10, 13):
        for x in range(13 + (12 - y), 20 - (12 - y)):
            c.put(x, y, IRON[3] if x < 16 else IRON[2])
    # The spout: out to the right and down.
    for y in range(24, 27):
        for x in range(21, 29):
            c.put(x, y, IRON[3] if y == 24 else IRON[2])
    for y in range(27, 30):
        for x in range(26, 29):
            c.put(x, y, IRON[2] if x < 28 else IRON[1])
    c.outline()
    # The pin, over the outline's reach.
    c.put(PIVOT[0], PIVOT[1], IRON[4])
    c.put(PIVOT[0] + 1, PIVOT[1], IRON[3])
    return c.image()


def handle(angle_deg):
    """The oak handle from the pin out to the left, `angle_deg` below
    level (negative: raised)."""
    c = Canvas(PW, PH)
    a = math.radians(angle_deg)
    length = 17.0
    dx, dy = -math.cos(a), math.sin(a)
    steps = int(length * 3)
    for i in range(steps + 1):
        t = length * i / steps
        x, y = PIVOT[0] + dx * t, PIVOT[1] + dy * t
        grip = t > length - 4
        # Three px thick, the grip wider.
        for ox in (0, 1) if not grip else (-1, 0, 1):
            for oy in (0, 1, 2) if not grip else (-1, 0, 1, 2):
                px, py = int(round(x + ox)), int(round(y + oy))
                tone = WOOD[4] if oy <= 0 else WOOD[3] if oy == 1 else WOOD[2]
                if grip:
                    tone = WOOD[2] if oy == 0 else WOOD[1]
                c.put(px, py, tone)
    c.outline()
    # The handle's iron strap at the pin.
    c.put(PIVOT[0], PIVOT[1], IRON[4])
    return c.image()


def tank(full):
    """The basin cut open: stone walls and floor, `full` of its LAYERS
    layers of water, a tick at every layer on its right wall."""
    c = Canvas(TW, TH)
    top, floor = 6, 43
    inner = floor - top  # 37 px: 7 layers of 5, 2 px of freeboard
    band = 5
    for y in range(top - 2, TH):
        for x in range(TW):
            wall = x < 4 or x >= TW - 4 or y >= floor
            if not wall:
                continue
            tone = STONE[2]
            if x in (0, TW - 4) or y == floor:
                tone = STONE[3]
            if x in (3, TW - 1) or y == TH - 1:
                tone = STONE[1]
            # Coursing in the walls.
            if (y - top) % 6 == 5 and y < floor:
                tone = STONE[1]
            c.put(x, y, tone)
    # The empty well, in shadow.
    for y in range(top - 2, floor):
        for x in range(4, TW - 4):
            c.put(x, y, STONE[1] if y < top + 2 else STONE[0] if x < 7 else "#162f45")
    # Water from the floor up, a band a layer.
    for k in range(full):
        y1 = floor - 1 - k * band
        y0 = y1 - band + 1
        for y in range(y0, y1 + 1):
            for x in range(4, TW - 4):
                tone = BREATH[1] if (x + y) % 4 else BREATH[2]
                if y == y0:
                    tone = BREATH[2]
                c.put(x, y, tone)
    if full:
        surface = floor - full * band
        for x in range(4, TW - 4):
            c.put(x, surface, BREATH[3])
    # The layer ticks on the right wall's face, the sea's level longer.
    for k in range(LAYERS + 1):
        y = floor - k * band
        c.put(TW - 4, y, STONE[4])
        if k == LAYERS:
            c.put(TW - 3, y, STONE[4])
    c.outline()
    assert inner >= LAYERS * band
    return c.image()


def pieces():
    out = {"pump-body": (body(), "the hand pump: plinth, iron column, spout")}
    for name, deg in (("up", -38), ("mid", -8), ("down", 24)):
        out[f"pump-handle-{name}"] = (handle(deg), f"the pump's handle, {name}, over pump-body")
    for k in range(LAYERS + 1):
        out[f"pump-tank-{k}"] = (tank(k), f"the dock's basin, {k} of {LAYERS} layers of water")
    return out


def main():
    slices = json.loads(SLICES.read_text())
    made = pieces()
    for name, (img, note) in made.items():
        img.resize((img.width * PER_NATIVE, img.height * PER_NATIVE), Image.NEAREST).save(
            OUT / f"{name}.png"
        )
        slices["pieces"][name] = {
            "w": img.width,
            "h": img.height,
            "note": f"{note} (tools/art/ui_pump.py)",
        }
    SLICES.write_text(json.dumps(slices, indent=1) + "\n")
    if "--sheet" in sys.argv:
        # A contact sheet at 4x: the pump at each handle frame, the tanks.
        frames = [Image.alpha_composite(made["pump-body"][0], made[f"pump-handle-{n}"][0])
                  for n in ("up", "mid", "down")]
        tanks = [made[f"pump-tank-{k}"][0] for k in range(LAYERS + 1)]
        w = sum(f.width + 4 for f in frames + tanks) + 4
        sheet = Image.new("RGBA", (w, PH + 8), rgb("#1f3b52"))
        x = 4
        for f in frames + tanks:
            sheet.alpha_composite(f, (x, 4))
            x += f.width + 4
        sheet = sheet.resize((sheet.width * 4, sheet.height * 4), Image.NEAREST)
        sheet.save(sys.argv[sys.argv.index("--sheet") + 1])


if __name__ == "__main__":
    main()
