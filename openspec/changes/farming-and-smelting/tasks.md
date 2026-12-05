## 1. Foundations in the core

- [x] 1.1 `goods.rs`: the append-only goods table with short codes, stack
      limits and icon paths; `Item::Good`; names. Tests: codes are unique
      words, look-up by code round-trips.
- [x] 1.2 `terrain.rs`: `Material::Tilled` and `Material::Forge`; `dig.rs`
      classes them; `inventory.rs` names them.
- [x] 1.3 `farming.rs`: the crop roster, climates, `stage`, tillable tops,
      the seed a tilled cell turns up, the plot record body, settings
      (`farming.ron`). Tests: stages from time, climate refusal, the seed is
      the same for a cell, settings file agrees with defaults.
- [x] 1.4 `station.rs`: the station table, recipes (`recipes.ron`), jobs
      derived from world time, queue and collect on `Slots`. Tests: two jobs
      run in turn, a refused queue takes nothing, a collect that does not fit
      waits, the shipped recipes validate.
- [x] 1.5 The ore rule: coal seams by hash, placed ore stays ore. Test.

## 2. Saves

- [x] 2.1 Material codes 18 and 19, the `g` slot prefix, the `with` line and
      its replay. Tests: round trips; a line from before goods still reads;
      an unknown good costs only its line.
- [x] 2.2 An old save opens unchanged and is dealt kit v3 once (test).

## 3. Drawing the ground

- [x] 3.1 Render codes 14 (tilled, fields sheet) and 15 (forge, mountains
      sheet) in `render_code` and `planet_surface.wgsl`; the tile-name test
      covers them; slot icons for both blocks.

## 4. Play

- [x] 4.1 `E` tills with the shovel (seed drop), harvests a ripe crop, says
      what an unripe one is, opens a forge.
- [x] 4.2 Right button with a seed plants; placing over a crop is refused;
      digging under one uproots it; a busy forge is not broken.
- [x] 4.3 Ore and tilled soil drop by the rules (coal, dirt).
- [x] 4.4 Crops drawn: crossed sprites, field-lit, faded.
- [x] 4.5 The forge's chimney and flame.
- [x] 4.6 The forge panel (`Screen::Forge`) in the kit.
- [x] 4.7 Item icons for the goods, copied from the mockups with provenance.
- [x] 4.8 Bindings table names the use key's new verbs.

## 4b. Seeds in the wild (decision 14) and events (decision 15)

- [x] 4b.1 Dug grass turns up a seed into the slots; wild plants derived,
      drawn and picked (`wild` record). Tests in `farming`.
- [x] 4b.2 `Gained` and `Planted` messages.

## 5. Proof

- [x] 5.1 A capture instrument (`--farm`, `--forge`) that tills, plants at
      staggered times and places a forge with a job, for headless shots.
- [x] 5.2 Shots in `docs/screenshots/farming/` and
      `docs/screenshots/basic-smelting/` with a README of commands; no
      `LATE_PIPELINE` in the log.
- [ ] 5.3 Video for the owner's batch (deferred with the others).

## 6. Crops in the world's style (decision 16)

- [x] 6.1 `world_art.py`: no sparkles, and each ramp's lightest tone folded
      to the one below; copied to `assets/items/crops/`.
- [x] 6.2 Before-and-after shots of a ripe wild kale in rain and in sun, in
      `docs/screenshots/farming/`.


## Playtest notes (owner's playtest, 2026-11-22; `docs/plans/2026-11-22-playtest-todo.md` 17)

- [ ] No wild plant in a tree's cell (`farm::wild_at` and the wild plants drawn): coded; built, seen.

## Sand does not till (owner, 2026-12-05: "till sand is not a thing lol")

- [x] `farming::tillable` drops sand and desert sand; the plant map keeps them as wild-crop ground (`plant_ground`); F with the shovel on untillable ground says "Can't till this"; test `grass_and_earth_till_and_stone_does_not`.
- [ ] Seen in the game: for the desktop session's playtest.
