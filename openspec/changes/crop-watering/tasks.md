## 1. Core

- [x] 1.1 `Plot::watered_s` (serde default), `grown_from_s`, `can_water`, `watered_at`
- [x] 1.2 `FarmSettings::water_speed`, `water_days`, `bucket_waterings`, validated, in `farming.ron`
- [x] 1.3 Unit tests: watered growth, once a day, old plot line reads

## 2. App

- [x] 2.1 `BucketSips::watered`, shared emptiness with sips; pour and fill reset it
- [x] 2.2 `Act::Water` offer and F on a crop; mission `Pour water` counted
- [x] 2.3 `Act::Plant` offer and F sowing; plain refusals with the seed's climates
- [x] 2.4 Locale keys
- [x] 2.5 Unit tests: ten waterings empty a bucket; refusal words

## 3. Desktop playtest (for the desktop session's playtest)

- [ ] 3.1 Water a crop with F; check the prompt, the bucket emptying after ten, the mission step
- [ ] 3.2 Sow with F; check the prompt and each refusal note
- [ ] 3.4 Aim past a sprout at the grass: no "Check" prompt (the crop's pick shape now follows its stage, `farm::crop_shape`; heights 0.25/0.45/0.8/1.1 m from the stage sprites' tallest opaque row on the 1.1 m card; unit test `a_ray_to_the_grass_past_a_sprout_passes_over_it`)
- [ ] 3.5 Fell a tree with the pack shut, open it: the Log and Plant fiber counts show (root cause found 2026-12-06: text rebuilt while the pack was parked by `ui_park` was never attached in Bevy's layout; unparking now marks the screen's `Children` changed and `relay_counts` is removed, `starter-missions` "The CRAFT word never goes missing")
- [ ] 3.3 Joined game: `Request::Water` (follow-up)
