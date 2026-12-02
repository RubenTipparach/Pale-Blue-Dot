# Survival validation pass 3 (2026-12-01/02): mechanics in play

Desktop (RTX 3070), `target/fast`, branch `claude/survival-validation`,
1440x900 windowed, `--no-audio --frame-graph --frame-log`. Capture worlds
(`saves/v3*`, `--new-world`), never the owner's. Shots 07-09 are
`--capture` stills (`PBD_SURVIVAL_STATE=cold|hot|full`). Write-up:
`openspec/changes/survival-mode/design.md`, "Validation pass 3". Mechanics
only; frame times noted, not worked on (p50 16.6-16.7 ms, p99 18-21 ms in
every run; nothing new for `docs/benchmarks/perf-backlog.md`).

| # | Shot | Where | Verdict |
| - | ---- | ----- | ------- |
| 01 | The broken stone shovel repaired at the workbench | 11.97 S 24.48 W, ~8 m | Pass |
| 02 | The still beside the fire, F with an empty bucket in hand: "Use still" and nothing drunk | 11.5 S 25.1 W (new world) | Before; fixed (any hand drinks) |
| 03 | The bedroll laid under the feet at a ledge (no ground a step ahead) | 12.23 S 24.57 W, 8.9 m | Pass after fix |
| 04 | After the night's sleep: water 3, body 39.2 C rising | 11.44 S 24.13 W, 8.9 m, 06:54 | Finding (punishing) |
| 05 | Tundra cold start on open ground (moved 48 m out of a crown); thermometer 36.0 C falling | 64.05 S 29.02 E, 57.6 m, 22:00 | Pass (fixed spawn, shown early) |
| 06 | Fire set down; warming | same, 23:41 | Pass |
| 07 | New HUD, cold: the body figure blue, 94.6 F falling, 55 F outside by the compass | capture, desert, 03:00 | For the owner |
| 08 | New HUD, hot: the figure red, 103.5 F rising, Heat stroke | capture, 13:00 | For the owner |
| 09 | Normal body: no figure; outside 67 F by the compass | capture, 12:00 | For the owner |
| 10 | Bot: walk to the still stuck with the pack open (fixed) | 12.26 S 24.54 W, 3.9 m | Before; fixed |

| Mechanic | Result | Numbers |
| -------- | ------ | ------- |
| Tool wear to break | Pass | stone shovel (60 uses, a harder block 2) broke inside 35 digs of shot 8; "SURVIVAL the Shovel broke"; broke again in a later run |
| Broken item to the pack / at the feet | Pass | "to the pack broken: [Tool(Shovel, Stone)]"; with a full pack "broken dropped at the feet" (drop 132) |
| Repair at the workbench | Pass | "repaired the Tool(Shovel, Stone) at the workbench" |
| Still: salt in, fire, fresh out | Pass | poured 4 salt; beside a lit fire 60 s a sip: 3 salt 1 fresh at +60 s, 2 fresh at +115 s, 3 fresh at +120 s |
| Still: drink | Fail, fixed | F with an empty bucket in hand did nothing (water stayed 92); now drinks with anything in hand (test) |
| Cold on dry tundra | Pass | wet, hungry, 22:00, feel 3-8 C: body 37.00 -> 35.41 C in 4 min, cold strain 3.05 |
| Warming at a campfire | Pass | feel 7.8 -> 16.3 C; body 35.07 -> 35.59 C in 2 min, strain 2.38 -> 0.00 |
| Warm food warms | Not run | covered by `warm-food` in Overnight pass 3 and its unit test |
| A night's sleep in play | Pass after 3 fixes | laid, F at 19:06: "SLEPT from 19.06 to 6.00 (10.9 h); water 53 -> 9, food 53 -> 23, body 37.04 -> 38.52 C"; mission done; path picker opened, eat-drink chosen |
| Bot: waiting is not stuck | Fixed (test) | `Wait`/`Hour` no longer fire the ground watch (under water they still do) |
| Bot: drink F with no sip | Fixed (test) | taps only while F would drink |
| 15 min of human-style play | Not done | the run's time went to the bot fixes; findings so far in the write-up |
