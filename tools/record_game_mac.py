#!/usr/bin/env python3
"""Record Pale Blue Dot's own window to video with OBS on the Mac, with the game's sound.

    caffeinate -dimsu python3 tools/record_game_mac.py \
        --game .claude/worktrees/intro-engine/target/fast/pbd-app --world intro-rec \
        --out output/videos/pale-blue-dot-intro-cutscene-engine-1080p60.mp4 [--short 20] [--copy-to DIR]

Defaults film the intro cutscene: recording starts on the game's `INTRO_PLAY` line and stops one
second after `INTRO_DONE at` (`--start-on`, `--stop-on`, `--tail`). `--short N` is the test: stop
N seconds after the start. Always run a short test and look at its frames before the full take.

The game runs from its checkout's root (it reads assets/ from there), with `--world <name>` for a
fresh world whose save, `<cwd>/saves/<name>` (where the game keeps it) and `<exe dir>/saves/<name>`, is
deleted before and after. Its log goes to
`<out>.log`. The window is `PBD_WINDOW` (default 1600x900 points, 16:9, 3200x1800 pixels on a
Retina screen), filmed and scaled to `--height` (1080).

What it carries over from tools/record_mockup.py (M41, 2026-12-01) and adds:
- One OBS only: it refuses if OBS is already running, starts OBS in the background (`open -g`)
  with its WebSocket switched on, and quits it after, putting back the WebSocket config, the
  profile (recording folder, format, encoder, quality, video settings) and the scene.
- The game opens after OBS and is brought to the front: a window macOS considers hidden may stop
  being drawn.
- OBS captures the game's WINDOW through ScreenCaptureKit (`screen_capture`, type 1), never the
  display, so a macOS prompt over the screen stays out. The window's title bar is cropped off: the
  window is cut to the game's own aspect from the bottom up.
- The sound is OBS's system audio (`sck_audio_capture`, type 0), on the picture's clock. The
  profile's microphones are muted for the take and unmuted after. Keep the Mac quiet: everything
  it plays is recorded.
- OBS records MKV with the Mac's hardware H.264 at high quality; the MKV is remuxed to MP4 without
  re-encoding. Afterwards it writes `<out>_frames.png` (a contact sheet of 16 frames), lists black
  stretches past the first two seconds (the fade in) and measures the sound's loudness.
- Escape skips the cutscene: the tool never sends the game a key. `--no-readout` keeps the debug
  readout off the picture (it shows by default, top left).
"""
import argparse
import json
import logging
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

import imageio_ffmpeg
import obsws_python as obs

logging.getLogger("obsws_python").setLevel(logging.CRITICAL + 1)  # quiet while OBS starts up
ROOT = Path(__file__).resolve().parent.parent
OBSDIR = Path.home() / "Library/Application Support/obs-studio"
WS_CFG = OBSDIR / "plugin_config/obs-websocket/config.json"
WS_BAK = WS_CFG.with_suffix(".json.record-game-backup")
GLOBAL_INI = OBSDIR / "user.ini" if (OBSDIR / "user.ini").exists() else OBSDIR / "global.ini"
SCENE, WINDOW_SRC = "record-game (temporary)", "record-game window (temporary)"
AUDIO_SRC = "record-game audio (temporary)"
ANSI = re.compile(r"\x1b\[[0-9;]*m")
# simple-output settings for the take, written into the profile before OBS starts: OBS builds its
# recording output at launch, and a quality or encoder changed over the WebSocket afterwards made
# StartRecord fail silently (2026-12-03). The whole profile file is put back after OBS quits.
REC_PARAMS = {"RecFormat2": "mkv", "RecEncoder": "apple_h264", "RecQuality": "HQ"}


def profile_ini():
    name = "Untitled"
    for line in GLOBAL_INI.read_text().splitlines():
        if line.startswith("ProfileDir="):
            name = line.split("=", 1)[1].strip()
    return OBSDIR / "basic/profiles" / name / "basic.ini"


