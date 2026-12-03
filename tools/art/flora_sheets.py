"""Draw Sequoia's and Solaria's own biome sheets (`intro-cutscene` design 23y).

Two sheets in the tilesets' own layout (a 4 x 4 grid of 32 px tiles, see
`assets/tilesets/biomes.json`), drawn here in code so they can be redrawn:

- `umber_grove`  - Sequoia: tan sod (the mockup's 0xe8c890, no green grass),
  wine humus, blue-green stone, redwood bark (0xc07a5a), the rust crown
  (0xc0603a), the giant mushroom's pale stalk (0xf0e4d8) and its pink cap
  (0xe89aaa).
- `verdigris_garden` - Solaria: a vibrant yellow-green meadow and leaves
  (owner, 2026-12-02: "a more vibrant yellowish green", over the first
  teal), plum loam, lilac-grey stone, a pale silver bark, the blossom crown
  (yellow-green with lilac and white flowers).

Both names sort after `tundra`, so the atlas's existing slots never move.
Each tile is drawn at 32 x 32 and written into a 1280 px sheet so that
`tools/build_tileset_atlas.py`'s sample points (`(tile + 0.025 + pixel *
0.95) / 4`) land on exactly the drawn texel, then the atlas is rebuilt with
that tool. Every tile tiles: the noise is periodic over 32 texels.

    python3 tools/art/flora_sheets.py          # write both sheets
    python3 tools/build_tileset_atlas.py       # bake them into atlas.png
"""

from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "tilesets"
T = 32
SHEET = 1280
TILE_PX = SHEET // 4


def hexrgb(h):
    return np.array([(h >> 16) & 255, (h >> 8) & 255, h & 255], dtype=np.float64)


def ramp(*hexes):
    return [hexrgb(h) for h in hexes]


def pnoise(seed, cells):
    """Periodic value noise over a 32 px tile, `cells` lattice cells a side."""
    rng = np.random.default_rng(seed)
    g = rng.random((cells, cells))
    y, x = np.mgrid[0:T, 0:T] / T * cells
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - x0, y - y0
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    x1, y1 = (x0 + 1) % cells, (y0 + 1) % cells
    x0, y0 = x0 % cells, y0 % cells
    a = g[y0, x0] * (1 - fx) + g[y0, x1] * fx
    b = g[y1, x0] * (1 - fx) + g[y1, x1] * fx
    return a * (1 - fy) + b * fy


def fbm(seed, base=4):
    return 0.55 * pnoise(seed, base) + 0.3 * pnoise(seed + 1, base * 2) + 0.15 * pnoise(seed + 2, base * 4)


def paint(levels, pal):
    """Index a 0..1 field into a palette ramp (dark to light)."""
    n = len(pal)
    idx = np.clip((levels * n).astype(int), 0, n - 1)
    out = np.zeros((T, T, 3))
    for i, c in enumerate(pal):
        out[idx == i] = c
    return out


def jitter(seed, amount=0.08):
    return (np.random.default_rng(seed).random((T, T)) - 0.5) * amount


def wrap_disc(img, cx, cy, r, colour, rx=None):
    rx = r if rx is None else rx
    for y in range(T):
        for x in range(T):
            dx = min(abs(x - cx), T - abs(x - cx))
            dy = min(abs(y - cy), T - abs(y - cy))
            if (dx / rx) ** 2 + (dy / r) ** 2 <= 1.0:
                img[y, x] = colour


# ---- tile painters ----


def ground(seed, pal, blades=None):
    """A ground top: mottled sward, with short blades of the lighter tones."""
    f = fbm(seed) + jitter(seed + 9, 0.22)
    img = paint(np.clip(f, 0, 0.999), pal)
    if blades is not None:
        rng = np.random.default_rng(seed + 3)
        for _ in range(70):
            x, y = rng.integers(0, T, 2)
            h = rng.integers(2, 4)
            c = blades[rng.integers(0, len(blades))]
            for k in range(h):
                img[(y - k) % T, (x + (k if rng.random() < 0.3 else 0)) % T] = c
    return img


def side(top, earth, seed, lip_pal):
    """The ground over the earth: the top's sward in a ragged band, then earth."""
    img = earth.copy()
    rng = np.random.default_rng(seed)
    depth = 7 + (pnoise(seed, 4)[0] * 6).astype(int)
    for x in range(T):
        d = depth[x] + rng.integers(-1, 2)
        for y in range(d):
            img[y, x] = top[y, x]
        img[d % T, x] = lip_pal[0]
        if rng.random() < 0.35:
            img[(d + 1) % T, x] = top[(d + 1) % T, x]
    return img


