#!/usr/bin/env python3
"""Draw the shipyard props' own textures (`vehicle-yards` design 11.1),
into assets/textures/settlement/ beside the set they are drawn from:

- `caisson_wet`: the caisson's boards below the tide, `boards_weathered`
  darkened by the sea, with weed and barnacles; tiles with it row for row;
- `caisson_tide`: the band the tide line runs along, 2 m by 1 m: the rows
  8 to 23 of `boards_weathered` above an uneven dark scum line, the same
  rows of `caisson_wet` below it, so the dry boards, the band and the wet
  boards meet without a seam;
- `oak_end`: a squared oak's end grain, mapped once on a timber's end:
  rings round an off-centre pith and the checks split out from it;
- `yard_window` and `yard_window_glow`: a four-pane window by day, and the
  same window lit, black where it does not glow (the game's emissive map,
  as `city_facade_glow` is);
- `lantern_glass` and `lantern_glass_glow`: a lantern's pane, by day and
  lit;
- `yard_sign`: the office's sign board, an anchor painted on boards; no
  words (every word the player reads is the locale file's).

Every colour is snapped to the colours of the settlement textures it is
drawn from (`boards_weathered`, `timber`, `iron`, `leaves`, `stone`,
`glasshouse`, `embers`, `forgefire`), so it stays in the set's palette; no
outline. Each gets its row in the settlement manifest.

    python3 tools/art/shipyard_art.py            # write the PNGs and rows
    python3 tools/art/shipyard_art.py --check    # fail if any differs

Deterministic: a fixed seed per texture, sorted palettes.
"""

import random
import re
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2] / "assets" / "textures" / "settlement"
MANIFEST = ROOT / "manifest.ron"

# name -> (width, height, repeat_m), as the manifest gives them.
ROWS = [
    ("caisson_wet", 32, 32, 2.0),
    ("caisson_tide", 32, 16, 2.0),
    ("oak_end", 16, 16, 0.0),
    ("yard_window", 16, 16, 0.0),
    ("yard_window_glow", 16, 16, 0.0),
    ("lantern_glass", 16, 16, 0.0),
    ("lantern_glass_glow", 16, 16, 0.0),
    ("yard_sign", 32, 16, 0.0),
]


def load(name):
    return Image.open(ROOT / f"{name}.png").convert("RGBA")


def pixels(img):
    w, h = img.size
    return [img.getpixel((x, y)) for y in range(h) for x in range(w)]


def colours(*names):
    out = set()
    for n in names:
        out.update(c[:3] for c in pixels(load(n)) if c[3] == 255)
    return sorted(out)


def snap(c, pal):
    return min(pal, key=lambda p: (p[0] - c[0]) ** 2 + (p[1] - c[1]) ** 2 + (p[2] - c[2]) ** 2)


def mix(a, b, t):
    return tuple(int(round(a[k] + (b[k] - a[k]) * t)) for k in range(3))


def scale(c, s):
    return tuple(max(0, min(255, int(round(v * s)))) for v in c)


def wet(seed=11):
    """`boards_weathered` as the sea leaves it: darker, greener low in the
    boards' grain, weed hanging in strands, barnacles in clusters."""
    src = load("boards_weathered")
    pal = colours("boards_weathered", "timber", "leaves", "iron", "stone")
    rnd = random.Random(seed)
    weed = (52, 74, 40)
    out = Image.new("RGBA", (32, 32))
    strands = [(rnd.randrange(32), rnd.randrange(5, 14)) for _ in range(7)]
    for y in range(32):
        for x in range(32):
            c = src.getpixel((x, y))[:3]
            c = mix(scale(c, 0.74), weed, 0.3)
            for sx, ln in strands:
                top = (sx * 7) % 32
                if x == sx and (y - top) % 32 < ln:
                    c = mix(c, (66, 104, 44), 0.8)
            out.putpixel((x, y), c + (255,))
    for _ in range(9):
        bx, by = rnd.randrange(32), rnd.randrange(32)
        for dx, dy in ((0, 0), (1, 0), (0, 1)):
            if rnd.random() < 0.7:
                out.putpixel(((bx + dx) % 32, (by + dy) % 32), (150, 140, 120, 255))
    return snapped(out, pal)


