#!/bin/bash
# River mouths, generator 17 against 18 (openspec/changes/rivers-reach-the-sea
# design 10): the owner's mouth (--at 13.620 8.303) and two others of the
# default world, each from the shore and from above, on a new world of each
# generator at the same place, then each pair side by side as one still
# labelled BEFORE (17) and AFTER (18).
# Needs the fast build (cargo build --profile fast -p pbd-app) and, for the
# pairs, Python with Pillow. On the Mac it keeps the display awake for the run.
# Usage: tools/capture_river_mouths.sh [out dir] [mouths] [views]
#   mouths default "owner a b"; views default "shore above"
set -u
D=${1:-docs/screenshots/rivers-reach-the-sea}
MOUTHS=${2:-"owner a b"}
VIEWS=${3:-"shore above"}
EXTRA=${EXTRA:-}
# The single shots and their logs, kept out of the repository.
RAW=${RAW:-target/mouth-shots}
cd "$(dirname "$0")/.."
mkdir -p "$D" "$RAW"
EXE=target/fast/pbd-app
# Where each mouth is, and the heading up its river (yaw: 0 west, 90 north,
# 180 east, 270 south), measured off the fine set (`a_mouth_s_water`).
mouth_at() {
  case $1 in
    owner) echo "13.620 8.303 130" ;;
    a) echo "${MOUTH_A:--50.25 -22.25 90}" ;;
    b) echo "${MOUTH_B:-17.25 41.75 90}" ;;
    *) echo "unknown mouth $1" >&2; return 1 ;;
  esac
}
view_args() {
  local lat=$1 lon=$2 yaw=$3 view=$4
  case $view in
    shore) echo "--walk --at $lat $lon --yaw $yaw --pitch 6" ;;
    above) echo "--view column --at $lat $lon --height 45 --yaw $yaw --pitch -50" ;;
    *) echo "unknown view $view" >&2; return 1 ;;
  esac
}
AWAKE=""
command -v caffeinate > /dev/null && AWAKE="caffeinate -dimsu"
for mouth in $MOUTHS; do
  read -r lat lon yaw <<< "$(mouth_at "$mouth")" || continue
  for view in $VIEWS; do
    args=$(view_args "$lat" "$lon" "$yaw" "$view") || continue
    for g in 17 18; do
      name="$mouth-$view-g$g"
      $AWAKE $EXE $args --generator "$g" --time 11 --rain 0 --no-readout $EXTRA \
        --capture "$RAW/$name.png" --frames 240 > "$RAW/$name.log" 2>&1
      echo "$name exit $?"
    done
    python3 - "$RAW/$mouth-$view-g17.png" "$RAW/$mouth-$view-g18.png" \
      "$D/mouth-$mouth-$view-g17-g18.jpg" <<'PY'
import sys
from PIL import Image, ImageDraw, ImageFont
a, b = (Image.open(p).convert("RGB") for p in sys.argv[1:3])
out = Image.new("RGB", (a.width + b.width, max(a.height, b.height)))
font = ImageFont.load_default(size=40)
for x, img, label in ((0, a, " BEFORE (17) "), (a.width, b, " AFTER (18) ")):
    out.paste(img, (x, 0))
    d = ImageDraw.Draw(out)
    box = d.textbbox((x + 16, out.height - 70), label, font=font)
    d.rectangle(box, fill=(0, 0, 0))
    d.text((x + 16, out.height - 70), label, font=font, fill=(255, 255, 255))
if out.width > 2400:
    out = out.resize((2400, round(out.height * 2400 / out.width)), Image.LANCZOS)
out.save(sys.argv[3], quality=85)
PY
  done
done
