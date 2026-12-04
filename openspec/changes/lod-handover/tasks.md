# Tasks

## 1. Finding

- [x] 1.1 Read `detail-fade`, `dissolve-coverage`, `two-set-dissolve` and the
      landing code; the "third to a half" figure predates `two-set-dissolve`
      (proposal, "What was found")
- [x] 1.2 What still switches: the column tier's reconcile (design 1, 2)

## 2. Build

- [x] 2.1 `planet_handover.rs`: `drawn_differently`, `handover`, `LodHandover`
- [x] 2.2 The landing computes it; the upload marks both halves, alternating bits
- [x] 2.3 The visibility rule: a marked twin is not alike; its column listed NEW

## 3. Tests

- [x] 3.1 Unit tests of the rule and the bits
- [x] 3.2 Real fine sets: the handover lists exactly the cells that differ
- [x] 3.3 The shader carries the rule
- [ ] 3.4 GPU: the marked-twin case of `actual_gpu_cross_fade_draws_each_partition_from_its_own_set` (ignored here; run on a GPU, for the desktop session)

## 4. For the desktop session

- [ ] 4.1 Perf suite, old exe against new (frame cost not measured in the cloud)
- [ ] 4.2 A walk recording past a cave mouth at the tier's edge; judge whether
      the leaving cells' voxel faces (design 4) need the old tier kept
