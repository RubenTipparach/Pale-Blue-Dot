# Tasks: infrastructure-missions

Phase 4a. Approved for build (owner, 2026-11-29: "Approved everything for
build. Only thing that I wanted extra was aquaducts (made of stone or
wood)"). Section 1 is the write-up and the mockup; sections 2 to 4 are the
build.

## 1. The write-up and the mockup

- [x] 1.1 This change: proposal, design, tasks and the
      `player/infrastructure-tree` spec delta; `openspec validate --all`
      passes.
- [x] 1.2 `early-power` says its missions are this tree's Power branch
      (design 1, 2, 11, 12); `town-missions-tree` notes that its Roads moved
      here, with the owner's words (design 13).
- [x] 1.3 M33 version 12: the INFRASTRUCTURE tab (`#infrastructure`, `#power`
      redirects), Power as a branch, MISSION and RECIPES, the bot run off
      until Step or Play; the TOWN tab without roads; the info modal; icons by
      `tools/art/infrastructure_icons.py`.
- [x] 1.4 Screenshots in `docs/screenshots/infrastructure-missions/`
      (headless Chromium, software rendering, said so).
- [x] 1.5 The tracker's M33 card and roadmap step 4a, `mockup-work.md`.
- [x] 1.6 Published and the owner's review: approved for build,
      2026-11-29.

## 2. Moving the roads (the game; waits on a request)

Another change is editing `missions.ron` and the missions code now, so none
of this is done in this round.

- [x] 2.1 `assets/config/infrastructure_missions.ron`: Stoneworks and Roads
      with the moved ids, objectives, counts and coins unchanged, and Town to
      town; `town_missions.ron` without the Roads branch, `wheels` off
      `first-job`, `wheel` unlocked by `first-job`. A `pbd-core` test that
      both load as strict trees with one root each and share no moved id.
      Done (2026-12-01): 44 missions; the infrastructure tree's own
      `stone-wall` and `lamps` are `town-wall` and `line-lamps`, so no id is
      in both trees; `first-job` unlocks the grinder and the wheel.
- [x] 2.2 A third `Chain` and the `infrastructure_missions` record, opened by
      `first-job` (design 1). Tests: no record before, the record after, the
      town record untouched.
- [x] 2.3 The migration (design 5): done and open moved missions and their
      counts and focus carried from the town record on open; coins under the
      old `town_missions:<id>` key never paid twice. Tests: a world with
      `pave` done and `join` half done opens with both as they were and pays
      nothing; a rollback build still reads its town record.
- [x] 2.4 `Chain::recipe_open` over three chains; the wheel open for a world
      with `first-job` done.
- [ ] 2.5 (built 2026-12-01; for the playtest: the tab and the HUD have no
      app test) The Missions tab's INFRASTRUCTURE tab, the HUD focus across three
      trees, the toast on opening. The locale keys moved from
      `town_mission.<id>.*` to `infra_mission.<id>.*`.
- [ ] 2.6 (for the playtest) Captures: a migrated world's two trees, before and after.

## 3. The new branches (each after its system)

- [ ] 3.1 (the missions are in the tree, pending: no system raises `pave
      towns` or `pave street` yet) `pave` `towns` and `street`: Town to town and A street to the door
      (today).
- [x] 3.2 `site` and `raise` from the building planner's events (the
      desktop's `raise_site_missions`; a town's claim, 150 m, scopes `raise
      <site>:<preset>` for its asks): Lay a plot,
      Raise a building (today).
- [ ] 3.3 (Raise a palisade, A stone wall (`town-wall`) and A wall tower
      count `raise` by cells and are live; A gate in the wall and Wall a
      town wait on a `walled` event) The Town walls branch on `raise` by preset and cells and
      `walled`, with `building-planner` task 5.4's wall presets; `bp-well`
      with the well preset. (Was the Civil works branch, dropped 2026-11-29.)
- [ ] 3.4 (`ask` and `commission` count asked structures handed in,
      `job build`, and are live; `grow` waits on town growth's stages)
      `ask` and `grow`, with town growth on the grid (M15, M22): `ask`
      counts a handed-in want mission, the house mission first
      (`town-growth` design 5).
- [ ] 3.5 The Power branch, with `early-power`'s build. Placed
      (2026-12-01): its 17 missions in the tree; Cut gears, Dress
      millstones, Wind a dynamo, Lamps on the line, Bake a loaf and the
      motor and bellows crafting count today; the kinds of design 2 (`rise`,
      `grind`, `drive`, `flow`, `power`, `pole`, `line`, `sluice`) are in
      `Kind` and wait for the power systems to raise them.
- [ ] 3.6 (placed 2026-12-01, eight missions on `auto`, which nothing
      raises yet) The Automation branch (`early-automation` design 7, eight
      missions with `aqueduct`, `boats` and `belt`), with that change's
      build; M33's Infrastructure tab gains it (the mockup session).

- [x] 3.7 Towns ask for structures (design 11): trading post, inn and
      church presets in `blueprints.ron` (`building-planner`), the asked
      roster (those, house, market stall, well) and payouts in
      `town_growth.ron`, posting by stage, handing in on a finished site of
      the preset in the claim, the `commission` mission. Tests: payout from
      piece count with its floor; a church only from the town stage; a site
      outside the claim or of another preset does not hand in; an older
      growth record loads with none open. Dock and train station: phase 5.
      Built as a town job, `JobKind::Build`, on a board place of its own
      (`jobs.ron` `asked`): no growth record is needed, and a save with no
      ask taken loads as it was. The church is asked by a walled town or a
      harbour until towns grow by stage.

## 4. Proof

- [ ] 4.1 (for the playtest; held by the owner 2026-12-01: "instead of testing infrastructure missions, lets finish building those features") The bot plays the tree to its last live mission (CLAUDE.md,
      "Demos"), for the owner's batch.
