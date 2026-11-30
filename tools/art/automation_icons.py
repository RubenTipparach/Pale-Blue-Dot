"""Early automation's item icons (`early-automation` design 12): the hopper,
the bin, the chute, the saw bench, the noria, the flume, the feed hopper,
the fish trap, the daylight switch, the lever, the electric fence, the belt
and its drive, the aqueduct's loader, unloader and gate, and its boat.

16 x 16 UI icons in the item set's manner and early_power_icons.py's
palette: a ramp lit from the top left and the 1 px dark outline that UI
icons keep (CLAUDE.md keeps outlines to UI icons and dropped items).

    python3 tools/art/automation_icons.py           # write the game's icons
    python3 tools/art/automation_icons.py --check   # fail if they differ
"""

import io
import sys
from pathlib import Path

from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
from early_power_icons import ell, line, outlined, poly, px, rect  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


def hopper(d):
    poly(d, [(2, 3), (14, 3), (10, 10), (6, 10)], "W")
    poly(d, [(10, 3), (14, 3), (10, 10), (9, 10)], "w")
    line(d, (2, 3), (14, 3), "T")
    line(d, (4, 6), (12, 6), "v")
    rect(d, (6, 10, 9, 11), "v")
    for x in (4, 11):
        line(d, (x, 11), (x, 14), "v")


def bin_(d):
    rect(d, (2, 5, 13, 14), "W")
    rect(d, (10, 5, 13, 14), "w")
    line(d, (2, 5), (13, 5), "I")
    line(d, (2, 12), (13, 12), "i")
    line(d, (5, 6), (5, 11), "w")
    line(d, (8, 6), (8, 11), "w")
    px(d, [(3, 6)], "T")


def chute(d):
    poly(d, [(1, 3), (4, 2), (15, 12), (12, 13)], "W")
    line(d, (2, 4), (13, 12), "w")
    line(d, (1, 3), (12, 13), "v")
    line(d, (9, 10), (9, 15), "v")


def saw_bench(d):
    rect(d, (1, 8, 14, 10), "W")
    line(d, (1, 8), (14, 8), "T")
    for x in (2, 13):
        line(d, (x, 10), (x, 15), "v")
    ell(d, (4, 2, 11, 9), "I")
    ell(d, (6, 4, 9, 7), "i")
    px(d, [(5, 3), (10, 3), (4, 6), (11, 6)], "j")
    rect(d, (6, 11, 9, 13), "j")


def noria(d):
    ell(d, (1, 1, 13, 13), "w")
    ell(d, (3, 3, 11, 11), "W")
    ell(d, (4, 4, 10, 10), "v")
    for x, y in ((7, 1), (13, 7), (7, 13), (1, 7), (3, 3), (11, 3), (3, 11), (11, 11)):
        rect(d, (x - 1, y - 1, x, y), "W")
    rect(d, (6, 6, 8, 8), "j")
    rect(d, (0, 13, 15, 15), "a")
    px(d, [(2, 13), (6, 14), (11, 13)], "c")


def flume(d):
    poly(d, [(1, 5), (15, 5), (15, 9), (1, 9)], "W")
    rect(d, (2, 6, 14, 7), "A")
    line(d, (2, 6), (14, 6), "c")
    line(d, (1, 9), (15, 9), "w")
    for x in (3, 12):
        line(d, (x, 10), (x, 15), "v")


def feed_hopper(d):
    poly(d, [(3, 1), (13, 1), (10, 7), (6, 7)], "W")
    line(d, (3, 1), (13, 1), "T")
    rect(d, (2, 9, 13, 13), "w")
    rect(d, (3, 9, 12, 10), "G")
    px(d, [(5, 9), (9, 9)], "g")
    for x in (3, 12):
        line(d, (x, 13), (x, 15), "v")


def fish_trap(d):
    poly(d, [(1, 4), (1, 12), (14, 9), (14, 7)], "T")
    for x in (4, 7, 10):
        line(d, (x, 4), (x, 11), "t")
    line(d, (1, 8), (14, 8), "t")
    ell(d, (0, 4, 3, 12), "W")
    ell(d, (1, 6, 2, 10), "v")
    rect(d, (0, 13, 15, 15), "a")


