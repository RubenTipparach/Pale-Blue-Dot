#!/usr/bin/env python3
"""Record a mockup page to video with OBS on the Mac, with the page's own sound.

    python3 tools/record_mockup.py intro-cutscene.html --hash cutscene \
        --out output/videos/intro-cutscene-1080p60.mp4 [--short 25] [--start 260] [--copy-to DIR]

Always run a --short test first and look at its frames before recording the whole page.

How it works, and why (learned recording M41, 2026-12-01; four takes went wrong before this):
- docs/mockups is served on 127.0.0.1 and the page opens in a kiosk Chrome with its own
  profile, `?record` in its URL. The page runs its own recording mode (see "The page's side").
- OBS starts first, in the background (`open -g`), so Chrome opens on top of it. Opened after
  Chrome, OBS covered it, Chrome stopped drawing the hidden page and the take never ended.
- OBS captures Chrome's WINDOW through ScreenCaptureKit (`screen_capture`, type 1), not the display:
  a macOS prompt over the screen ("OBS is requesting to bypass the system private window picker")
  is its own window and stays out of the video. A display capture filmed it in every frame.
- The sound is OBS's own system-audio capture (`sck_audio_capture`, type 0), on the same clock as
  the picture. Two other ways failed: OBS's per-app audio for Chrome came out silent with a window
  capture, and a recording made inside the page (MediaRecorder) lost about a second during the
  page's first heavy frames, so the dialogue's talk sound played early (owner: "the chip for dialog
  plays before any dialog shows"). Keep the Mac quiet during a take: everything it plays is recorded.
- The page flashes white and beeps once before PLAY; the tool prints how far apart they land in
  OBS's file (a frame or two is right) and cuts the video just after them.
- The page's place in Chrome's window is found from OBS's own screenshot of the source, as a
  magenta block the page shows until /__go.
- OBS's WebSocket switch and recording folder are put back afterwards; one OBS only.

The page's side, in its script (intro-cutscene.html has it):
  ?record[&short=N][&start=S]  -> hide everything but the scene, fill the window's width at
  16:9, show magenta (class `cal`); load what it needs; GET /__ready; poll GET /__go until 200;
  drop magenta; wait 3 s for the scene to draw steadily; flash white one frame and beep (1 kHz,
  0.1 s) once that frame is on screen; wait 1.2 s on black; PLAY; at the end (or after `short` s)
  GET /__done. (It still posts its own recording to /__audio; the tool no longer uses it.)
"""
import argparse
import base64
import functools
import http.server
import io
import json
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

import imageio_ffmpeg
import numpy as np
import obsws_python as obs
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OBSDIR = Path.home() / "Library/Application Support/obs-studio"
WS_CFG = OBSDIR / "plugin_config/obs-websocket/config.json"
WS_BAK = WS_CFG.with_suffix(".json.record-mockup-backup")
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
SCENE, WINDOW_SRC = "record-mockup (temporary)", "record-mockup window (temporary)"


def obs_running():
    return subprocess.run(["pgrep", "-f", "OBS.app/Contents/MacOS/OBS"], capture_output=True).returncode == 0


def obs_start():
    if obs_running():
        sys.exit("OBS is already running: one OBS only. Close it, or wait for the run using it.")
    if WS_BAK.exists():  # a killed run's backup: put it back first
        shutil.move(WS_BAK, WS_CFG)
    shutil.copy(WS_CFG, WS_BAK)
    cfg = json.load(open(WS_CFG))
    cfg["server_enabled"] = True
    json.dump(cfg, open(WS_CFG, "w"), indent=4)
    sentinel = OBSDIR / ".sentinel"
    if sentinel.is_dir():
        for f in sentinel.iterdir():
            f.unlink()
    subprocess.Popen(["open", "-g", "-a", "OBS", "--args", "--disable-shutdown-check"])
    for _ in range(120):
        try:
            return obs.ReqClient(host="localhost", port=cfg["server_port"],
                                 password=cfg.get("server_password", ""), timeout=10)
        except Exception:
            time.sleep(0.5)
    sys.exit("could not connect to OBS")


