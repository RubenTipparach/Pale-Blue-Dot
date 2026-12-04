# Edit deltas: design

Owner, 2026-12-03, approving idea 4 from bevy_voxel_world (edits sent as
compact deltas). The rest is a recommendation taken (ask only with
screenshots).

## 1. Today

`multiplayer` design 2 and 29: the server sends each region's sequence and
FNV-1a digest every 2 s (`Server::tick`, `ToClient::Digest`). A client that
has reached that sequence and digests differently queues the region
(`WorldSave::hear_digest`) and asks `ToServer::Resync`; the server answers
`ToClient::Snapshot`, the region's canonical bytes (`net::digest::encode`:
5 bytes of header, then per edited cell its place, its layer count and 3
bytes a layer), and the client replaces the region whole
(`WorldSave::take_snapshot`).

## 2. What the server remembers

`Ledger` keeps, per region, the cell of each of its last
`JOURNAL_PER_REGION` (256) changes, oldest first. That is 1 KiB a busy region
at most, lives only while the world is open, and starts empty: a world
opened from its save can answer only a client already at its sequence, and
answers every other ask whole. No save change.

`Ledger::cells_since(region, since)` gives the cells changed after `since`,
ascending, once each, or `None` when `since` is ahead of the region or
further back than the journal reaches.

## 3. The exchange

- The client records, per region, the last sequence at which its digest
  matched the server's (`agreed`).
- On a mismatch it asks `ToServer::ResyncSince { region, since: agreed }`;
  with no agreed sequence, or when a delta was already tried since the last
  match, it asks `ToServer::Resync` as before.
- The server (`Ledger::catch_up`) answers `ToClient::Delta { region, since,
  seq, bytes }`, where `bytes` is the snapshot encoding of only the changed
  cells, each with all its layers; or `ToClient::Snapshot` when the journal
  does not reach or the subset would not be smaller.
- The client clears each named cell and sets the delta's layers
  (`WorldSave::take_delta`), refiles them in its digest (`Ledger::patch`),
  takes the server's sequence, and gives the tier the cells, as a snapshot
  does. A cell whole is sent, not its layer edits, so a wrong extra layer in
  a changed cell is taken out too.
- If the next digest still differs (the drift was in a cell not changed
  since `agreed`), the ask is whole.

The order is unchanged: changes and the answer travel in the server's order
on one connection, so the client's copy is at `seq` when the delta lands.

## 4. Measured

`net::ledger::tests::a_client_a_few_changes_behind_is_sent_only_the_cells_that_changed`
builds one region with a player's work in it: every cell of a 16 by 15 patch
that falls in the region, 78 cells, dug two or three layers deep, then four
of them dug again (199 changes). A client that agreed before the last four
is caught up with:

| Answer | Message bytes |
| --- | ---: |
| `Snapshot` (today) | 936 |
| `Delta` (four cells) | 93 |

About a tenth. The delta grows with the cells changed, not the region: a
region a player has built a house in holds several hundred cells and its
snapshot several KiB, while the usual drift (a lost change or two) stays at
tens of bytes. The test asserts the delta is under a tenth of the whole, and
that a client past the journal, or a ledger reopened from its save, is sent
the region whole.

## 5. Protocol

`PROTOCOL` 11 adds `ToServer::ResyncSince` (tag 10) and `ToClient::Delta`
(tag 19). `PROTOCOL_MIN` is 11 too: a client does not know its host's
version before it asks, and a version 10 host cannot read `ResyncSince`, so
mixing them is refused at the join rather than broken in play.
