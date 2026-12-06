"""PreToolUse hook: refuse any cargo build/test/clippy/run or build-play while pbd-app is running.

Owner, 2026-12-03: "CARGO BUILD SHOULD BE IMPOSSIBLE IF GAME IS RUNNING".
Exit code 2 blocks the tool call and shows stderr to Claude.
"""
import json
import re
import subprocess
import sys

try:
    data = json.load(sys.stdin)
except Exception:
    sys.exit(0)

cmd = (data.get("tool_input") or {}).get("command") or ""
if not re.search(r"\bcargo(\.exe)?\s+(\+\S+\s+)?(build|b|test|t|clippy|run|r|check|c|bench)\b|build-play", cmd):
    sys.exit(0)

try:
    out = subprocess.run(
        ["tasklist", "/FI", "IMAGENAME eq pbd-app.exe", "/NH"],
        capture_output=True, text=True, timeout=10,
    ).stdout
except Exception:
    sys.exit(0)

if "pbd-app.exe" in out.lower():
    sys.stderr.write(
        "BLOCKED: pbd-app.exe is running. No cargo build/test/clippy/run while the game is open "
        "(owner, 2026-12-03). Close the game first, then build.\n"
    )
    sys.exit(2)
sys.exit(0)
