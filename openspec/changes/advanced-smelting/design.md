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

> **Changed 2026-12-04 (`steam-and-coal-power` design 7).** The owner:
> "no electrical stuff yet, still mechanical, but steam adds a layer of
> efficiency to that which is dependent of water or wind". Rung 2 is driven
> by a shaft now (a water wheel, a windmill or a steam engine turning it),
> not by a motor on a power line, and neither station's recipe takes a
> motor. A rolling mill or an advanced blast furnace a save already has on
> a line keeps running from it. Where this design says "hydro power",
> "power line" or "motor" below, read it with that change.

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

## Implementation notes (tasks 2.1 to 2.1d, 2026-12-03)

Written before the code, as the write-up comes first. The owner approved only
the stations balloons and boats need ("ONLY THE ONES RELEVANT TO balloons and
boats"): the coke oven, the blast furnace, the advanced blast furnace, the
rolling mill, the glass kiln, the loom and the tar kiln. The wire drawer,
rubber, the control board, the electrolyser, hydrogen, the gas well and
helium wait (2.3).

### Where each piece goes

Everything follows the grinder and mixer (`56d598d5`) and early power
(`3cfedd97`), appending and never renumbering:

- **Blocks** (`pbd_core::terrain::Material`, saved by code): codes 90 to 96,
  clear of early automation's 80 to 89 and the flowing water's 64 to 79:
  `CokeOven` 90, `BlastFurnace` 91, `AdvancedBlastFurnace` 92, `RollingMill`
  93, `GlassKiln` 94, `Loom` 95, `TarKiln` 96. Their English names (the
  `block:<name>` a recipe writes) are "coke oven", "blast furnace",
  "advanced blast furnace", "rolling mill", "glass kiln", "loom" and "tar
  kiln". An old save names none of them, so it opens unchanged.
- **Stations** (`pbd_core::station::STATIONS`, appended): `coke-oven`,
  `blast-furnace`, `advanced-blast-furnace`, `rolling-mill`, `glass-kiln`,
  `loom`, `tar-kiln`. The rolling mill holds 8 jobs (it "runs a stack
  through without the player feeding each ingot"), the advanced furnace 2
  charges, the rest 4.
- **Goods** (`pbd_core::goods::GOODS`, appended at the end, saved by code):
  `coke`, `steel-ingot`, `steel-bar`, `steel-plate`, `glass`, `cloth`, `tar`.
  The game's wool is `wool` and its fibre `fibre` (both goods today), so the
  loom takes them by those names; nothing is substituted.
- **Recipes** (`assets/config/recipes.ron` and the code defaults it is held
  to), from decisions 1 to 3:

  | Code | Station | Takes | Gives | Secs |
  | --- | --- | --- | --- | ---: |
  | `coke` | coke oven | 2 coal | 1 coke | 20 |
  | `steel-ingot` | blast furnace | 2 iron ingot, 1 coke | 2 steel ingot | 30 |
  | `steel-charge` | advanced blast furnace | 8 iron ingot, 3 coke | 8 steel ingot | 80 |
  | `steel-bar` | rolling mill | 1 steel ingot | 2 steel bar | 4 |
  | `steel-plate` | rolling mill | 2 steel ingot | 1 steel plate | 6 |
  | `glass` | glass kiln | 2 sand, 1 coal | 1 glass | 12 |
  | `glass-desert-sand` | glass kiln | 2 desert sand, 1 coal | 1 glass | 12 |
  | `cloth-wool` | loom | 3 wool | 1 cloth | 8 |
  | `cloth-fibre` | loom | 4 fibre | 1 cloth | 8 |
  | `tar-logs` | tar kiln | 2 log | 1 tar | 20 |
  | `tar-coal` | tar kiln | 1 coal | 1 tar | 15 |

  The advanced furnace's charge is 10 s an ingot against the blast
  furnace's 15 ("less time per ingot than rung 1"), and more on full power.
  Sand is the beach's and the desert's block, so glass takes either (decision
  2), as two recipes because a recipe names one item.
- **The stations' own recipes** (task 2.1c), each at the workbench from what
  the game makes today (recommendation taken, ask only with screenshots):

  | Station | Takes |
  | --- | --- |
  | coke oven | 10 loose stone, 6 stone blocks, 1 iron ingot (its door) |
  | blast furnace | 8 stone blocks, 4 iron ingot, 2 leather, 4 planks (a hand bellows) |
  | advanced blast furnace | 12 stone blocks, 6 steel ingot, 4 cement, 1 motor (its blowers) |
  | rolling mill | 8 steel ingot, 2 axle, 1 motor, 4 stone blocks |
  | glass kiln | 8 loose stone, 4 stone blocks, 1 iron ingot |
  | loom | 8 planks, 4 rope, 2 log |
  | tar kiln | 10 loose stone, 4 stone blocks, 1 bucket |

  The rung 2 stations take steel, so they come after the blast furnace, and
  a motor, so after copper wire: the ladder the owner asked for.
- **Values** (`assets/config/values.ron`, appended): a row for each good and
  block, priced by the market's own derivation test.
- **Names** (`assets/locale/locale_en.yaml`): `item.<good>.name`,
  `station.<code>.name`, `block.<id>.name`, `recipe.<code>.name` and the
  panel's lintel `craft.<station>`; plain words, no notes.

### Power (task 2.1b)

The advanced blast furnace and the rolling mill are appliances on the line,
exactly as the electric stove and the boiler are (`early-power` 13.5, 13.6):

- `power::node_kind` makes both `NodeKind::Appliance`, so a pole within one
  cell joins them to a network; `power::appliance_code` names their rows,
  `advanced-blast-furnace` (4 kW) and `rolling-mill` (5 kW, one water mill's
  6 kW at full flow carries it), in `assets/config/power.ron`, which now
  requires both rows.
- Their queues run on the station's work clock (`power::WorkClock`), which
  moves only at its network's share: with no mill on its network the share is
  0, the clock stands, and no job finishes. The panel's line reads "No
  power" beside the job, as the stove's does (`craft.powered`). A job is
  still queued with its inputs taken, as at every powered station; it rolls
  nothing until power comes, so "take no job" is read as "work no job"
  (the spec's scenario: "has steel ingots queued and no power ... rolls
  nothing and shows that it has no power"). Recommendation taken.
- Hydro power in the game is the water mill (`early-power` design 5), so the
  mill's line stands in for the hydro dam until a dam is its own structure.
- One rule for single player and the server: nothing new in the server, whose
  power tick already serves every appliance.
- The proof is a core test: a rolling mill alone on its network gets a share
  of 0 and rolls nothing in any time; joined by a pole to a running water
  mill it gets the full share and 2 steel ingots become 1 steel plate.

### The look (task 2.1d)

Baked models, as early power's and early automation's are: a committed bake
script `tools/art/smelting_props.py` writes
`assets/models/props/smelting_props.glb` and its table `.ron`, each mesh in a
settlement texture (brick, brickdark, fieldstone, stone, iron, timber, plank,
wool, cloth), smooth round its curves; `Material::modelled` covers the seven,
so the terrain draws none, and a desktop module places them on their cells
under a root with `LitByField` and `LitLikeTerrain`. The 16 px icons for the
seven goods and seven blocks are drawn by `tools/art/smelting_icons.py`,
ported from the approved mockup art of `tools/art/smelting_art.py`, with the
1 px outline UI icons keep. How they look in the game is the desktop
session's playtest.
