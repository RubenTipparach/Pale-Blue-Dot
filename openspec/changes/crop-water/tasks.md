# Tasks: crop-water

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). The rule
is the owner's answer to survey G16. Build in this order.

## 0. The write-up
- [x] 0.1 Proposal, design, tasks and the `player/farming` delta;
      `openspec validate --all` passes.
- [x] 0.2 The owner's answer (G16) and approval recorded.

## 1. Core (`pbd-core`)
- [x] 1.1 `FarmSettings::water` (decision 8) in `farming.ron`, validated:
      curve ascending 0 to 1, rate 0 at 0, every number positive and
      finite; a test that loads it and refuses a bad curve.
- [x] 1.2 `Plot` gains `moisture`, `moisture_s`, `grown_s`, `withered`
      (serde defaults); a test that an old plot line reads unchanged and a
      new one round-trips.
- [x] 1.3 `farming::water`: `moisture_at` (drying with the climate's scale,
      the irrigation floor), `rate` (the curve), `grown_at` (the closed
      form), `withers_at`, `add_water`, `set_irrigated`. Tests: a dry crop
      does not grow; the optimum band grows at 1.5; waterlogged at 0.4; the
      closed form equals an hour-by-hour step over a season of mixed
      sources, within 1 s of growth.
- [x] 1.4 The countdown and the wither: 24 game hours from dry; water in
      time keeps the growth; water after finds it withered; the use key
      clears a withered crop for one seed. Tests for each.
- [x] 1.5 The `crop_water { since_s }` record and the old-plot read
      (decision 7). Tests: a plot sown 10 game days before `since_s` is at
      the same stage on load as under the old rule, and does not wither
      before `since_s` plus the drying time plus 24 hours.
- [x] 1.6 Fertiliser under the new rule: a third of the growth left into
      `grown_s`, one produce; test.
- [x] 1.7 Salt water waters nothing; test.

## 2. Server and the world process
- [x] 2.1 The `crop-water` world process, hourly over loaded plots: rain on
      open cells, irrigation starting and stopping, withers found; one
      journal line a step, authored `@wcropwater`; drying never written.
- [x] 2.2 `Request::Water { cell }` for a joined game through the same
      `add_water` (was `crop-watering` 3.3); an app test that a client's F
      and the host's F give the same plot record.
- [x] 2.3 F with a water bucket: the once-a-day limit removed; a tenth of
      the bucket as now.

## 3. In the game (`pbd-app`)
- [x] 3.1 The look-at line: "Needs water", "{hours}h left", "Withered
      {crop}", "Salt water"; locale keys (design 9).
- [ ] 3.2 The soil's four bands: two 32 px tilled-soil textures (damp,
      soaked) by a committed script in `tools/art/` with their manifest
      rows; the band chosen per cell from the derived moisture. The band
      rule is built and tested (`water::Band`); the textures and drawing
      the tilled cell by its band (a per-cell term in the terrain's
      material) are not, and are the next step.
