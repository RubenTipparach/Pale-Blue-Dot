# Design: chunk-fill-hints

## 1. Where the CPU builds terrain, by tier

| Tier | What the CPU builds | Uniform case |
| --- | --- | --- |
| base level | one record per cell, once per generator | none: every record is a surface |
| fine levels 8 to 11 | records per landing (`generate_fine_live`), heights and materials sampled | none: every record is a surface; caps and walls are made in the vertex shader |
| column tier (finest, inside `reach_m`) | a `Column` of 504 layers per cell, carved by worms, then flood, rivers, light | a column no worm reaches |
| river band | columns along rivers, `worms_m` 0 | already built solid (no worms gathered) |

There is no CPU meshing at any tier, so the hint has nothing to skip there.

## 2. The classification

`gather` collects the region's worms once. Each `Worm` carries a bounding cone
(`axis`, `cos_reach`) holding every capsule; `carve` already visits only the
worms whose cone, loosened by 4 m, holds the column (`near`). `may_reach` is
that same filter asked once: if no worm passes it, the carve would open no
layer, so:

```text
generate_edited = solid; crust?; seal = sealed_from?.clone(); carve (nothing);
                  restore sealed layers (to what they are); edits
                = solid; edits = generate_edited_solid
```

The rim already takes `generate_edited_solid`, so a uniform column is built the
way the rim is. Edits are applied in both paths after the column is made,
so a dug or built cell is always exactly its edits over the generator: the
hint never decides anything about an edit.

All-air columns do not exist (bedrock is layer 0). "All solid and not
visible" has no counterpart: a column in the tier is drawn by its top.

## 3. The instrument and what it measured

`fill_hint_counts` (a test, `--ignored`, a measurement instrument only): builds
the column tier at sample anchors (a walk of 8 anchors 55 m apart, and points
round the world including the far side), with the hint on and off, timing
`build_with` on one thread and counting uniform columns. CPU only; the debug
`fast` test profile, cloud container.

Best of three per point, `fill_hint_counts`, 2026-12-03, cloud container:

| Point | Uniform columns | Tier build, hint off | on |
| --- | ---: | ---: | ---: |
| walk 0 m | 8 of 3,112 | 113.5 ms | 114.7 ms |
| walk 55 to 385 m (7 anchors) | 0 of 22,537 | 930.2 ms | 951.6 ms |
| far side | 3,059 of 3,264 | 66.3 ms | 61.9 ms |
| north | 0 of 3,835 | 134.8 ms | 135.0 ms |
| east | 3,671 of 3,896 | 78.1 ms | 77.8 ms |
| all | 6,738 of 36,644 (18%) | 1,323 ms | 1,341 ms |

**What it says.** Where a region has no caves nearly every column is uniform
(94% on the far side and east), and where it has caves almost none is: a worm's
bounding cone is wide, so it covers the whole 90 m tier. And the time saved is
inside the noise (the far side 4.4 ms of 66, the rest within a few ms either
way, one walk anchor 21 ms slower in one sitting and the same code). The carve
is not where a tier's build goes: `carve` already skipped worms by the same cone
test, and the build is dominated by the phases after it (flood, the river
settle and the light, `BuildPhases`). So the hint removes per-column work that
was already cheap: the crust and seal queries and a column clone for each
uniform column, about 0.1 to 1.4 us a column here.

**Kept** because it is the same picture, cell for cell (pinned by
`the_fill_hint_builds_the_same_tier`), costs one cone test a worm, and makes
the uniform case explicit for the next step. **Not claimed as a speedup.** A
real fill hint for this engine would skip the light bake for a uniform column
whose neighbours are uniform (open sky above the top, dark below, by rule);
that is a follow-up, measured first, because the light is where the build's
time is.

Frame cost was not measured (cloud session, no GPU). An offset planet is not
a separate case here: the column build takes a direction on the unit sphere
and the generator's config, never a world position, so it has no frame to
offset; the second-world case is covered by the sample anchors' different
biomes and the far side, not by switching the global generator inside a
parallel test run.
