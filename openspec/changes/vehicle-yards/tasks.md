# Tasks

The mockups come first and are the whole of this change until the owner
approves them. Game code waits for a request (CLAUDE.md, "Write it up before
touching code"). Groups 4 to 6 are the build, listed so the mockups are
judged against what they would cost.

## 1. The mockups

- [x] 1.1 M22 Cranes and Printers, `docs/mockups/construction.html` (https://claude.ai/artifact/5sn7jHG2And3p5G18tyngJ), with `tools/art/construction_art.py` and the game's art in `construction/game/`. Verify: day and night shots in `docs/screenshots/mockup-construction/`; the print slider runs plot to roof; an overload is refused with its number.
- [x] 1.2 M23 Drydock and Hex Ship Builder, `docs/mockups/drydock.html` (https://claude.ai/artifact/YC3SViwisspS7kfu4BhMkE), with `tools/art/drydock_art.py` and the game's art in `drydock/game/`. Verify: day and night shots in `docs/screenshots/mockup-drydock/`; the water slider floats the ship off its blocks at its solved draft; the walk-the-deck view keeps the walker on the deck through the turn.
- [x] 1.3 M24 Hangar and Chibi Aircraft, `docs/mockups/hangar.html` (https://claude.ai/artifact/Jcb3oo89Vb8puHfaBUBWAm), with `tools/art/hangar_art.py` and the game's art in `hangar/game/`. Verify: day and night shots and the five presets in `docs/screenshots/mockup-hangar/`; a helicopter with no tail rotor is refused.
- [x] 1.4 Publish the three, list them on the tracker (M22 to M24) and in `docs/mockups/mockup-work.md`, and record their links here. Verify: each page carries the tracker link under its title.
- [x] 1.5 Put the two questions judged by eye (chibi proportions; hex hull blockiness) in the survey, with screenshots. Verify: they are in `docs/design/survey.html` with the shots beside them (A1, A2; https://claude.ai/artifact/HvNgkEFwnJkadM3Y3ELqi9).

## 2. The owner's review

- [ ] 2.1 Read the tracker's `reviews` for M22 to M24 and the survey answers, and fold them into this design. Verify: the stages are in `mockup-work.md`, and the quotes are in `proposal.md`.

## 3. Videos (batch)

- [ ] 3.1 A walkthrough video for each mockup when the batch is recorded (CLAUDE.md, "For now, screenshots stand in"). Verify: on the gate page.

## 4. Construction (on request, after approval)

- [ ] 4.1 Crated items as stored records; the assembly bay's queue. Verify: format tests, and an app test that a crate survives a reload where it was set down.
- [ ] 4.2 The hex printer: one layer a pass as one edit authored by the printer. Verify: an app test prints a cottage blueprint, stops it at layer 4, reloads, and finds four layers.
- [ ] 4.3 The tower crane's seat, controls and load chart. Verify: core tests of the chart at the tip and close in.

## 5. Ships (asked for 2026-12-02: "lets get working on mass transit, starting with shipyard")

- [x] 5.1 The core model (design 6 step 1): `pbd_core::vehicle::hex_ship` with the block set in `assets/config/ships.ron`, the page's hydrostatics, and the float by fourteen samples a cell. Verify: `every_preset_floats_where_the_page_floats_it` (all eight presets against the page), `a_dropped_ship_settles_at_its_solved_draft` (within 0.1 m, upright within 2 degrees).
- [x] 5.2 The builder's checks, including the gangway-to-helm walk, as typed results (their words come with the panel, 5.6). Verify: `every_preset_passes_its_checks_and_walks_gangway_to_helm` (the page's places to stand), and one failing case per check in `the_other_checks_each_fail_on_their_own_fault`, `an_unreachable_helm_is_refused`, `a_one_cell_wide_hull_is_refused`, `a_top_heavy_design_capsizes_with_its_gm`.
- [x] 5.5a The ship as a stored record in core (design 6 step 2): `hex_ship::record`, its own `ShipFile` beside the craft's, so a save without one reads as no ships. Verify: `a_ship_comes_back_from_its_record_cell_for_cell`, `a_record_that_cannot_be_is_refused` (unknown block set, layout, block; non-finite pose; a cell named twice).
- [x] 5.5b The app writes and reads the ships' file through the durable path, and a cell edit aboard is an edit in the ship's frame with its author. Verify: an app test that a ship survives a reload with its cells and pose, and that an older save opens with no ships. Part done (11.1): the file written at lay-down and at rest, and read back (`a_preset_is_laid_down_on_the_blocks_and_comes_back`; an older save with none, `saves` tests). Open: a cell edit aboard. Done with 14.2: a cell edit aboard is a `ShipEdit` in the ship's frame with its author (`a_ship_broken_block_by_block_is_saved_and_gone_with_its_last_cell`).
- [x] 5.7 The shipyard's site rule (design 7): beside the ocean, at its height. Verify: `hex_ship::site` tests: a sea shore allowed; a river or lake shore, sea out of reach, a cliff top and a footprint under the sea each refused with their reason.
- [ ] 5.3 The drydock: gate, pump, flooding and floating out. Verify: an app test that floods a dock and the ship lifts at its draft.
- [x] 5.4 Walking a hex ship's decks through the cog's `CraftDecks` path. Verify: the cog's walker tests, run on a hex ship. Done with 11.4 (`ShipDecks`, `Piece::Ship`).
- [x] 5.6 The builder panel at the drydock, its words from the locale file. Verify: an app test that a preset floats out and a failing design is refused with its check; the look is the desktop session's playtest. Done with 11.1; floating out is 11.2's float on the flooded dock.

## 7. The construction kit (design 8)

- [x] 7.1 M6's Aerial view tab (version 6, https://claude.ai/artifact/6kd3oRFMMtZ1d4FCjMiAYt#aerial; screenshots `docs/screenshots/mockup-building/aerial-*.png`): the aerial view over a coast setting out the shipyard, refused on a lake and on a cliff, and the hangar and airship hangar on a field, at night with the yards' lamps. Verify: published to M6's link, on the tracker; the owner's review.
- [x] 7.2a The yard rules in core (`building::yard`): a site's `yard` kind, never changed mid-build (`Refusal::Fixed`), working only when every piece is built; old sites read with none. Verify: `a_yards_blueprint_cannot_be_changed_and_a_houses_can`, `a_part_built_yard_does_nothing`, `a_site_from_before_yards_reads_with_none_and_writes_none`.
- [ ] 7.2b The yards' blueprints in data and the planner showing them read-only. Waits on 7.1's review, since the blueprints are what the mockup draws.
- [ ] 7.3 The yard pieces (basin cells, dock walls, caisson gate, keel blocks, crane rails and gantry, hangar doors, workbench, builder desk), baked models where they are models, with their costs. Verify: their records and costs in core tests; their look is the desktop's playtest.
- [x] 7.4 Aerial view: the aerial camera tethered within `aerial_reach_m` (50 m) and `aerial_height_m` (30 m) of the player, the live ghost and checks, the sea marked for a shipyard, Place and Esc. Verify: an app test that a shipyard is set out on a coast and refused on a lake; the feel is the desktop's playtest.

## 8. Yards and the hangar's screens (design 9)

- [x] 8.1 The yards as fixed presets in `blueprints.ron` (shipyard, hangar, airship hangar), set out with `yard` on the site, the shipyard by the ocean rule. Verify: core tests that each preset charts and passes the planner's checks, and that a shipyard site off the coast is refused. Done: the shipyard's row and its set-out (group 9); the hangar and airship hangar rows and theirs (13.1, 13.2).
- [x] 8.2 Aircraft and airship parts in core: the part table, the grids, the M24 page's numbers and checks, and the aircraft record. Verify: the page's presets give the page's numbers and pass; each check has a failing case; a record round-trips. Done (design 15): `vehicle::aircraft` (`plane`, `airship`, `record`, `roll`). `every_plane_preset_gives_the_pages_numbers_and_passes`, `every_airship_preset_gives_the_pages_numbers_and_passes`, `each_plane_check_fails_on_its_own_fault`, `each_airship_check_fails_on_its_own_fault`, `a_record_round_trips_and_a_bad_one_is_refused`.
- [x] 8.3 The part goods with their icons (a committed script in `tools/art/`), the hangar bench station and its recipes. Verify: the goods, icons, recipes and locale tests. Done: 21 part goods and rubber and the control board, icons by `tools/art/aircraft_part_icons.py`, the `hangar-bench` station and its recipes. `every_part_is_a_good_with_one_recipe_at_the_bench`, the goods, station and locale tests.
- [x] 8.4 The hangar bench opens its parts panel only in a finished hangar. Verify: an app test that F on the bench in a finished hangar opens the panel and outside one says why. Done: `f_on_a_finished_hangars_bench_opens_its_parts_panel` (a part queued from the pack there), `f_on_an_unfinished_hangars_bench_says_why`, `a_finished_hangars_bench_works_and_an_unfinished_ones_does_not`.
- [x] 8.5 The assembly screen: grid, palette from the pack, checks, Roll out writing the record and taking the parts. Verify: app tests that a valid design rolls out (parts gone, record saved) and an invalid one or a short pack is refused. The look is the desktop's playtest. Done: `a_preset_rolls_out_its_parts_taken_and_comes_back`, `a_failing_design_a_short_pack_and_an_unfinished_hangar_are_refused`, `roll_out_refuses_in_its_order_and_bills_one_part_a_cell`.
- [ ] 8.6 How the bench's panels look and work, by day and at night. For the desktop session's playtest.

## 9. The shipyard in stages (design 10; the owner, 2026-12-03)

- [x] 9.1 The shipyard preset in data (`blueprints.ron`, a `yards` row) with its footprint, basin depth and the three stages' pieces: dig pieces, structure pieces, scaffold bays. Verify: a core test charts it on a coast and counts each stage's pieces. Done: `building::shipyard`, `the_shipyard_charts_on_a_coast_and_counts_each_stage` (380 dig, 168 structure, 20 bays on the test coast), `the_dig_goes_top_down_and_landward_first`.
- [x] 9.2 The stage rule in core (`building::yard`): the stage derived from the pieces; a piece of a later stage refused until the earlier is done; the seaward earth cells dug only after the gate stands. Verify: core tests walking a site through the three stages, refusing an early piece each stage, and that the basin is never open to the sea before the gate. Done: `a_site_walks_through_the_three_stages`, `the_basin_is_never_open_to_the_sea_before_the_gate`.
- [x] 9.3 Dig pieces struck with the pick through the durable edit path, the cell's goods to the pack. Verify: an app test that striking a dig piece removes the cell, adds its goods and advances the count, and survives a reload. Done: the dig (`digging::dig_and_place`) records the piece after its edit (`construction::record_yard_dig`); `a_shipyards_dig_piece_is_dug_counted_and_kept`.
- [x] 9.4 Structure pieces and scaffold bays built from the pack with the mallet; the panel's stage and count in the locale file. Verify: app tests for a built piece and the refusals; the locale test. Done: the site strike holds a later stage's piece with its reason (`Target::held`), the HUD's stage line (`construction::yard_stage_line`), the staging cut from built bays; `a_shipyards_dig_piece_is_dug_counted_and_kept` (the gate from the pack, the refusals), the locale test.
- [x] 9.5 `yard::working` true only with all three stages done. Verify: a core test. Done: `a_shipyard_works_only_with_all_three_stages_done`.
- [ ] 9.6 How each stage looks in the world, the dig marker, the stepped walls, the staging and the four baked props (first cuts). For the desktop session's playtest.

## 10. The shipyard made good (design 11; the owner, 2026-12-03)

- [ ] 10.1 The yard props rebuilt (caisson gate, keel block, pump house, yard office) and the new gantry crane and coping lamp, multi-material, with a contact sheet in `docs/screenshots/shipyard-props/`. Verify: the bake script's check and the app's baked-props test; the contact sheet looked at.
- [x] 10.2 The gate as a wall to the water rule; the dock's five states derived from the basin's water and the gate's record; Flood, Drain, Open and Shut at the pump house panel, through the durable path. Verify: core tests that a shut gate holds the sea, Flood fills to sea level, Open is refused until flooded, Drain empties at its rate; an app test of the panel's actions and a reload. Done: `building::dock` (`a_shut_gate_holds_the_sea`, `flood_fills_the_basin_to_the_seas_level`, `drain_empties_the_basin_at_its_rate_highest_first`, `each_action_is_refused_with_its_reason`), `pbd_app::dock` (`the_pump_house_works_the_dock_and_it_comes_back`), the panel `desktop::dock`.
- [x] 10.3 The gantry crane as a stage 2 piece after its rails; moving along and across in the finished yard. Verify: core tests of its order and its travel limits.
- [x] 10.4 The aerial view (7.4). Verify: an app test that a shipyard is set out from it on a coast and refused on a lake, and the camera never leaves 50 m. Done: `BuildView::enter_aerial` and its tether (`the_aerial_view_never_leaves_its_reach`), `construction::yard_set_out` (`a_shipyard_is_set_out_on_a_coast_and_refused_on_a_lake`). Not yet: marking the sea cells that count on the water under the ghost (the refusal names the rule); with the look, for the desktop session's playtest (10.7).
- [x] 10.5 An app test of F on yard pieces (dig piece, refused later-stage piece, built piece).
- [x] 10.6 The tree clean: pbd-app clippy with -D warnings, the fish bake test and the origin guard. Verify: those three pass. Done: the clippy hits fixed, the fish bake written again by its script (last-bit float noise from another machine's sin and cos), `townsfolk.rs`'s visitor's up through `up_of`.
- [ ] 10.7 How the yard looks and plays, by day and at night. For the desktop session's playtest.

## 11. Ships built, afloat and safe on the shore (design 12; the owner, 2026-12-03)

- [x] 11.1 The ship builder at the finished yard's office (5.6): grid, palette from the pack, checks, Lay down taking the blocks and writing the record (5.5b) on the keel blocks. Verify: app tests that a preset lays down (blocks gone, record saved, survives a reload) and a failing design or a short pack is refused. Done: the 28 `ship-<block>` goods, their icons (`tools/art/ship_block_icons.py`) and recipes at the carpenter and the forge; `hex_ship::lay` (`a_preset_lays_down_with_its_bill`, `each_refusal_comes_in_its_order`); `pbd_app::ships::lay_down` (`a_preset_is_laid_down_on_the_blocks_and_comes_back`, `a_failing_design_a_short_pack_and_a_wet_dock_are_refused`); the panel `desktop::ship_builder` (F on the office). Its look is the desktop session's playtest (11.5).
- [x] 11.2 A laid-down ship as an entity floating by `hex_ship::float` on whatever water is under each sample (sea, flooded dock, river, lake), resting on the keel blocks when dry, under the floating origin. Verify: a test that it settles at its draft in a flooded dock and rests level on dry keel blocks without creeping. Done: `hex_ship::afloat` (`a_ship_settles_at_its_draft_in_a_flooded_dock`, `a_ship_rests_level_on_dry_keel_blocks_without_creeping`; the columns' bottoms bear at `ship_stiffness_hz` and the dock's shores hold it upright while dry), `pbd_app::ships` (the column tier's water under each sample, the keel blocks' tops, its cells meshed by `hex_ship::deck::mesh`, written at rest).
- [x] 11.3 Ground contact that never flips a ship: pushes along the planet's up at each grounded sample, capped, damped, with friction. Verify: core tests that a preset driven at top speed onto a beach and onto a ledge stops, never heels past 25 degrees, and is upright within 2 degrees once floated off. Done: `vehicle::ground` (`assets/config/grounding.ron`), `a_ship_driven_ashore_stops_upright_and_floats_off_upright` (the sloop and the steamer onto a beach and a ledge out of the sea).
- [x] 11.3b The same contact step for the raft, the tube and every boat on `hull::float` (one shared implementation). Verify: core tests that the raft and the tube driven onto a beach and a ledge stop, stay under the heel limit, and right themselves once floated off; the existing boat tests still pass. Done: the boats' float takes the shared step over their hull cells in place of their three legs; `a_raft_and_a_tube_driven_ashore_stop_upright_and_float_off`; every vehicle test passes.
- [x] 11.4 Walking and steering the ship through the cog's paths (5.4). Verify: the walker's tests on a hex ship; the feel for the desktop session's playtest. Done: `hex_ship::deck::solids` and `Piece::Ship` with the cog's deck riding back (`a_walker_stands_on_a_hex_ships_deck_through_a_quarter_turn`, `a_walker_leaves_a_turning_hex_ships_deck_with_its_way`); the helm, F at the wheel, W and S the telegraph, A and D the rudder (`the_helms_keys_step_the_telegraph_and_hold_the_rudder`, core `full_ahead_makes_its_speed_and_the_rudder_turns_it`). The feel is the desktop session's (11.5).
- [ ] 11.5 Building, floating out and running a ship aground, played. For the desktop session's playtest.

## 13. The hangars built in the game (design 13; the owner, 2026-12-03: "Looks good. Build it in game")

- [x] 13.1 The hangar and airship hangar rows in `blueprints.ron`'s `yards` with their bay, walls, roof, apron and mast; the shipyard's row unchanged. Verify: core tests that each preset validates and charts on a field. Done: `YardPreset::hangar` (`hangar::HangarSpec`), `each_hangar_charts_on_a_field_with_the_tabs_stages_and_counts`.
- [x] 13.2 The set-out rule: dry land, ground within a layer of the doors' cell, from the aerial view; the site's `hangar` plan, none on an older site. Verify: core tests of a field allowed and water and a slope refused with their reasons; an older site reads with none. Done: `hangar::site` (`a_hangar_is_set_out_on_dry_level_ground_only`), `construction::hangar_set_out` from the aerial view's Blueprint slot; `SiteBody::hangar` skipped when none (the site round-trip tests).
- [x] 13.3 The pieces and their five stages (`Part` and `Stage` appended), the stage rule, the counts, and the costs. Verify: core tests of the counts on both rows, the order of the stages and each stage's refusal, and every piece costed. Done: `a_hangar_is_built_stage_by_stage`, the counts test, `building_costs.ron`'s hangar rows (the cost table's tests).
- [x] 13.4 The cut: floor, walls, header, ribs, sheets, gables generated; doors, bench and mast baked by `tools/art/hangar_props.py`, with a contact sheet; the lamps the coping lamp, lighting the cell light field at night. Verify: a core cut test of a finished hangar; the bake script's check and an app test of the baked props. Done: `hangar::structure` (`a_finished_hangar_cuts_its_walls_roof_and_props`), `tools/art/hangar_props.py` and its contact sheets (`docs/screenshots/hangar-props/`, `tools/art/hangar_props_shots.js`), `the_hangar_props_are_baked_and_textured`; the lamps a baked hangar lamp, in the dock's lamp list for the cell light field.
- [x] 13.5 The panel's stage lines and counts, and F on a hangar's pieces. Verify: an app test that F builds a piece and a later stage's piece is refused; the locale test. Done: `construction::yard_stage_line` for hangars, `f_on_a_hangars_pieces_builds_the_floor_and_refuses_a_wall`, the locale test.
- [ ] 13.6 How they look and build, by day and at night. For the desktop session's playtest.

## 14. A ship's blocks change in a shipyard; out of one it is only broken, ten times harder (design 14; the owner, 2026-12-03: "yes you can modify blocks on the ship ANYTIME it is in DOCK", "blocks on ships should be aboutg 10x stronger", "thisis only outside of a dock though", "by dock I mean shipyard")

- [x] 14.1 The rule in core (`hex_ship::breaking`): the ray's cell on a ship and the empty one before it, the break time (a wooden block's in a shipyard, `breaking.time_factor` 10 times it out of one, in `ships.ron`), the placement rule (in a shipyard, an empty cell touching the ship, no newly failing check), the yield (the block's good), and the record's `edits` with their author. Verify: core tests of the times per tool and tier in and out, the ray, each placement refusal, a hole under the waterline flooding its compartment, the last cell leaving no ship, and an older record reading with no edits. Done: `hex_ship::breaking` and its tests; `check_lay` refuses a design too big for the basin.
- [x] 14.2 In the game: the ray meets the ship first; the break on the hold with the crack overlay on its cell; a ship block placed from the pack in a shipyard, refused out of one; each change written at once, the float, mesh and deck rebuilt; the ship gone with its last cell. Verify: app tests of the shipyard's footprint, placing in and out of a shipyard and back, the break times in and out against a wooden block's, the record through a reload, the last cell; the locale test. Done: `desktop::ship_breaking` (`out_of_a_shipyard_a_ship_block_takes_ten_times_a_wooden_blocks_time`, `in_a_shipyard_a_ship_block_takes_a_wooden_blocks_time`, `bare_hands_do_not_break_a_ship_block`, `a_ship_block_is_placed_in_a_shipyard_and_refused_out_of_one`) and `ships` (`a_ship_takes_blocks_in_the_shipyard_and_not_out_of_it`, `a_ship_broken_block_by_block_is_saved_and_gone_with_its_last_cell`, `a_full_pack_leaves_the_block_in_the_ship`).
- [ ] 14.3 How changing and breaking a ship looks and feels (the cracks on a hull, a holed ship settling, a wreck on the bottom). For the desktop session's playtest.

## 16. The dock's water (design 16; the owner, 2026-12-03: "water must fill before the doors open, so we should have a system that gradually lets water in, and before a ship can be built the player must pump water out, or use some kind of mechanical power (windmill or watermill) to pump out water")

- [x] 16.1 Metered flooding in core (`dock::fill`, the gate holding the rule's flow while Flood) and in the game (`pbd_app::dock::work_water`, `fill_cells_per_s` 5.0 in `blueprints.ron`), the gate opening only on a full basin. Verify: `flood_fills_the_basin_gradually_to_the_seas_level`; the app's `the_pump_house_works_the_dock_and_it_comes_back`.
- [x] 16.2 The pump needs work: `dock::PumpDrive`, `pump_rate` and `needs_work`; the hand at the pump (the panel open, F or the Pump plaque held, 1.5 cells a second) and a mechanical share through `DockDrives::set_share` (4.0 at the whole share); "Needs power or a hand at the pump" on the panel. Verify: `the_pump_needs_a_hand_or_power`, `the_shipped_rates_are_ordered`, and the app test's hand and share.
- [x] 16.3 The mill's shafts and gearboxes set the pump house's share (`early-power` design 15.4 and 16.3). Done 2026-12-04: a shaft network that reaches the built pump house (any side, 1 to 3 layers over its foot) takes the pump as a 2.0 kW consumer while the dock drains, and its share is the pump's (`dock::pump_houses`, `pbd_app::power::drive_pumps`, `DockDrives::set_share`); with no shaft or nothing turning it the pump is the hand's. Verify: `power::tests::a_windmills_shaft_drives_the_dock_pump`. How it looks and plays is the desktop session's (16.4).
- [ ] 16.4 How flooding and pumping by hand look and feel. For the desktop session's playtest.
## 17. The player pumps the dock out by hand (design 17; the owner, 2026-12-04: "need to fix pump house so players can manually pump out the water themselves", "also fix this horrendous ui to proper nineslice scaling")

- [x] 17.1 Hand strokes in core: `dock::stroke_cells`, `stroked`, `hand_stroke` (refused with the gate open or the basin dry), `wet_layers`; `hand_strokes_per_layer` 24 in `blueprints.ron` replacing `hand_pump_cells_per_s`. Verify: `a_stroke_lifts_a_set_volume`, `a_hand_stroke_is_refused_only_for_real_reasons`, `strokes_drop_the_level_layer_by_layer`, `the_shipped_rates_are_ordered`.
- [x] 17.2 In the game: F held at the pump house (or the Pump plaque) strokes on the hammer's beat, the first stroke setting the dock draining through the durable path, `DockDrives::strokes` spent by `run_pumps` into the tier and the journal; "Water 5 layers" on the panel; `Burst::PumpStroke` (`pump_stroke_pts` 0.5) in Survival. Verify: the app test `the_pump_house_works_the_dock_and_it_comes_back`; `strokes_land_on_the_hammers_beat`.
- [x] 17.3 Every 9-slice re-sliced on a rescale (`ui_kit::follow_window`, `UiKit::key_of`); the pump house panel's duplicate title cut, its X inside the corner, its actions in two columns. Verify: `a_rescale_reslices_every_panel_marked_or_not`.
- [x] 17.3b The press-and-release lever (`dock::PumpLever`, `lever_down_s` 0.35, `lever_rise_s` 0.25, `hand_strokes_per_layer` 1: a pull drains a layer, in `blueprints.ron`), the gauge and the lever handle on the panel from kit pieces, "Press F to pump". Verify: `a_stroke_needs_a_press_a_release_and_a_press`, `the_gauge_reads_the_wet_layers`, `f_pushes_the_lever_down_and_letting_go_lets_it_rise`.
- [ ] 17.4 A pump-handle motion for the hands, mocked up beside today's first (no existing held motion fits). Owed.
- [ ] 17.5 The panel's before-and-after stills on the GPU, and how pumping by hand plays. For the desktop session.

## 6. Aircraft (on request, after approval)

- [ ] 6.1 The aircraft record with livery; the hangar's workbench and door; an airship built only in a hangar whose bay clears its length and envelope (design 7). Verify: format tests, and a span-too-wide refusal.
- [ ] 6.2 Parts to foils through the Kestrel's model. Verify: core tests that wing cells change the stall by `sqrt(S / (S + 2))`, and that a helicopter with no tail rotor is refused.
- [ ] 6.3 Frame cost of ships and aircraft with many cells. Verify: `tools/perf_suite.py` on the owner's hardware (not in a cloud session).

## 10b. F digs a dig piece with the right tool (design 10b)

- [ ] 10b.1 `Tool::for_material` shared by the site's F and the bot; F held with the block's tool drives `dig_and_place` through `SiteDig`; "Needs a shovel" / "Needs a pickaxe"; `Act::Dig` "Dig {thing}"; the bot holds F. Verify: `rock_takes_the_pickaxe_and_earth_the_shovel`, the locale test, fmt and clippy (written 2026-12-04 while the owner played; not yet built).
- [ ] 10b.2 "Stand clear" removed: a piece built over the player builds and the walker is pushed to the nearest open spot (`PLAYER_PUSHED`). Verify: `pushes_are_tried_shortest_first`, `a_walker_with_no_headroom_is_lifted_to_open_ground`; the push off a built slab for the desktop session's playtest.
- [ ] 10b.3 Dig a yard basin with F, shovel and pickaxe, in the game. For the desktop session's playtest.
- [ ] 10b.4 Any tool carried (owner, 2026-12-04: "any tool in inventory"): F digs with the best unbroken shovel or pickaxe carried, shown in hand while it strikes; the bot only holds F (`building-planner`, "One rule"). Verify: build, tests, clippy; in-game for the desktop playtest.

## 18. A ship hammered together layer by layer (design 18; the owner, 2026-12-05)

- [x] 18.1 `hex_ship::build`: `ShipSite`, one piece per layer, the order rule (`may_strike`), the layer's tool, bill and strokes (`ships.ron` `build`), `redesign`, `complete`; `ShipFile::sites`. Verify: `a_confirmed_design_is_one_piece_per_layer`, `layers_are_struck_from_the_keel_up_and_only_the_lowest`, `a_half_built_ship_is_no_ship_and_the_last_layer_makes_one`, `a_layers_bill_is_its_blocks_and_strokes_grow_with_it`, `a_redesign_keeps_the_unchanged_layers_built`.
- [x] 18.2 The builder's Lay down sets the design out (`ships::set_out`); F strikes the lowest layer (`desktop::ship_site`), the marker and the tick on it; the last layer makes the ship (`ships::strike_layer`); the dock refuses to flood round a site. Verify: `a_design_is_set_out_and_struck_layer_by_layer_into_a_ship`.
- [x] 18.2b A site's built layers are a deck on the walker's path, ghosts not, handed to the ship's deck in one step (owner: "built ship layers is missing collision, please let me stand"). Verify: `a_walker_stands_on_a_ship_sites_built_layer_and_falls_through_a_ghost`, `a_sites_built_layers_are_a_deck_handed_to_the_ship`.
- [ ] 18.3 Hammering a ship together in the dock, played. For the desktop session's playtest.

## 21. The crane carries the builder

- [x] 21.1 The hook's height (`Place::hook_m`, `Lever::lift`, `gantry_hook_m_s`, `gantry_hook_top_m`), held in its travel; the reach rule from the hook (`gantry::hook_reaches`); the dock record's `gantry_hook_cm`, old records reading unchanged. Verify: `the_hook_rises_to_a_masts_layer_and_stops_at_its_ends`, `the_gantry_stays_on_its_rails`, the dock record test.
- [x] 21.2 Crane mode: "Work the crane" on the gantry's panel; the walker held still; the crane camera over the dock (follows the hook, mouse within yaw 60 and pitch 25 to 75 degrees); Tab back to the walker's eye. Verify: `the_crane_takes_the_keyboard_only_while_on`; the camera's feel is the desktop's playtest.
- [x] 21.3 The crane's keys, read as their on-foot defaults after the remap: W/S along, A/D across, Shift up, Ctrl down, F build, Tab leave; the keyboard taken for the frame. Verify: `the_crane_keys_make_its_lever`, `the_prompts_name_the_bound_key`. (Its own rebindable group: later.)
- [x] 21.4 F strikes the lowest unbuilt layer within reach of the hook (design 18's stroke otherwise); the key-cap prompts in the HUD's lower left, every word from the locale. Verify: `the_hook_rises_to_a_masts_layer_and_stops_at_its_ends`; the locale test.
- [ ] 21.5 The rope and hook drawn at `hook_m` (done, `HookDrop`); the cradle under it (a baked model, to make). For the desktop session's playtest.
- [ ] 21.6 Follow-on, after the ladder lands: a built mast is a `Surface::Ladder` on the deck path.
- [ ] 21.7 Later: the bot planner's "work crane" move.
- [ ] 21.8 Building a sloop's mast and sails from the crane, played. For the desktop session's playtest.

## 20. Climbing out of the basin by the staging's ladder (design 20; the owner, 2026-12-05: "I should also be able to climb out the ladder portion of the yard too")

- [x] 20.1 `Surface::Ladder` and `Surface::grip`; the walker's `ladder_step` (toward climbs, away climbs down, Space lets go or steps off at the top, the water too); a ladder climb spends stamina in Survival. Verify: `a_walker_climbs_an_upright_ladder_onto_the_top_and_back_down`, `a_swimmer_climbs_out_of_the_water_by_a_ladder`.
- [x] 20.2 The staging's upright ladder, floor to coping (`scaffold::staging_ladder`, `staging_ladder_bay`), and each walk's flight off its own bay (`scaffold_laddered`). Verify: the planner's scaffold tests.
- [x] 20.3 The route model climbs the ladder through the walker's `passes`. Verify: `a_route_climbs_out_of_the_basin_by_the_staging_ladder`, `the_route_models_ladder_climbs_are_the_walkers_grip`.
- [ ] 20.4 Climbing out of the basin, dry and flooded, and the bot taking the ladder, played. For the desktop session's playtest.
- [x] 20.5 A scaffold's boards are one-way platforms (`Surface::Platform`): jumped up through, landed and stood on, walked off. Verify: `a_walker_jumps_up_through_a_platform_lands_on_it_and_walks_off_it`, `the_route_models_ladder_climbs_are_the_walkers_grip`, `scaffolding_rings_the_storey`.

## 21b. Nothing in hand under the crane's view (design 21b)

- [x] 21b.1 The held tool, fist, light and weapon hidden while the build view is on (crane mode, build mode), drawn again on leaving it. Verify: `the_tool_is_put_away_under_the_build_view`; the still `docs/screenshots/shipyard-day/07-crane-mode-day.png` retaken, RTX 3070.

## 22. A drained dock stays drained across a reload (design 22)

- [x] 22.1 The dock's closed edges and lamps set from the save before any planet is built from it (`dock::prime` in the loading thread, `rebuild_planet` and `create_planet`). Verify: `a_reloaded_dock_has_its_walls_before_the_planet_is_built`, `the_builds_flood_stops_at_a_closed_edge`.
- [ ] 22.2 Drain, quit and load `yard-cp` again; the basin stays dry. For the desktop session's playtest.

## 23. The mouth's corners, the teal basin, holes under the floor (design 23)

- [x] 23.1 The gate's piece cuts a dock wall's steps on each of the mouth's two slanted corner edges behind its face (`Layout::corner_edges`). Verify: `the_mouths_corners_are_the_two_gate_edges_behind_its_face`, `the_gate_walls_the_mouths_corners`.
- [x] 23.2 A player building's faces never taken for sea by the water compose (`DryUnderSea`, `field_lit.wgsl` nought alpha). Verify: the still `docs/screenshots/shipyard-day/07-crane-mode-fixed.png`, RTX 3070.
- [x] 23.3 The pump lifts water in holes up to `SUMP_LAYERS` under the floor; the dock is not dry while they hold any. Verify: `the_pump_lifts_the_water_in_holes_under_the_floor`.
- [x] 23.4 The holes matrix keeps the sea out of a walled, drained basin. Verify: `a_drained_dock_with_holes_under_the_waterline_keeps_the_sea_out`.
- [ ] 23.5 Dig holes in `yard-cp`'s drained basin, drain, reload: no water and no teal. For the desktop session's playtest.
