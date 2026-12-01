# Survival overnight pass 6 (2026-12-01)

Desktop (RTX 3070), `target/fast`, `claude/phase-2-1`, 1440x900 windowed,
`--no-audio --frame-graph --frame-log`. Capture worlds (copies of
`assets/checkpoints/survival/*` in `saves/`, and `--new-world on6-drink`), not
the owner's. Write-up: `openspec/changes/survival-mode/design.md`, "Overnight
pass 6".

| # | What | Where | Elevation / above ground | Verdict |
| - | ---- | ----- | ------------------------ | ------- |
| 01 | `heat-lake` drink, dry start: F offered from where it stood, sipping with the eyes above the water | `04-straw` copy, 11.4243 S 24.2087 W, 14:35 | 2.3 m, wading at the lake's edge | Pass: head out, 16 sips, body 38.86 -> 37.44 C |
| 02 | Flooding pit, frame 44 of the burst: the pickaxe on the pit's wall | `04-straw` copy, 11.419 S 24.195 W, under water | in the pit, eyes under | Before the break |
| 03 | Frame 45: the cell broken, its stone dropped in the hole | same | same | No void, no hanging water |
| 04 | Frame 46 | same | same | Same as 03 |
| 05 | Frame 150: water has flowed in, its top in place | same | same | Pass |
| 06 | Contact sheet, frames 37-72 of the burst | same | same | No one-frame gap |

Frames (after READY, frame log):

| Run | Length | p50 | p95 | p99 | max | > 50 ms |
| --- | -----: | --: | --: | --: | --: | ------: |
| `08-cook-meat`, pass 5 (other programs busy) | 110 s | | | 194 | | 294 |
| `08-cook-meat`, this pass (desktop quiet) | 110 s | 16.7 | 18.7 | 21.7 | 48 | 0 |
| `04-straw` `heat-lake` | 560 s | 16.7 | 18.8 | 21.2 | 491 | 4 |

The heat leg with `--new-world on6-drink` (`PBD_SURVIVAL_STATE=dry`): water 5
-> 0 and body 37.0 -> 39.1 C at 11.60 S 25.94 W; no river within reach there,
so the drink was played on `04-straw`.
