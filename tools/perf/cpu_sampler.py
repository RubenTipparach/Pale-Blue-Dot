"""Log CPU use beside a running pbd-app, once a second, to a CSV.

Per row: time, machine CPU %, the game's CPU % (of one core = 100), its
busiest threads' CPU % (thread id:%), its working set MB, and the top 5
other processes by CPU. Measurement only (play-slowdown 3.4).

    python tools/perf/cpu_sampler.py output/perf/cpu-<stamp>.csv [exe name]
"""
import csv, sys, time
import psutil

import ctypes
from ctypes import wintypes

_k32 = ctypes.WinDLL("kernel32", use_last_error=True)
_names = {}
_k32.OpenThread.restype = wintypes.HANDLE
_k32.OpenThread.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
_k32.GetThreadDescription.argtypes = [wintypes.HANDLE, ctypes.POINTER(ctypes.c_wchar_p)]
_k32.GetThreadDescription.restype = ctypes.c_long


def thread_name(tid):
    """The thread's description (Rust and Bevy name their threads), cached."""
    if tid in _names:
        return _names[tid]
    name = str(tid)
    h = _k32.OpenThread(0x0800, False, tid)  # THREAD_QUERY_LIMITED_INFORMATION
    if h:
        p = ctypes.c_wchar_p()
        if _k32.GetThreadDescription(h, ctypes.byref(p)) >= 0 and p.value:
            name = p.value.replace(" ", "_")
            _k32.LocalFree(p)
        _k32.CloseHandle(h)
    _names[tid] = name
    return name


out = sys.argv[1]
exe = sys.argv[2] if len(sys.argv) > 2 else "pbd-app.exe"
game = None
while game is None:
    game = next((p for p in psutil.process_iter(["name"]) if p.info["name"] == exe), None)
    time.sleep(1)
psutil.cpu_percent(None)
prev = {t.id: t.user_time + t.system_time for t in game.threads()}
for p in psutil.process_iter():
    try: p.cpu_percent(None)
    except psutil.Error: pass
last = time.time()
with open(out, "w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["t", "machine_pct", "game_pct", "threads", "rss_mb", "others"])
    while game.is_running():
        time.sleep(1)
        now = time.time(); dt = now - last; last = now
        try:
            ths = game.threads(); rss = game.memory_info().rss / 2**20
        except psutil.Error:
            break
        cur = {t.id: t.user_time + t.system_time for t in ths}
        busy = sorted(((tid, 100 * (v - prev.get(tid, v)) / dt) for tid, v in cur.items()),
                      key=lambda x: -x[1])
        prev = cur
        # Other programs only every 10 s: walking every process costs a core.
        tick = tick + 1 if "tick" in dir() else 0
        others = []
        if tick % 10 == 0:
            for p in psutil.process_iter(["name"]):
                if p.pid == game.pid: continue
                try: others.append((p.cpu_percent(None), p.info["name"]))
                except psutil.Error: pass
            others.sort(reverse=True)
        w.writerow([f"{now:.1f}", psutil.cpu_percent(None), f"{sum(b for _, b in busy):.0f}",
                    " ".join(f"{thread_name(t)}:{b:.0f}" for t, b in busy[:12] if b >= 1), f"{rss:.0f}",
                    " ".join(f"{n}:{c:.0f}" for c, n in others[:5])])
        f.flush()
