## Why

The owner (2026-11-29): "Aw dang we only have 4 types of plants? We should
add trees growing in regions same with cactus too, ferns as well. We need to
be able to regrow everything. Some way to regrow grass seeds would be nice
too".

Today only the four crops are planted. `tree-saplings` gave one generic
`sapling` that regrows a felled tree only in its own cell, shows nothing
while it grows, and refuses open ground. A cactus, a fern or grass, once
taken, is gone.

## What Changes

- Every wild plant gets its own propagule, appended to the goods table with
  a 16 px icon drawn by `tools/art/regrow_icons.py`: a sapling per tree
  species (oak, birch, kapok, palm, acacia, pine, willow; the tree line's
  krummholz gives a pine sapling), a cactus cutting, a fern frond and grass
  seed.
- Felling a tree (generated or planted) drops its own species' sapling at
  `saplings.ron`'s roll, instead of the generic one. Digging a grassy cell
  may turn up grass seed, or a fern frond where the biome grows ferns
  (`regrow.ron`).
- The right button with a propagule plants it on open ground, gated like a
  crop: the plant's ground (earth, sand, snow for a pine, bare dirt for
  grass) and its climates (the crops' `Climate`), with plain refusals ("Needs
  sand", "Too cold here", "Needs a hot climate").
- A planted plant is a `plant` record by cell key. Its stage is derived from
  the clock; it is drawn while it grows at its stage's size and grown at
  full size: trees with the species' own tree-kit model, ferns and grass as
  clumps of baked pixel sprites. A grown planted tree is worked by the axe
  for logs and drops its sapling again.
- The field guide's Plants tab lists the new plants with where they grow.
- The old generic `sapling` keeps its rule and old saves load unchanged.

## Capabilities

### New Capabilities
- `player/regrow`: propagules, planting on open ground, growth and the
  grown plant.

## Impact

- `pbd-core`: `regrow.rs` (roster, rule, record, settings), `goods.rs` rows.
- `pbd-server`: `Server::plant_propagule`.
- `pbd-app`: `WorldSave::decide_plant_propagule`, `RegrowConfig`, digging
  (drops, planting, chopping a planted tree), `regrow_view.rs` (the draw),
  the guide's Plants tab and the map's plant overlay.
- Assets: `assets/config/regrow.ron`, icons and sprites, locale keys.
- Saves: a new record kind only; no generator version moves.
