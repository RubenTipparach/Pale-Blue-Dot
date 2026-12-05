# Proposal: crop-climate, one rule for where a crop grows

Status: a playtest fix (owner, 2026-12-05). The write-up comes first; the
code follows it in the same branch.

## Why

The owner, playing on Windows at 13.910 7.611 (25.6 m), in a dark, rainy
jungle by the town of Huatzico, on a tilled plot with chili seeds in the
hotbar, read "F Plant chili seed - Needs a hot climate" and said:

> I'm finding chili seeds in climates where they shouldn't be, and chillies
> themselves

Measured at the spot (generator version 17, the current one; design,
"Measured"): the plot is a **swamp** cell, and a crop's climate today is its
cell's *biome* (`Climate::of(biome_at(..))`), which calls every swamp
temperate. But this swamp is version 11's river and coast swamp laid over
the jungle: its moisture (0.602) is past the jungle's line (0.524), the
same wet tropical band as the jungle cells beside it. Within 30 m of the
plot are 168 jungle cells (hot) and 347 swamp cells (temperate), mixed. The
seed drops and wild chillies come from the jungle cells, where the rule
says hot; the plot a few steps away is a swamp cell, where the same rule
says temperate. Cell by cell the drops, the wild plants and the planting
check agree. Across one place, which the player sees as one jungle, they
contradict each other.

It is not only this spot. On version 17's land, 5.4% is a swamp in the
tropical band (temperate today), 5.2% a beach beside a desert or jungle
(temperate today) and 1.3% a beach past the cold latitude (temperate today).

## What Changes

- **One rule in `pbd-core` decides what grows at a place**:
  `farming::Place::at(terrain, direction, surface_m)`. A place has two
  climates, its biome's (as today) and its **band's**: cold past the cold
  latitude or above the mountains, hot where the moisture is a desert's or
  a jungle's, temperate between, nothing under the sea. A crop grows at a
  place if it grows in either. A swamp in the jungle's band is then hot
  *and* temperate: chili and wheat both grow there. A cold beach grows the
  cold crops as well as the temperate.
- **The planting check uses it** (the server's `accept::plant`, single
  player and joined), and so does the field guide's plant map.
- **Seed drops use it**: a dug or tilled grassy cell turns up the seed of a
  crop that grows at that place, chosen as before by the cell's key. A seed
  drops only where its crop can be planted (recommendation taken, ask only
  with screenshots: exactly the planting rule, not "a climate close to
  it").
- **Wild plants are unchanged, on every generator version.** They are
  generation, so they are pinned; and under the new rule no wild plant of
  any version stands where its crop cannot be planted, because a place's
  biome climate is always one of its climates. A test holds this for every
  version the build carries. No new generator version is needed, so no
  world's ground, trees or wild plants change, and existing worlds keep
  their wild chillies exactly where they are.
- Everything that is not "can this crop grow here" keeps the biome's
  climate: how fast soil dries (`crop-water`), the regrown plants and
  saplings (`regrow-everything`), the fern frond find.

## What does not change

- No generator version, no save format, no record. Old saves open as they
  were; a crop already planted is not re-checked (it never was).
- The roster's climates (`CROPS`): chili is still hot only.
- The refusal text: "Needs a hot climate" where chili cannot grow.

## Impact

- `pbd-core`: `farming` (`Place`, `Crop::grows_at`, `seed_turned_up`,
  `grass_seed`, `accept::plant`).
- `pbd-server`: the plant decision reads the place.
- `pbd-app`: digging's and tilling's seed finds, the plant map, the
  scripted farm, tests.
- For existing worlds: tropical swamps and beaches now take hot crops as
  well as temperate ones, cold beaches cold crops as well; the seed a cell
  turns up there may now be a hot (or cold) crop's. Nothing anywhere else
  changes.
