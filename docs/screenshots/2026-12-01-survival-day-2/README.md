# Survival day pass 2 (2026-12-01): mechanics validation

Desktop (RTX 3070), `target/fast`, `claude/phase-2-1`, 1440x900 windowed,
`--no-audio --frame-graph --frame-log`. Capture worlds (copies of
`assets/checkpoints/survival/*` in `saves/`, or `--new-world`), not the
owner's. Write-up: `openspec/changes/survival-mode/design.md`, "Day pass 2".
Owner's scope: mechanics only; performance noted in
`docs/benchmarks/perf-backlog.md`, not fixed.

| # | What | Where | Verdict |
| - | ---- | ----- | ------- |
| 01 | "The first night" in normal time: waiting out the afternoon by the campfire, body 38.2 C and rising | 11.495 S 25.094 W, 2.9 m (checkpoint 10) | Before; then removed (owner) |
| 02 | Midnight by the campfire, water 0: "Heat stroke" on a 26 C evening | same | Before; fixed (a hearth warms to comfort only) |
| 03 | Empty hand: a hotbar of non-junk, the pack's junk dropped for 2 min | 11.415 S 24.229 W, 6.9 m | Before; fixed (last stack moved into the pack) |
| 04 | A night's sleep: F at the laid bedroll opened the campfire's kitchen | 12.077 S 24.471 W, 7.9 m | Before; fixed (Sleep before the stations) |
| 05 | The baked bedroll laid, the mission's first two objectives ticked | 12.081 S 25.093 W, 11.9 m | Pass |
| 06 | Drink shot: F tapped at a pool, no sip taken; retried, three sips | 11.403 S 24.401 W, 5.9 m | Bot flake, passed on retry |
| 07 | Cook meat: "walking to the campfire 3.2 m off" with the pack open | 12.977 S 25.002 W, 20.9 m | Before; fixed (walk shuts a panel) |
| 08 | Tundra night: spawned into water, body 34.8 C; the fire could not be set down | Tundra (spawn moved 3078 m), at sea level | Cold: pass; fire leg not reached |

Mechanics, in play (numbers from `SURVIVAL_FEEL`, `SURVIVAL_LANDING`, `SLEPT`):

| Mechanic | Result | Numbers |
| -------- | ------ | ------- |
| Thirst drain and refill | Pass | 78 to 0 in 17 min at feel 40 C (by the fire, before the fix); about 2 a minute at feel 26 C after; sips +10, +3.6, then +0.05 near full |
| Hunger drain | Pass | food 72 to 30 over about 35 min standing; 100 to 76 over a slept night |
| Heat (dry, hot) | Pass (bug fixed) | water 0 by a campfire: body 39.6 C, strain 1.5, "Heat stroke"; after the fix the fire adds nothing above 26 C |
| Cold (wet, hungry, night) | Pass (cooling); warming not reached | air 10 C wet, food 0: body 37.0 to 34.78 C, cold strain 3.47 in 9 min |
| Fall damage dry / water | Pass | ground 5.0 m at 15.4 m/s: 9.4; 4.0 m at 12.1 m/s: 0; water 3 layers from 5.3 m: 0; water 1 layer from 7.9 m: 10.4 (too shallow) |
| Breath and drowning | Pass | hold-breath shot: died under water, pack dropped as bag 0 |
| Death, dropped pack, recovery | Pass | "the pack dropped as bag 0", woke, "picked up bag 0" |
| Cactus straw | Pass | `straw` mission done in shot 4 |
| Stamina (spear throw, swim, climb) | Pass (in the trunk) | spear, hunt and long-swim missions done; no winded stall |
| Sleep in a bedroll (new) | Pass | 21.05 to 06.00 (8.9 h): water 100 to 63, food 100 to 76, body 37.00 to 37.05 C |
| A night's sleep mission (new) | Pass in parts | craft and lay counted in play; the sleep counted in tests (play: F hit the campfire, fixed) |
| Tool wear, break, repair; the still | Not run this pass | covered by `phase-4-survival-rest` / `broken-drop` in earlier passes and unit tests |
| Missions' rewards and next step | Pass | `SHOWCASE_DONE` lists every trunk and path mission played; coins 14 by the cook |

Full pass from `after-intro-03-drink`: shots 3-8 (first run), stalled in 8 on the open pack (07, fixed), resumed from `d2-full-ckpt-8` to `SHOWCASE_END`. Frame times, wall ms after 15 s, p50 / p95 / p99: shots 3-7 16.7 / 18.4-19.4 / 21.4-24.3; shot 8 16.7 / 18.5-18.9 / 21.5-23.0 (max 239-251); shots 9-14 16.5-16.7 / 18.1-19.2 / 20.3-23.2. The 0.3-2.6 s stalls of the first day pass did not come back.