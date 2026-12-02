# Survival validation pass 4 (2026-12-02): mechanics in play

Desktop (RTX 3070), `target/fast`, branch `claude/survival-validation`,
1440x900 windowed, `--no-audio --frame-graph --frame-log`. Capture worlds
(`--new-world v4*`), never the owner's. Write-up:
`openspec/changes/survival-mode/design.md`, "Validation pass 4". Mechanics
only; p50 16.6-16.7 ms, p99 18.8-23.0 ms in every run (nothing new for
`docs/benchmarks/perf-backlog.md`).

| # | Shot | Where | Verdict |
| - | ---- | ----- | ------- |
| 01 | Morning after the sleep: no thermometer (body 37.0 C), water ~42 | 11.51 S 25.10 W, 06:00 | Pass (fixed) |
| 02 | Still drunk with a shovel in hand, water 92 -> 100 | 11.51 S 25.10 W, ~10:30 | Pass |
| 03 | Tundra, wet and starving: body 95.4 F falling | 64.56 S 28.44 E, 21:00+ | Before the meal |
| 04 | Two roast meat: "Warmer", 97.2 F rising | same | Pass |
| 05 | "HYPOTHERMIA" above the hotbar, body 92.7 F, compass 46 F | same, ~8 min | Pass |
| 06 | `fahrenheit: false`: compass 26 C, body 34.8 C | 11.51 S 25.10 W | Pass |

| Mechanic | Result | Numbers |
| -------- | ------ | ------- |
| Sleep at the resting rate | Pass (fixed) | before (pass 3, 10.9 h): water 53 -> 9, food 53 -> 23, body 37.04 -> 38.52 C. After (8.9 h, 21:05 -> 06:00): water 53 -> 42, food 53 -> 41, body 37.00 -> 37.00 C. Test: pass 3's 10.9 h night water >= 35, body +/-0.5 C |
| Heat stroke only at 90 F + low water (owner) | Fixed (tests) | was: strain from feel 14 C when water < 30 (a thirsty player heated at 67 F). Now from 32.2 C. 67 F/0, 89 F/0, 95 F/50: no strain; 95 F/10: stroke within 30 min. Generated desert day (feel 19.3 C) dry 8 h: no stroke. Hottest feel logged this pass 26.0 C |
| Still drink, anything in hand | Pass | shovel in hand: "drink Still: +8.5", 3 fresh after 120 s by the fire |
| Hypothermia warning | Pass | feel 7.8 C wet, food 0: 37.0 -> 35.4 C (4 min) -> 33.6 C (8 min), warning shown; died of cold at 12 min standing on |
| F / C setting | Pass (file) | settings v14 `fahrenheit: false`: every readout in C; the menu click not played (no bot act) |
| Warm food on dry tundra | Pass | 35.26 C, strain 3.21 -> 36.21 C, strain 0.01 |
| Bot stall along a 2-block bank | Fixed (test) | progress = distance closed or height gained (`ground_gain`); not re-played |
| 15 min human-style play | Not done | two feel items noted in the write-up |
