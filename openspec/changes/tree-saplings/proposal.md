## Why

The owner (2026-11-28): "trees should drop saplings so the player can grow
more trees". Today a felled tree is gone for good: its `tree` record says
all its logs are taken and the tree draw leaves it out forever. Wood is the
first loop's base material, so a cleared wood is a dead end.

## What Changes

- Felling a tree (the last log, by axe or hand) MAY drop saplings: the
  share and count are tunables in `assets/config/saplings.ron`.
- A new good, `sapling` (appended to the goods table, 16 px icon drawn by
  `tools/art/sapling_icon.py`, locale keys).
- The right button with a sapling in hand on the ground of a felled tree
  (grass, dirt or soil with air over it) plants it, decided by the server's
  rule like a crop's sowing (`decide_plant_sapling`), saved as a `sapling`
  record with the slots in one line.
- After `grow_days` game days the world's `sapling` process stands the
  cell's tree again (its `tree` record back to no logs) and marks the
  sapling grown, in one durable store. The tree can be felled again.

## Capabilities

### New Capabilities
- `player/saplings`: dropping, planting and regrowing trees.

## Impact

- `pbd-core`: `saplings.rs` (rule, record, settings), `goods.rs` (row).
- `pbd-server`: `Server::plant_sapling`.
- `pbd-app`: `saves` (`decide_plant_sapling`, `grow_saplings`),
  `desktop/digging.rs` (drop on the last log, right-click planting),
  `trees_taken.rs` (growth system), `config.rs` (`SaplingConfig`).
- Saves: a new record kind only. Old saves hold none and read as before;
  no generator change.
