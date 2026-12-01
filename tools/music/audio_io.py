"""Read and write audio as float32 numpy arrays through ffmpeg (no extra Python deps)."""
import subprocess

import numpy as np

RATE = 44100


def read(path):
    """Return (frames x 2) float32 at 44.1 kHz."""
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-"],
        check=True, capture_output=True).stdout
    return np.frombuffer(raw, dtype=np.float32).reshape(-1, 2).copy()


def write_wav(path, x):
    """Write a 32-bit float stereo WAV (no clipping in the file)."""
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-i", "-",
         "-c:a", "pcm_f32le", path],
        input=np.ascontiguousarray(x, dtype=np.float32).tobytes(), check=True)


def db(v):
    return 20 * np.log10(max(float(v), 1e-12))
