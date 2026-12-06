# Tasks

Built last in phase 1, once tool crafting, farming, herding and cooking are in.

Done on `claude/starter-missions` (2026-11-14): tests in `pbd_core::missions` and `pbd_app::missions`, captures in `docs/screenshots/starter-missions/`. The chime in 3.2 waits for an audio engine (design 12); the owner's video waits for the batch.

## 1. Rules

- [x] 1.1 `pbd_core::missions`: the chain from data, objective matching, progress, opening by `needs`. Verify: core tests of a chain walked by a list of events, and of a state-met mission completing on open.
- [x] 1.2 The `missions` record in the save; old worlds start the chain with state-met missions done. Verify: format round-trip; an old save opens with "make tools" done.

## 2. The chain

- [x] 2.1 `assets/config/missions.ron` with the nineteen missions above, the counts tuned to 1-3 minutes each. Verify: a data test that every `what` names a known good, recipe, block or species.

## 3. In the game

- [x] 3.0 The HUD line's setting (design 14) and the pending rows' load log (design 8). Verify: a settings round-trip test; a core test that an awaited name makes a mission pending and its dependents open.

- [x] 3.1 The events fed from crafting, dig and place, fishing, farming, husbandry, cooking and smelting. Verify: an app test per kind.
- [x] 3.2 The Missions tab and the HUD line, stone-and-wood kit, with a chime on completion. Verify: captures of the tab and the HUD.
- [x] 3.3 A scripted run (a capture instrument, `--missions`) through the whole chain on a fresh world, from the first dig to the farm meal (tool crafting merged, design 18). Verify: the log shows each completion; screenshots in `docs/screenshots/starter-missions/`.

## Homestead missions and the bot (design "Missions that show off the game")

- [x] H.1 The `eat`, `fell` and `night` objective kinds in `pbd_core::missions`, raised where eating, felling and the clock already act. Verify: core tests that each counts once per deed and that an old world's missions record reads unchanged.
  - `eat` is raised by `kitchen::eat` with the dish's code; `fell` by `take_log` on the axe's last log from a tree; `night` by `missions::night_watch` when the clock passes 20:00 with the player within 30 m of a light in the world's edits. All three are in `Kind::LIVE`, so `fell` is no longer pending. Tests: `eat_fell_and_night_count_once_per_deed`, `an_old_missions_record_reads_unchanged`.
- [x] H.2 The Homestead chain in `missions.ron`, opened by the starter chain. Verify: the load test names no unknown item; the chain is reachable (every `what` has a recipe or a source).
  - Superseded by the tree (design "Missions are a tree that unlocks the tech"): the six Homestead missions were written and then dropped in the same branch, never shipped, and `bread`, `flock` and `feast` are the tree's ids now.
- [ ] H.3 The bot's goals in `assets/showcase/phase-1-loop.ron`: the starter chain, then Homestead, played through the player's inputs (`step-videos` 5.1, 5.2). Verify: a run ends with every mission of both chains done in the save, and `SHOWCASE_END`.
  - Superseded by T.5. The old line was played to `pen`, its fourteenth mission, in one clean run (`step-videos` 5.2); `smelt` and everything after it could not be: **no ore in the world.** The generator never writes `Material::Ore` (`column::material_at_depth` gives sod, soil, then stone; only the test terrain in `terrain.rs` has ore), so nothing a player digs yields ore or coal. The same blocks the tree's `ore` and the rest of mining and smelting until ore is in the ground, which is a generation change (a new generator version, written up first).

## T. The mission tree and unlocks (design "Missions are a tree that unlocks the tech")

- [x] T.1 `unlocks` on missions and a recipe lock in `pbd_core` (one rule, used by the pack, the bench, the forge and the campfire). Verify: core tests that a locked recipe cannot be crafted, a mission's completion unlocks its list, and a recipe no mission names is open.
  - `MissionEntry::unlocks` (resolved and checked against the recipe book), `Chain::unlocked_by` and `Chain::recipe_open`. The app derives `missions::RecipeLocks` each frame from the chain, the record and the world, never stores it; `craft::press` (pack and bench), `forge::work` and `kitchen::work` refuse a locked recipe with "Opens with: <mission>". Tests: `a_mission_unlocks_its_recipes`, and the shipped tree locks `stone-axe`, `planks`, `workbench`, `rod`, `forge` and `flatbread` at the start and opens every `unlocks` by its end.
