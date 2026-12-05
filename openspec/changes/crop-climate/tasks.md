# Tasks: crop-climate

## 0. The write-up
- [x] 0.1 Proposal, design (with the measurement at the owner's spot),
      tasks and the `player/farming` delta; `openspec validate --all`.

## 1. Core (`pbd-core`)
- [x] 1.1 `farming::Place { biome, band }`, `Place::at`, `Place::of_biome`,
      `Crop::grows_at`.
- [x] 1.2 `seed_turned_up` and `FarmSettings::grass_seed` take a `Place`;
      `accept::plant` takes a `Place`. `wild_crop` keeps the biome's
      climate, documented as generation.
- [x] 1.3 Tests: the owner's spot grows chili; no chili seed or wild chili
      and chili refused in fields and tundra; both found and accepted in a
      jungle, accepted in a desert; for every carried version and crop, every seed
      found and every wild plant grows at its place and is accepted.

## 2. Server and app
- [x] 2.1 `pbd-server`: `place_of`; the plant decision reads it; soil keeps
      the biome's climate. A test: chili refused on a temperate place,
      sown on a tropical swamp.
- [x] 2.2 `pbd-app`: `farm::place_at`; digging's and tilling's seed finds
      and the scripted farm read it; the plant map's crop masks read the
      texel's place. Tests updated.
- [x] 2.3 fmt, clippy on the touched crates, `cargo test` of the touched
      tests, `openspec validate --all`.

## 3. Shown
- [x] 3.1 Stills (`docs/screenshots/crop-climate/`): the owner's spot (the planting prompt over a tropical
      swamp plot), a fields place with no chili, a hot place with chillies.
      For the desktop session's playtest where a cloud or headless capture
      cannot show it. The capture's `--farm` sows a `--hold` seed on its
      tilled grass cell through the planting rule, for these stills.
- Found on the way, not changed here: generated desert ground is `Sand`
  (`sand-tiles` design 5 keeps the column's sand), which turns up no seed
  and grows no wild plant, so no chili seed is found in a desert; only dug
  and placed desert sand is `DesertSand`.
- [ ] 3.2 For the desktop session's playtest: the owner plants chili on
      the swamp plot by Huatzico, and a close still of a wild chili.
