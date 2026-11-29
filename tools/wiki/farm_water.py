#!/usr/bin/env python3
"""Write the wiki's crop water page, `docs/wiki/farming/water.md`, from
`assets/config/farming.ron`'s `water` section (`openspec/changes/crop-water`
design 5): the owner's "the wiki will say exactly". The game never shows the
curve; this page does, from the one file the game reads, so the two never
disagree (`pbd-core`'s `the_wiki_page_matches_farming_ron` holds them).

    python3 tools/wiki/farm_water.py            # write the page
    python3 tools/wiki/farm_water.py --check    # fail if it differs
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RON = ROOT / "assets" / "config" / "farming.ron"
PAGE = ROOT / "docs" / "wiki" / "farming" / "water.md"


def strip_comments(text: str) -> str:
    return re.sub(r"//[^\n]*", "", text)


def water_block(text: str) -> str:
    start = text.index("water:", text.index("bucket_waterings"))
    depth, i = 0, text.index("(", start)
    for j in range(i, len(text)):
        if text[j] == "(":
            depth += 1
        elif text[j] == ")":
            depth -= 1
            if depth == 0:
                return text[i + 1 : j]
    raise ValueError("unclosed water block")


def number(block: str, name: str) -> float:
    return float(re.search(rf"\b{name}:\s*([-0-9.]+)", block).group(1))


def pct(v: float) -> str:
    return f"{round(v * 100)}%"


def rate(v: float) -> str:
    return f"{v:g}"


def page() -> str:
    block = water_block(strip_comments(RON.read_text()))
    curve_text = re.search(r"curve:\s*\[(.*?)\]", block, re.S).group(1)
    curve = [(float(m), float(r)) for m, r in re.findall(r"\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*\)", curve_text)]
    scale_text = re.search(r"dry_scale:\s*\((.*?)\)", block, re.S).group(1)
    scale = {k: float(v) for k, v in re.findall(r"(\w+):\s*([0-9.]+)", scale_text)}
    per_day = number(block, "dry_per_day")
    best = max(r for _, r in curve)
    band = [m for m, r in curve if r == best]
    lines = [
        "# Water for crops",
        "",
        "<!-- Written by tools/wiki/farm_water.py from assets/config/farming.ron."
        " Do not edit: change the file and run the script. -->",
        "",
        "Crops need water to grow. Each tilled cell under a crop holds some",
        "water, from dry (0%) to waterlogged (100%). It dries out over time,",
        "and the crop grows at a speed set by how wet it is. The game does not",
        "show the numbers; they are all here.",
        "",
        "A game day is 24 game hours, 48 minutes of play.",
        "",
        "## How fast it grows",
        "",
        "Speed 1 is the crop's listed days to ripe. Between two rows the speed",
        "runs in a straight line.",
        "",
        "| Water | Speed |",
        "| ---: | ---: |",
    ]
    lines += [f"| {pct(m)} | {rate(r)} |" for m, r in curve]
    lines += [
        "",
        f"Best at {pct(band[0])} to {pct(band[-1])}. Dry soil grows nothing;",
        "too much water slows it again.",
        "",
        "## How fast soil dries",
        "",
        "| Climate | Water lost a game day |",
        "| --- | ---: |",
    ]
    for name in ["cold", "temperate", "hot"]:
        lines.append(f"| {name.capitalize()} | {pct(per_day * scale[name])} |")
    lines += [
        "",
        "## Watering",
        "",
        "| Source | Water |",
        "| --- | ---: |",
        f"| A new sowing starts at | {pct(number(block, 'sown_moisture'))} |",
        f"| Water bucket (F), a tenth of the bucket | +{pct(number(block, 'bucket_adds'))} |",
        f"| Rain, a game hour at full strength | +{pct(number(block, 'rain_per_hour'))} |",
        f"| Noria flume or aqueduct outlet, while water runs | never below {pct(number(block, 'irrigated'))} |",
        "| Sea water, from the bucket or a channel | nothing |",
        "",
        "Water never goes past 100%. Rain only counts where it falls on open",
        "sky, near a player: a field nobody is near dries but gets no rain.",
        "A flume or an aqueduct keeps a far field watered.",
        "",
        "## Dry crops",
        "",
        f"A crop at 0% stops growing and has {rate(number(block, 'dry_hours'))} game hours",
        "before it withers. Water it before then and it grows on from where it",
        "stopped. A withered crop never grows again; F clears it and gives",
        f"{int(number(block, 'withered_seeds'))} seed back. A ripe crop does not wither.",
        "",
        "## Saves from before",
        "",
        "A crop planted before crops needed water is where it was when the",
        f"world opens, and reads as watered to {pct(number(block, 'migrated_moisture'))} from then.",
        "",
    ]
    return "\n".join(lines)


def main() -> int:
    text = page()
    if "--check" in sys.argv:
        if not PAGE.exists() or PAGE.read_text() != text:
            print(f"differs: {PAGE.relative_to(ROOT)}")
            return 1
        return 0
    PAGE.write_text(text)
    print(f"wrote {PAGE.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
