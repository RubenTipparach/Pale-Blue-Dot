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
- [x] 2.5 (app tests 2026-12-01: `the_infrastructure_tab_shows_with_its_tree`,
      the plaque only with its tree open and a press shows it; and
      `the_hud_shows_the_infrastructure_pick_after_the_towns`, `tree_pick`)
      The Missions tab's INFRASTRUCTURE tab, the HUD focus across three
      trees, the toast on opening. The locale keys moved from
      `town_mission.<id>.*` to `infra_mission.<id>.*`.
- [ ] 2.6 (for the playtest) Captures: a migrated world's two trees, before and after.

## 3. The new branches (each after its system)

- [x] 3.1 (2026-12-01: the paving raises both, `roads::pave_happenings` by
      the core's `missions::infrastructure::events::paved`: `towns` once
      when a paved cell joins one road to two towns' footprints, `street`
      when a road runs from a building's door to a town, its cells when
      joined and one a cell after; tested in `infrastructure/events/tests.rs`)
      `pave` `towns` and `street`: Town to town and A street to the door
      (today).
- [x] 3.2 `site` and `raise` from the building planner's events (the
      desktop's `raise_site_missions`; a town's claim, 150 m, scopes `raise
      <site>:<preset>` for its asks): Lay a plot,
      Raise a building (today).
- [x] 3.3 (Raise a palisade, A stone wall (`town-wall`) and A wall tower
      count `raise` by cells and are live; since 2026-12-01 a finished wall
      raises `build wall-gate` with its gate and `build walled` when closed
      round a town's anchor, `events::wall_raised` from
      `construction::site_happenings`, tested; since 2026-12-01 the wall
      presets are plan recipes, `building::PLAN_RECIPES`, shut in the
      planner by the one lock rule until their wall mission is done or the
      world has one, `the_wall_presets_are_plan_recipes_the_wall_missions_open`;
      and since 2026-12-01 `bp-market` and `bp-well` too, unlocked by `plot`,
      the well's also held from the moment the town tree's well mission is
      open, `the_well_preset_opens_with_the_town_trees_well_mission`) The Town walls branch on `raise` by preset and cells and
      `walled`, with `building-planner` task 5.4's wall presets; `bp-well`
      with the well preset. (Was the Civil works branch, dropped 2026-11-29.)
- [x] 3.4 (`ask` and `commission` count asked structures handed in,
      `job build`, and are live; since 2026-12-01 town growth's want
      missions are `Build` jobs, so a handed-in house mission counts, and
      the steward raises `grow stage` when a town reaches a stage, so
      `grow` is live: `the_waiting_missions_are_pending_and_block_nothing`,
      `town_growth::tests`)
      `ask` and `grow`, with town growth on the grid (M15, M22): `ask`
      counts a handed-in want mission, the house mission first
      (`town-growth` design 5).
- [ ] 3.5 The Power branch, with `early-power`'s build. Placed
      (2026-12-01): its 17 missions in the tree; Cut gears, Dress
      millstones, Wind a dynamo, Lamps on the line, Bake a loaf and the
      motor and bellows crafting count today; the kinds of design 2 (`rise`,
      `grind`, `drive`, `flow`, `power`, `pole`, `line`, `sluice`) are in
      `Kind` and wait for the power systems to raise them. Wired
      (2026-12-01): the power tick raises `rise`, `flow`, `pole`, `line`,
      `sluice` and `power kwh` (`events::power_seen`, `power_made`), the
      windmill `grind <input>` on its own and on collection
      (`events::station_made`); tested in `infrastructure/events/tests.rs`
      and `a_windmill_and_a_water_mill_set_are_mission_events`. Since
      2026-12-01 (`early-power` design, "Fittings"): `drive` from a motor
      or bellows fitted and a grinder on a windmill's floor
      (`power_seen`'s `driven`), so Stone by the wind, A grinder on the
      line, Bellows at the forge and A mixer on the line are live; the
      `feed-mash` recipe and good, and `grind <output>`, make Mash for the
      herd live; tested (`the_power_branch_counts_from_the_power_tick`,
      `a_fitted_grinder_and_a_floor_grinder_are_driven`). Left: the
      fittings' look and the bot's play, for the desktop session's playtest.
- [ ] 3.6 (placed 2026-12-01; wired the same day: the settle raises `auto
      ground` and `gravel` for stations on their own, `belt`, `boat` for
      goods landed, `watered` for plots first irrigated, `fed` for a day a
      pen is fed and watered, `dusk` for a daylight switch closing, and a
      finished aqueduct its cells; tested; left: M33's tab, the mockup
      session) The Automation branch (`early-automation` design 7, eight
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
- [ ] 3.8 Design 13: every recipe a mission leads to is locked until it
      (owner, 2026-12-05). The unlocks of the table written into
      `missions.ron`, `town_missions.ron` and `infrastructure_missions.ron`,
      `control-board` held for phase 5. Verify: a pbd-core test that a
      locked recipe cannot be made before its mission and can after, a test
      that every mission's own asks are open once its ancestors are done,
      a test that a world holding the output keeps the recipe open, and an
      app test of the workbench's locks. The workbench's silhouettes
      before and after are for the desktop session's stills.

## 4. Proof

- [ ] 4.1 (for the playtest; held by the owner 2026-12-01: "instead of testing infrastructure missions, lets finish building those features") The bot plays the tree to its last live mission (CLAUDE.md,
      "Demos"), for the owner's batch.
