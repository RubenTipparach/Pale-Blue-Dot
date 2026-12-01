#!/usr/bin/env python3
"""Refuse a raw mix that clips: a peak at or over 0 dBFS in the float render.

Usage: check_mix.py raw.wav
"""
import sys

import numpy as np

from audio_io import read, db

x = read(sys.argv[1])
peak = float(np.max(np.abs(x))) if x.size else 0.0
over = int(np.sum(np.abs(x) >= 1.0))
rms = float(np.sqrt(np.mean(x ** 2))) if x.size else 0.0
print(f"raw mix: {len(x) / 44100:.1f} s, peak {db(peak):.1f} dBFS, rms {db(rms):.1f} dBFS, {over} samples at/over full scale")
if x.size == 0 or peak < 1e-5:
    sys.exit("REFUSED: the render is silent")
if over:
    sys.exit("REFUSED: the raw mix clips; lower the @mix volumes or gains")
