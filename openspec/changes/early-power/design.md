# Design: early power

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). Numbers
are first guesses to tune, not measurements of the game. Where nothing can
be compared side by side, the recommendation is taken (CLAUDE.md, "Ask only
with screenshots") and marked so. The owner's survey answers of 2026-11-29
are in 13.11 and design 14.

**Phase 4 is mechanical only (owner, 2026-12-04, design 16).** Windmills,
water wheels, shafts and gearboxes are phase 4's power. The dynamo, the
poles and wire, the electric appliances, motors and switches below are
built and kept, and wait for phase 5 behind `assets/config/phases.ron`.

## Context

- The starter tree (`starter-missions`) ends its mining branch at "The iron
  age": iron and copper ingots come from the forge (`mixed-ore`, 2 copper : 1
  iron : 1 tin per 4 ore).
- The town tree (`town-missions-tree`) builds the **grinder** (stone, planks,
  2 iron) and the **mixer** (`townsfolk` design 41). Both are stations whose
  recipes run on world time once queued.
- The wind at a place is `pbd_core::wind::wind_at` (the atmosphere's mean,
  sheared with height, with gusts); a river's flow is sampled by
  `log_drive`'s water query (`water-flow`).
- M20 (`industry-tiers`) has, at tier II, wind turbines rated 150 kW (cut in
  3 m/s, rated 12, cut out 25; on a rise: the cell 2 layers above every cell
  within 3) and a hydro dam (5 kW a percent of flow); and wire on wood poles
  4 cells apart, 2,000 kW a line.

## Goals / Non-Goals

**Goals**: a small tree that teaches mechanical power (the windmill), then
electric power (the water mill), lines and appliances, with the lesson that
power is used as it is made. **Changed 2026-12-04 (design 16):** phase 4
is mechanical only; the electric half waits for phase 5 behind a gate. It leads into M20's tier II without changing
any of its numbers.

**Non-Goals**: batteries or any storage (owner: "no battery storage for
awhile"); electric windmills (they come later, together with batteries:
the owner's G14 note, 13.11); a grid tier past this one; anything that
changes an existing world.

## Decisions

### 1. A branch of the infrastructure tree, gated by the iron age

**Changed 2026-11-27 (`infrastructure-missions`).** The owner asked "where
are missions for infrastructure and power", and power is one part of phase
4a's infrastructure. So these missions are not a tree of their own: they are
the **Power branch of the infrastructure tree** (`infrastructure-missions`
design 2), kept whole, every mission, recipe and number below unchanged. What
changed:

- **No own file, record or tab.** The missions are rows of
  `infrastructure_missions.ron`, saved in the `infrastructure_missions`
  record, shown on the INFRASTRUCTURE tab. The planned `power_missions`
  record is never written (nothing was built, so nothing migrates).
- **Where it hangs.** `gears` hangs off the infrastructure tree's "Build a
  grinder", and keeps the iron age as a hidden `after` gate across trees
  (`after: ["starter:iron"]`), since its axle needs an iron ingot. The
  infrastructure tree itself opens with the town tree's "A job from the
  board" (`infrastructure-missions` design 1).
- **The gates on the town tree's grinder and mixer** become gates inside
  the infrastructure tree, where the grinder and the mixer now are (the
  town tree's roads moved there, owner, 2026-11-27): `wind-grinder` and
  `motor-grinder` need no gate (the grinder is their ancestor),
  `motor-mixer` is `after: ["mixer"]`.
- **The two recipes the tree opened with** (`wooden-gear`, `axle`) open
  when the infrastructure tree opens.

As first drafted (2026-11-26): POWER was a third tree in the Missions screen,
its own file `power_missions.ron`, its own record `power_missions`, its own
tab, opened when the starter tree's `iron` ("The iron age") was done, with a
cross-tree `after` gate (`after: ["town:grinder"]`) for the grinder.

### 2. The tree (the infrastructure tree's Power branch)

The branch's parent is the infrastructure tree's `grinder`; where the table
says "(tree opens)" read "`grinder` (`starter:iron`)", for `town:grinder` read
no gate, and for `town:mixer` read `mixer` (decision 1).

A strict tree, as the starter tree's rules have it: one parent each (the
only line drawn), hidden `after` gates for extra needs, unlocks as rewards.
Objective kinds marked **new** are not raised by the game yet.

| id | Branch | Mission | Parent (after) | Objectives | Unlocks |
| --- | --- | --- | --- | --- | --- |
| `gears` | 0 Millwright | Cut gears | (tree opens) | craft 4 `wooden-gear`; craft 1 `axle` | `millstone`, `copper-wire`, `dynamo` |
| `millstones` | 0 Millwright | Dress millstones | `gears` | craft 2 `millstone` | `windmill` |
| `windmill` | 1 Wind | Raise a windmill | `millstones` | craft a windmill; set it on a rise (**new** kind `rise`) | `flour` |
| `grind` | 1 Wind | Grind grain | `windmill` | grind 12 wheat at the windmill (**new** kind `grind`) | `loaf` |
| `loaf` | 1 Wind | Bake a loaf | `grind` | cook 2 `loaf` at the campfire | `feed-mash` |
| `mash` | 1 Wind | Mash for the herd | `loaf` | grind 6 `feed-mash`; feed it to the herd 3 times | - |
| `wind-grinder` | 1 Wind | Stone by the wind | `windmill` (`town:grinder`) | set a grinder on the mill floor (**new** kind `drive`); crush 9 stone with it | - |
| `dynamo` | 2 Water | Wind a dynamo | `gears` | craft 8 `copper-wire`; craft a `dynamo` | `water-mill` |
| `water-mill` | 2 Water | Build a water mill | `dynamo` | craft a water mill; set it on flowing water (**new** kind `flow`) | `power-pole` |
| `turn` | 2 Water | Turn the wheel | `water-mill` | make 6 kWh at the mill (**new** kind `power`) | - |
| `poles` | 3 Lines | Set poles | `turn` | craft 4 `power-pole`; set 4 in a run from the mill (**new** kind `pole`) | `electric-lamp` |
| `line` | 3 Lines | String a line | `poles` | join the mill to a pole 12 cells away (**new** kind `line`) | `motor`, `bellows` |
| `lamps` | 3 Lines | Lamps on the line | `line` | light 3 lamps from the line at night | - |
| `sluice` | 3 Lines | When the wheel stops | `lamps` | shut the sluice at night (**new** kind `sluice`); see the lamps go out | - |
| `motor-grinder` | 4 Appliances | A grinder on the line | `line` (`town:grinder`) | fit a motor to a grinder; crush 20 stone on the line | - |
| `bellows` | 4 Appliances | Bellows at the forge | `motor-grinder` | fit bellows to a forge; smelt 4 ingots on the line | - |
| `motor-mixer` | 4 Appliances | A mixer on the line | `bellows` (`town:mixer`) | fit a motor to a mixer; mix 16 gravel on the line | - |

The **sluice** mission is the tier's lesson on purpose: there is no battery,
so shutting the wheel at night puts the lamps out at once.

### 3. Recipes, from the game's goods

New goods and blocks are proposals; every input is a good the game has.

| Code | Station | Secs | Inputs | Outputs |
| --- | --- | ---: | --- | --- |
| `wooden-gear` | workbench | 3 | 3 planks | 1 wooden gear |
| `axle` | workbench | 4 | 1 log, 1 iron-ingot | 1 axle |
| `millstone` | workbench | 6 | 2 block:stone, 4 stone | 1 millstone |
| `windmill` | workbench | 10 | 24 planks, 6 log, 4 rope, 4 wooden gear, 1 axle, 2 millstone, 6 fibre (thatch) | 1 block:windmill |
| `flour` | windmill | 6 | 3 wheat | 2 flour |
| `feed-mash` | windmill | 6 | 1 wheat, 1 turnip | 2 feed mash |
| `loaf` | campfire | 20 | 2 flour | 1 loaf |
| `copper-wire` | workbench | 2 | 1 copper-ingot | 4 copper wire |
| `dynamo` | workbench | 8 | 8 copper wire, 2 iron-ingot, 1 axle | 1 dynamo |
| `water-mill` | workbench | 10 | 20 planks, 4 log, 2 wooden gear, 1 axle, 1 dynamo, 8 block:stone | 1 block:water mill |
| `power-pole` | workbench | 2 | 1 log, 2 copper wire | 1 power pole |
| `electric-lamp` | workbench | 3 | 1 iron-ingot, 1 copper wire | 2 electric lamp |
| `motor` | workbench | 6 | 6 copper wire, 2 iron-ingot | 1 motor |
| `bellows` | workbench | 4 | 2 leather, 3 planks, 1 motor | 1 bellows |

- **Flour and the loaf.** A loaf is a dish with the flatbread's effect and
  twice its fill (`cooking.ron`, recommendation taken). The flatbread from
  wheat stays as it is.
- **Feed mash** is a feed for every kept animal (`husbandry.ron`'s feed
  list); fed mash, an animal's produce is ready in half its time for that day
  (recommendation taken).

### 4. The windmill: food, wind and a rise

- **Mechanical, not electric.** The windmill's shaft turns its millstones or
  a grinder set on its floor (one at a time). It is never on a line in this
  tier: electric wind is M20's turbine, tier II.
- **Footprint**: 1 cell, 4 layers tall, a timber tower on a fieldstone foot,
  four sails 9 m across that turn to face the wind. **Changed 2026-12-03
  (design 15.1):** the sails face where the player sets them, and the
  wind's direction counts.
- **On a rise**, M20's turbine rule: the cell stands 2 layers above every
  cell within 3, and the sails are clear of trees within 2 cells. Placing
  elsewhere is refused with "Needs higher ground" or "Trees in the way".
- **Wind**: the 10 m wind at the mill (`wind_at`, gusts in it). Below 3 m/s
  the sails stand; from 3 to 8 m/s the work runs at (v - 3) / 5 of its speed;
  8 to 20 m/s at full speed; above 20 m/s the sails are furled and stand.
  Recipes take `secs / share` of world time. Calm stops the queue, it does not
  empty it.
- **A grinder on its floor** runs on the shaft instead of by hand: the town
  grinder's recipes at the same wind share (and twice as fast at full wind,
  recommendation taken).

