# Tasks: land-transport

Phase 5, but for the hand cart and the horse cart, which are phase 3 (owner,
2026-11-22; section 5), and track, stations and steam trains, asked for on
2026-12-04 (section 3). Section 2 waits for the owner to ask.

## 1. The mockup and the plan

- [x] 1.1 M38 Land Transport (`docs/mockups/land-transport.html`): Carts and
      horses, Cars, Trains and tracks, Side by side; one 3D view a tab, made
      when the tab opens; Drive off by default; lit at night by its own lamps.
- [x] 1.2 Screenshots of every tab by day and by night in
      `docs/screenshots/land-transport/` (headless Chromium on SwiftShader,
      software GL, in a cloud session; no frame times taken).
- [x] 1.3 This change: proposal, design, tasks, the `world/land-transport`
      spec delta; `openspec validate --all` passes.
- [x] 1.4 The row in `docs/mockups/mockup-work.md`.
- [ ] 1.5 Published and listed on the tracker (the owner's session).
- [ ] 1.6 The owner's review of M38; decisions turned down come back to
      design.md.

## 2. Road vehicles (waits for phase 5)

- [ ] 2.1 `pbd-core`: a road vehicle's placement as a pure function of the
      road cells and the distance along its drive line (design 3), with the
      60° bend arc (design 2), and tests on a slope, a bend and a bridge.
- [ ] 2.2 The horse as a ridden mount and a draught animal, by its animal ID.
- [ ] 2.3 Cart, wagon, car and truck models and their lamps, lit by the field.
- [ ] 2.4 Vehicle records on the durable path (design 8), with a save test.
- [ ] 2.5 Passing places on the world's roads (design 2), as a new road
      generator version so existing worlds keep theirs.

## 3. Track, stations and steam trains (owner, 2026-12-04: "next up train stations, train tracks, advancved smelting, steam power, and coal power", "implemenrt it")

Design 15 to 24. Supersedes the four tasks this section held (track
pieces, cut and fill, platforms, the three cars).

- [x] 3.1 The write-up: design 15 to 25, the spec delta, these tasks.
      Verify: `openspec validate --all`.
- [x] 3.2 `pbd_core::rail::track`: the chain-of-cells rule (straight or
      60 degrees, no pentagon, bends four cells apart), the rounded centre
      line, the derived grade and bank, the record. Verify: core tests
      that a hexagon of six bends closes, a sharp turn, a pentagon and a
      close bend are refused, a terrace is climbed at one in eight, a bank
      over 3 m is refused, the arc's radius is as measured (about 7.7 m,
      design 25), and the record reads back. Proven: `rail::tests` in
      `pbd-core` (10).
- [x] 3.3 `pbd_core::rail::train`: cars and trains as records, the
      kinematic step (regulator, load, grade, no steam), the buffer stop,
      coupling on meeting, uncoupling, the tender by `steam::Tender`.
      Verify: core tests of each.
- [x] 3.4 The goods, recipes, values, names and icons (`rail-track`,
      `rail-wheel`, `wagon`, `coach`, `tank-engine`). Verify: the recipe
      book, goods, values, trade and locale tests.
- [x] 3.5 `tools/art/rail_models.py` bakes the engine, coach, wagon, the
      two wheels and the buffer stop into `rail_props.glb`. Verify: its
      `--check`, and a model test that every part reads, is textured and
      has whole normals.
- [x] 3.6 The app: laying and taking up track, its span drawn lit as the
      terrain is, platforms' edges. Verify: app tests that a laid track
      is in the save and back on reopening, and that a refused lay keeps
      the good.
- [x] 3.7 The app: setting cars down, boarding, driving, stoking and
      filling, the wagon's hold, coupling and uncoupling, taking a car
      up. Verify: app tests that a train left with a loaded wagon is where
      it was on reopening, that stepping down keeps the record, that a
      stoke takes the fuel and a fill gives the bucket back.
- [x] 3.8 The `station` preset in the building planner. Verify: the
      preset tests.
