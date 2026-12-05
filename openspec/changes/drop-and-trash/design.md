# Design

## 1. The toss line

`toss d<id>:<stack>:<made_s>:<x>,<y>,<z> s0 .. s39`: the drop (the same text
as an edit line's drop) and the slots after it. Replayed as a drop added and
the slots set. `WorldSave::record_toss(drop, carried)`.

## 2. Q

A walking-mode key, `drop`, bound to Q in the controls list. The selected
hotbar stack is taken whole, a drop of it made at the chest plus the look's
level heading times 3.2 m, recorded, and added to the live drops.

## 3. The pack

- **Background:** while a stack is on the pointer, a left click with no
  pack slot, button or panel under the pointer tosses it, as Q does.
- **The trash cell:** a slot cell with the index `TRASH` (past every real
  slot), at the end of the hand-and-HOTBAR line. A click there with a stack
  held takes it out of the slots and records the pack.

## 4. The bot

Before a Dig or Mine act works, with fewer than 2 free slots carried: open
the pack, pick up a junk stack (sand, soil, dirt, grass of any kind), click
the trash, close. Stone is kept: recipes take it. Only a full stack (its
item's stack limit, 99) is trashed, never a handful: the owner, "you cant be
trashing stuff at 2, you should way at least till 64 or 99 whatever full
stacks are" (2026-11-20), after the bot trashed each freshly dug block.

## 5. A dropped item that is not a block shows its sprite (owner, 2026-11-22)

The owner, playtesting: "when dropping items, if the item is not a block
show sprite instead".

What a drop looks like today (`desktop/drops_view.rs`, `dress`):
- a terrain block: a small hex prism of its ground texture;
- a lamp and a good: a card that faces the camera, wearing its pack icon;
- a tool, a fish, and the station blocks (forge, workbench, chest): no
  look at all, so the drop floats there undrawn. A missing picture, but
  one the player meets when they drop an axe or a fish with Q.

Change: one rule for both the pack and a drop. An item with a picture of its
own in the pack (a fish, a tool, a lamp, a good, the forge, the workbench,
the chest) drops as a card wearing that picture. Only a terrain block, drawn
in the pack from the ground's atlas, drops as a prism.
- `slots::own_icon(item, icons)` is the one table. `paint_icon` uses it for
  slots and `dress` for drops, so a new item with an icon is never left
  undrawn on the ground.
- `dress` makes a card for every item `own_icon` answers: each block
  material, every good, every tool (`Tool::ALL`), and every fish in the
  roster (by index, as the pack draws them).
- A card is lit as the terrain is (`LitByField`, `LitLikeTerrain`), like a
  lamp's card today. It keeps its 1 px outline, since it is an icon
  (CLAUDE.md, "No outlines in the world").

Check: drop an axe, a fish, a seed, a workbench and a dirt block with Q, and
take a screenshot of each lying on the ground, in
`docs/screenshots/drop-and-trash/`.

## 6. A full pack never stops an action: what does not fit drops (owner, 2026-12-03)

The owner, watching the shipyard bot: "chopping tree should drop wood if
inventory is full", then "actions should not be blocked if inventroy is
full, it should just drop on the ground", and "this is another oversight".

Today a gather into a full pack is refused with a note ("No room"), and
nothing happens: the log stays on the tree, the crop in the ground. The
bot, its pack full, chopped a tree for minutes and never felled it.

Change: every action that gives the player something does the action, puts
what fits into the pack, and drops the rest on the ground where it was
made, as a drop the magnet pulls in once there is room.
- One helper, `drops::give_or_drop`: the items into the slots, and what is
  left as `ItemDrop`s at a point. The drops are written in the same saved
  line as the action (the record and the slots), so neither can be lost or
  doubled on a load: `WorldSave::store_with_hands_and_drops`.
- Where they land: the worked thing's own place, lifted half a cell (a
  tree's trunk foot, the harvested cell, the fish at the bank's edge, the
  milked animal's side), scattered as a dug block's drop is.
- Sites, in order: a tree's log, fibre, saplings and fruit sapling (planted
  and wild; `desktop/digging.rs`); a harvest, fruit, glow plants and the
  sea's gather (`farm.rs`, `fruit.rs`, `glow_plants.rs`, `sea_gather.rs`);
  a landed fish (`fish.rs`); husbandry's eggs, milk and wool
  (`husbandry.rs`); a cart or a boat taken back up (`vehicles/`).
- No "No room" note is shown for these any more; the drop itself says it.
  The keys that only these used leave the locale file.
- A joined game sends the same request; the host makes the drops.

Check: an app test fills the slots and chops a tree to the fell: every log
is taken, the tree falls, and each log not carried is a drop that a load
gives back. Seen in the game: the shipyard bot fells the palm on the rim
with a full pack.

## 7. A drop falls to the surface under it and rests there (owner, 2026-12-05)

The owner, at their shipyard, on dirt pickups hanging in the air beside a
ship site: "floating blocks should fall to the nearest height", then "not
actual blocks, but these pickup icons". Today a drop is put at a point (a dug
cell's centre, the chest plus the throw, a full pack's spot) and never moves
except by the magnet, so a drop over a cell dug later, or tossed off a ledge,
hangs where it was made.

**The rule** (`pbd_core::drops::fall`, one step of it):
- a drop rests with its centre `REST_M` (0.25 m) over the first surface
  under it: the prism's half height and its bob, clear of the ground;
- over more than that it falls: down its own up, gaining `FALL_G_MPS2`
  (9.8) a second up to `FALL_MAX_MPS` (20), never past the rest height;
- under it (the surface rose: a block or a floor put where it lay) it is
  lifted to the rest height;
- **in water it sinks**, slowly, at `SINK_MPS` (0.8 m/s), to the bed
  (recommendation taken, ask only with screenshots: a floating pickup
  would drift off with a river's current, which drops do not have, and a
  dirt block floating reads wrong).

**The surface** is the walker's own (`WalkQuery::floor_under`, beside
`block_solid` and `piece_solid`): the column tier's floor under the point,
and the highest top of a piece under it from the same `Meets` the walker
collides with (the towns', the player's builds and sites, roads, the ships'
decks). One answer: a drop rests on a built floor or a deck exactly where
a walker would stand. Off the column tier the drop is left where it is
(the coarse ground is metres off; a drop is only ever near the player).

**Cost.** Each drop is checked once; a drop that rests is marked settled
and not asked again. The settled marks are cleared, and every drop asked
once more, when the ground can have changed under them: the column tier's
version moves (every edit, a dig under a drop included) or the player's
structures change. So a resting drop costs nothing per frame, and only a
falling one asks the ground each frame.

**The magnet** no longer pulls a drop the pack cannot take any of. A full
pack used to pull it to the chest and leave it hanging there (the owner's
"floating blocks", design 6); now it stays where it fell, and the magnet
takes it once there is room.

**Saved.** The stored point of a drop is where it was made, as its line
says; where it rests is derived from that point and the world by this
rule, every time it runs, as terrain is derived from the seed. A load
replays the same lines and the rule settles each drop again, so:
- a drop hanging in an existing save falls the first time it is in the
  column tier after the load (the chosen answer for old saves);
- no new line or format is added, and old saves need no migration.

Trade-off (for the owner): in a joined game the host checks a pickup's
reach against the stored point, so a drop that fell far (down a shaft)
can be refused to a client standing over where it now lies. A `settle`
line carrying the rested point would fix that; it waits for a request.
