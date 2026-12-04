# Tasks

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). The
survey answers of the same day (G12 to G14, G24) are folded in (design
13.11 and 14). Build in this order; `early-automation` follows on this
network.

## 0. The write-up and the mockup
- [x] 0.1 This change: the owner's words, the tree, the recipes, the mills,
      the lines, no batteries, the first appliances, `power.ron`'s shape.
- [x] 0.2 M33 version 10: the POWER tab (`#power`) and the MILLS tab
      (`#mills`); icons by `tools/art/early_power_icons.py`, sails and wheel
      textures by `tools/art/early_power_art.py`.
- [x] 0.3 Screenshots in `docs/screenshots/early-power/` (headless,
      SwiftShader, said so); the tracker's M33 card and roadmap step 4a.
- [x] 0.4 The owner approves for build (2026-11-29).
- [ ] 0.5 The step's video, for the owner's batch.
- [x] 0.6 Design 13, how power works; spec delta `specs/world/power/spec.md`.
- [x] 0.7 M20's EARLY GRID tab (`docs/mockups/industry.html#early-grid`)
      and its screenshots.
- [x] 0.8 The owner's answers to 13.11 (G12 to G14) and G24 folded in
      (13.11, design 14).

## 1. Data
- [x] 1.1 `assets/config/power.ron` (design 9, with the stove's and the
      boiler's rows) and its validation; a test that loads it and refuses a
      bad row.
- [x] 1.2 The recipes of design 3 and 14.1 (`electric-stove`, `boiler`) in
      `recipes.ron`, names in the locale file.
- [x] 1.3 The Power branch of design 2 in `infrastructure_missions.ron`
      (`infrastructure-missions` task 3.5), not a file or record of its own.
      Placed 2026-12-01 (`infrastructure-missions` 3.5); `gears` waits on
      its iron axle by recipe rather than an `after` gate on the starter
      tree (recommendation taken).

## 2. Rules (`pbd-core`)
- [x] 2.1 The windmill's wind share and rise rule; tests at 2, 5, 9 and 22
      m/s; a test that a windmill joins no network (G14).
- [x] 2.2 The water mill's output from flow; the sluice.
- [x] 2.3 The network: poles in reach, joins, supply and demand per tick, the
      share; a test that a shut sluice stops every appliance the same tick.
- [x] 2.4 Joins and splits (design 13.2): a test that breaking the middle
      pole of a run gives two networks on the next tick, the one without a
      mill at share 0, and that the union-find gives the same ids whatever
      order the records were added in.
- [x] 2.5 The share in twentieths and the worked example of design 13.5
      (6.0 kW for 7.0 kW is 0.85) as a test; one share for everything (G12).
- [x] 2.6 Station checkpoints (design 13.6): a job's progress across three
      share changes equals the integral, and a load with the checkpoint
      dropped recomputes the same progress from the records and the clock.
- [x] 2.7 Server authority (design 13.9): clients get `(network, share)`
      and never publish one; an app test with a server and a client world.
- [ ] 2.8 The electric stove (a cooking station: the campfire's dishes in
      0.6 of the time, no fuel) and the hot water boiler (hot water; a hot
      bath lifts cold stress in a Survival world), each drawing only while
      working; tests at shares 1, 0.5 and 0. Built and tested but for the
      Survival hot bath (the `hot-water` good is its hook).

## 3. In the world (`pbd-app`)
- [ ] 3.1 The windmill, water mill, poles, wire, lamps, stove and boiler as
      baked, textured, smooth-shaded models, lit as the terrain is. Built
      (`tools/art/power_props.py`); its look is for the desktop session's
      playtest.
- [ ] 3.2 Placement messages; the station panels show the wind or the kW.
      Placement messages and the look-at line are built; the craft and
      kitchen panels' line now ends with the station's power (2026-12-01).
      For the desktop session's playtest.
- [ ] 3.3 Lamps dim with the published share; motors, bellows and stones
      turn at it; the wheel stands with the sluice shut (design 13.7). No
      HUD readout while walking (G13). Built; for the desktop session's
      playtest.

## 4. Proof
- [ ] 4.1 Before-and-after screenshots; the bot plays the Power branch
      (for the desktop session's playtest).

## 5. Shafts, gearboxes and a faced windmill (design 15, 2026-12-03)
- [x] 5.0 The write-up (design 15) and the spec delta; M20's SHAFTS tab
      (`docs/mockups/industry.html#shafts`, version 10) and its screenshots
      (`docs/screenshots/mockup-industry/`, headless, software rendering).
- [x] 5.1 `power.ron`: the windmill's `facing_steps`, `facing_exponent`,
      `turn_s`; the `shaft` block (losses, cap, span); the consumer rows
      (`dock-pump`, `millstones`, `shaft-grinder`, `shaft-saw`, and
      `shaft-mixer`, design 16.6); validation and a test that refuses a bad
      row (`power::tests::a_bad_row_is_refused`).
- [x] 5.2 `pbd_core::power`: the facing share (tests head on, 60 degrees,
      side on, behind) and the windmill's share as wind times facing; a
      windmill with no facing keeps 1
      (`the_facing_share_is_the_cosine_off_the_wind`,
      `a_windmills_share_is_wind_times_facing`).
- [x] 5.3 The windmill's minute mean of the level wind vector beside its
      speed mean (`pbd_app::power`), from `wind::wind_at`'s direction, in
      the cell's east and north (`a_windmills_shaft_drives_the_dock_pump`).
- [x] 5.4 The shaft network: shaft (three axes and up), gearbox and socket
      joins, the drop; the pentagon and support refusals; a union-find
      apart from the line's, in record-id order
      (`power::shaft::tests`: `a_turn_without_a_gearbox_does_not_join`,
      `the_order_of_adding_does_not_change_the_ids`,
      `sources_and_consumers_join_at_their_sockets`,
      `stacked_gearboxes_and_upright_shafts_carry_it_between_layers`,
      `the_pentagon_and_the_turn_are_refused`,
      `a_shaft_past_its_span_needs_a_support`,
      `a_run_joins_on_the_planets_own_cells`).
- [x] 5.5 Efficiency and cap: the worked example of design 15.5 as a test
      (7.46 kW; shares 1, 0.35 and 0.75; the 8 kW cap):
      `the_worked_example_gives_its_shares`.
- [x] 5.6 The water mill's clutch (Line by default, absent in old records);
      Shaft takes its kW off the line
      (`a_turn_and_a_clutch_keep_the_mills_other_settings`; the server's
      power test sets it; the host's tick puts a clutched mill's kW on its
      shaft network and none on its line).
- [x] 5.7 The dock pump's share fed by its shaft network (`vehicle-yards`'
      pump input, `DockDrives::set_share`); a grinder, a mixer and a saw
      bench on a shaft; a windmill's stones a consumer on its own network
      (`a_windmills_shaft_drives_the_dock_pump`,
      `stations_beside_a_shaft_are_driven_by_it`).
- [x] 5.8 Recipes `wooden-shaft`, `shaft-trestle`, `gearbox`; the `shafts`
      mission in the Power branch; the locale keys of design 15.6 (those
      the game says; `Clutch` and the turn plaques among them).
- [ ] 5.9 Placing and turning. Built: a shaft's axis and a windmill's
      facing from the view when set; the windmill panel's facing row; the
      server requests for turning and the clutch (protocol 12). Not built:
      a ghost turned with Shift and the wheel, and the panel's wind rose
      ("As built"). How it plays: for the desktop session's playtest.
- [ ] 5.10 Baked models: shaft, saddle, trestle, gearbox (tower, lid and
      cap, a crown wheel and a pinion to each shaft that meets it, a bevel
      pair proved not to pass through each other by the bake's check), the
      water wheel's frame; shafts and gears turn by a transform at the
      network's speed; a faced windmill turns to its facing. Built
      (`tools/art/shaft_props.py`,
      `the_power_models_are_baked_textured_and_smooth`,
      `a_pinion_turns_three_times_for_the_crown_and_half_a_pitch_out`). How
      they look: for the desktop session's playtest.

## 6. Phase 4 mechanical only (design 16, owner 2026-12-04)
- [x] 6.0 The write-up: design 16, the proposal, the spec delta,
      `early-automation`, CLAUDE.md's roadmap, the tracker's roadmap and
      the mockup log.
- [x] 6.1 `assets/config/phases.ron` and `pbd_core::phase`: validated, a
      test that refuses a bad row and holds the file to the code's default
      (`phase::tests`).
- [x] 6.2 A later recipe is not offered, unless the world holds what it
      makes or a done mission made it; with `now` 4 and 5
      (`phase_four_shelves_the_electric_missions_and_holds_their_recipes`).
- [x] 6.3 A later mission is left out of the tree and not counted; one
      done stays done and is never paid twice (the same test).
- [x] 6.4 The Power and Automation branches of design 16.5 in
      `infrastructure_missions.ron`, their words in the locale file; their
      events (`drive facing | shaft | pump | saw | shaft-grinder |
      shaft-mixer`, `flow water-wheel`).
- [x] 6.5 The water wheel: block, recipe, site rule, a source on a shaft
      network; its baked frame and axle.
- [x] 6.6 The mixer and the belt drive on a shaft; the belt drive's recipe
      without copper wire.
- [x] 6.7 An app test: an old save with a dynamo line, poles, a lamp and a
      stove opens unchanged and they still run
      (`an_old_save_with_a_dynamo_line_opens_unchanged_and_still_runs`).
- [x] 6.8 `town-growth`'s power want held behind the gate
      (`the_power_want_waits_for_electricitys_phase`).
- [ ] 6.9 How the shafts, gearboxes, trestles, the water wheel and a faced
      windmill look and play; the bot plays the mechanical Power branch
      (for the desktop session's playtest).

## Later (not this change)
- Phase 5: electricity (the gate's `now: 5`), with coal power beside it
  (owner, 2026-12-04).
- A tail vane that turns a windmill to the wind by itself (design 15.1).
- Iron shafts with a bigger cap, with M20's tier II (design 15.5).
- Electric windmills, with batteries (the owner's G14 note).
- The near-steam-age ideas of design 14.2, once the owner picks.
- Coal and oil power, vehicles, appliances and basic computing, with phase 5
  (the owner's G24 note).
