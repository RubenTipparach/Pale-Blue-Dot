# Design: steam and coal power

## Context

The owner, 2026-12-04, verbatim: "next up train stations, train tracks,
advancved smelting, steam power, and coal power", then "implemenrt it", and
then the correction this design is built on: "no electrical stuff yet,
still mechanical, but steam adds a layer of efficiency to that which is
dependent of water or wind".

What is the owner's: steam power, coal power and advanced smelting are
built now; there is no electricity yet; steam is mechanical, a layer over
the water and wind power the game has.

**Everything else here is recommendation taken (ask only with
screenshots)**: every number, name, recipe, mission, key and rule. It is
not the owner's words and is his to change on a playtest or a mockup.

The reading of the owner's second half, which is a reading and not his
words: steam is the stronger, steadier layer on the same mechanical system.
A windmill gives 3 kW in a full wind it faces and a water wheel 6 kW on a
fast river; a steam engine gives its rating anywhere, in any weather, and
its cost is fuel and water.

This is the trains' half's neighbour (`land-transport`, another session the
same day). Section 2 is the part a steam locomotive reuses; it is written
first and kept small for that.

## Decisions

### 1. The phase gate stays at 4, and steam is not behind it

`assets/config/phases.ron` keeps `now: 4`. Setting it to 5 offers the
dynamo, wires, poles, motors and electric lamps (`early-power` 16.4), which
the owner has said are not yet. So:

- steam, coal firing and the steel ladder are **not gated**: they are
  mechanical, and a build that plays phase 4 offers them;
- every electric recipe, mission and want stays in the gate's `later` list,
  untouched, and a test holds that;
- nothing in this change takes copper wire, a dynamo or a motor.

The roadmap calls coal power phase 5's. The owner asked for it now and
without electricity, so the gate's one number cannot say it; a finer key was
weighed and not added, since nothing here needs holding back. For the
trains' half: do not rely on `now: 5`.

### 2. The fuel rule: `pbd_core::steam` and `steam.ron`

One rule for every boiler: the one that stands here, and the one that
travels on a locomotive.

- **A fuel has a heat**, MJ an item. A firebox burns at `fire_kw`
  (thermal), so an item fires it for `heat_mj * 1000 / fire_kw` seconds.

  | Fuel | Good | Heat, MJ | Burns for, s |
  | --- | --- | ---: | ---: |
  | Log | `log` | 15 | 30 |
  | Charcoal | `charcoal` | 25 | 50 |
  | Coal | `coal` | 30 | 60 |
  | Coke | `coke` | 40 | 80 |

- **Water** is a bucket: `bucket_s` (320) is how long a bucket of water
  (`water-bucket`) keeps a boiler steaming.
- **A boiler steams** while it has fire and water. It burns at one rate
  whether or not its steam is used: a fire is not throttled.
- `steam::fuel(good)`, `steam::burn_s(settings, good, count)` and
  `steam::Tender` are the whole surface:

  ```rust
  /// Fire and water left at a checkpoint, in seconds of steaming.
  pub struct Tender { pub fuel_s: f64, pub water_s: f64, pub at_s: f64 }
  impl Tender {
      pub fn left(&self, now_s: f64) -> (f64, f64);   // fuel, water
      pub fn steaming(&self, now_s: f64) -> bool;     // both above zero
      pub fn stoke(&mut self, s: &SteamSettings, good: Good, n: u16, now_s: f64) -> bool;
      pub fn fill(&mut self, s: &SteamSettings, buckets: u16, now_s: f64);
  }
  ```

  A `Tender` is derived like a station's queue: one stored line when it is
  stoked or filled, nothing written while it burns. `tender_fuel_s` and
  `tender_water_s` cap what it holds. The standing boiler below does not use
  it (its fire is a station queue); the locomotive can.

`steam.ron`, validated at load (every heat and time positive and finite,
each fuel a known good listed once, `engines_per_boiler` at least 1), with
the code defaults held to the file by a test:

