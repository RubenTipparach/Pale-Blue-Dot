# Design: advanced smelting

## Context

The forge (`farming-and-smelting` decision 10) turns 4 mixed ore and 2 coal
into 2 copper ingots, 1 iron ingot and 1 tin ore, and makes bronze from
copper, tin and coal. Coal comes from one ore cell in three. The M20 page's
Refining tab sketches powered smelters for later industry; this change is the
step before it, by hand and by station, for mass transit (phase 5).

## Decisions

### 1. Steel is iron and coal, in two rungs (the owner)

The owner: "Steel is an alloy between iron and coal", and on 2026-12-02,
agreeing to a historical ladder but "simplify it a little, blast furnace +
coke oven first, then advanced blast furnace + rolling mill to crank out
steel bars at scale and steel plates at scale. rolling mill requires power
from hydro dams, which also allows you to start building coal plants".
This replaces the single steel furnace of the first draft.

**Rung 1: coke oven and blast furnace (no power).**
- A **coke oven** (a brick beehive) bakes coal into coke: 2 coal give 1
  coke. Coke burns hotter and cleaner than coal; it is the furnace's fuel.
- A **blast furnace** (a stone stack with a bellows worked by hand, or a
  water wheel's shaft) makes steel ingots: 2 iron ingot and 1 coke give 2
  steel ingot. Small batches, a slow melt. Enough for fittings, tools,
  boilers and a first small craft, not for hulls.

**Rung 2: advanced blast furnace and rolling mill (hydro power).**
- An **advanced blast furnace** (taller, brick-lined, with hot-blast stoves
  beside it) takes a full charge at once: 8 iron ingot and 3 coke give 8
  steel ingot, in less time per ingot than rung 1. Its blowers run on power.
- A **rolling mill** rolls steel at scale: 1 steel ingot gives 2 steel bar,
  2 steel ingot give 1 steel plate. It runs a stack through without the
  player feeding each ingot. It **needs power from a hydro dam**, carried by
  power lines (`early-power`); with no power it stands still.
- **Hydro power opens coal plants.** A coal plant (phase 5's coal power,
  `industry-tiers`) is built from steel bar and steel plate, so it can only
  be built once a hydro dam runs a rolling mill. That is the step from
  water power to coal.

Steel bar is the frame, rail, axle and girder material; steel plate is the
hull, boiler and tank material. Steel ingot is what both are rolled from.

### 2. Glass is sand (the owner)

A **glass kiln** melts sand into glass: 2 sand and 1 coal give 1 glass pane.
Sand is the beach's and the desert's own block.

### 3. What the parts need, and its station

| Material | Made from | Station |
| --- | --- | --- |
| Coke | 2 coal | coke oven |
| Steel ingot | 2 iron ingot, 1 coke | blast furnace |
| Steel ingot, a charge of 8 | 8 iron ingot, 3 coke | advanced blast furnace (powered) |
| Steel bar | 1 steel ingot, gives 2 | rolling mill (hydro power) |
| Glass | 2 sand, 1 coal | glass kiln |
| Steel plate | 2 steel ingot | rolling mill (hydro power) |
| Copper wire | 1 copper ingot | wire drawer (the game's copper wire, now from a station) |
| Cloth | 3 wool, or 4 fibre | loom |
| Tar | 2 log, or 1 coal | tar kiln |
| Rubber | 1 tar, 1 leather | tar kiln |
| Control board | 2 copper wire, 1 steel plate | workbench |

Numbers are recommendations, to be tuned on the mockup's table.

### 4. Lifting gases, in the owner's order

- **Hot air first** (the owner: "start with hot air baloon first, since it
  requires just basic hot air"): a hot air balloon is an envelope of cloth,
  a wicker or plank basket and a burner that burns coal or charcoal. It
  needs no gas made anywhere.
- **Hydrogen next** ("hydrogen should work fgor now"): an **electrolyser**
  splits water into hydrogen on power from the early grid, into a gas tank.
- **Helium later** ("helium is a gas that can be extracted from underground
  pockets"): **helium pockets** lie under the ground, found as oil is found
  (M20's oil tab), and a **gas well** drawn over one fills tanks.

### 5. The mockup first

The owner: "Mock up this stuff first". A Smelting tab on M20, by the
mockups' rules (one 3D view, lit at night, game textures, descriptive text
in the info modal, VT323), showing:

- each new station in 3D at work, by day and lit at night;
- the pipeline drawn as a flow from the ground (ore, coal, sand, wool,
  logs, water, a helium pocket) through each station to the finished
  materials and the parts they make;
- each station's recipes as a table in the info modal.

## Risks

- **Power before hulls.** Steel plate needs a running hydro dam, so a steel
  ship waits on a river and a dam. That is the intended gate; the rung 1
  furnace keeps small craft possible before it.

- **A long chain.** Every part sits at the end of two or three stations. The
  flow drawing is there to judge whether it is too long.
- **Hot air.** A balloon only rises and drifts, with no engine; it is the
  first rung, not the airship.
