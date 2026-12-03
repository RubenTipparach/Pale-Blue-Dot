#!/usr/bin/env python3
"""The paints of M38 Land Transport's machines (`intro-cutscene` design 33),
for the early car, the small truck and the tank engine baked by
`land_transport_models.py`.

M38 (docs/mockups/land-transport.html, version 2, approved by the owner on
2026-11-22) paints each of its materials at 32 px over 2 m with its
`PAINT` table: a flat base colour with a little noise and, for some, a few
texels of the next tone. These are those paints redrawn here texel by
texel from the same colours and the same rules, with a seeded hash in
place of the page's `rng`, into the settlement set beside the towns'
textures, each with its manifest row (`repeat_m: 2.0`, M38's 2 m a
repeat), sampled nearest:

| Texture | M38 | What |
| --- | --- | --- |
| lt_green | `green` | the car's and the engine's dull green paint |
| lt_oxide | `oxide` | the truck's oxide red paint |
| lt_black | `black` | chassis, wings, smokebox, posts |
| lt_brass | `brass` | the radiator, lamps, the engine's dome |
| lt_rubber | `rubber` | tyres |
| lt_red | `red` | the engine's buffer beams, a tail lamp |
| lt_glass | `glass` | windows and lamp glass, dark by day |
| lt_roof | `roof` | a cab's roof |
| lt_coal | `coal` | the engine's bunker |
| lt_canvas | `canvas` | the car's hood, a stripe every 4 texels |
| lt_leather | `leather` | the car's seats |
| lt_sack | `sack` | a sack in the truck's bed |
| lt_crate | `crate` | a crate: its frame and its brace |
| lt_wheelcar | `wheelcar` | the car's wheel face: a brass hub, ten wooden spokes |
| lt_disc | `disc` | the truck's pressed disc wheel |
| lt_trainwheel | `trainwheel` | the engine's wheel: red spokes, an iron rim |

A wheel face is painted on the disc, never modelled (CLAUDE.md). M38 cuts
the car's wheel open between its spokes; here the gaps are the dark of the
wheel's inside, so the face stays one opaque disc.

    python3 tools/art/land_transport_art.py            # write them
    python3 tools/art/land_transport_art.py --check    # fail if any differs
"""

import math
import re
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "textures" / "settlement"
MANIFEST = OUT / "manifest.ron"
N = 32