def tide(wet_img, seed=12):
    """The band the tide line runs along: rows 8-23 of the dry boards and
    of the wet, met at an uneven scum line near the middle."""
    dry = load("boards_weathered")
    pal = colours("boards_weathered", "timber", "leaves", "iron", "stone", "dirt")
    rnd = random.Random(seed)
    out = Image.new("RGBA", (32, 16))
    line = []
    h = 8
    for x in range(32):
        h = max(6, min(10, h + rnd.choice((-1, 0, 0, 1))))
        line.append(h)
    for y in range(16):
        for x in range(32):
            b = line[x]
            if y > b:
                c = wet_img.getpixel((x, y + 8))[:3]
            elif y == b:
                c = (49, 45, 42)
            elif y >= b - 2:
                # Salt and stain dried just above the line.
                c = mix(dry.getpixel((x, y + 8))[:3], (120, 110, 92), 0.35 if (x + y) % 3 else 0.6)
            else:
                c = dry.getpixel((x, y + 8))[:3]
            out.putpixel((x, y), c + (255,))
    # Keep the top rows the dry boards' own, so it meets them without a seam.
    for y in range(3):
        for x in range(32):
            out.putpixel((x, y), dry.getpixel((x, y + 8)))
    return snapped(out, pal)


def oak_end(seed=13):
    """End grain: rings round a pith off the middle, two checks split out
    from it, the sapwood a little paler at the rim."""
    pal = colours("timber", "plank", "boards")
    rnd = random.Random(seed)
    light, dark = (150, 104, 62), (96, 62, 36)
    px, py = 6.6, 7.4
    out = Image.new("RGBA", (16, 16))
    checks = [rnd.uniform(0, 6.283) for _ in range(2)]
    import math

    for y in range(16):
        for x in range(16):
            dx, dy = x + 0.5 - px, y + 0.5 - py
            r = math.hypot(dx, dy) + 0.4 * math.sin(math.atan2(dy, dx) * 3)
            ring = (r % 2.2) < 0.8
            c = dark if ring else light
            if r > 9.0:
                c = mix(c, (170, 128, 84), 0.4)
            a = math.atan2(dy, dx)
            for ca in checks:
                d = abs((a - ca + math.pi) % (2 * math.pi) - math.pi)
                if d * r < 0.5 and 1.2 < r < 8.5:
                    c = (58, 38, 24)
            if x in (0, 15) or y in (0, 15):
                c = mix(c, dark, 0.3)
            out.putpixel((x, y), c + (255,))
    return snapped(out, pal + [(58, 38, 24)])


def window(lit):
    """A four-pane sash: timber frame and bars, dark glass with a glint by
    day; amber panes, the bars black, when lit."""
    tpal = colours("timber")
    gpal = colours("glasshouse")
    fire = colours("embers", "forgefire")
    out = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            frame = x in (0, 1, 14, 15) or y in (0, 1, 14, 15) or x in (7, 8) or y in (7, 8)
            if frame:
                c = (0, 0, 0) if lit else snap((86, 56, 33) if (x + y) % 5 else (98, 64, 38), tpal)
            elif lit:
                # Brighter toward each pane's lower middle, where the lamp is.
                cx = 4.5 if x < 8 else 11.5
                d = abs(x - cx) + (13 - y if y > 8 else 6 - y) * 0.6
                c = snap((250, 198, 92) if d < 3.5 else (236, 136, 42), fire)
            else:
                c = gpal[0]
                if (x, y) in ((3, 3), (4, 4), (10, 3), (11, 4), (3, 10), (10, 10)):
                    c = gpal[1]
            out.putpixel((x, y), c + (255,))
    return out


