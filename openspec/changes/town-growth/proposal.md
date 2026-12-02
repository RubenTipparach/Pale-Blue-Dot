# Proposal: town-growth

Status: **approved for build** (owner, 2026-11-29: "Approved everything for
build. Only thing that I wanted extra was aquaducts (made of stone or
wood)"). The owner's survey answers of the same day (G19 to G24) reshape it:
the player does not found towns, and a town never builds on its own; towns
grow because the player builds for them, mostly by taking their house
missions. Design 0 has the answers.

## Why

**The owner, 2026-11-14 (the roadmap):** "the after env v2, we'll down town
building, civil engineerring". **2026-11-26:** "phase 4 is two parts that can
be worked on in parallel: infrastructure and survival". **2026-11-29:**
"mockup stuff for rest of phase 4", and on the survey (G19, how a town is
founded), verbatim: "No starting towns, my idea was to take on missions to
build out hoses for people". "hoses" is read as "houses".

Phase 4a's infrastructure is three parts: early power, town walls and wells
(building-planner presets; civil works were dropped, owner 2026-11-29) and
town building. This change is the third: growing towns on the hex grid
(M15, M22, M33).

What is in the game today (phase 3, `tenebris-towns`, `townsfolk`,
`building-planner`):

- **Towns are laid once and never change.** A world town is charted from its
  template the first time the world needs it and stored as `settlement` and
  `building` records (`pbd_core::settlement::record`). Its people are derived
  from those records. Nothing adds a house, and nothing empties one.
- **The player can build beside a town**, from a blueprint set out as a
  construction site (`building-planner`), but the building belongs to no town:
  a town does not know it is there, and no one moves in.
- **The town board** (`townsfolk` design 6 to 9) posts jobs and pays coins.
- **The infrastructure tree's Town branch waits on this.** Its `ask` ("What
  the town needs") and `grow` ("The town grows") missions read "waits on town
  growth" (`infrastructure-missions` design 2, branch 3).
- **The world already has the shape for it.** `world-persistence` decisions 5
  to 7 give every journal line an author, make the world yield to the player,
  and define world processes on a clock that runs only while the world is
  played.

## What Changes

- **No founding.** The player does not found or charter a town (G19). The
  towns that grow are the world's own towns, laid in phase 3, as they are.
  Outside towns the player builds freely (owner, 2026-12-02: "the player
  cannot explicitly start a town themselves, but they can build as many
  strucutures as they'd like").
- **Town land is protected** (owner, 2026-12-02: "destroying or placing
  blocks near a town should not work. A new plot can be allocated in the
  town planner for the player to build new stuff ... but surrounding blocks
  should not modifiable if it belongs to a town"): dig and place are
  refused in a town's claim, for every player, except in a plot the town
  planner gave that player (design 13).
- **House missions grow a town.** When a household wants to move into a town
  and no bed is free, the town posts a mission on its board: "Build a house
  for the {family}" (G19, the owner's idea). The player builds a house from
  the building planner on one of the town's house plots (or anywhere in its
  claim), the mission is handed in for coins, and the family moves in.
  Every other want is a board mission the same way: a well, a market stall,
  a workshop, an inn, a street to a door, food to its market, and at town
  stage power's uses.
- **The town builds nothing by itself** (G21: "Nowhere"). Every building in a
  town from now on is the player's, through a mission or freely.
- **The town plan.** Each town has a plan of plots and streets inside its
  claim: laid once by a versioned rule round its template, and added to by
  the player, cell by cell (G20, recommendation accepted), at the town's
  board. A plot marks where the town asks for a kind of building; it is the
  town's plan, not the player's land.
- **What grows a town.** Population comes from beds, held by food, water and
  work, and at town stage served by power (stoves, hot water, lamps; G24).
- **Three stages**: hamlet, village at 8 people and town at 24 (G22), each
  with a building or two, each unlocking more claim, more of the board and a
  resident trader.
- **Abandonment.** When food or water fails, a household leaves; an empty
  house goes dark, then weathers, and is never torn down (G23). Nothing a
  player made is touched.
- **Saves.** New stored records (`town_plan`, `town_life`), every change
  authored, world time only while played, every old save's towns as they were.
- **The mockup.** M15 Tenebris Towns (`docs/mockups/towns.html`), the Grow
  and Plan scenes; they show founding and a town that builds for itself, and
  are being redrawn by the mockup session to match these answers.

## Capabilities

### New Capabilities

- `world/town-growth`: the town plan and its plots, needs and population,
  house missions and the board's wants, stages, abandonment, and how all of
  it is stored.

### Modified Capabilities

- None in `openspec/specs/`. `infrastructure-missions` (design, branch 3),
  `building-planner` (design 20) and `world-persistence` (decision 7) are
  in-flight changes this one fills in.

## Impact

- `pbd-core`: a new `town_growth` module (the needs, the stage rule, the
  daily step, the wants and their missions), records `town_plan` and
  `town_life`, the plan's plot check; it uses `records::YieldSet`,
  `building::site` and `economy::market` as they are.
- `pbd-app`: the plan at the town's board, the needs readout, the house
  missions on the board, the steward's hook for the growth process, drawing a
  weathered or dark house.
- `assets/config/town_growth.ron` (new); `locale_en.yaml` keys `town.*`.
- Depends on the `world-persistence` steward (decision 7), which is not built;
  task 2 builds the part of it this needs.
