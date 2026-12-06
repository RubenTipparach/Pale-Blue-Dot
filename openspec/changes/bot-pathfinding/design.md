# Design: bot pathfinding and planning

## 1. What the other bots do (read from source, 2026-12-03)

Read at the default branch of each repository on 2026-12-03 unless noted.

### mineflayer-pathfinder (PrismarineJS/mineflayer-pathfinder, master)

- `lib/astar.js`: plain A* over block positions. `constructor(start,
  movements, goal, timeout, tickTimeout = 40, searchRadius = -1)` (line 34).
  It keeps `bestNode`, the node nearest the goal by heuristic (line 49), and
  `compute()` returns `'partial'` with the best node when the tick's
  `tickTimeout` ms run out (line 71) and `'timeout'` past the total
  `timeout` (line 73). `searchRadius` caps cost as `h(start) + radius`
  (lines 51, 95). So a search is sliced over ticks and always yields a path
  toward the goal.
- `index.js`: `thinkTimeout = 5000` ms, `tickTimeout = 40` ms per tick
  (lines 38-39). The bot starts walking the partial path while the search
  continues (`while (result.status === 'partial')`, line 96;
  `astartTimedout`, 458/479). `resetPath(reason)` (line 122) is called on
  `goal_updated` (145), `movements_updated` (150), a `blockUpdate` on the
  path (408-411), `chunk_loaded` (424), `goal_moved` (448), `dig_error`
  (504), `no_scaffolding_blocks` (545), `place_error` (573) and `stuck`
  (645). Every failure is a replan with a named reason.
- `lib/movements.js`: one class holds the rules and costs: `canDig`,
  `digCost = 1`, `placeCost = 1`, `liquidCost = 1` (lines 23-26),
  `allow1by1towers` (31), `allowParkour` (33), `blocksToAvoid` (fire,
  cobweb, lava; 49-53), `scafoldingBlocks` (dirt, cobblestone; 79-81,
  counted in the inventory at 147/158), `maxDropDown = 4` (111). A block's
  dig cost uses the best tool in the inventory; a move that needs a place
  is refused when no scaffolding block is held. Moves: forward, diagonal,
  jump up, drop down, parkour, tower (place under feet), dig down.
- Goals (`lib/goals.js`, read from the README's API list, line numbers not
  taken): `GoalBlock` (stand in it), `GoalNear` (within a range),
  `GoalGetToBlock` (adjacent, to interact), `GoalLookAtBlock`, `GoalXZ`,
  `GoalY`, `GoalFollow` (moving target), `GoalInvert`, `GoalCompositeAny`
  and `GoalCompositeAll`. A goal is a heuristic plus `isEnd`.

### Baritone (cabaletta/baritone, branch 1.19.4)

- `pathing/calc/AbstractNodeCostSearch.java`: A* that keeps
  `bestSoFar[COEFFICIENTS.length]` (line 57) for
  `COEFFICIENTS = {1.5, 2, 2.5, 3, 4, 5, 10}` (69): the best node under
  each weighting of `h` against `g`. When time runs out, the best of these
  more than `MIN_DIST_PATH = 5` blocks from the start (74, 190-196) is the
  partial path. The search runs on its own thread (`isFinished` is
  `volatile`, 59).
- `pathing/movement/Moves.java`: the move set as an enum, `DOWNWARD`
  (31), `PILLAR` (43), `TRAVERSE_*` (55-91), `ASCEND_*` (103-139),
  `DESCEND_*` (151-205, which become FALL for long drops),
  `DIAGONAL_*` (223-265), `PARKOUR_*` (279-315, up to 4 blocks). Each
  computes its cost from the blocks it must break (with the best tool) and
  place, and returns infinity when impossible.
- Segmented paths: a path is planned to a segment's end and the next
  segment planned while the first is walked (`PathingBehavior`, not
  line-referenced here). Recalculation happens when a movement fails or the
  world changes on the path.
- Backtrack cost favoring (`utils/pathing/Favoring.java`,
  `Settings.backtrackCostFavoringCoefficient`, read from the settings docs):
  positions on the previous path are made cheaper, so a replan sticks to the
  old route instead of flipping between two near-equal ones. This is what
  stops the back and forth.
- Processes (`process/MineProcess.java`, `BuilderProcess.java`, read at
  class level): each process turns a task into goals. MineProcess keeps
  known ore positions and makes a `GoalComposite` of them; BuilderProcess
  compares the schematic with the world, chooses placements whose support
  exists (a block is placeable only against a solid face), and paths to
  where it can reach them. Only one process has control at a time, by
  priority.

### Mindcraft and Voyager (LLM agents on mineflayer)

