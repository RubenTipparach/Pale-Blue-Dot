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

- [ ] 2.1 `assets/config/infrastructure_missions.ron`: Stoneworks and Roads
      with the moved ids, objectives, counts and coins unchanged, and Town to
      town; `town_missions.ron` without the Roads branch, `wheels` off
      `first-job`, `wheel` unlocked by `first-job`. A `pbd-core` test that
      both load as strict trees with one root each and share no moved id.
- [ ] 2.2 A third `Chain` and the `infrastructure_missions` record, opened by
      `first-job` (design 1). Tests: no record before, the record after, the
      town record untouched.
- [ ] 2.3 The migration (design 5): done and open moved missions and their
      counts and focus carried from the town record on open; coins under the
      old `town_missions:<id>` key never paid twice. Tests: a world with
      `pave` done and `join` half done opens with both as they were and pays
      nothing; a rollback build still reads its town record.
- [ ] 2.4 `Chain::recipe_open` over three chains; the wheel open for a world
      with `first-job` done.
- [ ] 2.5 The Missions tab's INFRASTRUCTURE tab, the HUD focus across three
      trees, the toast on opening. The locale keys moved from
      `town_mission.<id>.*` to `infra_mission.<id>.*`.
- [ ] 2.6 Captures: a migrated world's two trees, before and after.

## 3. The new branches (each after its system)

- [ ] 3.1 `pave` `towns` and `street`: Town to town and A street to the door
      (today).
- [ ] 3.2 `site` and `raise` from the building planner's events: Lay a plot,
      Raise a building (today).
- [ ] 3.3 The Town walls branch on `raise` by preset and cells and
      `walled`, with `building-planner` task 5.4's wall presets; `bp-well`
      with the well preset. (Was the Civil works branch, dropped 2026-11-29.)
- [ ] 3.4 `ask` and `grow`, with town growth on the grid (M15, M22): `ask`
      counts a handed-in want mission, the house mission first
      (`town-growth` design 5).
- [ ] 3.5 The Power branch, with `early-power`'s build.
- [ ] 3.6 The Automation branch (`early-automation` design 7, eight
      missions with `aqueduct`, `boats` and `belt`), with that change's
      build; M33's Infrastructure tab gains it (the mockup session).

- [ ] 3.7 Towns ask for structures (design 11): the dock and train
      station presets in `blueprints.ron` (`building-planner`), the asked
      roster and payouts in `town_growth.ron`, posting by the town's site
      (water, river, stage), handing in on a finished site of the preset in
      the claim, the `commission` mission. Tests: payout from piece count
      with its floor; a coastal town asks for a dock, an inland one never;
      a station only from the town stage; a site outside the claim or of
      another preset does not hand in; an older growth record loads with
      none open.

## 4. Proof

- [ ] 4.1 (for the playtest; held by the owner 2026-12-01: "instead of testing infrastructure missions, lets finish building those features") The bot plays the tree to its last live mission (CLAUDE.md,
      "Demos"), for the owner's batch.
