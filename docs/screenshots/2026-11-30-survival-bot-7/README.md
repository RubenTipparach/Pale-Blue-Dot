# Survival mode bot playtest, run 7 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe` built with `--features system-times` (the UI change
probe and per-system times), on `claude/phase-2-1`, 1440x900 windowed, shots downscaled to 1280
wide. `--no-audio --frame-graph --frame-log`. The trunk `phase-4-survival` was played on world
`bot7` from shot 1, then resumed from `bot7-ckpt-15` (cook meat) six times as the bot was fixed;
`perf-picker-swim` was played on `bot7-ckpt-9` before and after the picker fix; the landing list
`phase-4-survival-landing` on a copy of `bot7-ckpt-9`. Elevation is metres above sea level from the
game's `PATH` log. Write-up: `openspec/changes/survival-mode/design.md`, "Run 7".

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | Gather by hand | 11.51 S, 25.10 W | ~3 m / 0 | OK |
| 02 | Pack open | 11.5 S, 25.1 W | ~3 m / 0 | OK |
| 03 | Stone tools at the bench | 12.00 S, 24.48 W | ~10 m / 0 | OK |
| 04 | Path picker: Eat and drink | 11.77 S, 24.59 W | ~14 m / 0 | OK |
| 05 | Drink at water | 11.44 S, 24.17 W | ~5 m / 0 | OK |
| 06 | Path picker: Hunting | 12.4 S, 24.8 W | ~12 m / 0 | OK |
| 07 | Hunt | 12.8 S, 25.1 W | ~3 m / 0 | OK |
| 08-10 | Cook meat: the bot in holes beside its campfire, resumed runs | 12.6-12.7 S, 25.07-25.10 W | 6-9 m / -1 to -4 m (dug) | Open (bot) |
| 11 | Cook meat: hunting from a ravine (run 1, before `hunt_climbs`) | 12.83 S, 25.09 W | 2.9 m / in a ravine | Fixed in the bot |
| 12 | Path picker: Shelter and weather | 12.6 S, 25.08 W | ~9 m / 0 | OK |
| 13-14 | First night, stars | 12.6 S, 25.08 W | ~9 m / 0 | OK |
| 15 | Path picker: In the water | 12.6 S, 25.08 W | ~9 m / 0 | OK |
| 16 | Hold your breath | 9.49 S, 22.05 W | -3 m / under water | OK |
| 17-18 | Wake up, fetch the dropped pack | 9.14 S, 22.07 W | ~0.7 m / 0 | OK (fall on waking, fixed) |
| 19 | Landing: on top of a 5-block pillar | 10.87 S, 25.30 W | ~6 m / 5 m | Pillar OK |
| 20 | Landing: after the leap, in the shallows | 10.56 S, 25.70 W | 0.6 m / 0 | Not judged (see below) |

Perf files: `perf/frames-perf-before.csv`, `perf/frames-perf-after.csv` (`--frame-log`, shot 1
standing, 2 picker up, 3 swim).

## Perf: the path picker (before and after, same sitting)

| Picker up | Before | After |
| --- | ---: | ---: |
| Frame p50 / p99 | 31.9 / 38.7 ms | 16.5 / 22.4 ms |
| Main thread p50 / p99 | 23.8 / 29.6 ms | 13.8 / 19.2 ms |
| `measure_text_system` | 5.1-5.4 ms | < 0.1 ms |
| `text_system` | 1.5 ms | < 0.1 ms |
| `ui_layout_system` | 4.0-4.2 ms | 2.3-2.5 ms |
| Texts changed a frame (`UI_CHANGES`) | ~330 (card titles, subs, objectives, details) | 0 |
| Slot icons changed a frame | 124 | 0 |

Standing in play and the swim: p50 16.6-17.1 ms both (vsync), swim p99 23.7 -> 21.4 ms, max
36.7 -> 31.8 ms. Run 6's 58 ms swim spike did not recur. Main-thread frames of 25-28 ms every 10 s
in play are left open: no single system over 8 ms in `SYSTEM_WORST`.

## Fixed

- Path picker 9-12 ms: `mission_tree::set_text` marked every card's text changed each frame;
  slot and well icons and survival HUD fills were written every frame. All write only on a change.
- Bot: a missed station aim tries another point, backs off, climbs out (`station_retry`); a hunt
  below its quarry builds up first (`hunt_climbs`); the climb takes dry grass and sand, brings a
  block down from the pack, shuts the pack and puts the tool away, and digs straight up at an
  overhang ("No room above"); a far campfire's stones are picked up before any are dug.
- A fall was judged across a move by the game: woken at a spawn whose ground had not loaded, the
  walker was lifted out and took `SURVIVAL hit Fall for 22.1` (`fall::moved_not_fell`).
- The desert's 13 C (runs 5 and 6) was the shot list's day: Earth's 355 and 172 are this 100-day
  year's winter. `phase-4-survival-heat` now plays day 100.

## Desert air at midsummer (item 4, measured again)

`phase-4-survival-heat` on day 100 (midsummer at 24 S), the `desert` spawn (24.12 S 2.96 W,
65.6 m, 1.6 m above ground), 13:30 on: air 14.2-14.6 C, sun 818-825 W/m2 (733 on day 355),
humidity 0.20-0.21, feel 19.1-19.5 C, body 37.00 C for two minutes. The sun is the summer's, the
air barely moves: the desert is a cool place in the atmosphere as it stands (its start
`28 - 39 sin^2(lat)` is 21.6 C there, and desert ground reflects 1.4 times the land's light).
Nothing found wrong in the season, the hemisphere or the hour; the climate is as designed, so heat
stays out of reach and the question stays with the owner (run 6's open item).

## Jumps (item 5)

No `SURVIVAL hit Fall` on ordinary jumps or small steps in the trunk run (shots 1-15: three hits,
each a walk off a 2-5 m ledge; shots 15-22: falls off cliffs in the hunt and the waking fall above).

## Not done

- Cook meat (shot 15) did not finish: across six resumes in the same world the bot dug itself into
  holes beside two campfires; the last aim landed on the block under the fire's ground (the bot
  had dug it out). The shot was skipped; shots 16-22 then passed to the end.
- Soft landing: `Pillar(n)` and `Leap` acts and `SURVIVAL_LANDING` log added; the pillar works
  (shot 19), but the leap landed in shallows after the bot's own rescue moved it, so no landing
  was judged. Unit-tested only (`fall::tests::a_fall_into_deep_water_does_not_hurt`).
