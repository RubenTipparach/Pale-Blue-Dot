#!/usr/bin/env python3
"""Bake the laid bedroll ("A night's sleep", survival-mode task 6.3):
assets/models/props/bedroll.glb.

CLAUDE.md, "Models are baked, not built in code": the bedroll is made once
by this script and loaded by the game, which only places it where it lies.
One surface: the pad's long edges rolled down into the ground, the foot
rounded off, and the rolled blanket at the head swelling out of the pad
rather than set on it. Normals are smooth over the whole surface (from the
height's own slope); UVs run once across and twice along, so the hide
binding is at the long edges and the wool's weave repeats (the texture is
tools/art/bedroll_texture.py's, sampled nearest).

    python3 tools/art/bedroll_model.py            # write the file
    python3 tools/art/bedroll_model.py --check    # fail if it differs

x across, y up, z along with the head at -z. Deterministic.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wall_props import glb  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models" / "props" / "bedroll.glb"

# Across, along, the pad's thickness, m; the head's roll, its height and
# its share of the length.
W, L, PAD = 0.78, 1.95, 0.05
ROLL, ROLL_SHARE = 0.15, 0.09
NX, NZ = 14, 48


def smooth(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3.0 - 2.0 * x)


def height(u, v):
    s = abs(2.0 * u - 1.0)
    across = smooth((1.0 - s) / 0.12)
    roll_across = smooth((1.0 - s) / 0.35)
    foot = smooth((1.0 - v) / 0.04)
    head_edge = min(max(v / 0.02, 0.0), 1.0)
    r = min(max((v - ROLL_SHARE) / ROLL_SHARE, -1.0), 1.0)
    roll = ROLL * max(1.0 - r * r, 0.0) * roll_across
    return across * PAD * foot * head_edge + roll


class Bedroll:
    name = "bedroll"
    texture = "bedroll"

    def __init__(self):
        self.pos, self.nrm, self.uv, self.idx = [], [], [], []
        e = 1e-3
        for j in range(NZ + 1):
            for i in range(NX + 1):
                u, v = i / NX, j / NZ
                h = height(u, v)
                self.pos.append(((u - 0.5) * W, 0.008 + h, (v - 0.5) * L))
                dx = (height(min(u + e, 1.0), v) - height(max(u - e, 0.0), v)) / (2 * e * W)
                dz = (height(u, min(v + e, 1.0)) - height(u, max(v - e, 0.0))) / (2 * e * L)
                n = (-dx, 1.0, -dz)
                ln = math.sqrt(sum(c * c for c in n))
                self.nrm.append(tuple(c / ln for c in n))
                self.uv.append((u, v * 2.0))
        row = NX + 1
        for j in range(NZ):
            for i in range(NX):
                a = j * row + i
                b, c, d = a + 1, a + row, a + row + 1
                self.idx += [a, c, b, b, c, d]


def main():
    data = glb([Bedroll()])
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_bytes() != data:
            sys.exit("differs: %s" % OUT)
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(data)
    print(OUT.relative_to(ROOT), len(data), "bytes")


if __name__ == "__main__":
    main()
