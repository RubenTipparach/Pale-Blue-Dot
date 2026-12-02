"""Solaria's two greens side by side, for the owner to pick (`intro-cutscene`
design 23y; owner, 2026-12-02: "maybe a more vibrant yellowish green? or just
vibrant green plants?").

One row per palette (`tools/art/flora_sheets.py`'s GREENS: "lime", shipped,
and "green"): its meadow, leaf, blossom and flowered-meadow tiles at 4x, then
Solaria's species drawn with that palette (`tools/art/flora_preview.py`).
Every image keeps its own aspect ratio.

    python3 tools/art/solaria_greens.py docs/screenshots/intro-engine/preview-solaria-greens.png
"""

import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
ART = ROOT / "tools" / "art"
SLOT = 15  # verdigris_garden


def main():
    out = Path(sys.argv[1])
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        for greens, label in (("lime", "vibrant yellow-green (shipped)"), ("green", "vibrant green")):
            atlas = Path(tmp) / f"atlas-{greens}.png"
            subprocess.run([sys.executable, ART / "flora_sheets.py", "--compare", greens, atlas], check=True)
            trees = Path(tmp) / f"trees-{greens}.png"
            subprocess.run([sys.executable, ART / "flora_preview.py", "solaria", trees, "--atlas", atlas], check=True)
            a = Image.open(atlas).convert("RGB")
            x0, y0 = (SLOT % 4) * 128, (SLOT // 4) * 128
            tiles = [a.crop((x0 + c * 32, y0 + r * 32, x0 + c * 32 + 32, y0 + r * 32 + 32)).resize((128, 128), Image.NEAREST)
                     for c, r in ((0, 0), (0, 2), (1, 2), (3, 2))]
            t = Image.open(trees).convert("RGB")
            t = t.resize((t.width * 450 // t.height, 450), Image.LANCZOS)
            row = Image.new("RGB", (20 + 2 * 138 + 20 + t.width, 490), (30, 28, 40))
            d = ImageDraw.Draw(row)
            d.text((20, 8), label, fill=(240, 240, 240))
            for k, tile in enumerate(tiles):
                row.paste(tile, (20 + (k % 2) * 138, 30 + (k // 2) * 138))
            row.paste(t, (20 + 2 * 138 + 20, 30))
            rows.append(row)
    w = max(r.width for r in rows)
    sheet = Image.new("RGB", (w, sum(r.height for r in rows)), (30, 28, 40))
    y = 0
    for r in rows:
        sheet.paste(r, (0, y))
        y += r.height
    sheet.save(out)
    print(f"wrote {out} ({sheet.width} x {sheet.height})")


if __name__ == "__main__":
    main()