- [ ] T.2 The full tree in `missions.ron` (design "The full tree": trunk, fishing, farming, herding, mining and smelting, cooking, light and building, getting about), with the new kinds `fell`, `eat`, `pour`, `night`, `reach`, `swim`, `board` and the new recipes `fence`, `gate`, `campfire`, `torch`. Verify: the load test; every branch is reachable from the trunk; every `unlocks` names a real recipe.
  - First pass, built: the trunk (`gather`, `axe`, `wood`, `planks-rope`, `crafting-table`, `stone-tools`), fishing (`rod`, `go-fishing`), farming (`find-seeds`, `till`, `plant`, `harvest`), herding (`fence`, `tame`, `pen`, `collect`), mining and smelting (`dig-deep`, `ore`, `forge`, `smelt`, `bronze-tool`, `iron`), cooking (`fire`, `cook-fish`, `bread`, `eat`, `farm-meal`, `fried-egg`, `feast`) and light and building (`build`, `torch`): 31 missions with their `unlocks`. The stone axe is made by hand (stone, fibre, a log) and `fence`, `gate` and `torch` are new recipes; `fence`, `gate` and `torch` are counted as `recipe:` crafts, since the kit still deals them to every world. Cooking needs `go-fishing` and `harvest` (a needs list is "all of"; "one of farming or herding" is not expressible yet).
  - Second pass (with TS.1): the whole of M33 version 3 is in `missions.ron`, and the new kinds are raised where the game acts: `pour` when a full bucket is poured (`digging`), `species` when a catch is a kind this world never landed and `waters` (`sea`, or `fresh` for water standing above the sea's level) on every catch (`fish::report`), and `open` (the map screen), `reach` (`marked`, `reef` under a swimmer, `town` within 60 m of a terrace), `swim` (metres with the feet under the sea's level) and `board` and `travel` (a rowboat or cog, and the metres it goes) in `missions::about_watch`. All are in `Kind::LIVE`; the shipped-tree test plays them.
  - Differences from M33, recommendation taken (ask only with screenshots): there is no way to mark a place on the map yet, so "Read the map" counts walking 200 m from where the map was read; "Three kinds of fish" counts kinds new to the world, not to the mission.
  - Was pending: `bait` waited for a bait good, and the kit dealt fences, gates and torches to every world. Both closed by G.1 and G.2 (2026-11-16); "Read the map" counts a real mark (G.3) and "Three kinds of fish" kinds new to the mission (G.4).
- [x] T.3 Old worlds keep everything: finished missions done, and anything crafted, carried or placed counts as unlocked. Verify: a test opens a save from before the tree and crafts every tool it could before.
  - A recipe stays open when the world holds what it makes (a tool owned at its tier or better, an item carried, a block placed) or a done mission crafted it, so the old line's done ids keep planks, rope, the workbench and the tools open even where the tree put a new step before them (`wood`). Tests: `an_old_world_keeps_what_it_could_make` (core) and `an_old_world_joins_with_what_it_holds_and_a_record_reads_back` (app).
- [x] T.4 The locked silhouette and its mission name in the recipe lists. Verify: captures of the bench and the pack with locked and open recipes.
  - A locked recipe's picture is a dim silhouette everywhere it is listed: the bench's recipe wells, the pack's recipe list and drop-down, the result well, and the forge's and the campfire's rows (`craft::SILHOUETTE`, `LockTint`). The CRAFT plaque reads LOCKED and the stations' plaques grey; the result well's tooltip, the bench's line, the forge's and campfire's rows (`LockLine`) and the refusal note say "Opens with: <mission>".
  - Captures: `docs/screenshots/recipe-locks/bench.png` (stone tools and fences open; forge, bucket, bronze and iron tools as silhouettes, the iron pick picked and LOCKED) and `pack.png` (a new world after gathering: the workbench locked). Found while capturing: a tool's tier-less name let a done stone-tools mission open the bronze and iron tools; only the stone tier counts now.
- [ ] T.5 The bot plays the tree: trunk, branches, cooking, each a goal (`step-videos` 5.x). Verify: a run ends with the tree done in the save and every unlock seen.
  - One showcase per branch, chained on one `--world` (`assets/showcase/phase-1-<branch>.ron`), each from the world the earlier ones left, nothing set. Results on 2026-11-16 (M4 Max, windowed, real time):
    - trunk: passes from a new world, `gather` to `fire`, about 7.5 minutes.
    - fishing: passes, `rod` and `go-fishing`, under 2 minutes.
    - farming: passes, seeds to the harvest with the bucket filled at the sea and poured, about 2.5 minutes with the six days sped up.
    - herding: stalls at `tame` (fences and gate done): the nearest hen is across terraces the bot cannot cross in time.
    - cooking: `cook-fish`, `eat` and `bread` pass; `fried-egg` waits on herding's eggs.
    - light: `build` and `torch` pass, in a run resumed at its second shot after the torch's materials were added; not yet in one fresh run of the final file.
    - about: the map is opened; stalls on the 200 m walk; swim, reef, town and boat are not played yet.
    - mining: written, not run: no generated ground holds ore until generator version 10.
  - Stills of each passing branch are in `docs/screenshots/step-videos/phase-1-<branch>/`.

