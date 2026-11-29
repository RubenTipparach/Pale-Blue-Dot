# Tasks: crop-water

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). The rule
is the owner's answer to survey G16. Build in this order.

## 0. The write-up
- [x] 0.1 Proposal, design, tasks and the `player/farming` delta;
      `openspec validate --all` passes.
- [x] 0.2 The owner's answer (G16) and approval recorded.

## 1. Core (`pbd-core`)
- [ ] 1.1 `FarmSettings::water` (decision 8) in `farming.ron`, validated:
      curve ascending 0 to 1, rate 0 at 0, every number positive and
      finite; a test that loads it and refuses a bad curve.
- [ ] 1.2 `Plot` gains `moisture`, `moisture_s`, `grown_s`, `withered`
      (serde defaults); a test that an old plot line reads unchanged and a
      new one round-trips.
- [ ] 1.3 `farming::water`: `moisture_at` (drying with the climate's scale,
      the irrigation floor), `rate` (the curve), `grown_at` (the closed
      form), `withers_at`, `add_water`, `set_irrigated`. Tests: a dry crop
      does not grow; the optimum band grows at 1.5; waterlogged at 0.4; the
      closed form equals an hour-by-hour step over a season of mixed
      sources, within 1 s of growth.
- [ ] 1.4 The countdown and the wither: 24 game hours from dry; water in
      time keeps the growth; water after finds it withered; the use key
      clears a withered crop for one seed. Tests for each.
- [ ] 1.5 The `crop_water { since_s }` record and the old-plot read
      (decision 7). Tests: a plot sown 10 game days before `since_s` is at
      the same stage on load as under the old rule, and does not wither
      before `since_s` plus the drying time plus 24 hours.
- [ ] 1.6 Fertiliser under the new rule: a third of the growth left into
      `grown_s`, one produce; test.
- [ ] 1.7 Salt water waters nothing; test.

## 2. Server and the world process
- [ ] 2.1 The `crop-water` world process, hourly over loaded plots: rain on
      open cells, irrigation starting and stopping, withers found; one
      journal line a step, authored `@wcropwater`; drying never written.
- [ ] 2.2 `Request::Water { cell }` for a joined game through the same
      `add_water` (was `crop-watering` 3.3); an app test that a client's F
      and the host's F give the same plot record.
- [ ] 2.3 F with a water bucket: the once-a-day limit removed; a tenth of
      the bucket as now.

## 3. In the game (`pbd-app`)
- [ ] 3.1 The look-at line: "Needs water", "{hours}h left", "Withered
      {crop}", "Salt water"; locale keys (design 9).
- [ ] 3.2 The soil's four bands: two 32 px tilled-soil textures (damp,
      soaked) by a committed script in `tools/art/` with their manifest
      rows; the band chosen per cell from the derived moisture.
- [ ] 3.3 The withered stage: a baked card per crop, in the ground's
      palette, lit by the field; it fades in like every stage.
- [ ] 3.4 The field guide's Plants tab: the two water lines per crop.
- [ ] 3.5 `tools/wiki/farm_water.py` writes `docs/wiki/farming/water.md`
      from `farming.ron`; a test that the page matches the file.
- [ ] 3.6 The starter missions' farming help line gains "Water it".

## 4. Proof
- [ ] 4.1 An old save opened under the build: every crop at its stage,
      none withered, for the desktop session's playtest.
- [ ] 4.2 Screenshots of the four soil bands and a withered crop, day and
      night, for the desktop session's playtest.
