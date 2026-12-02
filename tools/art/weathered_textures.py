#!/usr/bin/env python3
"""Draw the weathered house textures (`town-growth` design 9), into
assets/textures/settlement/<name>_weathered.png beside each source:

- boards, planks and timber gone grey: the sun bleaches the wood toward
  the grey of old fence boards, darker in the grain;
- thatch and shingle mossed: patches of the leaves' greens, heaviest low
  on each repeat where the wet sits;
- plaster stained: brown streaks running down from the top, as rain does.

A template house empty for 30 world days is drawn with these in place of
its kit's (`pbd_core::town_growth::WEATHERED`); no piece and no mesh
changes. Each is the size of its source, and its manifest row copies the
source's repeat, so its texels match the walls beside it. Every colour is
snapped to the colours of the source and of `leaves` (moss) or `dirt` (stains), so it stays in the
settlement set's palette; no outline.

    python3 tools/art/weathered_textures.py            # write the PNGs
    python3 tools/art/weathered_textures.py --check    # fail if any differs

Deterministic: a fixed seed per texture, integer maths, sorted palettes.
"""

import random
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2] / "assets" / "textures" / "settlement"

# (source, how it weathers)
TEXTURES = [
    ("plank", "grey"),
    ("boards", "grey"),
    ("timber", "grey"),
    ("thatch", "moss"),
    ("shingle", "moss"),
    ("plaster", "stain"),
]


def palette(names):
    colours = set()
    for name in names:
        image = Image.open(ROOT / f"{name}.png").convert("RGBA")
        colours.update(c[:3] for c in image.getdata() if c[3] == 255)
    return sorted(colours)


def nearest(colours, rgb):
    return min(colours, key=lambda c: sum((a - b) ** 2 for a, b in zip(c, rgb)))


def clamp(v):
    return max(0, min(255, int(v)))


def grey(rgb, amount):
    """Toward the bleached grey of old wood, `amount` of 100."""
    r, g, b = rgb
    lum = (r * 30 + g * 59 + b * 11) // 100
    target = (lum * 92 // 100, lum * 94 // 100, lum)
    return tuple(clamp(c + (t - c) * amount // 100) for c, t in zip(rgb, target))


def mix(a, b, amount):
    return tuple(clamp(x + (y - x) * amount // 100) for x, y in zip(a, b))


def draw(name, how):
    source = Image.open(ROOT / f"{name}.png").convert("RGBA")
    w, h = source.size
    rng = random.Random(sum(ord(c) for c in name) * 97 + 9)
    moss = palette(("leaves",))
    colours = palette((name,))
    if how == "grey":
        # Bleached wood has its own greys: allow them beside the source's.
        colours = sorted(set(colours) | {grey(c, 70) for c in colours})
    else:
        colours = sorted(set(colours) | set(moss))
    out = Image.new("RGBA", (w, h))
    # Moss patches: a few blobs, more low down; stains: streaks from the top.
    blobs = [
        (rng.randrange(w), h // 3 + rng.randrange(h - h // 3), 2 + rng.randrange(4))
        for _ in range(5)
    ]
    streaks = [(rng.randrange(w), 6 + rng.randrange(h // 2)) for _ in range(4)]
    for y in range(h):
        for x in range(w):
            r, g, b, a = source.getpixel((x, y))
            rgb = (r, g, b)
            if a == 0:
                out.putpixel((x, y), (0, 0, 0, 0))
                continue
            if how == "grey":
                rgb = grey(rgb, 70)
                if rng.randrange(9) == 0:
                    rgb = mix(rgb, (60, 60, 64), 18)
            elif how == "moss":
                rgb = grey(rgb, 45)
                for bx, by, br in blobs:
                    dx = min(abs(x - bx), w - abs(x - bx))
                    if dx * dx + (y - by) ** 2 <= br * br and rng.randrange(4):
                        rgb = mix(rgb, moss[(x * 7 + y * 3) % len(moss)], 75)
            else:
                rgb = grey(rgb, 20)
                for sx, length in streaks:
                    if abs(x - sx) <= 1 and y < length and rng.randrange(5):
                        rgb = mix(rgb, (110, 86, 58), 35 - 25 * y // max(length, 1))
            out.putpixel((x, y), nearest(colours, rgb) + (a,))
    return out


def main():
    check = "--check" in sys.argv
    stale = []
    for name, how in TEXTURES:
        image = draw(name, how)
        path = ROOT / f"{name}_weathered.png"
        if check:
            if not path.exists() or list(Image.open(path).convert("RGBA").getdata()) != list(
                image.getdata()
            ):
                stale.append(path.name)
        else:
            image.save(path)
            print(f"wrote {path.relative_to(ROOT.parents[2])}")
    if stale:
        print("stale: " + ", ".join(stale))
        sys.exit(1)


if __name__ == "__main__":
    main()
