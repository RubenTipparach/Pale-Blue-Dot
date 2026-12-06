## Why

The owner, 2026-12-04: "there are rivers in the game that dont pour out to
sea, we wneed to make it touch the sea".

**Measured** (instrument `rivers::mouths::where_rivers_end`, design 2) on the
newest generator, version 16, the default world: of **280 river mouths, 146
reach the open sea and 134 (48%) end short**. Three other seeds read the
same: 92 of 197, 129 of 207 and 107 of 217 end short.

| Where a short river ends (version 16, default world) | Mouths |
| --- | ---: |
| In sea-level water shut in by land: a pool of a noise channel | 131 |
| Behind its own bank and levee, raised over the sea's shallows | 3 |
| In a hollow under the sea's level that is no channel | 0 (1 on another seed) |
| Stopped by a length cap, a dry bed, or water that never comes down | 0 |

The cause of nearly all of it is one rule. The drainage map calls every
lattice cell under the sea's level "the sea", and a river ends at the first
one it meets. Version 7's noise channels ("the sea's inlets") pull the ground
to 3 m under the sea along winding lines through land up to 40 m high, and
most of that water is cut off from the sea by land. A river that meets one
ends there, sometimes falling 40 m into it.

## What changes

- **Generator version 17, for new worlds: a river ends only at the open
  sea.** Sea-level water that does not join the open sea is a lake to the
  drainage: the river runs through it and on, down the lowest way out, to
  the sea, at the sea's level from the lake on. Its mouth is cut down to the
  sea's level, runs straight into the sea cell it ends at, and raises no
  bank or levee over ground that is under the sea where its water is at the
  sea's level.
- **Versions 8 to 16 keep their rivers cell for cell** (CLAUDE.md, "Saved
  games survive every change"). Every cause measured is in generated cells,
  so nothing here can be fixed for an old world without moving its ground:
  old worlds keep their short rivers. That is the known limit.
- **No drawing change.** Reading the code found no case where the cells
  join and only the drawn water stops short; the look in the game is the
  desktop's to check.
- Version 16's ground, top blocks and sea places are pinned before 17 lands.
- Version 17's climate is version 16's: the climate reads version 17 with
  version 11's rivers, since a mouth is not weather, so the settled state
  shipped for 16 ships for 17 unchanged.

- **Generator version 18, for new worlds (design 10; the owner, 2026-12-05:
  "it's a bug not a new feature"): a river comes down to the sea as rapids,**
  a layer a sample over its last four cells, with one fall only where the
  coast is a cliff (a cut over 8 m), and its mouth widens into an estuary.
  Version 17 keeps its staircases of pools. White water on fast flowing
  tops is drawing, for every world.

## Impact

- `pbd_core::rivers`: `RiverSettings::to_sea`, `RiverSettings::V17`; the
  drainage map's sea test; the mouth's ceiling, wander, bank and levee.
- `planet_gen`: `TENEBRIS_V17`, `for_version(17)`; `GENERATOR_VERSION` 17.
- `assets/climate/settled-g17-*`: copies of version 16's.
- The river cache's file name changes for every version (its digest reads
  the settings' fields), so each world's cache is remade once. It is derived
  state.
- The other planets (Sequoia, Solaria, Metropoline) are built on version
  16's rivers by name and keep them; giving them version 17's rivers is a
  new generator id each, left as a task.
- Frame cost not measured (a cloud session). The map takes 3.1 s to make
  the first time against 0.7 s (design 6), then is read from its cache.
