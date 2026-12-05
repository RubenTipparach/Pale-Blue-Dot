## 1. Draw

- [x] 1.1 `Material::modelled`; `drawn_runs` and `pack_materials` skip it; the test
- [x] 1.2 `station_chest()` and `workbench()` models
- [x] 1.3 `farm::show` stands the models at the cell's floor; the old dressing goes

## 2. Checks

- [ ] 2.1 Close-up captures, day and night, before and after (day stills in `docs/screenshots/station-models/`; a front-on chest still and the night ones still owed)
- [ ] 2.2 Shown to the owner

## 3. Walked through, and placed beside (owner, 2026-12-05)

- [x] 3.1 `Material::passes_player` / `stops_player`; `Column::player_contact`; `PlanetContact::stand_player` for the walker only (design 6); tests: the column's contacts, the walker through a row of workbenches and of chests, stone still climbed
- [x] 3.2 Placing past a station: re-march to the ground, else the free cell beside nearest the aim (`aim::beside`), "No room here"; the body refusal's note "You're in the way"; a station placed where the player stands is not refused or lifted (design 7); test of `beside`
- [x] 3.3 Measured before and after in the game (`bench-place-check`, design 7)
- [ ] 3.4 Played by the owner
