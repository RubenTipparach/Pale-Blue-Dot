# Tasks

Step 2c of the owner's plan. The layers are shown first in the `world-map`
mockup. The Rust starts after the map screen and its layer registry exist
(`world-map` groups 3 and 5).

## 0. The fish part, asked for by the owner (2026-11-28)

Built ahead of the gate (design F1 to F4). These retarget 2.1, 2.2, 4.1
(the "now" half) and 4.3.

- [ ] 0.1 `fauna::Species::can_spawn` and `fauna::sea_class`, the spawner calling them. Verify: the fauna tests pass unchanged, and a core test that `can_spawn` is exactly `lives_in && fits && env_allows`.
- [ ] 0.2 The water raster and the per-species "now" mask on the pool, cached. Verify: an app test that seeded pixels of the mask agree with `can_spawn` on the raster's inputs, and that frozen water is never marked.
- [ ] 0.3 The guide as a wiki: the list and the entry scroll, the groove and grip. Verify: an app test that the wheel over the list scrolls it and the groove shows while it overflows.
- [ ] 0.4 The range thumbnail and "Show on map". Verify: an app test that the button opens the map on the fish layer for that species.
- [ ] 0.5 The overlay cleared by another layer or by leaving the map. Verify: an app test of each.
- [ ] 0.6 Screenshots of the guide and the map's fish layer. For the desktop session's playtest.

## 1. On the mockup

- [ ] 1.1 The mockup's fish layer from the `fish_ranges` fields and the `fauna.ron` rules: a species picker, "now" at a chosen day, and the all-year and part-year ranges. Verify: a headless screenshot per species, and the ranges match `docs/wiki/fish-ranges/` for the same run.
- [ ] 1.2 The mockup's climate layer: mean temperature, rain, sea ice and class, with a season slider, from the same run's fields. Verify: a headless screenshot per view.
- [ ] 1.2a A walkthrough video of the two layers in the mockup: each species now and through the year, and the climate views across the seasons. Verify: it is on the gate page.
- [ ] 1.3 **Gate:** the owner watches the video, approves the two layers, and answers the open questions (survey K4 and K5). Record the words in `proposal.md`. Verify: the quote is present.

## 2. One rule for the spawner and the map

- [ ] 2.1 `fauna::can_spawn`, called by the spawner in place of its inline conjunction. Verify: the existing fauna tests pass unchanged, including `a_species_spawns_only_in_its_water_at_its_temperature` and `on_day_one_no_open_water_is_without_a_species`.
- [ ] 2.2 The static class-and-depth raster, with river pixels max-pooled, built with the base map; and the "now" mask built on the pool, timed. Verify: the build time is recorded in the risk note, and a test that 10,000 seeded water points get the same answer from the mask and from `can_spawn`.

## 3. The climate asset

- [ ] 3.1 `pbd_core::climate`: the format, the header, the provenance check and `sample(plane, direction)`. Verify: core tests of a round trip, a refused seed, a refused generator version, and a stale digest reported as stale.
- [ ] 3.2 The instrument bakes a year and writes `assets/climate/tenebris-v<generator>.bin`, with a `--check` mode. Verify: `--check` passes against the committed asset, and the run's log is committed next to it.
- [ ] 3.3 The fast staleness test against `assets/config/atmosphere.ron`. Verify: it fails when one setting is changed in a scratch copy, and names the re-bake command.
- [ ] 3.4 `tools/fish_ranges.py` reads its rules from `fauna.ron` and its fields from the same run. Verify: `docs/wiki/fish-ranges/` is regenerated with no change in the species table.

## 4. The layers in the game

- [ ] 4.1 The fish layer in the map's registry, with a species picker in the legend and both ranges. Verify: an app test that the perch marks no open sea and that frozen water marks nothing. Captures in `docs/screenshots/climate-and-fish-maps/`.
- [ ] 4.2 The climate layer with its four views and the season control, and "unavailable" and "stale" states in the legend. Verify: an app test for each state, and captures of each view.
- [ ] 4.3 The field guide's range thumbnail and "show on map". Verify: an app test that the action opens the map on the fish layer with that species.

## 5. The owner's check

- [ ] 5.1 Sync `world/climate` and the `player/map` additions into `openspec/specs`, naming each test. Verify: `openspec validate --all`.
- [ ] 5.1a The gate video (showcase `fish-and-climate`). Its shots are:
  - the fish layer for three species, now and through the year;
  - the field guide's "show on map";
  - a walk to a shore the map marks for a species, and a cast that catches it there;
  - the climate layer through the seasons, with the sea ice.

  Verify: the gate page is linked from the PR.
- [ ] 5.2 The owner watches the video and accepts the layers against the mockup. Verify: the quote is in `proposal.md`. Archive.
