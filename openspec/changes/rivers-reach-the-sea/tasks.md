# Tasks

## 1. Measure
- [x] The instrument `rivers::mouths::where_rivers_end`: version 16, the
      default world and three seeds (design 3).

## 2. Pin version 16
- [ ] `planet_gen::tests::version_16_keeps_its_ground`, before 17 lands.

## 3. Version 17
- [ ] `RiverSettings::to_sea`, `V17`; `TENEBRIS_V17`; `for_version(17)`;
      `GENERATOR_VERSION` 17.
- [ ] The drainage map ends rivers only at the open sea (design 5.1).
- [ ] Ceilings: 0 from a lake on, and at the mouth (5.2).
- [ ] The mouth reach's wander eases out (5.3).
- [ ] No ground raised where it is under the sea; the levee over the
      reach's own water (5.4).
- [ ] `climate_ground` reads version 11's rivers; `settled-g17-*` shipped
      as copies of 16's.
- [ ] The map's build time, before and after.

## 4. Tests
- [ ] `version_17_s_rivers_all_reach_the_sea`.
- [ ] `version_17_s_mouths_meet_the_sea_at_its_level`.
- [ ] `version_16_still_has_its_short_rivers`.
- [ ] Version 17's rivers never rise downstream.
- [ ] Versions 4 to 16's digests unchanged.

## 5. Show it
- [ ] For the desktop session's playtest: a new version 17 world, walked or
      boated down three rivers to the sea (one that crossed a landlocked
      pool on version 16), with before-and-after screenshots against
      version 16 at the same places (`--generator 16` and `17`), the far
      view of a mouth included.
- [ ] For the desktop session's playtest: the lake outlets' gorges looked
      at; to the survey with screenshots if they read badly.
- [ ] For the desktop session: frame cost (`tools/perf_suite.py`), not
      measured in the cloud.

## 6. Left open
- [ ] Version 17's rivers on Sequoia, Solaria and Metropoline (a new
      generator id each).
- [ ] Landlocked pools no river reaches (lakes, not rivers): counted, not
      changed.
