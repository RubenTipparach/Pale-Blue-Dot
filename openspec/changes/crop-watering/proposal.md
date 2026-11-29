## Why

Playtest, 2026-11-28 (owner): "pouring bucket on water mission: I should be
able to press F to pour water on crop, without dumping the whole bucket and
flooding the crops", "watering crops should take 1/10 of my bucket", and
"make planting make more sense".

Today the starter mission's "pour water" step is met only by pouring a whole
water source block out of the bucket, which floods the field it is meant to
water. Sowing is on the right button with no prompt, and its refusals do not
say what to do ("Seeds need tilled soil", "wheat does not grow in a cold
climate" names the wrong thing: the climate the seed needs).

## What Changes

- F on a sown crop with a water bucket in hand waters it: the prompt says
  "Water wheat", one tenth of the bucket is used, no water block is placed.
  Ten waterings empty the bucket (it becomes an empty bucket). Sips drunk
  (Survival) and waterings share the one bucket.
- A watered crop grows faster for a day (tunable in `farming.ron`), and may
  be watered again once that day is out. The plot records when it was
  watered, in a field old saves read as never watered.
- The starter mission's pour step counts a watering, and still counts a
  poured block.
- F with a seed in hand on bare tilled soil sows it, with the prompt
  "Plant wheat seed". The right button still sows as before.
- Sowing refusals say plainly what is wrong: "Till the ground first",
  "Something is growing here", "Needs a hot climate" (the climates the
  seed grows in, not the one it is in).

## Impact

- `pbd_core::farming`: `Plot::watered_s`, `Plot::grown_from_s`,
  `Plot::can_water`, `Plot::watered_at`, three tunables.
- `pbd-app`: `desktop/farm.rs` (offers, F), `survival/places.rs` (bucket
  fill shared with waterings), `desktop/digging.rs` (a pour resets the
  bucket's fill), `interact.rs` (two acts), locale keys.
- Saves: `watered_s` and the bucket record's `watered` are serde defaults;
  no old line changes meaning.
