# Design: infrastructure-missions

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). Counts and
coins are first guesses to tune. Every choice the owner did not make is
marked **recommendation taken (ask only with screenshots)**. The tree is
M33's INFRASTRUCTURE tab (`docs/mockups/mission-tree.html#infrastructure`).

## Context

- **The owner, 2026-11-27**: "where are missions for infrastructure and
  power", and, on this tree's first draft, "Maybe move roads over to this
  section".
- **Phase 4a, infrastructure** (owner, 2026-11-26: "phase 4 is two parts
  that can be worked on in parallel: infrastructure and survival"): town
  building and early power (CLAUDE.md, "The first game loop").
- **Civil works are dropped** (owner, 2026-11-29: "I would get rid of civil
  works, just the ability to build those town walls would be nice, you can
  roll that into the ouse building/architecture system"; and "make the wells
  part of the building planner too"). Town walls and wells are building
  planner presets (`building-planner` design 13 to 22); this tree's Civil
  works branch is replaced by a short Town walls branch.
- **The starter tree** (`missions.ron`) and **the town tree**
  (`town_missions.ron`, record `town_missions`) are built. The town tree's
  rules: its own file, its own record, its own tab; a strict tree, one parent
  each; no mission of one tree is a parent of another's; extra needs are
  hidden `after` gates. Its trunk is Meet the townsfolk, Buy and sell, and
  **A job from the board** (`first-job`), off which every branch hangs.
- **The town tree's Roads branch is in the game**: `grinder`, `crush`,
  `mixer`, `gravel`, `mark`, `pave`, `join` (`townsfolk` design 39 to 41;
  `town_missions.ron`'s `awaited` is empty, so `stake`, `mark` and `pave` are
  raised). Its Carts branch hangs off `pave`, which unlocks `wheel`.
- **Early power** (`early-power`) planned a tree of its own, POWER, opened by
  the starter tree's "The iron age" (`iron`), with one cross-tree hidden gate
  (`town:grinder`). None of it is built.
- **The building planner is built** (`building-planner`): presets set out as
  a site, built piece by piece, the `site` and `blueprint` records. **Towns
  that grow on the grid are not** (M15, M22; phase 4).
- **Player roads bridge water** with a plank deck up to 6 cells (`townsfolk`
  design 42); a ford is a shallow crossing.

## Goals / Non-Goals

**Goals**: one tree for phase 4a, with town growth, town walls, roads and
power as its branches; the roads moved from the town tree without losing a
player's progress; early power kept whole as a branch.

**Non-Goals**: building the systems the branches need (town growth, town
walls and wells, early power: each is its own change); M20's power ladder past early
power; any change to the starter tree.

## Decisions

### 1. Its own tree, opened by "A job from the board"

- **A third tree**, as the town tree is: `assets/config/infrastructure_missions.ron`
  (the same `MissionFile` shape), its own `Chain`, its own record
  `infrastructure_missions`, its own tab INFRASTRUCTURE on the Missions
  screen. Ids are their own namespace.
- **It opens when the town tree's `first-job` is done.** That is the town
  tree's natural end point for this purpose: the last mission of its trunk,
  the one every town branch hangs off, and the one the Roads branch hung off
  until now. Why this one and not a later one (recommendation taken, ask only
  with screenshots):
  - the roads move here (decision 3), so a player who could start paving
    yesterday must be able to start it today: opening at `first-job` keeps
    the moved missions open at exactly the moment they were;
  - town walls and town building are town work: a player has met the town,
    traded and done a job for its board before the town asks for wells and
    walls;
  - "after the whole town tree" (34 missions) or after "Join a town" would
    shut away the roads behind work that has nothing to do with them.
- **The opening is the tree's own rule, not a gate on a mission**, as the
  town tree's opening on `Reach town` is: the first `job` hand-in that
  finishes `first-job` writes the record and opens the root. Until then the
  tab is not shown.

### 2. The tree

A strict tree: every mission one parent (the only line drawn), hidden
`after` gates for extra needs. **New** marks an objective kind or thing the
game does not raise yet (decision 7). Status: **in the game** (moves as it
is), **today** (the systems are built; only the mission and its kind are
new), or **waits on** a named unbuilt system.

Coins: the moved missions keep theirs; Town walls and Town pay coins (the
town pays for its works); Power pays none, as early-power had it.

**0. Stoneworks** (the trunk; moved from the town tree's Roads)

| id | Mission | Parent (after) | Objectives | Unlocks | Coins | Status |
| --- | --- | --- | --- | --- | ---: | --- |
| `grinder` | Build a grinder | (tree opens) | craft and place a grinder | `crushed-stone` | 10 | in the game |
| `crush` | Crush stone | `grinder` | make 9 crushed stone | `mixer` | 10 | in the game |
| `mixer` | Build a mixer | `crush` | craft and place a mixer | `mixed-gravel` | 10 | in the game |
| `gravel` | Mix gravel | `mixer` | make 8 gravel | `survey-stakes`, `bp-palisade` | 10 | in the game; `bp-palisade` new |

**1. Roads** (off `gravel`; moved, plus one)

| id | Mission | Parent (after) | Objectives | Unlocks | Coins | Status |
| --- | --- | --- | --- | --- | ---: | --- |
| `mark` | Mark a road | `gravel` | `stake` 2; `mark` 8 cells | | 10 | in the game |
| `pave` | Pave it | `mark` | `pave` 8 `gravel` | | 30 | in the game |
| `join` | Join a town | `pave` | `pave` 1 `joined` | | 60 | in the game |
| `two-towns` | Town to town | `join` | `pave` 1 **`towns`** (new thing) | `milestone` | 80 | today |

`towns` counts once when the player's paved road, with the world's own road
cells it meets, joins the footprints of two towns, and the player paved at
least 30 cells of that run. It is the owner's "paved road between two towns".

**2. Town walls** (off `gravel`; new; replaces the dropped Civil works)

Each wall is a preset of the building planner, traced with survey stakes on
the hex grid and built piece by piece as a site (`building-planner` design 13
to 17). Its missions count the planner's own `raise` event, by preset and by
cells, so the branch needs no kind of its own.

| id | Mission | Parent (after) | Objectives | Unlocks | Coins | Status |
| --- | --- | --- | --- | --- | ---: | --- |
| `palisade` | Raise a palisade | `gravel` | finish 6 cells of palisade (**`raise`** `palisade`, cells) | `bp-stone-wall` | 15 | waits on town walls |
| `stone-wall` | A stone wall | `palisade` | finish 8 cells of stone wall (**`raise`** `stone-wall`, cells) | `bp-stone-wall-towers` | 25 | waits on town walls |
| `wall-gate` | A gate in the wall | `stone-wall` | hang a wall gate's doors (**`raise`** `wall-gate`) | | 20 | waits on town walls |
| `wall-tower` | A wall tower | `wall-gate` | finish a wall tower (**`raise`** `wall-tower`) | | 30 | waits on town walls |
| `walled` | Wall a town | `wall-tower` | close a wall with a gate round a town (**`raise`** **`walled`**, new thing) | | 60 | waits on town walls |

- `walled` counts once when a closed wall the player built, with at least
  one gate, rings a town's footprint (`building-planner` design 20's walled
  town).
- **No shipped id is removed.** None of the dropped Civil works ids
  (`mason`, `well`, `retaining`, `culvert`, `stone-bridge`, `ferry`, `race`)
  was ever in a data file or a save: the tree is not built. They are not
  reused for other missions, so a later tree never gives an old id a new
  meaning.

**3. Town** (off `grinder`; growing a town on the grid; new)

| id | Mission | Parent (after) | Objectives | Unlocks | Coins | Status |
| --- | --- | --- | --- | --- | ---: | --- |
| `plot` | Lay a plot | `grinder` | set out a site from a preset beside a town (**`site`** `any`) | `bp-market`, `bp-well` | 15 | today; `bp-well` waits on the well preset |
| `raise` | Raise a building | `plot` | finish a site built from a preset (**`raise`** `any`) | | 30 | today |
| `street` | A street to the door | `raise` | pave 6 cells from its door to a town street (**`pave`** `street`) | | 20 | today |
| `ask` | What the town needs | `street` | hand in a want mission from a town's board: build a house for a family, a well, a market stall (**`ask`** `any`) | | 50 | waits on town growth |
| `grow` | The town grows | `ask` | a town you built for reaches its next tier (**`grow`** `any`) | | 80 | waits on town growth |

- `plot` and `raise` count the building planner's own events (a site set
  out, a site finished) and can be built today.
- `ask` is a new kind of town job: a town that wants a building posts it on
  its board ("Build a house for the {family}", "Build a market stall");
  raising that preset in the town's claim hands it in. It needs towns that
  grow (M15's growth on the grid), which decides what a town wants next. The
  house mission is how towns grow (owner, 2026-11-29, survey G19: "No
  starting towns, my idea was to take on missions to build out hoses for
  people"); the player founds no town and a town builds nothing by itself
  (G21: "Nowhere"), `town-growth` design 0 and 5.
- `grow` is a town reaching its next tier (hamlet, village, town) because of
  what was built for it.

**4. Power** (off `grinder`; early-power's tree, folded in)

Early power's 17 missions, recipes and numbers are this branch, unchanged
(`early-power` design 2 and 3). It is drawn as four arms off its trunk,
Millwright: Wind, Water, Lines and Appliances. Its root `gears` hangs off
`grinder` (the windmill turns a grinder; the grinder is where power starts).
What changes from early-power's own tree:

| id | Was | Now |
| --- | --- | --- |
| `gears` | the tree's root, opened by the starter tree's `iron` | parent `grinder`; hidden `after: ["starter:iron"]`, the one cross-tree gate (it needs an iron axle) |
| `wind-grinder` | `after: ["town:grinder"]` | no gate: `grinder` is its ancestor |
| `motor-grinder` | `after: ["town:grinder"]` | no gate: `grinder` is its ancestor |
| `motor-mixer` | `after: ["town:mixer"]` | `after: ["mixer"]`, inside this tree |

The two recipes early-power opened with its tree (`wooden-gear`, `axle`) open
when this tree opens. Status: **waits on early power** (every mission).

**Totals**: 35 missions (4 + 4 + 5 + 5 + 17); 565 coins (the moved 140, Town
to town 80, Town walls 150, Town 195; Power none). Ids are unique within the
tree (the power branch's `lamps` and the town tree's `lamps` are in different
trees and never meet).

### 3. Roads move from the town tree (owner, 2026-11-27)

The owner, on this tree's first draft: **"Maybe move roads over to this
section"**. Roads are the town's works, so the town tree's Roads branch becomes
this tree's Stoneworks trunk (the grinder, the mixer and gravel, which every
road and work is made of) and its Roads branch (stakes, paving, joining),
with Town to town added.

- **The ids do not change**: `grinder`, `crush`, `mixer`, `gravel`, `mark`,
  `pave`, `join`. Their objectives, counts, coins and unlocks are the same,
  but for `pave`'s `wheel` (decision 4).
- **What pointed at roads in the town tree, and what it points at now:**

| Town mission | Pointed at | Now |
| --- | --- | --- |
| `wheels` (Carts' first) | parent `pave` | parent `first-job` |
| `first-job` | unlocks `grinder` | unlocks `wheel` (the grinder's recipe opens with the infrastructure tree, which `first-job` opens) |
| `pave` (moved) | unlocks `wheel` | unlocks nothing |

  No other town mission names a road mission as parent or `after` gate.
  Early power's `town:grinder` and `town:mixer` gates become gates inside
  this tree (decision 2, Power).
- **Carts off the board, not off paving.** A cart runs at a quarter of its
  speed off the road (`land-transport` design 9), and the world lays roads
  between towns, so a hand cart is useful before a player paves; "On the
  road" counts metres on any road cell. Recommendation taken (ask only with
  screenshots).
- **The town tree shrinks** to 27 missions in a trunk and five branches
  (Trade, Jobs, Carts, Houses and logs, Carpentry), 500 coins.

### 4. Recipes and unlocks

- **Moved unlocks** keep their codes: `crushed-stone`, `mixer`,
  `mixed-gravel`, `survey-stakes`. `wheel` moves to `first-job`.
- **The open rule** is the starter tree's `Chain::recipe_open`, now asking
  three chains: a recipe is open when no mission of any tree names it, or a
  mission that names it is done, or the world already holds its output.
- **New recipes** (proposals; every input is a good the game has). The
  mason's bench, dressed stone and mortar that the Civil works branch asked
  for are dropped with it: walls and wells are built of stone, logs, planks,
  rope and iron.

| Code | Station | Secs | Inputs | Outputs |
| --- | --- | ---: | --- | --- |
| `milestone` | workbench | 6 | 2 block:stone | 1 milestone |

- **Blueprints as unlocks** (`bp-*`): a preset is shown in the planner's
  list only once its mission's parent unlocks it, by the same open rule (a
  blueprint id is a code like a recipe's). Their goods are
  `building-planner` design 17 and 18's:

| Blueprint | Pieces (proposal) | Size |
| --- | --- | --- |
| `bp-palisade` | 3 log a cell; a gate 6 log, 2 rope | 4 to 96 cells |
| `bp-stone-wall` | 12 stone a cell; a gate 10 planks, 2 iron ingot; a stair 8 stone | 4 to 96 cells |
| `bp-stone-wall-towers` | the stone wall's, and 30 stone, 6 planks a tower | 4 to 96 cells |
| `bp-well` | 10 stone, 2 log, 1 rope, 1 bucket | 1 cell |
| `bp-market` | 10 planks, 4 log, 4 cloth (wool), 2 stone | 2 cells |

- **The milestone** is the Town to town reward: a stone a player may set by
  their road (a placed block, named on the map by the road's two towns).

### 5. Saves: every road mission a player has done is kept

Saved games survive every change (CLAUDE.md). The roads are in players'
worlds today, so the move keeps all of it:

- **The infrastructure record is written on open** of a world that has a
  `town_missions` record with `first-job` done (the tree's opening rule) and
  no `infrastructure_missions` record. Its body is the same as the town
  record's: `(opened, progress)`.
- **Moved missions migrate forward.** For each moved id (`grinder`, `crush`,
  `mixer`, `gravel`, `mark`, `pave`, `join`):
  - done in the town record: done in the infrastructure record;
  - open with counts in the town record: open with the same counts;
  - the town record's focus on a moved mission: the infrastructure record
    takes the focus.
  The new record is written first; the town record keeps every done id
  (the town tree's own count drops the open counts of ids it lacks, as it
  always has: a rollback finds those roads done, the open one restarted).
- **The town record keeps its entries for the moved ids, unread** (ids are
  append-only, never renamed; a later tree drops an id and leaves it in an
  old record). A build without this change still reads them, so a rollback
  loses nothing.
- **Coins are never paid twice.** The purse marks every paid mission
  (`Purse::paid` holds `town_missions:<id>`). A moved mission is paid under
  the key `town_missions:<id>` in either tree: the infrastructure tree pays a
  moved id with `pay_once("town_missions:<id>")` and every new id with
  `infrastructure_missions:<id>`. So a road paid before the move is never
  paid again, and one done after it is paid once.
- **Unlocks hold.** `crushed-stone`, `mixer`, `mixed-gravel` and
  `survey-stakes` are named by the same missions, done in the new record, so
  they stay open. `wheel` is named by `first-job`; a world whose `first-job`
  is done has the wheel open, and one that owned a wheel or a cart already
  keeps it open by what it holds.
- **Carts already under way.** `wheels` now hangs off `first-job`; any world
  where `wheels` was open (`pave` done) has `first-job` done too, so nothing
  that was open closes.
- **A world that never reached a town** gets no record until `first-job` is
  done, as today.
- **Ids are append-only** in the new file too.

### 6. What is built today, and what each branch waits on

| Branch | Missions | Needs | State |
| --- | ---: | --- | --- |
| Stoneworks | 4 | the grinder and mixer | in the game; moves as it is |
| Roads | 4 | paving (`townsfolk` 39 to 41) | 3 in the game; Town to town needs the `towns` thing on `pave` |
| Town | 5 | the building planner (built); town growth on the grid (M15, M22) | `plot`, `raise`, `street` today; `ask`, `grow` wait on town growth |
| Town walls | 5 | the building planner's wall presets (`building-planner` 13 to 17) | waits on town walls |
| Power | 17 | `early-power` | waits on early power |

A mission whose kind no event raises yet ships **pending** by the starter
tree's own mechanism (`awaited`): shown as NOT YET, met for whatever needs
it. So the tree can ship with Stoneworks, Roads and the first of Town live
and the rest pending, as the town tree shipped with its Roads pending.

### 7. New objective kinds and things

| Kind | Counts | Raised by |
| --- | --- | --- |
| `site` | a site set out from a preset (`<preset>`, or `any`) | the planner's set-out (`building-planner` 3.3) |
| `raise` | a site finished, every piece built (`<preset>`, `any`); for a wall preset, cells built, and `walled` | the site's last piece placed; a wall's runs as they are finished |
| `ask` | a building a town asked for raised in its footprint (`<site>:asked`, `any`) | the board's new building job |
| `grow` | a town reaching its next tier (`any`) | town growth (M15) |

New things on existing kinds: `pave` `towns` (two towns joined by a paved
run, decision 2) and `pave` `street` (cells paved from a site's door to a
town street cell); `raise` `walled` (decision 2, Town walls). Early power's
kinds (`rise`, `grind`, `drive`, `flow`, `power`, `pole`, `line`, `sluice`)
come with this tree's Power branch.

### 8. On the screen

- **The Missions tab shows three tree tabs**, STARTER, TOWN and
  INFRASTRUCTURE, the last shown once the tree is open, in the stone tab row
  `town-missions-tree` 12.1 built. Each tree is drawn as the others are.
- **One HUD line, one focus** across the three trees.
- **A toast when it opens**, as the town tree's (`town-missions-tree` 12):
  "Infrastructure missions unlocked".

### 9. Text

Plain and short, from the locale file (CLAUDE.md). Keys
`mission_tree.tree.infrastructure: INFRASTRUCTURE`,
`mission_tree.branch.stoneworks: STONEWORKS`, `.roads: ROADS`,
`.walls: "TOWN WALLS"`, `.town_works: TOWN`, `.power: POWER`, and per mission
`infra_mission.<id>.title`, `.help`, `.objective."<n>"`. The moved missions'
words move from `town_mission.<id>.*` to `infra_mission.<id>.*` in the same
commit (the locale lint fails a key no code reads). Help lines as the
mockup's cards have them, for example:

| key | text |
| --- | --- |
| `infra_mission.two-towns.help` | Pave a road from one town to another. |
| `infra_mission.palisade.help` | Stake a wall line and build it with logs. |
| `infra_mission.walled.help` | Close a wall round a town, with a gate. |
| `infra_mission.ask.help` | Towns post the buildings they need on the board. |

### 10. The mockup (M33 version 12)

- **INFRASTRUCTURE** (`#infrastructure`; `#power` redirects to it): the
  whole tree as the Missions screen draws it, Power as a branch with its four
  arms, the side panel's MISSION and RECIPES (recipes, stations and
  blueprints with their inputs), and the bot run, off until Step or Play,
  which plays a mission only once its gates are met.
- **TOWN** (`#town`): the town tree without its Roads; Carts off "A job from
  the board".
- **MILLS** (`#mills`) stays as it is.
- New icons are stand-ins from `tools/art/infrastructure_icons.py`.


### 11. Towns ask for structures, and pay well (owner, 2026-12-01)

The owner: "are \"infrastructure missions\" built? if not we should build
them"; on town building: "towns will want various things like train
stations, docks. While the player can build these, they can also pick up
missions for these which pay out lots of cash"; then "docks and train
stations coming later, maybe in this one phase 4 we can build trading
posts, houses, Inns", "and churches".

- **In phase 4 a town asks for** a **trading post**, a **house**, an
  **inn** or a **church**, each a building planner preset, plus what
  already fits: a market stall (`shop`) and a well (`well`, `well-house`).
  The house reuses the `house` and `cottage` presets; the trading post, inn
  and church are new presets in the planner's style (`building-planner`).
- **Later**: the dock comes with ships and the train station with trains
  and track, both phase 5 (mass transportation). Neither is a preset or a
  mission now.
- **The inn and the trading post are structures only for now**: they hand
  in the ask and pay. Becoming working town places (rooms to rent, a trader
  behind the counter) is later work, noted here.
- **The ask is posted** on the town's board and offered by its people
  (`townsfolk` 6 to 9, `town-growth`'s `town-want`), one asked structure per
  town at a time beside its `open_wants`. A church from the town stage; the
  rest from the village.
- **The player may build any of them unasked.** Unasked it is a building;
  one already standing in the claim means the town does not ask for it.
- **Handed in when** a site of the asked preset (any of its three sizes) is
  finished with its footprint inside the asking town's claim.
- **The payout is large**, scaled by size: the preset's standard-size piece
  count times `coins_per_piece` (4), rounded to 5, floor 120; in
  `town_growth.ron` (`asked_builds`). Recommendation taken (ask only with
  screenshots).
- **The `commission` mission** (Town branch, after `ask`) counts one asked
  structure handed in.
- **As built (2026-12-01)**: an ask is a town job of its own kind,
  `JobKind::Build`, on a board place of its own (`jobs.ron` `asked`), so it
  is taken, tracked, handed in and paid as every job is, and saved in the
  jobs record a world already has: no growth record, and nothing to migrate.
  It stays posted for `days` (9) and is gone once handed in. Until towns
  grow by stage, a church is asked by a walled town or a harbour. The
  well, which is not a building preset, waits for town growth's wants.
  Payouts as built: trading post 150, house 220, cottage 120, inn 275,
  shop 120, church 365 (a test holds them to the rule).
- **`ask` and `commission`** count `job build` hand-ins (1, then 2 more)
  until town growth brings the other wants.

### 12. Joined players (2026-12-01)

- **The host's events feed the host's tree.** The power tick, the
  windmill's work, the fittings' `drive` and the automation's settle run
  on the host (`early-power` 13.9, `early-automation` 9), so `rise`,
  `flow`, `pole`, `line`, `sluice`, `power`, `drive`, `grind` and `auto`
  reach the host's infrastructure tree only. A joined player's tree counts
  what their own game raises (crafting, placing, paving, sites).
- **Not built: a per-player path.** The server counts crew missions
  (`coop-missions`) and nothing else; it holds no player's starter, town or
  infrastructure tree. Feeding a joined player's tree from host-side events
  needs (a) the server to name the player each event belongs to (the one
  who set the mill, fitted the motor, set the standing order: the record's
  author), and (b) a `ToClient::Did { kind, what, count }` sent to that
  player, which their game feeds to its own tree as a heard event, the
  same `Progress::record` the host uses. Both are small, but (a) touches
  every host-side raise and the protocol needs version 8; it is left for
  the multiplayer pass (`multiplayer` design 20's two-machine test proves
  it), recommendation taken (ask only with screenshots).

### 13. Every recipe a mission leads to stays locked until it (owner, 2026-12-05)

**The owner, 2026-12-05,** on the workbench in the game, where the steam
boiler's makings, the cars, the smelters and the cast-iron goods stood in
full colour beside the locked silhouettes: "a lot of this stuff should be
locked until we've completed the mission to obtain the recipe".

**What was wrong.** The lock rule (`missions::recipe_open_in`, the one
rule every station, the recipe tree and the planner ask) opens a recipe
that no mission of any tree names. Recipes added by later changes
(advanced smelting, the shafts, steam, the railway, the hammers, the
carpenter's bench) were appended to `recipes.ron` without an unlock, so
they were open from a new world's first minute. `land-transport` design 32
said so on purpose for the railway ("No recipe is locked behind a
mission"); the owner has now said the opposite, and this decision replaces
that line.

**The rule does not change.** A recipe is open when no tree names it, when
a mission naming it is done (or pending in this build), or when the world
already holds what it makes. Only the data changes: each recipe below is
named in the `unlocks` of the mission whose branch it belongs to, by its
change's design. The one rule stays in `pbd-core`; the workbench, every
station panel, the recipe tree and the planner already read it through
`RecipeLocks` and draw a locked recipe as its silhouette with "opens with
<mission>". The server has no craft request (crafting is the player's own
game; `multiplayer` design 8 leaves it local), so there is nothing there to
change; a recipe set as a standing order (`Server::order`) is a station's
own and was already allowed only for what the station makes.

**The audit.** Every recipe in `recipes.ron` that no mission named
(2026-12-05, 125 of them), sorted by what it needed:

- **Made at a station that is itself locked** (the coke oven's coke, the
  blast furnace's steel, the rolling mill's bars and plate, the glass
  kiln's glass, the loom's cloth, the tar kiln's tar and rubber, the steam
  boiler's firings, the grinder's crushings and the mixer's cement, the
  tanning rack's leather, the saw bench's planks, the hangar bench's
  aircraft parts): left as they are. The station is the lock; a recipe
  inside a station the player cannot build cannot be made.
- **Basic starter recipes, kept open** (recommendation taken, ask only with
  screenshots): `fence`, `gate`, `door`, `wood-chest`, `incubator`,
  `inner-tube`, `raft`, `mallet`, `stone-hammer`, `stone-spear`,
  `bedroll`, `fibre-hat`, `bone-meal`, `fish-trap` and the forge's
  `iron-fittings`. Each is a starter mission's own ask (the bedroll, the
  chest, the fence, the spear, the town tree's first hammer and mallet) or
  the first loop's equipment, and the missions that ask for them must be
  doable before anything is unlocked.
- **Given an unlock** (recommendation taken, ask only with screenshots):

| Recipe | Unlocked by | Tree, branch | Why there |
| --- | --- | --- | --- |
| `bronze-hammer` | `smelt` | starter, mining | beside the bronze tools it opens |
| `iron-hammer` | `iron` | starter, mining | beside the iron axe and shovel |
| `carpenter-bench` | `hammer` | town, tools | the parent of `carpenter`, which asks for one |
| `wooden-gear`, `axle` | `grinder` | infrastructure, stoneworks | the parent of `gears`, which asks for both |
| `noria` | `gears` | infrastructure, power | the parent of `noria` |
| `hopper` | `windmill` | infrastructure, power | the parent of `hopper` |
| `coke-oven`, `blast-furnace`, `glass-kiln`, `loom`, `tar-kiln` | `shafts` | infrastructure, power | the parent of `steel`, which asks for coke and steel; `steam-and-coal-power` design 7 puts the smelters after a turning shaft |
| `rolling-mill`, `rail-track`, `rail-wheel` | `steel` | infrastructure, steam | the parent of `roll` and of the Rail branch's `track` |
| `advanced-blast-furnace` | `roll` | infrastructure, steam | the parent of `charge` |
| `wagon`, `bp-rail-yard` | `track` | infrastructure, rail | the parent of `freight` (`land-transport` design 38, 39) |
| `tank-engine` | `freight` | infrastructure, rail | the parent of `engine` |
| `coach` | `run` | infrastructure, rail | the parent of `passengers` |

- **Electric, held for phase 5:** `control-board` takes copper wire and is
  added to `phases.ron`'s phase 5 recipes with the other electric ones; no
  phase 4 mission opens it.
- **No branch exists yet, left open and named for the owner:** the
  shipyard's parts at the carpenter's bench and the forge (`ship-*`).
  `vehicle-yards` wrote no Ships branch, and a ship is only laid down at a
  finished shipyard, which is the lock that holds today. A Ships branch is
  a question for the owner with screenshots, not taken here.

**Every mission can still be done.** A recipe a mission's objective asks
for (or that one of its inputs needs) is unlocked by a mission before it in
its own chain: a test walks every mission of the three trees and checks
that each recipe its craft and place objectives name is open once its
ancestors are done and nothing else is.

**Saves.** Nothing saved changes: unlocks are config, and the rule already
keeps open a recipe whose output the world holds (a placed coke oven, a
wagon in the pack, a stack of rail track), so a world that made one of
these before keeps making it. A world that reached the mission already has
it done in its record and the recipe opens on load.

## Risks / Trade-offs

- **Three trees to keep in step.** Counting, unlocks and focus are one
  function each over every chain; only the data is three files.
- **Moving built missions** is a save migration; decision 5 keeps it to
  writing a new record from the old one, with the old one untouched.
- **Pending missions.** Town walls and Power will read NOT YET for a while;
  the town tree shipped the same way.
- **Power under the grinder.** Early power opened on The iron age alone; now
  it also needs `first-job` (the tree's opening) and a grinder. A player who
  reaches the iron age without visiting a town waits for power; power is
  town-scale work in this tier (lamps, a mill on the town's river), so this
  is meant.

## Decisions taken

- Roads move here: the owner's words (2026-11-27).
- The opening at `first-job`, the branches, their parents, the counts, the
  coins, the town walls as planner presets, Carts off `first-job`: every one
  a recommendation taken (ask only with screenshots); the owner judges them
  on the INFRASTRUCTURE tab.

Town growth (the `ask` and `grow` missions, plots, needs and stages) is designed in `town-growth`.

The town walls and wells these missions wait on are written up in `building-planner` (design 13 to 22; M6's Town walls tab). The Civil works branch and the `civil-works` change it pointed at were dropped (owner, 2026-11-29: "I would get rid of civil works").

The Automation branch (`early-automation` design 7: eight missions after
the Power branch's `line`, `noria` and `chute`, with the aqueduct and belt
missions of 2026-11-29) is placed in this tree as its fifth branch when the
tree is built (task 3.6).
