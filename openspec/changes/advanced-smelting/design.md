# Design: advanced smelting

## Context

The forge (`farming-and-smelting` decision 10) turns 4 mixed ore and 2 coal
into 2 copper ingots, 1 iron ingot and 1 tin ore, and makes bronze from
copper, tin and coal. Coal comes from one ore cell in three. The M20 page's
Refining tab sketches powered smelters for later industry; this change is the
step before it, by hand and by station, for mass transit (phase 5).

## Decisions

### 1. Steel is iron and coal (the owner)

A **steel furnace** (a station block: fire-brick and an iron door, a
bellows) makes steel ingots from iron ingots and coal: 2 iron and 1 coal
give 2 steel. It needs the furnace's bellows worked or a motor on it, as the
forge's air does today. Steel is the base of every mass-transit part.

### 2. Glass is sand (the owner)

A **glass kiln** melts sand into glass: 2 sand and 1 coal give 1 glass pane.
Sand is the beach's and the desert's own block.

### 3. What the parts need, and its station

| Material | Made from | Station |
| --- | --- | --- |
| Steel ingot | 2 iron ingot, 1 coal | steel furnace |
| Glass | 2 sand, 1 coal | glass kiln |
| Steel plate | 2 steel ingot | rolling mill (powered) |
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

- **A long chain.** Every part sits at the end of two or three stations. The
  flow drawing is there to judge whether it is too long.
- **Hot air.** A balloon only rises and drifts, with no engine; it is the
  first rung, not the airship.
