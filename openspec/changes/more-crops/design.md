## Context

`farming::CROPS` is an append-only roster; a plot names its crop by code.
Each crop has a seed and a produce good, a `CropTuning` row in
`farming.ron` (a named field each), four stage sprites under
`assets/items/crops/`, and a guide entry. Wild plants and tilled grass give
the seeds of crops that suit the climate (`seed_turned_up`, `wild_crop`),
so a new crop's seeds turn up with no new rule. `regrow-everything` added
planted plants (`regrow::PLANTS`, `plant` records) drawn from the tree kit.
Fruit eaten raw is the `fruit` value class (`values.ron`), which
`survival.ron`'s `fills` and `eaten` read.

## Decisions

All recommendation taken (ask only with screenshots), but the owner's list
of crops and "some of those grow on specific trees".

1. **Four crops, appended**, sown and kept as the others:

   | Crop       | Seed good       | Climates        | Days | Produce |
   | ---        | ---             | ---             | ---: | ---:    |
   | strawberry | strawberry runners | temperate, cold | 4 | 3 |
   | potato     | seed potato     | temperate, cold | 5    | 4       |
   | onion      | onion set       | temperate, hot  | 4    | 3       |
   | tomato     | tomato seed     | hot, temperate  | 5    | 4       |

   `FarmSettings` gains a field per crop with a serde default, so an older
   `farming.ron` still reads. Their seeds come where the others' do: tilled
   grass (and desert sand for a hot crop) and wild plants, by climate.
2. **Oranges and lemons grow on trees; strawberries, potatoes, onions and
   tomatoes in the field**, as they do. The fruit trees are rows of
   `regrow::PLANTS` with a `fruit` good: apple (temperate, grass or dirt),
   orange and lemon (hot, grass or dirt). They take the oak's tree-kit
   model (a leafy broadleaf; the kit has no orchard tree, and a new kit
   species would touch the GPU tree draw and its tests), grow in
   `fruit_tree_days` (4), and are felled for logs like any planted tree.
3. **Fruit on a planted tree**: once grown, a fruit tree bears
   `fruit_count` (3) fruit; F picks them all, stored on its `plant` record
   as `picked_s`, and they hang again `fruit_regrow_days` (6) game days
   later. `picked_s` has a serde default (`None`), so a `plant` record from
   before reads as never picked. The fruit hang as small cut-out cards of
   the fruit's own pixel sprite at the model's fruit anchors, drawn only
   while the tree has fruit.
4. **Fruit-tree saplings** come from felling (`regrow::felled_drop`): on
   the same roll that gives a tree's own sapling, a second hash of the cell
   gives, one tree in `fruit_sapling_one_in` (4), a fruit sapling: apple
   from an oak or birch, orange or lemon (by the hash) from a kapok, palm or
   acacia. A felled planted fruit tree gives its own sapling back.
5. **Food**: strawberry, orange and lemon are `fruit` (eaten raw, as the
   wild fruit). Potato, onion and tomato are crops, cooked: baked potato
   (two potatoes, campfire) and garden stew (potato, onion, tomato and a
   water bucket, campfire), each with a meal effect, a fill and a value.
6. **Art**: `tools/art/more_crops_art.py` draws the new icons (16 px, with
   the icons' outline) and the crops' four stage sprites (no outline: they
   stand in the world), in the existing crop sprites' palette.

## Saves

Appended crops and goods, saved by code; `FarmSettings` fields default;
`Planted::picked_s` defaults. No generator version moves.

## Risks

- The fruit trees all wear the oak's shape; told apart by fruit colour.
- Picking a planted fruit tree goes through the save's hands path, not a
  server request; multiplayer joining clients cannot pick it yet.