def set_simple_output(ini, params):
    """Set keys of the [SimpleOutput] section only (the same names appear under [AdvOut])."""
    out, section, done = [], None, set()
    for line in ini.read_text().splitlines():
        if line.startswith("["):
            if section == "SimpleOutput":
                out += [f"{k}={v}" for k, v in params.items() if k not in done]
            section = line.strip("[] ")
        elif section == "SimpleOutput" and "=" in line and line.split("=", 1)[0] in params:
            k = line.split("=", 1)[0]
            line = f"{k}={params[k]}"
            done.add(k)
        out.append(line)
    if section == "SimpleOutput":
        out += [f"{k}={v}" for k, v in params.items() if k not in done]
    ini.write_text("\n".join(out) + "\n")


def obs_running():
    return subprocess.run(["pgrep", "-f", "OBS.app/Contents/MacOS/OBS"], capture_output=True).returncode == 0


def obs_start(rec_params):
    if obs_running():
        sys.exit("OBS is already running: one OBS only. Close it, or wait for the run using it.")
    if WS_BAK.exists():  # a killed run's backup: put it back first
        shutil.move(WS_BAK, WS_CFG)
    shutil.copy(WS_CFG, WS_BAK)
    ini = profile_ini()
    bak = ini.with_suffix(".ini.record-game-backup")
    if bak.exists():
        shutil.move(bak, ini)
    shutil.copy(ini, bak)
    set_simple_output(ini, rec_params)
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
            c = obs.ReqClient(host="localhost", port=cfg["server_port"],
                              password=cfg.get("server_password", ""), timeout=10)
            c.get_profile_parameter("SimpleOutput", "FilePath")  # refused (207) until OBS is ready
            return c
        except Exception:
            time.sleep(0.5)
    obs_stop()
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
    bak = profile_ini().with_suffix(".ini.record-game-backup")
    if bak.exists() and not obs_running():
        shutil.move(bak, profile_ini())
    print("OBS closed" if not obs_running() else "WARNING: OBS is still running", flush=True)


def front(process):
    subprocess.run(["osascript", "-e",
                    f'tell application "System Events" to set frontmost of process "{process}" to true'],
                   capture_output=True)