def earth(seed, pal, grit):
    f = fbm(seed, 4) + jitter(seed + 1, 0.25)
    img = paint(np.clip(f, 0, 0.999), pal)
    rng = np.random.default_rng(seed + 5)
    for _ in range(26):
        x, y = rng.integers(0, T, 2)
        img[y, x] = grit[rng.integers(0, len(grit))]
    return img


def stones(seed, pal, seam):
    """Cobbles: a periodic Voronoi of rounded stones with dark seams, lit from the upper left."""
    rng = np.random.default_rng(seed)
    pts = rng.random((13, 2)) * T
    y, x = np.mgrid[0:T, 0:T] + 0.5
    best = np.full((T, T), 1e9)
    second = np.full((T, T), 1e9)
    owner = np.zeros((T, T), int)
    for i, (px, py) in enumerate(pts):
        for ox in (-T, 0, T):
            for oy in (-T, 0, T):
                d = np.hypot(x - px - ox, y - py - oy)
                closer = d < best
                second = np.where(closer, best, np.minimum(second, d))
                owner = np.where(closer, i, owner)
                best = np.where(closer, d, best)
                del closer
    edge = second - best
    shade = np.zeros((T, T))
    for i, (px, py) in enumerate(pts):
        m = owner == i
        dx = ((x - px + T / 2) % T) - T / 2
        dy = ((y - py + T / 2) % T) - T / 2
        shade[m] = 0.55 - 0.05 * (dx[m] + dy[m]) / 3 + rng.random() * 0.15
    shade += jitter(seed + 2, 0.12)
    img = paint(np.clip(shade, 0, 0.999), pal)
    img[edge < 1.0] = seam
    return img


def ore(base, seed, fleck):
    img = base.copy()
    rng = np.random.default_rng(seed)
    for _ in range(6):
        cx, cy = rng.integers(0, T, 2)
        wrap_disc(img, cx, cy, 1.6, fleck[1])
        img[cy % T, cx % T] = fleck[2]
        img[(cy + 1) % T, (cx + 1) % T] = fleck[0]
    return img


