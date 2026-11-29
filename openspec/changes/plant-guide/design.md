# Design

## P1. Tabs in the field guide

`GuidePage` gains `book: Book` (`Fish` or `Plants`, Fish by default) and
`crop: u8`. Two stone plaques under the lintel switch the book; the open one
is latched. The list pane holds both lists, and only the open book's shows,
so the one scroll area keeps its one groove and grip. The entry pane is the
same pane, rebuilt for whichever book is open.

J from the world opens on the fish in hand (as today), or on the Plants tab
when the held item is a crop's seed or its produce (`Crop::of_seed`, or the
row whose `produce` it is).

## P2. A plant's entry

Words from the locale file only: the name in capitals is
`crop.<code>.caps` (the `crop.` data prefix, as `crop.<code>.name`), and a
short plain entry `crop.<code>.entry`. The facts are read off the same
records the farm plays by, never written twice:

| Row | Source |
| --- | --- |
| Grows in | `CropRow::climates`, each by `Climate::name` |
| Ripe in | `FarmSettings::of(crop).days` |
| Gives | `produce` items of `CropRow::produce` |
| Seeds back | `seeds` |
| Seeds from | tilling grass where it grows; desert sand too when the desert's climate is one of the crop's (`sprouts_seed` takes `DesertSand`); or picking a wild one |

The icon is the produce good's (`ItemIcons::goods`).

## P3. Where it grows: the mask

`plant_map` pools the map's base texels (`fish_map::POOL` a side, the block's
centre texel) into a ground raster of `Option<Climate>`: `None` on sea and on
a top that does not till (`farming::tillable`), otherwise
`Climate::of(texel.biome)`. A crop's mask marks a pixel exactly where
`Crop::grows_in` holds on it, the rule planting checks with `climate_at`.
Unlike fish, nothing here moves with the weather, so the ground is built once
per world on the pool, and the four masks are made from it as soon as it
lands and kept. A new generator (a load onto another world) drops them.

The mark is a green, `PLANT_MARK`, so it never reads as the fish's amber.

## P4. The map overlay

`MapOverlay::Plant(u8)` draws the crop's mask as the fish overlay draws its
own: the same layer copies, a legend key "Can grow here" and a note naming
the crop. `clear_fish` becomes the clearing of either guide overlay when the
map is left; another overlay chosen replaces it in `press`, as any does.

## Not done

- Seasons: crops do not yet care about season, so the map has no season.
- Trees and saplings: being added by another change; they join this tab when
  they are a roster.
