# Survival overnight pass 4 (2026-12-01)

Desktop (RTX 3070), `target/fast/pbd-app.exe`, `claude/phase-2-1`, `--frame-log
--frame-graph --no-audio`. Capture worlds (`--new-world on4-drink*`), not the
owner's. Write-up: `openspec/changes/survival-mode/design.md`, "Overnight pass 4".

No shots this pass. What was run:

- `phase-4-survival-heat-drink --showcase-from 2` (`PBD_SURVIVAL_STATE=dry`),
  three times. The `Fresh` walk took the bot to 11.323 S 23.029 W (-0.4 m
  elevation, -0.4 m above ground, dry), not overnight 3's river at
  11.51 S 25.08 W, and `Drink` stalled there each time: "no water in reach to
  drink". So the bank fix is proven by its unit test only; the in-play
  confirmation at the overnight-3 river is still owed.
- Frame times in that run after `READY` (warm launch): p50 16.7, p95 18.5,
  p99 20.9, max 34.8 ms; no frame over 50 ms, so the cold-launch burst did not
  come back on a warm launch.
- The tier-image delta and the water remesh now run on tasks; the before and
  after sitting from `04-straw`'s flooding pit (system-times build) is still
  owed.
