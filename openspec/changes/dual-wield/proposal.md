## Why

The owner, 2026-11-29, with a screenshot: "when tool selected on hot bat, that
tool overrrides tool seceted in hand", then "or we could dual weild? that would
be cool lol", then "dual weild lets you left click to do stuff with left hand
right click right hand".

Today the tool slot (`Equipment::held`, the pack's tool above HOTBAR) is the
only tool in hand. A tool stack picked on the hotbar (the shovel in slot 7 of
the screenshot) is never drawn and never used: the axe from the tool slot stays
in hand, so the hotbar says one thing and the hand another.

## What Changes

- Two hands. The **left hand** holds the tool slot's tool and acts on **left
  click**, as the tool in hand does today. The **right hand** holds the
  selected hotbar slot and acts on **right click**.
- A tool picked on the hotbar is in the right hand: it is drawn there and right
  click swings it (dig, chop, till, cast) with that tool's own tier and rules.
  This is the fix for the owner's bug.
- A block, seed, food or other good in the right hand keeps today's right-click
  use (place, sow, eat, plant, launch). An empty right hand keeps today's bare
  right click.
- One rule, `pbd_core::inventory::Hands`, says what each hand holds and which
  tool a button swings. Every rule reader of `Equipment::held()` /
  `digging_tool()` goes through it; the server uses the same function.
- Both hands drawn in first person: the left hand is the mirrored pose of the
  held-tool rig, from the same baked models.
- Saves unchanged: the tool slot and the hotbar are already saved.

## Capabilities

### Modified Capabilities
- `player/equipment`: the tool in hand becomes two hands, left and right.

## Impact

`pbd-core/src/inventory.rs` (the `Hands` rule); the `pbd-app` readers listed in
design 6; `pbd-server` actions; `controls.rs` rows, the rebind page and locale
keys. No save format change.
