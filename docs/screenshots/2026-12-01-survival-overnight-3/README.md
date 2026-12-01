# Survival overnight pass 3 (2026-12-01)

Desktop (RTX 3070), `target/fast/pbd-app.exe`, `claude/phase-2-1`, 1440x900
windowed, `--frame-log --frame-graph --no-audio`. Capture worlds (showcase
memory worlds and copies of `assets/checkpoints/survival/*` in `saves/`), not
the owner's. Write-up: `openspec/changes/survival-mode/design.md`,
"Overnight pass 3". Numbers from `SURVIVAL_FEEL` every 10 s.

| # | What | Where | Elevation / above ground | Numbers |
| - | ---- | ----- | ------------------------ | ------- |
| 01 | Tundra night: two roast meat eaten from the pack, "Warmer" | 64.030 S 29.140 E, about 23:20 | 56.9 m / 1.6 m | body 35.14 C, cold strain 3.33 -> 35.58 / 1.40 (first) -> 36.10 / 0.05 (second); 36.22 / 0.63 two minutes on |
| 02 | Taiga start after the tree-clearance fix: open ground, trees from about 7 m | same (moved 51 m off a crown) | 56.9 m / 1.6 m | `SPAWN_OPEN moved 51 m off a tree's crown` |
| 03 | Before: drinking at the river, under the water, breath nearly gone, no word | 11.51 S 25.08 W (the heat-and-drink leg) | 4.2 m / under water | died 82 s under with water 98 |
| 04 | After: the same leg; the bot comes up for air every 20-30 s and lives | same | under water, drinking | body 39.99 -> 38.61 -> 37.79 C in two minutes after the drink (strain 5.0 -> 0) |

Trunk frame times (`phase-4-survival-from-fire` from `after-intro-03-drink`,
`--showcase-from 3`, wall ms after the first 15 s):

| Shot | p50 | p95 | p99 | Note |
| ---- | --: | --: | --: | ---- |
| 3 Drink water | 16.7 | 19.7 | 159.6 | first launch only; 21.9 and 21.2 on two relaunches |
| 4 Cactus straw | 16.7 | 76.9 | 341.0 | first launch; 30.2 and 22.0 on relaunches (the flooding pit, one water tick a second) |
| 5 Hunting path | 16.6 | 18.1 | 20.8 | |
| 6 Spear | 16.7 | 18.3 | 20.1 | |
| 7 Hunt | 16.7 | 18.4 | 21.9 | |
| 8 Cook meat | 16.7 | 18.5 | 22.7 | |
| 9 Shelter path | 16.7 | 18.5 | 21.1 | |
| 10 First night | 16.7 | 18.3 | 19.0 | |
| 11 Stars | 16.6 | 18.8 | 21.0 | |
| 12 Water path | 16.7 | 18.3 | 21.0 | |
| 13 Long swim | 16.7 | 18.3 | 21.0 | drowned under a ledge, bag never reached |
| 14 Hold breath | 16.7 | 18.1 | 20.8 | |
| 15 Fetch the pack | 16.7 | 18.1 | 20.9 | stalled on the unreachable bag (local repro `repro/2026-12-01-082235.txt`, not committed) |

Tier image delta per water tick, same checkpoint and sitting
(`system-times`): p50 5.59 -> 5.20 ms, p90 6.17 -> 5.68, max 7.80 -> 5.99.
