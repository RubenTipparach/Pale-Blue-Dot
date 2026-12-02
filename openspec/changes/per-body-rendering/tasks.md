# Tasks

## 1. Make the surface pass planet-local
- [x] Hand the shader `camera_world - body_world`, and build clip from
      `clip_from_world * world_from_body`, so vertex positions stay body-local.
- [x] Move the Rust-side foliage cutoff onto the same body-local altitude.
- [x] The same convention for the sky pass and, when it is bound, the water
      pass. One declared frame, not one per pass.

The existing inline ocean shares the corrected surface frame. The dedicated
water pass remains the separate shader-parity change. The sky shell and its
centre uniform follow the same `PlanetRenderFrame`, derived from the preview
body's f64 system position minus the physics/render origin before casting.

## 2. Prove it with an offset body
- [x] Render a body at the origin and the same body offset, and require the two
      pictures to match. This is the test `CLAUDE.md` already asks for and
      nothing performs, and it is what makes the rule enforceable rather than
      aspirational.

Validated with fixed-time surface and night captures translated by
(16,384, -8,192, 32,768) m. The scene region matches to bounded rasterization
precision (99.9493% and 99.9555% identical pixels); see
`docs/handoff-validation.md` for commands, tolerances and measurements.

## 3. Per-body rendering data
- [ ] Add `serde` (derive) and `ron`, and a small Bevy `AssetLoader`. This is the
      project's first runtime data loading of any kind: there is no
      `assets/config`, no serde, and no custom loader today.
- [ ] One record per body carrying the atmosphere, surface, water and cloud
      values listed in `design.md`, as a RON asset per body.
- [ ] Per-body override with a global default, using an explicit optional rather
      than a zero sentinel - Tenebris uses zero and this project's own rules
      reject that, since a body that wants a rim intensity of zero must be able
      to say so.
- [ ] Land this with `preview-scale-and-shader-parity`'s task 2, which lifts the
      terrain shader's literals into the same uniform. They are one job seen
      from two sides.

## 4. One atmosphere predicate
- [ ] `has_atmosphere(body)` answered once; the sky pass, the distance fog term
      and the cloud shell all read it.
- [ ] A per-body off switch that strips sky scattering and distance fog and
      leaves the rest running, because it is the direct test for whether the
      atmosphere is tinting the water.

## 5. A world's own size (`intro-cutscene` design 23x)
- [x] The world's radius and finest level are values set with its generator,
  read through one accessor in place of `PLANET_RADIUS` (741 reads) and the
  level constants (`BASE_LEVEL`, `FINEST_LEVEL`, `FINE_LEVELS`,
  `cell_key::LAST_LEVEL`); Tenebris's are today's, so saves and digests do
  not move. Built: `planet_radius()` and `planet_finest_level()`, set by
  `switch_generator` from `TerrainConfig::radius_m` and the new
  `TerrainConfig::finest_level`; `base_level()`, `fine_levels()` and
  `band_m()` follow (the bands scaled by the finest cell against
  Tenebris's, exactly one there, so every world's bands hold as many cells).
  Cell keys take level 12 in numbers the old layout leaves unused; keys of
  levels 8 to 11 keep their bits.
- [x] Sizes: Tenebris and Solaria 4,800 m (level 11), Metropoline 9,600 m
  (level 12), Sequoia 7,200 m (level 12, 2.12 m cells: the owner's exception
  to the gold standard), Necromoria 3,600 m (level 11, 2.12 m cells,
  recommendation taken). The worlds' v1 generators are carried unchanged
  with their digests; the sizes are new generators beside them (Sequoia
  1002, Necromoria 2002, Metropoline 4002; Solaria keeps 3001), each pinned
  by its own top-block digest, as a world's later version is a new id.
- [x] `tile_widths` per world, pinned by a test
  (`planet_lattice::each_world_measures_its_own_cell_width`); the shaders'
  radii from the planet's uniforms (they were; the atmosphere shell's mesh
  and radius now follow the live planet).
- [x] The record buffer has room for the largest base a carried world has
  (level 8, 655,362 records, about 94 MB more than a level-7 base) so a
  switch never remakes a buffer a bind group holds; the cull runs over the
  live slots only, so Tenebris culls what it did. A cost to measure on the
  desktop's perf sitting, not measured here.
- [x] Previews of each world for the owner before the cutscene uses them
  (`docs/screenshots/intro-engine/preview-<world>-{orbit,1km,ground}.png`
  and `preview-all-orbit.png`), on the Mac's GPU from the fast build, each
  world opened alone with `--generator <id>` at noon: from 32 km from the
  centre straight down (`--fly --height 32000-R --pitch -89`), from 1 km
  (`--fly --height 1000 --pitch -25`) and standing (`--walk`). The worlds
  stand where Tenebris does in Aubade, so its moons are in the orbit shots.
  Found, not fixed here: the static photo path (`--view orbit`, `--view
  globe`) panics on a missing resource with or without a world switched; at
  1 km the air worlds' cloud deck hides most of the ground; Necromoria,
  airless, still stands under the weather's grey haze on the ground; the
  towns are surveyed on a visited world launched alone and refused ("off
  the patch"), as the cutscene never shows them.
