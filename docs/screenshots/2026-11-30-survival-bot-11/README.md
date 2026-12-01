# Survival mode bot playtest, run 11 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe` built with `--features system-times`, on
`claude/phase-2-1`, 1440x900 windowed. Shots are cut down to 1280 wide. Runs used `--no-audio
--frame-graph --frame-log`. Write-up: `openspec/changes/survival-mode/design.md`, "Run 11".

Every run started from a checkpoint in `assets/checkpoints/survival/`, copied to `saves/`:
`landing-02-blocks` (`--showcase-from 1`) for the dig sitting and `landing-03-deep-shore`
(`--showcase-from 3`) for the falls. No checkpoint was changed.

## Shots

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | After the dry step-off from the 8-block pillar: 8.7 m down in all, judged 5.0 m, hurt 20.3. The health bar is down | about 28.04 S, 23.07 W | 6.9 m / on the ground | Pass (the drop is judged on its first part only, see Results) |
| 02 | After the step-off from the bank into water 3 layers deep: 12.0 m down, judged 10.5 m, hurt 0. Health is full and the breath bubbles show | about 28.04 S, 23.07 W | -2.1 m / under water | Pass |

All shots are from capture worlds copied from checkpoints, not the owner's world.

## Results

- **Dry fall at the water falls' height: passed, with a note.** The pillar is 8.4 m and the
  walker steps off toward the lowest dry ground. It lands 5.0 m down (impact 17.9 m/s, hurt
  20.3), then goes 3.7 m further down the bank's slope. Into water from the bank: 10.5 m into
  3 layers hurts 0, and 14.3 m and 18.0 m into 2 layers hurt 0 (run 10: 7.1, 8.0 and 11.3 m,
  all 0). One pass that chose a different direction logged no landing for a 3.6 m drop, and
  that is still open.
- **Broken tool with a full pack:** dropped at the feet as a world drop you can pick up. Unit
  tested (`a_broken_tool_with_a_full_pack_drops_at_the_feet`) but not played in the game.
- **Perf:** a dug block's edit went from 14.3-16.2 ms to 6.8-9.4 ms. The server's decision went
  from 7.3-8.6 ms to under 0.1 ms. Before the change, every dig made `dig_and_place` go over
  12 ms (14.4-16.3 ms). After it, no dig did.
