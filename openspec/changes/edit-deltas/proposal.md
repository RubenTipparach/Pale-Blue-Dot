# Edit deltas

## Why

The owner, 2026-12-03, approved idea 4 of those taken from bevy_voxel_world:
edits sent as compact deltas. Today (`multiplayer` design 2 and 29) a region
whose digest does not match the server's is fetched again whole, however
little of it is wrong. A region a player has worked holds hundreds of edited
cells; the client usually lacks a handful.

## What changes

- The ledger remembers the cells of each region's last 256 changes.
- A client that agreed with the server at a sequence and then drifted asks
  `ResyncSince { region, since }`; the server answers `Delta { region,
  since, seq, bytes }`, only the cells changed after `since`, whole, in the
  snapshot's encoding; or a `Snapshot` when it no longer remembers that far
  back or the whole is smaller.
- A delta that does not mend the region is followed by a whole ask.
- Protocol 11, and 11 is also the oldest spoken (design 5).

## Impact

`pbd-core` (`net::ledger`, `net::digest`, `net::protocol`), `pbd-server`
(the answer), `pbd-app` (the client's ask and fold). No save change: the
journal of cells lives with the open world and starts empty on open.
