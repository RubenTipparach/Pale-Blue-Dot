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

- [ ] 4.1 (2026-12-01: the plan edits are the one rule, `layout::edit_plan`, painted, erased only by the painter, streets marked, tested `plan_edits_are_checked_and_the_painters`, and written as the player by `town_growth::edit_plan`; the board shows the town's stage and people, locale `town_growth.*`; left: the 2D plan screen with its brushes and needs bars, the map's entry) The plan at the town's board and from the map in a claim: the 2D
      plan, brushes, streets, needs and open missions; plan edits as player
      lines; locale keys `town.*`.
- [ ] 4.2 (2026-12-01: every want posted, street as `pave <site>:street` on the plan's marked cells and power as `line <site>:line` once, tested `street_and_power_wants_are_posted_as_jobs`, `a_marked_street_paved_counts_for_its_town`, `a_line_into_town_is_raised_once_when_new`; family names on house missions left with 4.1) The want missions on the board, with their family names and
      coins; locale keys.
- [ ] 4.3 (2026-12-01: households in the player's houses drawn as townsfolk at their house, `townsfolk::resident`, `town_growth::residents`, seeded by the household, tested `residents_and_weathered_textures`; left: the look in the world, for the desktop playtest, and new households shown only when the town next stands) Households drawn as townsfolk, at most 32 within 60 m; a family
      seen in the house built for it.
- [ ] 4.4 (2026-12-01: the weathered textures by `tools/art/weathered_textures.py`, six with manifest rows, and the swap table `town_growth::WEATHERED`; left: the town's cut choosing them for a weathered house, the dark windows, the boundary stones) Dark and weathered houses; the weathered textures by a committed
      script in `tools/art/` with their manifest rows; boundary stones as a
      baked prop.
- [ ] 4.5 The board's `ask` jobs and the `grow` mission read the wants and
      stages (`infrastructure-missions` branch 3).
- [ ] 4.6 For the desktop session's playtest: take a house mission, build
      the house, see the family move in; grow a town to a village; let its
      food fail; screenshots day and night.
