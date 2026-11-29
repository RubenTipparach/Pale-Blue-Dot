## 1. Rule and data
- [x] 1.1 `pbd_core::saplings`: settings, `Sapling` record, `drops`, `stage`, `accept::plant`
- [x] 1.2 `sapling` good row and `Good::SAPLING`; value row; locale keys
- [x] 1.3 `assets/config/saplings.ron` and `SaplingConfig`
- [x] 1.4 Icon `assets/items/goods/sapling.png` by `tools/art/sapling_icon.py`, PROVENANCE row

## 2. Server and save
- [x] 2.1 `Server::plant_sapling`
- [x] 2.2 `WorldSave::decide_plant_sapling`, `WorldSave::grow_saplings`

## 3. Play
- [x] 3.1 The felling log drops saplings (`digging::take_log`)
- [x] 3.2 Right button with a sapling plants it (`digging::plant_sapling`)
- [x] 3.3 Growth system (`trees_taken::grow_saplings`)
- [x] 3.6 F with a sapling held offers "Plant Sapling" on a felled tree's ground (asked of the same `saplings::accept::plant` rule, without planting) and plants it; elsewhere it says "Plant it where a tree was cut down" (playtest 2026-11-28, `64-sapling-F-where-tree-stood-no-prompt.png`)
- [ ] 3.4 A protocol request so a joined client can plant
- [ ] 3.5 Baked young-tree models per stage, drawn on growing `sapling` records

## 4. Tests
- [x] 4.1 Core: drop share, stages, planting rule, record and config read back
- [x] 4.2 Save: planting through the server, growth, reload

## 5. Desktop playtest (for the desktop session's playtest)
- [ ] 5.1 Fell trees, get saplings, plant one on a stump, skip 3 days, the tree stands and fells again
- [ ] 5.2 F with a sapling on a stump: the prompt shows and it plants; on other ground the refusal shows