### 5. The water mill: hydro power by the river's flow

- **Placed** on a river cell whose surface flow is at least 0.4 m/s
  (`water-flow`'s flow sample), the wheel in the water, the house on the bank
  (2 cells, 2 layers). Placing on still water is refused: "Needs moving
  water".
- **Output**: `rated_kw * clamp(flow / full_flow, 0, 1)`, rated 6 kW at a
  flow of 1.2 m/s or more. A frozen river gives 0. Rain that raises the flow
  raises the output, as M20's dam does.
- **The sluice** (F at the house) lifts the wheel out of the race: 0 kW
  while shut. It is the only way to stop a mill short of breaking it. The
  sluice and the race under the wheel are the mill's own pieces, part of the
  mill house; no dug mill race feeds it. Civil works, which planned a mill
  race with a head gate, were dropped (owner, 2026-11-29: "I would get rid of
  civil works"), so the mill reads the river's own flow, as above.
- **Leads into M20**: 6 kW a mill against M20's 500 kW dam at full flow and
  150 kW turbine; the dam is the same rule (flow) at a step it needs.

### 6. Lines

- **Poles** are set 4 cells apart at most (M20's wood poles, the same
  model). A pole joins every pole within 4 cells; a mill, appliance or lamp
  joins a pole within 1 cell. One network per joined run.
- **Capacity**: 20 kW a light line (copper wire), far above what this tier
  makes, so it never limits here; M20's heavier wire on the same poles
  carries 2,000 kW later. No losses in this tier (recommendation taken).
- **Saved** as records: each pole a record naming its author; the network is
  derived from the poles and never saved.

### 7. No batteries: power is used as it is made

- **Each tick**, a network's supply is what its mills make that tick, and its
  demand is what its running appliances draw. Nothing is stored.
- **Supply at or above demand**: everything runs at full speed. **Below**:
  every appliance on the network runs at `supply / demand` of its speed, and
  every lamp dims to that share. **Zero**: everything stops, lamps go dark,
  queues wait (nothing is lost).
- One rule in `pbd-core`, run by the server in multiplayer, so every client
  sees the same lamps dark (CLAUDE.md, one authoritative implementation).

### 8. The first appliances (proposals)

| Appliance | Draws | What it does on power |
| --- | ---: | --- |
| Electric lamp | 0.1 kW | A light where it stands, in the cell light field like a lantern; dims with the share |
| Motor on a grinder | 2.0 kW | The grinder's recipes in half the time |
| Motor on a mixer | 2.5 kW | The mixer's recipes in half the time |
| Bellows on a forge | 1.5 kW | The forge's recipes in 0.6 of the time, coal as before |

One mill (6 kW at full flow) runs a motor grinder, a forge's bellows and
twenty lamps (5.5 kW); add the mixer and the line asks 8 kW of 6, so
everything on it slows to 75% and the lamps dim to match.
That is the shape on purpose: a second mill or a choice of what to run.

### 9. `assets/config/power.ron`, the proposed shape

```ron
(
    windmill: (
        cut_in_m_s: 3.0,      // sails stand below
        full_m_s: 8.0,        // full speed from here
        furl_m_s: 20.0,       // furled above
        rise_layers: 2,       // above every cell within rise_radius_cells
        rise_radius_cells: 3,
        tree_clear_cells: 2,
        grinder_speed: 2.0,   // a grinder on its floor at full wind
        shaft_kw: 3.0,        // its worth at full wind, for the readout only
        wind_mean_s: 60.0,    // the wind it turns on is a mean over this
    ),
    water_mill: (
        min_flow_m_s: 0.4,    // placement
        full_flow_m_s: 1.2,
        rated_kw: 6.0,
        flow_mean_s: 60.0,    // the flow it turns on is a mean over this
    ),
    line: (
        pole_reach_cells: 4,
        join_reach_cells: 1,
        capacity_kw: 20.0,
    ),
    network: (
        tick_s: 1.0,          // world seconds between ticks (decision 13.3)
        share_steps: 20,      // the share is published in twentieths
    ),
    appliances: [
        (code: "electric-lamp", draw_kw: 0.1),
        (code: "motor-grinder", draw_kw: 2.0, time_scale: 0.5),
        (code: "motor-mixer", draw_kw: 2.5, time_scale: 0.5),
        (code: "bellows", draw_kw: 1.5, time_scale: 0.6),
    ],
)
```

Validated at load: speeds ascending (`cut_in < full < furl`), every draw and
capacity positive and finite, every `time_scale` in (0, 1], `tick_s` and the
two means positive, `share_steps` at least 1. Zero is a valid
value, not a sentinel; nothing falls back silently.

### 10. Game text

Plain and short, from the locale file: "Needs higher ground", "Trees in the
way", "Needs moving water", "No wind", "No power", "Sluice shut". Help lines
as the mockup's cards have them ("Set the windmill on a rise. It needs the
wind.").

### 11. Saves

The branch's ids are in the infrastructure tree's record, append-only; no
world from before has them, so `gears` opens when "Build a grinder" and "The
iron age" are both done in that world, and a world that already has both
opens it on load (`infrastructure-missions` design 5 has the record). Mills, poles and appliances are
stored records naming their author. Nothing existing changes.

### 12. The mockup

M33 version 10:

- **POWER** (`#power`; from version 12 the INFRASTRUCTURE tab,
  `#infrastructure`, where this tree is the Power branch and `#power`
  redirects): the tree as the Missions screen shows it, with its
  bot run (Step and Play, off until pressed), opening partway through
  "String a line"; the RECIPES side tab lists each unlock with its inputs.
- **MILLS** (`#mills`): one 3D view, made when the tab first opens, stopped
  when it closes. A windmill on a rise and a water mill on a river joined by
  a pole line with lamps; by day, or at night lit by the line's lamps and the
  mills' windows, with a dim moon. The settlement set's textures (plank,
  timber, fieldstone, thatch, iron, grass, dirt) sampled nearest; sails, wheel
  and wire cloth from `tools/art/early_power_art.py`. Sails and wheel stand
  still until **Turn** is pressed; **Sluice** shuts the wheel and puts the
  lamps out (no batteries).
- Stand-in icons from `tools/art/early_power_icons.py`.
- **M20's EARLY GRID tab** (`docs/mockups/industry.html#early-grid`,
  2026-11-29, decision 13): the network of decision 13 working in one valley,
  a windmill on a rise, a water mill on a river and a pole line to a
  farmstead with a motor grinder, a motor mixer, forge bellows and a lamp
  row; Day and Night, a river-flow and a wind slider, Shut sluice and Calm,
  each appliance switchable, and the supply, demand and share readout. It is
  M20's power page, so the tier below its ladder sits on it (CLAUDE.md,
  "Update the existing artifact"). Screenshots in
  `docs/screenshots/early-automation/`.

### 13. How power works (2026-11-29)

The owner, 2026-11-29: "mockup stuff for rest of phase 4, propose how were
gonna do power stuff, and what kind of automations we cando". This section is
the power half; the automation half is its own change, `early-automation`,
built on this one. Everything below is recommendation taken (ask only with
screenshots) unless it quotes the owner; the open questions are at the end.
The mockup is M20's EARLY GRID tab (`docs/mockups/industry.html#early-grid`).

#### 13.1 Two kinds of power

- **Shaft power** is a turning axle. A mill's shaft drives what is built
  into it or set on its floor, and nothing further away. The windmill's
  shaft turns its millstones, or one machine set on its floor (decision 4).
  A shaft is never carried by a line, and there is no line shaft between
  buildings in this tier. **Changed 2026-12-03 (design 15):** shafts and
  gearboxes now carry a mill's turning between buildings, on a shaft network
  of their own; still never on the electric line.
- **Electric power** is the water mill's dynamo, carried by the line to
  appliances on it. Only the water mill makes electricity in this tier.
- Both use the same share rule (13.4), so a slow wind and a low river read
  the same way: everything driven runs at one share of its speed.

#### 13.2 The network

- **Nodes** are records: a water mill (a source), a power pole, and an
  appliance (a sink: a lamp, a motor on a station, bellows on a forge, a
  switch or lever from `early-automation`).
- **Joins**: a pole joins every pole within `pole_reach_cells` (4) of it,
  measured as hex distance between their cells, layer ignored; a mill or an
  appliance joins a pole within `join_reach_cells` (1). Two nodes in the same
  cell join. The wire is drawn between joined poles; it is not a record.
- **A network** is a connected set of nodes. It is derived, never saved: it
  is rebuilt with a union-find over the node records in the area whenever a
  node record is added or removed, in record-id order so the result is the
  same on every machine. Its id is the smallest record id in it.
- **Splits**: breaking a pole removes its record, and the union-find runs
  again. Each part is its own network from the next tick, with its own
  supply and demand. A part with no mill has supply 0: its appliances wait
  and its lamps go dark. Setting the pole again joins them back.
- **A lever** (`early-automation`) open on a pole is a pole that joins
  nothing past itself, so it splits the line the same way, by a player's
  choice instead of an axe.