## TS. The tree in the game (M33 version 3 approved: "that tree is better, I approve", "implement in game", 2026-11-15)

- [x] TS.1 `missions.ron` as the strict tree (design "One parent per mission"): one parent per mission, `after` gates, fire in the trunk, cooking spread to its food. Verify: core tests that every mission has at most one parent, every `after` names a mission, and the tree is reachable from `gather`; the old-world tests still pass.
  - `MissionEntry::after` (hidden gates) and a check that a mission names at most one parent and every `after` names a mission; `Progress::standing` opens a mission only when its parent and its gates are done. `missions.ron` is M33 version 3's 42 missions, its parents and its one gate (`water-field` after `go-fishing`). New kinds `pour`, `species`, `waters`, `reach`, `swim`, `board`, `travel` and `open` are declared but not raised yet, so `water-field`, `three-kinds`, `sea-fishing` and getting about are pending (shown as not in this build, met for those after them); `bait` waits for a bait good. One difference from M33: `find-seeds` counts 2 seeds, dug or picked, not one of each.
  - Tests: `the_shipped_chain_names_only_what_the_build_knows` (one parent each, gates name missions, every mission reachable from `gather`, the fire before every branch, the live tree played to the end), `an_after_gate_holds_a_mission_shut`; the old-world tests pass with `fire` closed by the rod a world holds.
