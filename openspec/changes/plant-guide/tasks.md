# Tasks

Asked for by the owner, 2026-11-28 ("something similar for the fish guide
for growing plants too").

## 1. The guide

- [x] 1.1 Fish and Plants tabs in the field guide, one list pane. Verify: an app test that a tab press switches the book.
- [x] 1.2 A plant's entry: icon, name, climates, days, produce, seeds, where seeds come from. Verify: a unit test that the facts come from `FarmSettings` and that only hot crops name desert sand.
- [x] 1.3 J with a seed in hand opens the Plants tab on its crop. Verify: an app test.

## 2. The map

- [x] 2.1 `plant_map`: the pooled ground raster and a mask per crop. Verify: a unit test that every pixel of every mask is `Crop::grows_in` on its texel and that sea and untillable tops are never marked.
- [x] 2.2 `MapOverlay::Plant` with its key and note, put up by "Show on map" and cleared on leaving the map. Verify: app tests of each.

## 3. Checks

- [ ] 3.1 `cargo test`, fmt and clippy (held: the owner was playtesting when this was written).
- [ ] 3.2 Screenshots of the Plants tab and the map's plant layer. For the desktop session's playtest.
