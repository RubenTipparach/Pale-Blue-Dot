"""Draw the survival HUD's body-temperature figure (validation pass 3).

Owner: "instad of a vertical slider, its a sillohette of a guy". A 16 x 20
px person in the UI icons' style: the 1 px dark outline of the survival
set (heart.png's ink) round a light stone fill with a shaded right side.
The game tints it by the body's temperature (blue cold, red hot), so the
fill is near white. Writes assets/ui/survival/body.png.

    python tools/art/survival_body_icon.py
"""
from pathlib import Path

from PIL import Image

INK = (42, 26, 16, 255)
FILL = (236, 232, 224, 255)
SHADE = (196, 190, 180, 255)

# '#' body, 's' shaded body; the outline is added round them.
ART = [
    "................",
    "......####......",
    ".....######.....",
    ".....####ss.....",
    ".....####ss.....",
    "......####......",
    ".......##.......",
    "....########....",
    "...##########...",
    "..###.####s.##..",
    "..##..####s..#..",
    "..##..####s..#..",
    "......####s.....",
    "......##.ss.....",
    "......##..s.....",
    "......##..s.....",
    "......##..s.....",
    ".....###..ss....",
    "................",
    "................",
]


def main() -> None:
    w, h = len(ART[0]), len(ART)
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    body = {(x, y) for y, row in enumerate(ART) for x, c in enumerate(row) if c != "."}
    for x, y in body:
        img.putpixel((x, y), SHADE if ART[y][x] == "s" else FILL)
    for y in range(h):
        for x in range(w):
            if (x, y) in body:
                continue
            if any((x + dx, y + dy) in body for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))):
                img.putpixel((x, y), INK)
    out = Path(__file__).resolve().parents[2] / "assets/ui/survival/body.png"
    img.save(out)
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
