# Proposal: columns no cave can reach skip the carve

## Why

The owner (2026-12-03) approved idea 3 from `bevy_voxel_world`: its
`chunk_fill_hint` lets streaming skip building and meshing a chunk that is all
air or all one solid. "Performance improvements need no permission" when the
picture stays the same.

## What was found

Pale Blue Dot has no CPU-meshed chunks to skip. Every detail level of the
ground, the base and the four fine levels, is a list of cell records (a height,
a material, corners) and the vertex shader builds every cap and wall from them
on the GPU; there is no all-air or all-solid record, because every record is a
surface. The one place the CPU builds voxel content in bulk is the column tier
(`planet_column::build_with`), a few thousand finest cells round the anchor,
rebuilt at every landing: per column it generates the solid column from the
surface rules, then `column::generate_edited` asks the town crust
(`settlement::ground::crust`), the river and swamp seals, clones the column
for the seal, and carves every worm whose bounding cone holds the column.

A column is then one of two kinds, from the generator's own inputs:

- **uniform**: no gathered worm's cone reaches its direction. Its carve is
  empty, so it is solid from bedrock to the surface and air above (the seal
  restores layers to what they already are). This is the fill hint's "all
  solid under, all air over", per column;
- **mixed**: some worm's cone reaches it; it may hold a cave.

Edits always apply after either, so an edited column is exactly what it was.

## What changes

`build_with` asks `Worms::may_reach(terrain, direction)` (the same cone test
`carve` already filters by, one dot product a worm) and builds a uniform
column with `generate_edited_solid`, skipping the crust, the seals, the clone
and the carve. Identical output, cell for cell: no generator version change,
no save change. `PBD_NO_FILL_HINTS=1` turns it off for an A/B.

## Impact

- `pbd-core/src/worms.rs`: `may_reach`, public, beside `near`.
- `planet_column.rs`: the branch, a switch and a counter.
- The measurement: a test instrument over sample anchors (design 3).
- Frame cost not measured (cloud session, no GPU); the build runs off the
  main thread, so what it moves is how soon a set lands.
