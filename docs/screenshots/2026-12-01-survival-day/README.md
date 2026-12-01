# Survival day pass (2026-12-01)

Desktop (RTX 3070), `target/fast`, `claude/phase-2-1`, 1440x900 windowed,
`--no-audio --frame-graph --frame-log`. Capture worlds (copies of
`assets/checkpoints/survival/*` in `saves/`), not the owner's. Write-up:
`openspec/changes/survival-mode/design.md`, "Day pass". "Before" shots are
repro-key captures of a stall, taken before its fix.

| # | What | Where | Verdict |
| - | ---- | ----- | ------- |
| 01 | Following W1 back to the fire with the pack left open: the walk's keys went nowhere | 12.528 S 24.517 W, 4.9 m | Before; fixed (pack shut first) |
| 02 | The revive's walk to a bag 235 m off, through shallow water | 11.85 S 23.99 W | Before; fixed (60 m legs) |
| 03 | Woken 2 m from the bag on a shallow bed, every key let go for minutes | 10.165 S 24.187 W, -1.1 m | Before; fixed (on in as it sinks) |
| 05 | A drink in a river's gorge built out of as a "pit" before its third sip | 11.454 S 24.198 W, 7.6 m / 0.6 m | Before; fixed (water is no pit) |
| 06 | A swamp pool a metre off, the drink looking at a river 40 m on | 11.427 S 24.402 W, 6.6 m / 1.6 m | Before; fixed (water by the feet) |
| 07 | "Why is bot spinning back and forth": the follow's first step replanned every 2 s, the fire 99 m off | 12.516 S 24.557 W | Before; fixed (gives up for a fire here after 30 s) |
| 08 | In a river with a block in hand: F offers no drink | 11.424 S 24.209 W, 2.6 m / -3.4 m | Before; fixed (empty hand first) |

Runs:
- Waypoint return (`phase-4-survival-waypoint --showcase-from 8`): fire marked from the map 145 m off, followed back twice, both roasts cooked. Pass.
- Full pass 1 (`--showcase-from 3`, after the drink fixes): shot 3 to `SHOWCASE_END` in one go, no stall.
- Full pass 2: stalls in shots 8 and 14 (07, 01, 02, 03 above), each fixed and resumed from its checkpoint to the end.
- Final pass: shot 3 to `SHOWCASE_END` in one go, no stall, after the last two fixes (junk drop retried, 08). Checkpoints 04-15 refreshed from it.

Frame times, wall ms after the first 15 s (bot's own `bot_ms` taken out in the last column):

| Shot | pass 1 p50 / p95 / p99 | final p50 / p95 / p99 | final p99, no bot |
| ---- | ---------------------- | --------------------- | ----------------: |
| 3 Drink | 16.7 / 18.9 / 22.3 | 16.7 / 23.5 / 154.1 | 138.4 |
| 4 Straw | 16.8 / 18.8 / 22.7 | 16.7 / 120.8 / 415.0 | 389.2 |
| 5 Hunting path | 16.6 / 18.3 / 21.3 | 16.7 / 24.2 / 299.1 | 218.4 |
| 6 Spear | 16.7 / 19.7 / 26.0 | 16.6 / 19.8 / 27.6 | 27.5 |
| 7 Hunt | 16.7 / 19.6 / 25.9 | 16.7 / 19.5 / 27.0 | 23.9 |
| 8 Cook meat | 16.7 / 19.6 / 27.0 | 16.7 / 19.0 / 23.3 | 22.5 |
| 9 Shelter path | 16.6 / 19.5 / 22.2 | 16.6 / 19.2 / 20.8 | 20.7 |
| 10 First night | 16.7 / 19.3 / 21.9 | 16.7 / 18.7 / 21.7 | 21.3 |
| 11 Stars | 16.7 / 19.3 / 23.0 | 16.6 / 20.3 / 33.9 | 33.8 |
| 12 Water path | 16.7 / 19.2 / 21.7 | 16.6 / 18.7 / 20.9 | 20.0 |
| 13 Long swim | 16.7 / 18.6 / 21.7 | 16.7 / 19.3 / 25.7 | 25.0 |
| 14 Hold breath | 16.7 / 18.9 / 21.3 | 16.7 / 19.1 / 21.9 | 21.7 |
| 15 Fetch pack | 16.7 / 19.3 / 20.7 | 16.6 / 18.7 / 21.4 | 20.7 |

The final pass's shots 3-5 carry stalls of 0.3-2.6 s that pass 1 did not
have on the same ground (the open desktop stalls of passes 5 and 6). Over
25 ms otherwise: shots 6-8, where the bot's route planning (about 15 ms a
plan) is most of the tail; shot 6 keeps 25-27 ms without it (digging's
remesh, no single system in `system-times`). No same-picture cut found.
