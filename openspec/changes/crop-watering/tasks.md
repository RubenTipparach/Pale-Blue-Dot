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
- [ ] 3.3 Joined game: `Request::Water` (follow-up)
