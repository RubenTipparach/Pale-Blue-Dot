#!/usr/bin/env python3
"""Tenebris JS's rocket parts for the ship-tiers mockup's Tenebris tab (M21).

The owner, 2026-12-01: "I'd like our spaceship designs to look CLOSER to
TENEBRIS JS spaceships designs". Tenebris JS (RubenTipparach/tenebris, MIT,
pinned at cc4dac54a5b1b3bc2dc6146e86f2344310a7df94) builds its rockets from
three hex-prism models stacked in 2 m segments: a command module, a medium
fuel tank and a medium engine, each with a 64 px pixel texture. This script:

- copies those textures and the launch tower's byte for byte into
  docs/mockups/ship-tiers/tenebris/;
- paints one new texture, `nose_module.png`, the command module's sheet with
  its blue window filled with the hull's own panel grey, for side cores and
  outer columns that carry no crew;
- converts the three OBJ models to `models.js`, and bakes two new command
  modules (a glass cupola and a Soyuz-style pair) beside them at Tenebris's module size (flat triangle lists with
  their own UVs and normals), so the page draws Tenebris's own geometry.

Usage: tools/art/tenebris_ship_art.py <tenebris checkout>
"""

import json
import math
import shutil
import sys
from pathlib import Path

from PIL import Image

PIN = "cc4dac54a5b1b3bc2dc6146e86f2344310a7df94"   # Tenebris JS, 2026-11-26
OUT = Path(__file__).resolve().parents[2] / "docs/mockups/ship-tiers/tenebris"

COPIES = {
    "public/textures/rocket_parts/command_module.png": "command_module.png",
    "public/textures/rocket_parts/command_module_face.png": "command_module_face.png",
    "public/textures/rocket_parts/medium_fuel_tank.png": "medium_fuel_tank.png",
    "public/textures/rocket_parts/medium_fuel_tank_face.png": "medium_fuel_tank_face.png",
    "public/textures/rocket_parts/medium_engine.png": "medium_engine.png",
    "public/textures/rocket_parts/medium_engine_face.png": "medium_engine_face.png",
    **{f"public/textures/rocket_parts/{n}.png": f"{n}.png" for n in (
        # the parts Tenebris added by 2026-11-26: tank-layout sheets and engine-layout sheets
        "fuel_tank_mk2", "fuel_tank_mk3", "large_fuel_tank", "cryo_tank", "cargo_bay", "cargo_bay_mk2",
        "cargo_bay_mk3", "large_cargo_bay", "reactor_core", "compact_reactor_core", "stage_separator",
        "vacuum_engine", "nuclear_thermal_engine", "nuclear_pulse_drive", "gas_core_engine", "ion_drive",
        "ion_thruster", "fusion_drive", "fusion_torch", "fission_fragment_drive")},
    "public/textures/technology/launch_tower.png": "launch_tower.png",
    "public/textures/technology/launch_tower_face.png": "launch_tower_face.png",
}
MODELS = {
    "capsule": "public/models/command_module.obj",
    "tank": "public/models/medium_fuel_tank.obj",
    "engine": "public/models/medium_rocket_nozzlel.obj",
}


def nose(src: Path, dst: Path) -> None:
    """The command module's sheet with its window painted out in panel grey."""
    im = Image.open(src).convert("RGBA")
    px = im.load()
    # The hull's mid panel grey, the commonest opaque grey on the sheet.
    counts = {}
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, a = px[x, y]
            if a > 200 and abs(r - g) < 8 and abs(g - b) < 8 and 110 < r < 200:
                counts[(r, g, b, a)] = counts.get((r, g, b, a), 0) + 1
    grey = max(counts, key=counts.get)
    # The window sits on the cone's front face, the sheet's top-right panel
    # (x 38-63, y 0-23); the hex end caps' blue frames below it stay.
    for y in range(24):
        for x in range(38, im.width):
            r, g, b, a = px[x, y]
            if a > 0 and b > r + 40 and b > g + 20:
                px[x, y] = grey
    im.save(dst)


