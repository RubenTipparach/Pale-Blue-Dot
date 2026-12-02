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
- [ ] The world's radius and finest level are values set with its generator,
  read through one accessor in place of `PLANET_RADIUS` (741 reads) and the
  level constants (`BASE_LEVEL`, `FINEST_LEVEL`, `FINE_LEVELS`,
  `cell_key::LAST_LEVEL`); Tenebris's are today's, so saves and digests do
  not move.
- [ ] Sizes: Tenebris and Solaria 4,800 m (level 11), Metropoline 9,600 m
  (level 12), Sequoia 7,200 m (level 12, 2.12 m cells: the owner's exception
  to the gold standard), Necromoria 3,600 m (level 11, 2.12 m cells,
  recommendation taken).
- [ ] `tile_widths` per world, pinned by a test; the shaders' radii from the
  planet's uniforms.
- [ ] Previews of each world for the owner before the cutscene uses them.
