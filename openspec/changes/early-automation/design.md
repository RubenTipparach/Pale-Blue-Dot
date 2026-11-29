# Design: early automation

Everything here is proposed. Numbers are first guesses to tune, not
measurements of the game. Where nothing can be compared side by side, the
recommendation is taken (CLAUDE.md, "Ask only with screenshots") and marked
so; the owner judges the set on M20's AUTOMATION tab
(`docs/mockups/industry.html#automation`).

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
- **Crops** (`farming-and-smelting`): growth is derived from planting time;
  watering and irrigation are deferred non-goals. So a watering rule is new,
  and must only ever add.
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

**Non-Goals**: moving goods across flat ground or uphill (belts, phase 5);
water across distance (aqueducts, phase 5); carts on track (phase 5);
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
| A4 | Noria and flume | A wheel of buckets in a river lifts water 2 layers into a flume of up to 3 cells; the tilled cells within 2 of the flume's end are watered and grow 1.5 times as fast; a water trough at the end stays full | Water | Workbench, after `water-mill` | Farming: faster crops; herding: water |
| A5 | Auto-feeder | A hopper over a feed trough keeps it full for the husbandry process | Gravity | Workbench, with the hopper | Herding: food met each day |
| A6 | Fish trap | A wicker trap in moving water catches small common fish from the cell's fish map into 6 slots | Water | Hand, after the starter tree's rod | Fishing: a steady catch for the pot |
| A7 | Daylight switch and lever | On a pole: the switch turns the line past it on at dusk and off at dawn; the lever cuts it | Electric (it routes, it draws nothing) | Workbench, after `lamps` | Every powered chore: lamps stop eating the day's kW |
| A8 | Hired hand | A townsfolk works one hand station from its hopper to its bin, by day, at hand speed, for wages | Hand | Hired at a town's board for coins (`townsfolk` design 5 to 12) | Crafting and roads before power, and beside it |
| A9 | Electric fence | Fence cells on the line; a predator that touches one turns away (Survival worlds only) | Electric | Workbench, after `line` | Herding: the pen at night (`survival-mode`) |

Why these: each is the one piece that lets an existing chore run without the
player, in the loop's order. A1 and A2 are the mill stack every water and
windmill really was (grain bin above, stones, flour bin below), and they are
the whole of "a station that runs on its own": no new station kinds, only a
standing order on the ones there are. A3 is the first loop's most-used good.
A4 and A5 answer the two herding needs a player fills by hand every day. A6
is fishing's chore half; the rod keeps the sport half. A7 is the lesson of
no batteries turned into a tool. A8 keeps a hand station useful once motors
exist and spends phase 3's coins. A9 is the one survival use of power.
Recommendation taken (ask only with screenshots) for every row; the owner's
words are only the ask above.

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
| Watered growth | 1.5 | times as fast |
| Water trough at a flume | always full | |
| Feed hopper | 4 | slots over the trough |
| Fish trap | 1 | fish per 600 s, from the cell's fish map, small common fish only |
| Fish trap slots | 6 | |
| Daylight switch | dusk and dawn | the sun's altitude crossing 0, derived |
| Hired hand | 3 | coins a game day, 06:00 to 18:00, hand speed |
| Electric fence | 0.05 | kW a cell while a predator is within 4 cells, 0 otherwise |
| Electric fence | 20 | s a struck predator stays away |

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
- **Planting and harvesting**: the noria only speeds growth. No automatic
  planter, harvester or seed sorter in phase 4.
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

- **Belts**: moving goods along flat ground and uphill, across a yard. In
  phase 4 goods only fall (chutes, 2 cells) or are carried (the player, a
  hand cart, `land-transport`).
- **Aqueducts**: water across distance. In phase 4 water is lifted 2 layers
  and carried 3 cells by a flume.
- **Minecart track**: goods between a pit and a mill.
- **A shaft between buildings** (line shafts, belts on pulleys): with M20's
  transport, if at all.

A phase 5 belt joins this set's bins and hoppers as they are: a bin is a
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
branch's `line`, five missions, for that change's owner to place:

| id | Mission | Parent | Objectives | Unlocks |
| --- | --- | --- | --- | --- |
| `hopper` | Fill the hopper | `line` | set a hopper and a bin on the windmill; grind 30 wheat with no hand on it | `chute` |
| `chute` | Chute it down | `hopper` | chute a grinder's bin into a mixer's hopper; make 40 gravel on its own | `saw-bench` |
| `noria` | Lift the water | `water-mill` | set a noria and a flume; water 6 tilled cells | `auto-feeder` |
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
  wage paid to).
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
- **Derived, never saved**: which pieces form a chain, the items in transit,
  a cell's watered flag (from the noria records and the flume's reach),
  the daylight switch's state (from the sun).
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

- **No entity per item in transit.** A chute's items are drawn as instances
  of one batched mesh per item kind in view, placed from the chain's rate
  and a phase; nothing is an Avian body and nothing is an ECS entity per
  item.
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
    noria: (lift_layers: 2, flume_cells: 3, water_radius_cells: 2, max_cells: 12, growth: 1.5),
    fish_trap: (secs_per_fish: 600.0, slots: 6),
    hired_hand: (wage_coins_per_day: 3, from_hour: 6.0, to_hour: 18.0),
    fence: (draw_kw_per_cell: 0.05, wake_cells: 4, scare_s: 20.0),
    saw_bench: (draw_kw: 2.0),
)
```

Validated at load: every count at least 1, every rate and time positive and
finite, `growth` at least 1 (so watering only ever adds), `from_hour` before
`to_hour`. Zero is a valid value where it means none, never a fallback.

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

`saw-bench` is a new station row (append-only) with no hand mode: it only
runs with a motor or on the windmill's floor.

### 13. Game text

Plain and short, from the locale file: "Run on its own", "Hopper empty",
"Bin full", "No power", "No wind", "Watered", "Trap full", "Wages due".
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

## Risks / Trade-offs

- A standing order on every powered station is a lot of reach for one
  control; the alternative, new "auto" station kinds, doubles every row.
- Settling every 10 s means a bin opened mid-settle shows a jump; opening
  settles first, so the player never sees it.
- A watering speed-up is a new crop rule; it only adds, so no world's crops
  ripen later than they would have.
- The hired hand leans on `townsfolk` records and wages that are written up,
  not all built.

## Decisions taken

- Every row of design 2 and every number of designs 3, 11 and 12:
  recommendation taken (ask only with screenshots).
- The owner's words: only the ask in the proposal.

## Open questions for the owner (with the AUTOMATION screenshots)

1. **Chutes fall only.** Options: (a) gravity only, down a layer per 2 cells
   (the plan); (b) flat chutes too, 1 item a second; (c) no chutes, the
   player carries between stations until belts. Recommendation: (a), so
   phase 5's belts are the first thing that moves goods level or uphill.
2. **Watering.** Options: (a) a watered crop grows 1.5 times as fast,
   unwatered as now (the plan); (b) crops need water to grow at all; (c) no
   watering, the noria only fills troughs. Recommendation: (a), because it
   only adds, so no planted field anywhere grows slower than it does today.
3. **Lamps on a line burn by day.** Options: (a) a lamp on the line is on
   until a switch says otherwise, and the daylight switch is how to save the
   day's power (the plan); (b) every electric lamp turns itself off by day.
   Recommendation: (a), because it is what makes the switch worth building.
4. **The set.** Options: (a) the nine pieces of design 2; (b) without the
   hired hand and the fence (the two that lean on other changes); (c) the
   hopper, bin and chute only, the rest later. Recommendation: (a).
