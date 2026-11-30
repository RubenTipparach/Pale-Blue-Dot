# Survival mode bot playtest, run 9 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe` with `--features system-times`, on
`claude/phase-2-1`, 1440x900 windowed, shots downscaled to 1280 wide. `--no-audio --frame-graph
--frame-log`. Write-up: `openspec/changes/survival-mode/design.md`, "Run 9".

Every step was played from a checkpoint in `assets/checkpoints/survival/` (copied to `saves/`,
`--world <copy> --showcase-from <n>`); nothing before it was replayed.

## Checkpoints added (kept in the repository)

| Folder | Showcase, `--showcase-from` | Before |
| --- | --- | --- |
| `04-straw` | `phase-4-survival-from-fire`, 4 | A cactus straw (drink done; in the lake) |
| `05-hunting-path` | `phase-4-survival-from-fire`, 5 | Choose a path: Hunting |
| `14-hold-breath` | `phase-4-survival-from-fire`, 14 | Hold your breath (long swim done, in the sea) |
| `15-wake-and-fetch` | `phase-4-survival-from-fire`, 15 | Wake up and fetch the dropped pack |
| `landing-02-blocks` | `phase-4-survival-landing`, 2 | To a shore beside deep water (blocks in the pack) |
| `landing-03-deep-shore` | `phase-4-survival-landing`, 3 | A fall into deep water (standing on the shore) |

Every checkpoint now carries its `edits.v1.log`: a global `*.log` ignore had kept every
checkpoint's edits (the placed bench and fire, the dug ground) out of the repository.

## Shots

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | Straw crafted from fibre picked by hand, out of the lake first | 11.42 S, 24.24 W | 7.6 m / 2.6 m | Pass |
| 02 | The long swim from `13-long-swim`: off the bank, out toward deep water | 12.80 S, 24.91 W | 5.6 m / 3.6 m | Pass |
| 03 | The dive resumed on land (`13-long-swim`, shot 14): to the shore, 31 m out, then under | 12.26 S, 24.48 W | 2.7 m / 1.7 m | Pass (dive) |
| 04 | Hold your breath from `14-hold-breath`: let go 2.1 m under until it ran out | 12.28 S, 24.38 W | -1.4 m / -1.4 m | Pass |
| 05 | Woken, the bag picked up | 12.28 S, 24.38 W | -1.4 m / 0 | Pass |

All in the capture world copied from the checkpoints, not the owner's.

## Results

- **Passed:** a cactus straw (shot 4), the long swim (13, in 35 s), hold your breath (14, in
  43 s), wake up and fetch the pack (15). The dive from land walked to the shore and swam out
  31 m before it let go (shot 14 from `13-long-swim`; that save has no long swim, so the
  mission could not count there, the drowning did).
- **Soft landing: not passed.** From `landing-03-deep-shore` the pillar (or the bank) and the
  step off landed in water measured **1.55-1.83 m to the bed, 1 layer** (two needed): 10.1 m
  hurt 38.5, 5.0 m hurt 9.4. Before the fix every water landing read 0 layers (the depth was
  the water over the feet on the first wet frame). A shore whose water is 3.5 m deep by the
  height field at 3 and 5 m out was not found within 600 m of 12.40 S 22.55 W. Dry landings
  this run: 3 m hurt 0-3.2, 4 m 2.2, 5 m 9.5, 7 m 22.2, 8 m 21.6-38.7.
- **Perf (offers):** see the design's "Run 9": the three offers from 1.2-2.2 ms each to under
  0.08 ms; main-thread p50 13.2-15.2 ms to 8.2-8.7 ms on a coast walk.
