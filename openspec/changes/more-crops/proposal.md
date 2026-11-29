## Why

The owner (2026-11-29): "I want more fruits, like strawberries, potatoes
onion, tomatoes, oranges / And yes some of those grow on specific trees".

The farm grows four crops (wheat, turnip, frost kale, chili). The trees'
fruit (apple, pear, plum, cherry, mango, papaya, marula, baobab) is picked
from wild trees only, and no tree can be planted for its fruit.

## What Changes

- Four new crops, appended to `farming::CROPS`, sown, watered, fed and
  harvested as the others: strawberry (temperate, cold), potato (temperate,
  cold), onion (temperate, hot) and tomato (hot, temperate). Each has a seed
  good (strawberry runners, seed potatoes, onion sets, tomato seed) and a
  produce good, found as the others' are (tilled grass where it grows, wild
  plants), with tuning in `farming.ron`, four stage sprites and icons drawn
  by `tools/art/more_crops_art.py`, and guide entries.
- Three fruit trees, appended to `regrow::PLANTS` (`regrow-everything`):
  apple (temperate), orange and lemon (hot). Each grows from its own sapling
  on its ground and climate, is drawn with a leafy tree-kit model, hangs its
  fruit when grown, and its fruit is picked with F and grows back on the
  tree. Two new goods, orange and lemon; the apple is the wild trees' own.
- Fruit-tree saplings come from felling: a felled temperate broadleaf (oak,
  birch) may give an apple sapling, a felled hot-climate tree (kapok, palm,
  acacia) an orange or lemon sapling.
- Food: the new fruit and the strawberry are eaten raw as fruit; two dishes
  at the campfire, baked potato (potato) and garden stew (potato, onion,
  tomato and a water bucket).

## Capabilities

### New Capabilities
- `player/more-crops`: the new crops, fruit trees and their food.

## Impact

- `pbd-core`: `farming.rs` (rows, tuning), `regrow.rs` (fruit trees, fruit
  record), `goods.rs` rows.
- `pbd-app`: the fruit trees' draw and picking (`regrow_view.rs`, `farm.rs`).
- Assets: `farming.ron`, `regrow.ron`, `cooking.ron`, `survival.ron`,
  `values.ron`, sprites and icons, locale keys.
- Saves: appended goods and crops, saved by code; a new field on `plant`
  records with a default. No generator version moves.
