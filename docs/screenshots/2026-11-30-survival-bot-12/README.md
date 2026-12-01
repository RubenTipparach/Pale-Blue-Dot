# Survival mode bot playtest, run 12 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe`, on `claude/phase-2-1`, 1440x900 windowed. Shots are
cut down to 1280 wide. Runs used `--no-audio --frame-graph --frame-log` and `PBD_FALL_TRACE=1`.
Write-up: `openspec/changes/survival-mode/design.md`, "Run 12".

Every run started from a copy of `assets/checkpoints/survival/landing-03-deep-shore` in `saves/`.
No checkpoint was changed. The falls used `phase-4-survival-landing` from shot 3. The broken
tool used a new showcase, `phase-4-survival-broken-drop`. Its setup was written into the copy's
edit log before launch, not by the bot: a pack line filled with goods (stone, bait, three roast
meats, fibre) and a wear line with the pickaxe two uses from breaking. Loose ground was left
out because the bot drops it to make room before it digs.

## Shots

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | After a dry step-off of 2.8 m (this pass's pillar was short), judged 2.8 m at 11.2 m/s, unhurt | about 28.04 S, 23.07 W | 6.9 m / on the ground | Pass |
| 02 | After the step-off from the bank into water 2 layers deep: 7.0 m, hurt 0 | about 28.04 S, 23.07 W | -1.1 m / under water | Pass |
| 03 | The pickaxe broke with the pack full. The broken pickaxe is dropped at the feet (log: `SURVIVAL pack full, broken dropped at the feet`, drop 31) and the hand is empty | about 28.04 S, 23.07 W | on the bank | Pass |
| 04 | Three roast meats eaten (STRIDE shows), and the broken stone pickaxe is pulled into the freed slot (hotbar 5). The save's line: `pick 31 0 ... gbroken-stone-pickaxe,1` | about 28.04 S, 23.07 W | on the bank | Pass |
| 05 | Repro record at the drop (`05-repro-at-the-drop.txt`, taken with `PBD_PRESS_REPRO=400` on a resume from the checkpoint after the break) | 28.05031 S, 23.05780 W | 7.61 m / -2.39 m (in the dug hole) | Record |

All shots are from capture worlds copied from the checkpoint, not the owner's world.

## Falls from `landing-03-deep-shore`

The bot's pillar and its step-off direction differ from pass to pass, so each pass falls a
different height.

| Pass | Fall | Drop (from the top) | Impact | Hurt |
| --- | --- | ---: | ---: | ---: |
| a | Off the pillar, dry | 4.0 m | 13.7 m/s | 2.2 |
| a | Off the bank into 2 layers | 15.2 m | 27.1 m/s | 0 |
| b | Off the pillar, dry | 8.9 m | 20.8 m/s | 33.0 |
| b | Off the bank into 3 layers | 10.2 m | 22.1 m/s | 0 |
| c | Off the pillar, dry (down to the beach) | 14.0 m | 26.2 m/s | 56.6 |
| j | Off the pillar, dry | 2.8 m | 11.2 m/s | 0 |
| j | Off the bank into 2 layers | 7.0 m | 18.3 m/s | 0 |
| before the fix | A jump from the pillar's top that drifted off its edge, apex 3.85 m over the landing | none logged | (13.4 m/s peak) | 0 |

Gravity here is about 25 m/s² (the trace's speed rises 0.42 m/s a frame), so the 3.5 m safe height
is 13.2 m/s.
