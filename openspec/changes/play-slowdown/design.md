## Findings (2026-11-28, the owner's desktop, RTX 3070)

The instrument (`--features system-times`, `fast` profile): each system's
main-thread time summed by its span, its slowest call, the entity, mesh,
material and image counts, and the meshes modified a frame, logged every
30 s as `SYSTEM_TIMES` and `SYSTEM_WORST`; and, at debug level,
`TICK_PARTS`, a water tick's parts.

### What it is not

| Run | Minutes | fps | Grows? |
| --- | ---: | ---: | --- |
| World 19 copy, standing where the owner quit | 6 | ~57 | nothing: memory 1.245 GB, flat |
| World 19 copy, 5 km straight walk (stalled at 815 m) | 5 | ~40 | nothing: ~920 meshes, ~11,250 entities, 1.29 GB |
| Fresh world, the river walk (`--walk-river right --at 19.25 -6.75`) | 3 | ~60 | main 13 to 15 ms |
| Fresh world, three pours running 4 min by the cascade, standing | 4 | ~70 | nothing |

- **Not a leak of entities, meshes, materials or images.** None of them grows
  on any run.
- **Not the time played.** Standing still it does not move.
- **Not flowing water alone.** Water that never settles (three pours, a
  tick a second, 2 to 13 cells moved a tick) runs at ~70 fps. A tick that
  moves water costs the main thread ~8 ms to copy the fine set
  (`run_ticks`' `(*fine.set).clone()`), ~5 ms to hand it to the contact
  tier and 3.5 ms to remesh the water, plus the render thread's whole-tier
  upload (`cascade-perf`, 8-11 ms): a hitch a second, not a slow frame.
- Two of the pour runs had main-thread freezes of 0.7-1.0 s, about two a
  second for 60-90 s; the two repeats with the slowest-call report had
  none, and nothing in the game's log lines up with them. The owner's
  other programs were running (Discord with its clip recorder, Steam,
  Chrome, another game). Not reproduced; not counted.

### What the owner's run had

From its frame log and log (`output/perf/play-20261128-0236.csv`,
`logs/play-release.err.log`):
- minutes 1-5, main 13-15 ms; 6-7, 18-19 ms; 8-10, 24-31 ms with the render
  thread 25-33 ms and the GPU 12 ms;
- the fine set's version rose about once a second from minute 9 (25, 66,
  84): water running where the owner dug by the river (`d82`, `d83` and
  `@wwater:flow` in the save's edits);
- the fine set's landings took 6 s until 08:44:33, then 10.7 s, then 16-18
  s each;
- at 08:42-08:44 the field corners re-read ~100 rows every frame
  (`SPENT 2-5 ms field corners`, 459-729 times a minute) and the town bakes
  swapped 247 times in one minute;
- the river cache was full (2,000,000 ground and 2,000,000 water tops), and
  12 % of lookups hit it: past its cap it keeps nothing new, so ground away
  from what was cached first is worked out again on every rebuild. The file
  carries the full cache to the next launch.

## Plan

1. The digging river walk (`--walk-distance 2000` from the cascade, which
   digs when it stalls on the bank, as a player does), 10 minutes, to
   reproduce what the owner's run had together: new ground landing every
   few seconds while water runs in what was dug.
2. Fix what that shows, measured on the same walk before and after.
3. Either way, the river cache stops freezing at its cap (below).

### The river cache evicts instead of freezing

`river_cache::Memo` keeps nothing past its cap (`river-cache` design 15).
Once the world's rivers near where the player first played have filled it,
every value elsewhere is a miss for the rest of the save's life, file
included. Each shard keeps two generations: a value is put in the young
one; when the young one reaches its share of the cap, the old one is
dropped and the young one becomes old. A read looks in the young, then the
old. Values are exact (a key's value is the call's own result), so which
are kept changes no number the game uses; only what is worked out again.

## Reproduced: the digging river walk (2026-11-28)

`--walk --at 23.2255 -3.012 --yaw 0 --pitch -10 --walk-distance 2000` (the
`cascade-walk` scenario, 2 km), `fast` with the instrument, a fresh world:

| Walk time | main p50 | render p50 | fps |
| --- | ---: | ---: | ---: |
| 60-130 s | 12.7-15.3 ms | 12-13 ms | ~55-60 |
| ~158 s | 43.7 ms | 45.7 ms | ~15 |
| ~190 s | 14.4 ms | 12.1 ms | ~59 |
| ~223 s | 52.2 ms | 56.0 ms | ~12 |
| ~254 s | 30.5 ms | 19.8 ms | ~24 |
| 286 s on | 12-15 ms | 6-7 ms | 45-75 |

Both threads slow together, as on the owner's run (main 30, render 32), and
every system with them (the physics step's slowest call 91-96 ms, the
fixed schedule's 154-184 ms): the threads are short of CPU, not doing more
work. The windows are when the game's own background work stacks up on the
desktop's 8 logical cores:
- the fine set's build: the pool's task and its 2 threads (`far-side-flight`
  already cut it from every core to a quarter, for this same starvation);
- the swamp fill, 7 times in 2 minutes, one every 5-15 s, each longer than
  the last (1.3 s to 4.6 s): it warms the swamp pools' memo, capped like
  the others at 1,000,000 (its fill is not logged, so whether it was full
  is not known);
- the river fills (0.6-1.7 s each);
- the bounce and lamp bakes on the async pool (37-107 ms each, every few
  seconds);
- the river cache's save; and the machine's own load (the owner's Discord
  clip recorder, Steam, Chrome).

The fine set's landings took 10-12 s in those windows, against 6-9 s
either side: the owner's 16-18 s, on a world whose cache had been full for
days, is the same starvation, longer.

## The A/B in release: no slowdown either way (2026-11-28)

The same digging walk, release, fresh worlds, interleaved, 380 s each
(`target/ab/before.exe`, the owner's build of 02:30; `after`, the memos
rolling over and the background threads below normal priority):

| Run | fps | wall p50 / p99 | main p50 | worst 30 s |
| --- | ---: | --- | ---: | ---: |
| before | 91.1 | 10.8 / 18.0 ms | 9.6 ms | 51.5 fps |
| after | 79.7 | 12.3 / 22.3 ms | 10.7 ms | 52.7 fps |
| before | 88.6 | 11.4 / 15.9 ms | 10.3 ms | 51.7 fps |
| after | 87.2 | 11.5 / 16.2 ms | 10.4 ms | 50.3 fps |

Neither build slows down. The windows of 44-56 ms above were the
instrumented `fast` build: Bevy's per-system spans cost every system, and
the report itself once held the main thread 3.5 s. **The owner's slowdown is
not reproduced**, and the two fixes show no gain:
- the background priority (a scheduling change with no measured benefit)
  is taken out again;
- the memos rolling over stays: past its cap the cache kept nothing new for
  the rest of the save's life, which is a fault whatever its cost; values
  are exact, so nothing seen or played changes.

## Still open

What differs between the owner's run and every bot run: World 19 itself
(its own seed, edits and full cache), 10 minutes of the owner's own play
(a raft, fishing, a town at night, digging by a river), and the owner's
other programs. Next: the instrument at release (`--release --features
system-times`; spans cost less there, measured against plain release) in
the owner's next session, so the system that grows is named on the run that
shows it.

## Reproduced by the owner: a plain walk (2026-11-28, 11:07)

World 19, release with `system-times`, sound on, the owner's settings,
`tools/perf/cpu_sampler.py` beside it. The owner "just walked a route":
from 27.542 18.745 west to 28.211 10.993 (`--at` degrees), about 1 km in
90 s (~11 m/s), no digging (two water ticks in the whole run).

| Window | fps | main p50 | render p50 | game CPU | machine CPU |
| --- | ---: | ---: | ---: | ---: | ---: |
| 30-60 s | 41 | 20 ms | 15 ms | 3-4 cores | 65-85 % |
| 120-150 s | 37 | 20 ms | 17 ms | ~5.8 cores | 99 % |
| 150-180 s | 20 | 20 ms | 19 ms | ~5.8 cores | 99-100 % |

- The fine set rebuilt back to back, each longer: 7.1, 9.3, 10.7, 11.0,
  11.2, 19.8, 18.0, 24.8 s, some re-anchored with the player 10-20 m off.
- The extra cores are short-lived background threads; the fine set's build
  is held to a quarter of the cores, so other work fills the rest. Which is
  not yet named.
- `allocate_and_free_meshes`, a flat 10 ms a frame (16-32 meshes changed).
- Not water, not digging. A walk at the owner's pace on the owner's world
  saturates the CPU; the bot's walks did not (slower, and fresh worlds).

Next: name the background jobs (a log of each pool task's kind and time),
and the bot walks the owner's `PATH` lines at their pace on a clone of
`output/save-forks/world-19-preplay-20261128`.

## Found: the sound's stream threads, which no bot run had (2026-11-28)

The bot replayed the owner's `PATH` on a clone of the forked World 19 with
sound on (every earlier bot run was `--no-audio`). Standing still on that
clone, each busy thread named and dated (`GetThreadDescription`, the
thread's birth against the log):

| Thread | CPU, sound on | CPU, `--no-audio` |
| --- | ---: | ---: |
| Bevy's compute pool, 4 threads | 34-39 % each | 36-43 % each |
| 4 unnamed, born with the first placed loops | 30-31 % each | gone |
| `cpal_wasapi_out` | 6 % | gone |
| render (unnamed, born with the window) | 20 % | 21 % |

The four are kira's streaming decoders: every streamed sound gets a thread
that sleeps 1 ms and looks again, for as long as it plays
(`kira decode_scheduler.rs:100`). The beds stopped streaming for this in
`main-perf-2026-11`; 13 placed loops still stream, the waterfalls among
them (`fall_light`, `fall_medium`, `fall_roar`, cap 4 each), fires, hulls,
rotors, thunder. A walk up a river passes fall after fall: up to a dozen
stream threads at once, on 8 cores, beside the fine set's build, Bevy's
pools and the render thread. That is the owner's slowdown on a river and
the bots' lack of one.

Also found: the fine set's bands are laid one thread per band (4), whatever
`background_threads()` allows (2), `planet_lod.rs` `generate_fine_live`.

### The cut

Every cue is decoded once into the bank at load (1.3 MB of OGG, ~20 MB
decoded), and a placed voice plays its decoded take: no stream threads, no
file opened on the main thread when a loop starts. Same files, same mix,
same loops (loop region, start offset and fade as before): nothing heard
changes. Then the band threads held to the build's thread count.
Measured on the owner's path before and after.

### Measured: the owner's path, before and after (2026-11-28)

Release with `system-times`, sound on, a fresh clone of the forked World 19
each run, the bot on the owner's `PATH` (`PBD_WALK_PATH`), interleaved;
whole runs past 30 s. `before` is the branch without the two cuts, `after`
with them, the bot the same in both.

| Run | fps | p50 / p99 | over 50 ms | machine CPU | game CPU | unnamed threads |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| after 5 | 50.6 | 19.1 / 33.0 ms | 31 | 55 % | 2.4 cores | 0.5 |
| after 7 | 50.4 | 18.9 / 36.0 ms | 19 | 58 % | 2.5 cores | 0.7 |
| before 6 | ~44 | | | 85 % | 4.6 cores | |
| before 8 | 42.7 | 21.4 / 55.1 ms | 54 | 94 % | 5.2 cores | 2.4 |

(Before 3, the earlier sitting's one before run that walked the path well:
28-36 fps, 41-94 frames over 50 ms each 30 s.) The cuts halve the game's
CPU and leave the machine near half idle. What is left at ~50 fps is the
main thread's own ~16-19 ms, 10 ms of it `allocate_and_free_meshes`
(4.2), and the instrument's spans. The bot still gives points up (it
walked 525-738 m of the owner's ~1 km; 4.3).

## Next: one thread budget, scaled to the cores (owner, 2026-11-28)

The owner: "the game should be scaling for cpu cores, knowing how many
cores are availible shouldve been trivial". The core count is read in
several places; nothing holds the game to it. Planned: one budget from the
core count that keeps the frame's threads (main, render, Bevy's compute
pool) and gives background work only the rest; every background job
(fine set, fills, bakes, the map, decoding) takes threads from it and waits
when there are none; no thread started outside it (a build-time lint, as
the locale lint); an `OVERSUBSCRIBED` log line when busy threads exceed
cores; perf runs with sound on, on the owner's world and route, and capped
to 4 cores for a laptop.

## Found: the owner's own settings were off in every monitored playtest

The owner: "fix audio sliders ... I tweaked them but the audio levels arent
changing", "I've asked this before and it isnt fixed". Two rules took any
`--frame-log` launch for a benchmark, and every playtest launched for the
owner to be watched carries `--frame-log`:
- `settings::for_launch(isolated)` read no file: the frame limit off, the
  rain shadow on, the default volumes, and nothing the owner changed kept;
- the mixer took the default volumes over the sliders (`default_volumes`).

Measured (the final mix as written by `--audio-wav`, standing 60 s on the
World 19 clone, `PBD_AUDIO_KEEP_FOCUS=1` so a click elsewhere does not
mute it): effects, ambience, music and menus at 100 and at 20 read
-22.5 and -22.4 dB before, and -22.3 and -22.5 dB with only the mixer's
bypass removed; the log says `file=none`.

The fix: the mixer always plays the sliders (owner: "default_volume should
be setting the sliders, not bypassing them"); and a launch is isolated only
when it is a capture or a scripted benchmark (a tour or route, a measuring
walk, stroll, stand, coast or river walk), never a played game that is only
being logged.

## Found: who rewrites meshes every frame (4.2)

`MESH_CHANGERS` (`system-times`): each modified mesh asset named by its
entity's own component (past the lighting markers, up to the grandparent),
on the owner's path, per frame:

| Owner | Meshes modified a frame |
| --- | ---: |
| Herd and wild animals (`husbandry::draw`: `rig::build` then `builder.write(mesh)`) | 5-16 |
| Fish schools (`fish::draw::SchoolMesh`) | 2-9 |
| The hand's shading (`held::HandShading`) | 1.1-2.8 |
| The near shower (`weather::Shower`) | 0.3-1.0 |

Each rewrite is a free and a new allocation in Bevy's mesh allocator
(`allocate_and_free_meshes`, ~10 ms of the main thread a frame) and an
upload.

### The cut: animals posed by bones, not rebuilt

An animal is rigid boxes (`forms::bx`: a centre, three axes, a colour). Its
mesh is built once: a unit box per `bx` call, its vertices weighted wholly to
that box's joint, coloured as now. Each frame the same `forms` code runs and
records each box's centre and axes as its joint's transform; the mesh is not
touched. A new mesh only when the box count changes (a growth stage, a
saddle). Same boxes, same places, same colours, same flat normals (each
face's normal is along one of the box's own axes, which a joint's scale
keeps parallel). Then the fish schools the same way. Measured on the owner's
path before and after: meshes modified a frame, `allocate_and_free_meshes`,
main thread, fps.

### Measured: the herd posed by joints (2026-11-28)

The owner's path, release with `system-times`, interleaved, sound on
(`after-fix` = before this cut, `herd-after` = 9645231b):

| Run | meshes modified a frame | fps | p50 / p99 | main p50 | `allocate_and_free_meshes` |
| --- | ---: | ---: | --- | ---: | ---: |
| herd-after 1 | 16.7 | 60.3 | 15.7 / 25.0 ms | 13.8 ms | 5.95 ms |
| before 2 | 29.7 | 59.6 | 15.8 / 25.3 ms | 14.0 ms | 5.72 ms |
| herd-after 3 | 17.0 | 62.3 | 15.4 / 24.4 ms | 13.5 ms | 5.80 ms |
| before 4 | 29.9 | 57.4 | 16.3 / 27.3 ms | 14.4 ms | 6.47 ms |

About 13 fewer mesh rewrites a frame, ~0.5 ms of main thread and ~2 fps.
The allocator's ~6 ms did not move: it is not the rewrites. Next: count the
meshes added and removed a frame and what adds them.

Meshes added and removed a frame on the same path: 0.2-0.4 and 0.2-0.5.
Neither rewrites nor churn explain `allocate_and_free_meshes`' ~6 ms; next
is a look inside it (Tracy, or Bevy's own spans within the system).

Tracy 0.14 (`--features tracy`, `tracy-capture` 45 s on the owner's path,
release): `allocate_and_free_meshes` mean 4.5 ms a frame, max 37 ms, with no
spans inside it. Bevy's allocator only frees and reallocates the meshes that
changed (`bevy_render` `mesh/allocator.rs:371`), so the cost is the size of
what changes: a mesh over the large threshold (256 KiB) gets a buffer of its
own, made and dropped on every change. The fish schools, every fish in one
mesh rewritten each frame, are the likely large one; their bake
(`baked-models` design 4, item 1) is measured against this.

### Measured: the fish schools drawn from baked bodies (2026-11-28)

The owner's path, release with `system-times`, interleaved (`fish-before` =
the herd cut, `fish-after` = 95a15a84):

| Run | meshes modified a frame | `allocate_and_free_meshes` | fps | p50 / p99 | main p50 |
| --- | ---: | ---: | ---: | --- | ---: |
| after 1 | 6.2 | 0.14 ms | 78.5 | 12.6 / 17.6 ms | 11.7 ms |
| before 2 | 17.2 | 6.04 ms | 65.1 | 14.8 / 23.2 ms | 13.0 ms |
| after 3 | 6.1 | 0.14 ms | 77.4 | 12.9 / 17.8 ms | 11.9 ms |
| before 4 | 14.2 | 5.36 ms | 60.3 | 16.2 / 25.1 ms | 14.5 ms |

The allocator was the schools' large per-frame mesh: ~6 ms to 0.14 ms. The
path's p99 is now inside 16.7 ms plus a frame; no `LATE_PIPELINE`. The look
check on screen (design 7 of `baked-models`) is still owed.
