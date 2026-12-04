# Bot pathfinding and planning: what Minecraft and Minetest bots do that ours does not

## Why

The owner, 2026-12-03: Minecraft and Minetest bots are "way smarter" than the
showcase bot, "you should look at how they work". Then the priority: "route
search at least, reading the prompt text and reacting to it", and "some way to
plan stuff instead of this dumb back and forth trying to do complex tasks".

Read side by side (design 1), the difference is not cleverness. Those bots
have three things ours has only in pieces:

1. **One costed search that owns every move.** mineflayer-pathfinder and
   Baritone put walk, step, drop, jump, dig, place and pillar into the same
   A* with a cost each, so "dig through", "tower up" and "bridge" are just
   cheaper or dearer edges. Being stuck is a replan, not a routine.
   Ours has an A* (`bot-path-planner`, `showcase/path.rs`) with walk, drop and
   dig only; pillar, leap, step and bridge live outside it in the get-out
   routine and the stuck watch, driven by timers (`stuck_s > 4/6/10 s`).
2. **The game's own errors as input.** mineflayer resets the path on
   `dig_error`, `place_error`, `no_scaffolding_blocks`, `block_updated`;
   Voyager and Mindcraft hand the game's error text back to the planner. Ours
   guesses from geometry and time, and reads refusals only through ad hoc
   atomics (`digging::NO_ROOM_ABOVE`) and a Site-only check being added now.
3. **A plan of the task, not only of the route.** Baritone's BuilderProcess
   orders a schematic's placements by what supports what; MineProcess knows
   what it needs and where it is; GOAP and HTN planners (F.E.A.R.) chain
   actions by preconditions. Ours runs acts in a scripted order and finds the
   order is wrong by being refused ("Build the gate first"), then walks back
   and forth.

## What changes

Phase 1 (the owner's minimum, built first):
- **Route search with costed moves**: the `path.rs` A* grows the moves it
  lacks (step up, pillar, bridge, jump a gap, swim) with costs, forbidden
  cells (site plan cells, the site's own scaffolding, stations, deep water),
  a node budget per frame and partial paths.
- **Reading the F prompt and refusals by locale key**: one general
  mechanism, `BotSense`, that records every prompt, refusal and hint the
  game shows the player as its locale key and arguments, and a table that
  maps a key to a reaction. It replaces the Site-only reading the shipyard
  work is adding, and the `NO_ROOM_ABOVE` atomic.
- **A task planner**: a small precondition planner over the bot's known
  actions. A goal ("build the shipyard", "fell a tree and stock the crate")
  is expanded into a dependency-ordered checklist from the game's own rules
  (stage order, piece prerequisites, bills of materials, tools, what is in
  the crate and the pack). It is shown in the bot readout; each step is a
  route search plus one action; a refusal or failure replans from the state
  now, never retries the same step.

Phase 2: goals as in mineflayer (near, at, reach-to-interact) for every act,
acts rewritten as goal + action, incremental replan on world edits, the
search on a worker thread, and the get-out routine retired to a fallback.

## Not in this change

- An LLM in the loop. The planner is a fixed search over known actions.
- Any change to game rules: the bot reads them, it does not get new ones.
- Code. This is the write-up; building it is a separate request.

## Impact

- `crates/pbd-app/src/desktop/showcase/path.rs` (moves, budget),
  new `showcase/sense.rs` (prompts and refusals), new `showcase/plan.rs`
  (task planner), `showcase/think.rs` (checklist in the readout),
  `showcase.rs` (acts become goal + action; patches retired).
- The game's refusal points publish a key event (`interact.rs`,
  `digging.rs`, the building planner's site checks); the shown text is
  unchanged.
- Builds on `bot-path-planner` (the search) and `bot-rescue` (get-out); it
  supersedes their open tasks where noted in `tasks.md`.