def analyse(ff, mp4, height):
    """Contact sheet, black stretches and loudness of the finished file."""
    probe = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration,size",
                            "-show_entries", "stream=codec_type,width,height,avg_frame_rate",
                            "-of", "json", str(mp4)], capture_output=True, text=True)
    info = json.loads(probe.stdout or "{}")
    dur = float(info.get("format", {}).get("duration", 0))
    print("file:", json.dumps(info), flush=True)
    sheet = mp4.with_name(mp4.stem + "_frames.png")
    n = 16
    step = max(dur / n, 0.1)
    subprocess.run([ff, "-y", "-loglevel", "error", "-i", str(mp4), "-vf",
                    f"select='isnan(prev_selected_t)+gte(t-prev_selected_t\\,{step:.3f})',"
                    f"scale=480:-2,drawtext=text='%{{pts\\:hms}}':x=8:y=8:fontsize=22:"
                    f"fontcolor=white:box=1:boxcolor=black@0.6,tile=4x4",
                    "-fps_mode", "vfr", "-frames:v", "1", str(sheet)], check=False)
    print("contact sheet:", sheet, flush=True)
    bd = subprocess.run([ff, "-hide_banner", "-i", str(mp4), "-vf", "blackdetect=d=0.5:pic_th=0.98:pix_th=0.06",
                         "-an", "-f", "null", "-"], capture_output=True, text=True).stderr
    gaps = re.findall(r"black_start:([\d.]+) black_end:([\d.]+)", bd)
    late = [(float(s), float(e)) for s, e in gaps if float(e) > 2.0]
    print("black stretches:", gaps or "none", "| past the fade in:", late or "none", flush=True)
    vol = subprocess.run([ff, "-hide_banner", "-i", str(mp4), "-vn", "-af", "ebur128,volumedetect",
                          "-f", "null", "-"], capture_output=True, text=True).stderr
    li = re.findall(r"I:\s+(-?[\d.]+) LUFS", vol)
    mx = re.findall(r"max_volume: (-?[\d.]+) dB", vol)
    mean = re.findall(r"mean_volume: (-?[\d.]+) dB", vol)
    print(f"sound: integrated {li[-1] if li else '?'} LUFS, mean {mean[-1] if mean else '?'} dB, "
          f"peak {mx[-1] if mx else '?'} dB", flush=True)
    return dur


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--game", required=True, help="the pbd-app binary (<checkout>/target/<profile>/pbd-app)")
    p.add_argument("--cwd", help="where the game runs (default: the binary's checkout root)")
    p.add_argument("--world", required=True, help="a fresh world name; its save is deleted before and after")
    p.add_argument("--game-args", default="--intro --no-readout",
                   help="more arguments for the game (default: --intro --no-readout)")
    p.add_argument("--window", default="1600x900", help="the game window's size in points (PBD_WINDOW)")
    p.add_argument("--window-match", default=r"pbd-app", help="regex for OBS's name of the game's window")
    p.add_argument("--start-on", default=r"INTRO_PLAY", help="regex in the game's log that starts recording")
    p.add_argument("--stop-on", default=r"INTRO_DONE at", help="regex in the game's log that stops recording")
    p.add_argument("--tail", type=float, default=1.0, help="seconds kept after the stop line")
    p.add_argument("--short", type=float, help="a test: stop this many seconds after the start")
    p.add_argument("--height", type=int, default=1080, help="the video's height (width follows the window)")
    p.add_argument("--max-seconds", type=float, default=900, help="hard cap on the whole run")
    p.add_argument("--out", required=True, help="the MP4 to write")
    p.add_argument("--copy-to", help="a folder to copy the MP4 into (Google Drive for Desktop)")
    a = p.parse_args()

    game = Path(a.game).resolve()
    if not game.is_file():
        sys.exit(f"no game binary at {game}")
    cwd = Path(a.cwd).resolve() if a.cwd else game.parents[2]
    if not (cwd / "assets").is_dir():
        sys.exit(f"{cwd} has no assets/ folder: pass --cwd <checkout root>")
    if subprocess.run(["pgrep", "-x", "pbd-app"], capture_output=True).returncode == 0:
        sys.exit("a pbd-app is already running: close it first (OBS cannot tell two windows apart)")
    ww, wh = (int(v) for v in a.window.lower().split("x"))
    # the game keeps its saves under its working directory; the exe's folder too, for older runs
    saves = [cwd / "saves" / a.world, game.parent / "saves" / a.world]
    out = Path(a.out).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    work = out.parent / (out.stem + "-obs")
    work.mkdir(exist_ok=True)
    log_path = out.with_suffix(".log")
    for save in saves:
        shutil.rmtree(save, ignore_errors=True)

    subprocess.run(["caffeinate", "-u", "-t", "2"])
    lines = {"start": threading.Event(), "stop": threading.Event()}
    start_re, stop_re = re.compile(a.start_on), re.compile(a.stop_on)

    def read_log(proc):
        with open(log_path, "w") as f:
            for raw in proc.stdout:
                line = ANSI.sub("", raw.decode("utf-8", "replace"))
                f.write(line)
                f.flush()
                if not lines["start"].is_set() and start_re.search(line):
                    print("start line:", line.strip()[-120:], flush=True)
                    lines["start"].set()
                elif lines["start"].is_set() and stop_re.search(line):
                    print("stop line:", line.strip()[-120:], flush=True)
                    lines["stop"].set()
                elif "INTRO_" in line:
                    print("game:", line.strip()[-120:], flush=True)
        lines["stop"].set()  # the game exited

    c = proc = None
    saved = {}
    mkv = None
    deadline = time.time() + a.max_seconds
    try:
        c = obs_start({**REC_PARAMS, "FilePath": str(work)})
        saved["scene"] = c.get_current_program_scene().scene_name
        saved["mics"] = []
        special = c.get_special_inputs()
        for k in special.attrs():
            name = getattr(special, k)
            if name and k.startswith("mic") and not c.get_input_mute(name).input_muted:
                c.set_input_mute(name, True)
                saved["mics"].append(name)
        c.create_scene(SCENE)
        c.set_current_program_scene(SCENE)
        subprocess.run(["osascript", "-e",
                        'tell application "System Events" to set visible of process "OBS" to false'],
                       capture_output=True)

        env = dict(os.environ, PBD_WINDOW=f"{ww}x{wh}")
        cmd = [str(game), "--world", a.world, *a.game_args.split()]
        print("launching:", " ".join(cmd), "in", cwd, flush=True)
        proc = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        threading.Thread(target=read_log, args=(proc,), daemon=True).start()

        c.create_input(SCENE, WINDOW_SRC, "screen_capture", {"type": 1, "show_cursor": False}, True)
        match = re.compile(a.window_match, re.I)
        win = title = None
        names = []
        for _ in range(240):
            if proc.poll() is not None:
                sys.exit(f"the game exited before its window was found (log: {log_path})")
            items = c.get_input_properties_list_property_items(WINDOW_SRC, "window").property_items
            names = [str(i.get("itemName", "")) for i in items]
            for it in items:
                if match.search(str(it.get("itemName", ""))):
                    win, title = it["itemValue"], str(it["itemName"])
            if win:
                break
            time.sleep(0.5)
        if not win:
            sys.exit(f"the game's window not found among {names}")
        front(game.name)
        c.set_input_settings(WINDOW_SRC, {"type": 1, "window": win, "show_cursor": False}, True)
        c.create_input(SCENE, AUDIO_SRC, "sck_audio_capture", {"type": 0}, True)
        item = c.get_scene_item_id(SCENE, WINDOW_SRC).scene_item_id
        for _ in range(120):
            t = c.get_scene_item_transform(SCENE, item).scene_item_transform
            if t["sourceWidth"]:
                break
            time.sleep(0.25)
        sw, sh = int(t["sourceWidth"]), int(t["sourceHeight"])
        if not sw:
            sys.exit("the captured window reports no size")
        # the title bar: keep the game's own aspect, measured from the bottom of the window
        ch = min(sh, round(sw * wh / ww)) // 2 * 2
        cw = sw // 2 * 2
        oh = a.height
        ow = round(oh * cw / ch / 2) * 2
        print(f"capturing {title}: {sw}x{sh}, cropped to {cw}x{ch}, filmed at {ow}x{oh}", flush=True)
        c.set_video_settings(60, 1, cw, ch, ow, oh)
        c.set_scene_item_transform(SCENE, item, {
            "positionX": 0, "positionY": 0, "cropLeft": 0, "cropTop": int(sh - ch),
            "cropRight": int(sw - cw), "cropBottom": 0,
            "boundsType": "OBS_BOUNDS_NONE", "scaleX": 1.0, "scaleY": 1.0})

        while not lines["start"].wait(0.5):
            if proc.poll() is not None:
                sys.exit(f"the game exited before {a.start_on!r} (log: {log_path})")
            if time.time() > deadline:
                sys.exit(f"no {a.start_on!r} line before --max-seconds")
        front(game.name)
        c.start_record()
        started = time.time()
        print("recording", flush=True)
        while True:
            if a.short and time.time() - started >= a.short:
                print(f"short test: {a.short:g} s", flush=True)
                break
            if lines["stop"].wait(0.25):
                time.sleep(a.tail)
                break
            if time.time() > deadline:
                print("stopped at --max-seconds", flush=True)
                break
        mkv = c.stop_record().output_path
        print(f"recorded {time.time() - started:.1f} s: {mkv}", flush=True)
        time.sleep(1.0)
    finally:
        if proc and proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(5)
        try:
            if c:
                for name in saved.get("mics", []):
                    c.set_input_mute(name, False)
                try:
                    if saved.get("scene"):
                        c.set_current_program_scene(saved["scene"])
                    c.remove_scene(SCENE)
                except Exception:
                    pass
        finally:
            obs_stop()
            for save in saves:
                shutil.rmtree(save, ignore_errors=True)
    if not mkv:
        sys.exit("nothing recorded")

    ff = imageio_ffmpeg.get_ffmpeg_exe()
    subprocess.run([ff, "-y", "-loglevel", "error", "-i", mkv, "-map", "0:v", "-map", "0:a?", "-c", "copy",
                    "-movflags", "+faststart", str(out)], check=True)
    print("wrote", out, f"({out.stat().st_size / 1e6:.1f} MB)", flush=True)
    analyse(ff, out, a.height)
    if a.copy_to:
        dest = Path(a.copy_to).expanduser() / out.name
        shutil.copy(out, dest)
        print("copied to", dest, flush=True)


if __name__ == "__main__":
    main()