#### 13.3 The tick

- The server runs `pbd_core::power::tick` once a world second
  (`tick_s`, 1.0) for every network in the loaded area. A network outside it
  is not ticked: its stations wait, as a station's queue already waits on the
  player. (World time only passes while the world is played.)
- Each tick: supply = the sum of its sources' output now; demand = the sum
  of its appliances' draw now (13.5); share = `min(1, supply / demand)`,
  rounded down to twentieths (`share_steps`, 20), and 1 when demand is 0.
- The share is the only thing a tick publishes. It changes the world's
  look and the stations' speed only when its twentieth changes, so a gust
  does not flicker the lamps.

#### 13.4 Supply from each mill

- **Water mill**: `rated_kw * clamp(flow / full_flow_m_s, 0, 1)`, 6 kW at
  1.2 m/s or more (decision 5). `flow` is the river's surface flow at the
  wheel's cell (`water-flow`'s sample), as a mean over `flow_mean_s` (60 s)
  so a ripple is not a brownout. Frozen water gives 0. The flow is derived
  from the world (the river and its rain), never saved.
- **The sluice** is the mill's one stored setting: open or shut, set with F
  at the mill house. Shut, the wheel is lifted out of the race and stands,
  and the mill gives 0 kW at once.
- **Windmill**: shaft only. Its share is the wind share of decision 4 from
  the 10 m wind at the mill (`wind::wind_at`), also as a mean over
  `wind_mean_s` (60 s): 0 below 3 m/s, `(v - 3) / 5` from 3 to 8, 1 from 8 to
  20, 0 above 20 with the sails furled. For the readout it is worth
  `shaft_kw` (3.0) at full wind, so a player can compare it with the line.
- **Line capacity**: a light line carries `capacity_kw` (20). Supply past it
  is not carried (share uses `min(supply, capacity)`). Three water mills on
  one light line reach it; that is the hint that M20's heavier wire exists.

#### 13.5 Demand and the share rule

- An appliance draws its `draw_kw` only while it works: a motor while its
  station has a job, bellows while the forge has one, a lamp while it is on.
  A station with an empty queue draws nothing.
- **Every appliance on a network runs at the same share.** A station's job
  advances `share` world seconds of recipe time per world second (a motor's
  `time_scale` applies on top); a lamp's light is its full light times the
  share; a motor at share 0 stops and its queue waits, losing nothing.
- No priority, no order, no appliance that takes its fill first. The player
  decides what runs by what is on the line: a lever, a daylight switch on the
  lamps (`early-automation`), or a second mill.
- **Worked example** (the EARLY GRID tab): one water mill at full flow (6.0
  kW) feeds a motor grinder (2.0), forge bellows (1.5), a motor mixer (2.5)
  and ten lamps (1.0): 7.0 kW asked of 6.0, so the share is 0.85 (17
  twentieths, rounded down from 0.857). The grinder's 4 s job takes 4 * 0.5 /
  0.85 = 2.35 s; every lamp burns at 85%. Turn the mixer off and the share is
  1. Shut the sluice and it is 0: the wheel stands, the lamps go out, the
  grinder stops with its job half done and finishes when the sluice opens.

#### 13.6 Stations on a shifting share stay derived

A station's queue is derived from world time (`farming-and-smelting`
decision 7, `station.rs`): nothing is written while a job runs. A powered
station keeps that with a **checkpoint**:

- when its network's share changes twentieth, the station's record gets one
  line: the world time, the job's work done so far, and the new share. Its
  progress after that is `done + share * (now - at)`, derived as before.
- The share is a function of stored records (mills, sluices, poles, levers,
  appliances and their switches) and derived inputs (the wind and the flow,
  means over a minute, from the seed and world time). So the checkpoint is a
  cache that keeps a load from replaying hours of ticks, not the only copy of
  anything: a lost checkpoint is recomputed from the records and the clock.
- The 60 s means and the twentieths keep this to a few lines a minute for a
  whole farmstead, written as one journal line per network (13.8).

#### 13.7 What the player sees

- **On a pole or a mill** (looking at it): one line, `Power 85%`, or `6.0 of
  7.0 kW` when held with the readout key; `No power` at 0; `Sluice shut` on
  the mill. Plain, from the locale file.
- **In a station's panel**: a power row under its queue, a bar and `Power
  85%`, or `No power`; for the windmill, `Wind 85%` or `No wind`.
- **In the world**: lamps dim with the share and go dark at 0; a motor's
  rollers, a bellows' stroke and the windmill's stones turn at the share; the
  water wheel stands when the sluice is shut or the river is still; the
  sails stand in a calm and are furled in a gale. The look follows the
  published share, so every client sees the same lamps dim.
- No HUD meter, no overlay and no number on screen while walking: the lamps
  are the meter (survey G13, 2026-11-29: recommendation accepted).

#### 13.8 Saves

- **Stored records** (each names its author, through the durable path the
  moment it is accepted): a mill (kind, cell, facing, the sluice), a pole
  (cell), an appliance fitting (the station it is on, or a lamp's cell), a
  switch or lever setting, and a station's checkpoint.
- **Derived, never saved**: the networks, their joins, supply, demand and
  share, the wind and the river's flow, the wire between poles.
- New record kinds only, absent from every world made before, so no save
  changes (CLAUDE.md, "Saved games survive every change"). A world opened
  before the Power branch has none of them and loads as it is.

#### 13.9 Multiplayer: one rule, the server's

- `pbd_core::power` (a new module beside `station.rs`) holds the union-find,
  the tick, the share and the checkpoint arithmetic, with no Bevy in it. The
  server (the host in single player) is the only caller that publishes a
  share. Clients receive `(network id, share in twentieths)` when it changes,
  and draw lamps, wheels and sails from it; they never compute a share that
  decides anything (CLAUDE.md, "one authoritative implementation").
- Placing, breaking or switching a node is a request the server accepts or
  refuses, as an edit is; the union-find runs on the server and the new
  shares go out on its next tick.
- The sails' and the wheel's turn are cosmetic and may run on each client
  from the derived wind and flow, with the share deciding only whether they
  turn.

#### 13.10 Handing over to M20's tier II

- **The same network, bigger nodes.** M20's wind turbine (150 kW) and hydro
  dam (5 kW a percent of flow) are new source rows in the same
  `pbd_core::power`; its substations and pylons are new pole rows with a
  longer reach. The tick, the share rule and M20's "every machine at N%"
  brownout readout are this rule unchanged.
- **The same poles, heavier wire.** M20's wire on wood poles 4 cells apart
  carries 2,000 kW; this tier's light line carries 20. Re-stringing a pole is
  an upgrade of its record (`wire: light` to `heavy`), not a new pole, so a
  farmstead's line is kept.
- **The windmill stays a mill in this tier.** The owner, 2026-11-29 (survey
  G14): "Power windmills will be used to generate electricity later, but
  because wind isn't as reliable as water it will need battery to store
  power". So electric wind (a power windmill, or M20's turbine) comes in the
  same later tier as batteries, and never before them; the food windmill
  keeps grinding beside it.
- **Storage waits.** No battery in this tier or in tier II's first rung
  (owner: "no battery storage for awhile"). When storage comes it is a source
  and a sink on the same network, and the share rule does not change.

#### 13.11 The owner's answers (survey, 2026-11-29)

1. **Brownout rule (G12)**: "Everything on the line gets the same share".
   13.5 stands as written.
2. **A power readout while walking (G13)**: left blank, so the
   recommendation is accepted: no readout; the lamps and the look-at line
   are the meter (13.7). (recommendation accepted)
3. **Windmill electricity in this tier (G14)**: "Shaft only", with the
   note, verbatim: "Power windmills will be used to generate electricity
   later, but because wind isn't as reliable as water it will need battery
   to store power". This tier stays shaft only (decision 4). The plan for a
   later tier: electric windmills come together with batteries, as a source
   and a storage on the same network, with the share rule unchanged
   (13.10).
4. **Power at town stage (G24)**, asked in `town-growth`: design 14.

### 14. What power does in a town (owner, 2026-11-29, survey G24)

The owner picked no option and wrote, verbatim: "Power allows people to be
able to cook food, run hot water, power conveyor belts. Idk we'll have to
bounce more ideas around for things that are like close to steam age but not
quite. Mass transportation will introduce coal and oil power and we'll have
all our vehicle, appliances, basic computing etc".

#### 14.1 The three uses, in this tier

| Appliance | Draws | What it does | Where it counts |
| --- | ---: | --- | --- |
| Electric stove | 1.0 kW while cooking | a cooking station: the campfire's dishes, cooked by the player as now, in 0.6 of the time and with no fuel; in a town house, the household's cooking | a player's kitchen; a town's houses (`town-growth`'s power want) |
| Hot water boiler | 1.5 kW while heating | a tank by a house or a bath house: hot water; in a Survival world a hot bath lifts cold stress (`survival-mode`'s heat and cold) | a player's house; a town's bath house and houses |
| Powered belt | 0.1 kW a cell while carrying | moves goods level or a little uphill (`early-automation` design 17) | any chain on the line |

- **Belts are pulled into phase 4 by this answer** (before it, every belt
  waited for phase 5). They are written up in `early-automation` design 17;
  this change only gives them their draw on the network.
- Both new appliances are stations or fittings on the network like the
  motor grinder (13.2), with their draw in `power.ron`'s `appliances` and a
  recipe each (design 3's table gains `electric-stove`: 4 iron-ingot, 2
  copper wire, 2 stone; `boiler`: 6 iron-ingot, 2 copper wire, 1 bucket).
  Recommendation taken (ask only with screenshots) for the numbers; the uses
  are the owner's.
- So one 6 kW mill runs a town's stoves at supper and its boilers in the
  morning, and the share says when it is not enough.

#### 14.2 Near-steam-age ideas to bounce around (proposals for the owner)

The owner asked to "bounce more ideas around for things that are like close
to steam age but not quite". **These are proposals only**, none is planned
or built until the owner picks:

- **An electric kiln**: bricks, pottery and glass from clay and sand, faster
  than a fire kiln.
- **A cold store or ice house**: a chilled room that keeps food, if food
  spoilage comes; or makes ice for a summer drink in a hot biome.
- **A lift or hoist**: a powered rope hoist up a mine shaft, a cliff or a
  tall building, carrying the player or a crate.
- **Lit signs and street lamps**: a town's streets and its inn sign lit from
  the line (street lamps are the town's lamp posts already).
- **A sawmill**: the saw bench grown into a mill house by a river, logs in
  from a log drive (`log-drives`) and planks out.
- **A water pump for a town tank**: a pump lifting well or river water to a
  tank on a tower, which feeds taps and troughs by gravity.
- **A fan or bellows**: a forge's bellows already (design 8); a fan for a
  mine's air, or a winnowing fan for grain.
- **A telegraph**: a wire between two towns' halls that carries a message
  (a trade order, a mission's news) along the pole line.

#### 14.3 What waits for phase 5

The owner: "Mass transportation will introduce coal and oil power and we'll
have all our vehicle, appliances, basic computing etc". So coal and oil
power, vehicles, the wider run of appliances and basic computing come with
phase 5, mass transportation. CLAUDE.md's roadmap puts coal and oil in phase
6 (the age of flight and industry); the main session updates CLAUDE.md, and
M20's power ladder (`industry-tiers`) follows whichever it settles on.

### 15. Shafts, gearboxes and a windmill that faces the wind (owner, 2026-12-03)

The owner, 2026-12-03, verbatim, with two Timberborn screenshots (wooden
gear boxes on stilts joined by wooden shafts, and a water wheel): "timber
born has these gear + wood tube that transfers energy, we could use
something like this to transfer energy to water pumps", then "windmills
subject to wind currents /speed/direction", then "yea, windmills can be
rotated for max efficiency". The context is the shipyard's dry dock
(`vehicle-yards`), which is now pumped out by hand or by mechanical power
from a windmill or a water mill.

What is the owner's: shafts and gear boxes carry a mill's turning to a
pump; the windmill's output depends on the wind's speed and direction; the
windmill can be turned to face the wind. **Everything else in this section
is recommendation taken (ask only with screenshots)**: the numbers, the
hex rules, the keys, the recipes, the loss and the cap. The mockup is M20's
SHAFTS tab (`docs/mockups/industry.html#shafts`), where the owner judges it.

