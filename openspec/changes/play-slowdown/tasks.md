## 1. Instrument

- [x] 1.1 `system-times` cargo feature: each system's main-thread time and
  slowest call by span, entity, mesh, material and image counts, meshes
  modified a frame (`SYSTEM_TIMES`, `SYSTEM_WORST` every 30 s).
- [x] 1.2 `TICK_PARTS` at debug level: a water tick's copy, rule, save and
  contact.

## 2. Reproduce

- [x] 2.1 Standing in a copy of World 19 (6 min), a straight walk (5 min),
  the river walk (3 min), pours running by the cascade (4 x 3-4 min): none
  grows.
- [x] 2.2 The digging river walk (2 km from the cascade): two windows of
  main and render at 44-56 ms, every system slower, the background work
  stacked up.

## 3. Fix

- [x] 3.1 The river memos roll two generations instead of freezing at their
  cap; tests `a_full_memo_keeps_the_newest_values`,
  `a_key_in_both_generations_counts_once`.
- [x] 3.2 Background threads below normal priority: tried, no gain in the
  A/B, taken out.
- [x] 3.3 The A/B: the digging walk, release, interleaved: no slowdown in
  either build (89-91 fps before, 80-87 after, noise).
- [x] 3.4 The owner's session at release (11:07): a plain walk saturates the CPU; the fine set rebuilds back to back (7 to 25 s).

- [x] 3.5 Name the background jobs that fill the cores (pool task kind and time).
- [x] 3.6 The bot walks the owner's `PATH` at their pace on a clone of the forked save.
- [x] 3.7 Stream threads gone: every cue decoded into the bank, placed
  loops played from it; measured on the owner's path, before and after.
- [x] 3.8 The fine set's bands laid on the build's own thread count.
- [ ] 3.9 If the path is still slow at moderate CPU: memory and cache
  (owner's suspicion, 2026-11-28), the working set grew 0.6 to 1.45 GB.
- [ ] 3.10 One thread budget scaled to the cores (design, Next): every
  background job through it, a lint against stray threads, `OVERSUBSCRIBED`.

## 4. Not done here

- [ ] 4.1 A tick that moves water copies the whole fine set and re-uploads
  the whole tier (`cascade-perf`, "Next"): write only what changed.
- [ ] 4.2 ~7-10 ms a frame in Bevy's `allocate_and_free_meshes` (design, "who rewrites meshes"): the herd posed by joints, then the fish schools; measured on the owner's path. Was:, standing:
  ~17 meshes modified every frame (fish schools, critters, the herd).
- [ ] 4.3 The path bot plans its steps (owner, 2026-11-28: "avoid holes,
  perfect climbing, gather resources if it needs help climbing"): look
  ahead for drops and holes, pick a climbable line, build a step when a
  climb is too high. Today it steers to the next point, jumps, digs, and
  gives a point up after 20 s.
