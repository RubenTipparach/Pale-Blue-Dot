# Tasks: town-growth

Phase 4a, town building. Approved for build (owner, 2026-11-29: "Approved
everything for build. Only thing that I wanted extra was aquaducts (made of
stone or wood)"). The survey answers G19 to G24 reshape it (design 0): no
founding, the town builds nothing, house missions grow it.

## 1. The write-up and the mockup

- [x] 1.1 This change: proposal, design, tasks and the `world/town-growth`
      spec delta; `openspec validate --all` passes.
- [x] 1.2 M15 `docs/mockups/towns.html`: the Grow and Plan scenes (first
      drawn with founding and a town builder).
- [x] 1.3 Screenshots in `docs/screenshots/town-growth/` (headless Chromium,
      software rendering, said so).
- [x] 1.4 A pointer line at the end of `infrastructure-missions`' design.
- [x] 1.5 The tracker's M15 card and `mockup-work.md`.
- [x] 1.6 The owner's answers G19 to G24 and the approval folded in
      (design 0).
- [ ] 1.7 M15's Grow and Plan scenes redrawn to the answers: no charter or
      founding, no town-built houses, house missions on the board, stages at
      8 and 24, power's stoves and hot water (the mockup session).
- [ ] 1.8 The main session confirms with the owner that "No starting towns"
      means no founding, not no world towns (design 0).

## 2. The steward (the part of `world-persistence` decision 7 this needs)

- [x] 2.1 `pbd_core::records`: a world clock in world days, a process with an
      id and a period, `evaluated_through` per process in the record store.
- [x] 2.2 The steward runs due periods in order at load and each world day,
      writing accepted proposals as authored lines through the yield set.
- [x] 2.3 Test: closed form equals stepwise for a test process; the clock
      does not move while the world is closed.

## 3. The rules in `pbd-core`

- [x] 3.1 `assets/config/town_growth.ron` and its validated `Tunables`
      (claim radii and gap, plot size, needs per resident, food values, job
      counts, stage thresholds 8 and 24, days to dark and to weathered,
      `open_wants`, each want's coins).
- [x] 3.2 `town_plan` and `town_life` records, schema 1, with round-trip
      tests.
- [x] 3.3 `plot_check`: claim, contiguity, size, street frontage, overlap;
      a test per refusal.
- [x] 3.4 `needs`: the five shares from records; tests per need; power
      never gates a stage.
- [x] 3.5 `step`: move in (a handed-in house's family first), leave,
      stages, wants; tests for each scenario in the spec.
- [x] 3.6 `wants_to_missions` and `handed_in`: the want missions of design
      5 on the board as `town-want` jobs, at most `open_wants`; a house
      mission handed in by a finished house with beds on a house plot or in
      the claim; tests.
- [x] 3.7 A test that the growth process proposes no site, piece or paved
      cell, ever (G21).
- [x] 3.8 (2026-12-01: `town_life` and `town_plan` written by `Creation` the first time the steward meets a town; the layout rule version 1, `town_growth::layout::first_plots`, lays its first plots on its footprint, pinned by `the_first_plots_are_pinned_by_their_digest` and `the_first_plots_keep_to_the_rules`, written in the game by `a_town_met_first_gets_its_first_plots`) World towns' `town_life` and `town_plan` on first run, the growth
      layout rule (version 1) and a digest test of its plots for a fixed
      seed.
- [x] 3.9 (2026-12-01: an empty template house weathers after `weathered_days` and a player's never does, `only_template_houses_weather`; a weathered house posts a mending, `mend_planks` planks sold at its market, and the handed-in mending clears the flag, `mending_a_weathered_house_clears_it`) Weathering only on template houses; "Mend the house" clears it;
      a test that a player's house is never weathered.

## 4. The game (`pbd-app`)

- [x] 4.1 (2026-12-02: the plan screen `desktop::town_plan` with its brushes, needs bars, stage, people and open wants, from the board's PLAN and the map's, tested `the_map_opens_the_nearest_towns_plan_and_back_returns`, `the_street_brush_marks_the_cell_under_the_pointer`, `plots_are_checked_painted_and_erased`; locale `town_plan.*`; the look for the desktop playtest) (2026-12-01: the plan edits are the one rule, `layout::edit_plan`, painted, erased only by the painter, streets marked, tested `plan_edits_are_checked_and_the_painters`, and written as the player by `town_growth::edit_plan`; the board shows the town's stage and people, locale `town_growth.*`; left: the 2D plan screen with its brushes and needs bars, the map's entry) The plan at the town's board and from the map in a claim: the 2D
      plan, brushes, streets, needs and open missions; plan edits as player
      lines; locale keys `town.*`.
- [x] 4.2 (2026-12-02: family names from `town_growth.family.*` on house missions, the family that moves in the one named, tested `a_house_mission_names_the_family_that_moves_in`, `a_house_missions_line_names_its_family`) (2026-12-01: every want posted, street as `pave <site>:street` on the plan's marked cells and power as `line <site>:line` once, tested `street_and_power_wants_are_posted_as_jobs`, `a_marked_street_paved_counts_for_its_town`, `a_line_into_town_is_raised_once_when_new`; family names on house missions left with 4.1) The want missions on the board, with their family names and
      coins; locale keys.
- [ ] 4.3 (2026-12-01: households in the player's houses drawn as townsfolk at their house, `townsfolk::resident`, `town_growth::residents`, seeded by the household, tested `residents_and_weathered_textures`; left: the look in the world, for the desktop playtest, and new households shown only when the town next stands) Households drawn as townsfolk, at most 32 within 60 m; a family
      seen in the house built for it.
- [x] 4.4 (2026-12-02: the town's cut draws a weathered house in the weathered textures and a dark one unlit, `a_weathered_house_swaps_its_textures_and_a_dark_one_is_unlit`, `empty_houses_go_dark_and_weathered_ones_swap_textures`; boundary stones baked in `wall_props.py`, twelve round the claim, `boundary_stones_ring_the_claim`; the look for the desktop playtest) (2026-12-01: the weathered textures by `tools/art/weathered_textures.py`, six with manifest rows, and the swap table `town_growth::WEATHERED`; left: the town's cut choosing them for a weathered house, the dark windows, the boundary stones) Dark and weathered houses; the weathered textures by a committed
      script in `tools/art/` with their manifest rows; boundary stones as a
      baked prop.
- [x] 4.5 (2026-12-02: the ask reads the town's stage, `Board::asked_staged`, tested `the_ask_reads_the_towns_stage`; `ask` and `grow` were already live, 3.4 of `infrastructure-missions`) The board's `ask` jobs and the `grow` mission read the wants and
      stages (`infrastructure-missions` branch 3).
- [ ] 4.6 For the desktop session's playtest: take a house mission, build
      the house, see the family move in; grow a town to a village; let its
      food fail; screenshots day and night.

## 13. Town land (owner, 2026-12-02)

- [x] 13.1 Write-up: design 13, the proposal, the spec delta ("Town land is protected").
- [x] 13.2 The core rule `town_growth::land::land_at` and its tests (town cell refused, own plot allowed, outside free, the claim's edge).
- [x] 13.3 The server refuses dig and place on town land as `Refusal::TownLand` (protocol 8), for the host and guests; test `a_guest_is_refused_on_town_land_and_builds_in_their_plot` (with an old edit kept).
- [x] 13.4 The game says "Town land" on the press and on a place, from the same rule.
- [ ] 13.5 Digging and placing in a town and in a painted plot: for the desktop session's playtest.

## 14. Growth jobs: a tree of buildings (owner, 2026-12-02)

- [x] 14.1 Write-up: design 14 (the growth tree: parents, populations and goals per node; population as the town's number; stages that follow it; assemble jobs from the town stash; rewards; the stash; saves).
- [x] 14.2 The mockup: M15 version 15, the Growth jobs scene as a tree (`towns.html#jobs`); version 14 was the linear goals.
- [x] 14.3 Owner review of the growth tree mockup (the gate; approved means build). Approved for build, owner 2026-12-03.
- [x] 14.4 Core: the growth tree as data (nodes, parents, populations, goals, rewards, gives) in config, the `town_growth` record and the open rule, with tests (a node short of people stays locked; a built parent opens its child).
- [x] 14.5 Core: the town stash (in the `town_growth` record rather than `town_life`, design 14 "As built 2026-12-03"), filled by trade and deliveries, spent by assemble jobs, with tests.
- [ ] 14.6 Game (2026-12-03 second pass: the site set out on its plot and struck with the hammer, paid stash first, the card tree view on the plan screen, PLACE debug-only, design 14 "As built, second pass"; left: zoom and Fit, the stash heap prop) (partly built, design 14 "As built 2026-12-03": the board's GROWTH rows, stash-first bills, you-bring items and locale keys are built; the card view with pan and zoom and the site set out on its plot are not): the tree on the town board's screen (mission tree cards and lines, pan and zoom), the assemble job setting out a site on its plot, stash-first bills and "you bring" items, locale keys.
- [ ] 14.8 Core and game (2026-12-03: the stall's second shelf and the smithy's mending wired; protocol 9 growth requests; cloth, glass and iron fittings as goods; the rest of the services listed in "As built, second pass") (partly built: the services are recorded and listed, the workshop share, the coin options and the gate test are built; wiring each service to its game system is not): what each built building gives the player (design 14.9) and the coin options (14.10); growth gates no mission or tech node (14.8), with a test.
- [ ] 14.7 For the desktop session's playtest: the tree, a node opening on population and an assemble job played through: for the desktop session's playtest.
