# Tasks: building-planner

Phase 3 (owner, 2026-11-23). Section 1 is the write-up and the mockup, done
now; the rest waits for the owner to tune M6's Planner and Site tabs and ask
for it to be built.

## 1. The write-up and the mockup

- [x] 1.1 This change: proposal, design, tasks and the
      `player/building-planner` spec delta; `openspec validate --all` passes.
- [x] 1.2 M6 Hex House Builder (`docs/mockups/building.html`): a Planner tab
      (presets in three sizes, rooms, walls, doors, windows, stairs,
      lanterns, slots, the roof and kit, the checks in red with their
      reasons, the bill of materials, save as mine) and a Site tab (the 3D
      site at night by its own lamps with a day toggle: stakes and lime
      lines, ghost and built pieces, the count left, scaffolding, building
      piece by piece from a pack, and changing the plan mid-build with the
      goods that come back); the old builder is the Free building tab; one
      3D view at a time, made when its tab opens; the notes in an info
      modal.
- [x] 1.3 Live tunables in the mockup: ghost look, build rate, rotation
      step, preset sizes, scaffolding, removal mode, refund share, cost
      scale, plan limits, and the world's building setting.
- [x] 1.4 Screenshots of every tab at desktop and phone sizes, day and
      night, in `docs/screenshots/building-planner/` (headless Chromium,
      software GL, in a cloud session; no frame times taken).
- [x] 1.5 CLAUDE.md's phase 3 bullet, the tracker's Roadmap step, and M6's
      row in `docs/mockups/mockup-work.md`.
- [ ] 1.6 Published (the owner's session) and the owner's tuning folded
      back into design 8 and 12.

## 2. Core (`pbd-core`)

- [x] 2.1 `building::plan`: plan pieces in plan coordinates (design 1),
      charting a plan onto a patch at an origin, a turn and a base, through
      `blueprint`'s charting; a test that every preset charts at all six
      turns to the same pieces turned.
- [x] 2.2 The planner's checks (design 2): `check_layout` on the plan
      charted onto a flat disc, plus `plan_size`, `storeys` and `way_in`;
      a test per rule with its reason.
- [x] 2.3 The whole-plan check against the world (design 5), first failure
      named; tests for a pentagon, a slope past `max_footing`, a tree, a
      piece already in a slot.
- [x] 2.4 Costs (design 8): `building_costs.ron` read and validated, a
      plan's bill of materials, `cost_scale`; a test that every kit's
      pieces have a cost or are locked.
- [x] 2.5 The site diff (design 7): unchanged, new, gone, marked, kit
      swapped; refunds by `refund_share`; tests for dropping a room and
      adding a storey.
- [x] 2.6 Records (design 9): `blueprint` and `site`, schema 1, through
      `WorldSave::store`, noted in the world identity; built derived from
      piece records; a test that an old save opens unchanged and a site
      survives a restart.
- [x] 2.7 The world setting (design 11): missing reads Free; a test.
- [x] 2.8 Presets (design 4): `blueprints.ron`, three sizes each, and the
      templates' plain buildings; a test that every preset passes the
      planner's checks at every size.

## 3. Game (`pbd-app`)

- [x] 3.1 The drafting table station and the mallet tool, with their
      recipes and icons.
- [x] 3.2 The planner screen (design 3) in the stone-and-wood UI, every word
      from the locale file.
- [x] 3.3 Setting out: the whole ghost, shift-wheel in sixths, the reason
      line; stakes and lime lines painted into the cell tops (`townsfolk`
      39a's bits and texture).
- [x] 3.4 Building: the mallet's strokes on F, the compass tick, the HUD's
      count and bill; each piece a piece record with the pack.
- [x] 3.5 Scaffolding (design 6): poles and board walks, solid to the
      walker, `LitByField` and `LitLikeTerrain`, put up and struck by the
      site. It did not go up in the first capture: the rule wanted every
      wall below built first (design, "The captures' faults"); it now goes
      up once the storey can be worked on, and the capture shows it.
- [x] 3.6 Editing a site and adopting a house (design 7), the change
      summary, marked pieces drawn with the chalk wash. The planner lists
      the pieces added, the pieces removed and the goods back over Save
      change (`construction::change_of`, the same diff Save change applies).
- [x] 3.7 Captures of each step in the game in `docs/screenshots/`.

## 4. Verification

- [x] 4.1 `cargo fmt`, clippy, `cargo test`, the locale lint,
      `openspec validate --all`.
- [ ] 4.2 Frame cost of a site's ghost and scaffolding, measured on the
      owner's desktop (not in a cloud session). Open: built in a cloud
      session with no GPU, so the frame cost was not measured.
- [ ] 4.3 A gameplay demo: a bot plans a cottage from the preset, sets it
      out, gathers the planks, builds it, then adds a room mid-build
      (CLAUDE.md, demos). Open: waits for the batch of videos.

As built (2026-11-24): see design, "As built". Left out of 3.x and said
there: the mallet is carried in the pack (no held swing yet); the
scaffold's ladder bay came after (design, "The scaffold's ladder bay",
2026-11-24: `the_scaffold_is_climbed_by_its_ladder_bay`,
`walking::tests::a_walker_climbs_the_scaffolds_ladder_bay_onto_its_boards`); a road cell or a town's footprint is not yet "in the way" (a
solid block, a standing tree, a cactus and a wild plant are); a dropped piece taken down with a
full pack is refused rather than left in a crate; the turnable 3D preview
waits for the build camera.