- [x] 3.9 An old save opens unchanged. Verify: an app test that a save
      with no rail record reads the same records after the rail systems
      have run. 3.5 to 3.9 proven: `rail::tests` in `pbd-app` (7).
      How the span, the cars and the platform edges look is 3.12's.
- [ ] 3.11 Switches and sidings off one track; signals. Not designed
      (design 16); wait for a mockup.
- [ ] 3.12 How it looks and plays: the track's span, the three cars, the
      wheels turning, a train driven round a loop and up a grade, a
      platform's edge, by day and at night; a train seen moving by a
      joined player. For the desktop session's playtest.

### The rest of the railway (owner, 2026-12-05: "Build the rest of train stuff.")

Design 26 to 34.

- [x] 3.13 The write-up: design 26 to 34, the spec deltas, these tasks.
      Verify: `openspec validate --all`.
- [x] 3.14 Design 26: the cars read "Freight car", "Passenger car" and
      "Tank engine". Verify: the locale test, and a test that the three
      kinds are all there are.
- [x] 3.15 Design 27: the coal cart. Verify: core and app tests of a
      stroke from the freight car behind and the one ahead, each refusal,
      and a saved engine keeping its fire.
- [x] 3.16 Design 28: two tracks join. Verify: core tests of a join in
      line, turned round, refused, and of a join cut short read back; an
      app test that a train on the joined track is where it was after a
      reload.
- [x] 3.17 Design 29 and 30: smoke and the lamp, the lamp baked on the
      engine. Verify: `rail_models.py --check`, tests of the puff's
      timing and of the lamp lit only at night with fire.
- [x] 3.18 Design 31: the four cues, cut from CC0 recordings, with their
      rows and sources. Verify: the cue book test, `inspect_sfx.py check`.
- [x] 3.10 Design 32: the Rail branch (this was the task left open on
      2026-12-04). Verify: the tree's count test and a test that each
      mission is done by its events.
- [x] 3.19 Design 33: rail records and a moving train sent to a joined
      player, protocol 13. Verify: protocol round trips, server tests of
      what is published and to whom, app tests of a joined game following
      a train and refusing to write.
- [x] 3.20 Design 34: old saves. Verify: an app test that a save from
      before this round reads the same records after the rail systems
      have run.
- [ ] 3.21 How the rest looks, sounds and plays: a join laid, the coal
      cart shovelled from, smoke trailing, the lamp at night, the four
      sounds heard, the Rail missions played through, a train driven past
      a joined player (the Mac hosting, the laptop joining). For the
      desktop session's playtest.
- [x] 3.22 Design 35: `--lay-rail <cells> [metres]`, a capture instrument
      that lays a straight track and sets the three cars on it coupled.
      Verify: an app test that it leaves one track of that length and one
      train of the three cars, on the save.
- [x] 3.23 Design 36: the bed's banks reach the lowest ground beside the
      track and close its open ends; a lay is refused over a drop past the
      bank limit beside the cell. Verify: core tests of the span's lowest
      points at the middle and both ends, its winding, and `bank_at`.
      How it looks on real ground is for the desktop session's playtest.
- [x] 3.24 Design 37: no track through a tree or a cactus, and no tufts
      on a laid cell. Verify: app tests of the refusal keeping its good
      and of the bare cells. The refusal on a real cactus is for the
      desktop session's playtest.
- [ ] 3.25 Design 38: the `rail-yard` preset and its plan recipe, the
      spur laid when the yard is finished, the yard's panel at its door,
      Build setting the car on the spur, the cars moved off the workbench.
      Verify: core tests of the spur's cells and of the yard's build rule;
      app tests that a car is built only at a finished yard (refused at an
      unfinished one and with no track), that it stands on the spur with
      the pack paid in one line, that the spur is laid once and cannot be
      taken up, and that a save holding a car good from the workbench
      keeps it and can still set it down.
- [ ] 3.26 Design 39: the railway's recipes behind the Rail missions.
      Verify: the lock tests of `infrastructure-missions` task 3.8.
