# Survival mode bot playtest, run 10 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe` (the `system-times` build for the perf sitting),
on `claude/phase-2-1`, 1440x900 windowed, shots downscaled to 1280 wide. `--no-audio
--frame-graph --frame-log`. Write-up: `openspec/changes/survival-mode/design.md`, "Run 10", and
design 11 (broken tools).

Every run started from a checkpoint in `assets/checkpoints/survival/` (copied to `saves/`) or a
world saved by an earlier run of this session.

## Checkpoint changed

| Folder | Showcase, `--showcase-from` | Before |
| --- | --- | --- |
| `landing-03-deep-shore` | `phase-4-survival-landing`, 3 | Walker moved (only `world.ron`'s position) to the bank at 28.04, -23.07, 9 m over water three layers deep, found by the `deep_shore_finder` test |

## Shots

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | The world where the pickaxe wore out (the owner's "too hard to dig by hand" pit), opened on this build: the broken stone pickaxe is in the pack with its cracked icon, the tool slot is the hand. Repro record `repro/2026-11-30-202500.txt` | 27.809 S, 22.778 W | 10.6 m / -20.4 m (in the bot's tunnel in the bank) | Pass |
| 02 | The F3 graph bottom right, clear of the missions panel ("Choose a path") | 28.04 S, 23.07 W | under water after the fall | Pass |

All in capture worlds copied from the checkpoints, not the owner's.

## Results

- **Soft landing: passed.** From the 9 m bank: 7.1 m into 2 layers hurt 0, 8.0 m into 2
  layers hurt 0, 11.3 m into 3 layers hurt 0 (the last on the final build, read as exactly
  3.00 m). The same 7.1 m into water read as 1 layer before the fix hurt 22.2. Dry: 3-3.9 m hurt
  0-0.4, 4 m 2.2, 5 m 9.5 (run 9: 7 m 22.2, 8 m 21.6-38.7). The dry step-off from a pillar on the
  bank did not fall in its 3 s and is still owed.
- **The pit.** The pickaxe broke ("SURVIVAL the Pickaxe broke", 18:44:18) while the bot dug a
  stair up through the bank's stone after the water fall; with it broken, the dig was bare
  hands, so "Too hard to dig by hand". A broken tool now leaves for the pack (shot 01).
- **Perf:** an edit 15.2-18.0 ms to 11.6-11.8 ms; a water tick's copy and contact 15-19 ms to
  6-7 ms, `tick_water` gone from the frames over 12 ms. See the design's "Run 10".
