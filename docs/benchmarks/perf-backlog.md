# Performance backlog

Issues seen during mechanics play and noted for the next performance run
(owner, 2026-12-01: "performance work IS TO BE NOTED ... AND saved for
PERFORMANCE RUN"). One entry per issue. The performance run works through
them; an entry leaves this file when its fix is measured and pushed.

Desktop (RTX 3070), `target/fast`, 1440x900 windowed, `--no-audio
--frame-graph --frame-log` unless stated. Checkpoints are
`assets/checkpoints/survival/*`, copied to `saves/<name>` and resumed with
`--world <name> --showcase phase-4-survival-from-fire --showcase-from <n>`.

## 1. Stalls of 0.3-2.6 s in shots 3-5 (final pass only)

- Date: 2026-12-01 (Day pass, final pass).
- Scene: `after-intro-03-drink`, `--showcase-from 3`, shots 3 Drink,
  4 Straw, 5 Hunting path.
- Numbers (wall ms after the first 15 s), p50 / p95 / p99: shot 3
  16.7 / 23.5 / 154.1; shot 4 16.7 / 120.8 / 415.0; shot 5 16.7 / 24.2 /
  299.1. Max frames 0.3-2.6 s. Pass 1 on the same ground: p99 21-23 ms.
- Suspected: outside the game (desktop load at the time, Windows Defender
  scanning new save/checkpoint files), or the showcase's checkpoint copy
  after each passed shot (`showcase.rs` `checkpoint`, a ~2 MB world folder
  copied synchronously on the main thread).
- Reproduce: rerun shots 3-5 three times with the `system-times` build
  (`--features system-times`) and `PBD_SLOW_US=50000`; list running
  processes before each; time the checkpoint copy.

## 2. Bot route planning, about 15 ms a plan

- Date: 2026-12-01 (Day pass).
- Scene: shots 7 Hunt and 8 Cook meat (checkpoints `07-hunt`,
  `08-cook-meat`).
- Numbers: shot 7 p99 27.0 ms (23.9 without `bot_ms`); shot 8 p99 23.3 ms
  (22.5 without). `PLAN_TIME` log lines.
- Cause: `showcase/path.rs` `plan` runs in one frame up to its
  `MAX_PLAN_MS` cap (15 ms). Bot-only, but it is in every measurement.
- Fix idea: run the A* over several frames with a per-frame budget (keep
  the search state), or on the async pool from a snapshot.
- Reproduce: `--showcase-from 7`, read `bot_ms` and `PLAN_TIME`.

## 3. Shot 6 (spear, digging) p99 25-27 ms

- Date: 2026-12-01 (Day pass).
- Scene: checkpoint `05-hunting-path` then shot 6, or `--showcase-from 6`
  from a pass's `-ckpt-6`.
- Numbers: p50 16.6-16.7, p95 19.7-19.8, p99 26.0-27.6 (27.5 without bot).
- Suspected: digging's per-edit path (repack, relight, contact) and the
  remesh; `system-times` showed no single owner.
- Reproduce: `PBD_EDIT_COST=1` for the per-step edit cost lines.

## 4. Flooding pit: one water tick a second, 25-36 ms frames

- Date: 2026-12-01 (overnight 3).
- Scene: shot 4 Straw when a dig opens a pit below the water line
  (about 40 s of flooding).
- Numbers: each tick's frame 25-36 ms; main thread `pack_fine_gpu` 5-7 ms
  (cut a little: tier image skips shared levels), `tick_water` 4-5 ms
  (the set's clone ~2 ms, the contact ~3 ms; not yet cut), `rebuild_water`
  4-8 ms.
- Fix idea: avoid the set clone and the contact rebuild per tick; move the
  tier image delta and the water remesh off the main thread.
- Reproduce: `system-times` with `PBD_SLOW_US=1500`, `--showcase-from 4`.

## 5. Tundra at night, in water: p99 55-167 ms, frames to 1 s

- Date: 2026-12-01 (Day pass 2), nothing else heavy running (Chrome,
  Discord, Steam idle; no cargo).
- Scene: `phase-4-survival-cold-night`, `--new-world <name> --intro-done`,
  `PBD_SURVIVAL_STATE=cold-start`; the tundra spawn landed in water at
  night (about 10 C air, wet, rain).
- Numbers (wall ms after 15 s): shot 2 p50 16.7 / p95 18.5 / p99 54.9 /
  max 515; shot 3 p50 16.7 / p95 22.1 / p99 167.2 / max 987. The F3 graph
  read p99 70 ms in the shot.
- Suspected: not known; the walker under water at a shore (the water's
  remesh and the contact tier, as in item 4) or the bot's unstick digging
  up through a roof every 45 s (`UNSTICK roof`). Not split by system yet.
- Reproduce: as above with the `system-times` build and
  `PBD_SLOW_US=50000`.

## 6. Shot 8 (Cook meat) single frames of 240-250 ms

- Date: 2026-12-01 (Day pass 2 full pass), quiet desktop.
- Scene: `phase-4-survival-from-fire --showcase-from 8` (and from 3).
- Numbers: p50 16.7, p95 18.5-18.9, p99 21.5-23.0, max 239-251 ms; the
  bot's route planning still `PLAN_TIME 15.1 ms` (item 2) through it.
- Suspected: the walk back to a fire 126-138 m off (a new fire built:
  craft, place) and its legs' plans; one long frame per new fire.
- Reproduce: `--showcase-from 8`, read `bot_ms` and `SYSTEM_SLOW`.

Day pass 2 full pass for reference (quiet desktop, wall ms after 15 s):
shots 3-7 p99 21.4-24.3 (the 0.3-2.6 s stalls of item 1 did not come
back); shots 9-14 p99 20.3-23.2.
