# Tasks

- [x] 1.1 Ledger: the cells of each region's last 256 changes, `cells_since`, `catch_up`, `patch`.
- [x] 1.2 Digest: `Regions::encode_cells`, a subset in the snapshot's encoding.
- [x] 1.3 Protocol 11: `ToServer::ResyncSince`, `ToClient::Delta`, round-trip tests.
- [x] 1.4 Server answers `ResyncSince` with a delta or the whole.
- [x] 1.5 Client: the agreed sequence per region, the ask, `take_delta`, a whole ask after a failed delta.
- [x] 1.6 The byte measurement (design 4), a test.
- [ ] 2.1 For the desktop session's playtest: a Mac host and the laptop joining, a region made to drift, caught up by a delta (`multiplayer` design 20).
