## 1. Mockup

- [x] 1.1 (Published 2026-11-30: https://claude.ai/artifact/UDFpDUV2D7wBzmwuWx8nCy, on the tracker; approved for the game 2026-12-01: "too scale system looks great, lets get this cutscene in the game!".) M41, `docs/mockups/intro-cutscene.html`: the new trunk nodes, the
  cutscene's nine shots with Play, and the branch picker; lit at night;
  descriptive text in its info modal; on the tracker. Verify: the owner
  approves it.

- [x] 1.2 M41 version 6: the beam into first person, the cabin, the one-take
  departure through the planet's LOD and out of the system, and the three
  planet kits (dead, city with its new blocks and three tiers, green) as
  tabs; `tools/art/city_blocks_art.py` for the new textures. Verify: the
  owner approves it.

- [x] 1.3 M41 version 7: the departure and the three worlds as one take
  (design 10): fly-bys of the home system's moon, frozen world, gas giant
  and its moons; the saucer down to each world's surface, along it and up;
  floating origin and scaled space; each world's kit and sphere handing over
  by height, fading in time. Verify: the owner approves it.

- [x] 1.4 M41 version 8: the slow climb and most of an orbit of the home
  planet before the fly-bys (design 10, the route). Verify: the owner
  approves it.

- [x] 1.5 M41 version 8 also: the question with the dish from the ceiling,
  facing the aliens (design 11); the vortex of technology by era, from the
  other mockups' models (design 12). Verify: the owner approves it.

- [x] 1.6 M41 version 9: no camera flips between the stars; fly-bys framed
  on the body, both of the giant's moons; the home orbit cut to a quarter
  (design 10). Verify: the owner approves it.

- [x] 1.7 M41 version 10: the detailed saucer with its lit belly opening,
  the abduction up into it, the gradual lift-off and the saucer's up, the
  scrub fix and no body in first person (design 13); Sequoia visited with
  its grove kit (design 14). Verify: the owner approves it.

- [x] 1.8 M41 version 14: the aliens' dialog with Tom Lander's talk
  warble and moving mouths (design 16), the pee break (17), photographs
  (18), portholes on the dome (19), sound effects (20) and music (21).
  Verify: the owner approves it.

- [x] 1.9 M41 version 15: the fixes of design 22 (the flash cones, the
  props' turning parts at their pivots, the dialogue's holds and timing, the
  low-flight lines, the aliens in the dish shot). Verify: the owner approves.

- [x] 1.10 M41 version 24: the home system is Aubade as M1 draws it, every
  planet and moon on its orbit with M1's maps; the voyage flies past Chloe
  (in Glaucus's place) and its five moons, then Frostbite and Hoar ("change
  ice planet to frostbite"). Verify: the owner approves M1 version 4 and M41
  version 24 (owner, 2026-12-01: "show me the updated star system mockup ...
  I will review and approve it so we can build this cutscene in game engine").

## 2. The game (after approval)

- [ ] 2.1 The bedroll block and recipe, and the one mission A night's sleep (make, place, sleep);
  the branches need Sleep; a saved world keeps its open branches. Verify:
  core tests on the mission chain with an old world's record.
- [ ] 2.2 Sleeping runs the clock to night. Verify: an app test.
- [ ] 2.3 The cutscene as a scripted scene, played once per world, skippable.
  (2026-12-01, step 2b: in the engine the world's first bedroll sleep starts it instead of the
  clock jump; when it ends or is skipped the clock moves on by the night (06:00) and the sleep is
  counted for the missions as before; `intro.played` in the world's directory keeps it to once
  per world (an old world has none and plays it on its next sleep; save test
  `the_intro_plays_once_per_world_and_an_old_world_has_not_seen_it`); later sleeps are as
  before; `--cutscene-done` marks it played (`--intro-done` was already the starter trunk's).
  Not yet played through by a bot: the sleep was checked in code and by the save test only.
  2026-12-01, step 5: played through end to end in a capture: a fresh world at A night's sleep
  (`--at-sleep`, a test start: Make a fire done and nothing after), a bedroll laid
  (`PBD_LAY_BEDROLL`, now counted as made and laid as the game's own would be), F at the bedroll:
  `SLEEP at 22.00 plays the intro`, the whole cutscene (268.4 s), `mission done: night-sleep`, the
  path picker offered on the Missions screen with the hint under it
  (`docs/screenshots/intro-engine/step5-e2e-*.png`). The night now ends at the camp's first light
  (design 23p), not 06:00. Still the owner's playtest.)
  Verify: for the desktop session's playtest.
- [ ] 2.4 The branch picker on waking. Verify: an app test that a pick pins
  the branch.

## 3. In the engine (after that approval; owner, 2026-12-01)

The owner: "lets get this stuff implmented in game! in engine! We may need to
warm up the LOD stuff before cutscenes start so that it plays seemlessly as we
cruise from planet to planet. ... make sure all the planets are in the game
too, but most of them will be basic without all the details on tenebris for
now." Written up in the design before code.

- [ ] 3.1 (2026-12-01: the catalog `assets/config/aubade.ron` and `pbd_core::system` with 7 tests, every
  body drawn in its map on its orbit, Lantern in the old moon's place, `--look-at <body>`; the air
  shells still to do. Screenshot: `docs/screenshots/intro-engine/step1-chloe-from-the-camp-2200.png`.)
  Every Aubade body in the game as a basic body on its analytic orbit
  (radius on the ladder, its map, airless or its air colour), Tenebris keeping
  all its detail; a save names none of them, so none is touched.
- [x] 3.2 The cutscene's route, camera rig and floating origin in the engine,
  reusing the game's SimOrigin and scaled space. (2026-12-01, step 2: `pbd_core::intro` ports M41's
  route and rig - waypoints, speed by a factor, rounded corners, the rig at 70 and 45 degrees a
  second - for the lift-off, the quarter orbit of Tenebris (its speeds scaled so it takes M41's
  time on the 4,800 m planet), fly-bys of Sequoia, Chloe and Frostbite, and out to 20,000 km:
  73.6 s, 7 tests (clear of every body by 1.2 radii, camera under 6 degrees a frame at 60 fps,
  worst 3.3; saucer's up the same; deterministic). `desktop/intro.rs` plays it under `--intro`
  with `Screen::Cutscene` holding input, Esc skipping, the clock held, a stand-in saucer, the
  camera written after the walker's and the render origin following it; the roots are noted at
  the start and put back exactly at the end, so the camp's props are not rounded by f32 shifts
  of 20,000 km. Screenshots: `docs/screenshots/intro-engine/step2-*.png`. Still to do: the first
  bedroll sleep as the trigger (`survival_places::use_places`, `Verb::Sleep`) with the clock run
  to morning under it; scaled space past 2,000 km (not needed so far: bodies at 2,700 km and the
  camera at 20,000 km draw without trouble in f32); the star field is a sphere 180 km round
  the planet, so out past Chloe the stars are gone - it should follow the camera; the landings
  and far stars of steps 3 and 4. 2026-12-01, step 2b: the star field follows the eye past 8 km
  from the planet's centre and is unchanged from the ground (design 23h); the first sleep is the
  trigger, below at 2.3. 2026-12-01, step 5: M41's whole route, Sequoia landed on and the three
  far star systems, each system its own f64 frame, the camera parked far out with everything drawn
  from its offset to it and scaled space past 2,000 km (design 23q); 9 core tests.)
- [ ] 3.3 Warm the level of detail before the cutscene starts (each body's
  tiers and kit built and its pipelines compiled), so nothing pops or hitches
  between planets. Verify: no LATE_PIPELINE and no frame over budget in a run. (2026-12-01, partial: the black hold waits for every body's map and for the pipeline
  cache to be quiet 15 frames while the camera sweeps the route 2 s a frame; `INTRO_WARMED
  frames=37`, `INTRO_PLAY`, `INTRO_DONE`/`INTRO_SKIPPED` are logged. In the first run, besides the
  set every capture logs just after `READY` (seen without `--intro` too), six `LATE_PIPELINE`
  mesh pipelines came during the voyage (props and kits met on the climb), and on the fast build
  in a capture 387 of 4,418 frames were over 33 ms, almost all 10 to 20 s in, climbing through
  200 m to 1.5 km over the planet. Still to do: warm those (a slower sweep near home, or
  `PrewarmProxy` stand-ins), the far worlds' kits, and a `--release --frame-log` measurement.
  2026-12-01, step 2b (design 23h): the sun's cascades are not drawn where they could shade
  nothing (night, or high over the ground) and the black hold holds the climb 20 frames at
  each of 0..24 s. Fast build, real time, interleaved twice: frames over 33 ms 149, 156 -> 35,
  34; climb p50 28 -> 23 ms, p95 58 -> 33, p99 72 -> 50; LATE_PIPELINE in play 2 -> 0. Still
  to do: the far worlds' kits, the climb's remaining 23 ms median, and the release measurement.
  2026-12-01, step 5 against step 3, the same sitting (M4 Max Mac, fast build, a window, real
  time, `--intro --frame-log`, alternated twice; Chrome open beside it): frames over 33 ms
  0, 0 (step 3's 106.6 s) against 0, 0 (step 5's 268.4 s); p50 16.6 / 16.6 ms both; p95 19.0,
  19.1 against 19.5, 19.6; p99 20.1, 20.3 against 20.6, 20.8; worst frame 24, 27 against 29, 26
  ms. `LATE_PIPELINE` in play: 0, 0 against 2, 2, both at 16.5 s into the voyage, on the climb
  over home (two vertex-coloured mesh pipelines of the world seen from the air on the new heading
  toward Sequoia, not the far worlds' things): to warm at the climb's holds. Release measurement
  still to do.)
- [x] 3.4 The three far worlds, the cabin, the aliens, the dish and the
  vortex as baked models (CLAUDE.md, "Models are baked"). (2026-12-01, step 3: the saucer and the cabin baked
  (`tools/art/saucer_model.py`, `cabin_model.py`, textures by `saucer_art.py`), the aliens as
  townsfolk figures in their own swatches, the opening shots Asleep, The beam and Aboard, the
  dialog bar and warble, the music player and the effects, the planet's shadow on the saucer and
  the bodies (design 23i to l). Screenshots `docs/screenshots/intro-engine/step3-*.png`. Fast
  build, real time, the whole cutscene against step 2b in one sitting, twice: frames over 33 ms
  63, 51 (step 2b's 73.6 s) against 54, 54 (step 3's 106.6 s); p99 34.1, 33.4 against 31.4,
  31.4 ms; no `LATE_PIPELINE` in play. Still to do: the far worlds, the dish, the vortex, the
  pee break, the motes in the beam, the cabin's star chart, and a release measurement.
  2026-12-01, step 4 (partial): the question (the dish baked in `cabin.glb`), the vortex
  (`tools/art/vortex_model.py`: the tunnel and seven lathed era stand-ins; the first era flies the
  game's own baked props), the morning and the Missions screen's hint (design 23m to o). The first
  bedroll sleep played through in a real run (`PBD_LAY_BEDROLL` + `PBD_KEY_SCRIPT` F): the cutscene
  ran to its end, `intro.played` written, the clock at 06:00. Still to do: Sequoia's landing and the
  pee break, the three far star systems with their kits and scaled space, the six eras' machines
  not yet baked (car, steam train, sailing ship, aeroplane, jet, antimatter ship), the picker seen
  after a real first sleep at A night's sleep, and the step 3 / step 4 measurement.
  2026-12-01, step 5 (design 23p to r): the morning lit (first light at the camp), the dish's rings,
  the dialogue bar low and sized to its line, the vortex lit; Sequoia landed on with the pee break;
  Necromoria, Metropoline and Solaria with their baked kits (`tools/art/intro_kits.py`), maps,
  stars, air, dust and jumps; the six machines baked (`tools/art/vortex_machines.py`); the picker
  seen after a real first sleep. Screenshots `docs/screenshots/intro-engine/step5-*.png`. Left:
  the cabin's star chart and the motes in the beam (not built); Quo at Sequoia is not lit by the
  sun (the figure reads the light field, which does not reach Sequoia).)
- [ ] 3.5 The visited worlds drawn by the engine's planet renderer (design
  23t), replacing the ported kits: one live planet switched as the saucer
  arrives, the next world's generator warmed during the crossing and
  Tenebris's rebuilt during the vortex; generators for Sequoia, Necromoria and
  Solaria at v1 with digest tests and each world's sky as data; then
  Metropoline's city from the game's towns. Verify: screenshots of each world
  from orbit and low, no LATE_PIPELINE and no frame over 33 ms at the switches,
  and a save from before it opens unchanged.
  Built 2026-12-02 (design 23t "Built", 23u): the generators with digest
  tests, the looks as data, the one live planet switched and built ahead,
  Tenebris rebuilt with the player's edits for the morning, the kits removed,
  the saucer lit as the terrain near the ground and dark in Tenebris's
  shadow; an old world's ground unchanged after every visit
  (`tests/intro_worlds_switch.rs`). Still open: Metropoline's city from the
  towns' generator (a plain night world stands in), a far star's colour on
  the terrain's sun, and the owner's look at the step 6 screenshots.

## 24. Metropoline's high-tech look and Solaria's garden rings (design 24, 25)

- [x] 24.1 Mock up Metropoline's high-tech city under a hazy brown sky with
  volumetric fog: M41 version 25's METROPOLINE tab (orbit, 1 km, street;
  day and night), textures from `tools/art/metropoline_art.py`. GPU shots
  `docs/screenshots/m41-v25/metropoline-*`.
- [x] 24.2 Mock up Solaria's garden rings on a hex torus: M41 version 25's
  GARDEN RINGS tab (orbit, station, inside; day and night), textures from
  `tools/art/garden_ring_art.py`; the cutscene's tori replaced. GPU shots
  `docs/screenshots/m41-v25/rings-*`.
- [ ] 24.3 The owner's look at both tabs (the tracker's M41 review).
- [ ] 24.4 In the game, when asked: Metropoline's towers from the towns'
  generator, its brown haze as its sky look with the volumetric pass; the
  garden rings as stations round Solaria.


## 26. Solaria's garden rings in the engine (design 26)

- [x] 26.1 `pbd_core::garden_ring` and `assets/config/garden_rings.ron`: the
  deck's cells on a cylinder band (532 cells of 2.833 m round, 19 rows of
  2.4534 m), the layout, the hull's sweep from the D-section, the hub and
  spokes, the far mesh, the stations' circle; spin `spin_per_day: 2.0` off
  the world clock and `deck_gravity_g: 1.0` apart from it. Tests: the
  cells' arc and chord, the wrap, the neighbours, the period `DAY_S / 2`, the
  deck's 1 g, the stations on edge.
- [x] 26.2 `desktop/garden_rings.rs`: twelve stations while Solaria is live,
  the full one at the nearest within 3 km, the far mesh past it; lamps as
  night-only room lights; the windows' glow by night; meshed on a thread;
  stood in front of the black hold's camera so their pipelines compile.
- [x] 26.3 The ring tiles in the settlement set (`garden_ring_art.py`).
- [ ] 26.4 The owner's look at the stills (`docs/screenshots/intro-engine/`).
- [ ] 26.5 Gravity on the deck for walkers (out of scope while it is a
  cutscene).

## 27. Every world built before the voyage (design 27)

- [x] 27.1 `planet_terrain::Pin`: a build for another world reads its own
  generator, radius, level, sheets, ground and road cells; carried into the
  build's workers; `tests/pinned_build.rs`.
- [x] 27.2 The black hold builds every world and Tenebris round the camp,
  and plays when all are kept; a switch puts the kept planet in place.
- [ ] 27.3 No frame over 33 ms at a switch (measured: see design 27).

## 28. Round 5 (design 28)

- [x] 28.1 The rings turn while the cutscene plays (the held hour plus the
  voyage's seconds), one turn in `DAY_S / 2`.
- [x] 28.2 The pass over the rings slowed (`rings_pass`, a waypoint over the
  circle); the cutscene's circle in `garden_ring::Spec::cutscene_stations`;
  a test: a station over a sixth of the frame for 4 to 6 s, no hull within
  150 m, the voyage at most 5 s longer.
- [x] 28.3 The rings' shade lit by the sky from all round by day
  (`field_light::InOrbit`), the night as before.
- [x] 28.4 The far stations' windows at night.
- [x] 28.5 Metropoline's far city to 6 km (silhouettes, cross-faded), its
  greyer look, the teal windows one in fifty, mip chains on the city's and
  the rings' textures (`pbd_app::mips`).
- [x] 28.6 The pre-warm's memory (freed pages handed back, two builds at
  once) and the switch frame's GPU image packed ahead (measured: design 28).
- [ ] 28.7 The owner's look at the round-5 stills.

## 29. Round 6: the route and the worlds (design 29)

- [x] 29.1 Cut the fly-bys of Chloe and Frostbite, their lines, Zib's
  "planets" line and their locale keys; the photographs moved to
  Necromoria's low run; the voyage's test to the new chapters and length.
- [x] 29.2 Sequoia's pee spot on a real stream's bank (`pbd_core::rivers`),
  the stream across the frame in front of Quo; a test.
- [x] 29.3 Necromoria's run over the densest ruins, broken towers baked
  and laid among them.
- [x] 29.4 Metropoline's towers: every appearance and disappearance a
  screen-door fade; a frame sequence of one.
- [x] 29.5 Metropoline's traffic: five baked ships, their textures, lanes
  from a seed; lights from orbit; the frame cost measured.
- [x] 29.6 Solaria's run over a farm's hamlet with its aqueduct and
  windmill.
- [ ] 29.7 Stills of each (`docs/screenshots/intro-engine/round6-*`), and
  the owner's look at them.

## 30. Round 6: the camp at night, the beam, the cabin, the dialog (design 30)

- [x] 30.1 The opening at the camp's darkest hour when it starts in daylight
  (`Clock::to_darkest`), before the voyage is planned; a test: from 09:00
  the camp's sun is under the horizon, and a start after dark keeps its hour.
- [x] 30.2 The fire pit baked (`tools/art/fire_pit_model.py`,
  `fire_pit.glb` and its table): stones, logs, coals and flame; a test: one
  mesh a part, smooth normals, nothing floating over the ground.
- [x] 30.3 The camp's root: the baked bedroll when none is laid, the fire pit
  beside it, the flame's flicker, the fire's carried light; out in the
  morning.
- [x] 30.4 The beam drawn after the sky (`depth_bias`).
- [x] 30.5 `field_light::SealedView` while the camera is in the cabin: no
  sky, no sun, no field lamps, no ambient, the key light off.
- [x] 30.6 `audio::Environment::sealed` aboard, in the question and the
  vortex: the beds silent, the world's placed loops not asked for; the hum
  aboard and in the question.
- [x] 30.7 Zib and Quo visited 1 s before the cut and shown whole
  (`Townsfolk::show_now`).
- [x] 30.8 The dialog: the line laid out once and typed by `KitText::typed`;
  the bar from its first character, no warble while the clock holds; twice
  the kit's size.
- [x] 30.9 Stills of Asleep, the beam, Aboard, the question and the morning
  (`docs/screenshots/intro-engine/r6-*`; M4 Max, fast build, 2880 by
  1800 scaled to 1440 by 900).
- [x] 30.10 The game's own campfire cell drawn as the baked pit (a separate
  change, taken in `cooking` design S9, tasks 10).
- [ ] 30.11 The owner's look at the round-6 video (the coordinator records
  it once the three round-6 agents have landed).


## 31. Round 6: light (design 31)

- [x] 31.1 `pbd_core::eclipse`: the star's light past a world and its air,
  per channel; tests (full sun, umbra, a smooth and monotonic penumbra, the
  air reddening it, airless, a world off the origin).
- [x] 31.2 `field_light::Aloft` and the rows' `aloft` vec4s; `InOrbit`
  takes it; `field_lit.wgsl` uses it for those rows only, the ground's
  path unchanged; a test of the row and of the shader's layout.
- [x] 31.3 The saucer: near copy `Aloft`, far copy's colour and
  `Voyage::sun_on_saucer` from the same rule; the requirement moved into
  `openspec/specs/planet/light`.
- [x] 31.4 `pbd_app::body_albedo`: the far worlds' maps baked from their
  generators, sheets and water at 1024 by 512 with mips; the far spheres
  and the catalog's Tenebris and Sequoia drawn in them; the hand-made maps,
  `world_maps.py` and `body_map` removed; bake time and memory measured.
- [x] 31.5 The far sphere's screen-door cross-fade with the engine's planet
  over `lod_fade_s` of cutscene time at a visit's start and before its end;
  a frame sequence of each.
- [x] 31.6 The city's glow on aloft rows (`L` measured from the glow maps
  and the city's lay); Metropoline's run before and after.
- [x] 31.6a The saucer's far copy lit in the terrain's units (the key
  light's lux and the camera's exposure taken out), so it agrees with the
  near copy at 600 m; the far worlds drawn by `far_body.wgsl` the same way.
- [ ] 31.6b The saucer's upper hull (`iron`, 5% albedo) stays near black
  under the city's light: a lighter hull or a specular one, when asked.
- [ ] 31.7 Stills (`docs/screenshots/intro-engine/r6-light-*`) and the
  owner's look at them.

## 32. Metropoline's traffic mockup (design 32)

- [x] 32.1 M42 Metropoline Traffic published: the four lineups (the game's
  five beside 18 new designs) and the grid Traffic scene, day and night,
  with per-craft picks saved in the page's database.
- [ ] 32.2 Read the owner's picks back (`ArtifactData`, collection `craft`)
  and fold them into this design.
- [ ] 32.3 Bake the kept designs in `tools/art/` and fly them, once the
  owner asks for it.

## 33. Round 7: the vortex's machines, its tunnel, no photographs (design 33)

- [x] 33.1 The photographs withdrawn: the rim flashes, the shutter cue and
  its takes, the photo windows and `photos` in `intro_worlds.ron`.
- [x] 33.2 The vortex's stand-ins withdrawn (`vortex_machines.py`, the
  lathed era props); `vortex.glb` keeps only its tunnel.
- [x] 33.3 M38's early car, small truck and tank engine baked
  (`tools/art/land_transport_models.py`, `land_transport_art.py`).
- [x] 33.4 The eras fly the game's tools, carts, boats, mills and M38's
  cars and engine, fitted to size, broadside, lit by the warp's two lights.
- [x] 33.5 The tunnel drawn by `vortex.wgsl`: three layers of tapered,
  varied streaks, blue to gold, twisting, a pulsing core, wisps and sparks.
- [ ] 33.6 Stills every second through the vortex, before and after
  (`r7-vortex`), and the owner's look at them.
- [x] 33.8 Round 7b: what stands on the ground flies on islands of real hex
  cells in the terrain atlas's tiles (roads, a pond), with two of the
  planner's presets cut on them; Tenebris's classic rockets and the owner's
  shuttle (M21) baked and flown last; six eras in the same 17 s.
- [ ] 33.7 Planes join the vortex once M24 is approved.

## 34. Round 7: the saucer's lights, the night's fill, no snapping, a ring's fly-by, the low path (design 34)

- [x] 34.1 The saucer's own lights: `field_light::OwnLights` (its glow burns
  by day and night near the ground), the rim's lamps running round
  (`RunningLights`, `field_lit.wgsl`'s `running`), the lamps' spill painted
  on the trim, a lit belly round the beam well (`saucer_belly_glow`).
- [x] 34.2 The upper hull and collar in `saucer_hull`, light plating at
  about 30% albedo, in place of the settlement's `iron`.
- [x] 34.3 `lighting.ron`'s `night_sky_fill` (2.5): the night sky's fill on
  the ground, props and craft, game-wide.
- [x] 34.4 Every turn of the camera's rig and the saucer's attitude eased in
  and out; `every_turn_eases_in_and_out`.
- [x] 34.5 A fly-by of one garden ring (`RingsPass`, `RingFlyby`), the
  stations laid through it; `the_cutscene_flies_by_a_ring`.
- [x] 34.6 Low legs flown round their world's centre, home's over its real
  ground with 35 m clearance; `the_low_path_keeps_over_the_ground`.
- [ ] 34.7 Stills before and after (`r7-lights`) and the v3 video, and the
  owner's look at them.
- [ ] 34.8 The far worlds' low legs floored over their real ground, once
  their frames are worked out with the route rather than after it.

## 35. The walker's saved place after the cutscene (design 35)

- [x] 35.1 No pose autosaved while the cutscene drives; the walker put back
  at the camp at its end and that pose saved at once.
- [x] 35.2 A save with the walker over 1,500 m above its ground opens with
  it on the ground; `a_walker_saved_far_over_its_ground_opens_on_it`.
- [x] 35.3 `record_game_mac.py` deletes the save where the game keeps it.

## 36. A brighter night over home in the cutscene (design 36)

- [x] 36.1 Measured: the eye holds at 1.4 EV through the whole opening;
  the `PBD_EV_LOG` instrument.
- [x] 36.2 `lighting.ron`'s `intro_night_fill` (3.0), whole over home while
  the cutscene drives, eased out at a far world and at its end; its tests.
- [x] 36.3 The ladder of stills (`docs/screenshots/intro-engine/night-ladder.jpg`; x1 to x4, the cutscene's night shots and
  play at night) with the mean of each.
- [x] 36.4 The owner's pick from the ladder for the cutscene: x3 ("x3
  seems good"). Play's night is left as it is.
- [ ] 36.5 The first 50 s before and after as one video on Drive, after the
  moonlight change (which changes this look), once the
  owner has picked (the owner: screenshots first).
- [x] 38.1 The white holds from the eye turning up to the cabin; its test.
- [x] 38.2 The dialog bar in VT323, lower case, typed without reflow.
- [x] 38.3 The morning saucer climbs away above the skyline; its test.
- [ ] 38.4 The full cutscene again on Drive with these and the jerk and
  banding fixes.

## 39. The jerk leaving Solaria, and Metropoline's tiers (design 39)

- [x] 39.1 The star field turned by the cutscene's `Now::turn` after it
  places the camera; `the_stars_hold_still_across_a_visit_edge`.
- [x] 39.2 One material a texture for every city tier; `FAR_SHADE`,
  `FAR_GLOW`, `DimsWithDistance` and `CITY_DIM_*` gone;
  `every_tier_wears_the_same_material`.
- [x] 39.3 Before-and-after stills of both moments, and one short
  BEFORE | AFTER video on Drive.

## 41. The Sequoia pass: one tree size, the fine set laid ahead (design 41)

- [x] 41.1 Measured: the take's sets, bands and heights at 74-80 s, and the
  same moments shot again before the change.
- [x] 41.2 The card draw stands every tree at its own size;
  `a_tree_is_its_own_size_at_every_level`.
- [x] 41.3 The fine set asked for with a look-ahead (the cutscene's route,
  else the camera's velocity in three dimensions);
  `lookahead_lays_the_set_for_where_the_camera_falls_to`,
  `lookahead_route_holds_its_end_and_goes_stale`.
- [x] 41.4 Stills at 74-80 s before and after, and the frame cost (no
  difference past the spread between repeats).
- [x] 41.5 One BEFORE | AFTER video of the pass on Drive
  (`pale-blue-dot-intro-tree-lod-before-after-1080p60.mp4`).
- [x] 41.6 The owner rejects the thinned far forest ("you should have dense
  billboard trees like the other planets"): a billboard for every tree a
  coarse record covers, rolled and placed as the finest record will; its
  tests.
- [x] 41.7 Stills at 75.5-79.5 s before and after
  (`tree-lod-v2-before-after.jpg`) and the frame cost at 60 Hz; the video
  waived by the owner. An unpaced cost sitting is still owed.

## 42. The pee break at the water's edge, on the water the game draws (design 42)

- [x] 42.1 Measured: the take's sun found no stream bank and fell back to
  the dry ground search; 3 of 72 suns found none.
- [x] 42.2 `cell_key::nearest` and `intro::drawn_at`: the finest cell a
  point falls in and the ground and water drawn there; their tests.
- [x] 42.3 `pee_frame` searches river banks and sea beaches, checked on the
  drawn cells; his feet on his cell's top; `the_pee_break_is_at_the_waters_edge`
  over the take's sun and 72 others.
- [x] 42.4 The trickle falls to the water under his feet and its rings float
  on it (`pee_drop`).
- [x] 42.5 Before and after stills of the pee break
  (`docs/screenshots/intro-engine/pee-bank-before-after.jpg`, top row before, bottom after, at 84 and 89 s), and one BEFORE | AFTER video on Drive
  (`pale-blue-dot-intro-pee-bank-before-after-1080p60.mp4`).
## 40. The far worlds wear their clouds and their air (design 40)

- [x] 40.1 The cloud map baked from the atmosphere (the overlay's Cloud
  reading, smoothed as the cloud map is) as the live puffs on their own
  sites, rebaked as it publishes;
  `the_far_clouds_read_the_cover_the_clouds_read`,
  `the_map_paints_each_puff_where_it_stands`.
- [x] 40.2 The far sphere's clouds in `far_body.wgsl`, each world's cover
  its `cloud_cover`, none without air or haze; on every far sphere, the
  fade sphere and Tenebris's; `far_clouds_only_where_the_live_ones_are`.
- [x] 40.3 The live clouds' presence (`haze_weather.w`), the far sphere's
  share while it gives way, one outside the cutscene;
  `the_live_clouds_come_in_by_the_share_handed_over`.
- [x] 40.4 The far air as the live dome (`sky::dome_air`), in place of
  `AirShell`, greyed by the cover under the camera on that world;
  `the_far_dome_is_the_live_dome`.
- [x] 40.5 Stills at each hand-over before and after
  (`docs/screenshots/intro-engine/far-clouds-before-after.jpg`, the
  hand-overs behind the dialog bar shot with `PBD_SHOTS_NO_UI=1`).
- [x] 40.5a One BEFORE | AFTER video on Drive:
  `pale-blue-dot-intro-far-clouds-before-after-1080p60.mp4` (the four
  hand-overs, 8 s each, side by side; `f3b28203` against this change, both
  from 58 s with the dialog bar hidden).
- [ ] 40.5b The owner's look at it.
- [x] 40.6 The frame cost, on the Mac (M4 Max, 1600 x 900 points, the
  `fast` build, Sequoia's approach 130 to 50 km out, the 8 s before the
  hand-over). No pass can be timed inside Bevy's main passes on Metal, and
  the frame there is held at 16.6 ms by everything else, so the dome was
  drawn n times over (`PBD_FAR_AIR_COPIES`, a measurement switch): frame
  p50 16.58 ms off, 16.61 ms with one, 16.73 with 50, 17.08 with 150,
  18.61 with 300, so about 0.010 ms a dome once the GPU is the limit (an
  upper bound: the 300 entities' CPU is in it). The painted clouds are one
  texture read and a few multiplies on the far sphere's own pixels; their
  bake is about 4,600 sites on a pool thread every 2 s while the cutscene
  drives. The live clouds' share is one multiply in the composite.

## 43. The white frame at Metropoline's arrival (design 43)

- [x] 43.1 The traffic placed after the camera (`PostUpdate` after
  `intro::settle`), its viewer reading the camera's `Transform`;
  `the_traffic_sees_the_camera_where_it_is_this_frame`.
- [x] 43.2 Every hand-over (arriving at and leaving each world) scanned
  frame by frame after the change; stills of the Metropoline arrival
  before and after.
- [x] 43.3 No dust streak drawn through the eye in the jump;
  `no_dust_streak_passes_through_the_eye`.

## 44. The sleeper's blinks and tip, the dialog bar's size (design 44)

- [x] 44.1 A whole figure is never faded: `shown` held at its target;
  `a_whole_figure_stays_whole`.
- [x] 44.2 The beam tips the sleeper upright from lying, no snap;
  `the_sleeper_tips_upright_without_a_jump`.
- [x] 44.3 The dialog bar at 15 units, sized by the layout to its whole line.
- [ ] 44.4 Frame-by-frame scan of the camp, the beam and the morning in
  a new full take: no frame without the sleeper; the full take on Drive.

## 45. Metropoline's traffic flies level (design 45)

- [x] 45.1 `traffic::ship_turn`: the planet's up at the ship's place, the
  nose the lane's level heading, a proper rotation (no mirror);
  `traffic_flies_level`.
- [x] 45.2 Stills at the same cutscene times among the towers, before and
  after, as one contact sheet
  (`docs/screenshots/intro-engine/metropoline-traffic-level.jpg`).
- [ ] 45.3 The owner's look at it.

## 46. Metropoline's far towers wear their building's textures (design 46)

- [x] 46.1 The far silhouette in its building's textures (podium, glass
  and fin faces, crown); `a_far_silhouette_burns_as_its_building_does`.
- [x] 46.2 Stills of the descent at the same cutscene times, before and
  after, as one contact sheet
  (`docs/screenshots/intro-engine/metropoline-far-towers.jpg`).
- [ ] 46.3 The owner's look at it.

## 47. Solaria's ragged LOD line, the far forest out of the depth pass (design 47)

- [x] 47.1 The far forest's billboards drawn after the colour pass by a
  pipeline that tests and writes depth (`TerrainPass::Single`), left out
  of the depth pass and the colour pass;
  `the_far_forest_is_drawn_in_one_pass_after_the_depth_pass`.
- [x] 47.2 Stills of Solaria's pass at the same cutscene times, before and
  after, as one contact sheet
  (`docs/screenshots/intro-engine/solaria-lod-line-before-after.jpg`,
  and play: `solaria-lod-line-play-before-after.jpg`).
- [x] 47.3 The frame cost on the pass, old and new interleaved: no
  difference past the spread (design 47; a busy machine, a check only).
- [ ] 47.4 The owner's look at it.

## 48. The beam over the water at the pee break (design 48)

- [x] 48.1 The beam's maths in one module (`shaders/beam_light.wgsl`,
  `pbd::beam`), `beam.wgsl` drawing from it unchanged; the module, the
  beam and the water validate with it.
- [x] 48.2 The beam as drawn handed to the water (`light_shaft::LightShaft`,
  the intro's `shaft_over_water`), into the water's view in the body frame;
  `the_lanes_are_in_the_body_frame`, `no_shaft_hands_the_water_nothing`.
- [x] 48.3 The sheet takes the beam out of what it sees through itself and
  lays the cone, its motes and the pool's glow over the water.
- [x] 48.4 Stills before and after at the same cutscene times, frame by
  frame through the pee break, and the camp's beam unchanged
  (`docs/screenshots/intro-cutscene-48/`: every 0.5 s from 84.5 to 93 s
  at design 49's beach in two sheets, 85 s and 89 s large, the camp at 11
  and 14 s).
- [x] 48.4a Round 2 ("not seeing any light cone"): re-shot at design 49's
  beach; the shaft measured along its middle across the waterline in the
  same frame (sand 210 to 227, sea 220 to 230 of 255, the sea beside it
  149 to 168); `PBD_BEAM_WATER=0` the A/B switch.
- [ ] 48.5 The owner's look at it.

## 49. Sequoia's near trees vanish, its far trees flicker (design 49)

- [x] 49.1 Measured frame by frame: the take's dive (84.05-84.25 s) and the
  engine's (`PBD_INTRO_FROM=77`, 84.0-84.4 s), the near ring's time fade to
  a near model that never draws; the broadside pass recorded at 60 fps, the
  skyline's trees steadily half drawn by the bands' distance cross-fade.
- [x] 49.2 The near draw reads its own species' region (`KIT_LAST_SPECIES`);
  `the_near_draw_reads_every_species_region`.
- [x] 49.3 Trees take the bands' hard line, not the dither;
  `trees_take_the_bands_hard_line`.
- [x] 49.4 Stills before and after: the dive frame by frame, the broadside
  pass zoomed over consecutive frames.
- [x] 49.5 The pee break chosen clear of trees (`tree_may_stand`,
  `pee_view_trees`, `PEE_CLEAR_M`); `the_pee_break_is_at_the_waters_edge`
  asserts it.
- [ ] 49.6 The owner's look at the stills (and the next final take).

## 50. Metropoline's tiers drawn the same (design 50)

- [x] 50.1 The far tier lays every building (`FAR_ALL_M` cull gone), its
  frame cost measured on the Mac (no change: p50 16.7 ms, p95 20.8 to 20.6).
- [x] 50.2 The far silhouette as the bake's sections, scales and UVs;
  `a_far_silhouette_is_its_bake`.
- [x] 50.3 The glass glow lights about a fifth of its bays
  (`metropoline_city_art.py`).
- [x] 50.4 Stills at 157.0 and 157.4 s before and after, and a seam crop
  (`docs/screenshots/intro-engine/metropoline-tiers-same.jpg`).
- [ ] 50.5 The owner's look at it.

## 51. Metropoline's city lands as the trees do (design 51)

- [x] 51.1 Sets: planned for the eye, landed whole; the set before stands
  meanwhile; laid ahead round the point under the eye; spawned hidden a
  few a frame; `a_set_lands_whole`.
- [x] 51.2 A hand-over that keeps one of the two whole, spawned hidden;
  `a_hand_over_is_never_a_hole`.
- [x] 51.2a The far loft's roof the bake's size; `a_far_roof_is_its_bakes_size`.
- [x] 51.3 Counts 150 to 162 s before and after (chunks not drawn, bare
  ground on the stills; the 60 fps pop count found unusable and said so),
  the frame cost, stills at 157.0 and 157.4 s
  (`docs/screenshots/intro-engine/metropoline-city-lands-in-sets.jpg`).
- [ ] 51.4 The owner's look at it.

## 52. Metropoline: sea, colour, lit sea, smog (design 52)

- [x] 52.1 Measured from the stills and the generator: sea share, the lit
  city's hue spread, the cloud share and the limb against Sequoia and
  Solaria.
- [x] 52.2 Generator 4005 (4004 at land bias 0.04), its digest pinned, 4004
  carried; `intro_worlds.ron` and `world_looks.ron` name it; the descent
  checked for sea in view.
- [x] 52.3 `district_light` in `pbd_core::ecumenopolis` and its WGSL port;
  the buildings' district code (in u) in both tiers; `field_lit.wgsl`'s glow
  tinted; the painted field's mean by district.
- [x] 52.4 The far sphere's night map baked from the generator;
  `map_metropoline_glow.png` gone.
- [x] 52.5 `tools/art/metropoline_boats.py`: boats and a buoy, baked, with
  their textures and manifest rows.
- [x] 52.6 Boats and buoys laid on the water in both tiers; the water
  pass's painted sea lights; the far map's sea lights.
- [x] 52.7 4005's cloud and shell; the city's glow in its air (the dome)
  and under its clouds (puffs and far painted clouds).
- [x] 52.8 Stills before and after (orbit, mid-descent, towers, a sea
  close-up) as a contact sheet in `docs/screenshots/intro-engine/`; the
  measures again; the frame through the descent
  (`metropoline-seas-colour-smog.jpg`; p95 +1.6 ms, p50 and p99 unchanged;
  the vertex colour's 0.6 ms cut by carrying the district in u).
- [ ] 52.9 The owner's look at it.

## 53. Stars at infinity, the saucer's light eased (design 53)

- [x] 53.1 Measured take 3 frame by frame (the star field's one-frame
  changes, the saucer's box brightness) and the same route with
  `PBD_INTRO_TRACE=1` (the stars' error on screen, everything that lights
  the saucer); causes in design 53.
- [x] 53.2 `stars.wgsl` draws each star at infinity on the far plane;
  `center_stars` and `STARS_HELD_M` go; a GPU test holds a star's screen
  place independent of the eye's position and its depth 0.
- [x] 53.3 `field_light::SceneLit` (Bevy's own picture through the
  field's fades); the far saucer field-lit in it; the copies cross-fade
  over `SAUCER_SWAP_S`, the far one through `CrossFaded` over the whole
  near one; `FieldRows::rebind` reaches every field-lit material.
- [x] 53.4 The far copy's sun share and, in the voyage, the key light's
  direction and colour eased (`SAUCER_EASE_S`); `shade_saucer` after the
  ease; unit tests of the swap and the eases.
- [x] 53.5 A new take scanned: no one-frame change of the field, the trace's
  star error 0, no step in the saucer's box; before and after stills.
- [ ] 53.6 The owner's look at it.

## 54. Solaria's greens from its own ground (design 54)

- [x] 54.1 Measured the pass's green spread (200 to 212 s) against
  Sequoia's descent and the home planet's tiles; causes in design 54.
- [x] 54.2 `pbd_core::meadows`: the shade by biome, height and noise, the
  wildflower cell, the per-plant tint; `TerrainConfig::meadows`; Solaria
  v4 (3004) beside 3003 with its digest test.
- [x] 54.3 The shader: the same shade on the ground, the tufts and plants,
  the trees in every tier, and the flowered cells, behind `flora_world.w`;
  a test holds its constants and formula to the Rust.
- [x] 54.4 The far sphere's bake takes the shade; `intro_worlds.ron`,
  `world_looks.ron`, `solaria_towns.ron` and the rings name 3004.
- [x] 54.5 Before and after stills (200, 205, 208, 211 s, a tree stand
  close crop), the green spread re-measured, the frame cost on the pass.
- [ ] 54.6 The owner's look at it.

## 55. The vortex's islands lit by the vortex (design 55)

- [x] 55.1 Measured take 4's vortex frame by frame and the same vortex in
  the game with `trace_vortex` (`PBD_INTRO_TRACE=1`, `PBD_VORTEX_OFF`):
  every light on every flyer, one term off at a time; causes in design 54.
- [x] 55.2 The vortex sealed (`SealedView`); the warp's point lights and
  the emissive fill gone; every flyer `LitByField` + `LitLikeTerrain`; the
  held tools lit.
- [x] 55.3 `field_light::LightRows`; each flyer's key (the core, warm,
  falling off) and fill (the streaks, cool) as room-light rows, moved
  each frame; unit tests of the rows.
- [x] 55.4 Before and after stills of every era at matched times, a
  contact sheet in `docs/screenshots/intro-engine/`; the patches measured
  again.
- [ ] 55.5 The owner's look at it.

## 56. Metropoline's haze over the sea and from orbit, and the liner (design 56)

- [x] 56.1 Measured: the fog's part per frame 145 to 165 s with it on and
  off, over sea and city; the traffic's least room per frame.
- [x] 56.2 The world's fog at every height, lit by the city at night;
  4005's fall-off 100 m; the far sphere the same.
- [x] 56.3 The traffic makes way for the saucer and the camera;
  `no_ship_passes_through_the_saucer_or_the_camera`, `making_way_never_jumps`.
- [x] 56.4 Before and after stills and the per-frame numbers
  (`metropoline-haze-and-traffic.jpg`).
- [x] 56.5 The owner's look at it: approved, 2026-12-04 ("hell yea that fog look good"), on the before-and-after stills `metropoline-haze-and-traffic.jpg`; the 100 m layer and 0.35 glow stay.

## 57. The cabin's console: a solid station (design 57)

- [x] 57.1 `tools/art/cabin_console.py`: the console's solid, its relief,
  its closed ends, its textures and manifest rows; `cabin_glyphs` gone.
- [x] 57.2 The console drawn with its glow; the screens' light on the
  walls and on Zib and Quo, aboard and in the question.
- [x] 57.3 `the_console_is_a_closed_solid`; `the_cabin_is_baked_whole`.
- [x] 57.4 Before and after stills (aboard, the question) and a close
  orbit; the contact sheet (`cabin-console-before-after.jpg`).
- [ ] 57.5 The owner's look at it.

## 58. The tree line: forests that thin into the open (design 58)

- [x] 58.1 Measured: the edges on Sequoia, Solaria and the home planet
  (`examples/forest_edges.rs`), and the owner's frame (75 s).
- [x] 58.2 `pbd_core::forest_edge`: the coast, wet and swamp bands, the
  wander noise, the level encoding; Sequoia v4 (1004) and Solaria v5
  (3005), the old ids carried.
- [x] 58.3 The record's band bits (`surface_code`); the foliage, far and
  CPU tree rules decode them; saplings past the edge; the krummholz read
  only on a Mountains cell.
- [x] 58.4 The ground's colour across the band, near, far and on the far
  sphere's bake.
- [x] 58.5 Tests and digests; before and after stills
  (`docs/screenshots/intro-engine/`); the frame cost.
- [x] 58.7 The far canopy (owner: "Just make sure the transition from
  no trees to trees is seamless"): forested ground past the trees and the
  far sphere wear their crowns' colour and cover; the trees' reach
  dissolves by time; 0.25 s stills of each arrival before and after, the
  forests' colour measured per frame.
- [x] 58.8 The planet's darkening on the way down: the cover over the
  eye (none over the deck), the veil's hand-over by time, the far sphere
  lit by the sun's air, the cloud and the sky as the terrain is; every
  world's hand-overs shot every 0.25 s before and after.
- [ ] 58.9 The sea under the veil on the fade sphere against the live sea
  (olive to teal across the dissolve): for the owner, with stills.
- [ ] 58.6 The owner's look at it, and whether the home planet takes it
  (version 18) and the far sphere a canopy colour.

## 59. In the game: the opening, hold Space to skip, Esc pauses (design 59)

- [x] 59.1 (reverted, design 59: after the first night's sleep, as before) A new world plays it after the loading screen (the arming
  system, ordered after the warm-up); the existing first-sleep trigger
  kept; played marked at the end; the pose held while it is owed.
- [x] 59.2 Hold Space to skip; Escape no longer skips.
- [x] 59.3 The hint: shown on any key, mouse or pad button, fading after
  3 s, its fill with the hold; `intro.skip_hint`.
- [x] 59.4 Esc opens the pause menu over the paused cutscene (clock,
  typing, warble, music); Resume returns to it; the title, a load or Quit
  abandon it.
- [x] 59.5 App tests (the hold, the tap, the pause and resume, the
  arming); fmt, clippy, `openspec validate --all`.
- [x] 59.6 In the game (`--world <new name>`): it plays after loading,
  armed on the READY frame; the hint, the fill mid-hold, the pause over
  it, after resume, the morning after a skip (stills
  `opening-skip-pause.jpg`, `opening-after-skip.jpg`). The title's New
  game and Main menu were not clicked through in the game (no pointer
  driving); the arming from the title and the abandon are App tests.
- [ ] 59.7 The owner's look at it.

## 60. A colourful warp between the worlds (design 60)

- [x] 60.1 The warp table: strength (jump and cruise tiers, blurred),
  bloom, the field's phase, streak length; unit tests for continuity.
- [x] 60.2 Streaks that stream in the travel frame, coloured from the
  destination's palette, with a soft painted glow.
- [x] 60.3 The tunnel wash, the glow ahead, the entry bloom.
- [x] 60.4 The warp's light on the far saucer's hull.
- [x] 60.5 fmt, clippy, `openspec validate --all`; the frame cost on a
  jump before and after in one sitting (a loaded machine; no cost shows
  on the CPU, the GPU side not recorded on the Mac).
- [ ] 60.8 A quiet `perf_suite` sitting for the warp's GPU cost.
- [x] 60.6 Before and after stills of each leg; one clip of a leg.
- [ ] 60.7 The owner's look at it.
