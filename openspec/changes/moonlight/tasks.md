## 1. Measure first

- [ ] 1.1 Before stills (play: open ground, a campfire, a lamp-lit town, with
  a full Lantern, a crescent and a moonless night; the cutscene at 3 s, 10 s
  and 40 s; a frame looking up at the moon), with their mean brightness and
  the eye's EV (`PBD_EV_LOG=1`).
- [ ] 1.2 The frame at night before (real time, fast build, M4 Max).

## 2. The moons' light (design 1 to 3)

- [ ] 2.1 `pbd_core::moonlight`: each moon's direction from the eye, phase,
  lit fraction and light; the night ramp; the caster with its hysteresis.
- [ ] 2.2 Tests: under the horizon none; full over crescent; none by day;
  one caster at a time; an offset planet the same.
- [ ] 2.3 `lighting.ron`: `moon_light`, `moon_tint`, validated.

## 3. In the game (design 4 to 7)

- [ ] 3.1 The `Moonlight` resource from the camera each frame; the cascades
  fitted to the caster, `shades_nothing` asking of it.
- [ ] 3.2 The planet uniform and the field-lit scene carry the moons; the
  terrain's shader and `field_lit.wgsl` add their light, the cascades read
  for the caster only.
- [ ] 3.3 `night_sky_fill` rebalanced; the meter counts the moons.

## 4. The cutscene (design 8)

- [ ] 4.1 Its night chosen moonlit; `intro_night_fill` brought down.

## 5. Proof

- [ ] 5.1 After stills beside the before, one contact sheet with each
  still's mean; the EV after.
- [ ] 5.2 The frame at night after, the same way as 1.2.
- [ ] 5.3 A night walk under the moon, past a fire into a lamp-lit town, one
  BEFORE | AFTER video on Drive; the owner's look at it.
- [ ] 5.4 Still owed: the moon on the water and the clouds.