- [ ] 3.3 The withered stage: a baked card per crop, in the ground's
      palette, lit by the field; it fades in like every stage. Built
      (`tools/art/withered_crops.py`, drawn as stage 4 by `farm::show`
      with every stage's fade); its look in the world is for the desktop
      session's playtest.
- [x] 3.4 The field guide's Plants tab: the two water lines per crop.
- [x] 3.5 `tools/wiki/farm_water.py` writes `docs/wiki/farming/water.md`
      from `farming.ron`; a test that the page matches the file.
- [x] 3.6 The starter missions' farming help line gains "Water it".

## Built (2026-11-29, a cloud session: implemented and unit tested)

- Core: `crates/pbd-core/src/farming/water.rs` (the rule) and its tests
  (`farming/water/tests.rs`, 14); `Plot`'s new fields and readings in
  `farming.rs`; `accept::water`, and `accept::harvest` clearing a withered
  crop for its seed.
- Server: `Server::water` and `Request::Water` (protocol 3, which a
  version-2 game is refused for, since it would grow crops without water);
  `Server::open_crop_water`, called by the dedicated server on start;
  test `a_guest_and_the_host_water_by_one_rule`.
- App: `farm::step_water` (the world process), `WorldSave::open_crop_water`,
  `step_crop_water` and `decide_water`; the look-at line through
  `Offer::with_detail`; `Act::Clear` for a withered crop; the guide's two
  water facts; tests `a_save_from_before_crop_water_opens_with_its_crops_alive_and_watered`
  and `the_crop_water_step_rains_on_loaded_plots_as_the_world`.

Where the build differs from the design, recommendation taken (ask only
with screenshots):
- **Irrigation is stored on the plot** (`irrigated`, a serde default): the
  design lists `moisture`, `moisture_s`, `grown_s` and `withered`, but a far
  field's moisture cannot be derived without knowing it is held at the
  floor. `Plot::irrigated_by(source)` is the hook the noria flume and the
  aqueduct outlet call (`early-automation`); nothing calls it until they are
  built, and a salt source changes nothing.
- **A plot sown under the rule writes no moisture**: one with none of its
  own sown at or after the `crop_water` time reads as `sown_moisture` at
  its sowing; it is folded into the new fields at its first water write.
  So a sowing's line is the same bytes as before.
- **A ripe crop does not wither** and shows no countdown: it has stopped
  growing and waits to be harvested.
- **The world process writes one line a changed plot**
  (`@wcropwater:plot/<cell>`), since a world author names one record; one
  step's lines are written together. A long jump of the clock gets one
  step's rain, since the sky keeps no history.
- **The withered card is the crop's growing card mapped onto a dry ramp**
  (`tools/art/withered_crops.py`, `<code>_4.png`): the same silhouette, a
  baked file per crop, in the tilled soil's and the dry grass's palette.
- **The guide's lines** are two facts in the Plants tab's table: "Water" -
  "Best at 55 to 75%" and "Dry" - "Withers in 24 hours" (read from
  `dry_hours`, so the text follows the file).
- **The bucket record is the player's**: `bucket` id is the player number,
  so the host's is 0 as before and each guest has their own.
- The look-at line shows "Needs water  20h left" after the crop's name;
  F on a dry crop says the same; on a crop that will dry before it ripens,
  "{crop} is growing" stands for "ripe in" (which would not come true).

## 4. Proof
- [ ] 4.1 An old save opened under the build: every crop at its stage,
      none withered, for the desktop session's playtest.
- [ ] 4.2 Screenshots of the four soil bands and a withered crop, day and
      night, for the desktop session's playtest.

## 5. The bucket in hand on F (design 11)
- [x] 5.1 Any bucket on a crop that takes water offers "Water {crop}": the
      waterings left, "The bucket is empty", or "Salt water" as its detail.
- [x] 5.2 App test: F with a full bucket waters one plot and leaves water in
      the bucket; ten waterings empty it; an empty bucket refuses plainly.
- [x] 5.3 Stills: the prompt with a full bucket, after watering, the empty
      bucket (for the desktop session's playtest if not taken here).
      Taken on the Mac with the `PBD_WATER_SHOT` capture instrument
      (`desktop/water_shot.rs`): `docs/screenshots/bucket-and-torch/`
      `water-full.jpg` ("Water wheat 10 of 10 left"), `water-after.jpg`
      ("9 of 10 left", "Watered wheat"), `water-empty.jpg` ("Water wheat
      The bucket is empty"). Tests: `f_with_a_bucket_waters_a_crop_a_tenth_at_a_time`,
      `a_bucket_says_the_waterings_it_holds`.
- [x] 5.4 A held bucket: a baked glTF (design 12 replaces the mockup step:
      the owner asked for it directly).

## 6. A bucket in hand, and a watering can (design 12)
- [x] 6.1 `tools/art/vessel_models.py` bakes `held_vessels.glb` (bucket
      empty, water, sea; can empty, full); `tools/art/vessel_art.py` draws
      the `sea_water` texture with its manifest row; the two can icons are
      `tools/gen_item_icons.py`'s, beside the bucket's.
- [x] 6.2 Core: `watering-can` and `full-watering-can` appended;
      `farming::water::Vessel` (goods, record, waterings, fill: a can at
      the sea refused); `can_waterings`; `accept::water` takes a full can;
      `well::draw` fills an empty can.
- [x] 6.3 Server: `water` and `draw_water` read the vessel's own record.
- [x] 6.4 Client: F's offer and watering with a can, "The can is empty";
      the right button fills an empty can at fresh water, refuses the sea
      with "Salt water", and pours nothing from a full can; the well fills
      a can.
- [x] 6.5 `held::vessel`: the bucket and the can drawn in hand by fill,
      held as a light (left beside a tool), lit by the field.
- [x] 6.6 Tests: the can waters and its waterings count; it never places
      water; it refuses salt water; a well fills it; the held view shows
      the selected vessel's variant; the recipe opens with the mission;
      the goods and the record read back from a save.
- [x] 6.7 Stills: the held bucket empty and full by day and in shade, the
      can held, watering with it, its icon in the hotbar, the recipe and
      the mission step; a contact sheet in `docs/screenshots/`.
      Taken on the Mac (Apple GPU, `--profile fast`) with the
      `PBD_WATER_SHOT` instrument (`sea`, `can`, `fullcan` added) and
      `--craft bench-can`: `docs/screenshots/watering-can/`
      (`contact-sheet.jpg` and each still). "In shade" is 21:00, the
      field's light at the eye laid over the bucket as on the ground. The
      recipe is shown locked, a new world's state; the mission card names
      its unlock. Tests: `a_watering_can_waters_never_pours_and_refuses_the_sea`,
      `a_finished_well_fills_an_empty_bucket_again_and_again` (the can),
      `the_watering_can_follows_the_bucket`,
      `f_with_a_watering_can_waters_a_crop_and_never_spills`,
      `every_vessel_has_a_baked_look`, `the_selected_vessel_is_shown_in_hand`.
- [ ] 6.8 Play it: fill the can at a river and at a well, water a field,
      try the sea; for the desktop session's playtest.
