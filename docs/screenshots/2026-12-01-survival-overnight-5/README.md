# Survival overnight pass 5 (2026-12-01)

Desktop (RTX 3070), `target/fast`, `claude/phase-2-1`, 1440x900 windowed,
`--no-audio --frame-graph --frame-log`. Capture worlds (`--new-world on5-*`,
copies of `assets/checkpoints/survival/*` in `saves/`), not the owner's.
Write-up: `openspec/changes/survival-mode/design.md`, "Overnight pass 5".

| # | What | Where | Elevation / above ground | Verdict |
| - | ---- | ----- | ------------------------ | ------- |
| 01 | Heat-drink leg: "Drink water" offered and taken at a river (after the `--new-world` mode fix) | 11.4177 S 24.1901 W, about 11:36 | 2.4 m, in the pool, eyes under | Pass for the drink (14 sips, no death). Not head-out |
| 02 | `04-straw` flooding pit, after the tier-image and water-remesh cut | 04-straw copy, the lake's flooded pit | under water in the pit | Water and ground in place in the still |

Perf (`heat-lake` from `04-straw`, `system-times`, 235 s each, frames after 60 s):

| Build | frame p50 | p95 | p99 | max | main p95 |
| ----- | --------: | --: | --: | --: | -------: |
| before (`cc985610`) | 16.6 | 26.1 | 217.3 | 1477 | 18.3 |
| after (branch) | 16.7 | 23.5 | 159.6 | 1049 | 15.9 |

In both builds the p99 comes from stalls of 0.1 to 1.5 s in unrelated
systems. The plain `fast` build has them too (`08-cook-meat`: p99 194 ms, 294
frames over 50 ms). This is open.

Cold start with `GLCache` moved aside: READY at 27.8 s, 110 pipelines, no
`LATE_PIPELINE`.

Checkpoint 14 (`--showcase-from 14`): died holding breath, bag 0 fetched,
shots 15 and 16 passed, `SHOWCASE_END`.