def obj_to_tris(path: Path) -> dict:
    v, vt, vn = [], [], []
    pos, uv, nor = [], [], []
    for line in path.read_text().splitlines():
        p = line.split()
        if not p:
            continue
        if p[0] == "v":
            v.append([float(c) for c in p[1:4]])
        elif p[0] == "vt":
            vt.append([float(c) for c in p[1:3]])
        elif p[0] == "vn":
            vn.append([float(c) for c in p[1:4]])
        elif p[0] == "f":
            corners = []
            for c in p[1:]:
                i = c.split("/")
                corners.append(
                    (int(i[0]) - 1, int(i[1]) - 1 if len(i) > 1 and i[1] else None, int(i[2]) - 1 if len(i) > 2 else None)
                )
            for k in range(1, len(corners) - 1):
                for vi, ti, ni in (corners[0], corners[k], corners[k + 1]):
                    pos += [round(c, 5) for c in v[vi]]
                    uv += [round(c, 5) for c in (vt[ti] if ti is not None else [0, 0])]
                    nor += [round(c, 4) for c in (vn[ni] if ni is not None else [0, 1, 0])]
    return {"p": pos, "u": uv, "n": nor}


# ---------------------------------------------------------------------------
# New command modules (owner, 2026-12-01: "you are missing the command module
# with glass. And maybe a couple varieties of command modules like soyuz").
# Each is a six-sided loft on Tenebris's hex (corner radius 1, corners at
# 60i - 30 degrees, so face 0 looks down +x as the command module's window
# face does), 2 m tall, drawn on its own 64 px sheet in the command module's
# palette. Normals are smooth down a face's profile and hard at the six edges
# and at the rings marked as creases.
# ---------------------------------------------------------------------------
WHITE, LIGHT, MID = (243, 254, 252), (194, 195, 199), (124, 132, 135)
NAVY, NAVY2, BLUE = (29, 43, 83), (39, 52, 73), (28, 94, 172)
BROWN, BROWN2, INK = (95, 87, 79), (66, 60, 55), (23, 23, 23)
GLINT = (111, 166, 230)


def rect(px, box, col):
    x0, y0, x1, y1 = box
    for y in range(y0, y1):
        for x in range(x0, x1):
            px[x, y] = col + (255,)


def frame(px, box, col):
    x0, y0, x1, y1 = box
    for x in range(x0, x1):
        px[x, y0] = px[x, y1 - 1] = col + (255,)
    for y in range(y0, y1):
        px[x0, y] = px[x1 - 1, y] = col + (255,)


def ribs(px, box):
    """Ribbed grey bands, as on Tenebris's tank and command module."""
    x0, y0, x1, y1 = box
    for y in range(y0, y1):
        for x in range(x0, x1):
            k = (x - x0) % 4
            px[x, y] = ((LIGHT if k == 0 else MID if k in (1, 3) else BROWN) + (255,))
    for x in range(x0, x1):
        px[x, y0] = WHITE + (255,)
        px[x, y1 - 1] = BROWN2 + (255,)


