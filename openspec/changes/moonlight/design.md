## Context

The owner, 2026-12-03: "tenebris should have a moon, moon light?" and "it
just seems kinda flat shaded at night". Through the coordinator, the same day:
the cutscene keeps about the night brightness the owner picked (the night
fill x3, `intro_night_fill` 3.0), "but with directional moonlight doing most
of the work instead of the flat fill".

What is there today (`a91b7221`):

- **The moons are drawn.** `desktop/scene.rs` spawns every body of
  `aubade.ron` but Tenebris as a sphere in its map and `move_bodies` places
  it each frame from `System::placed(clock)`, carried into the planet's frame
  by the sky's rotation, render-local through the floating origin in f64. The
  spheres are lit by the scene's `DirectionalLight` on the sun, so Lantern
  and Selene show their phases, and `sunlight_past` darkens one in
  Tenebris's shadow. From the ground Lantern is 5.3 degrees across (1,200 m
  at 26 km less the ground's 4.8 km), ten times the real Moon; Selene is
  1.6 degrees. Its size stays (the owner, 2026-12-03, first "moon = 1/2
  tenebris size", then "1200 is fine": Lantern keeps 1,200 m).
- **They light nothing.** The night's light is the sky's SH: `moon_sky`
  `(0.008, 0.011, 0.020)` of radiance by the night's share, times
  `night_sky_fill` (2.5 in `lighting.ron`), times `intro_night_fill` in the
  cutscene. A fill from all round: a face's light at night depends only on
  how far it faces up.
- **The eye at night** sits at its ceiling, `exposure_max_ev` less
  `night_ev_cut`, 1.4 EV (`intro-cutscene` design 36, measured with
  `PBD_EV_LOG=1`): the night's metered mean is far under the key, so more
  light at night shows as more light, not as a darker eye.
- **The cascades are idle at night.** `fit_cascades` aims them at the sun and
  `shades_nothing` skips each one whose receivers all have the sun under
  their horizon.

## Decisions

1. **Where a moon is, from where the eye is** (`pbd_core::moonlight`).
   - Each moon of the planet (a body whose parent is `home`) is placed by
     `System::placed(clock)` in the system frame, relative to Tenebris's
     centre, f64, and turned into the planet's frame by
     `Clock::sky_from_system`. The star likewise, by `star_from_home`.
   - The way to it is from the observer, not the centre: Lantern is 26 km
     out over a 4.8 km world, so parallax moves it by up to 11 degrees. The
     observer is the camera, as a body-relative f64 point
     (`camera - frame.center` in f64, as `fit_cascades` takes it), so the
     floating origin's rules hold: no planet-centred f32 is stored or
     integrated, and directions are cast to f32 only once unit.
   - The function takes the planet's centre and the observer in one frame,
     so an offset planet is the same sum (a test).
2. **How bright a moon is.**
   - Its phase angle `a` is the angle at the moon between the star and the
     observer; its lit fraction `(1 + cos a) / 2`. The light it sends is a
     Lambert sphere's, `(sin a + (pi - a) cos a) / pi`: one at full, `1/pi`
     at half, none at new.
   - Times its albedo (a core table: Lantern 0.14, a pale moon worth its
     name; every other moon 0.12) and its solid angle from the observer
     (`(r/d)^2`), both against a full Lantern at its orbit's distance; times
     the share of the star the planet leaves it (`sunlight_past`, an
     eclipse).
   - So Selene full is about a tenth of Lantern full, and a crescent a few
     percent; Lantern overhead is half again its value at the horizon
     (parallax brings it 4.8 km nearer).
   - `lighting.ron`'s `moon_light` sets what a full Lantern at that
     reference gives a face turned to it, in the shaders' units (the noon sun
     is about 1). Physically it would be a few ten-thousandths, which nobody
     could see; this is a game's moon, as the sun's size is (x12).
   - The colour is `moon_tint`, a cool silver-blue, times the air between,
     the sun's own `transmittance` at the moon's elevation over its value at
     60 degrees (so it reddens and dims near the horizon), and cut at the
     horizon per fragment as the sun is (`smoothstep(-0.0145, 0.02, e)`).
3. **Only at night.** The moons' light is multiplied by a ramp on the sun's
   elevation at the eye, `1 - smoothstep(-0.14, -0.04, e)`: none while the
   sun is up or within about two degrees under, whole at eight under. By day
   it is zero (a test); a daytime moon is drawn, it lights nothing.
4. **One shadow caster at a time.** The cascades are fitted to one
   direction, the caster's:
   - the sun while the moon ramp is zero;
   - at night the brighter of the moons over the eye's horizon, if any gives
     light; a moon keeps the cascades until the other is half again as
     bright (no flicker where two are close);
   - otherwise the sun, and the cascades sit idle as they do today.
   - The handover is smooth because it is made where the light that gains or
     loses its shadows is nil: at dusk the sun has been under every receiver
     near the eye for two degrees (its term is zero) and the moon's ramp is
     still zero, and it rises from there; at dawn the reverse. A moon setting
     hands its cascades back as its own horizon cut takes it to zero.
   - A shader samples the cascades for the caster only (a flag rides with
     the moon), so the sun's term never reads a map drawn from the moon.
   - `shades_nothing` asks the same question of the caster's direction, so a
     cascade whose receivers all have the moon under their horizon is
     skipped as at night today.
   - The soft shadows' spread is the moon's own apparent radius as a
     tangent (Lantern's 0.048), against the sun's 0.056 (x12): moon shadows
     are about as soft as the sun's.
   - The second moon lights without shadow; at a tenth of the first, its
     unshadowed share is small.
5. **What takes it.** The terrain's shader (ground, walls, columns, trees,
   ground cover, the reflection walk) and `field_lit.wgsl` (towns, props,
   drops, craft, creatures): a moon term beside the sun's, `rgb *
   max(n.l, 0) * horizon * cloud * shadow * sky`, through the field's sky
   channel as the sun's is, so a cave or a room is not moonlit. Not yet: the
   water's glint, the clouds and the rain volume (they keep the night sky's
   fill; listed as still owed).
6. **The flat fill comes down.** `night_sky_fill` 2.5 to a value measured so
   a moonless night stays readable, about today's or a little under, and a
   moonlit one is clearly brighter and shaded. `moon_sky` in the sky's own
   radiance is unchanged (it is also the sky drawn).
7. **The meter counts the moon.** `tone::target_ev` adds the moons' light on
   an upward face to the metered mean. At night the target stays over the
   ceiling, so the eye stays at 1.4 EV (measured before and after); a night
   key of its own is added only if the measurement shows a moonlit night
   pushed down.
8. **The cutscene's night is moonlit.** Its night is moved to the darkest
   hour at the camp today; it becomes the hour, within the next ten days, at
   which the moons light the camp most while the sun is well down (Lantern
   high and near full). `intro_night_fill` comes down so the mean of the
   climb stays about where the owner's x3 put it, with most of it the moon's.

## Risks

- A moon below the horizon of the eye but over that of far ground: its light
  is cut per fragment by its own elevation there, so the far ground is lit
  as it should be; it casts no shadow there (the caster needs it over the
  eye's horizon). Small, at the edge of a moonrise.
- The cascades at night draw what the day draws: the frame at night costs
  what the day's shadows cost. Measured.

## Measurements

To be filled in from the runs (M4 Max, fast build, 1600 x 900 points):
the EV before and after, the mean brightness of each still, and the frame
cost of the moon's shadows.
