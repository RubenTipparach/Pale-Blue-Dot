## 1. Measure first

- [x] 1.1 Before stills (play: open ground, by a lantern, a lamp-lit town,
  with a full Lantern, a crescent and a moonless night; the cutscene at 3 s,
  10 s and 40 s; a frame looking up at the moon), with their mean brightness
  and the eye's EV (`PBD_EV_LOG=1`). Design, Measurements.
- [x] 1.2 The frame at night before (real time, fast build, M4 Max): the
  same build with `moon_light` 0, interleaved.

## 2. The moons' light (design 1 to 3)

- [x] 2.1 `pbd_core::moonlight`: each moon's direction from the eye, phase,
  lit fraction and light; the night ramp; the caster with its hysteresis;
  the cutscene's moonlit night.
- [x] 2.2 Tests: under the horizon none; full over crescent; none by day;
  one caster at a time; an offset planet the same (core and app).
- [x] 2.3 `lighting.ron`: `moon_light`, `moon_tint`, validated.

## 3. In the game (design 4 to 7)

- [x] 3.1 The `Moonlight` resource from the camera each frame; the cascades
  fitted to the caster, `shades_nothing` asking of it.
- [x] 3.2 The planet uniform and the field-lit scene carry the moons; the
  terrain's shader and `field_lit.wgsl` add their light, the cascades read
  for the caster only; wet ground takes the first moon's glint.
- [x] 3.3 `night_sky_fill` 2.5 to 2.0; the meter counts the moons.

## 4. The cutscene (design 8)

- [x] 4.1 Its night chosen moonlit; `intro_night_fill` 3.0 to 1.75.

## 5. Proof

- [x] 5.1 After stills beside the before, one contact sheet with each
  still's mean; the EV after.
- [x] 5.2 The frame at night after, the same way as 1.2: about 8 ms at the
  median, what the sun's shadows cost by day.
- [ ] 5.3 A night walk under the moon through a lamp-lit town, one
  BEFORE | AFTER video on Drive (`pale-blue-dot-moonlight-before-after-1080p60.mp4`,
  https://drive.google.com/file/d/1qEhKzkZrhX4ZttrLQ6RxCv7ODzCcj7lh/view; a
  stroll out of Holbrook and back under a full Lantern, no campfire on the
  route); the owner's look at it.
- [ ] 5.4 Still owed: the moon on the water sheet, the clouds and the rain
  volume; a campfire still in play (the cutscene's camp has one); whether
  the moon's shadows should cost less (for the owner, with screenshots).
