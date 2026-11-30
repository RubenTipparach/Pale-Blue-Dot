# Survival mode bot playtest, runs 5 and 6 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe` (built with `--features system-times` for the
perf shots) on `claude/phase-2-1`, 1440x900 windowed, shots downscaled to 1280 wide.
`--no-audio --frame-graph --frame-log`. Run 5 played `phase-4-survival-rest` (memory world
`bot5`, resumed from checkpoints); run 6 played `phase-4-survival-cold`, `-heat`, the trunk
`phase-4-survival` on world `bot6`, and `perf-picker-swim` on `bot6-ckpt-9`. Elevation is metres
above sea level, from the game's `PATH` log. Write-up: `openspec/changes/survival-mode/design.md`,
"Run 5" and the two run-6 sections after it.

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | Gathering by hand (rest list) | 11.51 S, 25.10 W | ~3 m / 0 | OK |
| 02 | Pack open | 11.5 S, 25.1 W | ~3 m / 0 | OK |
| 03 | Stone tools at the bench | 11.8 S, 24.7 W | ~12 m / 0 | OK |
| 04-05 | Digging until the shovel breaks | 11.8 S, 24.7 W | ~12 m / 0 | OK |
| 06-07 | Repair at the workbench (`Repair` act) | 11.8 S, 24.7 W | ~12 m / 0 | OK |
| 08 | Fire | 11.8 S, 24.7 W | ~12 m / 0 | OK |
| 09-10 | Still by the fire, sea water in, drink (`UseAt`, bucket fix) | 11.8 S, 24.7 W | ~12 m / 0 | OK |
| 11 | Trunk: path picker, Eat and drink | 11.5 S, 24.2 W | ~11 m / 0 | OK |
| 12 | Trunk: drink at water | 11.5 S, 24.2 W | ~11 m / 0 | OK |
| 13 | Trunk: path picker, Hunting | 12.9 S, 25.1 W | ~20 m / 0 | OK |
| 14 | Trunk: hunt | 13.0 S, 25.1 W | ~20 m / 0 | OK |
| 15-16 | Trunk: cook meat; the bot stuck in a pit beside its campfire, ray on soil | 13.07 S, 25.15 W | 20.9 m / 0 (pit) | Open (bot) |
| 19 | Shovel against spear icons at hotbar size | - | - | Open (owner, look) |
| 20 | Desert spawn, 13:30, day 355: air 12.6-13.7 C, body 37.0 C | 24.12 S, 2.96 W | 66-72 m / 0 | Heat out of reach |
| 21-22 | Tundra 18:00-18:10, spawned on a branch: air 8.3 C, body 36.94 -> 36.84 C | 64.56 S, 28.44 E | 58.6 m / 1.6 m | Cold barely bites |
| 23-25 | Perf: standing, path picker up, swim | 11.51 S, 25.10 W | ~3 m / 0, swim in the sea | Picker text/layout 9-12 ms open |

## Fixed

- A jump landing a little lower than it left still hurt in low gravity (`SURVIVAL hit Fall for
  0.8` a dozen times in the trunk's first minutes, even after run 5's jump-speed rule): a jump is
  now judged on the drop below its takeoff (`fall::judged_drop`).
- Run 5 (committed first): standing jump never hurts, empty bucket fills from a bank above the
  sea, bot `Repair` and `UseAt`, clearing loop.

## Not done

- Soft landing in deep water: not staged (`--height` needs `--fly`; no climb act). Unit-tested.
- Survival missions branch to its end: the trunk reached shot 15 of 22 (cook meat), then the bot
  stuck at the campfire.
