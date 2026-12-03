# Tasks

- [x] 1. Find where the CPU builds voxel content per LOD tier (proposal)
- [x] 2. `Worms::may_reach`; `build_with` builds an unreachable column solid,
      edits on top; `PBD_NO_FILL_HINTS` switches it off
- [x] 3. Test: the tier's columns, records and light are identical with the
      hint on and off, at sample anchors, with edits, at the far side and other biomes
- [x] 4. Measure (instrument test, CPU): 18% of columns uniform over 11 anchors, build time unchanged within noise (design 3)
- [ ] 6. Follow-up, measured first: skip the light bake for uniform columns with uniform neighbours
- [ ] 5. For the desktop session: the landing build time on a flight
      (`fine set N landed after`), old exe against new; frame cost not measured here
