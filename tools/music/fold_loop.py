#!/usr/bin/env python3
"""Cut a looping cue at its scored length and fold the tail (reverb and
release past the last bar) onto its start, so the loop point is seamless.

Usage: fold_loop.py in.wav out.wav <seconds>
"""
import sys

from audio_io import read, write_wav, RATE

src, dst, secs = sys.argv[1], sys.argv[2], float(sys.argv[3])
x = read(src)
n = int(round(secs * RATE))
if len(x) < n:
    import numpy as np
    x = np.concatenate([x, np.zeros((n - len(x), 2), dtype=x.dtype)])
body, tail = x[:n].copy(), x[n:]
k = min(len(tail), n)
body[:k] += tail[:k]
write_wav(dst, body)
print(f"loop: cut at {secs:.2f} s, folded {k / RATE:.2f} s of tail onto the start")
