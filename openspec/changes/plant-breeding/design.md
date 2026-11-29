## Context

Grounded in the code as of `78677b66`:

- A crop species is a row in `assets/config/farming.ron` (`days`,
  `produce`, `seeds`) with its climates in `pbd_core::farming`; the sowing
  check refuses a seed outside them ("Needs a hot climate", `crop-watering`).
- `Plot` (`pbd_core::farming`) holds `crop`, `planted_s`, `fed`,
  `watered_s`, each a serde-default field so old plot lines still read.
- `Item` is a `Copy` enum and `Stack` is `{ item, count }`
  (`pbd_core::inventory`): a stack cannot carry a record today.
- Sowing and sapling planting are decided by the server
  (`SaveSession::decide_plant`, `decide_plant_sapling` -> `Server::plant`,
  `multiplayer` design 26). Breeding goes the same way.
- Missions: the starter tree and the separate `town-missions-tree`.

Concurrent work: `more-crops` (strawberry, potato, onion, tomato, fruit
trees, per-species saplings and cuttings, grass seed) and
`regrow-everything`. This change sits on top of both: every species
`more-crops` adds is breedable by the same rules with no per-species code,
and the cutting here is the same item family if `more-crops` lands one
first (decision 3).

## Goals / Non-Goals

Goals: a long, legible project for a farmer; numbers a player can read on a
card; one authoritative, deterministic rule for single player and
multiplayer; old saves untouched.

Non-goals: Mendelian genes or dominance; pests as creatures; breeding
animals (`animal-husbandry`); trees in v1.

## Decisions

### 1. Traits: five numbers, each a step on a small ladder

A strain is `Traits { reach, thirst, pace, hardiness, yield_ }`, each an
`i8` step from the wild type's 0, clamped to `[-max_step, max_step]`
(`botany.ron`, default 5). A step turns into an effect by a table in config,
so a card shows plain numbers:

| Trait | Card label | Effect per step (default) | At +5 |
| --- | --- | --- | --- |
| reach | Climate | one more neighbouring climate band each side at +2 and +4; every band at +5 | grows anywhere with air and soil |
| thirst | Water | unwatered pace x(1 + 0.08 per step) | unwatered pace 1.4x wild |
| pace | Growth | days x(1 - 0.06 per step) | 70% of the days |
| hardiness | Pests | pest chance x(1 - 0.15 per step) | 25% of the chance |
| yield_ | Yield | produce + round(0.2 x step x produce) | about double |

Negative steps exist (a bad cross is possible) and do the opposite.
Recommendation taken (ask only with screenshots): steps, not floats, so a
card reads "Growth +3" and saves stay small and exact.

**Cost of strength.** The sum of positive steps is capped at `trait_budget`
(default 15 of 25), so a strain is a choice. A cross past it gives up steps
from the highest trait down, ties in the fixed order reach, thirst, pace,
hardiness, yield. Recommendation taken.

Climate meets the sowing check in one place, `farming::grows_in(species,
traits, climate)`; the refusal names the climates the strain reaches.

Water: `crop-watering`'s `water_speed` stays the watered multiplier; thirst
changes only the unwatered pace, so watering is still worth doing.

### 2. Strain identity and the strain book

A strain is a stored record (generated once, must persist): `Strain { id:
StrainId(u32), species, traits, parents: Option<(StrainId, StrainId)>,
generation: u8, stable: bool, selfings: u8, name: Option<String>, author }`.
The world's strain book holds them. Id 0 is each species' wild type and is
never written. Ids are handed out in order by the server, never from a hash
map's iteration.

`Stack` gains `strain: StrainId` (serde default 0 = wild, skipped when 0).
Stacks merge only when item and strain match; `Item` stays `Copy`. `Plot`
gains `strain` the same way. An old save reads every seed and crop as wild
type, so the format migrates forward by default; no generator version
changes (strains are player-made, not seed-derived).

### 3. Cuttings, the bench, crossing

- F on a ripe crop offers "Take cutting": one Cutting carrying the plant's
  strain and its plot cell; the plant is unharmed (one per plant per
  ripening). If `more-crops` adds a cutting item for saplings, this is the
  same item, keyed by species.
- The **botany bench** is a station (planks, glass, iron) on the station
  mechanism of `farming-and-smelting`: two cuttings of one species and
  `cross_water` waterings make `cross_seeds` seeds (3) of a new strain after
  `cross_time_s`.