- [x] TS.2 The Missions tab (O) drawn as M33's tree: the cards with their states, the one-parent elbows, branch labels, pan and zoom, and a click opening the side panel with objectives, help and unlocks, in the stone-and-oak kit with its readable type. Verify: captures beside M33's stills; no `LATE_PIPELINE`.
  - `desktop/mission_tree.rs` replaces the list: a card per mission (title, branch or "after ...", DONE / NOW / OPEN / LOCKED / NOT YET, each objective with its check and count, and what it unlocks), the one-parent elbow lines coloured by state, the branch names on oak plaques, pan by drag, zoom by the wheel about the pointer, F to fit the whole tree, and a click opening the stone side panel (objectives, help, unlocks, needs and gates, opens next). It opens on the current mission and follows it until the view is moved. The layout is M33's (`layout`, pinned by `the_tree_is_laid_out_as_m33_lays_it_out`); `missions.ron` names each mission's `branch` as M33 does. Text is the game's UI text at 8-13 px and the kit's lettering for badges and headings.
  - Captures beside M33's stills: `docs/screenshots/mockup-mission-tree/game-1-fitted.png` (beside `1-fitted.png`) and `game-2-panel-go-fishing.png` (beside `2-panel-go-fishing.png`), taken with `--menu missions --missions 45 --tree-select <id|fit>` (`--tree-select` is a capture instrument). A windowed run opening the tab logged no `LATE_PIPELINE` (a `--capture` logs every pipeline as late, with or without the tab, since it skips the loading screen).
  - Not like M33: no item icons on the cards (the unlocks are named instead), and no bot-run controls (those are the mockup's).
- [x] TS.3 Zoom by whole pixels (design "Zoom by whole pixels"): zoom fully virtual (the owner's choice): the art is never scaled; each level a designed view of card size, detail, gaps and type in whole UI pixels; pan snapped to whole pixels; the wheel steps a level about the pointer, F fits; in the game's tab and in M33. Verify: captures at every zoom level with no torn frame (crops at 4x); a test that every level is whole pixels.
  - Game: `LEVELS` in `crates/pbd-app/src/desktop/mission_tree.rs` (seven levels, opens at 4, the native card), `relayout` sizes and places the parts per level, `place` only translates. Tests `every_level_is_whole_pixels` and `a_level_step_keeps_the_point_under_the_pointer`. Captures at every level and fitted, `docs/screenshots/mission-tree-zoom/level-<n>.png` and `fit.png` (`--menu missions --missions 45 --tree-zoom <n>`; `--tree-zoom` is a capture instrument), and 4x nearest-neighbour crops of the current card's corners, `crop-level-<n>.png` and `crops-4x.png`: the frame's corners are the same pixels at every level, no seam.
  - M33: `LEVELS` in `docs/mockups/mission-tree/tree.js` and the `#world.lv<n>` rules in `mission-tree.html`; stills at every level on this Mac's GPU (Chromium, `--use-angle=metal`, 1440x900 at 2x) in `docs/screenshots/mockup-mission-tree/zoom/`, with the same 4x corner crops.


- [x] TS.4 M33's new look in the game (design TS.4): one card shape scaled in ten steps (0.1-2) at twice the gaps, icon tiles at 0.6 and below with the full card on hover, mission icons on the cards (`missions.ron` `icon`), pan bounds, Fit. Verify: the whole-pixels test over the new levels, a test that every mission's icon exists, and captures at 1, at Fit and with a hovered tile beside M33's.

## G. Closing the gaps (owner, 2026-11-16: "fix the gaps"; design "Closing the tree's gaps")

- [x] G.1 Bait: the `bait` good and its icon; found in wet ground at the shore (`gather.ron` `bait_one_in`, `bait_band_m`); a cast with bait in the pack is baited, bites more readily (`fauna.ron` `bait_bite`), and a landed fish uses one; the kind `baited`; "Dig for bait" live, `awaited` empty. Verify: core tests that bait turns up only in the shore band, in about a third of cells, never from a placed block; that a baited line's bite factor is raised; the shipped-tree test with no pending mission.
- [x] G.2 A new world's kit leaves out fences, gates and torches; the grants and the version stand. Verify: the kit test (nine slots full, none of the three); an old save at kit 3 is still dealt its fences.
- [x] G.3 The map's mark: right-click sets, moves or clears it; a pin on the map; the `map-mark` record; `reach marked` within 8 m of a mark set 200 m or more away. Verify: tests of the reach rule and of the record's round trip; a capture of the map with a mark.
- [x] G.4 `species` counts names new to the mission (`Progress::seen`). Verify: a core test that the same kind twice counts once and three kinds close it; an old record without `seen` reads.
- [x] G.3b Up to four waypoints (design "G3, revised"): a fifth removes the oldest, a click on one removes it, the record at schema 2 reading schema 1. Verify: core tests of the cap and the old body; map tests of add, cap and click-to-remove; a capture with several waypoints.
  - Built 2026-11-16: `pbd_core::map::{MARKS_MAX, add_mark, read_marks}`, `MARK_SCHEMA` 2; `map_screen::{marks_of, store_marks, mark_removed, mark_click}`, a left click under 4 px of movement or a right click within 12 px of a pin's head removes it; four `MapMarker::Mark(k)` pins; `--map-mark-east` repeatable. Tests: `a_fifth_waypoint_drops_the_first`, `right_clicks_add_waypoints_and_a_click_removes_one`, `the_waypoints_are_a_saved_record`. Capture: `docs/screenshots/map-mark/waypoints.jpg` (lavapipe).
- [ ] G.5 The bot's `Mark` and `ToMark` acts, and `phase-1-about.ron` using them. Verify: the showcase parse test; the run itself on the owner's machine, with herding and mining (T.5).
  - Built 2026-11-16 (G.1-G.4), in a cloud container:
    - G.1: `Good::BAIT` ("bait worms", `items/goods/bait.png` from `tools/gen_item_icons.py`); `GatherSettings::bait` (`gather.ron` `bait_one_in: 3`, `bait_band_m: (-2.0, 1.0)`), a third find in `digging` beside the seed and the fibre or stone; `Fishery::baited` set at the cast, the bite factor through `FishingSettings::baited` (`fauna.ron` `bait_bite: 0.5`); a landed fish takes one bait before `record_catch` writes the carried slots, and gives it back if the fish is let go; `Kind::Baited`. Tests: `wet_ground_at_the_shore_gives_bait_in_a_share_of_cells`, `bait_makes_fish_bite_more_readily`, the shipped-tree test (no pending mission, bait played), and the app's `a_new_world_starts_at_the_first_mission_and_the_line_follows` through "Dig for bait".
    - G.2: `hotbar::EARNED` left out of `Hotbar::starting_kit` only. Tests: `a_new_world_is_dealt_the_base_and_every_grant_but_the_earned`; `a_save_from_before_farming_is_dealt_no_free_station` still deals an old save its 24 fences.
    - G.3: `pbd_core::map::Mark` (`MARK_KIND` `map-mark`, `MARK_FAR_M` 200, `MARK_NEAR_M` 8); `map_screen::mark` (right click: set, move, or clear within 12 px), `mark_of`, `store_mark`, the pin (`MapMarker::Mark`), "right-click mark" on the map's key line; `missions::about_watch` counts `reach marked` off the saved mark. Tests: `a_far_mark_is_reached_within_eight_metres`, `a_right_click_sets_moves_and_clears_the_mark`, `the_mark_is_a_saved_record`. `--map-mark-east <metres>` is a capture instrument. Capture: `docs/screenshots/map-mark/mark.jpg` (lavapipe).
    - G.4: `Progress::seen`, optional in the record. Test: `a_kind_of_fish_counts_once_a_mission`, which reads a record without it.
  - G.5: `Act::Mark(metres)` and `Act::ToMark` in `desktop/showcase.rs` (the pointer moved over the open map and the right button pressed, as `Hands::pointer`), and `phase-1-about.ron` marks 230 m away and walks there. The file parses (`every_showcase_file_parses`); the run is the owner's, with herding and mining, on real hardware.

## J. The goals on the HUD and the jingle (owner, 2026-11-17; design "The goals on the HUD, and a jingle")

- [x] J.1 The goals block at the left: the title, every objective with its check and count, dimmed when met, "MISSION COMPLETE" for the notice. Verify: an app test of the rows for a mission of three objectives; captures mid-mission and at a completion.
- [x] J.2 The labels rewritten as instructions; metres on distance goals. Verify: the load test; the tests that read the line.
- [x] J.3 `mission_done` in `gen_sfx.py`, played once when a mission closes. Verify: the sfx checks (`inspect_sfx.py`), a spectrogram, an app test that one close plays one jingle.
  - Built 2026-11-17: `desktop/missions.rs` (`goals_view`, `goal_words`, `show_goals`; `GOALS_AT` (6, 62) UI px, four rows); `MissionDone` from the counting, `mission_done` in `audio/hooks.rs` and `cues.ron` (-6 dB, Menus); 67 labels in `missions.ron`. Tests: `the_goals_list_every_objective_and_a_finished_mission_all_met`, `a_distance_goal_counts_in_metres`, and the new-world test reads one `MissionDone` for "gather". Captures: `docs/screenshots/mission-goals/` (lavapipe). The jingle: revised 2026-11-18 to one 0.8 s ding (`inspect_sfx.py check` ok). Not heard: only the owner's ears approve a sound.

## Playtest notes (owner's playtest, 2026-11-22; `docs/plans/2026-11-22-playtest-todo.md`)

- [ ] P.1 The `pack` mission after `gather`: coded; built, tested, and seen on a new world and an old one.
- [ ] P.2 The `reef` mission is "Get a reef" (`gather block:reef rock`): coded; built, tested, seen.
- [ ] P.3 A pack icon for the `pack` mission.

## Fixes of 2026-12-05 (owner, from the game)

- [ ] F.1 Dig for bait before Go fishing, its bait catch dropped (design "Dig for bait before Go fishing"). Verify: a core test of the order and of old records part-way, dug and fished. A still of the reordered branch is for the desktop session.
- [ ] F.2 The branch plaques inside their frame (design "The branch plaques on the tree"). Verify: the plaque test; stills of a few plaques for the desktop session.
- [x] F.3 The CRAFT word laid out again as its panel opens (design "The CRAFT word never goes missing"). The first fix (`relay_labels`) did not hold; the cause is `ui_park`: text rebuilt while its screen is parked is never attached in Bevy's layout. Unparking marks every `Children` under the screen changed; `relay_labels` and `pack::relay_counts` removed. Verify: `ui_park` app test (Bevy's layout, fails before the fix); captures of the workbench and rail yard panels, `docs/screenshots/fixes-2026-12-06/craft-label-*`.
- [x] F.6 An input's count has room (design "An input's count has room"): each input well's left margin is its count's overhang (`craft::count_overhang`, `space_need_wells`). Verify: `neighbouring_input_counts_never_run_together`; `docs/screenshots/fixes-2026-12-06/craft-label-counts-sheet.jpg`.
- [x] F.5 No mission card under the tab strip (design "No card under the tab strip"): the tree clipped below `STRIP_BAND` (or `TREE_TABS_BAND`). Verify: a still, `docs/screenshots/fixes-2026-12-06/craft-label-missions-under-tabs.jpg`.
- [x] F.4 Water with a can after Water the field, which unlocks the can's
      recipe (design "The watering can after the bucket"). Verify: the
      shipped tree loads with it; a core test that the recipe opens with
      Water the field and that a can's watering counts; an old world past
      Water the field opens it.
