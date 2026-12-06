# Tasks

## 1. Measure
- [x] The instrument `rivers::mouths::where_rivers_end`: version 16, the
      default world and three seeds (design 3).

## 2. Pin version 16
- [x] `planet_gen::tests::version_16_keeps_its_ground`, before 17 lands
      (heights, top blocks, sea places, and the land digest on 200,000
      directions, taken in the Linux container). Taken with version 17's
      code in the tree; that version 16's path did not move is held by
      version 11's land digest (the same river settings, pinned on
      2026-11-18) and by `version_16_still_has_its_short_rivers`.

## 3. Version 17
- [x] `RiverSettings::to_sea`, `V17`; `TENEBRIS_V17`; `for_version(17)`;
      `GENERATOR_VERSION` 17.
- [x] The drainage map ends rivers only at the open sea (design 5.1).
- [x] At the sea's level from a lake on (the map's levels), and at the
      mouth (its last two ceilings) (5.2).
- [x] The mouth reach's wander eases out (5.3).
- [x] No ground raised where it is under the sea and the river is at the
      sea's level; a fall's foot keeps a levee a layer over its water; the
      levee elsewhere over the reach's own water (5.4).
- [x] `climate_ground` reads version 11's rivers; `settled-g17-*` shipped
      as copies of 16's.
- [x] The map's build time: 3.1 s against 0.7 s the first time, 0.25 s
      against 0.19 s on a launch (design 6).

## 4. Tests
- [x] `version_17_s_rivers_all_reach_the_sea` (212, 169, 146 and 183
      mouths on the four worlds, none short).
- [x] `version_17_is_version_16_off_its_rivers`.
- [x] `version_17_s_mouths_meet_the_sea_at_its_level`.
- [x] `version_16_still_has_its_short_rivers` (146 of 280 reach the sea).
- [x] `version_17_s_rivers_never_rise_downstream`.
- [x] `version_17_s_map_is_the_same_on_one_thread`.
- [x] `a_course_runs_from_its_source_to_the_sea`: the owner's river at
      20.885 -6.393 is 1.6 km and ends in a pool on 16; on 17 it runs 2.2 km
      to the sea.
- [x] Versions 4 to 16's digests unchanged.
- [x] The app's tests that pick places off the default world's rivers
      (`river_tier_tests::falls`, `landing_replay`, `river_walk`) moved
      with them (design 8).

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
- [ ] A swamp on a plateau beside a river that runs in a sea-level canyon
      spills its pools down the canyon wall (found by
      `a_freshly_built_tier_s_rivers_are_what_the_rule_keeps` at the
      default world's river cell 132069; on version 16 too). The swamp
      reads the river's lattice level, 30 m, where its water is at the
      sea's. Not this change's.

## 7. Where a river meets the sea (design 9, the owner 2026-12-05)
- [x] The instruments: `a_mouth_s_profile`, `some_mouths`,
      `river_tier_tests::a_mouth_s_water` (design 9.1).
- [x] Measured at the owner's mouth (`--at 13.620 8.303`) and two others
      (design 9.2).
- [x] (a1) On the sea's layer, a top's corner touching an open sea top is
      drawn at the sea's level; no side face of no height; corners a fall
      touches left as they are (`water_flow::drawn_corner`,
      `open_sea_top`).
- [x] (a1) Test `water_flow::tests::a_river_s_spill_over_the_sea_comes_down_to_it_at_the_seam`
      (fails without the change: the seam's corners at 0.69 of a layer).
- [x] (a1) Measured after (design 9.5).
- [x] Before-and-after stills at the owner's mouth (four views) and two
      others, `docs/screenshots/rivers-reach-the-sea/*-before-after.jpg`
      (the Mac, GPU).
- [ ] For the desktop session's playtest: the owner's mouth walked, the
      spill's tip and the bay.
- [x] (b) The mockup: M31 version 3's Mouth tab (design 9.4), today's
      four pools beside one fall and rapids, foam and fresh water, white
      water and the estuary bed; published, on the tracker.
- [ ] (b) The owner's approval of the Mouth tab; the game waits on it.
- [ ] (a2) Foam where a river runs into the sea: in the Mouth tab; built
      only on its approval.
- [ ] (a3) An estuary bed (version 18): planned, waits on the desktop's
      screenshots after (a1).

## 8. The fix (design 10, the owner 2026-12-05: "it's a bug not a new feature")
- [x] Measured: the steps in every river's last four cells, today and
      eased (`the_last_cells_steps`, design 10).
- [x] Pin version 17 (`version_17_keeps_its_ground`: top and place
      digests; the land digest on the Mac, the Linux container's owed).
- [x] Version 18: `rapids_cells`, `rapids_gorge_m`, `rapids_run_m`, `estuary`; `V18`,
      `TENEBRIS_V18`, `for_version(18)`, `GENERATOR_VERSION` 18;
      `settled-g18-*` copies of 17's (10.1, 10.2, 10.5).
- [x] White water on fast tops, every world (10.3), `water.ron` `rapids`.
- [x] Tests (10.6).
- [x] Stills: the owner's mouth and two others, version 17 against 18,
      from the shore and from above (`mouth-*-g17-g18.jpg`, the Mac, GPU).
- [x] Frame cost at a river mouth (the Mac, `fast`, 17 against 18: the same).
- [ ] For the desktop session: `tools/perf_suite.py` on the release build.
- [ ] Version 17's land digest from the Linux container.
- [ ] For the desktop session's playtest: a new world's mouths walked.