## 5. Town walls and wells (phase 4a, owner 2026-11-29)

The owner, 2026-11-29: "I would get rid of civil works, just the ability to
build those town walls would be nice, you can roll that into the ouse
building/architecture system", and "make the wells part of the building
planner too". Design 13 to 22. Approved for build on 2026-11-29; the game
code is 5.4 and 5.5.

- [x] 5.1 The write-up: design 13 to 22 and the spec delta's wall and well
      requirements; `civil-works` withdrawn and deleted; `town-growth`,
      `early-power` and `infrastructure-missions` updated;
      `openspec validate --all` passes.
- [x] 5.2 M6 version 5: the Town walls tab (`#walls`) in place of Civil
      works; screenshots in `docs/screenshots/town-walls/` (headless
      Chromium, software rendered).
- [x] 5.3 Published and the owner's review: W28 to W30 answered
      (recommendations accepted) and the walls and wells approved for build
      (owner, 2026-11-29: "Approved everything for build. Only thing that I
      wanted extra was aquaducts (made of stone or wood)").
- [x] 5.4 Core: `building::wall` (tracing by `hex_line`, the checks, a run's
      pieces through `cut_masonry`, towers, the gate, the diff), the wall
      plan on the site record, the wall and well presets and costs; tests,
      including an old save's site reading unchanged and a player's run
      matching a world wall cell's solids. Built 2026-11-29 (design, "As
      built: town walls and wells"):
      - [x] 5.4a `Shape::Rampart` and `Shape::Tower` (and `Shape::Well`),
            their slots, classes, rules (a course on the ground, the course
            under it or a gate's neighbours; a well dug from the top down)
            and costs (`building_costs.ron`'s `walls`);
            `wall::tests::a_wall_is_built_course_by_course_by_the_building_rules`,
            `every_wall_and_well_piece_has_a_cost`.
      - [x] 5.4b Tracing with stakes, closed or open, by `hex_line`;
            "Too steep for a wall", "No way in", too long, crossing;
            `a_ring_of_six_stakes_is_six_hex_lines_closed`,
            `a_closed_wall_without_a_gate_has_no_way_in`,
            `a_stake_on_the_first_closes_the_ring`,
            `a_step_of_more_than_max_footing_is_too_steep_for_a_wall`,
            `a_wall_is_never_too_long_and_never_crosses_itself`.
      - [x] 5.4c Towers at every turn and every `tower_every` (8) cells,
            added or taken away, never on the gate;
            `towers_stand_at_every_turn_and_every_eight_cells`.
      - [x] 5.4d The three wall presets and the two wells in
            `blueprints.ron`; `the_three_wall_presets_are_cut_as_drawn`.
      - [x] 5.4e The cut: a stone run's courses merged and cut by the
            world's own `masonry_column` (`cut_masonry` split round it),
            the bank, the logs placed as baked props, the tower of the
            `tower` kit with a doorway and floor at each walk, the well's
            lining, parapet, windlass and roof;
            `a_players_run_is_cut_as_the_worlds_masonry`,
            `towers_logs_and_windlass_are_cut_and_placed`.
      - [x] 5.4f Changing a wall mid-build (`wall::change`): pieces still on
            the line kept, new cells ghosts, built runs off it marked with
            their goods back; `a_stake_moved_half_built_marks_the_runs_left_off_the_line`.
      - [x] 5.4g The site record's optional `wall` and `well` (serde
            default, never written when absent); an old site reads and
            writes back byte for byte;
            `an_old_site_reads_with_no_wall_plan_and_unchanged`.
      - [x] 5.4h Wells (`building::well`): the shaft `well_depth` (4) layers
            down a piece a layer, "No water here" in a desert, on bare rock
            and on a dry body, a bucket filled and the well not used up,
            `well_serves` (16) for `town-growth` (`well::served`);
            `well::tests::*` (4).
      - [x] 5.4i One rule for single player and the server:
            `Request::DrawWater` (protocol 4, minimum 4, as `crop-water`
            bumped it), `Refusal::NoWell` and `NoBucket`;
            `pbd-server` `a_guest_draws_water_at_a_finished_well_again_and_again`.
- [ ] 5.5 Game: stakes for a wall, the ghost and lime along the line, the
      gate doors, the palisade's baked logs, the well's bucket; captures for
      the desktop session's playtest.
      - [x] 5.5a Build mode's Blueprint slot steps through the wall and well
            presets; a click drives a stake (on the first, the ring
            closes), a click on a closed ring's line sets its gate and sets
            the wall out, Enter sets an open wall out, Backspace pulls the
            last stake, a right click pulls them all; a click on a set-out
            wall's stake picks it up and the next sets it down, the wall
            changed by `wall::change`; the reason line names the core's
            refusal (`desktop::construction::traced_here`).
      - [x] 5.5b A wall's or well's site charted from its record
            (`construction::chart_site`), its lime along the line and its
            stakes at its turns (`site_marks`), struck with the mallet as
            any site; a struck shaft layer dug through the dig's own edit
            path (`digging::dig_shafts`).
      - [x] 5.5c The palisade's logs and the windlass baked by
            `tools/art/wall_props.py` (`assets/models/props/wall_props.glb`,
            bark and timber), placed by the plot under its field-lit root;
            `builds::tests::the_wall_props_are_baked_textured_and_smooth`.
      - [x] 5.5d F with an empty bucket at a finished well fills it
            (`draw_well_water`, `interact` `DrawWater`); a joined game sends
            `Request::DrawWater`.
      - [ ] 5.5e The gate doors (two leaves on the outer face, opened with
            F): not built; the gate is an open passage, as the world's
            gates are. Braziers on the walk are not baked yet: the gate's
            walk carries the `tower` kit's lanterns.
      - [ ] 5.5f For the desktop session's playtest: staking a ring and an
            open wall, the ghost and the lime along the line, building
            course by course with the mallet, a stake moved half built, the
            logs and windlass in the world at night, a well dug and drawn
            from; captures in `docs/screenshots/town-walls/`.
- [ ] 5.6 The wall's staking, ghost and site path shared with
      `early-automation`'s aqueducts (its design 16.5), so the two use one
      tracing rule (`hex_line`) and one site path.
- [x] 5.7 Walls laid in cement (design "Walls laid in cement"; owner
      2026-11-29): `cement` at the mixer, stone and half-timber pieces,
      ramparts, towers and wells costed in loose stone, crushed stone and
      cement; old sites keep `building_costs_v0.ron` by `SiteBody::bill`.
      Verify: `pbd_core::building::planner_tests::a_site_set_out_before_cement_keeps_its_bill`,
      `wall::tests::every_wall_and_well_piece_has_a_cost`, the station test.
      Desktop playtest owed: set out a stone cottage, make cement, build.
