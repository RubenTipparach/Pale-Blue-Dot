# Survival mode bot playtest, run 3 (2026-11-29)

Desktop (RTX 3070), `target/fast/pbd-app.exe` at `d9222065` on `claude/phase-2-1`, 1440x900
windowed, shots downscaled to 1280 wide. `--no-audio --frame-graph --frame-log`. Memory-only
showcase worlds in Survival mode (nothing saved to `saves/`).

- **Run A:** `--showcase phase-4-survival` (start 11.5085, -25.0992, 10:00).
- **Run B:** a temporary showcase (deleted after) plus `--survival-kit`: pack, sprint, a drown
  attempt (`Shore`, `Hold("Q+W", 60)`), a `Seek("hot")` desert walk.

Positions are from the bot status and the game's `PATH` log; elevation is metres above sea level.

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | Gathering by hand at the start | 11.51, -25.10 | 2.9 m / 0 | OK |
| 02 | Stuck 6.5 min in a one-block pit facing a soil wall; "up and out: gave up after 90 s" loops. Freed by an injected `Away(15)` | 11.60, -24.64 | 4.1 m / in a pit | Bug 1 |
| 03 | Stone tools at the bench | 11.49, -24.51 | 6.9 m / 0 | OK |
| 04 | Path picker: Eat and drink | 11.59, -24.33 | 9.9 m / 0 | OK |
| 05 | Drinking at fresh water | 11.44, -24.17 | 4.9 m / 0 | OK |
| 06 | Path picker: Hunting. The spear was made this time (stone by digging took 20 s) | 11.44, -24.17 | 4.9 m / 0 | OK (run 2 bug 1 fixed) |
| 07 | Hunting with **soil** selected, not the spear; walking into a tree trunk, animal ~58 m off | 12.34, -24.55 | 1.9 m / 0 | Bugs 2, 3 |
| 08 | After an injected `Select("stone-spear")`: spear in hand, closing to 9-16 m | 12.48, -24.72 | 1.9 m / 0 | OK |
| 09 | `SHOWCASE_STALL ... 3 animals out of reach, the last at 12.1 m` (night). Spear in the left hand, shovel in the right | 12.98, -24.75 | 8.9 m / 0 | Bug 3; hands check |
| 10 | Path picker frame time: 54 fps, p50 17.2, p99 26.9 in the overlay | 13.01, -24.79 | 9.9 m / 0 | Bug 4 |
| 11 | 07:00 after the first night: all black. The bot is in a hole facing earth (-0.4 m above ground); the long swim ended at 31/100 m | 11.96, -24.31 | 3.6 m / -0.4 m | Bug 5; stars not checked |
| 13 | Pack with the kit: one close X (on the Craft panel only), stats 100/100/100/100, 37.0 C | 11.51, -25.10 | 2.9 m / 0 | OK |
| 14 | Sprint (`Hold("Shift+W", 10)`): the stamina bar shows and drains | 11.60, -25.94 | 4.9 m / 0 | OK |
| 15 | Drown attempt: swam across and came out on land, never under | 11.73, -24.77 | 3.9 m / 0 | Not reached |
| 16 | `Seek("hot")` then sprint: ended in rain, at a soil wall, no desert, no thermometer | 7.41, -27.08 | 6.6 m / -0.4 m | Not reached |

## Bugs, by severity

1. **(High, bot) Gather stall in its own pit** (shot 02): `PickUp(Have("stone", 9))` sat at
   5/9 stones for 6.5 min; the "up and out" step gives up after 90 s and replans into the same
   spot. No jump loop was seen this time, but no escape either.
2. **(High, bot) The hunt does not hold the spear** (shot 07): `Select("stone-spear")` ran, yet the
   hunt went on with soil selected (the dug soil took the selected slot). Injecting the select
   again fixed it. The log line `hunting at 58 m ... Block(Soil) in hand` shows it.
3. **(High, bot/progression) The hunt cannot close** (shots 07-09): after 9 min it was 9-60 m
   off and stalled with "3 animals out of reach". It also walked into a tree trunk for minutes.
   Hunt and Cook meat were skipped; no meat cooked. The bot did **not** dig during the hunt.
4. **(Medium, perf) The path picker is slower than in run 1**: p50 23-26 ms on picker shots
   (run 1: 21-22 ms), against 16.7 ms in play.
5. **(Check) The 07:00 frame is black** (shot 11): the bot stood in a hole facing earth, so this
   says nothing about the stars; the check is still open.
6. **(Low, look, check) Tool slot icon**: with the spear in the hotbar slot and the shovel in the
   tool slot, both hands draw correctly (spear left, shovel right) but the tool slot's icon reads
   like a spear at 1280 (shot 09).

## Perf (vsync, frame log, the fast profile)

- **Run A:** p50 16.7 ms, p95 20.8, p99 26.4, max 1784 ms (load), 58.7 fps; 421 frames over 33 ms.
  - Play shots p99 21-24 ms; the fire shot (8) p99 35 ms; the spear shot (13) p99 37 ms.
  - Path picker shots (9, 12, 16, 18): p50 23-26 ms, p99 30-44 ms.
- **Run B:** p50 16.7, p99 32.1, max 2842 ms (load), 58.3 fps.
- p99 misses 16.7 ms throughout, as in runs 1 and 2.

## Not reached

- Hunting, cooking meat (bugs 2, 3).
- Death, the dropped pack and its recovery: the bot never stayed under water; no `Q` dive.
- Fall damage: no cliff on the route and no fall act.
- Heat in a sunny desert: `Seek("hot")` did not reach one; it rained.
- Tool wear and repair, the still: not reached.
- Stars at 07:00: not checkable (bug 5).
