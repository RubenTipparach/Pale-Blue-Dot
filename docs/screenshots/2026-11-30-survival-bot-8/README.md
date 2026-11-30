# Survival mode bot playtest, run 8 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe` with `--features system-times`, on
`claude/phase-2-1`, 1440x900 windowed, shots downscaled to 1280 wide. `--no-audio --frame-graph
--frame-log`. Write-up: `openspec/changes/survival-mode/design.md`, "Run 8".

The intro (gather, axe, wood, bench, tools, fire) is no longer played to reach the survival
steps: `--intro-done` marks "Make a fire" and every mission above it done and gives the intro's
results (stone axe, shovel, pickaxe; a workbench and a campfire in the pack), and
`assets/showcase/phase-4-survival-from-fire.ron` starts at the path picker.

## Checkpoints (kept in the repository)

`assets/checkpoints/survival/<name>/` are the bot's `SHOWCASE_CHECKPOINT` worlds (about 2 MB
each), overwritten by newer passes. To resume, copy one to `saves/<name>` and run
`--showcase phase-4-survival-from-fire --world <name> --showcase-from <n>`:

| Folder | Resume with `--showcase-from` | Before |
| --- | ---: | --- |
| `after-intro-03-drink` | 3 | Drink water (picker chosen, bench and fire placed) |
| `07-hunt` | 7 | Hunt |
| `08-cook-meat` | 8 | Cook meat |
| `09-shelter` | 9 | Choose a path: Shelter and weather |
| `10-first-night` | 10 | The first night |
| `11-stars` | 11 | Stars at seven |
| `12-water-path` | 12 | Choose a path: In the water |
| `13-long-swim` | 13 | A long swim |

## Shots

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | Landing list from `13-long-swim`: the deep shore found, the pillar not built | 13.30 S, 23.83 W | 6.3 m / 4.3 m | Open |
| 02 | Resumed at `13-long-swim`, shot 14 (hold your breath) on land | 12.80 S, 24.92 W | 4.9 m / 0 | Open (bot) |

## Results

- **Cook meat passed** (from-fire run, shot 8): the bot walked to its campfire on level ground,
  opened it and cooked two roast meat; `mission done: cook-meat`. No hole was dug beside it.
- From-fire run: drink, path picks, spear, hunt, cook meat, first night, stars passed; the cactus
  straw (fibre pick-up loop) was skipped; the long swim stalled ("no nearer in 30 s after three
  turns, 340 m off"); hold your breath, resumed from `13-long-swim`, stood on land (the dive
  expects the swim to have left it in water).
- Soft landing: not judged. `DeepShore` finds a beach cell with water 3 m deep a cell out, but
  from a start the walk there stalled (run A) or ended on a 7 m bank (run B), and `Pillar(5)`
  started from a ledge it then fell off ("only -3.2 m up"). Landings logged on the way:
  dry ground 4.0 m hurt 2.3-12.3, 5.0 m hurt 9.5, 7.0 m hurt 22.2; 2.8-3.0 m hurt 0.
- Frame time: see the design's "Run 8" (no single system over 12 ms on the ~10 s frames).