- Mindcraft (`kolbytn/mindcraft`, `src/agent/library/skills.js`): skills
  such as `goToPosition`, `collectBlock`, `placeBlock`, `craftRecipe` are
  JavaScript functions over mineflayer-pathfinder goals; each returns or
  logs a plain message ("Don't have the right tools", "Cannot reach") that
  goes back to the model. Line numbers not taken: the file moves often.
- Voyager (`MineDojo/Voyager`, paper and `voyager/agents/`): a curriculum
  proposes a task, the action agent writes code over primitive skills, the
  game's chat errors and inventory go back as feedback, and a critic checks
  the result; working code joins a skill library. Verified from the README
  and paper; not line-referenced.
- The lesson we take is not the LLM: it is that each skill reports a
  reason, and the layer above reads the reason and chooses differently.

### Minetest / Luanti

- `src/pathfinder.cpp` (luanti-org/luanti, master): `class Pathfinder`
  (line 165), constructed with `max_jump` and `max_drop` (177-185), A*
  (`PA_DIJKSTRA` and A* variants) over node positions on the surface,
  exposed to Lua as `minetest.find_path(pos1, pos2, searchdistance,
  max_jump, max_drop, algorithm)`. It walks only: no dig, no place.
- mobs_redo (`TenPlus1/mobs_redo` on Codeberg, `api.lua`) calls
  `find_path` when a mob is stuck chasing, and can dig or place a block
  ("pathfinding = 2") as a special case. Verified from the mod's docs;
  line numbers not taken.
- So Minetest's own pathing is weaker than ours already; mobs look smart
  because their goals are short.

### What we take

| They do | We have | Take |
| --- | --- | --- |
| Every move costed in one A* | walk, drop, dig in `path.rs`; pillar, leap, bridge outside it on timers | moves into the search (2) |
| Partial path, per-tick budget | 15 ms cap, then nearest state | budget per frame, sliced (2.6) |
| Replan on a named reason | timers, `stuck_s` | sense events (3) |
| Backtrack favouring | nothing | favour last path (2.7) |
| Goals: near, at, reach | ad hoc distances per act | goal types (5) |
| Processes / preconditions | scripted act order | task planner (4) |

### Privileged access against player inputs (owner: "minetest cheats a bit")

| Bot | Smart because of player inputs | Smart because of privileged access |
| --- | --- | --- |
| mineflayer-pathfinder | all moves: it is a client sending walk, look, dig, place packets | none for actions; reads chunks a client receives |
| Baritone | all moves; runs in the client, presses the player's keys | none for actions; reads the client's loaded world, can cache seen chunks |
| Mindcraft / Voyager | skills over mineflayer | Voyager's set-up uses server commands (`/give`, `/tp`, clear inventory) between tasks; some Mindcraft modes allow `/` commands |
| Luanti `find_path` and mobs | walking along the path | mobs and NPC mods move by setting the object's position, dig and place with `minetest.set_node`/`remove_node`, WorldEdit-based builders paste schematics, all read the map directly |

We copy only the left column for acting: the bot walks, looks, clicks, presses
F and picks the hotbar (CLAUDE.md demos rule). Reading is fine and is the
right column's only part we keep: terrain columns and edits, the site's plan
and rules, refusal keys, what a client sees. We cannot copy schematic pasting,
teleporting, `set_node` or `/give`: a plan step that needs them does not exist.

## 2. Route search (phase 1)

### 2.1 State and neighbours

A state is `(cell, layer)`: a finest cell key and the layer the feet stand
in (1 m layers from `column::BASE_M`). Neighbours come from the topology's
explicit tables: 6, or 5 at the twelve pentagons. The `Ground` trait in
`path.rs` already asks for `neighbours(cell)`; it stays, so tests give small
hand-built grids including a pentagon. Cell centre spacing is about 2.83 m;
the heuristic is great-circle distance in metres plus layer difference, which
is admissible because every move costs at least its distance.

### 2.2 Moves and costs (metres of walking equivalent)

| Move | Needs | Cost |
| --- | --- | --- |
| Walk | neighbour's feet and head open, floor solid, rise 0 | spacing |
| Step up 1 | as walk, rise 1, head room over own cell | spacing + 1 |
| Drop | fall of 1..=`max_drop` (3) layers, landing solid | spacing + 0.5 per layer |
| Jump gap | one cell open to below `max_drop`, the next standable at the same or lower layer | 2 x spacing + 2 |
| Dig through | each block in feet/head of the target, by material and the best tool held | spacing + sum(dig time x 4) |
| Bridge | a placeable block in the pack, target floor open | spacing + `place_cost` (3) |
| Pillar | a placeable block, head room above, in the same cell | `place_cost` + 1 per layer |
| Swim | water at the feet; deep only if the goal is across | spacing x 2 |

