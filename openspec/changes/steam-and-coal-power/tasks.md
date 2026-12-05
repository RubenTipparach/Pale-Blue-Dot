# Tasks

## 1. The write-up

- [x] 1.1 Proposal, design, spec delta and tasks, committed before code.
      Verify: `openspec validate --all`.

## 2. The rule (pbd-core)

- [x] 2.1 `pbd_core::steam` and `assets/config/steam.ron`: the fuels' heats,
      the firebox, the bucket, the engine; validated, with the code defaults
      held to the file. Verify: the steam settings tests.
- [x] 2.2 `steam::Tender`: fuel and water kept as seconds of fire from a
      checkpoint, for a boiler that travels (the trains' locomotive).
      Verify: its tests.
- [x] 2.3 Blocks `steam boiler` and `steam engine` at the next free codes;
      the `steam-boiler` station; the four firing recipes and the two block
      recipes; values and names. Verify: the material code, station, recipe
      book, values and locale tests.
- [x] 2.4 The engine as a shaft source, by `steam::engine_kw` from the
      boilers beside it. Verify: core tests of one engine, two on one
      boiler, and none steaming.
- [x] 2.5 The rolling mill and the advanced blast furnace as shaft
      consumers (`shaft-rolling-mill`, `shaft-blast-furnace` in
      `power.ron`); their recipes without a motor. Verify: a core test that
      a mill on a shaft rolls and one with no drive does not.

## 3. The game (pbd-app)

- [x] 3.1 The host's tick gives each engine's supply to its shaft network
      and clocks the two smelters on their shaft's share. Verify: an app
      test: a fired boiler, an engine, a shaft and a rolling mill make
      plate; the fire out, nothing moves.
- [x] 3.2 An old save with a rolling mill on a water mill's line opens
      unchanged and still rolls. Verify: an app test.
- [x] 3.3 What the eye reads at the engine and the boiler. Verify: a test
      of the lines.
- [x] 3.4 Electricity stays shelved. Verify: a test that `phases.ron` still
      plays 4 and shelves every electric recipe, and that no steam recipe
      takes an electric good.

## 4. Missions

- [x] 4.1 The Steam branch in `infrastructure_missions.ron`, its words in
      the locale file, its `drive` events. Verify: the tree and events
      tests.

## 5. The look

- [x] 5.1 `tools/art/steam_props.py` bakes the boiler, its chimney, the
      engine, its flywheel and a smoke puff into
      `assets/models/props/steam_props.glb`; the icons by a committed
      script. Verify: the bake's `--check`; a model test.
- [x] 5.2 The models placed on their cells, lit as the terrain is; the
      flywheel turning with its network and smoke over a burning fire.
      Verify: the model tests (baked, textured, smooth; the flywheel about
      its own axle; a puff swells and thins away). Seeing them stand, turn
      and smoke in the game is 5.3's.
- [ ] 5.3 How they look and play, by day and at night; the bot plays the
      Steam branch. For the desktop session's playtest. Owed with it: a
      close look at both models (CLAUDE.md, "No obvious primitives"), which
      a cloud session cannot render, and the frame cost, not measured.

## 6. The record

- [x] 6.1 The tracker's roadmap rows, `mockup-work.md`, CLAUDE.md's roadmap
      lines, `advanced-smelting` and `early-power` pointers.
