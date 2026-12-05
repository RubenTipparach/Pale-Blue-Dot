#!/usr/bin/env python3
"""The railway's item icons (`land-transport` design 22): rail track, a rail
wheel, the wagon, the coach and the tank engine, 16 x 16, drawn side on in
the paints of their models (`rail_models.py`) with the 1 px dark outline
that inventory icons keep (CLAUDE.md keeps outlines to UI icons).

    python3 tools/art/rail_icons.py           # write the icons
    python3 tools/art/rail_icons.py --check   # fail if one differs
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from gen_item_icons import ROOT, _fill, _outlined, png  # noqa: E402

PALETTE = {
    "k": "#1e1e22", "i": "#3c3c44", "I": "#5d5d68", "L": "#8a8a96",
    "g": "#3e5a3a", "G": "#4e6a48", "r": "#8a3a2e", "w": "#7a5230", "W": "#a8743f",
    "b": "#b9944a", "m": "#6b2f2a", "M": "#8a443a", "c": "#d8c9a0",
    "s": "#77746c", "S": "#9a968c", "q": "#9fc4d0", "d": "#2a2a30",
}


def blank():
    return [["."] * 16 for _ in range(16)]


def disc(g, cx, cy, r, rim="i", face="I", hub="L"):
    """A rail wheel side on: an iron tyre, a face and a hub."""
    for y in range(16):
        for x in range(16):
            d = math.hypot(x + 0.5 - cx, y + 0.5 - cy)
            if d <= r:
                g[y][x] = rim if d > r - 1.0 else (hub if d <= 0.8 else face)


def track():
    """A length of track seen from above and a little ahead: two rails over
    four sleepers on a gravel bed."""
    g = blank()
    for y in range(2, 14):
        for x in range(2, 14):
            g[y][x] = "S" if (x * 7 + y * 3) % 5 == 0 else "s"
    for y in (3, 6, 9, 12):
        _fill(g, 1, y, 14, y, "w")
        _fill(g, 1, y, 3, y, "W")
    for x in (5, 10):
        _fill(g, x, 1, x, 14, "I")
        _fill(g, x, 1, x, 4, "L")
    return g


def wheel():
    g = blank()
    disc(g, 8.0, 8.0, 6.5)
    for a in range(6):
        t = a * math.pi / 3
        for d in (2.0, 3.0, 4.0):
            g[int(8.0 + d * math.sin(t))][int(8.0 + d * math.cos(t))] = "L"
    _fill(g, 7, 7, 8, 8, "L")
    return g


def wagon():
    g = blank()
    _fill(g, 1, 5, 14, 9, "w")
    _fill(g, 1, 5, 14, 5, "W")
    for x in (1, 5, 10, 14):
        _fill(g, x, 5, x, 9, "I")
    _fill(g, 1, 10, 14, 10, "d")
    _fill(g, 0, 10, 0, 10, "L")
    _fill(g, 15, 10, 15, 10, "L")
    disc(g, 4.0, 12.5, 2.0)
    disc(g, 12.0, 12.5, 2.0)
    return g


def coach():
    g = blank()
    _fill(g, 2, 2, 13, 2, "i")
    _fill(g, 1, 3, 14, 3, "I")
    _fill(g, 1, 4, 14, 9, "m")
    _fill(g, 1, 4, 14, 4, "M")
    _fill(g, 1, 7, 14, 7, "c")
    for x in (2, 5, 8, 11):
        _fill(g, x, 5, x + 1, 6, "q")
    _fill(g, 1, 10, 14, 10, "d")
    _fill(g, 0, 10, 0, 10, "L")
    _fill(g, 15, 10, 15, 10, "L")
    disc(g, 3.5, 12.5, 2.0)
    disc(g, 12.5, 12.5, 2.0)
    return g


def engine():
    """Facing right: cab and bunker at the left, tanks and boiler, the
    brass dome, the chimney over the smokebox."""
    g = blank()
    _fill(g, 1, 2, 5, 2, "i")
    _fill(g, 1, 3, 5, 9, "g")
    _fill(g, 2, 4, 4, 5, "q")
    _fill(g, 6, 5, 11, 9, "g")
    _fill(g, 6, 5, 11, 5, "G")
    _fill(g, 12, 5, 13, 9, "d")
    _fill(g, 12, 2, 13, 4, "d")
    _fill(g, 8, 3, 9, 4, "b")
    _fill(g, 1, 10, 14, 10, "d")
    _fill(g, 0, 10, 0, 10, "r")
    _fill(g, 15, 10, 15, 10, "r")
    disc(g, 3.5, 12.5, 2.0)
    disc(g, 8.0, 12.5, 2.0)
    disc(g, 12.5, 12.5, 2.0)
    return g


ICONS = {
    "goods/rail-track": track,
    "goods/rail-wheel": wheel,
    "goods/wagon": wagon,
    "goods/coach": coach,
    "goods/tank-engine": engine,
}


def main():
    check = "--check" in sys.argv[1:]
    stale = []
    for name, draw in ICONS.items():
        path = ROOT / f"{name}.png"
        data = png(_outlined(["".join(r) for r in draw()]), PALETTE)
        if check:
            if not path.exists() or path.read_bytes() != data:
                stale.append(str(path))
        else:
            path.write_bytes(data)
    if stale:
        raise SystemExit("stale icons (run tools/art/rail_icons.py): " + ", ".join(stale))
    print(("checked " if check else "wrote ") + f"{len(ICONS)} icons")


if __name__ == "__main__":
    main()
