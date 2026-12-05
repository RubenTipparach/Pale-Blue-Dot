# Proposal: early power, windmills, water mills and the first lines

Status: **approved for build** (owner, 2026-11-29: "Approved everything for
build. Only thing that I wanted extra was aquaducts (made of stone or
wood)"). The mockups are M33's INFRASTRUCTURE tab
(`docs/mockups/mission-tree.html#infrastructure`, was `#power`) and MILLS
tab (`#mills`), and M20's EARLY GRID tab
(`docs/mockups/industry.html#early-grid`). The owner's survey answers of the
same day (G12 to G14, G24) are folded in (design 13.11 and 14); the game code
starts after this write-up.

**Phase 4 is mechanical only (owner, 2026-12-04):** "Merge current pr, then
implement the new power system. Move electromagnetic energy to phase 5. And
the wires and pylons with it. Phase 5 will also deal with coal energy as
well. Phase 4 only mechanical energy". Design 16 has what moved and how
each phase 4 machine is driven. In short:

- **Phase 4's power** is the windmill, the water wheel, wooden shafts,
  gearboxes and trestles (design 15, built), driving millstones, grinders,
  mixers, saw benches, belts and the dock's pump.
- **Moved to phase 5, with coal power**: the water mill's dynamo, copper
  wire, power poles and their wire, the electric lamp, stove and boiler,
  motors and bellows, and in `early-automation` the line's belt drive, the
  electric fence, the daylight switch and the lever.
- **Nothing is deleted.** The electric half is built and stays behind
  `assets/config/phases.ron`; what a save already has of it keeps working.

The sections below that describe electricity in phase 4 are the record of
what was built; read them with design 16.

## Why

The owner, 2026-11-26, verbatim:

> draft up a reasearch tree mockup (addon to current research tree mockups)
> for power generation: windmills - for processing food; water mills for
> generating hydro power - this can power some appliances once they are
> built; power lines to carry electricity, no battery storage for awhile

and, the same day: "phase 4 is two parts that can be worked on in parallel:
infrastructure and survival". Early power is phase 4's infrastructure part,
beside town building and town walls (civil works were dropped, owner
2026-11-29; CLAUDE.md, "The first game loop";
power generation's first rungs, water and wind, were bumped to phase 4 on
2026-11-21).

M20 (`industry-tiers`, `docs/mockups/industry.html`) already draws the later
power ladder: wind turbines and hydro dams at tier II, coal and oil at tier
I, then fission and on, with wire on wood poles 4 cells apart. It has no
rung below it: nothing a player with an iron axe and a forge can build. This
change is that rung, and it leads into M20 without contradicting it.

## What changes

- **The Power branch of the infrastructure tree** (`infrastructure-missions`,
  2026-11-27; first drafted as a tree of its own, POWER): a trunk
  (Millwright) and four arms (Wind, Water, Lines, Appliances), 17 missions,
  whose rewards unlock the recipes and stations below. It hangs off the
  infrastructure tree's "Build a grinder", with a hidden gate on the starter
  tree's "The iron age".
- **The windmill** grinds food: wheat into flour, flour into a loaf at the
  campfire, wheat and turnip into feed mash for the herd, and it drives a
  grinder set on its floor. It needs wind (the weather's wind at the place)
  and a rise. It makes no electricity in this tier.
- **The water mill** stands on flowing river water and turns a dynamo: hydro
  power, a few kW, by the river's flow.
- **Power lines**: copper wire on wood poles 4 cells apart (M20's spacing),
  carrying the mill's power to appliances. One network per joined run.
- **No batteries.** Power is used as it is made. When the wheel stops (the
  sluice shut, the river low or frozen) every appliance on the line stops
  and its lamps go dark; when demand is above supply everything on the line
  slows by the same share and lamps dim.
- **The first appliances**, proposals: an electric lamp, a motor for the
  grinder and the mixer (`townsfolk` design 41's stations), and a bellows
  for the forge.
- **Power in a town** (owner, 2026-11-29, survey G24: "Power allows people
  to be able to cook food, run hot water, power conveyor belts"): an
  electric stove and a hot water boiler join the appliances, and powered
  belts draw on the line (`early-automation` design 17). A list of
  near-steam-age ideas is set out for the owner to pick from (design 14.2).
  Coal and oil power, vehicles, more appliances and basic computing come with
  phase 5, mass transportation (the owner's words).
- **Electric windmills come later, with batteries** (owner, 2026-11-29,
  survey G14: "because wind isn't as reliable as water it will need battery
  to store power").
- **New goods and blocks**, proposals: wooden gear, axle, millstone, flour,
  loaf, feed mash, copper wire, dynamo, power pole, electric lamp, motor,
  bellows; the windmill and the water mill.
- **Config**: `assets/config/power.ron` (proposed shape in design 9), every
  number a first guess with its unit.
- **How power works** (design 13, 2026-11-29, the owner: "propose how were
  gonna do power stuff"): shaft power and electric power; the network as a
  derived union of pole, mill and appliance records, joined in reach and
  split when a pole is broken; a once-a-second server tick; the share rule in
  twentieths; station checkpoints so a job on a changing share stays derived;
  what the player sees (lamps as the meter, a look-at line, a panel row);
  stored records against derived state; one server rule in `pbd-core`; and
  the hand-over to M20's tier II. Automation on this power is its own change,
  `early-automation`.

- **Shafts, gearboxes and a windmill that faces the wind** (design 15,
  2026-12-03). The owner, verbatim: "timber born has these gear + wood tube
  that transfers energy, we could use something like this to transfer
  energy to water pumps", "windmills subject to wind currents
  /speed/direction", "yea, windmills can be rotated for max efficiency".
  Wooden shafts on trestles and gearboxes carry a windmill's or a water
  mill's turning to the dock pump, millstones and stations, on a shaft
  network derived like the line's, with a small loss a piece and a cap; a
  windmill faces one of twelve ways, set and turned by the player, and its
  output is its wind share times the cosine of its angle off the wind. The
  rules and numbers are recommendation taken (ask only with screenshots);
  M20's SHAFTS tab (`docs/mockups/industry.html#shafts`) shows them.

- **The gate** (design 16.4): `assets/config/phases.ron` names the phase
  the build plays and the recipes, missions and town wants that wait for a
  later one. Phase 5 sets one number.

## What does not change

- Anything electric a save already holds: mill dynamos, poles, lamps,
  stoves, boilers, belts and fences run as built, read as built, and can be
  picked up and set again (design 16.4).

- Nothing in the game until the owner asks. No save changes: the branch's
  ids are kept in the infrastructure tree's record
  (`infrastructure_missions`), append-only, absent from every existing world.
- M20's ladder: its wind turbines, hydro dam and pole lines keep their
  numbers. This tier's line is a light line on the same poles that M20's
  wire later replaces.

## Impact

- `assets/config/phases.ron` (new) and `pbd_core::phase`;
  `pbd_core::power::shaft` (the shaft network); seven new blocks (the
  shaft's four, the gearbox, the trestle, the water wheel); protocol 12.

- `assets/config/power.ron` (new), `recipes.ron` (new rows), the Power
  branch's rows in `infrastructure_missions.ron` (new), `locale_en.yaml` (names and help lines).
- `pbd-core`: a power network (`power.rs`) beside `station.rs`, the one
  rule the server runs (design 13); the
  windmill's and water mill's rules read `wind::wind_at` and the river's
  flow (`water-flow`, `log_drive`'s water sample).
- `pbd-app`: the two mills, the poles and the line as lit, textured models
  (`field_light::LitByField`, `LitLikeTerrain`).
- Mockup: M33 version 10, POWER and MILLS tabs; from version 12 the POWER
  tab is the INFRASTRUCTURE tab (`#infrastructure`, `#power` redirects).
  M20 (`docs/mockups/industry.html`) gains the EARLY GRID tab
  (`#early-grid`, design 12 and 13), the network working in one valley.
