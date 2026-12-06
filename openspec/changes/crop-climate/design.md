# Design: crop-climate

## Context

- A crop's climates are its `CROPS` row: chili `[Hot]`, wheat
  `[Temperate]`, turnip `[Temperate, Cold]`, and so on.
- Today a cell's climate is `Climate::of(biome_at(terrain, direction,
  layer_altitude(layer) + 1))`: fields, swamp and beach temperate; desert
  and jungle hot; tundra and mountains cold; the sea none. It is computed in
  five places that agree: the server's `climate_of` (planting and soil),
  the app's `farm::climate_at` (seed finds, wild plants, soil), the wild
  plant view, the automation's `soil_of`, and the plant map (from the map
  texel's biome).
- `biome_at` classifies in order: ocean, beach (a band over the sea), tundra
  (latitude), mountains (height), desert (dry), the version 11 swamp
  overlay (`swamp_holds`: low over the sea or beside a river, for how wet it
  is), then wet (swamp if very low, else jungle), else fields.
- Seeds: `seed_turned_up(cell, climate)` picks among the crops that grow in
  the climate by a hash of the cell's key; `grass_seed` gates it to one
  grassy cell in four. Wild plants: `FarmSettings::wild_crop(world_seed,
  cell, climate)`, one grassy cell in forty, among the crops that grow in
  the climate. Wild plants are derived from the seed and the generator, so
  they are generation.

## Measured

A measurement instrument (a scratch test, not committed) asked the
generator at the owner's spot, version 17, 13.910 N 7.611 E:

| | |
| --- | --- |
| surface | 24.5 m (the readout's 25.6 m is the eye's layer) |
| moisture | 0.602 (jungle from 0.524, desert below 0.422) |
| biome | Swamp (the version 11 swamp overlay), top Grass |
| climate today | Temperate: chili refused, "Needs a hot climate" |

Cells within reach, by biome and top (seed 12345 for the wild plants):

| reach | cells | jungle (hot) | swamp (temperate) | chili seed cells | wild chillies |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 30 m | 515 | 168 | 347 | 62, all jungle | 1, jungle |
| 100 m | 5,405 | 2,807 | 1,770 | 955, all jungle | 20, jungle |
| 300 m | 47,127 | 18,583 | 8,595 | 6,170, all jungle | 147, jungle |

So no chili seed and no wild chili is on a cell the planting rule refuses:
the rule is one rule, cell by cell. The fault is the rule's unit. A swamp
cell in the jungle's wet band is called temperate while the jungle cell next
to it is hot, and the player, who sees one jungle, finds chillies on one and
is refused on the other.

Over the whole of version 17 (200,000 directions, 83,276 on land), the land
whose biome climate differs from its band's:

| biome | today | band | share of land |
| --- | --- | --- | ---: |
| swamp in the jungle's band | temperate | hot | 5.4% |
| beach by a desert or jungle | temperate | hot | 5.2% |
| beach past the cold latitude | temperate | cold | 1.3% |

Everywhere else (fields, desert, jungle, tundra, mountains, the temperate
swamps and beaches, 88%) the two are the same.

## Decisions

### 1. A place has two climates; a crop grows if either suits it

`pbd_core::farming::Place { biome, band }`, both `Option<Climate>`:

- `biome`: `Climate::of(biome_at(..))`, as today.
- `band`: the climate of the land's band, by `biome_at`'s own lines with
  the wet-lowland overlays (beach, swamp) left out: none under the sea
  (`surface < sea - 1`, where `biome_at` says ocean); cold past
  `cold_latitude` or above `mountain_elev_m`; hot below `desert_below` or
  above `wet_above`; temperate between.

`Crop::grows_at(place)` is true when the crop grows in either.

Why a union rather than replacing the biome's climate with the band's
(which reads more like a temperature): wild plants are generation and must
stay where they are on every version. A wild wheat in a tropical swamp is
there today; with the band alone, the planting rule would refuse wheat beside
it, the same contradiction the other way round, and fixing it would take a
new generator version for new worlds while old ones kept it. With the union
the biome's climate is always one of the place's, so every wild plant ever
generated stands where its crop can be planted, and no generator version is
needed. It is also the honest reading of a swamp: a tropical swamp is warm
(chili) and a wet lowland (rice-like temperate crops); a cold beach is a
beach and it is cold.

### 2. Every "can this crop grow here" asks the one rule

- The server's plant decision (`accept::plant`) takes a `Place`, read by
  `Server::place_of(cell, layer)`; the app's single player goes through the
  same server, so there is one decision.
- Seed finds: `seed_turned_up(cell, place)` and `FarmSettings::grass_seed(
  cell, place)` pick among the crops that grow at the place. Where the two
  climates agree (88% of land) the list is the same and so is every cell's
  seed. Recommendation taken (ask only with screenshots): a seed drops only
  where its crop can be planted, not in a "close" climate; the owner's
  report is exactly a seed found where it could not be sown.
- The plant map (the field guide and the map overlay) marks a crop where
  `grows_at` holds on the texel's place, read from the texel's direction
  and altitude.
- The app reads a cell's place with `farm::place_at(fine, cell, layer)`,
  the same direction and height as the server (`layer_altitude + 1`).

### 3. What keeps the biome's climate

- **Wild plants** (`wild_crop`), on every version: generation, pinned
  (decision 1). Its signature keeps `Option<Climate>` and its doc says it is
  the biome's.
- **Soil drying** (`Soil::climate`, `crop-water` design 2's `dry_scale`):
  how fast soil dries is not "can it grow", and changing it would change
  existing plots' water. It stays the biome's.
- **Regrown plants and saplings** (`regrow-everything`) and the fern frond
  find keep their own climate check on the biome's climate. They are not
  crops; a later change may give them the place too.

### 4. Saved games

Nothing is stored by this rule. An existing world keeps its ground, trees
and wild plants, cell for cell. What changes for it is what can be planted
on 12% of its land (more, never less: a place's crops today are a subset of
its crops after) and which seed a grassy cell there turns up. Crops already
growing are never re-checked.

## Tests

- In `pbd-core`, on version 17's own ground: at the owner's spot the place
  grows chili; across a scan of a temperate place (fields) and a cold one
  (tundra) no cell turns up a chili seed or grows a wild chili and planting
  chili is refused; across a hot place (a desert, a jungle) chili seeds and
  wild chillies are found and planting chili is accepted.
- For every generator version the build carries and every crop, over a
  sample of land: every seed a cell turns up and every wild plant grows at
  that place by `grows_at`, and `accept::plant` accepts that seed there.
- The server's plant decision refuses chili on a temperate place and sows it
  on a tropical swamp.
- The plant map marks chili on a tropical swamp texel.

## The owner's answer (2026-12-05)

Asked whether the jungle near Huatzico was meant to count as hot (so the fix
is that its swamp cells take chili) or not: "yes makes sense, wherever chilli
can grow they can be planted". The rule as built stands: a place takes a crop
if its biome's climate or its band suits it, and seeds drop and wild plants
stand only where the planting check accepts them. Still open, not asked for:
desert sand turns up no seed, so chili seed is never found in a desert.
