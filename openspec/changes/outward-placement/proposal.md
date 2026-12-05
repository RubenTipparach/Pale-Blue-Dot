# Place on the far side (Shift + right click)

## Why

The owner, 2026-12-05, standing on a dirt pillar above a shipyard and
looking down at its top face: they want to build outward from the edge.
"we had a technique to build outward in tenebris C ... it let you raycast
to the opposite face side and build outward", and then "you would hold
shift + click to build on this opposite side".

Today a placed block goes only where the eye ray WAS before it met the
block (`pbd_core::aim::march`): from on top of a pillar every aim at the
pillar lands a block on its top. To bridge out sideways the player has to
climb down, or dig and look under the lip.

## What changes

- Holding Shift while placing a block (right click) puts the block on the
  far side of the aimed block: the ray is continued through the block it
  hit, and the block goes into the cell it leaves by (one of the six or
  five sides, or the bottom), if that cell is empty.
- While Shift is held with a block in hand, the far cell shows a faint
  ghost prism, so the player sees where the block will go before clicking.
- Without Shift nothing changes. Seeds, saplings, propagules and buckets
  keep their own targets with or without Shift.
- One rule in `pbd_core::aim` (`beyond`), read by the one placement path
  (`digging::dig_and_place`), so the player and the bot (which presses the
  same keys) share it.

## What the reference actually did

Recorded so the owner's memory and the sources are not confused:
`.reference/tenebris/` (pinned in `docs/source-migration.md`) has no
Shift-place or opposite-face rule in any of its three games.

- Tenebris C, `tenebris-c/src/client/interact.c:140-192`: a 0.25 m fixed
  step march; the place target is the last non-solid sample before the
  first solid one (`block_place_tile = prev_valid ? prev_tile : tile`).
  `tenebris-c/src/client/input.c:61-62`: Shift is sprint only.
- tenebris-rs, `crates/tenebris-client/src/interact.rs:305-347`: the same
  march, ported line for line; `input.rs:288`: Shift is `Action::Sprint`.
- Tenebris JS, `src/player/PlanetBlockInteraction.ts:1648-1652`: places
  at `prevTileIndex, prevDepth`, "the previous air block position ...
  (supports horizontal placement)"; Shift+click is a furnace-UI transfer
  only (`FurnaceUI.ts:318`).

So the reference's "outward" building is the previous-air-cell rule this
game already has (aim at a block's side to place beside it). The far-side
Shift placement is new here, designed from the owner's description; the
march it continues is the reference's.
