# Falling sand

## Why

The owner, 2026-12-03, on the ideas taken from bevy_voxel_world: "1 is
subject to game design, we'll discus this more later, at least do it for
sand". Today a sand cell dug out from under stays hanging in the air, and
sand placed over a shaft stays where it was put. Sand should fall.

## What changes

- One rule in `pbd-core` (`falling_sand::settle`): after an edit, the run
  of sand resting on the edited layer falls straight down its column
  through air and water until it lands on anything else.
- The server runs it after every edit it takes (`Server::edit`), so single
  player (the in-process server) and multiplayer get the same falls.
- Each fall is journaled through the durable path under its own author,
  `@wsand:cell/<cell>`, and broadcast as ordinary changes.
- Only an edit triggers it: generated ground and old saves are never
  scanned, so natural overhangs and sand already hanging in a save stay
  until disturbed.

Gravel, and the general "dislodged fragments" (anything unsupported coming
down in pieces), wait for the owner's game design ("we'll discus this more
later"); see design, "Later".

## Impact

- `pbd-core`: new `falling_sand` module.
- `pbd-server`: `Store::commit_world`, falls after `Server::edit`,
  `Decided::falls`.
- `pbd-app`: the save's `commit_world` (journaled authored world edit
  lines, as the water's are); the dig path applies the falls to the tier.
- `pbd-headless`: its disk store's `commit_world`.
- No save format change, no generator version, no protocol change (falls
  travel as `ToClient::Change`).