- **Adjacency**: the two cuttings' plots must lie within `parent_reach`
  cells (2) of each other. Recommendation taken: crossing at the bench, not
  free pollination in the field, so nothing changes in a field the player
  has not chosen to work.
- Crossing a strain with itself is **selfing**, how a strain stabilises.

### 4. Drawing the offspring: deterministic, server-decided

`Server::cross(store, player, bench, (cut_a, cut_b), now_s, carried)` via
`SaveSession::decide_cross`, as `decide_plant`. The draw is seeded by the
repository's stable hash of `(world_seed, bench_cell, strain_a, strain_b,
bench_cross_count)`: the same crosses in the same world replay identically,
and a client never rolls. Per trait:

```
mid   = (a + b) / 2, rounded toward a on a half
drift = one of -1, 0, +1 with weights (spread, 1 - 2 spread, spread)
child = clamp(mid + drift, +-max_step), then the trait budget
```

`spread` is `drift_chance` (0.25) for an unstable line and 0 for a stable
strain selfed. A child equal to a parent is that parent's strain (no new
record); otherwise a new strain, generation = max(parents) + 1.

### 5. Stability and naming

A strain is stable after `stable_after` (3) selfings in a row whose child
equals it. Harvests always give seeds of the plot's own strain
(recommendation taken: drift happens only at the bench, so a field never
changes under the player). A stable strain may be named once by its author,
up to `name_max_chars` (24), shown as "<name> seed". Names are player text;
the unnamed form is the key `botany-strain-unnamed` ("Wheat No. {number}").

### 6. Where variation comes from

One wild plant in `wild_variant_one_in` (6) is a wild variant: one trait at
+-1, drawn from the world seed and the cell (derived, never saved, as wild
plants are). Picking it writes its strain record (stored from then on).
This is the raw material, and a reason to look at wild plants through the
lens.

### 7. Pests, minimal

| Pest | When | Where | Does |
| --- | --- | --- | --- |
| Blight | rain in the last game day | temperate, warm | stops growth; produce -50% if harvested |
| Aphids | no rain for 2 game days | warm, hot | half pace; produce -25% |

Once per game day a growing crop rolls `pest_chance` (0.04) per pest whose
conditions hold, seeded by `(world_seed, cell, day)`, scaled by hardiness
and by `neighbour_spread` (+0.03 per struck crop within 1 cell). The roll
is on the server in the growth tick; a struck crop stores `pest:
Option<Pest>` on its `Plot` (serde default). It shows as a tint and a
second baked set of stage sprites with spots (lit like the terrain, no
outline), never a mesh change.

**Plant spray** (bench: water bucket and crushed chili or ash), F on a
struck crop: clears it and guards it `spray_guard_days` (2). Explorer worlds
scale `pest_chance` by `explorer_pest_scale` (0.5). A pest never kills a
crop. Recommendation taken.

### 8. Greenhouse frame

Late in the branch: a frame (a `building-planner` piece, generated as
houses are) whose footprint plots count one climate band warmer and halve
pest chance. The non-genetic way past a climate; costs glass.
Recommendation taken.

### 9. Trees and saplings

Not in v1. The `strain` field on `Stack` carries a sapling unchanged, so
trees (fruit trees first: yield and pace) follow as a later change once
`regrow-everything` and `more-crops` land. Open question 5.

### 10. Research tools and the plant guide

- **Hand lens** (glass and a stick): held, it shows the aimed plant's trait
  card: species, strain name or number, generation, stable or not, the five
  steps with their effect in plain numbers ("Ripe in 4 days"), and a pest
  if struck. The card is UI, so it keeps the icon outline look.
- **Bench panel**: two cutting slots, water, output, the range each trait
  can land in (not the draw), the selfing count, a name box when stable.
- **Plant guide** (`plant-guide`): a Strains page per species, wild type
  first, then this world's strains with their traits.

### 11. Botany mission tree

A tree of its own, opened when the starter tree's farming step is done (as
`town-missions-tree` opens from the town). Steps and unlocks:

1. Make a hand lens (lens recipe given at the start).
2. Find a wild variant.
3. Take two cuttings (unlock: botany bench).
4. Cross two plants (unlock: plant spray).
5. Grow a crossed plant.
6. Spray a sick crop.
7. Breed a strain true.
8. Name a strain.
9. Grow a crop far from home (unlock: greenhouse frame).
10. Grow a crop without water (Water +3, never watered).
11. Grow a quick crop (Growth +3).
12. Keep a hardy crop (Pests +4, a season with no pest).
13. Build a greenhouse.
14. Breed a plant for every climate (stable, named, Climate +5).

Each step pays coins (`coins`) from `botany.ron`, counted by the same
counters as the starter missions.

### 12. Multiplayer

New `Request`s, refused plainly as others are: `TakeCutting { at }`,
`Cross { bench, slots, now_s }`, `NameStrain { strain, name }` (author only,
trimmed, length checked), `Treat { at }`. The strain book is server state
sent to clients as records, as towns are. Two players at one bench are
ordered by request order, and the cross count keeps each draw distinct.

### 13. Config: `assets/config/botany.ron`

Validated, units in comments: `max_step`, `trait_budget` (steps); effect
per step per trait (fraction); `parent_reach` (cells); `cross_seeds`
(items); `cross_water` (waterings); `cross_time_s` (s of world time);
`drift_chance` (0..1); `stable_after` (selfings); `name_max_chars`;
`wild_variant_one_in` (wild plants); `pest_chance` (per game day);
`neighbour_spread`; `spray_guard_days` (game days); `explorer_pest_scale`;
`blight_yield_loss`, `aphid_yield_loss`, `aphid_pace` (fractions); coins per
mission step.

### 14. Locale keys (proposed, `locale_en.yaml`)

```
item-hand-lens: Hand lens
item-cutting: "{species} cutting"
item-plant-spray: Plant spray
item-botany-bench: Botany bench
item-greenhouse-frame: Greenhouse frame
act-take-cutting: Take cutting
act-cross: Cross
act-treat: Spray
act-name-strain: Name
botany-strain-unnamed: "{species} No. {number}"
botany-seed-named: "{name} seed"
botany-trait-climate: Climate
botany-trait-water: Water
botany-trait-growth: Growth
botany-trait-pests: Pests
botany-trait-yield: Yield
botany-generation: "Generation {count}"
botany-stable: Breeds true
botany-unstable: Not stable
botany-grows-days: "Ripe in {days} days"
botany-pest-blight: Blight
botany-pest-aphids: Aphids
botany-refuse-species: Same kind of plant only
botany-refuse-cuttings: Needs two cuttings
botany-refuse-far: Plants too far apart
botany-refuse-water: Needs water
botany-refuse-not-ripe: Not ripe
botany-refuse-taken: Cutting already taken
botany-refuse-name: Only a stable strain can be named
guide-strains: Strains
mission-tree-botany: Botany
mission-botany-1 .. mission-botany-14: the step titles in decision 11
```

No notes or explanations in the game; descriptions go in the mockups'
modals.

## Mockups owed before build

Owner, 2026-11-29: "Botany missions tree would be a whole nother mockup".
Two separate mockups, each put on the mockup tracker when first published,
with the tracker link at its top and descriptive text in modals:

1. **Botany missions tree**: its own mockup page, as `town-missions-tree`
   has, showing the tree, its steps, rewards and unlocks.
2. **Breeding bench and trait card**: the game UI of the bench panel, the
   hand lens trait card, the plant guide's Strains page and a struck crop.

The game code starts only after the owner approves them ("approved =
build").

## Risks / Trade-offs

- Strain-split stacks crowd the pack; the strain name on the slot keeps it
  legible.
- The budgeted ladder is a guess, tuned after the mockups.
- Pests add a loss to calm Explorer play; halved there and never lethal.

## Open questions for the owner

To ask in the survey with the two mockups' screenshots. Until then each is
"recommendation taken (ask only with screenshots)":

1. Crossing at a bench (taken) or pollination between adjacent plots in the
   field?
2. A trait budget of 15 of 25 (taken), or allow a perfect all-+5 strain?
3. Pests in Explorer at half chance (taken), or Survival only?
4. Can pests kill a crop in Survival? (taken: no)
5. Trees breedable in a follow-up change, fruit trees first? (taken: yes)
6. Greenhouse frame in this tree (taken) or with `building-planner`?
7. Named strains shown in other players' guides in multiplayer, with the
   author? (taken: yes)