def bark(seed, pal, crack):
    """Vertical fibrous bark: long ridges, dark furrows, lit from the left."""
    rng = np.random.default_rng(seed)
    img = np.zeros((T, T, 3))
    wave = pnoise(seed + 1, 4)
    for x in range(T):
        col = 0.45 + 0.35 * np.sin(x * 0.85 + seed) + 0.2 * rng.random()
        for y in range(T):
            v = np.clip(col + 0.25 * (wave[y, x] - 0.5) + rng.normal(0, 0.06), 0, 0.999)
            img[y, x] = pal[int(v * len(pal))]
    for _ in range(7):
        x = rng.integers(0, T)
        y = rng.integers(0, T)
        for k in range(rng.integers(8, 20)):
            img[(y + k) % T, (x + (k // 6)) % T] = crack
    return img


def rings(seed, pal, crack):
    y, x = np.mgrid[0:T, 0:T] - 15.5
    r = np.hypot(x, y)
    v = 0.5 + 0.35 * np.sin(r * 1.3) + jitter(seed, 0.15)
    img = paint(np.clip(v, 0, 0.999), pal)
    img[r > 15.2] = crack
    return img


def leaves(seed, pal, dark, extra=None):
    """A leaf mass: overlapping lens-shaped leaves, lit top-left, dark gaps."""
    rng = np.random.default_rng(seed)
    img = np.zeros((T, T, 3))
    img[:] = dark
    for _ in range(95):
        cx, cy = rng.random(2) * T
        ang = rng.random() * np.pi
        L, W = 2.6 + rng.random() * 1.6, 1.3 + rng.random() * 0.6
        tone = rng.integers(1, len(pal))
        for yy in range(-4, 5):
            for xx in range(-4, 5):
                u = xx * np.cos(ang) + yy * np.sin(ang)
                w = -xx * np.sin(ang) + yy * np.cos(ang)
                if (u / L) ** 2 + (w / W) ** 2 <= 1.0:
                    lit = tone + (1 if (u < -0.5 and w < 0) else 0) - (1 if (w > 0.6) else 0)
                    img[int(cy + yy) % T, int(cx + xx) % T] = pal[int(np.clip(lit, 0, len(pal) - 1))]
    if extra is not None:
        for _ in range(extra[1]):
            cx, cy = rng.integers(0, T, 2)
            c = extra[0][rng.integers(0, len(extra[0]))]
            for dx, dy in ((0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)):
                img[(cy + dy) % T, (cx + dx) % T] = c
            img[cy % T, cx % T] = extra[2]
    return img


def cap_skin(seed, pal, spot):
    """The mushroom's cap: a soft pink skin with paler spots and fine gills' blush."""
    f = fbm(seed, 4) * 0.7 + 0.3 + jitter(seed + 1, 0.1)
    img = paint(np.clip(f, 0, 0.999), pal)
    rng = np.random.default_rng(seed + 2)
    for _ in range(9):
        cx, cy = rng.integers(0, T, 2)
        wrap_disc(img, cx, cy, 1.4 + rng.random(), spot)
    return img


def stalk(seed, pal):
    rng = np.random.default_rng(seed)
    img = np.zeros((T, T, 3))
    for x in range(T):
        base = 0.55 + 0.25 * np.sin(x / T * 2 * np.pi * 2)
        for y in range(T):
            v = np.clip(base + rng.normal(0, 0.08), 0, 0.999)
            img[y, x] = pal[int(v * len(pal))]
    return img


def pebbles(seed, ground_img, pal, seam):
    img = ground_img.copy()
    rng = np.random.default_rng(seed)
    for _ in range(14):
        cx, cy = rng.integers(0, T, 2)
        r = 1.2 + rng.random() * 1.6
        wrap_disc(img, cx, cy, r + 0.7, seam)
        wrap_disc(img, cx, cy, r, pal[rng.integers(1, len(pal))])
        img[(cy - 1) % T, (cx - 1) % T] = pal[-1]
    return img


def boards(seed, pal, seam):
    img = np.zeros((T, T, 3))
    rng = np.random.default_rng(seed)
    for b in range(4):
        tone = 0.35 + rng.random() * 0.4
        for y in range(b * 8, b * 8 + 8):
            for x in range(T):
                v = np.clip(tone + 0.15 * np.sin(x * 0.4 + b) + rng.normal(0, 0.05), 0, 0.999)
                img[y, x] = pal[int(v * len(pal))]
        img[b * 8 + 7, :] = seam
        img[b * 8: b * 8 + 7, (b * 11 + 5) % T] = seam
    return img


def tilled(seed, pal, ridge):
    img = earth(seed, pal, [ridge])
    for y in range(T):
        if y % 6 in (0, 1):
            img[y, :] = ridge if y % 6 == 0 else pal[-1]
    return img


def roots(seed, base, pal):
    img = base.copy()
    rng = np.random.default_rng(seed)
    for _ in range(5):
        x, y = rng.random(2) * T
        a = rng.random() * np.pi * 2
        for _k in range(40):
            img[int(y) % T, int(x) % T] = pal[1]
            img[int(y + 1) % T, int(x) % T] = pal[0]
            a += rng.normal(0, 0.35)
            x += np.cos(a)
            y += np.sin(a)
    return img


def flowers(seed, base, petals, centre):
    img = base.copy()
    rng = np.random.default_rng(seed)
    for _ in range(12):
        cx, cy = rng.integers(0, T, 2)
        c = petals[rng.integers(0, len(petals))]
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            img[(cy + dy) % T, (cx + dx) % T] = c
        img[cy % T, cx % T] = centre
    return img


# ---- the two sheets ----


def umber_grove():
    """Sequoia: tan sod, humus, blue-green stone, redwood bark, rust crown, glowing pink caps."""
    sod = ramp(0x8a6a44, 0xa9845a, 0xc6a06e, 0xdcbc86, 0xecd29e)
    sod_blades = ramp(0xe8c890, 0xf2dcaa, 0xb48e5e)
    humus = ramp(0x3c2220, 0x52302a, 0x683e32, 0x7c4e3c)
    stone = ramp(0x2c4448, 0x3d5a5c, 0x527272, 0x6c8c88, 0x88a6a0)
    bark_r = ramp(0x5a2a1e, 0x7e3e2a, 0xa0583e, 0xc07a5a, 0xd89a76)
    crown = ramp(0x5c2414, 0x82341c, 0xa44a28, 0xc0603a, 0xd8804e, 0xeca26a)
    stalk_r = ramp(0xb8a898, 0xd2c4b2, 0xe4d8c6, 0xf0e4d8, 0xfaf2e8)
    cap = ramp(0xa85a6c, 0xc8788a, 0xe89aaa, 0xf4b8c4)
    top = ground(11, sod, sod_blades)
    hum = earth(12, humus, [hexrgb(0x8a5a44), hexrgb(0x2a1816)])
    st = stones(13, stone, hexrgb(0x1c2c30))
    t = {
        (0, 0): top,
        (1, 0): side(top, hum, 14, [hexrgb(0x6e5034)]),
        (2, 0): hum,
        (3, 0): st,
        (0, 1): ore(st, 15, ramp(0x7a3a1a, 0xc06a2a, 0xf0a050)),
        (1, 1): stalk(16, stalk_r),
        (2, 1): bark(17, bark_r, hexrgb(0x3a1810)),
        (3, 1): rings(18, ramp(0x8a4a30, 0xb46a46, 0xd08c62, 0xe4a87c), hexrgb(0x5a2a1e)),
        (0, 2): leaves(19, crown, hexrgb(0x3c180e)),
        (1, 2): cap_skin(20, cap, hexrgb(0xfce0e6)),
        (2, 2): stones(21, ramp(0x3a4a3e, 0x4e6650, 0x6a8064, 0x8c9a76), hexrgb(0x1c2a24)),
        (3, 2): ground(22, ramp(0x7e6040, 0x9c7c52, 0xb89466, 0xccac7c), sod_blades),
        (0, 3): pebbles(23, top, stone, hexrgb(0x5a4430)),
        (1, 3): boards(24, bark_r, hexrgb(0x3a1810)),
        (2, 3): tilled(25, humus, hexrgb(0x8a5a44)),
        (3, 3): roots(26, hum, ramp(0x2a1410, 0x8a4a34)),
    }
    return t


# Solaria's greens (owner, 2026-12-02: "I dont like teal plants, maybe a more
# vibrant yellowish green? or just vibrant green plants?"): the shipped sheet is
# the vibrant yellow-green ("lime"); "green" is the pure vibrant green drawn
# beside it for the owner to pick (`--compare`), and "teal" the first palette.
GREENS = {
    "lime": dict(
        meadow=(0x3a6a10, 0x4e8a14, 0x68a81c, 0x88c626, 0xaee03e),
        blades=(0xc6ee5c, 0xe0fc86, 0x5a9818),
        leaf=(0x264f0a, 0x386e0e, 0x4e8e14, 0x68ae1c, 0x88cc28, 0xb0e84a),
        dark=0x142a06,
        lip=0x2c5a0c,
        moss=(0x3a5a26, 0x527a30, 0x6c963a, 0x8cb048),
        moss_seam=0x1c2c12,
        ore=(0x3a6a10, 0x7ab828, 0xd0f870),
    ),
    "green": dict(
        meadow=(0x1c6420, 0x26842a, 0x30a236, 0x46c048, 0x6cda68),
        blades=(0x94ee8c, 0xbcfcb0, 0x229428),
        leaf=(0x124e18, 0x1c6c22, 0x268a2c, 0x32a838, 0x46c44a, 0x74de6e),
        dark=0x0a2a0e,
        lip=0x145a18,
        moss=(0x2a5a30, 0x3a7a3e, 0x52964e, 0x72b068),
        moss_seam=0x122c14,
        ore=(0x1c6420, 0x46c048, 0xa8f8a0),
    ),
    "teal": dict(
        meadow=(0x1c4c4c, 0x256462, 0x2f7f78, 0x3f9a8e, 0x5cb4a2),
        blades=(0x7cc8b4, 0x9edcc4, 0x2a7470),
        leaf=(0x154644, 0x1e5e5a, 0x287a72, 0x36968a, 0x4cb0a0, 0x72c8b4),
        dark=0x0e302e,
        lip=0x1a3e3e,
        moss=(0x2e5a54, 0x3e7a6e, 0x5a9486, 0x7aac9c),
        moss_seam=0x1a3430,
        ore=(0x2a6a6a, 0x48b0a0, 0x9ef0dc),
    ),
}


def verdigris_garden(greens="lime"):
    """Solaria: vibrant yellow-green meadow and leaves, warm brown loam (owner,
    2026-12-02: "Why the dirt purple? I think brown is fine"), lilac stone,
    silver bark, the blossom crown with lilac flowers."""
    g = GREENS[greens]
    meadow = ramp(*g["meadow"])
    blades = ramp(*g["blades"])
    loam = ramp(0x3a2818, 0x4e3622, 0x64462e, 0x7a583c)
    stone = ramp(0x4a4660, 0x5e5a78, 0x767290, 0x908ca8, 0xaaa6c0)
    bark_r = ramp(0x4a4c58, 0x686c78, 0x888c96, 0xa8acb2, 0xc8cacc)
    leaf = ramp(*g["leaf"])
    dark = hexrgb(g["dark"])
    lilac = ramp(0xc8a8e0, 0xe0c8f0, 0xf6eefa)
    top = ground(31, meadow, blades)
    lo = earth(32, loam, [hexrgb(0x8e6a48), hexrgb(0x24160c)])
    st = stones(33, stone, hexrgb(0x2a2638))
    t = {
        (0, 0): top,
        (1, 0): side(top, lo, 34, [hexrgb(g["lip"])]),
        (2, 0): lo,
        (3, 0): st,
        (0, 1): ore(st, 35, ramp(*g["ore"])),
        (1, 1): earth(36, ramp(0x9a8aa0, 0xb0a2b4, 0xc4b8c6, 0xd6ccd6), [hexrgb(0x8a7a90)]),
        (2, 1): bark(37, bark_r, hexrgb(0x34363e)),
        (3, 1): rings(38, ramp(0x8a8478, 0xa8a090, 0xc4bca8, 0xd8d0bc), hexrgb(0x5a5650)),
        (0, 2): leaves(39, leaf, dark),
        (1, 2): leaves(40, leaf, dark, (lilac, 22, hexrgb(0xfff6c8))),
        (2, 2): stones(41, ramp(*g["moss"]), hexrgb(g["moss_seam"])),
        (3, 2): flowers(42, ground(43, meadow, blades), lilac, hexrgb(0xfff6c8)),
        (0, 3): pebbles(44, top, stone, dark),
        (1, 3): boards(45, bark_r, hexrgb(0x34363e)),
        (2, 3): tilled(46, loam, hexrgb(0x8e6a48)),
        (3, 3): roots(47, lo, ramp(0x1e140a, 0x6e5236)),
    }
    return t


def atlas_with(tiles, slot, out):
    """A copy of the committed atlas with `tiles` in sheet `slot`, for the
    greens comparison (`--compare`); the shipped atlas is built by
    `tools/build_tileset_atlas.py` from the sheets."""
    atlas = np.array(Image.open(OUT / "atlas.png").convert("RGB"))
    for (tx, ty), img in tiles.items():
        x0, y0 = (slot % 4) * 128 + tx * 32, (slot // 4) * 128 + ty * 32
        atlas[y0:y0 + 32, x0:x0 + 32] = np.clip(np.round(img), 0, 255).astype(np.uint8)
    Image.fromarray(atlas).save(out)


def write(name, tiles):
    """Each 32 px tile into a 320 px cell so the atlas bake's sample points
    (8 + (px + 0.5) * 9.5 px in) land on texel px."""
    sheet = np.zeros((SHEET, SHEET, 4), np.uint8)
    local = np.arange(TILE_PX)
    texel = np.clip(np.floor((local - 8) / 9.5).astype(int), 0, T - 1)
    for (tx, ty), img in tiles.items():
        src = np.clip(np.round(img), 0, 255).astype(np.uint8)
        block = src[texel][:, texel]
        sheet[ty * TILE_PX:(ty + 1) * TILE_PX, tx * TILE_PX:(tx + 1) * TILE_PX, :3] = block
        sheet[ty * TILE_PX:(ty + 1) * TILE_PX, tx * TILE_PX:(tx + 1) * TILE_PX, 3] = 255
    Image.fromarray(sheet).save(OUT / f"{name}.png", optimize=True)
    print(f"wrote assets/tilesets/{name}.png")


if __name__ == "__main__":
    import sys

    if len(sys.argv) == 4 and sys.argv[1] == "--compare":
        # python3 tools/art/flora_sheets.py --compare green /tmp/atlas-green.png
        atlas_with(verdigris_garden(sys.argv[2]), 15, sys.argv[3])
    else:
        write("umber_grove", umber_grove())
        write("verdigris_garden", verdigris_garden())
