# Heat and cold build over time (survival run 13, 2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe`, `claude/phase-2-1`, 1440x900
windowed, `--frame-graph --no-audio`. Capture worlds made by the showcase
(memory only), not the owner's. The start state is set once by the
`PBD_SURVIVAL_STATE` instrument (`dry`: water 5; `cold-start`: food 10 and
wet), then left to the rules. Numbers from `SURVIVAL_FEEL` every 10 s.
The model is in `openspec/changes/survival-mode/design.md`, "Heat and cold
build over time"; run 13's findings under "Run 13".

| # | What | Where | Elevation / above ground | Numbers |
| - | ---- | ----- | ------------------------ | ------- |
| 01 | Dry in the desert, climbing | `desert` spawn, 24.14 S 3.76 W, day 100, 11:24 | 70.9 m / 1.6 m | feel 17.3 C, body 37.33, heat strain 1.19, water 0 |
| 02 | Hot: thermometer 38.4 C | same, 13:00 | same | feel 18.6 C, body 38.34, strain 2.94 |
| 03 | Exhaustion, just before the stroke | same, about 14:40 | same | feel 19.3 C, body 39.86, strain 5.00 (cap) |
| 04 | Heat stroke: passed out, HEAT STROKE warning | trunk start, 11.6 S 25.9 W, 13:50 | 4.9 m | feel 26.0 C, body 40.00 -> 39.94, strain 5.00 -> 1.51 |
| 05 | Cold on the tundra at night (in a tree at the spawn) | `tundra` spawn, 64.56 S 28.44 E, 23:00 | 57.9 m | feel 7.7 C, body 35.35, cold strain 3.10, food 4 |
| 06 | Hypothermia | same, 00:12 | same | feel 8.0 C, body 34.44, cold strain 4.04, food 0 |
| 07 | Died of the cold (and starving) before the bot's fire was placed | 64.68 S 28.03 E, 03:30 | 59.9 m | body 32.56 C |

Timings in play (120 s of play is a game hour):

- Desert, water 5 then 0 from 10:00: hot at about 13:00, exhaustion about
  14:30, heat stroke at about 14:40 (4.7 game hours, 9.3 min).
- Trunk start (feel 23-26 C) from 11:00: stroke at about 13:50 (2.8 h).
  Before the fix below, the body stayed at 39.8 C after the stroke and the
  player died of the exhaustion drain while out, before reaching water.
- Tundra night from 21:00, wet for the first minute, food 10 and still:
  cold (35.5) at 23:00, hypothermia (34.5) at 00:12 (3.2 h), dead at 03:30.

Fixed from this run: a heat stroke now takes the body straight down to
`pass_out.cool_to_c` (39 C), out of exhaustion's drain.
