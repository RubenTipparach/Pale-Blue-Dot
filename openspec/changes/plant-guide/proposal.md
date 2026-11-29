# Plant guide

## Why

The owner, 2026-11-28, after the fish field guide got its wiki list and its
"where it spawns now" map: "your gonna need to make something similar for the
fish guide for growing plants too". A player holding chili seed has no way in
the game to learn that chili grows only where it is hot, that desert sand
turns its seeds up, or where on the planet that is.

## What changes

- The field guide (J) gets two tabs, **Fish** and **Plants**. The Plants tab
  lists every crop of `farming::CROPS` (wheat, turnip, frost kale, chili).
  Wild plants are not a separate roster: a wild plant is a crop of the same
  table growing on its own (`FarmSettings::wild_crop`), so it is the same
  entry.
- Each plant entry shows its icon and name, the climates it grows in, the
  days to ripe, the produce and the seeds a ripe crop gives (`FarmSettings`),
  where its seeds come from, a planet thumbnail with where it can grow
  marked, and a "Show on map" plaque.
- The map gets a plant overlay, `MapOverlay::Plant(crop)`, put up only from
  the guide and cleared like the fish one: by another overlay, or by leaving
  the map.
- J with a crop's seed or produce in hand opens the Plants tab on that crop.

Tabs rather than a second screen: recommendation taken (ask only with
screenshots). One `Screen::Guide`, one J key, one panel and its scroll panes;
a new screen would add a key and a `menu::Screen` variant for the same panel.

## Impact

- `crates/pbd-app/src/desktop/guide.rs` (tabs, plant list and entry),
  a new `plant_map.rs` beside `fish_map.rs`, `map_screen.rs` (the overlay),
  `fish_map.rs` (wants a fish mask only on the Fish tab), the locale file.
- No save, generator or rule changes. The map reads the rules farming
  already plays by.
