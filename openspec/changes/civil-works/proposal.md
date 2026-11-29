# Proposal: civil-works

Status: **planning only**. The write-up and M6's Civil works tab
(`docs/mockups/building.html#civil`). No game code, no data file and no save
change until the owner has looked at the tab and asks for the build.

## Why

The owner, 2026-11-29: "mockup stuff for rest of phase 4". Phase 4a is
infrastructure: town building, civil works and early power (CLAUDE.md, "The
first game loop"). The roadmap step for civil works reads: "Wells, retaining
walls, culverts, stone bridges, ferries and mill races, each a blueprint
built piece by piece".

What exists today:

- `building-planner` (built, `openspec/specs/player/building-planner`): a
  plan drawn at a table, set out as a construction site, built piece by
  piece with the mallet from the pack, changed mid-build. Its plan is rooms,
  walls and storeys: a house, not a bridge.
- `townsfolk` 39 to 42 (built, `openspec/specs/world/roads`): a road marked
  with survey stakes and paved with gravel; deep water on a player's road is
  a plank deck, at most `max_bridge_cells` (6) long, past which the plan is
  refused "Too wide to bridge".
- `water-flow` (built, `openspec/specs/world/water`): Luanti's liquid rule on
  the hex grid. Only an edit starts water moving; generated water never moves
  by itself.
- `log-drives` (built): logs carried by a river's flow, stopping where it
  stops.
- `infrastructure-missions` (planned): its Civil works branch names seven
  missions (`mason`, `well`, `retaining`, `culvert`, `stone-bridge`, `ferry`,
  `race`), each "waits on the civil kit". This change is that kit.
- `early-power` (planned): the water mill, placed on moving water, rated
  6 kW at 1.2 m/s. Its mission tree's `race` wants a mill race to feed it.

Nothing says what a civil work is in the world: which parts are cells, which
are pieces, how one is set out, what it costs, how it meets the water's rule,
how it is saved, or how far a stone arch may reach.

## What changes

- **Civil works, one way to build them.** A civil work is a civil blueprint
  set out as a **civil site** and built piece by piece with the mallet (and
  the shovel and pickaxe for its cuts), exactly as a house site is: a ghost,
  stakes and lime lines, a count left and a bill of materials, changeable
  mid-build. Linear works (a retaining wall, a mill race, a flight of steps)
  are drawn in the world with survey stakes; compact works (a well, a
  culvert, a stone bridge, a ferry's landings) are set out whole from the
  planner's new Civil list.
- **The works**: a well, a retaining wall, a culvert, a stone bridge (span
  limits by material), a cable ferry, a mill race with its head gate, and a
  flight of stone steps on a slope. A weir or dam stays with M20's tier II
  (the water rule never raises a river behind a wall).
- **Cells, pieces and spans.** Everything that carries load, holds ground or
  holds water is **cells** (dressed stone and rubble, on the edit log, as
  any placed block). Parapets, a well's lining and head, a gate's frame and
  rails are **pieces** on cell edges (building's `piece` records). A
  windlass, a water wheel and a ferry raft are **baked models**. A ferry's
  rope is a **span** drawn in code between two points.
- **Water by the rule.** A culvert's channel and an arch's opening are open
  cells, so flowing water passes; a mill race is a channel cut to the rule's
  own grade (a layer down at least every 4 cells, from `DROP_BOOST` 4) and
  opened by its head gate, a cell that is an edit both ways; a well that
  reaches the water table gets one source at its foot. No new water rule.
- **Goods**: dressed stone (the mason's bench) and mortar (the mixer), as
  `infrastructure-missions` lists them, plus timber for centring and gates.
- **Records**: one new kind, `civil-site` (schema 1). Built is derived from
  the cells and pieces, as a house site's is. Old saves have none and open
  unchanged; nothing about generation changes.
- **One server rule** in `pbd_core::civil`, run by the server in
  multiplayer.
- **The mockup**: M6 Hex House Builder gains a Civil works tab, a river
  valley with a stone bridge built stage by stage, a culvert under its road,
  a retaining wall, a well, and a mill race with water running in it and the
  culvert, by day and at night by its lamps and a brazier.

## Capabilities

### New Capabilities

- `world/civil-works`: civil blueprints and sites, what is cells and what is
  pieces, the works and their rules with the water, span limits, the
  `civil-site` record.

### Modified Capabilities

- None in `openspec/specs` until it is built. When built, `world/roads`
  gains that a finished culvert or stone bridge is dry road, and
  `player/building-planner` gains the Civil list.

## Impact

- `pbd-core`: a `civil` module (plans in cells and layers, charting, the
  works' rules, the site diff shared with `building::site`), new materials
  (`DressedStone`, `Rubble`, `Gate`) and the arch's soffit shape bit, the
  water table query, the `civil-site` record.
- `pbd-app`: the planner's Civil list, the civil ghost and centring, the
  arch soffit in the mesher, the windlass, wheel and ferry raft models, the
  rope span.
- Data: `assets/config/civil.ron` (the works, span limits, tunables),
  `civil_costs.ron`, locale keys under `civil.*`.
- `infrastructure-missions`: its Civil works branch counts this change's
  events (`works`); a pointer is added at the end of its design.
- `early-power`: the water mill reads a race's fall as full flow (design 9).
- Nothing is built until the owner approves M6's Civil works tab and asks.