- [ ] 3.27 Stills of the rail yard: the preset in the planner, a finished
      yard with its spur, its panel, an engine built onto the spur, and
      the workbench before and after. For the desktop session's stills.
      Taken 2026-12-06 (`docs/screenshots/fixes-2026-12-06/02-*`) with
      `PBD_YARD_SHOT` (measurement only: opens a finished yard's panel, or
      asks its Build for a car) beside `PBD_PLAN_SHOT`.

## 4. Verification (waits for phase 5)

- [ ] 4.1 In-game captures beside the mockup's shots, by day and night.
- [ ] 4.2 A step video (or screenshots, while they stand in) for the owner's
      gate.

## 5. Phase 3: hand carts and horse carts (added 2026-11-22: "we also need to add basic carts to phase 3 as well, and horse carts too")

- [x] 5.1 Design 9 and 10 and M38 version 2: the Carts and horses tab marks
      the hand cart and the horse cart as phase 3 (a hand cart added beside
      them), and a Road or not tab drives both carts on a gravel road, a dirt
      track and open ground at design 9's factors, Drive off by default, lit
      at night. Screenshots in `docs/screenshots/town-missions-tree/`.
- [x] 5.2 `roads::wheel_factor` and its `roads.ron` table (design 9). Verify:
      `pbd-core` tests that a cart off the road moves at a quarter of its
      road speed, on dirt at 0.6, in a ford at 0.5, and at the lower factor
      with its axles on two surfaces.
- [x] 5.3 The wheel, hand cart and horse cart recipes, goods and icons; the
      place action that makes a vehicle record and the take-up that undoes
      it. Verify: a save test that a cart left with goods in its hold is
      where it was, loaded, on reopening.
- [x] 5.4 Pulling a hand cart and driving a horse cart; the hold on C.
      Verify: an app test that letting go keeps the record and its hold.
      Built (2026-11-23): the hold shows in the pack (I or Tab) beside a cart
      or from its seat, at its own size; a C key of its own for carts is not
      built.
- [x] 5.5 The horse: the `horse` species appended with status Bought, the
      stable keeper and the 120-coin sale, hitching in one transaction.
      Verify: a test that every existing world's wild herds are unchanged
      animal for animal, and that hitching writes both records or neither.
      Built (2026-11-23): the town's trader sells the horse (the stable
      keeper waits for a roster role, design 11); hitched is the cart's one
      record naming the horse, so it is written whole or not at all.
- [x] 5.6 The cart and horse models, lit by the field, looked at close up
      (CLAUDE.md, "No obvious primitives"). Verify: captures by day and at
      22:30 beside M38's shots. Built (2026-11-23): captures
      `docs/screenshots/land-transport/game-*` (lavapipe, no frame times);
      the motion is the owner's to judge on a run of their own.
- [x] 5.7 Design 12: the carts in `timber` and `iron`, the horse and the herd
      in the `coat` texture, smooth-shaded lofted forms. Verify: builder
      tests that every model's UVs and normals are whole and smooth across a
      body; BEFORE | AFTER captures of each cart and each species, by day and
      at 22:30, no `LATE_PIPELINE`. Built (2026-11-23): captures in
      `docs/screenshots/land-transport/` and `animal-husbandry/` (lavapipe; a
      capture does not warm, so its log lists late pipelines by design).
- [x] 5.8 Design 13: a plodder hitched to the horse cart at its own speed.
      Verify: tests that a plodder is hitched by the one-record hitch, reads
      back after a reload, drives at `plodder_mps`, and that an old save's
      horse cart reads unchanged; a capture of a plodder in the shafts.
- [x] 5.9 Design 14: riding a kept plodder or the bought horse. Verify:
      pbd-core tests of the ride's step (speed, turn, the step refused);
      app tests of mounting, getting off, a reload while mounted (back
      beside it, dismounted), a hitched animal refused, and an old save's
      animal records unchanged; captures riding a plodder by day and night.