def obs_stop():
    subprocess.run(["osascript", "-e", 'quit app "OBS"'], capture_output=True)
    for _ in range(40):
        if not obs_running():
            break
        time.sleep(0.5)
    else:
        subprocess.run(["pkill", "-9", "-x", "OBS"])
        time.sleep(1)
    if WS_BAK.exists():
        shutil.move(WS_BAK, WS_CFG)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("page", help="the page, relative to docs/mockups (e.g. intro-cutscene.html)")
    p.add_argument("--hash", default="", help="the tab to open (#anchor, without the #)")
    p.add_argument("--root", default=str(ROOT / "docs/mockups"), help="the folder to serve")
    p.add_argument("--out", required=True, help="the MP4 to write")
    p.add_argument("--short", type=float, help="a test: stop this many seconds after PLAY")
    p.add_argument("--start", type=float, help="start the page's timeline here (seconds)")
    p.add_argument("--port", type=int, default=8765)
    p.add_argument("--max-seconds", type=float, default=900)
    p.add_argument("--copy-to", help="a folder to copy the MP4 into (Google Drive for Desktop)")
    a = p.parse_args()

    work = Path("output/record-mockup").resolve()
    work.mkdir(parents=True, exist_ok=True)
    ev = {k: threading.Event() for k in ("ready", "done")}
    go = threading.Event()
    got = {}

    class Handler(http.server.SimpleHTTPRequestHandler):
        # pages carry no charset of their own (the artifact's wrapper adds it): say UTF-8 here
        extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                          ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8"}

        def log_message(self, *args):
            pass

        def do_GET(self):
            path = self.path.split("?")[0]
            if path in ("/__ready", "/__done", "/__go"):
                code = 200
                if path == "/__go":
                    code = 200 if go.is_set() else 404
                else:
                    got[path] = self.path
                    ev[path[3:]].set()
                self.send_response(code)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            return super().do_GET()

        def do_POST(self):
            if self.path.split("?")[0] == "/__audio":
                data = self.rfile.read(int(self.headers.get("Content-Length", 0)))
                (work / "page-audio.webm").write_bytes(data)
                got["audio"] = len(data)
            self.send_response(200)
            self.send_header("Content-Length", "0")
            self.end_headers()

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", a.port), functools.partial(Handler, directory=a.root))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    query = "record" + (f"&short={a.short:g}" if a.short else "") + (f"&start={a.start:g}" if a.start else "")
    url = f"http://127.0.0.1:{a.port}/{a.page}?{query}" + (f"#{a.hash}" if a.hash else "")

    subprocess.run(["caffeinate", "-u", "-t", "2"])
    chrome = c = None
    folder_before = None
    mkv = None
    try:
        c = obs_start()
        folder_before = c.get_profile_parameter("SimpleOutput", "FilePath").parameter_value
        rec_dir = work / "obs"
        rec_dir.mkdir(exist_ok=True)
        c.set_profile_parameter("SimpleOutput", "FilePath", str(rec_dir))
        c.create_scene(SCENE)
        c.set_current_program_scene(SCENE)
        subprocess.run(["osascript", "-e", 'tell application "System Events" to set visible of process "OBS" to false'],
                       capture_output=True)
        chrome = subprocess.Popen([CHROME, f"--user-data-dir={work / 'chrome-profile'}", "--kiosk",
                                   "--autoplay-policy=no-user-gesture-required", "--no-first-run",
                                   "--no-default-browser-check", "--disable-features=Translate",
                                   "--hide-crash-restore-bubble", url],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if not ev["ready"].wait(120):
            sys.exit("the page never reported /__ready (does it have the recording mode?)")
        print("page ready:", got["/__ready"], flush=True)
        time.sleep(2)

        # Chrome's window, found by the page's <title> (never another Chrome window of the owner's)
        import re
        page_title = re.search(r"<title>(.*?)</title>", (Path(a.root) / a.page).read_text(), re.S).group(1).strip()
        title = None
        # ScreenCaptureKit's window capture: the window alone (a prompt over it stays out), and the kind
        # of capture OBS's application audio needs to run (with the older window_capture it came out silent)
        c.create_input(SCENE, WINDOW_SRC, "screen_capture", {"type": 1, "show_cursor": False}, True)
        win = None
        for _ in range(60):
            items = c.get_input_properties_list_property_items(WINDOW_SRC, "window").property_items
            names = [str(i.get("itemName", "")) for i in items]
            for it in items:
                n = str(it.get("itemName", ""))
                if n.lower().startswith("[google chrome]") and page_title.lower() in n.lower():
                    win, title = it["itemValue"], n
            if win:
                break
            time.sleep(0.5)
        if not win:
            sys.exit(f"Chrome's window not found among {names}")
        c.set_input_settings(WINDOW_SRC, {"type": 1, "window": win, "show_cursor": False}, True)
        # Chrome's sound, captured by OBS on the same clock as the picture
        c.create_input(SCENE, "record-mockup audio (temporary)", "sck_audio_capture", {"type": 0}, True)
        item = c.get_scene_item_id(SCENE, WINDOW_SRC).scene_item_id
        for _ in range(80):
            t = c.get_scene_item_transform(SCENE, item).scene_item_transform
            if t["sourceWidth"]:
                break
            time.sleep(0.25)
        sw, sh = int(t["sourceWidth"]), int(t["sourceHeight"])
        print(f"capturing {title} ({sw}x{sh})", flush=True)
        time.sleep(1)

        # the page's place in the window: the magenta block, in OBS's own view
        shot = c.get_source_screenshot(WINDOW_SRC, "png", sw, sh, -1).image_data
        im = Image.open(io.BytesIO(base64.b64decode(shot.split(",", 1)[1]))).convert("RGB")
        im.save(work / "calibration.png")
        px = np.asarray(im).astype(int)
        mask = (px[..., 0] > 200) & (px[..., 2] > 200) & (px[..., 1] < 100)
        ys, xs = np.nonzero(mask)
        if not len(xs):
            sys.exit(f"no magenta block in OBS's view of the window ({work / 'calibration.png'})")
        x0, y0, x1, y1 = xs.min(), ys.min(), xs.max() + 1, ys.max() + 1
        cw, ch = (x1 - x0) // 2 * 2, (y1 - y0) // 2 * 2
        print(f"the scene: {cw}x{ch} at {x0},{y0}", flush=True)
        c.set_video_settings(60, 1, int(cw), int(ch), 1920, 1080)
        c.set_scene_item_transform(SCENE, item, {
            "positionX": 0, "positionY": 0, "cropLeft": int(x0), "cropTop": int(y0),
            "cropRight": int(sw - x0 - cw), "cropBottom": int(sh - y0 - ch),
            "boundsType": "OBS_BOUNDS_NONE", "scaleX": 1.0, "scaleY": 1.0})
        time.sleep(1.5)
        c.start_record()
        print("recording", flush=True)
        time.sleep(1.0)
        go.set()
        if not ev["done"].wait(a.max_seconds):
            print("no /__done: stopped at --max-seconds", flush=True)
        else:
            print("page done:", got["/__done"], flush=True)
        time.sleep(1.0)
        mkv = c.stop_record().output_path
        time.sleep(1.0)
    finally:
        if chrome:
            chrome.terminate()
        try:
            if c:
                if folder_before:
                    c.set_profile_parameter("SimpleOutput", "FilePath", folder_before)
                try:
                    c.remove_scene(SCENE)
                except Exception:
                    pass
        finally:
            obs_stop()
            srv.shutdown()
    if not mkv:
        sys.exit("nothing recorded")

    # OBS recorded picture and sound on one clock. The page's white flash and beep (sent together)
    # check it: they should land within a frame or two of each other. Everything before the flash
    # (the magenta calibration, the warm-up) is cut off.
    ff = imageio_ffmpeg.get_ffmpeg_exe()
    raw = subprocess.run([ff, "-loglevel", "error", "-i", mkv, "-t", "30", "-vf",
                          "fps=60,scale=64:36,format=gray", "-f", "rawvideo", "-"], capture_output=True).stdout
    lum = np.frombuffer(raw, np.uint8).reshape(-1, 36 * 64).mean(1)
    if lum.max() <= 200:
        sys.exit("no white sync flash found in the picture")
    flash = int(np.argmax(lum > 200)) / 60
    pcm = subprocess.run([ff, "-loglevel", "error", "-i", mkv, "-t", "30", "-vn", "-ac", "1", "-ar", "48000",
                          "-f", "s16le", "-"], capture_output=True).stdout
    x = np.abs(np.frombuffer(pcm, np.int16).astype(float))
    if not len(x) or x.max() < 300:
        sys.exit("OBS recorded no sound from Chrome (silent track)")
    # the beep: a 1 kHz tone; find its onset near the flash
    seg = x[int(max(0, flash - 1.5) * 48000): int((flash + 1.5) * 48000)]
    env = seg[: len(seg) // 48 * 48].reshape(-1, 48).max(1)
    beep = max(0, flash - 1.5) + int(np.argmax(env > 0.5 * env.max())) / 1000
    print(f"sync check: flash at {flash:.3f} s, beep at {beep:.3f} s: sound minus picture {1000 * (beep - flash):+.0f} ms", flush=True)
    out = Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([ff, "-y", "-loglevel", "error", "-ss", f"{flash + 0.4:.3f}", "-i", mkv,
                    "-map", "0:v", "-map", "0:a", "-c:v", "libx264", "-preset", "medium", "-crf", "18",
                    "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k",
                    "-movflags", "+faststart", str(out)], check=True)
    print("wrote", out, flush=True)
    if a.copy_to:
        dest = Path(a.copy_to) / out.name
        shutil.copy(out, dest)
        print("copied to", dest, flush=True)


if __name__ == "__main__":
    main()
