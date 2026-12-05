# Design: early automation

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). Numbers
are first guesses to tune, not measurements of the game. Where nothing can
be compared side by side, the recommendation is taken (CLAUDE.md, "Ask only
with screenshots") and marked so. The owner's survey answers of 2026-11-29
are design 15; aqueducts are design 16 and powered belts design 17.

**Phase 4 is mechanical only (owner, 2026-12-04, design 18).** The belt is
driven by a shaft; the daylight switch, the lever and the electric fence
wait for phase 5 with electricity. They are built and kept behind
`assets/config/phases.ron`.

## Context

- **Power** (`early-power`, design 13): shaft power from the windmill to its
  stones and the one machine on its floor; electric power from the water
  mill's dynamo (6 kW at full flow) on a pole line; no batteries; every
  appliance on a network runs at one share, `min(1, supply / demand)`.
- **Stations** (`farming-and-smelting` decisions 6, 7, 10;
  `crates/pbd-core/src/station.rs`): a placed block with a queue of jobs, each
  a recipe and the world time it was queued, progress derived from world time,
  nothing written while a job runs, inputs spent when a job is queued, outputs
  collected into the slots while the panel is open. The rows today: forge,
  hand, campfire, workbench, chest, grinder, mixer, carpenter, tanning rack,
  still.
- **The grinder and mixer** (`townsfolk` design 41): hand-cranked stations,
  crushed stone (2 stone, 4 s) and road gravel (3 crushed stone and a sand
  block, 6 s). `early-power` puts a motor on either (half the time, 2.0 and
  2.5 kW) and bellows on the forge (0.6 of the time, 1.5 kW).
- **The herd** (`animal-husbandry` design 5 and 6): feed troughs and water
  troughs exist; the `husbandry` world process uses feed from troughs each
  in-game hour; a water trough is filled by bucket, one a day for four
  animals; neglect never kills.
- **Crops** (`farming-and-smelting`, `crop-watering`): growth is derived
  from planting time. The owner's G16 answer makes crops need water; that
  rule is `crop-water`, and this change's noria and aqueduct irrigate by it.
- **Chests** (`storage-chests`, `pbd_core::chest`): slots in a record,
  opened with F.
- **World processes** (`animal-husbandry` design 9, CLAUDE.md "The player is
  not the only author of change"): a change the world makes takes the
  durable path, names its author, and never overwrites the player's.

## Goals / Non-Goals

**Goals**: a small set of pieces, each taking a chore the first loop already
has (grinding, sawing, smelting, watering, feeding, fishing, lighting) and
letting the mills do it; each driven by a power the player can see (wind,
water, a shaft or the line); each simulated without an entity per item and
saved as records.

**Non-Goals**: heavy belts and long transport across a works (M20, phase
5; the short powered belt of design 17 is in); carts on track (phase 5);
logic, sensors and programmable machines (phase 6, `industry-tiers`); an
automatic workbench, campfire, harvester or egg collector (design 4).

## Decisions

### 1. Three drives, named on every piece

| Drive | From | Reaches |
| --- | --- | --- |
| **Wind** | the windmill's sails | its own stones and the one machine on its floor (a shaft) |
| **Water** | a river's current | a noria's buckets, a fish trap's mouth, the water mill's dynamo |
| **Electric** | the water mill's dynamo, by the line | motors, bellows, lamps, switches, the fence |
| **Gravity** | height | chutes, hoppers, a feed hopper over a trough, a flume |
| **Hand** | a hired townsfolk | one hand-worked station, by day |

Every piece names its drive in its panel, so a stopped machine says why:
"No wind", "No power", "Sluice shut", "Hopper empty", "Bin full".

### 2. The set, and why each is in

| # | Piece | What it does | Drive | Recipe tier | First loop |
| --- | --- | --- | --- | --- | --- |
| A1 | Hopper and bin on a station | A station given a **standing order** runs that recipe whenever the hopper over it holds the inputs and the bin under it has room | Wind (windmill stones, its floor machine) or electric (motor, bellows) | Workbench, after the Power branch's `line` (hopper) and `windmill` (bin) | Crafting: crushed stone, gravel, planks, ingots; cooking: flour for the loaf; herding: feed mash |
| A2 | Chute | Pours a bin into a hopper up to 2 cells away and at least 1 layer lower per 2 cells | Gravity | Workbench, with the hopper | Chains A1 stations: grinder to mixer, millstones to a flour bin |
| A3 | Saw bench | Logs into planks: 1 log to 6 planks (by hand 1 to 4) | Electric (motor) or wind (on the windmill's floor) | Workbench, after `motor-grinder` | Crafting: planks for every recipe; phase 3's log drives end at it |
| A4 | Noria and flume | A wheel of buckets in a river lifts water 2 layers into a flume of up to 3 cells, or into an aqueduct's head; the tilled cells within 2 of the flume's end are irrigated (they never dry below `crop-water`'s irrigated level, 0.65, its optimum band); a water trough at the end stays full | Water | Workbench, after `water-mill` | Farming: crops need water (`crop-water`); herding: water |
| A5 | Auto-feeder | A hopper over a feed trough keeps it full for the husbandry process | Gravity | Workbench, with the hopper | Herding: food met each day |
| A6 | Fish trap | A wicker trap in moving water catches small common fish from the cell's fish map into 6 slots | Water | Hand, after the starter tree's rod | Fishing: a steady catch for the pot |
| A7 | Daylight switch and lever | On a pole: the switch turns the line past it on at dusk and off at dawn; the lever cuts it | Electric (it routes, it draws nothing) | Workbench, after `lamps` | Every powered chore: lamps stop eating the day's kW |
| A8 | Hired hand | A townsfolk works one hand station from its hopper to its bin, by day, at hand speed, for wages | Hand | Hired at a town's board for coins (`townsfolk` design 5 to 12) | Crafting and roads before power, and beside it |
| A9 | Electric fence | Fence cells on the line; a predator that touches one turns away (Survival worlds only) | Electric | Workbench, after `line` | Herding: the pen at night (`survival-mode`) |
| A10 | Aqueduct, wood or stone | A channel from a source (a noria's head, a river, lake or sea cell, a well) downhill on the water rule's grade to an outlet that irrigates the tilled cells round it, fills a trough or a cistern, and delivers goods floated in its little boats to a bin (design 16) | Gravity (water) | Wood: after `noria`; stone: after `stone-wall` and `noria` | Farming: water to fields far from the river; crafting: goods carried down a valley |
| A11 | Powered belt | Moves goods from a bin to a hopper level or rising a layer per 2 cells, up to 12 cells (design 17) | Electric | Workbench, after `chute` | Every chain a chute cannot reach |

Why these: each is the one piece that lets an existing chore run without the
player, in the loop's order. A1 and A2 are the mill stack every water and
windmill really was (grain bin above, stones, flour bin below), and they are
the whole of "a station that runs on its own": no new station kinds, only a
standing order on the ones there are. A3 is the first loop's most-used good.
A4 and A5 answer the two herding needs a player fills by hand every day. A6
is fishing's chore half; the rod keeps the sport half. A7 is the lesson of
no batteries turned into a tool. A8 keeps a hand station useful once motors
exist and spends phase 3's coins. A9 is the one survival use of power.
The owner chose the whole set (G18: "All nine", with "Aquaducts too"), and
A10 and A11 are the owner's (G15, G18, G24 and the approval's "aquaducts
(made of stone or wood)", 2026-11-29). Every row's details are a
recommendation taken (ask only with screenshots).

### 3. Numbers, at full power

World seconds, as `recipes.ron` counts them. A share below 1 (`early-power`
13.5) slows each powered row by that share; gravity, water and hand rows do
not take a share.

| Chain | Recipe | Per job | Jobs a minute | In a minute | Out a minute |
| --- | --- | ---: | ---: | --- | --- |
| Windmill stones (flour) | 3 wheat to 2 flour, 6 s | 6 s | 10 | 30 wheat | 20 flour |
| Windmill stones (mash) | 1 wheat, 1 turnip to 2 feed mash, 6 s | 6 s | 10 | 10 wheat, 10 turnip | 20 mash |
| Motor grinder | 2 stone to 3 crushed stone, 4 s x 0.5 | 2 s | 30 | 60 stone | 90 crushed stone |
| Motor mixer | 3 crushed stone, 1 sand to 4 gravel, 6 s x 0.5 | 3 s | 20 | 60 crushed, 20 sand | 80 gravel |
| Saw bench (motor, 2.0 kW) | 1 log to 6 planks, 3 s | 3 s | 20 | 20 logs | 120 planks |
| Forge with bellows | mixed ore, 8 s x 0.6 | 4.8 s | 12.5 | its ore and coal | 25 copper ingots, 12.5 iron, 12.5 tin ore |

| Piece | Number | Unit |
| --- | ---: | --- |
| Hopper | 4 | slots |
| Bin | 8 | slots |
| Chute | 2 | items a second |
| Chute reach | 2 | cells, dropping at least 1 layer |
| Noria lift | 2 | layers |
| Flume | 3 | cells at most |
| Watered cells | 12 | tilled cells at most, within 2 of the flume's end |
| Irrigated level | 0.65 | moisture, `crop-water`'s floor (its optimum band, 1.5 times today's growth) |
| Water trough at a flume | always full | |
| Feed hopper | 4 | slots over the trough |
| Fish trap | 1 | fish per 600 s, from the cell's fish map, small common fish only |
| Fish trap slots | 6 | |
| Daylight switch | dusk and dawn | the sun's altitude crossing 0, derived |
| Hired hand | 3 | coins a game day, 06:00 to 18:00, hand speed |
| Electric fence | 0.05 | kW a cell while a predator is within 4 cells, 0 otherwise |
| Electric fence | 20 | s a struck predator stays away |
| Aqueduct boat | 16 | items, one kind, a boat |
| Aqueduct flow | 0.5 | cells a second, a boat's speed |
| Aqueduct launches | 1 | boat every 4 s at most, so 4 items a second at most |
| Aqueduct outlet | 12 | tilled cells at most, within 2 of the outlet |
| Belt | 2 | items a second |
| Belt | 0.1 | kW a cell while goods are on it |
| Belt run | 12 | cells at most, rising at most 1 layer per 2 cells |

So a farmstead on one water mill (6 kW) runs a motor grinder, a motor mixer
and a lamp row on a daylight switch: by day 4.5 kW of 6 (everything at full
speed), at night 5.5 of 6. Add the saw bench at night and it asks 7.5: the
share is 0.80, and everything runs at 80% until the player cuts the saw
bench's lever or builds a second mill. That is the decision the set is for.

The chute's 2 items a second is above every chain's input and below the
grinder's output (90 a minute), so a grinder feeding a mixer is held by the
mixer (60 crushed a minute), not the chute.

### 4. What stays manual on purpose, and what is cut

**Stays manual** (each is the part of a chore that is the game):

- **Fishing with the rod**: the trap catches small common fish only; every
  big, rare or night fish, and the cast and the reel, stay the player's.
- **Planting and harvesting**: the noria and the aqueduct only water. No
  automatic planter, harvester or seed sorter in phase 4.
- **Cooking**: the campfire and every dish stay the player's. The windmill
  grinds flour unattended; the loaf is still baked by hand.
- **Taming, leading, brushing and collecting** eggs, milk and wool: the
  auto-feeder keeps the herd fed, not the barn emptied.
- **Tools at the workbench**, and every recipe at the hand, workbench,
  carpenter and tanning rack: a standing order is for the powered stations
  and the one hired hand.
- **Mining**: hired crews and excavators are M20's, phase 5 and on.

**Cut, with the reason:**

- **Sprinkler**: it needs a pump and pipes, which are M20's transport (phase
  5); the noria waters a field without them.
- **Trip-hammer**: it overlaps the bellows in this tier and M20's rolling
  press after; nothing in the first loop needs plates.
- **Timer**: the daylight switch is the one timed thing a lamp needs; a clock
  with no logic behind it has nothing else to switch.
- **Sensors and logic**: phase 6 (`industry-tiers`). The only senses in this
  tier are built in: an empty hopper waits, a full bin stops its station.
- **Weir**: a weir is a work across a river; civil works were dropped
  (owner, 2026-11-29), so a weir waits for M20's tier II dam. The fish trap
  is fishing's part of it.
- **An electric windmill**: M20's turbine (`early-power` 13.10).

### 5. What waits for phase 5

- **Heavy belts and long transport**: M20's yard (belts across a works,
  pneumatic tubes, pipes). Phase 4's powered belt (design 17) is a short
  run on the early line, pulled forward by the owner's G24 answer; M20's
  belts are its heavier rows later. (Before 2026-11-29 every belt waited
  for phase 5.)
- **Aqueducts are no longer here**: the owner pulled them into this set
  (2026-11-29, design 16). CLAUDE.md's phase 5 line, "basic conveyors,
  aqueducts and minecart track", is the main session's to update.
- **Minecart track**: goods between a pit and a mill.
- **A shaft between buildings** (line shafts, belts on pulleys): with M20's
  transport, if at all.

A phase 5 heavy belt joins this set's bins and hoppers as they are: a bin is a
belt's source and a hopper its end, so nothing built here is replaced.

### 6. The standing order

- **On a station's panel**, a powered station (or one with a hired hand)
  gains one control: **Run on its own**, with one of its recipes picked. That
  is its standing order, stored on the station's record.
- **A hopper** is a placed piece on the cell over the station; **a bin** a
  placed piece on the cell beside it at the same layer or under it. Each has
  slots like a chest and opens with F.
- **The rule**, each settle (design 8): while the order's inputs are in the
  hopper and its outputs fit in the bin, the station queues the next job,
  taking its inputs from the hopper, as if the player had queued it; a
  finished job's outputs go to the bin. The queue rules do not change: the
  same derived progress, the same share from `early-power`.
- **It stops** when the hopper is short ("Hopper empty"), the bin is full
  ("Bin full"), the power is 0 ("No power", "No wind"), or the order is
  taken off. Nothing is lost: a job already queued finishes and waits in the
  queue if the bin is full, as a job waits for a full pack today.
- **The player still uses the station** by hand: a hand-queued job goes in
  the same queue, after the order's current job.

### 7. Missions (proposed, for `infrastructure-missions`)

An **Automation** branch of the infrastructure tree after the Power
branch's `line`, eight missions, for that change's owner to place:

| id | Mission | Parent | Objectives | Unlocks |
| --- | --- | --- | --- | --- |
| `hopper` | Fill the hopper | `line` | set a hopper and a bin on the windmill; grind 30 wheat with no hand on it | `chute` |
| `chute` | Chute it down | `hopper` | chute a grinder's bin into a mixer's hopper; make 40 gravel on its own | `saw-bench` |
| `noria` | Lift the water | `water-mill` | set a noria and a flume; water 6 tilled cells | `auto-feeder`, wooden aqueduct |
| `aqueduct` | Carry the water | `noria` | build 8 cells of aqueduct; water a field at its outlet | `aqueduct-boat`, stone aqueduct (with `stone-wall`) |
| `boats` | Float it down | `aqueduct` | send 32 goods down an aqueduct in boats | - |
| `belt` | Belt it across | `chute` | carry 40 goods on a powered belt | - |
| `feeder` | Feed the pen | `noria` | keep a pen fed and watered for 3 days with no hand feed | - |
| `daylight` | Lamps by daylight | `lamps` | set a daylight switch; see the lamps light at dusk | `lever` |

The fish trap and the hired hand need no mission: the trap is a hand recipe
after the rod, and the hand is hired at the board.

### 8. Storage and saves

- **Stored records**, each naming its author, through the durable path when
  accepted: a hopper, a bin, a feed hopper and a fish trap (slots, as a
  chest); a chute (its two ends); a noria and its flume cells; a switch or
  lever (its state); fence cells; a standing order (on the station's
  record); a hired hand (on the townsfolk's record: the station and the
  wage paid to); a belt run (its cells and its drive); an aqueduct run and
  its pieces (design 16.5); a loader's and an unloader's slots and boats.
- **The `automation` world process** moves goods: hopper to station, station
  to bin, bin down a chute to a hopper, a trap's catch, a feed hopper into
  its trough. It is authored `@wauto:<chain id>`, where a chain is the set of
  pieces joined by chutes, its id the smallest record id in it.
- **It settles, it does not stream.** Each chain settles every `settle_s`
  (10 world seconds), when a player opens one of its pieces, and when its
  network's share changes. A settle works out, from the elapsed time, the
  share and the slots, how many whole jobs ran and how many items fell, and
  writes the result as one journal line for the chain. Between settles the
  items seen on a chute or in a hopper are drawn, not stored.
- **The player wins.** A settle is applied as moves from what is in the
  slots now: if the player took the flour since the last settle, there is
  less to move and nothing is put back. A settle never writes a field the
  player wrote (a standing order, a switch).
- **Derived, never saved**: which pieces form a chain, the items and boats
  in transit, which cells are irrigated (from the noria and aqueduct records
  and their reach; `crop-water` reads it), whether water runs in an
  aqueduct and whether it is fresh or salt (from its source), the daylight
  switch's state (from the sun).
- Every kind is new, absent from every world made before: no save changes,
  and a world opened before this change loads as it is.

### 9. Server authority

- `pbd_core::automation` holds the chain rules and the settle, with no Bevy
  in it, beside `station.rs` and `power.rs`. The server (the host in single
  player) is its only caller that writes.
- Clients receive each settle's slot moves and each chain's "running at
  share" state, and draw the moving goods from that. A client's own F on a
  bin asks the server to settle and then shows the slots.
- A trap's catch is rolled on the server from the cell's fish map and the
  world time, as a cast's bite is, so two clients see the same fish.

### 10. Performance

- **No entity per item in transit.** A chute's and a belt's items, and an
  aqueduct's boats and their cargo, are drawn as instances of one batched
  mesh per kind in view, placed from the chain's rate and a phase; nothing
  is an Avian body and nothing is an ECS entity per item or per boat. An
  aqueduct's water is one generated mesh per run, rebuilt only when the run
  changes.
- **Chains are packed arrays** in `pbd-core` (struct of arrays: slots,
  orders, the next settle time), ticked by settle, not per frame. A settle is
  integer arithmetic over elapsed time, not a step per item: one division
  for the jobs that fit, one for the chute's items.
- **Outside the loaded area a chain waits**, as a station and a network
  do (`early-power` 13.3): no simulation runs for a place nobody is in.
- Target, not a measurement: a thousand chains settle in under 0.1 ms of
  server time a world second. A cloud session cannot measure frame time;
  the desktop runs `tools/perf_suite.py` when this is built.

### 11. `assets/config/automation.ron`, the proposed shape

```ron
(
    settle_s: 10.0,           // world seconds between a chain's settles
    hopper_slots: 4,
    bin_slots: 8,
    chute: (items_per_s: 2.0, reach_cells: 2, drop_layers: 1),
    noria: (lift_layers: 2, flume_cells: 3, water_radius_cells: 2, max_cells: 12),
    fish_trap: (secs_per_fish: 600.0, slots: 6),
    hired_hand: (wage_coins_per_day: 3, from_hour: 6.0, to_hour: 18.0),
    fence: (draw_kw_per_cell: 0.05, wake_cells: 4, scare_s: 20.0),
    saw_bench: (draw_kw: 2.0),
    belt: (items_per_s: 2.0, draw_kw_per_cell: 0.1, max_cells: 12, rise_per_cells: 2),
    aqueduct: (
        grade_cells: 8,          // at least 1 layer down every grade_cells (liquid::RANGE)
        boat_items: 16, flow_cells_per_s: 0.5, launch_s: 4.0,
        outlet_radius_cells: 2, outlet_max_cells: 12,
        wood: (span_cells: 2, max_height_layers: 4, max_cells: 48, burns: true),
        stone: (span_cells: 3, max_height_layers: 8, max_cells: 96, burns: false),
    ),
)
```

Validated at load: every count at least 1, every rate and time positive and
finite, `from_hour` before `to_hour`, `grade_cells` at least 1 and no more than
`liquid::RANGE`. The noria's growth number is gone: watering is
`crop-water`'s. Zero is a valid value where it means none, never a fallback.

### 12. Recipes (proposals, append-only codes)

| Code | Station | Secs | Inputs | Outputs |
| --- | --- | ---: | --- | --- |
| `hopper` | workbench | 4 | 6 planks, 1 iron-ingot | 1 hopper |
| `bin` | workbench | 4 | 8 planks, 2 rope | 1 bin |
| `chute` | workbench | 2 | 3 planks | 2 chute |
| `saw-bench` | workbench | 6 | 6 planks, 2 iron-ingot, 1 axle | 1 saw bench |
| `sawn-planks` | saw-bench | 3 | 1 log | 6 planks |
| `noria` | workbench | 10 | 16 planks, 4 log, 1 axle, 4 bucket | 1 noria |
| `flume` | workbench | 2 | 2 planks | 1 flume |
| `fish-trap` | hand | 3 | 6 fibre, 2 planks | 1 fish trap |
| `daylight-switch` | workbench | 3 | 2 copper wire, 1 iron-ingot | 1 daylight switch |
| `lever` | workbench | 2 | 1 copper wire, 1 iron-ingot, 1 planks | 1 lever |
| `electric-fence` | workbench | 3 | 4 copper wire, 2 log | 4 electric fence |
| `belt` | workbench | 4 | 4 planks, 2 rope | 4 belt |
| `belt-drive` | workbench | 6 | 2 iron-ingot, 2 copper wire, 1 axle | 1 belt drive |
| `aqueduct-boat` | workbench | 2 | 2 planks | 2 aqueduct boat |
| `aqueduct-loader` | workbench | 4 | 6 planks, 1 iron-ingot | 1 aqueduct loader |
| `aqueduct-unloader` | workbench | 4 | 6 planks, 1 iron-ingot | 1 aqueduct unloader |
| `aqueduct-gate` | workbench | 3 | 4 planks, 1 iron-ingot | 1 aqueduct gate |

The aqueduct's channel is not a crafted good: it is traced and built piece
by piece from the pack, as a town wall is (design 16.5), its bill a cell in
`building_costs.ron` (design 16.2).

`saw-bench` is a new station row (append-only) with no hand mode: it only
runs with a motor or on the windmill's floor.

### 13. Game text

Plain and short, from the locale file: "Run on its own", "Hopper empty",
"Bin full", "No power", "No wind", "Watered", "Trap full", "Wages due",
"No water", "Salt water", "No boats", "Runs uphill", "Too flat", "Too
high", "Gate shut".
No notes, no costs, no explanations on the game's screens.

### 14. The mockup

M20 (`docs/mockups/industry.html`), the power and industry page, gains two
tabs (CLAUDE.md, "Update the existing artifact"):

- **EARLY GRID** (`#early-grid`, `early-power` design 13): the network in a
  valley.
- **AUTOMATION** (`#automation`): one farmstead with the set working: a
  hopper over the windmill's stones and a flour bin, a motor grinder whose
  bin chutes into a motor mixer's hopper, a saw bench, a noria lifting water
  into a flume over a wheat field and a water trough, a feed hopper at a pen,
  a fish trap in the river, and a lamp row on a daylight switch. Items move
  only while **Run machines** is pressed (off by default); the sails and the
  wheels turn because the wind and the river move them. Day and Night show
  the daylight switch at work.

Both use the page's one renderer: a tab's scene is built when the tab first
opens, only the open tab's scene is drawn, and each tab's notes are in the
page's info modal. Screenshots in `docs/screenshots/early-automation/`,
software rendered (no GPU in the cloud session).

### 15. The owner's answers (survey, 2026-11-29)

- **G15, chutes**: "Gravity only, falling at least a layer", with the note,
  verbatim: "Aquaducts can carry water (fresh or salt depends on source) and
  items too. Just need a little aquaduct boar". "boar" is read as "boat": a
  little boat that floats goods along the aqueduct. Chutes stay as design 2
  has them; aqueducts are design 16.
- **G16, watering**: "Crops need water to grow", with a note on the
  countdown and the curve. It is a change of its own, `crop-water`; the
  noria's flume and the aqueduct's outlet irrigate by its rule, and
  "Watering only speeds a crop" is gone from this change's spec.
- **G17, lamps by day**: "On until a switch turns them off", with the note,
  verbatim: "Is it performant to turn off lamps during the day? If it
  doesn't matter the switch is good". The switch stays (A7). The answer,
  from reading the code (frame cost not measured; a cloud session cannot
  measure it):
  - A lamp lights the world through the column tier's light field, baked on
    the CPU (`ColumnTier::relight`, `pbd_core::light::bake`, and
    `lighting-model` L7's `lamp_bake::bake`). The terrain shader reads the
    bake per cell; a cell with no lit lamp within 16 m (`lamp_bake::REACH_M`)
    has no `IN_REACH` flag and is lit by the cheaper flood path, and each
    cell keeps at most four lamps (`SEEN`) however many stand near.
  - A lamp that is off is not an emitter: it is left out of the bake and of
    the tier's `lamps` list, which the highlights, reflections and rain glow
    walk (`planet_column.rs`, `bake_relight`). So an unlit lamp costs less
    than a lit one, a little: fewer lamps to walk in those passes and fewer
    cells taking the per-lamp terms. By day the sun swamps a lamp's light,
    so there is nothing to see for it.
  - Switching costs one re-bake of the tier when the set changes, the same
    re-bake the dusk-lit lanterns already do at dusk and dawn
    (`ColumnTier::set_dusk`), so a daylight switch adds no new kind of cost:
    it flips at the moments the tier already relights.
  - So it is a small saving, not a large one, and the switch's real value is
    in play: lamps switched off by day drop the line's demand (20 lamps are
    2 kW of a 6 kW mill), so the machines get a bigger share.
- **G18, the set**: "All nine", with the note "Aquaducts too". Aqueducts join
  the phase 4 set (design 16), pulled forward from phase 5.
- **G24, power at town stage** (asked in `town-growth`): its note names
  "power conveyor belts". Powered belts join the set (design 17), pulled
  forward from phase 5; the other uses are `early-power` design 14.
- **The approval** (2026-11-29): "Approved everything for build. Only thing
  that I wanted extra was aquaducts (made of stone or wood)": design 16's two
  builds.

### 16. Aqueducts (owner, 2026-11-29)

#### 16.1 What it is

A channel of pieces carrying water downhill from a source to an outlet. It
waters what is at its outlet and carries goods floated in little boats. The
water in it is fresh or salt by its source.

#### 16.2 Two builds

| | Wood | Stone |
| --- | --- | --- |
| Form | a plank flume (a box trough) on timber trestles | a dressed-stone channel on piers, arched between them, rubble stone where it runs on the ground |
| Opens | after the `noria` mission | after `stone-wall` (the masonry lesson, `infrastructure-missions` Town walls) and `noria` |
| Bill a cell | 3 planks; a trestle 4 planks, 2 log | 6 stone, 1 gravel; a pier 10 stone, 2 gravel; an arch 8 stone |
| Span between supports | 2 cells | 3 cells (an arch) |
| Height above ground | at most 4 layers | at most 8 layers |
| Longest run | 48 cells | 96 cells |
| Fire | burns (a wooden piece in a wildfire's path burns as a fence does, and the run stops at the gap) | does not burn |
| Texture | the settlement set's planks and timber | the settlement set's stone, the wall's own masonry |

Wood is cheap and early and fits a farmstead; stone lasts (fireproof),
crosses a valley higher and further, and matches the town walls. Both carry
the same water and boats. The two builds are the owner's; every row's
numbers are a recommendation taken (ask only with screenshots).

#### 16.3 The grade, the source and the outlet

- **Downhill on the water rule's grade**: the channel never rises, and
  drops at least one layer every `grade_cells` (8) cells, which is
  `liquid::RANGE`, how far flowing water runs on the level before it stops
  (`water-flow`). A trace that rises is refused ("Runs uphill"); one that
  runs too long on the level is refused at the cell where it would stop
  ("Too flat"). A support taller than the build allows is refused ("Too
  high").
- **Sources**: a noria's head (the noria lifts river water 2 layers and
  pours into the aqueduct instead of, or beside, its flume); a head gate set
  in a river, lake or sea cell at the channel's level or above; a well
  (`building-planner` 18) with a windlass, for a short run. Fresh or salt is
  the source's: sea cells are salt, rivers, lakes and wells fresh. Water runs
  while the source does (a noria turning, a river or lake cell still water).
- **The outlet**, where the run ends, is one of: a field (the tilled cells
  within `outlet_radius_cells` (2), at most 12, are irrigated by
  `crop-water`'s rule; salt water irrigates nothing); a water trough or a
  cistern (kept full, fresh only for a herd); an unloader over a bin
  (16.4); or open ground, where it pours as a small fall (a look) and
  waters the same cells round it.
- **An aqueduct gate** on any cell shuts the run past it ("Gate shut"), so a
  player can stop a field from soaking in the rain.
- **The water is not liquid cells.** The channel's water is drawn (a
  generated surface in the channel, water's own shader), and never enters
  the water rule: it does not spill, flood or flow out of the channel, so an
  aqueduct can never flood a save. Water placed with a bucket is unchanged.

#### 16.4 Boats

- **The boat** is a little baked model (a punt of planks,
  `assets/models/props/aqueduct_boat.glb`, textured, smooth-shaded), a good
  crafted two at a time from 2 planks.
- **A loader** at the channel's head (or any cell of it) with a hopper or a
  bin's chute over it puts one stack of one kind (up to `boat_items`, 16)
  into a boat from its boat slots, at most one launch every `launch_s` (4 s).
  No boat in the loader: "No boats".
- **Boats float** at `flow_cells_per_s` (0.5 cells a second) down the run,
  only while water runs in it.
- **An unloader** at the outlet takes the cargo into the bin under it and
  stacks the empty boat in its own boat slots, from which the player (or a
  hand cart) brings them back up. Boats only go downhill, as the water does.
  A full bin holds the boats in the channel, queued, until there is room.
- **Joins**: a hopper or a bin chuted into a loader; an unloader over a bin,
  which a chute or a belt takes on to a station's hopper; a noria at its
  head. So a mill's flour bin can send flour a valley away to a town's bin.

#### 16.5 Cells and records

- **Built like a town wall**: traced with survey stakes from source to
  outlet, its cells by `hex_line` (never stored), a ghost red where it
  breaks a rule, and built piece by piece from the pack with the mallet, on
  the building planner's site path (`building-planner` design 13 to 19).
  Its pieces are `piece` records with new shapes (`Shape::AqueductRun {
  cell, base, top, build }`, `Shape::AqueductPier`, `Shape::AqueductArch`),
  their solids and meshes cut in code as houses are (CLAUDE.md, "Models are
  baked": a structure the player builds from cells is generated). The
  trestle timbers and the boats are baked models placed by code.
- **The `aqueduct` record** names its run (the stakes in order, the build,
  the source cell and the outlet cell, the gates' cells), its author, and
  its loader's and unloader's slots and boats. The chain it belongs to
  (design 8) is derived.
- **Walking**: under an arch or between trestles is open; the channel is a
  solid the player can stand on, and a boat in it is not a seat.

#### 16.6 Saves, server, performance

- **Saves**: new record kinds and piece shapes only, absent from every world
  made before; a world from before loads as it is.
- **Server**: `pbd_core::automation::aqueduct` (tracing, the grade and span
  checks, the source, the outlet's cells, the boats' settle) runs on the
  server, the host in single player; a client sends stakes and strikes,
  never cells, and draws boats from each settle's state.
- **Performance**: boats are settled with the chain, in closed form
  (launches that fit in the elapsed time, each one's arrival from its launch
  and the run's length); nothing is ticked per boat. Boats and cargo in view
  are instances of one batched mesh each (design 10). A run's water is one
  mesh, built when the run changes. Target, not a measurement: an aqueduct
  adds nothing per frame beyond its meshes in view; a cloud session cannot
  measure it, and the desktop runs `tools/perf_suite.py` when it is built.

### 17. Powered belts (owner, 2026-11-29, G24)

- **What**: a run of belt cells from a bin to a hopper, level or rising at
  most one layer per 2 cells, up to 12 cells, with a **belt drive** at one
  end on the early line. Moves `items_per_s` (2) while it has power; at a
  share below 1, at the share; at 0 it stops ("No power") and holds what is
  on it.
- **Draw**: 0.1 kW a cell while goods are on it, 0 when empty, so a full
  12-cell belt asks 1.2 kW of the mill.
- **Recipe**: `belt` (4 planks, 2 rope for 4 cells: a rope-and-slat belt,
  since leather is a Survival good), `belt-drive` (2 iron ingot, 2 copper
  wire, 1 axle). After the `chute` mission.
- **Cells and records**: a belt run is a stored record (its cells in order
  and its drive); its goods are derived from the chain's settle and drawn in
  batches. Each cell is a placed baked model of a slatted bed; the slats'
  motion is a texture scroll in its shader, never a mesh rewrite.
- **M20's belts** (phase 5 and on) are heavier rows of the same record:
  longer runs, faster, steeper. A phase 4 belt is kept when they come.

### 18. Phase 4 is mechanical only (owner, 2026-12-04)

The owner, 2026-12-04, verbatim: "Merge current pr, then implement the new
power system. Move electromagnetic energy to phase 5. And the wires and
pylons with it. Phase 5 will also deal with coal energy as well. Phase 4
only mechanical energy". `early-power` design 16 is the whole of it; this
is the automation set's part. Phase 4 mechanical only and electricity in
phase 5 are the owner's words; **every row below is recommendation taken
(ask only with screenshots)**.

| # | Piece | Phase 4 from 2026-12-04 |
| --- | --- | --- |
| A1 | Hopper and bin, the standing order | Stays. The stations that take an order: the windmill (its wind), a grinder on its floor, a grinder, a mixer or a saw bench on a shaft, and a grinder or mixer with a hired hand. Motor stations and a forge with bellows take one in phase 5. |
| A2 | Chute | Stays (gravity). |
| A3 | Saw bench | Stays, on a shaft: set with its side to a shaft's end or a gearbox (`shaft-saw`, 2.0 kW). On the line in phase 5; one on a line in an old save keeps running on it. |
| A4 | Noria and flume | Stays (the river's current). |
| A5 | Auto-feeder | Stays (gravity). |
| A6 | Fish trap | Stays (the river's current). |
| A7 | Daylight switch and lever | **Phase 5.** Both only route an electric line. The aqueduct's gate, which shares the lever's record kind, stays. |
| A8 | Hired hand | Stays. |
| A9 | Electric fence | **Phase 5.** |
| A10 | Aqueduct and its boats | Stays (gravity and water). |
| A11 | Belt | **Stays, driven by a shaft.** The owner pulled belts into phase 4 (2026-11-29, "power conveyor belts") and a rope-and-slat belt turned from a line shaft is mechanical. The belt drive beside a shaft's end or a gearbox takes that shaft network's share; its recipe is 2 iron ingot, 2 wooden gear and an axle (no copper wire). A belt drive on a line (an old save's, or phase 5's) runs on the line as built. |

- **The drives table of decision 1** reads, for phase 4: Wind and Water
  reach past their own building along shafts and gearboxes (`early-power`
  design 15); Electric is phase 5.
- **Missions** (decision 7): `hopper` hangs off the Power branch's
  `windmill` (was `line`), `noria` off `gears` (was `water-mill`), and
  `daylight` waits for phase 5; the rest are as built (`early-power` design
  16.5). No id is renamed.
- **The gate** is `assets/config/phases.ron` (`early-power` design 16.4):
  the `daylight-switch`, `lever` and `electric-fence` recipes and the
  `daylight` mission are behind it. Their blocks, records, rules and
  `Request::Lever` are unchanged, so one already placed works as built and
  phase 5 needs no code to bring them back.
- **Nothing in a save changes.** A switch, a lever, a fence and a belt on a
  line in an old world read and run as before
  (`an_old_save_opens_unchanged_and_keeps_a_hopper_a_bin_and_a_lever`
  still passes).

## Risks / Trade-offs

- A standing order on every powered station is a lot of reach for one
  control; the alternative, new "auto" station kinds, doubles every row.
- Settling every 10 s means a bin opened mid-settle shows a jump; opening
  settles first, so the player never sees it.
- Crops now need water (`crop-water`); the noria and the aqueduct are how a
  field is left to grow on its own, so they matter more than first planned.
- An aqueduct is long; its pieces are four to a cell as a wall's are, and
  only the cells near the player draw their ghost.
- Boats go one way, so a long aqueduct leaves its boats at the bottom for
  the player to carry back. A boat that is only a look (no good, no return)
  is the alternative if that reads as a chore.
- The hired hand leans on `townsfolk` records and wages that are written up,
  not all built.

## Decisions taken

- The owner's answers of 2026-11-29 (design 15), the two aqueduct builds and
  the approval for build.
- Every row of design 2 and every number of designs 3, 11, 12, 16 and 17
  not quoted from the owner: recommendation taken (ask only with
  screenshots).

- Design 18: phase 4 mechanical only is the owner's (2026-12-04); which
  piece stays, the shaft-driven belt and the missions' new parents are a
  recommendation taken (ask only with screenshots).

## Open questions for the owner

None in the survey. G15 to G18 were answered on 2026-11-29 (design 15).

## As built (2026-11-30)

The rules (tasks 1.1, 1.2, 2.1 to 2.12) are built and unit tested in a
cloud session (no GPU, no playtest); the world side (tasks 3.1 to 3.5) is
built and waits on the desktop session's playtest. Frame cost was not
measured (a cloud session renders on lavapipe). Where the build departs
from the design it is a recommendation taken (ask only with screenshots),
listed here.

- **One rule, `pbd_core::automation`** (and `automation::aqueduct`):
  `automation.ron` (design 11) validated at load and held to the code's
  defaults by a test; the pieces, their derived joins and chains
  (`layout`), the standing order (`run_order`), chutes, belts, the settle
  (`settle`), the flume's and the outlet's cells, the irrigation through
  `Plot::irrigated_by`, the fish trap, the switches, the hired hand, the
  fence, and the aqueduct's trace, grade, supports, pieces, source, gates
  and boats. The host's settle is `pbd_app::automation::settle`; a joined
  game never settles, it reads the records the host wrote. Recommendation
  taken (ask only with screenshots).
- **Pieces are blocks.** The hopper, bin, chute, saw bench, noria, flume,
  feed hopper, fish trap, daylight switch, lever, electric fence, belt,
  belt drive, aqueduct loader, unloader and gate are blocks (codes 58 to 63
  and 80 to 89, clear of early power's 52 to 57 and the flowing water's 64
  to 79), placed from the pack. Their record id is their cell and layer.
  What a store holds is a record of the chest's kind, sized by the piece
  (a hopper 4, a bin 8, a trap 6), so F opens it beside the pack as a chest
  and breaking it spills it. Recommendation taken (ask only with
  screenshots).
- **Joins are derived, not stored.** A chute's two ends, a belt run's cells
  and its drive, an unloader's bin are derived from where the blocks stand
  (`layout`), as the power networks are, rather than written as records: a
  hopper is the piece over a station, its bin the one beside it at its
  layer or under, a chute pours from a bin on its cell a layer up or beside
  it into the nearest hopper the rule allows, a belt run is the belt cells
  joined side to side. Nothing in a save names a join, so nothing can name
  a stale one. Recommendation taken (ask only with screenshots).
- **A settle is one store call, not one line.** The journal writes a line a
  record, so a chain's settle is the changed stores and the work carried
  toward the next job written in one `store` call, every line under the
  chain's author `@wauto:chain/<id>`. A trap writes under `@wauto:trap/<id>`,
  an aqueduct's boats under `@wauto:aqueduct/<site>`, an irrigated plot
  under `@wauto:plot/<cell>`. A settle reads the slots as they are, so what
  the player took is never put back, and it never writes a standing order
  or a lever. The last settle's time is kept in memory: a world opened
  settles from its first frame on, and the seconds since its last settle
  before it closed are not counted. Recommendation taken (ask only with
  screenshots).
- **The standing order runs beside the queue.** A station's order keeps its
  own work (`order-work`, recipe seconds toward the next job) rather than
  queuing jobs in the station's queue; a job queued by hand goes first, and
  the order waits while one is in hand. Which stations take an order: the
  windmill (its wind), the saw bench (its line) and a grinder or a mixer
  with a hired hand. Motors and bellows fitted to stations are still
  `early-power`'s open task, so a motor grinder, a motor mixer and a forge
  with bellows take an order once they are built. Recommendation taken
  (ask only with screenshots).
- **The saw bench's draw is `automation.ron`'s** (`saw_bench.draw_kw`), as
  the belt's and the fence's are: the power tick asks
  `pbd_app::automation::draw_kw` for every automation block on the line (the
  load hook), and the saw bench's queue runs on its work clock as early
  power's stations do. Recommendation taken (ask only with screenshots).
- **The switches are a node kind.** `power::NodeKind::Switch`: closed, a
  pole; open, on no network (`power::networks_with`), so the line past it
  is its own network or none. A lever's setting is a `switch` record, the
  player's; a daylight switch is open by day by the dusk-lit lanterns' own
  hysteresis (`Clock::is_dusk_lit`), derived and never saved. The gate
  shares the lever's record kind. Recommendation taken (ask only with
  screenshots).
- **Aqueducts.** Staked in build mode's Blueprint slot (a wooden and a
  stone aqueduct beside the walls and wells), each stake setting the bed at
  the ground there plus a raise the player steps with `[` and `]`; Enter
  sets it out, Backspace pulls the last stake. The bed falls evenly between
  stakes and is never below the ground. Supports are placed by the rule
  (every `span_cells`, and at both ends); a cell where none can stand (no
  ground known) widens the gap and is refused "Gap too wide" past the span.
  One `Shape::Aqueduct { cell, base, top, part }` with a `Part` of run,
  pier or arch stands for the design's three shapes. A stone run, pier and
  arch are cut as one masonry column a cell in the wall's dressed stone and
  flagstone; an arch is a one-layer spandrel under the bed between piers,
  square, not curved; a wooden run is a plank column a layer deep on baked
  timber trestles (`tools/art/wall_props.py`, `aqueduct_trestle`), stretched
  to the bed. The channel's side walls are not cut yet: the water is drawn
  on the bed. Bills are `building_costs.ron`'s `aqueducts` rows with their
  tools (the mallet for stone, a hammer for wood), struck on the site path.
  The source: a turning noria or a well's windlass beside the head, or
  water beside it (the sea salt, rivers and lakes fresh). A gate beside a
  run cell, shut, stops the water past it; a run piece not standing (a
  plank burnt) stops it at the gap. Recommendation taken (ask only with
  screenshots).
- **The water is drawn, never liquid cells**: a ribbon along the wet cells
  over the bed, one mesh a run, rebuilt only when how far it is wet
  changes, in a blended still-water texture rather than the planet water's
  own shader (which draws the sea and the liquid cells from the column
  tier). Recommendation taken (ask only with screenshots).
- **Boats** are kept as a record (`aqueduct-boats`: each boat's place and
  cargo, the next launch) and settled in closed form every `settle_s`; one
  loader (the smallest beside any run cell) and one unloader (beside the
  outlet) an aqueduct. Recommendation taken (ask only with screenshots).
- **Nothing in transit is an entity.** The goods on the chutes and belts
  and the boats are one batch: one entity whose mesh is the baked boat's
  vertices placed at every boat and, small, at every good, rebuilt each
  frame from the settled rates. The belts' slats scroll by their
  material's UV transform. Recommendation taken (ask only with screenshots).
- **The fish trap's fish** are the home roster's that bite, live in rivers
  and are no longer than 0.35 m; it must stand on moving water, as the
  water mill does, and so must a noria. Recommendation taken (ask only with
  screenshots).
- **The feed hopper** feeds a pen it stands in or beside while it holds
  anything; a running flume's end in or beside a pen waters it. Its feed is
  not drawn down by the herd yet. Recommendation taken (ask only with
  screenshots).
- **The fence** turns a predator at its cell or beside it, in a Survival
  world only, while it has power, and the predator stays away `scare_s`.
  Its draw reads a predator near from `AutomationNow::fence_alarm`, which
  the hunt does not fill yet, so a fence draws nothing. Recommendation
  taken (ask only with screenshots).
- **The hired hand's rule is built** (its day, wages and leaving), and
  hiring at a town's board (2026-12-01): the board's Hands heading lists
  the player's grinders and mixers; HIRE pays `HIRE_DAYS` (3) of wages
  ahead, or more days to a hand already there, and a hand gone a whole day
  unpaid is hired anew. The wage is the purse's new `hire` reason, a spend.
  Recommendation taken (ask only with screenshots).
- **Protocol 7.** `Request::Order` (the recipe by its code's hash, 0 for
  none) and `Request::Lever`, with `Refusal::NoOrder` and
  `Refusal::NoSwitch`; the minimum is 7. Recommendation taken (ask only
  with screenshots).
- **Saves.** Every kind is new (blocks, `standing-order`, `order-work`,
  `switch`, `hired-hand`, `aqueduct-boats`, a site's `aqueduct`, a piece's
  `Shape::Aqueduct`, `building_costs.ron`'s `aqueducts` with a default); an
  old save opens and plays with its journal and identity byte for byte
  unchanged (`automation::tests::an_old_save_opens_unchanged_and_keeps_a_hopper_a_bin_and_a_lever`).

### As built: phase 4 mechanical only (2026-12-04)

Built with `early-power`'s shafts, unit tested in a cloud session; how it
looks and plays is for the desktop session's playtest. Recommendation taken
(ask only with screenshots) throughout.

- **A shaft wins over the line.** A belt drive, a saw bench, a grinder or a
  mixer that a shaft's end or a gearbox meets is a consumer on that shaft
  network (`power::shaft::Piece::of_block`), draws there and on no line,
  and `PowerNow::share_of` gives it the shaft network's share, which the
  settle, the station's work clock and the standing order already read.
- **The saw bench on a shaft** draws `power.ron`'s `shaft-saw` (2.0 kW)
  while it works; a belt on a shaft draws `automation.ron`'s belt row.
- **A grinder or a mixer on a shaft** runs at twice the hand's speed
  (`shaft-grinder`, `shaft-mixer`), joins with an empty queue as a floor's
  grinder does, and takes a standing order: its panel has the "Run on its
  own" plaque now, as the windmill's and the saw bench's do.
- **The belt drive's recipe** is 2 iron ingot, 2 wooden gear and an axle.
- **Behind the gate** (`phases.ron`): the `daylight-switch`, `lever` and
  `electric-fence` recipes and the `daylight` mission. `hopper` hangs off
  `windmill` and `noria` off `gears`.
- **Not built**: a model of the belt drive's or the saw bench's pulley
  taking the shaft; they stand beside the shaft's end as they are.
