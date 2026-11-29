## Context

The water bucket is one good (`WATER_BUCKET`); a pour swaps it for `BUCKET`
and places a water source (`pbd_core::liquid::bucket`). Survival's sips use
one player-wide `bucket` record (`survival/places.rs`, `BucketSips::taken`):
none taken reads as full, the last sip swaps it for an empty bucket.
Fertiliser on F is the precedent for an F act on a growing crop: a pure
`Plot` rule (`fed_at`) and one `store_with_hands` line.

## Decisions

1. **Watering is an F act on a crop.** `Act::Water`, ranked just above
   `Fertilize`, offered when the selected slot holds a water bucket and
   `Plot::can_water` holds (a crop growing, not ripe, not watered in the
   last `water_days`). A sea bucket does not water.
2. **The bucket's fill is shared.** `BucketSips` gains `watered: u8`
   (serde default 0). The bucket is empty when
   `taken / sips + watered / bucket_waterings >= 1`, checked in integers.
   On empty, the record goes back to zero and the slot to `BUCKET`. A pour
   or a fill resets the record, so a bucket filled again reads full.
3. **Watered growth is derived, not ticked.** The plot stores `watered_s`.
   `Plot::grown_from_s(farm, now)` is the sowing time the stage is read from:
   `planted_s - (water_speed - 1) * clamp(now - watered_s, 0, window)`.
   Watering again folds the bonus earned into `planted_s` first, so growth
   never jumps back. Defaults: `water_speed: 2.0` (twice as fast),
   `water_days: 1.0`, `bucket_waterings: 10`. Watering is not required: a
   dry crop grows as it always did, so no field in a save slows down.
   Recommendation taken (ask only with screenshots).
4. **Mission.** A watering writes `Did(Pour, "water", 1)`; a poured block
   still does, so old progress stands.
5. **Sowing on F.** With a seed selected and the eye on bare tilled soil
   (no crop, air above), F offers `Act::Plant` "Plant {seed}" and sows
   through `farm::plant` (the server's `decide_plant`), as the right button
   does. The prompt is offered even where the climate does not suit, so the
   press says why.
6. **Plain refusals.** `farm.seeds_need_tilled` "Till the ground first",
   `farm.already_growing` "Something is growing here", `farm.wrong_climate`
   "Needs a {climates} climate" (as "Needs a stone pickaxe"; crop names are
   lower case), the climates the crop grows in
   joined by `farm.climate_or` ("cold or temperate"). F with a seed on
   anything not tilled says "Till the ground first".
7. **Durability.** Watering writes the plot record and the bucket record,
   each with the hands, on the durable path (`store_with_hands`), as
   fertilising does. A joined game does not water yet (no protocol request
   for it): the press says nothing there, logged; a `Request::Water` is a
   follow-up.

## Risks

- Two lines rather than one for a watering: a crash between them leaves a
  crop watered with the bucket not yet spent, in the player's favour.

## Superseded in part (2026-11-29)

The owner's survey answer G16 ("Crops need water to grow") replaces
decision 3's "Watering is not required" and its once-a-day limit: see
`crop-water`. Decisions 1, 2 and 4 to 7 stand; plots watered under this rule
keep their bonus up to the moment `crop-water` first meets the world.