```ron
(
    fuels: [
        (good: "log", heat_mj: 15.0),
        (good: "charcoal", heat_mj: 25.0),
        (good: "coal", heat_mj: 30.0),
        (good: "coke", heat_mj: 40.0),
    ],
    boiler: (
        fire_kw: 500.0,         // what a firebox burns, thermal
        bucket_s: 320.0,        // a bucket of water steams this long
        steam_kw: 8.0,          // shaft power its steam is worth
        charge: 4,              // fuel items in one firing
    ),
    engine: (
        rated_kw: 8.0,          // what one engine turns a shaft with
    ),
    tender: (
        fuel_s: 1920.0,         // the most fire a tender holds
        water_s: 1920.0,        // and water
    ),
)
```

### 3. Coal: no new generator version

Coal is in every world already: a dug ore cell yields coal where its cell
and layer hash to a seam, one in three (`station::ore_yield`,
`farming-and-smelting` decision 10), in every generator version. Charcoal,
coke and logs are goods today. So:

- **no generator version 18**; version 17's ground is not touched;
- an old world steams exactly as a new one does, from the coal it already
  digs, the charcoal it burns and the coke it bakes;
- coal seams as their own block in the ground (a visible black band, M20's
  strata) stay with `industry-tiers`, where they are a generation change
  and a new version.

"Coal power" in this change is the boiler fired with coal or coke. A coal
plant as its own building (M20) waits with electricity: it is a boiler
house turning dynamos.

### 4. The steam boiler

- **A block**, `steam boiler` (`Material::SteamBoiler`), and a **station**,
  `steam-boiler`, holding 4 firings. The game's `boiler` is the electric
  water heater (`early-power` 14.1), which keeps its name and code.
- **Firing is a recipe**, so it has a panel, a queue, the server's
  authority and a save format already:

  | Code | Takes | Gives | Secs |
  | --- | --- | --- | ---: |
  | `fire-wood` | 4 log, 1 water bucket | 1 bucket | 120 |
  | `fire-charcoal` | 4 charcoal, 1 water bucket | 1 bucket | 200 |
  | `fire-coal` | 4 coal, 1 water bucket | 1 bucket | 240 |
  | `fire-coke` | 4 coke, 1 water bucket | 1 bucket | 320 |

  Each recipe's seconds are `charge` items at the fuel's burn time, and a
  test holds the file to `steam.ron`. No firing outlasts its bucket
  (`bucket_s`). The bucket comes back, as cement's does.
- **It steams while a firing is being worked** (`StationState::working`):
  derived from the queue, nothing written while it burns.
- **Its recipe** (workbench, 12 s): 8 iron ingot, 4 steel ingot, 6
  block:stone, 1 bucket. Steel ingots come from the blast furnace by hand,
  so the first boiler needs no power.

### 5. The steam engine

- **A block**, `steam engine` (`Material::SteamEngine`): a shaft-network
  **source**, taking a shaft or a gearbox on any side at its own layer, as
  the water wheel does. It has no panel.
- **Its power.** Each steaming boiler's steam is worth `steam_kw` (8),
  split evenly among the engines in the cells beside it at its layer; an
  engine gives the sum from the boilers beside it, capped at its
  `rated_kw` (8). So a boiler and an engine give 8 kW; two engines on one
  boiler 4 kW each; two boilers on one engine still 8. The rule is
  `steam::engine_kw(settings, shares)`, with no Bevy in it.
- **No wind, no river, no site rule.** It may be set anywhere.
- **Its recipe** (workbench, 12 s): 6 steel ingot, 4 iron ingot, 2 wooden
  gear, 1 axle, 4 planks.
- **What the player sees.** Looking at an engine: `Turning 85%` on a
  network it drives, `No steam` when no boiler beside it steams. The
  flywheel turns with its network; smoke rises from a boiler's chimney
  while a firing burns.

### 6. The network cap stays at 8 kW

A wooden shaft and gearbox carry 8 kW (`early-power` 15.5). One steam
engine fills that alone, which a windmill (3 kW) and a water wheel (6 kW)
together only pass in a full wind on a fast river. The cap is the wood's,
and is not raised for steam: a second engine on one wooden network is
wasted, and a bigger works is two networks. Iron shafts with a bigger cap
stay where 15.5 put them, an upgrade of the same records, later.

### 7. The steel ladder's second rung on a shaft

- The **rolling mill** and the **advanced blast furnace** become shaft
  **consumers**: set with a side to a shaft's end or a gearbox, they work at
  that network's share. Rows in `power.ron`: `shaft-rolling-mill` 5.0 kW,
  `shaft-blast-furnace` 4.0 kW, the draws they have on the line. With both
  at work on one engine (9 kW asked of 8) the share is 85%.
