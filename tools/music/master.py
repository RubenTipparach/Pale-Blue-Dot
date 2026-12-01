#!/usr/bin/env python3
"""Bring a mix to -16 LUFS with one plain gain and a peak limiter at -1.5 dBFS
(never ffmpeg's dynamic loudnorm, which flattens a cue), write the game's OGG
and the share MP3(s), and print the loudness profile per 5 s.

Usage: master.py in.wav --title T --ogg out.ogg --mp3 out.mp3 [--mp3 more.mp3] [--loop]
"""
import argparse
import re
import subprocess
import tempfile
import os

import numpy as np

from audio_io import read, write_wav, db, RATE

TARGET = -16.0
CEIL_DB = -1.5


def ebur128(path):
    out = subprocess.run(["ffmpeg", "-nostats", "-v", "verbose", "-i", path, "-af", "ebur128=framelog=verbose",
                          "-f", "null", "-"], capture_output=True, text=True).stderr
    integ = float(re.findall(r"I:\s+(-?[\d.]+) LUFS", out)[-1])
    lra = float(re.findall(r"LRA:\s+(-?[\d.]+) LU", out)[-1])
    shorts = [(float(t), float(s)) for t, s in
              re.findall(r"t:\s*([\d.]+).*?S:\s*(-?[\d.inf]+)", out) if s not in ("-inf", "inf")]
    return integ, lra, shorts


def limit(x, ceil):
    """Look-ahead peak limiter: per-sample gain = min over a 5 ms window, smoothed with 50 ms release."""
    a = np.max(np.abs(x), axis=1)
    need = np.minimum(1.0, ceil / np.maximum(a, 1e-9))
    w = int(0.005 * RATE)
    # running minimum over the look-ahead window
    pad = np.concatenate([need, np.ones(w)])
    g = need.copy()
    for s in range(1, w + 1):
        g = np.minimum(g, pad[s:s + len(need)])
    # release: gain recovers at most this much per sample; attack is instant
    rel = np.exp(-1.0 / (0.05 * RATE))
    out = np.empty_like(g)
    cur = 1.0
    for i, v in enumerate(g):
        cur = v if v < cur else v + (cur - v) * rel
        out[i] = cur
    return x * out[:, None], float(np.min(out))


p = argparse.ArgumentParser()
p.add_argument("wav")
p.add_argument("--title", default="")
p.add_argument("--ogg", required=True)
p.add_argument("--mp3", action="append", default=[])
p.add_argument("--loop", action="store_true")
a = p.parse_args()

x = read(a.wav)
with tempfile.TemporaryDirectory() as td:
    i0, _, _ = ebur128(a.wav)
    gain = 10 ** ((TARGET - i0) / 20)
    y, gmin = limit(x * gain, 10 ** (CEIL_DB / 20))
    # a second pass trims what the limiter took off the loudness
    tmp = os.path.join(td, "m.wav")
    write_wav(tmp, y)
    i1, _, _ = ebur128(tmp)
    y2, gmin = limit(x * gain * 10 ** ((TARGET - i1) / 20), 10 ** (CEIL_DB / 20))
    write_wav(tmp, y2)
    integ, lra, shorts = ebur128(tmp)
    peak = float(np.max(np.abs(y2)))
    meta = ["-metadata", f"title={a.title}", "-metadata", "artist=Pale Blue Dot"]
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", tmp, *meta, "-c:a", "libvorbis", "-q:a", "4",
                    a.ogg], check=True)
    for m in a.mp3:
        os.makedirs(os.path.dirname(m) or ".", exist_ok=True)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", tmp, *meta, "-c:a", "libmp3lame",
                        "-b:a", "128k", m], check=True)

print(f"raw integrated {i0:.1f} LUFS; gain {db(gain):+.1f} dB; limiter took at most {-db(gmin):.1f} dB")
print(f"final: {len(y2) / RATE:.1f} s, {integ:.1f} LUFS integrated, LRA {lra:.1f} LU, sample peak {db(peak):.2f} dBFS")
prof = []
for t in np.arange(5.0, len(y2) / RATE + 0.01, 5.0):
    near = [s for (tt, s) in shorts if abs(tt - t) < 0.06]
    prof.append(f"{int(t):>4}s {near[0]:6.1f}" if near else f"{int(t):>4}s   --")
print("short-term loudness (LUFS) every 5 s:")
for i in range(0, len(prof), 6):
    print("   " + " | ".join(prof[i:i + 6]))