This **replaces the last sentence of 13.1** ("A shaft is never carried by a
line, and there is no line shaft between buildings in this tier"): shaft
power now travels between buildings, on its own network of shafts and
gearboxes. It is still never carried by the electric line, and a shaft
network and a line network never join (the water mill's clutch, 15.4, is the
one place the two meet, and it picks one).

#### 15.1 The windmill faces a way

- **Facing** is a stored setting of the windmill: one of **twelve** ways,
  `facing` in twelfths of a turn from the cell's side 0 (the six sides of its
  cell and the six corners between them), so the worst a turned mill can be
  off the wind is 15 degrees (cos 15 = 0.966).
- **Placing.** The ghost's sails face the way the player looks, snapped to
  the nearest twelfth, so a player aims it by looking into the wind; Shift
  and the mouse wheel turn the ghost a twelfth at a time, as the wheel turns
  a stair or a blueprint's ghost in build mode (`building-planner` design 5).
  The brief's R and Shift+R are not used: R is the walk-or-fly key
  (`controls.rs`), and the game turns a ghost with the wheel already.
- **Turning it after.** The windmill's panel (F at the mill) gets a row
  `Facing` with two buttons, turn left and turn right, a twelfth each: the
  cap turns on its curb, as a tower mill's cap is turned by its tail pole.
  Each turn is one `power-mill` record line through the durable path,
  naming the player. The turn takes `turn_s` (2.0 s) of world time, during
  which the sails stand; nothing else changes. The same row shows where the
  wind is from and the facing share (15.2).
- **Old windmills.** A windmill set before this change has no facing in its
  record. It keeps the rule it was built with (sails that turn themselves to
  the wind, facing share 1) until a player first turns it in its panel,
  which writes a facing and from then on it is faced. No save changes and
  no mill a player built stops (CLAUDE.md, "Saved games survive every
  change").
- **Later, not this change:** a **tail vane** fitted to a windmill that
  turns its cap to the wind by itself, a twelfth at a time when the mean
  wind has moved past the next twelfth; a fitting (`power-fit`, `vane`)
  with its own recipe. Noted here so the facing record leaves room for it.

#### 15.2 The wind's direction, and the facing share

- **The wind already has a direction.** `pbd_core::wind::wind_at` returns a
  vector: the atmosphere's surface wind (`atmosphere`, one deterministic
  simulation with trade winds, a jet and moving storms, stepped once a
  second), sheared with height, with gusts. Its direction turns slowly with
  the weather systems and swings in a storm. Nothing needs adding to the
  weather model: the windmill reads the direction it already has, the same on
  every machine. If a playtest finds a place where the wind never turns,
  that is the climate, not a bug (a trade-wind coast is a good place for a
  mill).
- **Two means.** The windmill keeps its minute mean of the wind's speed (as
  built, 13.4) and adds a minute mean of the wind's level vector (its
  component along the ground, in the mill cell's own east and north), both
  over `wind_mean_s` (60 s). The speed mean gives the wind share as today;
  the vector mean gives the direction the wind is **from**.
- **The facing share** is `max(0, cos(a))` raised to `facing_exponent`
  (1.0), where `a` is the angle between the way the sails face and the way
  the mean wind comes from. Head on it is 1; 60 degrees off, 0.5; side on
  (90 degrees) or from behind, 0: the sails stand.
- **The windmill's share** is `wind share * facing share`, in twentieths
  (`share_steps`). It drives its own stones and a grinder on its floor as
  today (decision 4, "The windmill's floor"), and its worth on a shaft
  network is `shaft_kw * wind share * facing share` (3.0 kW at best).
- In calm air (a mean vector shorter than `cut_in_m_s`) the direction is
  undefined and the share is 0 anyway (below cut in).

#### 15.3 Shafts and gearboxes on the hex grid

- **A shaft** is a block: a wooden shaft through one cell, at one layer.
  It runs straight along one of its cell's **three axes** (a pair of
  opposite sides: 0 and 3, 1 and 4, 2 and 5), or **up** through the cell
  (a vertical shaft, joining the layer above and below). So a level run
  goes cell to cell along one of the six neighbour directions, centre to
  centre (2.833 m a cell); a run that turns needs a gearbox. Stored as
  `(cell, layer, axis 0..3)`; placing takes the axis nearest the player's
  view (or up when looking up or down), and the wheel turns the ghost to the
  next axis.
- **Pentagons.** The twelve pentagon cells have no opposite sides, so a
  level shaft cannot be set in one ("Needs a gearbox here"); a gearbox
  can, joining any of its five sides.
- **A gearbox** is a block. It joins whatever meets any of its six sides on
  its layer, and a vertical shaft above or below it. It is how a run turns
  to another hex direction, goes up or down a layer, or splits to two
  consumers.
