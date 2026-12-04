# Proposal: the column tier hands over at a landing, never cuts

## Why

Priority 1 in `CLAUDE.md` is "No pop-in", and "A fade is a moment in time,
never a place". The owner (2026-12-03) approved idea 2 from
`bevy_voxel_world`: when a chunk's detail changes, the new detail is built and
published before the old is removed, so no hole and no snap ever shows.

## What was found

The priority's figure, "in flight a third to a half of the detail landings
skip their fade and pop", is the count of `detail-fade` section 3
(2026-09-25): 15 of 31 landings on cloud-hop. It is stale. Two later changes
removed every cause it measured:

- `detail-fade` section 4 and `dissolve-coverage` faded every landing, drawing
  only the short ring whole;
- `two-set-dissolve` keeps the old set's records in their own half of the fine
  regions until its dissolve ends, so the old partition is drawn whole from
  its own records. On its runs every landing dissolves (far-side 19 of 19,
  scenic 31 of 31, walk 29 of 29), and a set that finishes inside a dissolve
  waits for it (`LOD_FADE held`) rather than cutting it short. The new set is
  not drawn until its image is uploaded (`upload_fine` waits on the version's
  image). This is already bevy_voxel_world's order for the partition.

What still switches in one frame at a landing, read off the code:

1. **The column tier** (`two-set-dissolve` task 5.1, left open there). The tier
   is rebuilt round each anchor. A finest cell entering or leaving it has its
   record reconciled from its column in one set and not the other
   (`column::reconcile_surface`: the cap's height and material, its
   neighbours' wall heights, its flood and sheet bits, and through them its
   tree). Both partitions draw such a cell ALIKE (the partition tests read
   only positions, which are the same floats in every set), so the visibility
   pass lists it once, from the new set, and it snaps: a cave mouth, a dug pit
   or a placed block 50 to 90 m ahead of a walker appears or flattens in one
   frame, and its voxel faces (listed for the new partition only, unmarked)
   appear at once. `two-set-dissolve` saw it in its own test: one tree in a
   step on foot of 12,264.
2. Startup and a generator switch land at once, by design: the first is
   behind the loading screen, the second has another planet in its other
   half. Not changed.

## What changes

At each landing the main world compares the finest records of the old and
the new set cell by cell (by exact key) and lists the cells whose drawn record
differs (`planet_handover::handover`). The render world marks those records in
both halves with the landing's handover bit (one of two in `spare[2]`,
alternating landing by landing, named by `lod_offsets.w`). The visibility pass
treats a marked cell as drawn differently by the two partitions: it is listed
once from each set, NEW and OLD, and its column faces are listed NEW. So a
cell entering the tier dissolves from its old heightfield cap to its column,
and one leaving dissolves from its old reconciled cap to the plain
heightfield, over `lod_fade_s` from the landing, and then the dissolve is over.

## Impact

- `planet_handover.rs` (new), `planet_lod.rs` (the landing computes it),
  `planet.rs` (upload marks it, the uniform names the bit),
  `planet_visibility.wgsl` (the rule).
- No generator, record layout or save change. The bits ride spare bits of a
  record word that no flag reaches.
- Cost: one pass over the new set's finest records per landing (65,536 at
  most, a hash lookup each) on the main thread, and a 4-byte write per handed
  cell per half. Frame cost on the GPU was not measured (cloud session, no
  GPU); the dissolve draws a handed cell twice for `lod_fade_s`, as it does
  any cell the partitions draw differently.