def lantern(lit):
    """A lantern's pane: a thin iron edge and leading, the glass smoky by
    day; the flame's glow in the middle, warmer low, when lit."""
    ipal = colours("iron")
    gpal = colours("glasshouse")
    fire = colours("forgefire", "embers")
    out = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            edge = x in (0, 15) or y in (0, 15)
            if edge:
                c = (0, 0, 0) if lit else ipal[2]
            elif lit:
                d = ((x - 7.5) ** 2 + ((y - 9.5) * 0.8) ** 2) ** 0.5
                c = snap((255, 240, 184) if d < 2.5 else (252, 206, 92) if d < 5 else (240, 140, 40), fire)
            else:
                # Smoky glass, a soft streak of sky down its left.
                c = gpal[1] if x in (3, 4) and 2 < y < 13 else gpal[0]
            out.putpixel((x, y), c + (255,))
    return out


def sign(seed=14):
    """The office's sign: three boards, an anchor painted on in pale paint,
    worn where the weather takes it. No words."""
    src = load("plank_weathered")
    pal = colours("plank_weathered", "timber", "stone")
    rnd = random.Random(seed)
    paint = (196, 182, 150)
    out = Image.new("RGBA", (32, 16))
    for y in range(16):
        for x in range(32):
            out.putpixel((x, y), src.getpixel((x, y + 4)))
    # The anchor: a ring, a shank, a stock, and the arms curving up.
    pts = set()
    for x in (15, 16):
        for y in range(4, 13):
            pts.add((x, y))
    for x in range(12, 20):
        pts.add((x, 5))
    for dx, dy in ((-1, 0), (1, 0), (0, -1)):
        pts.add((15 + dx + (1 if dx > 0 else 0), 2 + dy + 1))
    pts.update({(15, 2), (16, 2), (14, 3), (17, 3)})
    for k, x in enumerate(range(10, 22)):
        y = 12 - (1 if k in (1, 10) else 0) - (2 if k in (0, 11) else 0)
        y = 12 if 3 <= k <= 8 else y
        pts.add((x, y))
    pts.update({(10, 9), (21, 9), (9, 9), (22, 9)})
    for p in sorted(pts):
        if rnd.random() < 0.88:
            out.putpixel(p, paint + (255,))
    # Edge boards a shade darker, where the frame overlaps.
    for x in range(32):
        for y in (0, 15):
            out.putpixel((x, y), scale(out.getpixel((x, y))[:3], 0.75) + (255,))
    for y in range(16):
        for x in (0, 31):
            out.putpixel((x, y), scale(out.getpixel((x, y))[:3], 0.75) + (255,))
    return snapped(out, pal + [paint])


def snapped(img, pal):
    out = Image.new("RGBA", img.size)
    for y in range(img.size[1]):
        for x in range(img.size[0]):
            out.putpixel((x, y), snap(img.getpixel((x, y))[:3], pal) + (255,))
    return out


def images():
    w = wet()
    return {
        "caisson_wet": w,
        "caisson_tide": tide(w),
        "oak_end": oak_end(),
        "yard_window": window(False),
        "yard_window_glow": window(True),
        "lantern_glass": lantern(False),
        "lantern_glass_glow": lantern(True),
        "yard_sign": sign(),
    }


def manifest_text():
    text = MANIFEST.read_text()
    if "tools/art/shipyard_art.py" in text:
        text = re.sub(r"    // `vehicle-yards` design 11\.1.*?shipyard_art\.py\.\n(    \(name: .*\n)+", "", text)
    block = "    // `vehicle-yards` design 11.1: the shipyard props', drawn by tools/art/shipyard_art.py.\n"
    block += "".join(
        '    (name: "%s", width: %d, height: %d, repeat_m: %.1f),\n' % r for r in ROWS
    )
    i = text.rindex("  ],")
    return text[:i] + block + text[i:]


def main():
    check = "--check" in sys.argv
    bad = []
    for name, img in images().items():
        path = ROOT / f"{name}.png"
        if check:
            if not path.exists() or pixels(load(name)) != pixels(img):
                bad.append(name)
        else:
            img.save(path)
            print(path.name)
    text = manifest_text()
    if check:
        if MANIFEST.read_text() != text:
            bad.append("manifest.ron")
        if bad:
            sys.exit("differs: " + ", ".join(bad))
        return
    MANIFEST.write_text(text)


if __name__ == "__main__":
    main()
