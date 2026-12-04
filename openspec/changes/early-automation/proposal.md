# Proposal: early automation, what the mills can run on their own

Status: **approved for build** (owner, 2026-11-29: "Approved everything for
build. Only thing that I wanted extra was aquaducts (made of stone or
wood)"). The mockup is M20's AUTOMATION tab
(`docs/mockups/industry.html#automation`). The survey answers of the same day
(G15 to G18, G24) are folded in (design 15); the game code starts after this
write-up.

**Phase 4 is mechanical only (owner, 2026-12-04):** "Move electromagnetic
energy to phase 5. And the wires and pylons with it. ... Phase 4 only
mechanical energy". Design 18 has each piece: the belt stays, driven by a
shaft (recommendation taken, ask only with screenshots); the saw bench runs
on a shaft; the daylight switch, the lever and the electric fence wait for
phase 5 behind `assets/config/phases.ron`, built and kept. Where the text
below says motor, line or electric, read it with design 18.

## Why

The owner, 2026-11-29, verbatim:

> mockup stuff for rest of phase 4, propose how were gonna do power stuff,
> and what kind of automations we cando

Phase 4a is infrastructure: town building (with town walls) and early power
(CLAUDE.md, "The first game loop"). `early-power` gives the player a
windmill's shaft, a water mill's few kW and a pole line, with no batteries.
This change is what that power is for: the first things a player can leave
running, before phase 5 brings minecart track and M20's heavy transport and
phase 6 brings mass industry. Aqueducts and powered belts are pulled forward
into this set by the owner's answers (2026-11-29, design 15).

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
  into a short flume that waters the tilled cells round its end (they never
  dry below the irrigated level, `crop-water`) and fills a water trough; or
  into the head of an aqueduct.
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
- **Aqueducts** (owner, 2026-11-29, survey G15 and G18: "Aquaducts can carry
  water (fresh or salt depends on source) and items too. Just need a little
  aquaduct boar", "Aquaducts too"; and "Only thing that I wanted extra was
  aquaducts (made of stone or wood)"): a channel carrying water downhill on
  the water rule's grade, fresh or salt by its source, watering fields at its
  outlet and floating goods in little boats. Two builds: a **wooden** plank
  flume on timber trestles, cheap and early; and a **stone** channel on
  piers and arches, later, taller, spanning further and fireproof (design
  16).
- **Powered belts** (owner, 2026-11-29, survey G24: "Power allows people to
  be able to cook food, run hot water, power conveyor belts"): a short belt
  on the line that moves goods level or a little uphill, where a chute
  cannot (design 17). Chutes stay gravity only (G15).

What is cut, and what stays manual on purpose, is design 4; what waits for
phase 5 is design 5.

## What does not change

- No save changes: every piece is a new record kind, absent from every
  existing world.
- Stations keep their queue rules (`farming-and-smelting`): a standing order
  is a queue that refills itself, not a second kind of station.
- Crops' water is `crop-water`'s rule (the owner's answer to G16: crops need
  water); the noria's flume and the aqueduct's outlet irrigate by it.
- `early-power`'s numbers: automation only draws on its network.

## Impact

- `pbd-core`: `automation.rs` (standing orders, hoppers, bins, chutes,
  belts, aqueducts and their boats, the settle), beside `station.rs` and
  `early-power`'s `power.rs`; the irrigated cells handed to `crop-water`'s
  rule; the fish trap's catch from the fish map.
- `assets/config/automation.ron` (new), `recipes.ron` (new rows),
  `locale_en.yaml` (names and short lines).
- `pbd-app`: the new pieces as baked, textured models (CLAUDE.md, "Models
  are baked"), lit as the terrain is; the aqueduct's channel and its water
  generated in code (it spans two points and carries water, both CLAUDE.md's
  exceptions), its boats a baked model; items and boats in transit drawn in
  batches.
- `infrastructure-missions`: an Automation branch, proposed in design 7, for
  that change's owner to place.
- Mockup: M20 (`docs/mockups/industry.html`), the AUTOMATION tab
  (`#automation`).
