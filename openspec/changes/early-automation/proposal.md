# Proposal: early automation, what the mills can run on their own

Status: **planning only**. Nothing here is built. The mockup is M20's
AUTOMATION tab (`docs/mockups/industry.html#automation`). The game code waits
on the owner's look at the mockup and a request to build it.

## Why

The owner, 2026-11-29, verbatim:

> mockup stuff for rest of phase 4, propose how were gonna do power stuff,
> and what kind of automations we cando

Phase 4a is infrastructure: town building (with town walls) and early power
(CLAUDE.md, "The first game loop"). `early-power` gives the player a
windmill's shaft, a water mill's few kW and a pole line, with no batteries.
This change is what that power is for: the first things a player can leave
running, before phase 5 brings conveyors, aqueducts and minecart track (M20,
M28) and phase 6 brings mass industry.

Each piece serves the first game loop (crafting tools, fishing, farming,
herding, cooking): it takes a chore the loop already has and lets a mill do
it while the player does something else.

## What changes

The automation set, each a proposal (design 2 has the reasons, design 3 the
numbers):

- **A hopper and a bin on a station.** A station with a standing order runs
  on its own: it takes inputs from the hopper over it and drops what it makes
  into the bin under it. Only a station with power does this: the windmill's
  stones and the machine on its floor (shaft), a motor grinder, motor mixer
  or saw bench, or a forge with bellows (electric).
- **Chutes**: wooden troughs that pour a bin into a hopper one or two cells
  away and at least a layer lower. Gravity only, no power.
- **The saw bench**: logs into planks, six to a log, on a motor or on the
  windmill's floor.
- **The noria**: a lifting wheel on a river, turned by the river, pouring
  into a short flume that waters the tilled cells round its end (a watered
  crop grows faster) and fills a water trough.
- **The auto-feeder**: a hopper over a pen's feed trough keeps it full; with
  the flume at a water trough the herd's food and water needs are met
  unattended.
- **The fish trap**: a wicker trap set in moving water catches small common
  fish into its own slots.
- **The daylight switch and the lever**: a switch on a pole that turns the
  lamps past it on at dusk and off at dawn, and a lever that cuts the line
  past it, so the player decides what the mill's few kW run.
- **A hired hand** at a hand-worked station (a grinder or mixer with no
  motor), by day, for wages: the townsfolk's way to automate before power.
- **The electric fence**, in a Survival world only: a predator that touches
  it turns away.

What is cut, and what stays manual on purpose, is design 4; what waits for
phase 5 is design 5.

## What does not change

- Nothing in the game until the owner asks. No save changes: every piece is
  a new record kind, absent from every existing world.
- Stations keep their queue rules (`farming-and-smelting`): a standing order
  is a queue that refills itself, not a second kind of station.
- Crops keep their growth rule; a watered crop grows faster, an unwatered
  one exactly as now.
- `early-power`'s numbers: automation only draws on its network.

## Impact

- `pbd-core`: `automation.rs` (standing orders, hoppers, bins, chutes, the
  settle), beside `station.rs` and `early-power`'s `power.rs`; a watered
  flag in the crop's derived stage; the fish trap's catch from the fish map.
- `assets/config/automation.ron` (new), `recipes.ron` (new rows),
  `locale_en.yaml` (names and short lines).
- `pbd-app`: the new pieces as baked, textured models (CLAUDE.md, "Models
  are baked"), lit as the terrain is; items in transit drawn in batches.
- `infrastructure-missions`: an Automation branch, proposed in design 7, for
  that change's owner to place.
- Mockup: M20 (`docs/mockups/industry.html`), the AUTOMATION tab
  (`#automation`).