- **How a gearbox looks and turns (2026-12-03, on the owner's notes on the
  mockup).** The owner: "I dont really understand how these gears work
  visually", then "the problem is that I can see, and they are
  intersecting", then "ideal gear setup: gears arranged in a hexagon
  pattern", then, on whether every side gets a gear, "just one attached to
  the shaft". Read as follows (the layout below is this reading;
  recommendation taken, ask only with screenshots, where it adds to those
  words):
  - **A hexagon round the cell.** A **crown wheel** lies flat in the middle
    on an upright axle (a vertical shaft, up or down, goes through its hub).
    Round its rim, a **pinion** faces each side **that has a shaft attached**
    (the owner's answer: no gear on a side with no shaft), on a short stub
    axle out through that side. Seen from above, the pinions sit 60 degrees
    apart, a hexagon like the cell's. Every pinion meshes the crown only;
    pinions never touch each other. A turn is shaft, pinion, crown, pinion,
    shaft; a split is one pinion driving the crown and the crown driving the
    rest.
  - **Gears that mesh, never pass through each other.** They are bevel
    gears whose cones share their apex at the cell's centre, at shaft
    height: the crown's half-angle and a pinion's add up to 90 degrees, and
    their pitch radii are in the ratio of their cogs (36 and 12 in the
    mockup), so the pitch cones touch along one line. A cog's height is set
    across that line with a 0.01 m clearance, a cog is narrower than a gap,
    and each pinion is phased so a cog of one sits in a gap of the other;
    with 36 cogs the six sides are 6 cogs apart, so one phase of the crown
    suits every side. Speeds are in the ratio of the cogs (a pinion turns 3
    times for the crown's once), so every shaft on the box turns at one
    speed and they stay meshed.
  - **The frame is the tower** (owner, 2026-12-04, on the first mockup's
    tall hexagonal frame: "This structure made sense. But the gears didn't
    connect"; on the low ring that replaced it: "The gear makes sense but now
    the structure doesnt"): six corner posts from the ground to a boarded lid
    under a shingle cap, a boarded deck below the shafts on which the crown's
    upright axle stands in a step bearing, open on every side so the gears
    show from the side and from above at an angle. A side with a shaft has a
    rail between its two posts and a notched pillow block on it: the shaft
    comes in through the middle of the opening, square to it, lies in the
    block and ends in its pinion; it never meets a post.
  - **Up and down: the drop (2026-12-04).** The owner: "Is there like an
    elevation transfer?", then, on the plan, "Sounds good". A gearbox's crown
    wheel stands on an upright axle, and that axle is the vertical shaft: two
    gearboxes stacked in one cell, two layers apart or more, are joined by it.
    The upper one's shaft goes down through a bearing in its deck (a hole and
    a collar), past a collar on beams where its lid would be, and stands on
    the lower crown's hub; both crowns turn with it, at one speed. The drop
    counts its layers as shaft cells and each gearbox costs its 3% (15.5).
    Its supports are the two towers, a bearing at most every 2 layers
    (`span_cells`). Recommendation taken (ask only with screenshots) for the
    layout; the owner's words are the elevation transfer.
  - **The mockup lets the owner build it** (owner, 2026-12-04: "Show mockup.
    Let me place pieces down"): M20's Shafts tab has a build mode with the
    rules of 15.3 and 15.4 (a level shaft on one of three axes, a turn or a
    height change through a gearbox, "Needs a support" past 2 cells, a pump
    house by the dock taking its shaft 1 to 3 layers up, a windmill in twelve
    facings), and derives the networks from what is placed, as the game
    would. Its bare water wheel (the mill's wheel without house or dynamo,
    shaft only, 6 kW) is a recommendation taken.
  - **Loss and recipe unchanged** (3% a gearbox, 15.5; 2 wooden gears and an
    axle). The baked model (task 5.10) is this layout, with a pinion added
    or taken away as shafts are joined or broken.
  - **Checked in the mockup**: the page runs a check (to the console) that
    no gear, axle, shaft, beam or post passes through another, and that
    each pair keeps a cog in a gap at seven phases of its turn, and that the
    gears clear the tower's deck, step bearing, lid, posts and rails; it
    reports none.
- **What joins.** A shaft joins the two cells along its axis (the two layers
  for up); a gearbox joins all eight of its faces; a source or a consumer
  has **one shaft socket**, a side of its cell named by its record (a
  windmill's is under it, through a gearbox at its foot or a vertical shaft
  down its tower; a water mill's is the landward end of its wheel's axle;
  the pump house's and a station's is the side the shaft meets). Two pieces
  join only if each reaches the other.
- **Supports.** A shaft must rest on something within `span_cells` (2)
  along its run: a solid block under a shaft cell, a **trestle** under it,
  a gearbox, or a source or consumer it joins. Otherwise placing it is
  refused, "Needs a support". A trestle is a block (a timber post with a
  bearing cap, one layer), stacked one on another up to the shaft, as the
  Timberborn screenshots show the stilts; a trestle carries nothing itself.
  The shaft lies in a half-round notch in a bearing block on the trestle's
  cross beam, never through the beam, and its iron bands sit on its skin.
  Breaking a support that leaves a shaft unsupported drops that shaft as an
  item (it is not left floating), and the network splits as 15.5 says.
- **Recipes** (workbench), from goods the game has:

| Code | Secs | Inputs | Outputs |
| --- | ---: | --- | --- |
| `wooden-shaft` | 3 | 1 log, 1 planks | 2 block:wooden shaft |
| `shaft-trestle` | 2 | 1 log, 1 planks | 2 block:trestle |
| `gearbox` | 6 | 4 planks, 2 wooden-gear, 1 axle | 1 block:gearbox |

  The gearbox's axle needs an iron ingot, so shafts sit after "The iron
  age", as the windmill does; they unlock in the Power branch with the
  windmill (`gears`, then a new mission `shafts`, "Run a shaft": set 6
  shafts and a gearbox joined to a mill; recommendation taken).

#### 15.4 Sources and consumers

- **The windmill** is a source when a shaft network reaches its socket:
  `shaft_kw * wind share * facing share`. Its own stones and a grinder on
  its floor then become consumers on that network (`millstones` 1.5 kW,
  `shaft-grinder` 2.0 kW while they have a job), so a windmill joined to a
  pump shares its wind between them by the share rule.
- **The water mill's wheel** drives its dynamo through a **clutch**, a
  stored setting of the mill beside its sluice, set in its panel: `Line`
  (the dynamo turns, the electric line gets `mill_kw` as today, and no
  shaft is driven) or `Shaft` (the dynamo stands, the line gets 0, and a
  shaft network joined to the axle's end gets the same `mill_kw`). A mill
  with no clutch in its record is at `Line`, so no existing line changes.
  The sluice still stops both.
- **Consumers** draw their `draw_kw` while they work, as appliances do
  (13.5): the **dock pump** (`vehicle-yards`) 2.0 kW while it drains;
  **millstones** 1.5; a **grinder** or **saw bench** fitted to a shaft (set
  with its side to a shaft's end or a gearbox) 2.0. A station joins either
  a shaft or the line, never both (a fitted motor wins, as a floor does
  today).
- **The pump house.** `vehicle-yards` gives the dock's pump a power input,
  a share from 0 to 1, and drains at `pump_cells_per_s * share`. A shaft
  network that reaches the pump house's socket feeds it that network's
  share; with no shaft, or a share of 0, the pump is worked by hand as
  `vehicle-yards` says. This change only supplies the share.

#### 15.5 The shaft network: one rule, like the line's

- **Nodes are records** (each names its author, through the durable path):
  every shaft, gearbox and trestle is a block edit; a windmill's facing and
  a water mill's clutch are lines in its `power-mill` record. **Networks are
  derived, never saved**: rebuilt by the same union-find as the line's
  (13.2), in record-id order, whenever a shaft-kind node is added or
  removed. A shaft network's id is its smallest record id. It never joins an
  electric network (a separate union-find over separate node kinds).
- **Losses.** Wood on wood rubs. A network's **efficiency** is
  `(1 - loss_per_cell) ^ shafts * (1 - loss_per_gearbox) ^ gearboxes` over
  every shaft cell and gearbox in it (0.5% a cell, 3% a gearbox): one number
  for the whole network, cheap and the same on every machine, so a long or
  twisty run costs, and a tidy one does not. It counts the whole network,
  not a path, so a spur nobody uses still costs a little; that is the hint
  to keep runs short.
- **The cap.** A wooden shaft and a gearbox each carry at most
  `cap_kw` (8.0); the network's delivered power is
  `min(supply * efficiency, cap_kw)`. Two water mills on shafts (12 kW) hit
  it: the hint that iron shafts come with M20's tier II (an upgrade of the
  same records, as the line's heavier wire is; not this change).
- **The tick and the share** are 13.3's, unchanged: once a world second,
  supply over demand, capped at 1, rounded down to twentieths, 1 when
  nothing draws; every consumer runs at that share; the published share
  moves the look only when its twentieth changes; a powered station's
  checkpoint is 13.6's. The server alone publishes a share (13.9); a shaft
  network's share goes out as an electric one's does, `(network, share)`.
- **What turns.** Every shaft and gear on a network turns together (they are
  geared together), at a speed set by the supply: they turn whenever a
  source turns, loaded or not, and stand when nothing drives them. So
  shafts move because the wind and the river move them.
- **Worked example** (the SHAFTS tab): a windmill at 10 m/s, faced 30
  degrees off the wind (facing share 0.866): 3.0 * 1 * 0.866 = 2.6 kW. A
  water mill at 1.2 m/s on its clutch's Shaft: 6.0 kW. The network has 10
  shaft cells and 3 gearboxes: efficiency 0.995^10 * 0.97^3 = 0.951 * 0.913
  = 0.868. Delivered: 8.6 * 0.868 = 7.46 kW, under the 8 kW cap. The dock
  pump asks 2.0: share 1, it drains 4 cells a second. Water mill off, the
  wind down to 6 m/s (wind share 0.6) and the mill 60 degrees off (0.5):
  3.0 * 0.6 * 0.5 * 0.868 = 0.78 kW for 2.0 asked, share 0.35 (7
  twentieths, from 0.39), and the pump drains 1.4 cells a second. Turn the
  mill head on to the wind: 1.56 kW, share 0.75, 3 cells a second.

#### 15.6 What the player sees

- **Looking at a shaft or gearbox**: one line, `Turning 85%`, or `Still`;
  held with the readout key, `7.5 of 2.0 kW`. At the windmill, `Wind 85%`
  and the facing share, `Facing 87%`; `Side on` when it is 0. At the pump
  house, `Pump 85%`, or `By hand`. Plain, from the locale file.
- **In the windmill's panel**: the facing row (turn left, turn right), a
  small wind rose with where the wind is from, and the two shares.
- **In the world**: the shafts and gears turn at the network's speed; the
  sails at the windmill's share; the dock's water falls as the pump works.
  No HUD meter (G13).
- **Game text** (the locale file): "Needs a support", "Needs a gearbox
  here", "Turning {share}%", "Still", "Facing {share}%", "Side on", "By
  hand", "Clutch: line", "Clutch: shaft", "Turn left", "Turn right".

#### 15.7 `power.ron`, the new rows

```ron
    windmill: (
        // ... as before, and:
        facing_steps: 12,       // ways a windmill can face: twelfths of a turn
        facing_exponent: 1.0,   // facing share = max(0, cos a) ^ this
        turn_s: 2.0,            // world seconds a turn of the cap takes
    ),
    shaft: (
        loss_per_cell: 0.005,   // a shaft cell's share lost to rubbing
        loss_per_gearbox: 0.03, // a gearbox's
        cap_kw: 8.0,            // what a wooden shaft or gearbox carries
        span_cells: 2,          // a shaft rests on a support this near
    ),
    // consumers on a shaft, kW while working
    appliances: [ ...,
        (code: "dock-pump", draw_kw: 2.0),
        (code: "millstones", draw_kw: 1.5),
        (code: "shaft-grinder", draw_kw: 2.0, time_scale: Some(0.5)),
        (code: "shaft-saw", draw_kw: 2.0, time_scale: Some(0.5)),
    ],
```

Validated at load as the rest: `facing_steps` 4 to 24 and even,
`facing_exponent` above 0, both losses in [0, 1), `cap_kw` and `turn_s`
positive and finite, `span_cells` at least 1. Zero is a valid loss.

#### 15.8 Saves and multiplayer

- **New record kinds and fields only**: shaft, gearbox and trestle blocks
  (new block codes, after the ones in use when they are built); a windmill's
  `facing` and a water mill's `clutch` as optional fields in `power-mill`,
  absent meaning "as before" (15.1, 15.4). A world from before has none of
  them and loads as it is.
- **Multiplayer**: placing, breaking, turning a windmill and setting a
  clutch are requests the server accepts or refuses, as a sluice is
  (`Request::Sluice` gains siblings in the next protocol). The union-find,
  the facing share, the efficiency and the share are `pbd_core::power`, run
  by the host; clients draw from the published share.

### 16. Phase 4 is mechanical only (owner, 2026-12-04)

> **Steam joins the shafts (2026-12-04, `steam-and-coal-power`).** The
> owner: "no electrical stuff yet, still mechanical, but steam adds a layer
> of efficiency to that which is dependent of water or wind". A steam
> engine beside a fired boiler is a third shaft source, beside the windmill
> and the water wheel, and the rolling mill and the advanced blast furnace
> are shaft consumers. The 8 kW a wooden shaft carries is unchanged. The
> rule and its numbers are that change's (`pbd_core::steam`, `steam.ron`).

The owner, 2026-12-04, verbatim: "Merge current pr, then implement the new
power system. Move electromagnetic energy to phase 5. And the wires and
pylons with it. Phase 5 will also deal with coal energy as well. Phase 4
only mechanical energy".

"The new power system" is design 15 (shafts, gearboxes and a windmill that
faces the wind), built now. What is the owner's: phase 4 has mechanical
energy only; electricity, its wires and its pylons move to phase 5; coal
power arrives in phase 5 too. **Everything else in this section is
recommendation taken (ask only with screenshots)**: which piece counts as
electric, how each phase 4 machine is driven, the gate and its file, the
new missions and the recipes.

This section **replaces** the parts of designs 2, 3, 5 to 8, 13 and 14 that
put electricity in phase 4. Those sections stay as the record of what was
built, and their code stays (16.4); what a new world plays in phase 4 is
this section.

#### 16.1 What moves to phase 5

Each is built, tested and kept in the code; none is deleted. Coal power
arrives in phase 5 beside them.

- the water mill's **dynamo**, and so the water mill itself (its recipe
  takes a dynamo) and its clutch (15.4): phase 4's water power is the
  **water wheel** (16.2);
- **copper wire**, **power poles** and the wire between them;
- the **electric lamp**, the **electric stove** and the **boiler**;
- **motors**, and the **bellows** (its recipe takes a motor);
- in `early-automation`: the **belt drive on the line**, the **electric
  fence**, the **daylight switch** and the **lever** (both are electric
  only: they route a line and nothing else);
- the missions that teach them (16.5);
- `town-growth`'s power want at the town stage (a line into the claim);
- `advanced-smelting`'s rung 2 (the advanced blast furnace and the rolling
  mill run on the line): it is mass transit's, phase 5, and runs when
  phase 5's electricity opens.

The share rule, the union-find, the tick, the work clock and the server's
authority (design 13) are not electric: the shaft network runs on the same
ones.

#### 16.2 How each phase 4 machine is driven

| Machine | Drive in phase 4 | Row in `power.ron` |
| --- | --- | --- |
| The windmill's stones (flour, feed mash) | the windmill's own shaft, as built; on a shaft network they are a consumer | `millstones`, 1.5 kW |
| Grinder | by hand; on a windmill's floor (as built); or beside a shaft's end or a gearbox | `shaft-grinder`, 2.0 kW, half the time |
| Mixer | by hand; or beside a shaft's end or a gearbox | `shaft-mixer`, 2.5 kW, half the time |
| Saw bench | beside a shaft's end or a gearbox (it has no hand mode) | `shaft-saw`, 2.0 kW |
| Dock pump (`vehicle-yards` 16) | by hand; or a shaft network that reaches the pump house | `dock-pump`, 2.0 kW |
| Belt | a belt drive beside a shaft's end or a gearbox | `shaft-belt`, the belt's own 0.1 kW a cell |
| Noria, fish trap | the river's current, as built | none |
| Chute, hopper, bin, feed hopper, flume, aqueduct and its boats | gravity and water, as built | none |
| Hired hand | wages, as built | none |
| Forge | by hand: bellows wait for phase 5 with the motor their recipe takes | none |

- **Sources.** The **windmill** (design 15.4), and the **water wheel**: a
  new block, the mill's wheel on a timber frame with no house and no
  dynamo, set on a bank beside moving water by the water mill's own site
  rule ("Needs moving water"), shaft only, `rated_kw` 6.0 at `full_flow_m_s`
  as the mill's wheel is (the mockup's bare water wheel). It has no sluice
  and no clutch. Recipe `water-wheel` (workbench, 10 s): 16 planks, 4 log,
  2 wooden gear, 1 axle, 4 block:stone.
- **A shaft-driven belt stays in phase 4.** The owner pulled belts into
  phase 4 on 2026-11-29 ("power conveyor belts") and now says "only
  mechanical energy"; a rope-and-slat belt turned from a line shaft is
  mechanical, so the belt stays and only its drive changes: the belt
  drive's recipe loses its copper wire (2 iron ingot, 2 wooden gear, 1
  axle) and the drive takes its share from the shaft network that reaches
  it. A belt drive on a line (an old save's) keeps running on the line.
  **Recommendation taken (ask only with screenshots).**
- **Shaft or line.** A station, a belt drive or a saw bench that a shaft or
  gearbox reaches is on the shaft network; otherwise it is on the line if a
  pole reaches it. A fitted motor still wins over a shaft, as it does over
  a floor (design 15.4). Old saves have no shafts, so nothing in one
  changes network.
- **A shaft-driven station needs no fitting.** Setting a grinder, a mixer
  or a saw bench with its side to a shaft's end or a gearbox drives it; it
  joins with an empty queue, as a grinder joins a floor ("Fittings", the
  windmill's floor).

#### 16.3 Design 15 as it is built

Design 15 stands. Where the mockup (M20's Shafts tab, version 13, its
build mode) and the hex world need a choice, it is made here:

- **Sides.** A cell's sides are `roads::ring(cell)` (its neighbours in
  turn, counter-clockwise), side `k` toward `ring[k]`. A level shaft's axis
  `a` (0 to 2) joins sides `a` and `a + 3`. Two pieces in neighbouring
  cells join when each offers the side toward the other at one layer and
  one of them is a shaft or a gearbox (the mockup's `joins`).
- **Four shaft blocks.** A block carries no setting, so a shaft's axis is
  its block: `wooden-shaft` set along axis 0, 1 or 2, or upright. One good
  (`wooden-shaft`); the axis is taken from the view when it is set, and
  breaking any of them gives the good back.
- **The drop.** Two gearboxes in one cell, two layers apart or more, with
  nothing an edit placed between them, are joined by the upper one's
  upright axle (15.3), the layers between counted as shaft cells. An
  upright shaft block joins the block above and below it the same way.
- **Sockets.** The windmill takes a shaft or a gearbox on any side, one
  layer above its foot (the mockup's `sockL`); the water wheel and the
  water mill on any side at their own layer; the pump house on any side, 1
  to 3 layers over its foot.
- **Refusals.** "Needs a gearbox here" (a level shaft in a pentagon, and a
  level shaft set across the end of another: a turn needs a gearbox);
  "Needs a support" (no solid block under it, trestle, gearbox, source or
  consumer within `span_cells` along its run).
- **A support broken later.** A shaft left with no support within its span
  joins no network and stands still, shown `Needs a support` when looked
  at, until a trestle is set. It is not dropped as an item (15.3 said
  dropped): a derived rule needs no world process to take a block a player
  set. **Recommendation taken.**
- **The cap turning.** A turn is one `power-mill` line with the new facing
  and the world second it was asked at; for `turn_s` after it the windmill
  gives nothing.
- **Loss, cap, share, tick**: exactly 15.5.

#### 16.4 The gate: one file, nothing deleted

`assets/config/phases.ron` (new, validated) says which roadmap phase the
build plays and what waits for a later one:

```ron
(
    // The roadmap phase this build plays (CLAUDE.md, "The first game loop").
    now: 4,
    later: [
        (
            phase: 5,
            // Recipes not offered until then.
            recipes: ["copper-wire", "dynamo", "water-mill", "power-pole",
                      "electric-lamp", "motor", "bellows", "electric-stove",
                      "boiler", "daylight-switch", "lever", "electric-fence"],
            // Missions not shown or counted until then.
            missions: ["dynamo", "water-mill", "turn", "poles", "line",
                       "line-lamps", "sluice", "motor-grinder", "bellows",
                       "motor-mixer", "daylight"],
            // Town wants not posted until then.
            wants: ["power"],
        ),
    ],
)
```

- **Setting `now: 5` re-enables all of it**; no code changes with it.
- **A later recipe** is not offered at its station, unless the world
  already holds what it makes (an item carried, a block placed) or a
  mission done in that world opened or crafted it: the missions' own rule
  for a world from before a tree (`missions::Chain::recipe_open`). So a
  save that has poles can still make poles.
- **A later mission** is left out of the tree and never counted. One
  already done stays done in the world's record, and its coins were paid
  once under its key (`infrastructure::paid_key`), never again; the tree
  shows it again in phase 5 ("As built").
  One part done keeps its counts in the record for phase 5. A mission that
  needed a later one is given a mechanical parent in the file (16.5).
- **Nothing placed is touched.** The blocks, records, networks, tick,
  models and requests of designs 4 to 14 are unchanged: a mill's dynamo
  makes its kW, poles join, lamps light, a stove cooks and a boiler heats,
  belts and fences draw, exactly as built; each can be picked up and set
  again. An app test opens an old save with a dynamo line, poles, a lamp
  and a stove and finds them running unchanged.

#### 16.5 Phase 4's Power and Automation branches

Ids are append-only; the later ones stay in the file behind the gate.

| id | Mission | Parent | Objectives | Unlocks |
| --- | --- | --- | --- | --- |
| `gears` | Cut gears | `grinder` | as built | `millstone` (and, behind the gate, `copper-wire`, `dynamo`) |
| `millstones`, `windmill`, `grind`, `loaf`, `mash`, `wind-grinder` | as built | as built | as built | as built |
| `face-wind` (new) | Face the wind | `windmill` | turn a windmill in its panel (`drive facing`) | `wooden-shaft`, `shaft-trestle`, `gearbox` |
| `shafts` (new) | Run a shaft | `face-wind` | join 6 shafts and a gearbox to a mill (`drive shaft`) | `water-wheel` |
| `water-wheel` (new) | Set a water wheel | `shafts` | craft a water wheel; set it on moving water (`flow water-wheel`) | - |
| `shaft-work` (new) | Put it to work | `shafts` | drive a pump, a saw bench, a grinder or a mixer from a shaft (`drive pump|saw|shaft-grinder|shaft-mixer`) | - |
| `hopper` | Fill the hopper | `windmill` (was `line`) | as built | as built |
| `noria` | Lift the water | `gears` (was `water-mill`) | as built | as built |
| `chute`, `aqueduct`, `boats`, `belt`, `feeder` | as built | as built | as built | as built |

Behind the gate until phase 5: `dynamo`, `water-mill`, `turn`, `poles`,
`line`, `line-lamps`, `sluice`, `motor-grinder`, `bellows`, `motor-mixer`,
`daylight`.

#### 16.6 `power.ron`, the rows this adds to 15.7

```ron
    appliances: [ ...,
        (code: "shaft-mixer", draw_kw: 2.5, time_scale: Some(0.5)),
    ],
```

`shaft-saw` has no `time_scale` (the saw bench's recipe time is its own,
as built). The belt on a shaft draws `automation.ron`'s belt row.

#### 16.7 Saves and multiplayer

- New block codes after the ones in use (97 to 103: the shaft's four, the
  gearbox, the trestle, the water wheel), new optional fields in
  `power-mill` (`facing`, `turned_s`, `clutch`), and a protocol bump for
  `Request::Facing` and `Request::Clutch`; a shaft network's share goes out
  in `ToClient::Power` as a line's does, the networks' ids being record ids
  on both and never shared between the two kinds.
- No record kind, block or mission id is removed or renamed.

## As built (2026-11-29)

Tasks 1.1, 1.2 and 2.1 to 2.7 are built and unit tested in a cloud session
(no GPU, no playtest); the world side (tasks 3.1 to 3.3) is built and waits
on the desktop session's playtest. Frame cost was not measured. Where the
build departs from the design it is a recommendation taken (ask only with
screenshots), listed here.

- **One rule, `pbd_core::power`.** The config (`power.ron`, design 9, with
  the stove's and the boiler's rows), the wind share, the rise rule, the
  water mill's kW, the sluice record, the union-find, the tick, the share in
  twentieths, the work clock and its recompute, the appliances' draw. The
  host's tick is `pbd_app::power::tick`; the server publishes with
  `Server::publish_power` and `ToClient::Power`, a joined game reads the
  shares it was sent and never computes one. Recommendation taken (ask only
  with screenshots).
- **Protocol 6, not 5.** 5 was taken by `player-character`'s seat while this
  was built, so `Request::Sluice`, `Refusal::NoMill` and `ToClient::Power`
  are protocol 6 (minimum 6). Recommendation taken (ask only with
  screenshots).
- **Nodes are blocks.** The windmill, the water mill, the power pole, the
  electric lamp, the electric stove and the boiler are blocks (codes 52 to
  57, clear of Survival's 48 to 51), placed from the pack like a station;
  each node's record id is its cell and layer, as a station's is. The
  networks are derived from the edits whenever their revision moves. The
  sluice is a `power-mill` record and a powered station's checkpoint a
  `power-clock` record: hyphenated, since a world author's token (the clock
  is written by the `power` process) takes words only. Recommendation taken
  (ask only with screenshots).
- **The water mill is one cell.** It stands on the bank, its wheel turned to
  the moving water beside it; its flow is the fastest fresh water in its
  cell or a neighbour's, at its layer or the one under, sampled each tick
  and meaned over a minute. A frozen river is not told apart yet (its flow
  is what the water says). Recommendation taken (ask only with
  screenshots).
- **The windmill's rise is checked, its trees are not.** "Needs higher
  ground" is the core's rule over the fine set's columns; the core's "Trees
  in the way" rule exists and is tested, but the game does not yet read the
  generated trees round a placement. Recommendation taken (ask only with
  screenshots).
- **The windmill is a station.** It grinds `flour` (3 wheat, 6 s) on a work
  clock that runs at its wind share; it joins no network. The grinder on its
  floor, feed mash and its herd effect are not built.
- **A powered station runs on a work clock.** The stove (the campfire's
  dishes, the kitchen's panel, 0.6 of the time, no fuel) and the boiler
  (`hot-water`: a water bucket heated to a bucket of hot water in 90 s, the
  bench panel) keep their queues on `power::WorkClock`: one checkpoint line
  when the share moves, the queue's own rules unchanged, fed the clock in
  place of world time. A network out of the mill's sight gives no supply, so
  its stations wait. The Survival hot bath that lifts cold stress is not
  built (the `hot-water` good is its hook). Recommendation taken (ask only
  with screenshots).
- **Lamps are the meter.** An electric lamp is a light (`Material::LAMPS`'s
  eighth), dark with no power and at its share of a street lantern's level
  (13) on the line, relit when its level moves; the column pass draws no
  body for it and a baked lamp stands in its cell. The look-at line reads
  `Power 85%`, `No power`, `Sluice shut`, `Wind 85%` or `No wind`; held with
  left Alt, `6.0 of 7.0 kW`. No HUD readout (G13). A power row inside the
  station panels is not built; the look-at line carries it.
- **The models are baked** by `tools/art/power_props.py`
  (`assets/models/props/power_props.glb`) in the settlement textures and
  three drawn by `tools/art/early_power_art.py --game` (sailcloth,
  millwheel, copperwire); the sails turn about their hub and the wheel about
  its axle by a transform, at the share. The wire is the one mesh made in
  code: a sagging tube between joined poles and from a pole to the mills and
  appliances it holds. The power pole is solid.
- **Not built here.** The Power branch of the infrastructure tree (task 1.3:
  `infrastructure_missions.ron` waits on `infrastructure-missions`); motors
  and bellows fitted to a grinder, a mixer or a forge (their goods, recipes
  and `power.ron` rows are in, the fitting is not); the belt (the tick takes
  any load by node id, which is `early-automation`'s hook).
- **Not moved into `openspec/specs/`.** The requirements are proven by
  tests, but the change stays unarchived until the owner has played it, as
  the phase changes do.

### Fittings, the floor and feed mash (2026-12-01)

What "drive" needs, written before the code (owner, 2026-12-01: "finish
building those features"). Recommendation taken (ask only with screenshots)
throughout.

- **A fitting is a record, not a block.** Using a held `motor` on a grinder
  or a mixer, or held `bellows` on a forge, fits it: the item leaves the
  hand and a `power-fit` record (id = the station's record id, schema 1,
  body `{ fit: "motor" | "bellows" }`) is stored on the durable path under
  the player. The core's `power::fit_code(material, fitting)` is the one
  rule: motor on grinder is `motor-grinder`, motor on mixer `motor-mixer`,
  bellows on forge `bellows`; anything else is refused ("Does not fit").
  A station already fitted, or with a job in hand, refuses ("Already
  fitted", "Busy") so no running queue changes clock mid-job. Records are
  never removed, so a fitting stays with its cell: break the grinder and
  set a grinder there again and it is still fitted (nothing drops, nothing
  is duplicated); a different station set in the cell is not driven by it.
  A joined player is not offered the fitting yet (it would need a
  `Request::Fit` and protocol 8); F opens the panel as before.
- **A fitted station is an appliance node.** `power::nodes_of_fitted(edits,
  records)` adds it to the network as `NodeKind::Appliance`; it joins a pole
  in reach as any appliance, draws its `power.ron` row while it has a job,
  and its queue runs on the work clock at `1 / time_scale` times the share
  (twice the hand's speed for a motor, 1 / 0.6 for bellows). At share 0 it
  waits, losing nothing (13.4). An unfitted grinder or mixer is the hand's,
  as today (`early-automation` A2); a fitted one is `Drive::Electric`.
- **The windmill's floor.** A grinder set in a cell next to a windmill, on
  its layer, is on its floor (`power::on_floor`): its recipes run on the
  windmill's wind share at `grinder_speed` (2.0), and it joins no network.
  One grinder a windmill: the lowest record id wins. A grinder both fitted
  and on a floor runs on its motor. A grinder joins the floor with an empty
  queue (a queue started on world time does not move onto the shaft's
  clock under its jobs); once its clock is written it stays on it.
- **The forge's queue** is read on its work clock (`station_now`), as the
  bench and the kitchen's are, so bellows speed it; an unfitted forge's
  clock is world time, as before.
- **Events.** `missions::infrastructure::events::power_seen` raises `drive
  grinder` | `drive mixer` | `drive bellows` once for each station first
  seen driven (fitted, or on a floor) after the first look, as it does for
  rise and flow; so "Stone by the wind", "A grinder on the line", "Bellows
  at the forge" and "A mixer on the line" are live. (The first two both
  count `drive grinder`; "Stone by the wind" comes first in the tree.)
- **The models.** `tools/art/power_props.py` bakes a `motor` (an iron
  drum, its copper windings painted in the copper-wire texture, a belt
  pulley) and `bellows` (planked boards with a leather bag between, in the
  settlement planks and the leather texture), lit as the terrain is. The
  game sets the fitting's model on the side of its station; the motor's
  pulley and the bellows' boards move by a transform at the share.
- **Feed mash.** `feed-mash` is a good (stack 32, its icon from
  `tools/art/early_power_icons.py --game`) and a windmill recipe, 1 wheat
  and 1 turnip to 2 feed mash in 6 s (decision 3). The windmill's work
  counts `grind <input>` and now `grind <output>` too, so "Mash for the
  herd" counts its 6 mash. Its herd effect (produce in half the time on a
  day it is fed) is not built: the feed list in `husbandry.ron` takes it in
  a later step.
- **Multiplayer.** The power tick, the fittings' events and the windmill's
  work are the host's (13.9). A joined player's own infrastructure tree is
  fed today only by what that player's game raises itself (crafting,
  placing); the host-side kinds (`rise`, `flow`, `pole`, `line`, `sluice`,
  `power`, `drive`, `grind`, `auto`) reach the host's tree only. Feeding a
  joined player's tree needs the server to carry a per-player mission path
  for the infrastructure tree, which it does not have (it counts crew
  missions only): written up in `infrastructure-missions` design, "Joined
  players", not built.

### As built: shafts, a faced windmill and the phase gate (2026-12-04)

Designs 15 and 16 are built and unit tested in a cloud session (no GPU, no
playtest). How any of it looks or plays is for the desktop session's
playtest; frame cost was not measured. Where the build departs from the
design it is a recommendation taken (ask only with screenshots), listed
here.

- **One rule, `pbd_core::power::shaft`.** The pieces, the joins, the
  supports, the refusals, the union-find, the efficiency, the cap and the
  tick, with no Bevy in it; the facing, the turn and the clutch are in
  `pbd_core::power` beside the sluice. The host's tick
  (`pbd_app::power::tick`) runs both networks and publishes one set of
  shares; a joined game derives the same shaft networks from the same
  blocks and reads the share it was sent.
- **Blocks 97 to 103**: `WoodenShaft0`, `1`, `2` (the three level axes),
  `WoodenShaftUp`, `Gearbox`, `ShaftTrestle`, `WaterWheel`. One good makes
  all four shafts and breaking any gives it back (`accept::yield_of`). A
  trestle is a solid block and no network piece: it only holds a shaft up.
- **The shaft's axis comes from the view when it is set**, upright when the
  player looks steeply up or down. There is no ghost to turn with the wheel
  (design 15.1 and 15.3 said the wheel turns the ghost): the game places a
  block with no preview today. The same for a windmill: it faces the way
  the player looks, snapped to a twelfth, and is turned after in its panel.
- **The windmill's facing row** is two plaques in its panel (Turn left,
  Turn right) and a third that reads `Facing 87%`, `Side on`, or its wind
  on a windmill never turned. The small wind rose is not built. A windmill
  never turned keeps a facing share of 1; its first turn starts from side
  0.
- **A faced windmill turns whole**, tower and cap together, a twelfth in
  `turn_s`: its tower is round, so this reads as the cap turning without a
  second model. Its sails stand while it turns.
- **The windmill on a shaft network** gives it `shaft_kw` times its share,
  and its own stones draw `millstones` (1.5 kW) while they grind, at the
  network's share. A grinder on its floor runs at that same share and adds
  no draw of its own (15.4 gave it `shaft-grinder`'s).
- **The drop** joins two gearboxes in one cell two layers apart or more
  with no shaft piece between them; what else stands between is not read.
  The mockup's "Two gearboxes at most" and "Too close" refusals are not
  built: two gearboxes one layer apart simply do not join.
- **The pillow block stands on the deck.** A gearbox's shaft lies in a
  saddle on its deck, not on a rail between two posts (15.3): the planet's
  cells are not perfect hexagons, so a side is up to five degrees off the
  tower's posts and a rail would pass through one. The saddle, the stub
  axle and the pinion stand at the side's own direction; each pinion is
  phased to the crown at its own angle, so every one meshes.
- **All crowns turn one way.** Two gearboxes on one shaft would turn
  opposite ways; the game turns every crown the same way and each pinion
  from its own crown, which shows only as a shaft's bands turning the
  other way at one end. Shafts and gears turn at a speed set by what the
  network's sources make, and stand when nothing drives them.
- **A shaft with no support stands still** and reads `Needs a support`; it
  is not dropped as an item (design 16.3).
- **The bake** is `tools/art/shaft_props.py`
  (`assets/models/props/shaft_props.glb`): the shaft and its iron bands,
  the upright shaft, the saddle with its half-round notch, the trestle, the
  gearbox's tower, lid and shingle cap, the crown wheel (36 cogs) and a
  pinion (12) as a bevel pair whose pitch cones share their apex, and the
  water wheel's frame and axle, in the settlement set's timber, boards,
  plank, shingle and iron. Its `--check` proves no crown cog is inside a
  pinion's body or cog at seven phases. The water wheel turns the mill's
  own baked wheel. Icons by `tools/art/early_power_icons.py --game`.
- **The water wheel is one cell on the bank**, as the water mill is (the
  mockup set it in a river cell with an axis): it takes a shaft on any side
  at its own layer.
- **The pump house** is found from the shipyard's built pump house piece
  (`dock::pump_houses`); its share goes to `DockDrives::set_share` each
  tick (`vehicle-yards` task 16.3), none when nothing turns its shafts.
- **The water mill's clutch** is set with F at the mill while the readout
  key (left Alt) is held, where the mill reads `Clutch: line` or `Clutch:
  shaft`; the mill has no panel to put it in. The mill itself waits for
  phase 5, so only a save that has one meets it.
- **Protocol 12** (minimum 12): `Request::Facing` and `Request::Clutch`,
  decided by the core's rules on the server (`Server::mill_setting`, which
  the sluice shares, each keeping the record's other settings). No new
  refusal: both refuse as `Refusal::NoMill`.
- **The gate** is `assets/config/phases.ron` and `pbd_core::phase`.
  `missions::Chain::gated` shelves the later missions (kept in
  `Chain::shelved`, read only for what a world already did) and holds the
  later recipes (`Chain::later`); every tree is gated when it is loaded.
  A later recipe a mission names reads "Opens with" that mission; one no
  mission names reads "Opens with: Later". `town_growth::Tunables` reads
  the power want from the gate.
- **A shelved mission is off the tree**, done or not (16.4 said one done
  stays on it): the tree is laid out from the chain, and a mission shown
  for some worlds and not others needs the tree's layout to change. Its
  done mark, its counts and its coins in the record are untouched, and
  phase 5 shows it again as it was.
- **`advanced-smelting`'s rolling mill and advanced blast furnace** take a
  motor to make and a line to run, so a new world cannot use them until
  the gate plays phase 5. Mass transit is phase 5; nothing was changed in
  that change.
- **Not moved into `openspec/specs/`**: unarchived until the owner has
  played it, as the phase changes are.

## Risks / Trade-offs

- A cross-tree `after` gate is new to the tree's rules; the alternative, a
  copy of the grinder mission in this tree, double-counts it.
- Mechanical-only windmills may read as odd beside M20's electric turbines;
  the owner's words put food on the windmill and power on the water mill.
- 6 kW is small; it is meant to make a second mill worth building.

## Decisions taken

- The tree, its parents and its recipes: recommendation taken (ask only with
  screenshots); the owner judges them on the POWER tab.
- Windmill food, water mill power, lines, no batteries: the owner's words.
- Every number in decision 9: recommendation taken.
- Decision 13 (how power works): recommendation taken, except the owner's
  words it quotes; its questions were answered on 2026-11-29 (13.11).
- Design 14: the three uses and the phase 5 line are the owner's words; the
  appliances' numbers and recipes are a recommendation taken; 14.2 is a
  list of proposals for the owner, not a plan.
- The approval for build: the owner's words, 2026-11-29.
- Design 16: phase 4 mechanical only, electricity with its wires and
  pylons in phase 5 beside coal: the owner's words (2026-12-04). What counts
  as electric, each machine's drive, the shaft-driven belt staying in phase
  4, the water wheel, the gate and the new missions: recommendation taken
  (ask only with screenshots).
- Design 15: shafts and gear boxes carrying power to pumps, the windmill
  subject to the wind's speed and direction, and turned for the best
  output are the owner's words (2026-12-03); every number, key, recipe and
  hex rule in it is a recommendation taken (ask only with screenshots).