def panels(px, box, base=LIGHT, seam=MID):
    """Hull panels: a seam grid and a few rivets, Tenebris's command module side."""
    x0, y0, x1, y1 = box
    rect(px, box, base)
    for x in range(x0, x1):
        px[x, y0] = WHITE + (255,)
        px[x, (y0 + y1) // 2] = seam + (255,)
    for y in range(y0, y1):
        px[x0, y] = WHITE + (255,)
        px[(x0 + x1) // 2, y] = seam + (255,)
    for x, y in ((x0 + 3, y0 + 3), (x1 - 4, y0 + 3), (x0 + 3, y1 - 4), (x1 - 4, y1 - 4)):
        px[x, y] = seam + (255,)


def disc(px, cx, cy, r, col):
    for y in range(int(cy - r - 1), int(cy + r + 2)):
        for x in range(int(cx - r - 1), int(cx + r + 2)):
            if 0 <= x < 64 and 0 <= y < 64 and (x + 0.5 - cx) ** 2 + (y + 0.5 - cy) ** 2 <= r * r:
                px[x, y] = col + (255,)


def porthole(px, cx, cy, r):
    disc(px, cx, cy, r + 1.5, NAVY)
    disc(px, cx, cy, r, BLUE)
    disc(px, cx - r * 0.35, cy - r * 0.35, max(1.0, r * 0.3), GLINT)


def hexcap(px, box, inner):
    x0, y0, x1, y1 = box
    rect(px, box, LIGHT)
    cx, cy, R = (x0 + x1) / 2, (y0 + y1) / 2, min(x1 - x0, y1 - y0) / 2 - 1
    disc(px, cx, cy, R, NAVY)
    disc(px, cx, cy, R - 2, LIGHT)
    inner(px, cx, cy, R - 2)


def cupola_sheet() -> Image.Image:
    im = Image.new("RGBA", (64, 64), INK + (255,))
    px = im.load()
    ribs(px, (0, 0, 32, 12))                      # band
    rect(px, (0, 12, 32, 16), WHITE)              # rim
    for x in range(32):
        px[x, 15] = MID + (255,)
    # pane: a white frame, a navy line, blue glass lighter at the top, a glint
    rect(px, (32, 0, 64, 32), WHITE)
    rect(px, (34, 2, 62, 30), NAVY)
    for y in range(3, 29):
        for x in range(35, 61):
            px[x, y] = (GLINT if y < 9 and (x + y) % 2 == 0 else BLUE) + (255,)
    for k in range(6):
        for t in range(2):
            x, y = 40 + k + t, 24 - k * 3
            if 35 <= x < 61 and 3 <= y < 29:
                px[x, y] = GLINT + (255,)
    for x in range(35, 61):                       # a mullion across the pane
        px[x, 17] = NAVY + (255,)
    hexcap(px, (0, 32, 32, 64), lambda p, cx, cy, r: (disc(p, cx, cy, r * 0.5, MID), disc(p, cx, cy, r * 0.3, NAVY2)))
    rect(px, (32, 32, 64, 64), LIGHT)             # bottom cap
    frame(px, (32, 32, 64, 64), MID)
    return im


def soyuz_sheet() -> Image.Image:
    im = Image.new("RGBA", (64, 64), INK + (255,))
    px = im.load()
    panels(px, (0, 0, 32, 24))                    # descent module side
    panels(px, (32, 0, 64, 24))                   # descent module window face
    porthole(px, 48, 12, 5)
    panels(px, (0, 24, 32, 48), base=WHITE, seam=LIGHT)   # orbital module
    panels(px, (32, 24, 64, 48), base=WHITE, seam=LIGHT)
    porthole(px, 48, 36, 3)
    ribs(px, (0, 48, 32, 56))                     # docking ring and the module joint
    hexcap(px, (32, 48, 64, 64), lambda p, cx, cy, r: (disc(p, cx, cy, r * 0.55, NAVY2), disc(p, cx, cy, r * 0.25, MID)))
    for y in range(56, 64):                       # heat shield, dithered brown
        for x in range(0, 32):
            px[x, y] = (BROWN if (x + y) % 2 else BROWN2) + (255,)
    return im


def uvbox(box, sheet=(64, 64)):
    """A pixel box (x0, y0, x1, y1) as (u0, u1, v_bottom, v_top) on a sheet (64 px unless given)."""
    x0, y0, x1, y1 = box
    w, h = sheet
    return (x0 / w, x1 / w, 1 - y1 / h, 1 - y0 / h)


def loft(segments, top_cap=None, bottom_cap=None, cap_points_u=False, sheet=(64, 64), taper=False) -> dict:
    """Six-sided loft. `segments` is a list of (rings, side_box, front_box, crease_at_start):
    rings are (y, corner radius) bottom to top; front_box is the tile on faces 0 and 3 (the
    window faces), or None for side_box on every face; side_box may instead be a list of six boxes,
    one per face. A cap box maps a hex fan onto a tile; cap_points_u lays the hex's points along u,
    as Tenebris's sheets draw their end caps. With taper, a face's tile is a trapezoid as Tenebris
    draws its cone's: u narrows with the ring's radius about the tile's middle."""
    pos, uv, nor = [], [], []
    corner = lambda i, r: (r * math.cos(math.radians(60 * i - 30)), r * math.sin(math.radians(60 * i - 30)))
    apo = math.cos(math.radians(30))

    def slope_n(a, b):
        # outward normal in the (radial, up) plane of a band from ring a to ring b, on the face
        dr, dy = (b[1] - a[1]) * apo, b[0] - a[0]
        l = math.hypot(dr, dy) or 1
        return (dy / l, -dr / l)

    bands = []
    for rings, side, front, crease in segments:
        for k in range(len(rings) - 1):
            bands.append((rings[k], rings[k + 1], side, front, crease and k == 0, rings[0][0], rings[-1][0], max(r for _, r in rings)))
    for bi, (a, b, side, front, crease, ys0, ys1, rmax) in enumerate(bands):
        n_here = slope_n(a, b)
        n_lo, n_hi = n_here, n_here
        if bi > 0 and not crease:
            p = slope_n(bands[bi - 1][0], bands[bi - 1][1])
            n_lo = (n_here[0] + p[0], n_here[1] + p[1])
        if bi + 1 < len(bands) and not bands[bi + 1][4]:
            q = slope_n(bands[bi + 1][0], bands[bi + 1][1])
            n_hi = (n_here[0] + q[0], n_here[1] + q[1])
        for i in range(6):
            fx, fz = math.cos(math.radians(60 * i)), math.sin(math.radians(60 * i))
            u0, u1, vb, vt = uvbox(side[i] if isinstance(side, list) else front if front and i in (0, 3) else side, sheet)
            um, uh = (u0 + u1) / 2, (u1 - u0) / 2
            ka, kb = (a[1] / rmax, b[1] / rmax) if taper else (1.0, 1.0)
            va = vb + (vt - vb) * (a[0] - ys0) / (ys1 - ys0)
            vbb = vb + (vt - vb) * (b[0] - ys0) / (ys1 - ys0)
            pa0, pa1 = corner(i, a[1]), corner(i + 1, a[1])
            pb0, pb1 = corner(i, b[1]), corner(i + 1, b[1])

            def n_of(nn):
                h, up = nn
                l = math.hypot(h, up) or 1
                return [round(fx * h / l, 4), round(up / l, 4), round(fz * h / l, 4)]

            # the face runs from corner i+1 (u0) to corner i (u1) as seen from outside
            quad = [
                ((pa1[0], a[0], pa1[1]), (um - uh * ka, va), n_lo),
                ((pa0[0], a[0], pa0[1]), (um + uh * ka, va), n_lo),
                ((pb0[0], b[0], pb0[1]), (um + uh * kb, vbb), n_hi),
                ((pb1[0], b[0], pb1[1]), (um - uh * kb, vbb), n_hi),
            ]
            for t in ((0, 1, 2), (0, 2, 3)):   # counter-clockwise seen from outside
                for j in t:
                    pp, tt, nn = quad[j]
                    pos += [round(c, 5) for c in pp]
                    uv += [round(c, 5) for c in tt]
                    nor += n_of(nn)
    for cap, ring, up in ((top_cap, bands[-1][1], 1), (bottom_cap, bands[0][0], -1)):
        if cap is None or ring[1] <= 0:
            continue
        u0, u1, vb, vt = uvbox(cap, sheet)
        cu, cv = (u0 + u1) / 2, (vb + vt) / 2
        for i in range(6):
            p0, p1 = corner(i, ring[1]), corner(i + 1, ring[1])
            tri = [(0.0, 0.0), p1, p0] if up > 0 else [(0.0, 0.0), p0, p1]
            for x, z in tri:
                pos += [round(x, 5), round(ring[0], 5), round(z, 5)]
                a, b = (z, x) if cap_points_u else (x, -z)
                uv += [round(cu + a / ring[1] * (u1 - u0) / 2, 5), round(cv + b / ring[1] * (vt - vb) / 2, 5)]
                nor += [0, up, 0]
    return {"p": pos, "u": uv, "n": nor}


def cupola_model() -> dict:
    return loft(
        [
            ([(0.0, 1.0), (0.5, 1.0)], (0, 0, 32, 12), None, True),
            ([(0.5, 1.0), (0.62, 0.97)], (0, 12, 32, 16), None, True),
            ([(0.62, 0.97), (1.1, 0.88), (1.55, 0.74), (1.78, 0.62)], (32, 0, 64, 32), None, True),
            ([(1.78, 0.62), (2.0, 0.45)], (0, 12, 32, 16), None, True),
        ],
        top_cap=(0, 32, 32, 64),
        bottom_cap=(32, 32, 64, 64),
    )


def soyuz_model() -> dict:
    # a descent module bell (wide, short) under a near-round orbital module, as Soyuz stacks them
    return loft(
        [
            ([(0.0, 1.0), (0.1, 1.0)], (0, 48, 32, 56), None, True),
            ([(0.1, 1.0), (0.32, 0.92), (0.55, 0.76), (0.74, 0.56)], (0, 0, 32, 24), (32, 0, 64, 24), True),
            ([(0.74, 0.56), (0.8, 0.42)], (0, 48, 32, 56), None, True),
            ([(0.8, 0.42), (0.92, 0.58), (1.1, 0.68), (1.32, 0.7), (1.54, 0.64), (1.72, 0.5), (1.84, 0.32)],
             (0, 24, 32, 48), (32, 24, 64, 48), True),
            ([(1.84, 0.3), (2.0, 0.28)], (0, 48, 32, 56), None, True),
        ],
        top_cap=(32, 48, 64, 64),
        bottom_cap=(0, 56, 32, 64),
    )


def radiator_sheet() -> Image.Image:
    """A radiator wing (32 x 64): a dark panel, silver heat pipes running its length from a manifold at
    its root, a light frame; drawn in the command module's palette (owner, 2026-12-03, the orbital yard)."""
    im = Image.new("RGBA", (32, 64), NAVY + (255,))
    px = im.load()
    for y in range(64):
        for x in range(32):
            px[x, y] = (NAVY2 if (x // 4 + y // 16) % 2 else NAVY) + (255,)
    for x in range(2, 30, 4):                 # heat pipes
        for y in range(4, 62):
            px[x, y] = (LIGHT if y % 8 else WHITE) + (255,)
            px[x + 1, y] = MID + (255,)
    rect(px, (0, 0, 32, 4), MID)              # the manifold at the root
    for x in range(32):
        px[x, 1] = LIGHT + (255,)
    frame(px, (0, 0, 32, 64), LIGHT)
    return im


def solar_sheet() -> Image.Image:
    """A solar wing (32 x 64): blue cells in a light frame, two cells across and eight along, each with a
    glint, in the command module's palette (owner, 2026-12-05, the module yard)."""
    im = Image.new("RGBA", (32, 64), LIGHT + (255,))
    px = im.load()
    for cy in range(8):
        for cx in range(2):
            x0, y0 = 1 + cx * 15, 1 + cy * 8
            rect(px, (x0, y0, x0 + 14, y0 + 7), BLUE)
            for x in range(x0, x0 + 14):
                px[x, y0 + 3] = NAVY + (255,)
            for y in range(y0, y0 + 7):
                px[x0 + 7, y] = NAVY + (255,)
            px[x0 + 1, y0 + 1] = GLINT + (255,)
            px[x0 + 2, y0 + 1] = GLINT + (255,)
    return im


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    src = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    for a, b in COPIES.items():
        shutil.copyfile(src / a, OUT / b)
    nose(src / "public/textures/rocket_parts/command_module.png", OUT / "nose_module.png")
    models = {k: obj_to_tris(src / p) for k, p in MODELS.items()}
    cupola_sheet().save(OUT / "cupola_module.png")
    soyuz_sheet().save(OUT / "soyuz_module.png")
    radiator_sheet().save(OUT / "radiator_panel.png")
    solar_sheet().save(OUT / "solar_panel.png")
    models["cupola"] = cupola_model()
    models["soyuz"] = soyuz_model()
    # Tenebris's parts are scaled evenly by the page, as tenebris-rs scales them (rocket_fx.rs,
    # ROCKET_SCALE on x, y and z): no stretched or padded pieces (owner, 2026-12-02)
    (OUT / "models.js").write_text(
        "// Tenebris JS's rocket part models (RubenTipparach/tenebris @ "
        + PIN[:10]
        + ", public/models), as triangle lists:\n"
        "// written by tools/art/tenebris_ship_art.py. Each is a hex prism 2 m tall, radius 1.\n"
        "window.TEN_MODELS = " + json.dumps(models, separators=(",", ":")) + ";\n"
    )
    (OUT / "README.md").write_text(
        "# Tenebris JS rocket parts\n\n"
        "Copied byte for byte from [RubenTipparach/tenebris](https://github.com/RubenTipparach/tenebris)"
        f" at `{PIN}` (MIT) by `tools/art/tenebris_ship_art.py`:\n\n"
        + "".join(f"- `{b}`: `{a}`\n" for a, b in COPIES.items())
        + "\nMade here by the same script:\n\n"
        "- `nose_module.png`: `command_module.png` with its blue window painted in the hull's panel grey.\n"
        "- `models.js`: `public/models/command_module.obj`, `medium_fuel_tank.obj` and"
        " `medium_rocket_nozzlel.obj` as triangle lists with their own UVs and normals, and two new"
        " command modules baked as six-sided lofts: `cupola` (six glass panes) and `soyuz` (a descent"
        " module under an orbital module). Every model is Tenebris's 2 m module size; the page scales"
        " them evenly to the game's cell, as tenebris-rs scales its own (`rocket_fx.rs`).\n"
        "- `cupola_module.png`, `soyuz_module.png`: their 64 px sheets, drawn in the command module's palette.\n"
        "- `radiator_panel.png`, `solar_panel.png`: radiator and solar wings for the module yard, 32 x 64,"
        " in the same palette.\n"
    )
    print("wrote", OUT)


if __name__ == "__main__":
    main()