def h(x, y, s):
    """A hash in 0..1 (the page's `rng` stood in for by position and seed)."""
    v = (x * 374761393 + y * 668265263 + s * 2246822519) & 0xFFFFFFFF
    v = ((v ^ (v >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((v ^ (v >> 16)) & 0xFFFFFFFF) / 4294967296.0


def rgb(hexc):
    return ((hexc >> 16) & 255, (hexc >> 8) & 255, hexc & 255)


def shade(col, f):
    return tuple(max(0, min(255, int(round(c * f)))) for c in col)


def fill(base, v, seed, specks=(), stripes=None):
    """M38's `fill`: the base colour times 1 + (noise - 0.5) * v, then
    `specks` (colour, count) texels of other tones, and an optional stripe
    colour every `stripes` rows."""
    col = rgb(base)
    px = {}
    for y in range(N):
        for x in range(N):
            px[x, y] = shade(col, 1 + (h(x, y, seed) - 0.5) * v)
    if stripes:
        tone, every = stripes
        for y in range(0, N, every):
            for x in range(N):
                px[x, y] = rgb(tone)
    for k, (tone, count) in enumerate(specks):
        for i in range(count):
            x = int(h(i, k, seed + 7) * N)
            y = int(h(i, k, seed + 13) * N)
            px[x, y] = rgb(tone)
    return px


def crate(seed):
    px = fill(0x8F6D44, 0.1, seed)
    for y in range(N):
        for x in range(N):
            if x < 3 or x > 28 or y < 3 or y > 28 or abs(x - y) < 2:
                px[x, y] = rgb(0x6C4E2E)
    return px


def wheel_cap(rim, spoke, hub, spokes, open_, seed):
    """M38's `wheelCap`: a rim ring, a hub, `spokes` spokes; between them
    the wheel's dark inside (open) or the spoke colour shaded (a disc)."""
    px = {}
    for y in range(N):
        for x in range(N):
            dx, dy = x + 0.5 - N / 2, y + 0.5 - N / 2
            d = math.hypot(dx, dy)
            a = math.atan2(dy, dx)
            sp = abs(((a / (2 * math.pi) * spokes) % 1 + 1) % 1 - 0.5) * 2 * math.pi * d / spokes
            if d >= 12.5:
                px[x, y] = shade(rgb(rim), 0.92 + h(x, y, seed) * 0.12)
            elif d < 4:
                px[x, y] = shade(rgb(hub), 0.8 if d < 2 else 1.0)
            elif sp > math.pi * d / spokes - 1.1:
                px[x, y] = shade(rgb(spoke), 0.95 + h(x, y, seed) * 0.1)
            elif open_:
                px[x, y] = rgb(0x1A1714)
            else:
                px[x, y] = shade(rgb(spoke), 0.62)
    return px


TEXTURES = {
    "lt_green": lambda s: fill(0x3E5A3A, 0.06, s, [(0x4E6A48, 12)]),
    "lt_oxide": lambda s: fill(0x8A4A2E, 0.07, s, [(0x6E3A24, 14)]),
    "lt_black": lambda s: fill(0x2A2A2C, 0.1, s),
    "lt_brass": lambda s: fill(0xA8843E, 0.1, s),
    "lt_rubber": lambda s: fill(0x262422, 0.12, s),
    "lt_red": lambda s: fill(0x8A3226, 0.06, s),
    "lt_glass": lambda s: fill(0x1D2A33, 0.05, s),
    "lt_roof": lambda s: fill(0x55575A, 0.08, s),
    "lt_coal": lambda s: fill(0x26252A, 0.3, s, [(0x4A4A52, 40)]),
    "lt_canvas": lambda s: fill(0xCFC3A3, 0.06, s, stripes=(0xB9AD8E, 4)),
    "lt_leather": lambda s: fill(0x5C3B24, 0.12, s),
    "lt_sack": lambda s: fill(0xA88F63, 0.1, s, [(0x8E774F, 40)]),
    "lt_crate": crate,
    "lt_wheelcar": lambda s: wheel_cap(0x262422, 0x8A5E34, 0xA8843E, 10, True, s),
    "lt_disc": lambda s: wheel_cap(0x262422, 0x3F4A44, 0x2A2A2C, 6, False, s),
    "lt_trainwheel": lambda s: wheel_cap(0x3F3F44, 0x8A3226, 0x2A2A2C, 10, False, s),
}


def image(name, k):
    px = TEXTURES[name](1 + k * 977)
    img = Image.new("RGBA", (N, N))
    for (x, y), c in px.items():
        img.putpixel((x, y), c + (255,))
    return img


def manifest_text(text):
    rows = "".join("    (name: \"%s\", width: 32, height: 32, repeat_m: 2.0),\n" % n for n in TEXTURES)
    # in place where they stand, so the other scripts' rows keep their order
    lines = text.splitlines(keepends=True)
    mine = [k for k, line in enumerate(lines) if line.startswith('    (name: "lt_')]
    if mine:
        rest = [line for k, line in enumerate(lines) if k not in mine]
        return "".join(rest[:mine[0]]) + rows + "".join(rest[mine[0]:])
    at = text.rindex("  ],")
    return text[:at] + rows + text[at:]


def main():
    check = "--check" in sys.argv
    bad = []
    for k, name in enumerate(TEXTURES):
        img = image(name, k)
        path = OUT / (name + ".png")
        if check:
            if not path.exists() or list(Image.open(path).convert("RGBA").getdata()) != list(img.getdata()):
                bad.append(path)
        else:
            img.save(path)
    text = MANIFEST.read_text()
    want = manifest_text(text)
    if check:
        if want != text:
            bad.append(MANIFEST)
        if bad:
            sys.exit("differs: %s" % ", ".join(str(p.relative_to(ROOT)) for p in bad))
        return
    MANIFEST.write_text(want)
    print(len(TEXTURES), "textures")


if __name__ == "__main__":
    main()