- **A shaft wins over the line**, as it does for every station
  (`early-power` 16.2). One with no shaft and a pole beside it is on the
  line exactly as built, so an old save's motor-driven mill is unchanged.
  Their work clocks (`power::WorkClock`) are the same record either way.
- **Their recipes lose the motor**:

  | Station | Takes |
  | --- | --- |
  | advanced blast furnace | 12 block:stone, 6 steel ingot, 4 cement, 2 wooden gear, 1 axle |
  | rolling mill | 8 steel ingot, 2 axle, 2 wooden gear, 4 block:stone |

  A recipe's inputs are config, not a save's: a queued job already took
  what it took.
- `advanced-smelting`'s "needs power from a hydro dam" becomes "needs a
  turning shaft": a water wheel's, a windmill's or a steam engine's. The
  owner's ladder holds (the furnace and oven first, then the mill at
  scale); what drives the mill is whatever turns.

### 8. Missions: a Steam branch

In `infrastructure_missions.ron`, branch `steam`, ids append-only:

| id | Mission | Parent | Objectives | Unlocks |
| --- | --- | --- | --- | --- |
| `steel` | Make steel | `shafts` | craft `recipe:coke` 2; craft `recipe:steel-ingot` 4 | `steam-boiler` |
| `fire` | Fire a boiler | `steel` | craft `block:steam boiler` 1; `drive boiler` 1 | `steam-engine` |
| `steam` | Raise steam | `fire` | craft `block:steam engine` 1; `drive steam` 1 | - |
| `roll` | Roll steel | `steel` | `drive rolling-mill` 1; craft `recipe:steel-plate` 4 | - |
| `charge` | A full charge | `roll` | `drive shaft-furnace` 1; craft `recipe:steel-charge` 1 | - |

`drive boiler` is a boiler seen steaming; `drive steam` an engine giving
power to a shaft network; `drive rolling-mill` and `drive shaft-furnace`
each of those on a shaft network with a source. Words in the locale file,
plain.

### 9. The look

Baked, by `tools/art/steam_props.py` into
`assets/models/props/steam_props.glb`: the boiler (a riveted drum on a
brick firebox with its door, and a chimney grown from the firebox's back,
one form), the engine's bed and cylinder, its flywheel as its own mesh so
it turns by a transform, and a smoke puff. Settlement textures (brick,
iron, stone, timber), smooth normals round the drum, the wheel and the
stack, the bands and rivets painted into the texture. Placed on their cells
by a desktop module under a root with `field_light::LitByField` and
`field_light::LitLikeTerrain`. Icons (16 px, outlined, as UI icons are) by
a committed script. How it looks is the desktop session's playtest.

### 10. Saves and multiplayer

- **New block codes only**, the next free after 103 when they are added
  (104 and 105 unless the trains' half takes them first; whichever lands
  second takes the next). An old save names neither and opens unchanged.
- One station row, recipes and missions appended; no good added; no record
  kind added (the boiler's fire is a `station` record, the smelters' clocks
  are `power-clock`).
- **No protocol change** (12 stays): firing is the station queue's request,
  the shaft network's share is published as today, and a joined game
  derives the same networks from the same blocks.
- One rule: `pbd_core::steam` and `pbd_core::power::shaft`, run by the host.

## Risks

- **A fire that cannot be throttled wastes coal** on an idle shaft. It is
  the simple rule; a damper is a later choice.
- **A bucket a firing** is a pack slot each, since a full bucket stacks to
  one. A feed pipe from an aqueduct is the later answer.
- **8 kW against 9 kW asked** by both smelters is a choice to run them on
  two engines or at 85%.
- **Smoke and the flywheel are unmeasured**: frame cost was not measured
  (cloud session).

## Decisions taken

- Steam power, coal power and advanced smelting now, mechanical, with no
  electricity: the owner's words (2026-12-04).
- The gate staying at 4 with steam ungated; no generator version 18; the
  fuel table and every number; firing as a station recipe; the engine as a
  shaft source and its split; the cap staying at 8 kW; the smelters on a
  shaft and their recipes; the Steam branch; the models: recommendation
  taken (ask only with screenshots).
