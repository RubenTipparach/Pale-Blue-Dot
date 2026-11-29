# Proposal: town-growth

## Why

**The owner, 2026-11-14 (the roadmap):** "the after env v2, we'll down town
building, civil engineerring". **2026-11-26:** "phase 4 is two parts that can
be worked on in parallel: infrastructure and survival". **2026-11-29:**
"mockup stuff for rest of phase 4".

Phase 4a's infrastructure is three parts: early power, town walls and wells
(building-planner presets; civil works were dropped, owner 2026-11-29) and
town building. This change is the third: building and growing towns on the hex
grid (M15, M22, M33).

What is in the game today (phase 3, `tenebris-towns`, `townsfolk`,
`building-planner`):

- **Towns are laid once and never change.** A world town is charted from its
  template the first time the world needs it and stored as `settlement` and
  `building` records (`pbd_core::settlement::record`). Its people are derived
  from those records. Nothing adds a house, and nothing empties one.
- **The player can build beside a town**, from a blueprint set out as a
  construction site (`building-planner`), but the building belongs to no town:
  a town does not know it is there, and no one moves in.
- **The infrastructure tree's Town branch waits on this.** Its `ask` ("What
  the town needs") and `grow` ("The town grows") missions read "waits on town
  growth" (`infrastructure-missions` design 2, branch 3).
- **The world already has the shape for it.** `world-persistence` decisions 5
  to 7 give every journal line an author, make the world yield to the player,
  and define world processes on a clock that runs only while the world is
  played. Decision 7 says "Town growth and abandonment are written later, as
  processes behind this interface". This is that change.

## What Changes

- **Founding.** A player founds a town by raising a town hall from its preset
  with a charter in the pack. The finished hall claims a ring of land round it
  on the hex grid; claims never overlap another town's.
- **The town plan.** At the hall's plan table the player marks plots inside
  the claim: houses, fields, pasture, market, workshop and civic (a well, a
  lamp post), each a run of whole cells fronting a street, and the streets
  themselves (marked for paving the way roads are). A 2D plan beside the
  world, with the needs readout.
- **What grows a town.** Population comes from housing (beds), fed by food,
  water and work, and later lit by power. Food is the first loop's: crops,
  eggs, milk, meat, fish and dishes in the town's stock. Townsfolk move in a
  household at a time when every need is met and a bed is free.
- **Three stages.** Hamlet, village and town, each reached by population and
  a building or two, each unlocking more claim, more of the board, a resident
  trader, and what the town will build for itself.
- **Who builds.** The player builds from blueprints. The town builds on its
  own over world time, on plots the player left for it, from materials in its
  stock, through the same construction site the player uses. The town never
  changes anything the player made.
- **Abandonment.** When food or water fails a household leaves; an empty house
  goes dark, then weathers. Nothing is torn down and nothing a player made is
  touched.
- **World towns grow too.** The towns the world laid in phase 3 get a growth
  record the first time growth runs for them, starting from what they already
  are, and grow on plots their template left free.
- **Saves.** New stored records (`charter`, `town_life`), every change
  authored, world time only while played, every old save's towns as they were.
- **The mockup.** M15 Tenebris Towns (`docs/mockups/towns.html`) gains two
  scenes: Grow (`#grow`, one town at its three stages, day and night) and Plan
  (`#plan`, the town plan on the hex grid with its needs).

## Capabilities

### New Capabilities

- `world/town-growth`: founding and claiming, the town plan and its plots,
  needs and population, stages, the town building for itself, abandonment,
  and how all of it is stored.

### Modified Capabilities

- None in `openspec/specs/`. `infrastructure-missions` (design, branch 3) and
  `world-persistence` (decision 7) are in-flight changes this one fills in;
  each keeps its own text, with a pointer line at the end of
  `infrastructure-missions`' design.

## Impact

- `pbd-core`: a new `town_growth` module (the needs, the stage rule, the
  daily step, the builder's choice), records `charter` and `town_life`, the
  plan's plot check; it uses `records::YieldSet`, `building::site` and
  `economy::market` as they are.
- `pbd-app`: the hall's plan table screen, the needs readout, the steward's
  hook for the two processes, drawing a weathered or dark house.
- `assets/config/town_growth.ron` (new); `building_planner.ron` gains the hall
  presets; `locale_en.yaml` keys `town.*`.
- Depends on the `world-persistence` steward (decision 7), which is not built;
  task 2 builds the part of it this needs.
- No game code in this round: write-up and mockup only.
