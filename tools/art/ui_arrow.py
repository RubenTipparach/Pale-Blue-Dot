"""The UI kit's arrow (`building-planner` design, "Hammer markers"): a 12 x 12
pixel-art arrow pointing right, in the kit's brass ramp with the stone ink
for its 1 px outline, flat tones lit from the top left, no anti-aliasing.
The game turns it to point the way (the off-screen site marker). Written at
the kit's 8 render px a native px, as every stone piece is, and listed in
`assets/ui/slices.json` as `arrow`.

    python3 tools/art/ui_arrow.py
"""

import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "ui" / "stone" / "arrow.png"
SLICES = ROOT / "assets" / "ui" / "slices.json"
PER_NATIVE = 8

# slices.json's palette: the stone ink and the brass ramp.
INK = "#011c34"
BRASS = {"d": "#733126", "m": "#c56d25", "l": "#fb902f", "L": "#faaf5c"}

ART = [
    "......o.....",
    "......oo....",
    "......oLo...",
    "......oLlo..",
    "oooooooLllo.",
    "oLLLLLLLlllo",
    "ommmmmmmmmdo",
    "ooooooommdo.",
    "......omdo..",
    "......odo...",
    "......oo....",
    "......o.....",
]


def rgb(h):
    return tuple(int(h[i : i + 2], 16) for i in (1, 3, 5)) + (255,)


def main():
    size = len(ART[0])
    img = Image.new("RGBA", (size, len(ART)), (0, 0, 0, 0))
    for y, row in enumerate(ART):
        assert len(row) == size, row
        for x, c in enumerate(row):
            if c == "o":
                img.putpixel((x, y), rgb(INK))
            elif c in BRASS:
                img.putpixel((x, y), rgb(BRASS[c]))
    img.resize((size * PER_NATIVE, len(ART) * PER_NATIVE), Image.NEAREST).save(OUT)
    slices = json.loads(SLICES.read_text())
    slices["pieces"]["arrow"] = {
        "w": size,
        "h": len(ART),
        "note": "brass arrow pointing right, turned in play (tools/art/ui_arrow.py)",
    }
    SLICES.write_text(json.dumps(slices, indent=1) + "\n")


if __name__ == "__main__":
    main()
