## Context

Trees are not entities or records of their own: the generator decides which
cells grow a tree (`flora::grows_tree` on the cell's roll), the GPU foliage
pass draws the baked tree for that cell, and a `tree` record (`TreeTaken`)
counts the logs taken. A cell whose record has given `axe_logs` is felled,
and `trees_taken` tells the draw to leave it out. Many systems read that
record directly (digging, fruit, wildfire, beavers, roads, showcase).

## Decisions

All below are recommendation taken (ask only with screenshots).

1. **A sapling replants the felled cell's own tree.** The species, size and
   look are the generator's roll on that cell, so the grown tree is drawn by
   the existing baked-tree scatter with no new draw path and no generation
   change. Planting a tree on open ground that never grew one would need a
   placed-tree draw (a list of extra trees in the planet uniform); that is a
   follow-up, not this change. So one `sapling` good serves every species:
   what grows is whatever the cell grew.
2. **The drop.** On the log that fells the tree, `SaplingSettings::drops`
   rolls on a hash of the cell key (never a random draw, so replays agree):
   `drop_chance` (0.6) of trees give `drop_count` (1). The saplings go in the
   same saved line as the log, and only if they all fit; a full pack still
   takes the log. Fire snags and beavers drop none.
3. **Planting** is the server's rule (`saplings::accept::plant`, called by
   `Server::plant_sapling`, reached through `WorldSave::decide_plant_sapling`
   as `decide_plant` is): the held slot holds a sapling, the cell's `tree`
   record is felled, no sapling grows there, the ground is grass, dry or
   jungle grass, dirt or soil, and air is over it. Refusals reuse the
   protocol's `Growing` and `NotTilled` (shown as "Plant it where a tree was
   cut down"). The record is `sapling` (schema 1) by cell key:
   `{layer, planted_s, grown}`.
4. **Growth** is a world change: once a second the app checks `sapling`
   records; one due (`grow_days`, 3 game days) is stored with the `tree`
   record reset to `TreeTaken { logs: 0 }` and itself marked `grown`, in one
   `WorldSave::store` under `Author::World { process: "sapling", .. }`.
   Every reader of the `tree` record then sees a standing tree with no code
   change. `grown` stops it repeating once the tree is felled again, and a
   grown sapling no longer blocks a new planting. A joined game does not run
   it; the host's records reach it.
5. **Stages** (`stages`, 3) are computed by `SaplingSettings::stage` for the
   draw. The young-tree models are baked files per stage (CLAUDE.md, models
   are baked); until they exist the planted cell shows bare ground while it
   grows. This is a stated limitation.

## Saves

New record kind only; `grown` has a serde default. No generator version
changes; old saves are untouched.

## Risks

- Multiplayer: a joined client cannot plant yet (no protocol request).
- Until the stage models land, a growing sapling is invisible.
