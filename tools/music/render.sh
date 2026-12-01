#!/usr/bin/env bash
# Render a Strudel score to the game's OGG and a share MP3 (music-authoring skill).
#
#   tools/music/render.sh music/<cue>.strudel [--preview] [--mp3 extra/copy.mp3 ...]
#
# Writes music/<cue>.mid and music/<cue>.mmp beside the score, renders the
# project with LMMS headless (xvfb, --allowroot), refuses a raw mix that clips,
# folds the tail onto the start for a "// @loop" cue, then brings it to
# -16 LUFS (plain gain + peak limiter at -1.5 dBFS):
#   assets/audio/music/<cue>.ogg   the game's copy
#   output/music/<cue>.mp3         the share copy (output/ is ignored)
# --preview renders the MIDI through fluidsynth instead of LMMS (seconds, rougher).
# Render one score per command: piping render.sh into head can stall LMMS.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
SCORE="$(realpath "${1:?usage: render.sh music/<cue>.strudel [--preview] [--mp3 copy.mp3]}")"
shift
PREVIEW=0
EXTRA=()
while [ $# -gt 0 ]; do
  case "$1" in
    --preview) PREVIEW=1 ;;
    --mp3) EXTRA+=(--mp3 "$(realpath -m "$2")"); shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
  shift
done
CUE="$(basename "$SCORE" .strudel)"
DIR="$(dirname "$SCORE")"
SF2="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["soundfont"])' "$ROOT/music/instruments.json")"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT

cd "$HERE"
echo "== $CUE: export"
node strudel_to_midi.mjs "$SCORE" "$DIR/$CUE.mid"
node strudel_to_lmms.mjs "$SCORE" "$DIR/$CUE.mmp"

TITLE="$(sed -n 's#^// *@title *##p' "$SCORE" | head -1)"
CYCLES="$(sed -n 's#^// *@cycles *##p' "$SCORE" | head -1)"
LOOP="$(grep -c '^// *@loop' "$SCORE" || true)"
BPM="$(sed -n 's#.*setcps(\([0-9.]*\)/60/4).*#\1#p' "$SCORE" | head -1)"
SECS="$(python3 -c "print($CYCLES*240/$BPM)")"

echo "== $CUE: render ($([ $PREVIEW = 1 ] && echo fluidsynth preview || echo LMMS))"
if [ "$PREVIEW" = 1 ]; then
  fluidsynth -ni -g 0.5 -r 44100 -F "$TMP/raw.wav" "$SF2" "$DIR/$CUE.mid" >/dev/null 2>&1
else
  xvfb-run -a lmms --allowroot render "$DIR/$CUE.mmp" -a -f wav -s 44100 -i sincbest -o "$TMP/raw.wav" </dev/null >"$TMP/lmms.log" 2>&1 \
    || { tail -20 "$TMP/lmms.log"; exit 1; }
fi
python3 check_mix.py "$TMP/raw.wav"

MIX="$TMP/raw.wav"
if [ "$LOOP" -gt 0 ]; then
  python3 fold_loop.py "$TMP/raw.wav" "$TMP/loop.wav" "$SECS"
  MIX="$TMP/loop.wav"
fi
mkdir -p "$ROOT/assets/audio/music" "$ROOT/output/music"
python3 master.py "$MIX" --title "$TITLE" \
  --ogg "$ROOT/assets/audio/music/$CUE.ogg" \
  --mp3 "$ROOT/output/music/$CUE.mp3" "${EXTRA[@]}" $([ "$LOOP" -gt 0 ] && echo --loop)
echo "== $CUE: wrote assets/audio/music/$CUE.ogg, output/music/$CUE.mp3 (scored ${SECS} s)"
