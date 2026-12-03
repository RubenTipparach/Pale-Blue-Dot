# Falling sand: design

Owner, 2026-12-03: "1 is subject to game design, we'll discus this more
later, at least do it for sand". Everything below not in those words is a
recommendation taken (ask only with screenshots).

## 1. Which cells

Every sand material, `Material::is_sand`: `Sand` (beach and generated desert
ground) and `DesertSand` (what a desert's sand yields and places as).
Gravel waits ("Gravel can wait").

## 2. The rule (`pbd_core::falling_sand::settle`)

A cell falls down its own column, so the rule reads one column: the
materials after an edit, and the layer the edit changed.

- **The run.** If the edited layer now holds sand, the run starts there (sand
  placed). If the edited layer is now air or water and the layer over it is
  sand, the run starts over it (ground dug out from under sand). The run
  goes up through every contiguous sand layer. Anything else: nothing falls.
- **The landing.** Down from the run's foot through air and water, to the
  first layer that is neither. A light (torch, lantern) is not solid but
  holds sand up: sand left standing on a torch is better than a torch the
  sand ate.
- **The move.** The run drops to the landing; what it fell through rises in
  its own order into the room above. Air stays air and water keeps its
  volume: sand sinks to a pond's bed and the water stands over it.
- **The writes.** Only layers whose material changed: a stack of one sand
  dropped one layer is two writes however tall it is.
- **Bounded.** At most `MAX_FALL_WRITES` (64) layers per edit. A run whose
  fall would write more (only a run of alternating sands can) is shortened
  from its top until it fits; what is left stands until disturbed again.
  There is no per-tick queue and nothing runs between edits, so the cost of
  the rule is one column read per edit.
- **Deterministic.** A pure function of the column's materials; writes in
  ascending layer order.

## 3. Only an edit triggers it

Nothing scans generated ground, on load or ever. A natural overhang of sand
over a worm cave stands until a player's edit lands on or right under it.
An old save holding sand over air opens cell for cell as it was: falls
happen only when that column is edited at the run's foot. Tested in
`pbd-server` (`hanging_sand_in_an_old_save_falls_only_when_disturbed`).

## 4. The server runs it, for every player

`Server::edit` takes the edit through the durable path first; then it reads
the column again (seed, worms and edits, as it decided the edit on) and
settles it. Each write is committed with `Store::commit_world` under the
author `World { process: "sand", kind: "cell", id: <cell key> }` (token
`@wsand:cell/<cell>`), numbered in its region by the ledger like any change,
and broadcast as `ToClient::Change`. A store that refuses a fall stops the
fall there; the player's edit has already stood.

Single player decides its edits on the in-process server, so the same code
runs there. The save journals each fall as an authored world edit line, the
form the water's own edits already take (`accept_water`), so an old build
reads it as an ordinary edit. It does not pass the yield set: the sand a
player disturbed moving is the player's doing, as water filling a dug hole
is.

## 5. Drawing it

The falls come back to the app in `Decided::falls` and go through the same
`FineSet::apply` a dig takes, before the one relight the dig already pays:
the sand snaps to where it lands, drawn with its own terrain texture and lit
as terrain because it is terrain. A remote player's falls arrive as changes
and take the same path. An animated block dropping cell by cell (a
transform-moved model of the cell over about 0.1 s a layer, the terrain
writing its landing when it arrives) is a later polish, written here so it
is not mistaken for built.

## 6. Saves

No format change and no generator version: falls are edits. Old saves open
unchanged.

## Later: dislodged fragments

The general idea (any block left without support comes down as a moving
fragment, gravel and loose rock included, perhaps sideways) is game design
the owner wants to discuss. It would reuse this trigger (edits only, never a
scan) and this author path, and add the moving block of section 5.
