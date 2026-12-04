#!/usr/bin/env python3
"""Bake the aliens' saucer (`intro-cutscene` design 13 and 19; design 23i):
assets/models/props/saucer.glb and its table saucer.ron.

CLAUDE.md, "Models are baked, not built in code": M41's lathed hull, made
once here and loaded by the game, which only places and turns it. Each part
is one surface of revolution round y, from M41's own profiles (metres, the
rim 4.46 m out):

- saucer_under: up the belly well's wall, over its lip, then out in stepped
  rings to the rim, in saucer_belly along its whole length (lit round the
  well by saucer_belly_glow, design 34);
- saucer_rim: the band of lamps round the rim (saucer_lamps, lit);
- saucer_upper: the upper hull from the rim up to the dome's collar, in
  saucer_hull's light plating (design 34; it was the settlement's iron);
- saucer_collar: the collar the dome sits in, in saucer_hull;
- saucer_dome: the dome with its six portholes and lit cap (saucer_dome,
  lit by saucer_dome_glow);
- saucer_well: the well's lit ceiling, what the player sees going up.

Only the outer ring turns (design 13): under, rim and upper are part `ring`,
the rest part `hull`. Normals are smooth along each profile and across the
seam round the axis, hard only where the profile turns a real crease (more
than 50 degrees: the well's lip, the rim's edges, the collar). u runs round
the axis (a whole number of repeats), v along the profile by its length.

    python3 tools/art/saucer_model.py            # write the files
    python3 tools/art/saucer_model.py --check    # fail if either differs

y up, the belly at y < 0. Deterministic.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "saucer.glb"
TABLE = ROOT / "assets" / "models" / "props" / "saucer.ron"

CREASE_DEG = 50.0


class Lathe:
    """A profile [(r, y), ...] turned round y in `segments` steps."""

    def __init__(self, name, texture, glow, part, profile, segments, u_repeats, v_metres, v_from_end=False,
                 arc=(0.0, 2.0 * math.pi)):
        self.name, self.texture, self.glow, self.part = name, texture, glow, part
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []
        # The profile's segments, their 2D normals (dy, -dr), and their lengths.
        segs = []
        for (r0, y0), (r1, y1) in zip(profile, profile[1:]):
            dr, dy = r1 - r0, y1 - y0
            ln = math.hypot(dr, dy)
            segs.append(((dy / ln, -dr / ln), ln))
        # Each profile vertex's normal on each side of it: averaged where the
        # profile bends gently, the segment's own across a crease.
        cos_crease = math.cos(math.radians(CREASE_DEG))

        def joined(i, side):
            own = segs[i][0]
            j = i - 1 if side == 0 else i + 1
            if j < 0 or j >= len(segs):
                return own
            other = segs[j][0]
            if own[0] * other[0] + own[1] * other[1] < cos_crease:
                return own
            n = (own[0] + other[0], own[1] + other[1])
            ln = math.hypot(*n) or 1.0
            return (n[0] / ln, n[1] / ln)

        total = sum(ln for _, ln in segs)
        v_at = 0.0
        for i, (((r0, y0), (r1, y1)), (_, ln)) in enumerate(zip(zip(profile, profile[1:]), segs)):
            ends = [((r0, y0), joined(i, 0), v_at), ((r1, y1), joined(i, 1), v_at + ln)]
            v_at += ln
            base = len(self.pos)
            for (r, y), (nr, ny), v in ends:
                for k in range(segments + 1):
                    a = arc[0] + arc[1] * k / segments
                    c, s = math.cos(a), math.sin(a)
                    self.pos.append((r * c, y, r * s))
                    self.nrm.append((nr * c, ny, nr * s))
                    along = total - v if v_from_end else v
                    self.uv.append((u_repeats * k / segments, along / v_metres))
            row = segments + 1
            n2 = segs[i][0]
            for k in range(segments):
                a, b = base + k, base + k + 1
                c, d = a + row, b + row
                tri = [a, c, b, b, c, d]
                # wind each triangle counter-clockwise seen from its normal's side
                if not self._facing(a, c, b, n2, arc[0] + arc[1] * (k + 0.5) / segments):
                    tri = [a, b, c, b, d, c]
                self.idx += tri

    def _facing(self, a, b, c, n2, ang):
        pa, pb, pc = self.pos[a], self.pos[b], self.pos[c]
        e1 = [pb[j] - pa[j] for j in range(3)]
        e2 = [pc[j] - pa[j] for j in range(3)]
        cross = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
        n = (n2[0] * math.cos(ang), n2[1], n2[0] * math.sin(ang))
        return sum(cross[j] * n[j] for j in range(3)) >= 0.0


# M41's profiles (docs/mockups/intro-cutscene.html, "the saucer"), metres.
UNDER = [(1.15, 0.55), (1.15, -0.56), (1.05, -0.64), (1.32, -0.72), (1.7, -0.66), (1.78, -0.58),
         (2.55, -0.52), (2.64, -0.44), (3.4, -0.33), (3.5, -0.25), (4.2, -0.08), (4.46, 0.03)]
RIM = [(4.46, 0.03), (4.52, 0.12), (4.46, 0.21)]
UPPER = [(4.46, 0.21), (3.9, 0.4), (3.0, 0.56), (2.2, 0.68), (1.62, 0.76), (1.56, 0.8)]
COLLAR = [(1.56, 0.8), (1.58, 0.88), (1.52, 0.97)]
DOME = [(1.52, 0.97), (1.5, 1.2), (1.38, 1.46), (1.08, 1.7), (0.62, 1.88), (0.2, 1.95), (0.0, 1.96)]
WELL = [(0.0, 0.54), (1.15, 0.54)]


def parts():
    dome_len = sum(math.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(DOME, DOME[1:]))
    rim_len = sum(math.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(RIM, RIM[1:]))
    under_len = sum(math.hypot(b[0] - a[0], b[1] - a[1]) for a, b in zip(UNDER, UNDER[1:]))
    return [
        Lathe("saucer_under", "saucer_belly", "saucer_belly_glow", "ring", UNDER, 72, 14, under_len),
        Lathe("saucer_rim", "saucer_lamps", "saucer_lamps_glow", "ring", RIM, 72, 18, rim_len),
        Lathe("saucer_upper", "saucer_hull", None, "ring", UPPER, 72, 14, 1.0),
        Lathe("saucer_collar", "saucer_hull", None, "hull", COLLAR, 48, 6, 1.0),
        Lathe("saucer_dome", "saucer_dome", "saucer_dome_glow", "hull", DOME, 48, 1, dome_len, v_from_end=True),
        Lathe("saucer_well", "alien_panel", "alien_panel", "hull", WELL, 32, 4, 2.0),
    ]


def table(meshes):
    rows = "".join(
        '    (model: "%s", part: "%s", texture: "%s", glow: %s, height_m: %.3f),\n'
        % (m.name, m.part, m.texture, ('Some("%s")' % m.glow) if m.glow else "None", max(p[1] for p in m.pos))
        for m in meshes
    )
    return (
        "// The aliens' saucer (tools/art/saucer_model.py): each mesh's name in\n"
        "// saucer.glb, the part it turns with (`ring` turns, `hull` stays still),\n"
        "// its settlement texture, its emissive map if it is lit, and its top,\n"
        "// metres. Written by the script; do not edit.\n"
        "[\n" + rows + "]\n"
    )


def main():
    meshes = parts()
    data, text = glb(meshes), table(meshes)
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_bytes() != data or TABLE.read_text() != text:
            sys.exit("differs: %s" % OUT)
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(data)
    TABLE.write_text(text)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
