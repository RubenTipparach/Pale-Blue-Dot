"""Draw the candidate multi-tone needle tile for the conifer-shading mockup.

openspec/changes/conifer-shading, design 3 option C: a 32 px needle tile
with a real ramp, a darker base toward the card's root (v = 0), mid tones,
and lighter tips (v = 1), in the same greens as
assets/textures/settlement/needles.png. Each needle (a band of the card
mask's slanting stripes, `maskOf` mask 2 in the foliage mockup) takes one
tone with a small step of its own, so the ramp reads as strands, not noise.
No outline, lit from the top as the tile is laid (the tip is up the card).

The owner approved the mockup on 2026-12-02, so the tile is the game's:
it is written to assets/textures/flora/needles_ramp.png (its row is in
assets/textures/flora/manifest.ron; pbd_core::tree_kit::KIT_TILES loads
it for the pine and the krummholz) and, byte for byte, to the mockup's
copy docs/mockups/foliage/conifer/needles_ramp.png.

Rows run top down in the PNG; the mockup and the game sample it with
v = 1 at the top row, so row 0 holds the tips.

    python3 tools/art/needles_ramp.py
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/textures/flora/needles_ramp.png"
MOCKUP = ROOT / "docs/mockups/foliage/conifer/needles_ramp.png"
N = 32

# The ramp, darkest first. The middle three are needles.png's own darkest,
# middle and lightest greens; the ends are one step past them in the same hue.
RAMP = [
    (0x18, 0x2C, 0x1B),  # base, in the crown's shade (new, one step below)
    (0x22, 0x3A, 0x24),  # needles.png's darkest
    (0x2D, 0x47, 0x2C),  # needles.png's middle
    (0x3F, 0x5F, 0x3A),  # needles.png's lightest
    (0x55, 0x78, 0x44),  # a tip, new growth (new, one step above, a touch warmer)
]


def hash2(x: int, y: int, s: int) -> float:
    h = (x * 374761393 + y * 668265263 + s * 1442695041) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 0xFFFFFFFF) / 4294967296.0


def main() -> None:
    img = Image.new("RGB", (N, N))
    for row in range(N):
        v = 1.0 - (row + 0.5) / N  # the card's v: 0 at the root, 1 at the tip
        for col in range(N):
            x = (col + 0.5) / N - 0.5
            # the needle this texel belongs to: the mask's slanting stripe
            band = int((v * 10.0 - abs(x) * 1.8) // 1)
            side = 0 if x < 0 else 1
            level = 0.1 + 0.85 * v  # the ramp root to tip
            level += (hash2(band, side, 7) - 0.5) * 0.34  # each needle a step of its own
            level += (hash2(col, row, 3) - 0.5) * 0.12  # a little texel grain
            if abs(x) < 0.035:
                level -= 0.2  # the twig up the middle, a shade under its needles
            k = max(0, min(len(RAMP) - 1, int(level * len(RAMP))))
            img.putpixel((col, row), RAMP[k])
    OUT.parent.mkdir(parents=True, exist_ok=True)
    img.save(OUT)
    MOCKUP.parent.mkdir(parents=True, exist_ok=True)
    MOCKUP.write_bytes(OUT.read_bytes())
    lum = sorted(0.2126 * r + 0.7152 * g + 0.0722 * b for r, g, b in img.getdata())
    p5, p95 = lum[int(0.05 * len(lum))], lum[int(0.95 * len(lum))]
    print(f"{OUT.relative_to(ROOT)}: luma p5 {p5:.1f}, p95 {p95:.1f}, ratio {p95 / p5:.2f}")


if __name__ == "__main__":
    main()
