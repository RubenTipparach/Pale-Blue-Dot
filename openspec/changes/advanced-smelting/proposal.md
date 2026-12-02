# Proposal: advanced smelting, alloys and the materials of mass transit

## Why

Mass transit's parts cost materials the game does not make. The owner,
2026-12-02, stopped a plan to stand iron, bronze and leather in for them
("Woah hang on. Do not sub") and asked for the real pipeline:

- "We need alloy and advanced smelting stuff, create a mock up for the whole
  pipeline. Steel is an alloy between iron and coal";
- "Glass comes from sand";
- "Mock up this stuff first";
- "helium is a gas that can be extracted from underground pockets";
- "hydrogen should work fgor now, start with hot air baloon first, since it
  requires just basic hot air";
- on the steel ladder: "blast furnace + coke oven first, then advanced blast
  furnace + rolling mill to crank out steel bars at scale and steel plates at
  scale. rolling mill requires power from hydro dams, which also allows you
  to start building coal plants".

Today the forge smelts mixed ore into copper, iron and tin, and makes
bronze (`farming-and-smelting` decision 10). Nothing makes steel, glass,
cloth, plate, tar, rubber, control boards or a lifting gas, and the ships'
and airships' parts need all of them (`vehicle-yards` design 9).

## What Changes

A mockup first, then a write-up of each step; no game code until the owner
approves the mockup.

1. **A Smelting tab on M20** (`docs/mockups/industry.html`): the whole
   pipeline from the ground to a finished part, every station in 3D, lit at
   night, with its recipes, and the flow from raw to finished drawn beside.
2. **New materials and their stations** (design decisions 1 to 4):
   - steel from iron and coal in two rungs: a coke oven and a blast furnace
     first, then an advanced blast furnace and a hydro-powered rolling mill
     for steel bar and plate at scale, which opens coal plants;
   - glass from sand, at a glass kiln;
   - plate and wire, at a rolling mill and a wire drawer;
   - cloth from wool or fibre, at a loom;
   - tar from logs or coal, at a tar kiln; rubber from tar and leather;
   - control boards from copper wire and plate;
   - lifting gas: hot air from a burner first, then hydrogen from water by
     an electrolyser, then helium from underground pockets by a gas well.
3. **The parts' real costs** in `vehicle-yards` (design 9) once the materials
   exist.

## Capabilities

### New Capabilities

- `world/smelting`: alloys, glass, plate, wire, cloth, tar, rubber, boards
  and gases, their stations and recipes.

### Modified Capabilities

None until the mockup is approved.

## Impact

- M20 gains a tab; the tracker and `mockup-work.md` follow.
- New goods and stations later append to their tables (append-only), so
  saves are untouched.