def switch_box(handle):
    def draw(d):
        rect(d, (6, 2, 8, 15), "w")
        line(d, (6, 2), (6, 15), "W")
        rect(d, (3, 5, 11, 11), "I")
        rect(d, (9, 5, 11, 11), "i")
        if handle:
            line(d, (7, 8), (13, 2), "j", 2)
            ell(d, (12, 1, 14, 3), "K")
        else:
            ell(d, (5, 6, 9, 10), "O")
            px(d, [(6, 7)], "e")
    return draw


def fence(d):
    for x in (3, 12):
        rect(d, (x, 3, x + 1, 15), "w")
        px(d, [(x, 3)], "W")
    for y in (5, 8, 11):
        line(d, (0, y), (15, y), "K")
        px(d, [(3, y), (12, y)], "I")
    px(d, [(7, 4), (8, 5)], "O")


def belt(d):
    poly(d, [(1, 7), (14, 4), (15, 7), (2, 10)], "H")
    for x in (3, 6, 9, 12):
        line(d, (x, 9 - x // 4), (x + 1, 6 - x // 4), "h")
    line(d, (2, 10), (15, 7), "v")
    for x in (3, 13):
        line(d, (x, 10), (x, 14), "w")


def belt_drive(d):
    rect(d, (1, 6, 9, 14), "I")
    rect(d, (7, 6, 9, 14), "i")
    rect(d, (3, 8, 7, 12), "K")
    ell(d, (9, 3, 15, 9), "j")
    ell(d, (11, 5, 13, 7), "i")


def loader(arrow):
    def draw(d):
        rect(d, (2, 5, 12, 13), "W")
        rect(d, (9, 5, 12, 13), "w")
        line(d, (2, 5), (12, 5), "I")
        poly(d, [(12, 9), (15, 11), (15, 13), (12, 12)], "w")
        if arrow:
            line(d, (5, 1), (5, 4), "K")
            px(d, [(4, 3), (6, 3)], "K")
        else:
            line(d, (5, 7), (5, 11), "K")
            px(d, [(4, 10), (6, 10)], "K")
    return draw


def gate(d):
    for x in (2, 12):
        rect(d, (x, 1, x + 1, 15), "w")
    line(d, (2, 1), (13, 1), "v")
    rect(d, (4, 4, 11, 11), "W")
    line(d, (4, 7), (11, 7), "w")
    rect(d, (0, 12, 15, 15), "a")
    px(d, [(5, 13), (10, 14)], "c")


def boat(d):
    poly(d, [(1, 7), (15, 7), (13, 11), (3, 11)], "W")
    poly(d, [(9, 7), (15, 7), (13, 11), (9, 11)], "w")
    line(d, (1, 7), (15, 7), "T")
    line(d, (3, 9), (13, 9), "v")
    rect(d, (0, 12, 15, 14), "a")
    px(d, [(3, 12), (11, 13)], "c")


ICONS = {
    "items/stations/hopper.png": hopper,
    "items/stations/bin.png": bin_,
    "items/stations/chute.png": chute,
    "items/stations/saw-bench.png": saw_bench,
    "items/stations/noria.png": noria,
    "items/stations/flume.png": flume,
    "items/stations/feed-hopper.png": feed_hopper,
    "items/stations/fish-trap.png": fish_trap,
    "items/stations/daylight-switch.png": switch_box(False),
    "items/stations/lever.png": switch_box(True),
    "items/stations/electric-fence.png": fence,
    "items/stations/belt.png": belt,
    "items/stations/belt-drive.png": belt_drive,
    "items/stations/aqueduct-loader.png": loader(True),
    "items/stations/aqueduct-unloader.png": loader(False),
    "items/stations/aqueduct-gate.png": gate,
    "items/goods/aqueduct-boat.png": boat,
}


def render(fn):
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    fn(ImageDraw.Draw(im))
    buf = io.BytesIO()
    outlined(im).save(buf, format="PNG")
    return buf.getvalue()


if __name__ == "__main__":
    out = {ROOT / "assets" / rel: render(fn) for rel, fn in ICONS.items()}
    if "--check" in sys.argv:
        bad = [str(p) for p, b in out.items() if not p.exists() or p.read_bytes() != b]
        if bad:
            sys.exit("differs: " + ", ".join(bad))
    else:
        for p, b in out.items():
            p.write_bytes(b)
        print(f"{len(out)} icons in assets/items")
