# Design: lod-handover

## 1. The order, as built before this change

A landing in `refresh_lod` swaps a set in only after its build has finished
and only once the previous landing's dissolve has ended (`hold_for`). The
render world draws the old set until the new version's GPU image exists and is
written (`upload_fine`: `gpu.filter(|g| g.version == fine.version)`), then
writes it into the idle half and starts the dissolve with the old half still
resident. The old records are overwritten only by the landing after next, which
waits for this dissolve. So "new before old is removed" already holds for the
partition; `a_set_landing_inside_a_dissolve_waits_for_it_to_end` and
`a_landing_dissolves_from_the_half_it_leaves` pin it. The gap is what the two
halves do not separate: the content of a cell both partitions draw alike.

## 2. Which cells are handed over

`drawn_differently(a, b)` on the two records of one key: the height and
direction, the level and degree word, the material word (`metadata[1]`), the
low half of `metadata[2]` and whether the high half (the column slot) is set,
the tree (`spare[0]`), `spare[2]` without the handover bits, the far river
(`spare[3]`), and the corners of the cell's own sides (their `w` is a
neighbour's wall height, which a reconcile rewrites). Not compared: the slot
number (renumbered every tier), the floors and the owners' floor lanes (baked
per replaced partition, read only by a coarser cell's walls), the key.

`handover(old, new, FINE_CAPACITY)` runs over the new set's finest level and
looks each key up in the old set (`finest_index_of`, cached). Only records the
GPU holds count.

## 3. Marking

`LodHandover { version, cells }` is made at the landing next to `PlanetFine`
and extracted. When `upload_fine` dissolves that version it flips
`planet.handover_bit` between bit 30 and bit 31 and writes each handed cell's
`spare[2] | bit` into the new half (from the set's own record) and the old
half (from the old record's word it carried). A version that lands in place
during the dissolve (an edit) re-marks the new half after its write. A landing
at once clears the bit (0, none).

Why two bits: a half is rewritten whole at every other landing, so the bit a
landing set in the half that is now the old one is the other bit and reads as
nothing. Nothing on the CPU ever writes these bits, so a delta or whole write
of a record clears them.

## 4. The visibility rule

```text
handed  = fading && lod_offsets.w != 0 && (cell.spare.z & lod_offsets.w) != 0
alike   = draws_now && draws_before && !handed && same_in_both(...)
column  = entry(id, handed ? PART_NEW : PART_BOTH)
```

Both twins read the same bit, so both answer "not alike": the new twin lists
NEW, the old twin OLD. The surface pass already draws an OLD instance from its
own record without a column and splits the pixels by the dissolve's mask. The
dissolve then ends on the clock like every other landing: no cell is drawn
dithered after `lod_fade_s`.

Left as it is: a cell LEAVING the tier loses its voxel faces at the landing
(the old tier's column buffers are overwritten); its cap dissolves. Keeping the
old tier's columns needs a second half of the column, light and material
buffers (about 2 x the tier's memory) and is a follow-up if the desktop
recording shows it.

## 5. Tests

- `drawn_differently`: a cell entering the tier and a neighbour's wall differ;
  a renumbered slot, another partition's floors, a handover bit, a side past
  the degree do not.
- `handover` on real fine sets laid round two anchors on foot: every cell it
  lists differs, every cell it does not list is the same, and cells that
  entered or left the column tier are among those listed.
- The upload marks both halves and alternates the bit (a pure function of the
  landing, tested).
- The shader text carries the rule (`the_handover_rule_is_in_the_visibility_pass`);
  the ignored GPU test gains a marked twin case (run where there is a GPU).

## 6. Not measured here

Frame time: the cloud session has no GPU. Task for the desktop: the perf
suite, old exe against new, and a walk recording of a cave mouth crossing the
tier's edge.

## What building it found

`a_step_on_foot_hands_over_the_tier_edge` (real fine sets, anchors 41 m apart,
2 m up): of 45,145 finest cells both sets lay, 1,829 are handed over, 1,789 of
them because they crossed the column tier's edge (gained or lost a column);
the other 40 are their neighbours, whose walls a reconcile rewrote. Before this
change those 1,829 cells (4%) switched in one frame at every walking landing;
now they dissolve. Making the list costs one pass over the finest records per
landing (logged at debug as `LOD_HANDOVER`).
