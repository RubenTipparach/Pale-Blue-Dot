# Survival overnight pass 2 (2026-12-01)

Desktop (RTX 3070), `target/fast/pbd-app.exe`, `claude/phase-2-1`,
`--walk --spawn <biome> --time 12 --no-audio --capture` (a memory-only
capture world, not the owner's). Write-up:
`openspec/changes/survival-mode/design.md`, "Overnight pass 2".

| # | What | Where | Elevation / above ground | Numbers |
| - | ---- | ----- | ------------------------ | ------- |
| 01 | Tundra start, now on open ground (was: inside a conifer's crown at 64.559 S 28.444 E) | 64.030 S 29.140 E | 57.6 m / 1.6 m | `SPAWN_OPEN moved 51 m off a tree's crown`; no trunk within 6.5 m |
| 02 | Jungle start, kept | 29.941 S 8.127 E | 72.6 m / 1.6 m | `SPAWN_OPEN kept: no trunk within 6.5 m` |

Not played this pass (left for the next): warm food on the tundra night,
the map-guided water search from a dry `--intro-done` start, the frame-log
read of the full trunk, and feeling the faster post-drink cooling in play
(the change is unit-tested only: two degrees over fall about 1.5 C in three
minutes with water, was 1.1).
