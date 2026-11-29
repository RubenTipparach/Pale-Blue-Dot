# Tasks: town-growth

Phase 4a, town building. Section 1 is this write-up and the mockup; the rest
waits for the owner to look at M15's Grow and Plan scenes and ask for the
build (CLAUDE.md, "Write it up before touching code").

## 1. The write-up and the mockup

- [x] 1.1 This change: proposal, design, tasks and the `world/town-growth`
      spec delta; `openspec validate --all` passes.
- [x] 1.2 M15 `docs/mockups/towns.html`: the Grow scene (`#grow`: hamlet,
      village and town, plots, needs, who built what, needs failing, day and
      night) and the Plan scene (`#plan`: the plan table's 2D plan beside the
      world, the brushes, the claim, the needs); their text in the info modal.
- [x] 1.3 Screenshots in `docs/screenshots/town-growth/` (headless Chromium,
      software rendering, said so).
- [x] 1.4 A pointer line at the end of `infrastructure-missions`' design.
- [ ] 1.5 The tracker's M15 card and `mockup-work.md` (the publishing
      session), published to M15's same link.
- [ ] 1.6 Q1 to Q6 in the survey with their screenshots; the owner's review.

## 2. The steward (the part of `world-persistence` decision 7 this needs)

- [ ] 2.1 `pbd_core::records`: a world clock in world days, a process with an
      id and a period, `evaluated_through` per process in the record store.
- [ ] 2.2 The steward runs due periods in order at load and each world day,
      writing accepted proposals as authored lines through the yield set.
- [ ] 2.3 Test: closed form equals stepwise for a test process; the clock
      does not move while the world is closed.

## 3. The rules in `pbd-core`

- [ ] 3.1 `assets/config/town_growth.ron` and its validated `Tunables`
      (claim radii and gap, plot size, needs per resident, food values, job
      counts, stage thresholds, days to dark and to weathered).
- [ ] 3.2 `charter` and `town_life` records, schema 1, with round-trip tests.
- [ ] 3.3 `plot_check`: claim, contiguity, size, street frontage, overlap;
      a test per refusal.
- [ ] 3.4 `needs`: the five shares from records; tests per need.
- [ ] 3.5 `step`: move in, leave, stages, wants; tests for each scenario in
      the spec.
- [ ] 3.6 `build_choice` and the town builder's proposals through the yield
      set; tests for the kept plot and the player's cell.
- [ ] 3.7 World towns' `town_life` on first run, the growth layout rule
      (version 1) and a digest test of its plots for a fixed seed.

## 4. The game (`pbd-app`)

- [ ] 4.1 The town hall presets and the charter good, with locale keys.
- [ ] 4.2 The plan table screen: the 2D plan, brushes, streets, needs and
      wants; plan edits as player lines.
- [ ] 4.3 Households drawn as townsfolk, at most 32 within 60 m.
- [ ] 4.4 Town sites set out and raised by the town, its builders drawn at
      work when near.
- [ ] 4.5 Dark and weathered houses; the weathered textures by a committed
      script in `tools/art/` with their manifest rows.
- [ ] 4.6 The board's `ask` jobs and the `grow` mission read the wants and
      stages (`infrastructure-missions` branch 3).
- [ ] 4.7 For the desktop session's playtest: found a town, plan it, watch it
      fill to a village, let its food fail; screenshots day and night.
