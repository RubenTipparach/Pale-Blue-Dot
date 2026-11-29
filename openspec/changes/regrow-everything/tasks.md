## 1. Rules

- [x] 1.1 `pbd_core::regrow`: roster, `RegrowSettings` (`regrow.ron`),
      `Planted` record, `accept::plant`, `felled_drop`, `dug_grass`
- [x] 1.2 Goods rows and locale names for the ten propagules
- [x] 1.3 `Server::plant_propagule` and `WorldSave::decide_plant_propagule`

## 2. Play

- [x] 2.1 Felling drops the species' sapling; dug grass gives grass seed or
      a fern frond
- [x] 2.2 The right button plants a propagule, with plain refusals
- [x] 2.3 A grown planted tree is chopped for logs and drops its sapling

## 3. Look

- [x] 3.1 `regrow_view`: trees from the tree kit scaled by stage, ferns and
      grass as sprite clumps, lit as the terrain, faded
- [x] 3.2 Icons and sprites by `tools/art/regrow_icons.py`
- [x] 3.3 The guide's Plants tab and the map overlay list the new plants

## 4. Proof

- [x] 4.1 Unit tests: roster, gate, growth, drops, record and config
- [x] 4.2 App test: plant, grow, save round-trip, old-save sapling still
      plants
- [ ] 4.3 Playtest (for the desktop session's playtest): fell a palm and
      replant it on a beach; a cactus cutting on desert sand; a fern frond in
      a forest; grass seed on a dug patch; watch them grow and fell a grown
      planted tree; screenshots of each stage in `docs/screenshots/`