Dig time is the game's own (`pbd_core::dig` hardness and tool tier), the
same numbers the player's dig takes, so the plan and the act agree. A move
whose block the held tools cannot break is not offered (as Baritone returns
infinity). Places are counted along the path: a path needing more blocks
than the pack holds is cut at the last place it can afford, and the plan
adds "get blocks" before it (4).

### 2.3 Forbidden cells

Never dug, never placed into:
- a site's plan cells that are not yet built (it would dig its own job) and
  its built pieces;
- a site's scaffolding: blocks the bot placed inside a site are marked
  scaffolding (owner's rule) and may be dug only by the site's own clear-up
  step;
- stations, lamps, chests, crops, fences: `Block::Never` today;
- water deeper than the wade limit unless the move is Swim and the goal
  allows it;
- cells outside loaded columns.

### 2.4 Goals

`Goal` is a heuristic and an `is_end(state)`:
`At(cell, layer)`, `Near(point, r)`, `Reach(cell, layer)` (stand where the
block is within the hand's reach and in line of sight, for dig, place, F),
`Any(Vec<Goal>)`. Phase 1 builds `At` and `Reach`; the rest in phase 2.

### 2.5 Plan output

A plan is its steps (as today), each with the move kind and its digs and
places. The follower does them in order: aim, right tool or block in hand,
act, step in.

### 2.6 Budget and threads

The search expands at most N states per frame (start N = 2000, measured on
the desktop) and resumes the next frame, like mineflayer's `tickTimeout`.
After 0.5 s with no arrival it returns the best partial path (Baritone's
coefficient set, at least 5 m from the start) and the bot walks it while the
search goes on from its end. Phase 2 moves it to a worker thread on a
`GroundSnapshot` (`bot-path-planner` 14.2, 14.3). Target: the bot never adds
more than 1 ms to a frame (60 fps rule).

### 2.7 Favouring the last path

States on the previous plan cost 0.5 x on a replan (Baritone's backtrack
favouring), so a replan keeps the route it had unless something changed
on it.

### 2.8 Replans

On a sense event (3) that names the step's cell, on an edit to a cell the
plan crosses (phase 2: watch the edit log), or when a step's progress check
fails (no metres closed in 3 s). Never on a bare timer.

## 3. Reading the game: `BotSense` (phase 1)

**Superseded in part by the owner, 2026-12-03:** "there should be no reacting
to anything, it should all be deterministic, and have detectors for stuck, and
explain why it got stuck". So `BotSense` is kept as the record of what the game
showed, and the reaction table (3.2) becomes a prediction check: each step
carries the prompt or piece state the plan expects, and any other key is a
stuck detector's finding (section 4.5). Nothing below that says "react" stands.

### 3.1 The event

Every place the game shows the player a prompt, refusal or hint also sends
`BotSense { key: &'static str, args, cell: Option<CellKey>, at: f64 }`: the
locale key it passed to `tr`/`tr_with`, its named arguments, and the cell it
concerns. The shown text is unchanged; the bot reads the key, never the
English, so a translation cannot break it. Sources: the F prompt
(`Interact::now`, `interact.act.*`), placement and dig refusals
(`digging.rs`: no room above, out of reach, wrong tool), the building
planner's site checks (`Build the gate first`, missing materials), crafting
and station refusals, pack full.

The game already has the keys; the change is a one-line send next to each
`tr` that a refusal uses. A test lists every `tr` key under the refusal
prefixes and fails if one has no reaction row (3.2), so a new refusal cannot
be silently ignored.

### 3.2 Reactions

A table in RON (`assets/config/bot_sense.ron`) maps a key or prefix to a
reaction:
- `Replan(reason)`: the route (no room above, out of reach);
- `Need(item | tool)`: adds a step to the task plan (wrong tool, missing
  material, no block to place);
- `Prereq(from args)`: the site names the piece first; the task planner
  reorders (4);
- `Skip(cell, s)`: the target is refused for now; mark it forbidden for a
  while;
- `Done`: the F prompt offers the act the step wants; press F.

This replaces the Site-only reading the shipyard work is adding inside
`Site`, and the `NO_ROOM_ABOVE` atomic. They move onto `BotSense` in the
same commit that builds it.

## 4. Task planner (phase 1)

### 4.0 Headline: one command, the whole plan up front (owner, 2026-12-03)

"if I say 'build a shipyard' the bot should have its moves planned out
exactly". `Build("shipyard")` runs the planner to the end before any input:
site placement (the planner's own placement check), levelling cells, trees to
fell, every piece in buildable order, deposits and when, tools, scaffolding,
the route to each work spot (route searches run in the plan phase, budgeted),
and the final hammer. The plan is a numbered list in the readout and in
`target/bot/plan-<goal>.txt`; `--bot-plan-only` writes it and stops, so it can
be checked first. Execution follows it; only a surprise (a `BotSense`
refusal, an edit on a planned cell, a blocked route) replans from that step,
and the diff of steps is logged and shown. A unit test plans the shipyard on
a fixture world and replays the plan through the site's rule functions,
asserting no refusal.

### 4.0a Resources and test allowances (owner: "for specific tests it can request basic resources")

The plan lists every resource it needs (site bill, recipes, tools) and its
source: in the crate, in the pack, gathered (a sub-plan of Fell, Mine, Dig
steps) or crafted (a Craft step and its inputs, recursively).

A test run may declare an allowance, e.g. `basic: [stone, planks, gravel,
logs, rope], tools: [pickaxe, axe, shovel, hammer, mallet]`. For a good on
the allowance the planner may issue `Request(good, count, crate|pack)` in
place of the gather sub-plan, sized to the shortfall and never into a full
pack. Each request is a numbered plan step, a log line (`REQUEST 656 stone
into the crate (test allowance)`), a readout line and a video caption. A
request only supplies goods: it never builds, places, moves the player or
changes the world. With no allowance (a gameplay demo) every good is
gathered or crafted by inputs. This replaces `--yard-kit`'s fixed fills.

Example allowances:
- **Shipyard test**: `basic: [stone, planks, gravel, logs, rope, iron,
  cement], tools: [pickaxe, axe, shovel, hammer, mallet]`. Smelted goods
  (iron, cement) are requested, so the shipyard test does no smelting.
- **Smelting test**, separate: allowance `tools: [pickaxe, shovel]` only;
  the plan does the smelting chains itself (mine ore and fuel, build or reach
  the furnace, smelt iron, burn and mix cement) through inputs, with no
  `Request` of a smelted good.

Hard rule beside it: no build tools, no teleport, no set-node, no state set
behind the player's back. A request of goods under a declared test allowance
is the only exception, and it is always shown.

### 4.0b Determinism and stuck detectors (owner, 2026-12-03)

- The plan is a pure function of (goal, world snapshot, rules, allowance):
  `BTreeMap`/sorted `Vec` only, ties broken by cell key then layer.
- Execution follows it. Detectors, each with a diagnosis
  `{step, detector, expected, observed, cause}`:
  - no progress toward the step's target for N s (3 s);
  - off route: the feet more than one cell from the planned route;
  - a prompt or refusal key the plan did not predict;
  - an act that did not change what it expected (piece state, pack, crate);
  - a resource short of the step's need.
  Cause text is derived from which detector fired and the snapshot (a route
  cell now solid that was open in the snapshot; a refusal whose rule the
  plan's prerequisite order missed).
- Output: the readout, `BOT_STUCK <step> <detector> expected=... observed=...
  cause=...` in the log, and `target/bot/stuck-<goal>.txt`.
- After a stall: stop and report. A test may set `replan_once`, which plans
  again from the current snapshot with the diagnosis kept in the file.

### 4.1 Shape

A goal-oriented planner in the GOAP and HTN family, kept small:
- **World facts** read from the game each plan: pack and crate contents,
  tools held, site stage and built pieces, known trees and stones near.
- **Actions** the bot already knows, each with preconditions and effects
  taken from the game's own data: `Fell(tree) -> logs`, `Mine(block) ->
  stone`, `Craft(recipe)` (the recipe table), `Deposit(crate, item)`,
  `Take(crate, item)`, `Build(site, piece)` (needs the piece's
  prerequisites from the site's stage data, and its bill in the pack),
  `Clear(cell)`, `GoTo(goal)`.
- **Methods** (HTN) for the big goals: "build the shipyard" expands to its
  stages in the site's own order; each stage to its pieces, each piece to
  "have its bill" then `Build`.

Expansion is backward from the goal: a precondition unmet adds the action
that meets it, cheapest first by route distance and dig cost; a plan is a
list ordered by dependencies. Search is bounded (depth 12, 500 nodes) and
plain Rust, deterministic for a given state.

### 4.2 Same data as the refusals

Preconditions are read from the functions the game uses to refuse: the
site's `can_build(piece)` that returns "Build the gate first" returns the
same prerequisite as data to the planner. One implementation of the rule
(CLAUDE.md, "one authoritative implementation"). Where a refusal has no
such function yet, the function is extracted from the refusal code first.

### 4.3 Running it

The plan is a checklist shown in the bot readout (`think.rs`): done, now,
next. Each step is a route search to its goal (2) and one act. A step's
success is its effect seen in the world facts. A failure or a `BotSense`
reaction replans from the facts now; the same step with the same target is
never tried twice in a row (it goes on a short skip list), which is what
ends the back and forth.

### 4.4 Example: fell a tree and stock the crate

Facts: pack has an axe, crate needs 20 logs, trees at 30 m and 80 m.
Plan: GoTo(Reach tree A) -> Fell A -> (pack full?) GoTo(Reach crate) ->
Deposit logs -> GoTo(Reach tree B) -> ... until 20. A refusal "pack full"
inserts the deposit early.

## 5. Acts as goal + action (phase 2)

Site, Fell, Mine, Deposit, Fish, Till each become a planner action whose
route is a `Goal` (`Reach` for most, `Near` for fish) and whose act is the
existing hand code. Their own walking, stuck clocks and get-out calls go.

## 6. What it replaces

- The stuck watch's timed escalations (`stuck_s > 1.5/3/4/6/10`) and
  `stuck_at`: replaced by progress checks and replans (2.8).
- `dig_through`, `Through`, `blocked_here`: dig moves in the search
  (`bot-path-planner` 3.2).
- Pillar, Leap, step and bridge as separate acts: moves in the search.
- The get-out routine stays as the last fallback when the search finds no
  path at all (CLAUDE.md, "A bot is never stuck"); it is the plan's Pillar
  and Dig moves run in place, not a separate rule set.
- `NO_ROOM_ABOVE` and the Site refusal reading: `BotSense`.

## 7. Tests

Unit tests in `path.rs` on hand-built grounds, including a pentagon:
- around a pentagon: a route that crosses a 5-neighbour cell has the right
  length and never steps to a sixth neighbour;
- out of a pit 4 deep with blocks in the pack: pillar; with none: stair cut;
- over a 1-cell gap: jump; a 2-cell gap with a block: bridge;
- up a 3-block cliff with placement: steps placed; without: dig a stair;
- scaffolding and plan cells never dug; a station never dug;
- the budget: a search over N expansions returns partial, and resumes to the
  same plan as one unbounded run;
- favouring: a replan with an equal alternative keeps the old route.
`sense.rs`: every refusal key has a reaction row; a reaction table test.
`plan.rs`: the shipyard plan orders the gate first from the site data; a
"pack full" event inserts a deposit; a failed step is not retried.
Showcase gate (desktop session): the shipyard run from a fresh camp to the
finished yard with no `SHOWCASE_STALL` and no step repeated more than twice,
the checklist on screen; F3 shows no frame over 16.7 ms from the bot.

## 8. Recommendations taken (ask only with screenshots)

- No LLM; a fixed planner over known actions. Recommendation taken (ask
  only with screenshots).
- Costs in metres of walking, `place_cost` 3, dig at 4 x dig seconds, drop
  max 3, jump gap 1 cell. Recommendation taken (ask only with screenshots).
- Keys, not text, are what the bot reads. Recommendation taken (ask only
  with screenshots).
- The get-out routine stays as the last fallback. Recommendation taken (ask
  only with screenshots).
- The checklist in the console readout, not on the game screen (notes stay
  out of the game). Recommendation taken (ask only with screenshots).

## 9. The route model sees built pieces (found 2026-12-04)

`Build("shipyard")` on `yard-cp` stalled at step 2, the caisson gate, three
runs out of three. The gate itself was never the problem: measured from the
bot's own aim, `can_place` allowed it and F offers it from within reach
(5 m) of its stand. The bot never got nearer than 12.2 m. Each run ended on
`BOT_STUCK step=route ... from 1326179871/146 into 1326175775/137 ... here
Air over Air`: the bot stood on a built piece where the terrain reads air,
and the route asked for a move the walk's collision with the pieces refused.

The route model's world (`solid`, `water`) read terrain materials only, so
the dock walls, the dock floor, the scaffolding and the gate did not exist
for it: it planned through walls and stood the bot on nothing.

Fix, one definition shared by the dry run, the stands and the walk's
route:
- `dry::PieceBlocks::of(built pieces)`: every built piece's
  `Shape::filled_blocks` (the same blocks the dry run marks solid after
  building a piece, and the same ones "Stand clear" checks), plus a yard's
  scaffolding block (staging is stood on), as solid; and every built edge
  piece (a wall with no doorway, a yard's dock wall or gate) as a barrier between
  its two cells over the layers it stands through (a storey; a dock wall
  and a gate from their layer to the coping).
- `World` carries it; `Sim::open` reads its blocks as solid, and a move
  between two cells is refused where a barrier stands at the feet's or the
  head's layer.
- Test: `a_route_never_crosses_a_built_wall_and_stands_on_a_built_floor`.

### 9.1 Water in the route model (found 2026-12-04, the next stop)

With the pieces in, the next `Build("shipyard")` stopped at
`from 1326163489/145 into 1326163490/138 ... here Air over Water, next
Water over Stone`: the route model's drop fell to the first ground below and
counted water as open, so it asked for a 7-layer drop through the flooded
basin. The walker has no buoyancy (it sinks under gravity unless Space is
held), but the walk held W toward the next cell and never went down a
layer, so the stall detector fired.

- A drop stops at the water's surface: a swimmer floats there.
- A swim down is a move of one layer within a cell through water, and a
  swim up one layer to the surface. The walk does them as the walker
  allows: no W, Space let go to sink a layer, held to rise one. The route
  stall detector already wants one block's progress in 4 s, which a sink at
  about 2.5 m/s makes.
- The route is the cheapest, not the shortest: a move into or on water
  costs 4 more than a dry one, so a dry way round is taken where there is
  one.
- A dry stand is taken before one in water: a piece reached from the rim
  (within 5 m of the eye) is struck from the rim, and the basin is entered
  only for a piece no dry stand reaches.
- Tests: `a_route_into_water_stops_at_the_surface_and_swims_a_layer_at_a_time`,
  `a_dry_stand_is_taken_over_one_in_water`.

### 9.2 The last layer: to the cell's middle (found 2026-12-04)

The next stop after 9.1 was a layer over the basin floor:
`from 1326163490/139 into 1326163490/138`. Measured with `PBD_WALK_TRACE`:
the walker was not treading or floating (eyes under, not grounded,
velocity zero). It was at rest a layer up, its footprint (0.3 m round
the axis) on the higher step at the cell's edge. The walker's support is
the highest floor under its footprint, so a body at a cell's edge stands
on the edge's step. The swim within a cell let go of steering, so it never
moved off that step.

Fix in the walk, not the plan: a swim down or up within a cell first
steers to the cell's middle (W toward it until within 0.4 m), then sinks
or rises. The plan's block stays where the bot will be: the cell's middle
at that layer. The treading rule (`walking::treads`: only from a grounded
wade, and only while the bed is within the wading depth) does not apply in
the basin's 5 layers of water, so the route model's stand on the flooded
floor is a place the walker can hold.

### 9.3 The bot read its own block one layer high (found 2026-12-04)

9.2's centring did not move the stop. Measured with a footprint trace
(support and ceiling at all five footprint points, and their source):
the walker stood on the basin's terrain bed, feet at -6.99 m, support
-0.01 m at every point, from the terrain, no piece, water 7.0 m deep.
The walker was right. The bot was not: `feet_block` took the layer from
`Sight::feet`, which is the walker's `Position`, the capsule's CENTRE,
0.9 m over the feet. Every block the walk's route read came out one layer
high, so on the floor at 138 it thought it was at 139 and waited to sink.

Fix: `feet_layer` takes the centre's altitude less `HALF_HEIGHT`
(`the_feet_layer_is_read_at_the_feet_not_the_centre`). The swim centring of
9.2 stays: it is right on its own, but it was not this stop's cause.

### 9.4 The bot digs only a site's dig pieces (found 2026-12-04)

`yard-cp`'s basin is flooded. Traced in its journal: the basin cells were
dug dry; then, at about 5627 s of world time, the bot dug a shaft straight
down in a bank cell beside the basin (1326155299, layers 144 to 140), a
cell the plan only stands in, and in the same ticks `water:flow` filled the
basin from it. The game let no water in early: water ran into an opening
below the sea, as it does. The shaft was the bot's (the old reactive
tunnelling).

Guard: `dry::DigGuard` (every site's pieces' cells; only their `Dig` and
`SeaCut` blocks may be dug there), published by `bot_build::guard_digs` and
applied where the bot's work stroke is pressed: a stroke whose aimed block
it refuses is dropped. Off a site nothing changes. Test:
`the_bot_digs_only_the_sites_dig_pieces`. Whether a player may dig a yard's
bank before the cut is the owner's (raised separately).

### 9.5 At the stand the strike does not walk (found 2026-12-04)

Measured with a footprint trace and the route's own altitude: the walker
was right every time (on the basin's terrain bed at -6.985 m, 7 m of
water, no piece under it, not treading), and `feet_layer` read it right.
The body bobbed: each time it reached the floor at its stand, the
`Build` act handed over to the older `site` act, whose own walk ("route
blocked at a cell 1.7 m off; planning round it") swam and jumped toward
the piece, lifting the body back a layer at about 1.9 m/s, so the route
found the bot off its stand and the progress check fired.

Fix: at the plan's stand, what the `site` act asks for is kept to the
look, F and the work stroke (`strike_only`): the plan says where the bot
is when it strikes, and nothing else moves it there.

### 9.6 Build strikes the plan's piece itself (2026-12-04)

With 9.5 the bot stood still at its stand and never pressed F: the older
`site` act chose its own target (it aimed the seaward bank, a later stage)
and, without its walk, never lined up. `site` is out of `Build` now. At
the stand the act looks at the planned piece's reference point
(`build_mode::reference`, the point F's aim scores against), and:
- a dig piece: the pickaxe in hand (a `Hand` act first if not), then the
  work stroke at its block (the dig guard allows only that block);
- any other piece: F held only while F names the planned piece with no
  refusal (`bot_build::aimed_is_planned`). F naming another piece is the
  watch's prompt-mismatch stall, which names both pieces.

### 9.7 Breaths are planned (2026-12-04)

The stand on the flooded floor is 7 layers under; after 20 s the bot's
reactive surfacing took it off its stand. The plan now carries the breath:
- `World` knows the breath (`survival.ron` `breath.under_s`, 30 s) and each
  piece's strike time (its strokes on the beat, the slowest striker).
- `dry::plan_breaths` walks the stands in order, adding the seconds under
  water: the swim between stands (0.8 s a block), 1 s to aim, the strike.
  Before a piece whose work would run past the breath less 8 s, it inserts
  `Act::Surface { cell, layer }` from the stand the bot is at; the count
  starts again from the surface, less the swim down.
- The act carries it out: straight up (Space, no W) until the eye is out,
  then held at the top for the refill (`breath.refill_s` + 1 s), then on to
  the next stand by the planned route.
- The reactive surfacing does not fire in a planned build before the
  breath is nearly out (`under_s` - 3 s); if it does, it is a stall with
  its cause ("the dry run's breath sums missed this stretch"), and the body
  still comes up.
- Test: `breaths_are_planned_when_the_work_under_water_runs_past_the_breath`.

### 9.8 One world for the walker and the route model (2026-12-04)

Three stops in a row (9.0's pieces, 9.1's water, then an edge on dry land
between 1326179870/145 and 1326179871/145) were the route model missing
something the walker collides with. The route model kept its own list of
solids; the walker asks the terrain and every piece through `Meets`. Two
lists that must agree do not (CLAUDE.md, "one authoritative
implementation").

`walking::WalkWorld` (a system parameter over exactly the resources the
walker collides with: the contact terrain, the towns' pieces, the player's
builds with the sites' scaffolding and hangars, the roads, the
townspeople, the ships' decks) gives `WalkQuery`:
- `passes(from, to)`: the walker's own sweep from one block's centre to
  the next, at the higher of the two (a step up is a jump), refused where
  the walker would be, with the reason;
- `piece_solid(cell, layer)`: a block a piece fills as the walker meets it
  (inside a piece's solid, or a piece's floor in its upper part).
The route model's `World` takes `passes` and builds `solid` from the
terrain's material and `piece_solid`; every move between cells asks
`passes` (memoised per plan). `bot_build`'s plan and the walk's route both
build their `World` from it, so the plan cannot route where the walker
cannot go. A stall at an edge now says the walker's own reason.
`dry::PieceBlocks` stays for what the plan builds later in its own
simulation. Test: `the_route_query_and_the_walker_agree_on_every_edge_of_a_cell`
(a cell's six edges, one walled: the query and a walking body agree).

### 9.9 The walker's own step for the route model (2026-12-04, in progress)

Measured on `yard-cp`: with a plain sweep, `passes` refused 769 edges as
"a rise" on level ground (stopped on the first piece of the sweep, no
slides). Now:
- `step_body` is the walker's move (the sweep, its slides along a face, the
  turned tries), pulled out of `resolve_ground`, which calls it;
- `WalkQuery::passes` runs a ghost body through `step_body` tick by tick at
  the walk speed, falling where unsupported, floating in water, a step up
  starting at the higher layer;
- the route model's solid and water come from the walker's own contact
  column: solid is "under the floor the walker stands on" (`block_solid`,
  the run's drawn top), its material where the column is not loaded;
- the dry run asks the walker only of moves the blocks allow, and logs the
  refused edges grouped by the walker's reason.
Tests: the query against a walking body on every edge of a cell, walled
(`..._on_every_edge_of_a_cell`), at a wall corner (`..._at_a_wall_corner`)
and in water (`..._in_water`).

Still open (measured after the merge, `776724ff`): the dry run fails 24
steps, all "no route" between stands on the basin's sides at layers 139 to
143. The refused edges: 759 a rise at a cell's edge (the ghost, walking
straight at the next cell's middle as the bot does, meets a higher third
cell under its footprint at the shared corner), 70 inside a piece, 56
under a ceiling. Next: list the refused edges on each failing route, and
for edges the walker truly refuses give the plan a different stand or a
scaffold step; or let the route aim off the middle where the corner, not
the cell, refuses.

Update (2026-12-04, after the merge): the dry run on `yard-cp` reaches 0
failing steps. What closed the 24:
- `block_solid` is asked where the walker's feet would be, on the tier or
  off it (the height field): off the tier it had answered nothing, and a
  stand 4 m inside a bank was taken as open;
- the plan's own digs: the dry run plays them forward, the walker answers
  for the world as it is now, so in a column the plan has dug or placed by
  that step the block model answers (it holds the digs), the walker
  everywhere else;
- the plan starts from the bot's feet, so the first walk is checked too.
In the run: the route's progress is distance closed (0.3 m in 4 s), not a
block's change, which a swim at a fifth of the walk's speed missed; the
reach clock starts once the aim is on the planned piece; the walk's route
is tried from the feet's block and the one over and under it (a ramp
between layers).
Next stop: the walk, replanned from partway along the planned route
(1326179871/144), finds no route to the gate's stand that the plan's own
route from the start found.

### 9.10 The walk follows the plan's own path (owner's rule, 2026-12-04)

The dry run passed from the bot's feet, and the walk, re-searching its own
route from partway along, found none: two route searches (different areas,
different memos) that disagreed. The owner's rule: deterministic, no
reacting. Now:
- the dry run keeps each walking step's path, block by block, from where
  the bot is before the step (the last stand, or its feet) to the step's
  stand (`dry::paths`);
- the walk follows that path exactly (`dry::along`): it heads for the next
  waypoint; a feet block a layer off a waypoint counts as on it (a ramp
  between layers); over a waypoint in its own cell in water it sinks back
  to it (after a planned breath); at the path's end it is at the stand;
- anywhere else is off the path: a stall (`off-path`) naming the waypoint
  and the walker's own reason. No progress toward the next waypoint (0.3 m
  closed in 4 s) is a stall naming the waypoint too. The walk never
  searches: the route builder in `showcase/build.rs` is deleted.
Test: `the_walk_consumes_the_plans_path` (the follower's rule, and the dry
run keeping a step's path from the start).

Run notes for 9.10 (2026-12-04): to follow the plan's path the walk also
- starts the plan from the feet once they have held one block for a
  second (a load's rescue lift settles first);
- counts the feet on the path within 1.6 m of the planned segment and 2
  layers (a drop off a ledge lands beside the line);
- presses forward only once facing the waypoint within 20 degrees;
- holds Space in water unless the next waypoint is lower (the walker has
  no buoyancy; the route model's swimmer floats at the top), and rises back
  to a waypoint over it in its own cell after a drop into the water.
With these the caisson gate (step 2) was built on `yard-cp`: the first
piece of the planned build.

### 9.11 At the stand, hold F (2026-12-04)

The game now does the strike's work itself: F on a site piece takes the
tool its material needs from the pack (hammer, mallet, shovel or pickaxe)
with nothing held, F on any site cell digs the nearest dig block in reach and
turns the view to it, pieces are aimed by their drawn span, nobody is told to
"stand clear" (the player is pushed out), and a piece takes half the strokes.
So the Build act no longer lines up an exact aim and waits for F to name the
planned piece before pressing it (9.6's gate, `aimed_is_planned`): at the
plan's stand it looks toward the planned piece and holds F, as a player does.
The watch's detectors are unchanged and still diagnose a piece struck off the
plan, an unpredicted refusal, or a stand that does not reach. The dry run and
the walk along the plan's own path (9.10) are unchanged.

Proved on `yard-cp` (2026-12-04, desktop, `fast` build): the act walked to
each of the yard's last five keel blocks and built them with F held, the yard
going from 162/167 to done in about 25 s; the panel moved on to "Build the
scaffolding". Still open: past the yard, step 17 (a yard scaffold) stalls on
the reach detector with "F offers nothing" while the game shows "Build
scaffolding" on screen; the detector reads the aimed piece from a feed that
is empty while F is held, and is to be fed from the same prompt the HUD
draws.
