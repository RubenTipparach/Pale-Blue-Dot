## Why

The owner, 2026-12-03, looking at night screenshots of Tenebris that were too
dark: "tenebris should have a moon, moon light?", and on the same stills: "it
just seems kinda flat shaded at night".

Tenebris has two moons in `assets/config/aubade.ron`, Lantern (1,200 m, 26 km
out, an 8-day orbit) and Selene (600 m, 44 km out, 15 days). Both are drawn in
the sky already, at their on-rails positions, as spheres lit by the scene's
sun (`desktop/scene.rs`, `move_bodies`), so their phases show. But neither
lights anything. All of a night's light is a flat fill: the sky's nine SH
coefficients carry a fixed "moon sky" glow (`pbd_core::sky_light::
sky_radiance`, `moon_sky`), raised by `lighting.ron`'s `night_sky_fill` (2.5),
and in the cutscene by `intro_night_fill` on top. A fill from the whole sky
has no direction, so a hill, a cactus or a house at night has no lit side
and no shadow side, and nothing casts a shadow. That is the flat shading.

The sun's cascaded shadows are idle at night (`planet_shadow::shades_nothing`
skips every cascade with the sun under the horizon), so a moon can cast its
shadows through them at no extra draw cost over the day's.

## What Changes

- Each moon of Tenebris over the local horizon lights the world as a
  directional light from where it stands, at the world's time, from the
  system's on-rails orbits (`pbd_core::system`). Its strength follows its
  phase (the sun-moon-eye angle, a Lambert sphere), its angular size and its
  albedo, relative to a full Lantern; its colour is a cool silver-blue,
  reddened and dimmed by the air near the horizon as the sun's is. It is
  zero by day and fades in after dusk.
- The brighter moon casts soft shadows through the sun's cascades. One caster
  at a time: the sun by day, the brighter moon at night. The handover is at a
  moment when neither is lighting anything, so nothing pops.
- Terrain, trees, ground cover, towns, props and craft all take it: the
  terrain's shader and `field_lit.wgsl`, the two paths CLAUDE.md's "Everything
  in the world is lit as the terrain is" names.
- `night_sky_fill` comes down so the flat fill is the stars' and sky's small
  share, and a moonless night stays readable at about today's level or a
  little under.
- The intro cutscene's night is moonlit: its night is chosen as one with
  Lantern up and near full, and its own fill comes down so most of its light
  is the moon's, at about the brightness the owner picked (x3 fill).

## Impact

- `pbd-core`: a new `moonlight` module (where each moon stands in the sky
  from a point, its phase and its light), pure f64 math.
- `pbd-app`: a `moonlight` resource and system; the shadow fit aims at the
  caster; the planet uniform and the field-lit scene each gain the moons;
  `planet_surface.wgsl` and `field_lit.wgsl` add the moons' light; the meter
  counts it; `lighting.ron` gains the moon's settings; the cutscene picks a
  moonlit night.
- Saves: nothing stored changes. The moons are derived from the clock.
- Frame cost: the moon's cascades are the sun's, drawn at night instead of
  skipped. Measured before and after in the design.
