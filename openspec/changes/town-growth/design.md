# Design: town-growth

## Context

Phase 4a, infrastructure, has three parts worked on beside each other: early
power (`early-power`), town walls and wells (presets of the building planner,
`building-planner` design 13 to 22; civil works were dropped, owner
2026-11-29) and town building. This is town building: how the world's towns
grow on the hex grid as the player builds for them, and how they empty when
their needs fail. Approved for build (owner, 2026-11-29: "Approved everything
for build. Only thing that I wanted extra was aquaducts (made of stone or
wood)").

What it builds on, as it is today:

- **`settlement` and `building` records** (`pbd_core::settlement::record`,
  `tenebris-towns`, `cities-in-the-world` decision 8). A world town is laid
  once from its template and kept as records. Its pieces, solids and meshes
  are derived from them every time.
- **Townsfolk are derived** from the settlement record (`townsfolk` design 1
  and 20): who lives in a town follows from its template, and at most 32 are
  drawn, within 60 m (design 24).
- **The trader and the board** (`townsfolk` design 6 to 9, 37): a town has a
  stock that comes back with the day, prices, goodwill, and jobs on its
  board made from its needs.
- **Roads** (`townsfolk` 10, 11, 39 to 45): the world lays roads between
  neighbouring towns; the player marks a road with survey stakes and paves
  it with gravel.
- **The building planner** (`building-planner`): presets and the player's
  blueprints, set out as a construction site (`building-site` record) and
  built piece by piece from the pack; every built piece is a `piece` record.
- **Records, authors and the yield set** (`pbd_core::records`,
  `world-persistence` decisions 5 and 6): every journal line has an author
  (`Author::Player`, `Author::Creation`, `Author::World { process, kind, id }`)
  and a world proposal is checked whole against what the player touched.
- **World processes** (`world-persistence` decision 7) are pure, periodic and
  journaled, on a clock that runs only while the world is played. Only a
  test process is designed there, and the steward that runs them is not built.
- **The infrastructure tree's Town branch** (`infrastructure-missions` design
  2, branch 3): `plot`, `raise` and `street` can be built today; `ask` and
  `grow` wait on this change.
- **The board** (`townsfolk` design 6 to 9): a town's jobs, each with its
  coins, taken and handed in; this change adds its want missions.
- **The day** is 2,880 s of play (`pbd_core::daylight::DAY_S`, 48 minutes).

## Goals / Non-Goals

**Goals:**
- The world's towns grow as the player builds for them, mostly by taking
  their house missions, and shrink when their needs fail.
- A town's wants are readable on its board and its plan.
- One rule in `pbd-core` for single player and the server.
- Every old save opens with its towns as they were.

**Non-Goals:**
- Founding or chartering a town (the owner, G19: "No starting towns, my idea
  was to take on missions to build out hoses for people").
- A town building anything by itself (the owner, G21: "Nowhere").
- Town walls and wells themselves: they are `building-planner` presets
  (design 13 to 22); this change only counts them and asks for them.
- Power itself: `early-power` designs mills, lines and appliances; this
  change reads what a town has on a live line.
- New building kinds: every building a town asks for is a `building-planner`
  preset.
- Taxes, a town treasury, town politics, factions, crime. Later, if asked.
- Phase 4b's survival (`survival-mode`): a hungry town does not starve its
  people to death; they leave.

## Decisions

All of these are recommendations taken (ask only with screenshots) unless a
line quotes the owner; design 0 has the owner's answers.

**0. The owner's answers (survey, 2026-11-29) and the approval.**
- **G19, founding**: no option picked; the note, verbatim: "No starting
  towns, my idea was to take on missions to build out hoses for people".
  "hoses" is read as "houses". **Read as**: the player does not found or
  charter towns; the world's towns grow when the player takes a town's
  missions to build houses for its people. So the charter, the hall that
  founds a town and the founded town's claim are gone (they were decisions 1
  and 2 of the first draft), and growth is driven by house missions from the
  board (decision 5). **The other reading** of "No starting towns", that a
  world would have no generated towns at all, is not adopted: phase 3 is
  built on the world's walled towns, their traders, boards and roads, and
  removing them would undo it. It is a question for the main session to
  confirm with the owner in chat.
- **G20, plots**: blank, so the recommendation is accepted: painted cell by
  cell, 1 to 12 cells, fronting a street. (recommendation accepted) With no
  founding, the plan belongs to the town: its plots are laid once round its
  template (decision 10) and the player paints more at its board (decision
  3).
- **G21, where the town builds on its own**: "Nowhere". The town never sets
  out a site, raises a piece or paves a cell. The first draft's town builder
  (its decision 8) is gone.
- **G22, stage numbers**: "Smaller: 8 and 24". Village at 8 people, town at
  24 (decision 7).
- **G23, an empty house**: "Dark, then weathered, never torn down"
  (decision 9).
- **G24, power at town stage**: no option picked; the note, verbatim: "Power
  allows people to be able to cook food, run hot water, power conveyor belts.
  Idk we'll have to bounce more ideas around for things that are like close
  to steam age but not quite. Mass transportation will introduce coal and oil
  power and we'll have all our vehicle, appliances, basic computing etc".
  Power's uses in a town are electric cooking, hot water and belts
  (`early-power` design 14); a town at town stage asks for them (decision
  5); power is a want, not a gate on the stage.
- **The approval** (2026-11-29): "Approved everything for build. Only thing
  that I wanted extra was aquaducts (made of stone or wood)".

**1. The towns that grow are the world's.**
- Every world town laid in phase 3 (`tenebris-towns`, `cities-in-the-world`)
  can grow. The player founds none. A town's growth begins with its
  `town_life` record (decision 10), written the first time growth meets it.
- **Its claim** is the cells within a hex distance of its centre (the
  template's square or green): 8 cells at hamlet, 12 at village, 16 at town
  (217, 469 and 817 cells; 23, 34 and 45 m at 2.833 m a cell), never coming
  within 6 cells of another town's claim. A world town's claim starts at its
  stage's radius or the radius that holds its template's footprint, which is
  larger. It grows with the stage and never shrinks. It is drawn on the plan
  and in the world by boundary stones on the streets that cross it (a baked
  prop, lit as the ground).
- Inside a claim a player may build anything from a blueprint, as today; a
  building inside the claim counts for the town by what it is (decision 4),
  on a plot or not.

**2. Who builds: only the player.**
- Every new building in a town is the player's: built from a blueprint on
  the site path (`building-planner`), for a mission or freely.
- The town never sets out a site, never raises a piece, never paves a street
  and never repairs a house (G21). The only things the world writes to a
  town are its `town_life` record (households, store, stage, wants), its
  board's missions and the weathered flag on its own template houses
  (decision 9), each authored as the world and checked through the yield set.

**3. The town plan: plots and streets, the town's.**
- **Plots** are runs of 1 to 12 whole cells, contiguous, inside the claim,
  of one kind:

| Kind | For | Counts as |
| --- | --- | --- |
| House | a cottage, house or townhouse preset | beds |
| Field | crops and a field's tilled cells | food, work |
| Pasture | a pen and its herd (`animal-husbandry`) | food, work |
| Market | a stall or a shop | work, the trader's shelf |
| Workshop | smithy, carpenter, mason, mill | work |
| Civic | a well, a lamp post, a bench, the green | water, light |

- **Every plot fronts a street**: at least one of its cells touches a street
  or road cell (the town's, the world's roads, the player's paved ones, or a
  street marked in the plan). A plot that fronts nothing is refused red
  ("Needs a street").
- **Streets** are marked in the plan as cells marked for paving, the same
  marks the road planner leaves (`townsfolk` 39a, the lime dust); the player
  paves them as any road. A mission may ask for one (decision 5).
- **The plan is the town's.** Plots are where the town asks for a building
  of that kind; a mission names a plot. A plot changes no cell. Its first
  plots are laid by the growth layout rule (decision 10); the player paints
  more, cell by cell, with a brush per kind (G20), at the plan, open from the
  town's board, and from the map (M) when standing in the claim. A plot built
  on cannot be moved or redrawn smaller than its building. There is no
  "kept for me" flag: with no town builder, nothing would read it.
- **The plan screen** is a 2D plan of the claim on the hex grid beside the
  world: the plots, the streets, the needs readout (decision 6) and the
  town's open missions. The M15 Plan scene is it.

**4. Population is households in beds.**
- A **household** is 1 to 4 people (two on average, seeded) living in one
  house, with a family name from its people's syllables. Every resident is a
  row in the town's `town_life` record: household id, house (a building id),
  the day it moved in, and the seed its look is derived from (`townsfolk`
  16).
- **Beds** are the bed slots of a house's furniture (`building-planner`
  presets: a cottage 2, a house 4, a townhouse 6). A house the player builds
  in the claim has beds once its last piece is in and a bed stands in it.
- **A world town starts full**: its template houses are already lived in, as
  the people derived today are (`townsfolk` 20); those people become its
  first households when its `town_life` record is written (decision 10), so
  nobody a player has met disappears.

**5. Wants become missions on the board; house missions grow the town.**
- Once a world day, at dawn, the step (decision 8) lists the town's wants,
  most pressing first. Each want it can name is posted on the town's board
  as a mission (`townsfolk` design 6 to 9's jobs, a new kind `town-want`),
  at most `open_wants` (3) open at once, each with its coins and goodwill:

| Want | Posted when | Mission (locale) | Handed in when | Coins |
| --- | --- | --- | --- | ---: |
| A house | a household wants to move in (food and water met, work at 75% or more) and no bed is free | "Build a house for the {family}" | a house with its beds is finished on a house plot or in the claim | 40 |
| Food | the store holds under 3 days' food | "Bring food to {town}" | `food` worth of goods sold at its market | 1 a food |
| A well | water is short | "Dig a well for {town}" | a `well` or `well-house` preset finished in the claim | 30 |
| A market | a village is short of a market | "Build a market stall" | a stall finished on a market plot | 30 |
| Work | work is under 75% | "Build a workshop" | a workshop, stall, field or pen finished on its plot | 30 |
| An inn | the town is due its stage and has none | "Build an inn" | an inn preset finished in the claim | 50 |
| A street | a plot fronts only a marked street | "Pave the street to the {family}'s door" | its marked cells paved | 15 |
| Power (town stage) | its houses have no stove or hot water on a live line | "Light the streets", "Fit a stove for the {family}", "Fit a boiler for the {family}" | lamp posts, a stove or a boiler on a live line | 20 |
| A wall (town stage) | a town with no wall | "Wall {town}" (`building-planner` design 20) | a closed wall with a gate | 80 |

- **A house mission names a family** waiting to move in, and the plot it
  would like (the nearest free house plot to the green); building on another
  house plot or anywhere in the claim still hands it in.
- **The family moves in** at the next dawn once the mission is handed in
  (decision 8), so the player sees the house they built lived in that night.
- The coins are first guesses in `town_growth.ron`. The `ask` mission of
  the infrastructure tree counts a handed-in want (`infrastructure-missions`
  branch 3).

- **Asked structures** (owner, 2026-12-01): beside its wants a town asks
  for one structure at a time (trading post, house, inn, church, market
  stall, well; docks and stations in phase 5), paying a large sum scaled by the
  preset's size; designed in `infrastructure-missions` design 11.

**6. The needs.** Each is a share: what the town has against what its people
need, shown as a bar on the needs readout. Per resident per world day, from
`assets/config/town_growth.ron`:

| Need | Wanted | Met by |
| --- | --- | --- |
| Housing | a bed each | beds in finished houses in the claim |
| Food | 1 food a day | the town store's food goods, used oldest first |
| Water | one well per 16, or 8 within 4 cells of open water | wells (`building-planner` design 18), a river or lake cell in the claim |
| Work | one job per 2 residents | field cell 0.5, pasture 1, stall 2, workshop 3, inn 3, hall 1 |
| Power (town stage) | a stove and hot water per household, lamp posts at night | stoves, boilers and lamp posts on a live line (`early-power` design 14) |

- **Food** is the first loop's: a good's `food` value (wheat and carrots 1,
  an egg or a milk 1, a fish 2, a cooked dish 3, raw meat 2). The store is
  filled by food the player sells at the town's market (it goes into the
  store as well as paying the player), and by the town's fields and pens:
  its template's farmland and the field and pasture plots the player has
  built, worked by its people (a worked field cell yields 0.5 food a day, a
  worked pen 2). The townsfolk's work changes no cell; the yield is counted,
  not grown (a town field is not a `crop-water` plot).
- **Light** before power: a hamlet and a village light their streets with
  oil lanterns and fires, as every town does today.
- **Power is a want, not a gate**: a town reaches and keeps its stage without
  it; its readout shows it, and its missions ask for it.

**7. Three stages, reached and kept.**

| Stage | Reached at | Also needs | Unlocks |
| --- | --- | --- | --- |
| Hamlet | (the smallest world town) | | claim 8; the board's jobs; a trader on market day (every fourth day) |
| Village | 8 people | a well and a market plot built on | claim 12; a resident trader; the want missions |
| Town | 24 people | a workshop, an inn, a paved road to another town | claim 16; a second shelf and goodwill rate; the power and wall wants |

- The numbers are the owner's (G22: "Smaller: 8 and 24").
- **A stage is never lost.** A town that shrinks below its stage's number
  keeps the stage, its claim and its unlocks, and shows its empty houses.
- **World towns** start at the stage of what they are: a village at village,
  a walled town, harbour or cave town at town, every other kind at village.
- The `grow` mission (`infrastructure-missions`) counts a stage reached by a
  town the player built for.

**8. The daily step.** Once a world day, at dawn, the `town-growth` process
steps every town (decision 11 runs it):
1. The store pays the day's food; water, work and power are counted.
2. **A household moves in** when beds are free for it, food and water are
   both met in full, and work is met to 75% or more; first the family of a
   handed-in house mission, then any other. One household a day at most.
3. **A household leaves** when food or water has been short three days
   running (the newest household first). One a day at most.
4. **A stage is reached** (decision 7) and the claim grows with it.
5. **Wants are listed** and posted as missions (decision 5), most pressing
   first: beds before food, food before water, water before work, work
   before power.

**9. Abandonment: dark, then weathered, never torn down** (owner, G23).
- **A house with nobody in it** for 10 world days goes dark: its door lamp
  and its windows' candles are not lit, its door is shut. That is derived
  from the residents, not stored, so it lights again the night someone moves
  back.
- **A template house empty for 30 world days** weathers: its building record
  gains `weathered: true` and it is drawn with its kit's weathered textures
  (grey boards, mossed thatch, stained plaster: new 32 px textures in the
  settlement set, drawn by a committed script in `tools/art/`). No piece is
  removed and no mesh is rewritten; a texture is chosen.
- **A building the player built never weathers**, every house of a mission
  included: it may stand dark, but the world writes nothing to it.
- **A weathered house can be lived in again**: a household may move into it;
  the board posts "Mend the {family}'s house" (a few planks, on the house's
  record), and the player's mending clears the flag. The town never mends it.
- **A town with nobody in it** for 30 world days closes its board and its
  trader leaves. Its plan, buildings and stage stay. When its needs can be
  met again (the player fills its store), people move back in.

**10. World towns get a growth record when growth first meets them.**
- The first time the steward runs under this version, every world town is
  given a `town_life` record and a `town_plan` record, written with
  `Author::Creation` (the persistence rule for what is generated once when a
  world is first opened under a new version). `town_life` holds its stage
  (decision 7), its households (decision 4) and an empty store topped up to a
  week of food; `town_plan` holds its claim and its first plots.
- **Its first plots** are laid once by a rule: house plots along its streets
  just outside the template's footprint, fields beyond them, a market and a
  civic plot where it has none, inside its claim, never on a cell the player
  has touched or the road crosses. The rule has a version
  (`growth_layout: 1`) stored with the record, so a later rule never moves a
  plot in a world that has one (the same rule as
  `settlement::record::LAYOUT_VERSION`).
- A world town's template buildings are `Creation`'s and are never changed
  by growth except for the `weathered` flag of decision 9.

**11. Stored records, and the clock.**
- `town_plan` (schema 1, id: the town's site id): claim centre (an exact cell
  key) and radius, plots (cells by exact key, kind, author), streets (cell
  keys), `growth_layout`. Laid by `Creation`; changed by the player's plan
  edits (as the player) and by the claim growing with a stage (`town-growth`).
- `town_life` (schema 1, id: the town's site id): stage, households, the
  store (goods and counts), the short-day counters, empty days per house,
  wants and their posted missions, and `evaluated_through` (the last world
  day stepped).
- Every change to either is an authored journal line: the player's plan
  edits as the player, the daily step as `town-growth`. Buildings are only
  ever the player's `building-site` and `piece` records.
- **World time only while played** (owner, 2026-09-27, `world-persistence`
  decision 7): the process steps on the world clock, so a town does not grow
  or empty while the game is closed. A world day passes in 48 minutes of
  play, so catching up after a load is at most the day in progress; the
  steward still runs every missed day in order, and a test holds the closed
  form (many days at once) to the stepwise answer.
- **Old saves:** a save from before this change has no `town_plan` or
  `town_life` records. It opens with every town as it was: same buildings,
  same people (decision 4), and growth starting from there. Nothing is reset
  and nothing is relaid. A build that does not know these kinds keeps their
  lines as text (`records` keeps unknown kinds), so an older build opening a
  newer save loses nothing.

**12. Multiplayer: one rule, run by the server.**
- `pbd_core::town_growth` holds every rule as a pure function: `plot_check`
  (a plot's cells against the claim, the streets and other plots),
  `needs(&TownLife, &Inputs) -> Needs`, `step(day, &TownLife, &Inputs) ->
  Proposals` (moves, stage, wants), `wants_to_missions(&Wants, &Board) ->
  Vec<Job>`, `handed_in(&Job, &Built) -> bool`. No Bevy, no rendering.
- The server runs the steward and writes the records; a client sends plan
  edits as intents, which the server checks with `plot_check` and writes as
  that player's lines. Clients draw what the records say. Any player may take
  and hand in a town's missions; a plot painted by one player may be removed
  only by that player until `multiplayer`'s permissions say otherwise.

**13. Performance: a far town is a record.**
- The daily step is arithmetic over records: a few hundred towns a day,
  each a few dozen rows, once every 48 minutes. No agent walks, no path is
  found, no mesh is built for a town the player cannot see.
- People are drawn only near (at most 32, within 60 m, `townsfolk` 24), now
  from households instead of the template, the same count.
- A weathered house is a texture choice. Nothing here adds a draw per
  resident or a light per house beyond what a house of today has.
- No frame cost is claimed: none of this is built or measured.

**14. Ties to the rest of phase 4.**
- **Roads** (`townsfolk`): the Town stage needs a paved road from the claim to
  another town; the infrastructure tree's `two-towns` counts the same join.
  Streets marked in the plan are paved the road's way, by the player.
- **Power** (`early-power` design 14): stoves, boilers and lamp posts on a
  line into the claim are the power need; a motor-driven mill or grinder in a
  workshop plot counts as work.
- **Wells** (owner, 2026-11-29: "make the wells part of the building
  planner too"): a well is the building planner's `well` or `well-house`
  preset (`building-planner` design 18), built by the player; each serves
  `well_serves` (16) residents and is the water need.
- **Town walls** (owner, 2026-11-29: "just the ability to build those town
  walls would be nice, you can roll that into the ouse
  building/architecture system"): a wall closed round the claim with a gate
  makes a walled town (`building-planner` design 20). A town at town stage
  asks for one on its board; it never raises a wall by itself.
- **Aqueducts** (`early-automation` design 16): an aqueduct's fresh water
  reaching a trough or cistern in the claim counts as open water for the
  water need.
- **Trade** (`townsfolk` 6, 7, 37): food and building goods sold at the market
  fill the town store; a village's trader stays, a town's has two shelves.
- **Town missions** (`infrastructure-missions` branch 3): the want missions
  are the `ask` jobs; `grow` counts stages.

**15. The mockup: M15, two scenes.** M15's scenes are its tabs (each a bare
`#anchor`, one 3D view, built when chosen):
- **Grow** (`#grow`): one world town at hamlet, village and town (a stage
  control), its plots on the grid, a needs panel (housing, food, water, work,
  power), the board's open missions, and the houses the player built for
  them; a toggle for needs failing (two houses dark, a template house
  weathered); day and night, lit at night by its own lanterns, fires, windows
  and (at town stage) its lamp posts on the line.
- **Plan** (`#plan`): the town's plan: a 2D plan of the claim with a brush
  per plot kind and the streets, the needs, the open missions, and the plots
  drawn into the world as they are painted.
- The descriptive text is in the page's info modal. As drawn on 2026-11-29
  the scenes show a founded town, a charter, a town that builds for itself
  and the numbers 16 and 48; the mockup session redraws them to these
  answers.

## As built (2026-12-01)

Recommendations taken (ask only with screenshots), where the build had to
choose:
- **The steward** is `pbd_core::records::steward`: one `steward` record
  (id 0) maps each process to its last stepped period. A process first met
  steps only its current period. The game's `town_growth::steward` runs
  when the world day changes and at load.
- **Want missions** are board jobs of the kinds that already count:
  `Build` for a house, a well, a market, work, an inn and a wall (`raise
  <site>:<preset>`, any preset that counts for the want), `Gather` for food
  (`sell <site>:<food>`). So `ask` and `commission` count a handed-in house
  mission with no new job kind. A want's id is derived from the town, the
  want and how many of it were handed in. Street and power wants are
  listed but not posted until the plan's streets and the town's power
  counting exist.
- **Food sold** is tallied in the player's own `town_sold` record as it is
  sold; the town's `town_life` keeps the last tally it counted. The
  player's line never touches `town_life`, so the world's step always
  passes the yield set.
- **A world town's template** counts for its founding people: water, work
  and a market (every town has a trader), an inn or a workshop where its
  buildings' names say so. Its houses are its buildings whose names hold
  `template_house_words`, `template_beds` each; its first people are two
  thirds of those beds. A player's finished site in the claim counts by
  its preset (`buildings` in `town_growth.ron`).
- **The first plots** (rule version 1, `town_growth::layout`) lie on the
  town's own footprint (its yard rings), which carries exact cell keys:
  four house plots of two cells nearest the middle along its lanes, a civic
  plot where no well is named, fields of six cells on the lanes farthest
  out. The rule's numbers are constants of the version, not config.
- **Mending** is a `Gather` job, `mend_planks` planks sold at the town's
  market; handed in, the step clears the first weathered house.
- **Streets and power**: a street want is the plan's marked cells not yet
  paved (`pave <site>:street`, raised when a marked cell is paved); power
  is a line into the claim (`line <site>:line`, raised when a pole on a
  network a mill or windmill feeds first stands in the claim), posted once;
  stoves and boilers stay a listed want.
- **The claim's growth** is proposed apart from the day's `town_life`, so a
  plan the player has edited keeps its record and the day is still taken.
- **bp-market and bp-well** are plan recipes `plot` unlocks; the well's is
  also held from the moment the town tree's well mission is open
  (`building::plan_recipe_held`), so that mission can always be done.
- **The plan screen** (4.1) is `desktop::town_plan`, `Screen::TownPlan`:
  the claim's cells (a walk out from the town's anchor cell over the
  finest cells, every cell the plot check counts inside the claim) laid
  flat on the ground's tangent plane and painted as hexes into one image,
  as the building planner's view is. Brushes House, Field, Pasture,
  Market, Workshop, Civic (a plot painted by a drag, one edit on release),
  Street (a drag marks, a press on a mark takes it off) and Erase (the
  player's own plot). Every edit is `town_growth::edit_plan`, written as
  the player; a refusal is said under the plan. Beside it: the town's
  name, stage and people, the needs as bars (power only at town stage),
  the open want missions. Opened by PLAN on the stage line of the board
  (BACK returns to the board) and on the map (the town nearest the map's
  middle; BACK returns to the map). The plot check's grid is
  `town_growth::TownGrid`: the plan's centre at the town's own direction,
  the town's lanes and the paved roads as streets. Locale keys are
  `town_plan.*` (the task's `town.*` was taken by older keys).
- **Family names** (4.2): a house mission's thing is `house@<n>`, `n` an
  index into `town_growth.family.<n>` (24 names) from a seed derived from
  the mission's id; handed in, the waiting household keeps that seed
  (`TownLife::family_seeds`, absent from older records), so the family
  that moves in is the one the mission named. "Build a house for the
  Ashby family".
- **Looks** (4.4): `settlement::record::Look` per building; a weathered
  house is cut on its own and its faces (and rooms) added under the
  `WEATHERED` names; a dark one has its room lights cleared. A template
  house is dark once empty `dark_days`, and when weathered. The looks are
  read when the town is cut, so a change shows when the town next stands.
- **Boundary stones** (4.4): `boundary_stone` in `wall_props.glb` (baked
  by `tools/art/wall_props.py`, the settlement stone texture), twelve set
  evenly round the claim's edge on the natural ground, none in the sea,
  spawned with the town.
- **Asks by stage** (4.5): `Board::asked_staged`: a hamlet asks for
  nothing, a village for all but the church, a town for any; a town with
  no record asks by its kind as before.

## 13. Town land is protected (owner, 2026-12-02)

The owner, 2026-12-02: "my design is thta the player cannot explicitly
start a town themselves, but they can build as many strucutures as they'd
like. Although I would recommend that destroying or placing blocks near a
town should not work. A new plot can be allocated in the town planner for
the player to build new stuff (buildings following a preset) and add
furniture, but surrounding blocks should not modifiable if it belongs to a
town."

This answers what G19's "No starting towns" means (the open question
below): **the player never founds a town, and builds freely outside
towns.** Inside a town it adds a rule:

- **A town's land is its claim** (decision 1): the `town_plan` record's
  `centre` and `radius`, the same disc the needs count buildings in. A cell
  belongs to a town when its centre lies within `radius + 0.5` cells
  (`CELL_M` each) of the claim's centre on the planet, so the claim's own
  edge ring is in. The claim always holds the template's footprint
  (`claim_radius`), so a world town's buildings are inside it.
- **Dig and place are refused on town land** for every player, single
  player and multiplayer, by the server's one rule
  (`pbd_core::town_growth::land::land_at`, read by `Server::edit` over the
  store's `town_plan` records before anything else). The refusal is
  `Refusal::TownLand` on the wire (protocol 8; an older client cannot read
  it, so `PROTOCOL_MIN` moves with it). The game says "Town land"
  (`digging.town_land`) once on the press, from the same rule
  (`town_growth::land_of`), and the block does not start breaking.
- **The exception is the player's own plot**: a cell in a plot of the plan
  whose `by` is that player (the town planner's PLAN screen paints it,
  `edit_plan`, decision 3). There the player digs, places, builds presets
  and furnishes. A plot the world laid (`by: None`) or another player's
  plot is town land to everyone else.
- **Outside every claim nothing changes.**
- **Saves:** no format change. The rule reads the existing `town_plan`
  records and refuses new edits only: an edit already in a save stays in
  its column, and a town with no plan record yet (an old world before its
  first steward run) has no land until it gets one.
- **What is left alone:** paving (a `paved` record, not a cell edit),
  sowing, drawing water at a well and every other request that is not a dig
  or a place; a construction site's pieces are records too. World processes
  do not go through `Server::edit`.

Tests: `town_growth::land::tests` (a town cell refused, the player's own
plot allowed, another's and the world's plots refused, outside free, the
claim's edge) and the server's
`a_guest_is_refused_on_town_land_and_builds_in_their_plot` (a guest and the
host refused as town land, an edit from before the claim kept, the guest
building in their plot, the host not).

## 14. Growth jobs: a tree of buildings (owner, 2026-12-02)

The owner, 2026-12-02, first: "can you make a mockup of town growth jobs?
trade X items, complete X jobs, deliver X goods, unlocks -> building x,y,z
at various locations jobs: assemble building (resources provided by the the
town stash) additional resources maybe required to finish construction".
Then, the same day: "town growth instead of linear growth should be like a
mission tree, some nodes require a larger population for like smithing etc,
can you capture that in this mockup?"

So a town does not grow through stage goals and batches of unlocks. It grows
through a tree of buildings, drawn and read like the game's mission tree
(`town-missions-tree`, M33). Mocked up in M15's Growth jobs scene
(`towns.html#jobs`, version 15). Written up, not built.

**14.1 The tree.** Each node is one building. A node has:

- **parents**: buildings that must be built first (the bakehouse needs the
  mill, the smithy the market stall);
- **a population**: the least number of people the town must have (the
  smithy needs 12, the inn 20);
- **a goal**, on some nodes only: trade X items, finish X jobs or deliver X
  goods to the town stash. A goal is the node's own requirement, counted
  from the town's whole record, not a bar that gates a stage.

A node **opens** when all of its requirements are met. Opening stakes its
plot (laid by the growth layout, `by: None`, decision 3) with its kind's
cloth and a lamp, and puts its Assemble job on the town board. A finished
node may open its children. Nothing in the tree closes again.

**14.2 Population is the town's number.** The town board shows it first and
largest. The world's hamlet starts with 5 people. Houses are nodes, and a
built house adds its people:

| House | Needs | Adds |
| --- | --- | ---: |
| Weaver's house | none | 3 |
| Potter's house | weaver's house; finish 2 jobs | 4 |
| Farmhand's house | potter's house; deliver 40 goods | 5 |
| Row houses | farmhand's house; 17 people | 7 |

So the town is 8 after the first house, 12 after the second, 17 after the
third and 24 after the row. The stages are labels that follow the number
(decision 7): a hamlet below 8, a village from 8, a town from 24. A stage
gates nothing by itself; the nodes' populations do.

**14.3 The other nodes** (recommendation taken, ask only with screenshots):

| Building | Parents | People | Goal | Coins | Gives the player |
| --- | --- | ---: | --- | ---: | --- |
| Well | none | | | 20 | water drawn free; the town's crops grow, so its trader sells more food |
| Market stall | well | 6 | trade 40 | 25 | a second shelf of stock, and better prices |
| Smithy | market stall | 12 | deliver 30 | 40 | tools made and mended for coins; 2 iron fittings a day into the stash |
| Tannery | smithy | 16 | finish 6 jobs | 35 | leather for packs and harness; 2 hides a day |
| Town wall | smithy | 24 | deliver 90 | 80 | townsfolk and stalls safe at night (survival); a lit gate |
| Stable | market stall | 14 | trade 80 | 35 | a horse to buy (`land-transport`); carts mended |
| Mill | well | 10 | | 35 | grain ground to flour; 4 flour a day |
| Bakehouse | mill | 14 | | 40 | bread to buy; 2 loaves a day |
| Inn | bakehouse | 20 | finish 10 jobs | 50 | a bed that skips the night, hot meals; a respawn point |
| Chapel | potter's house | 16 | | 30 | a bell at dusk; a safe bed for the night |
| School | chapel | 24 | finish 12 jobs | 40 | townsfolk learn trades; a second board job a day |

A house pays 30 coins (the row 40). A town on water adds a dock under the
market stall (14 people, deliver 60): fishing boats to hire and fish at the
stall. The numbers are config, per node, in the town's growth data.

**14.4 How the tree is shown.** On the town board's screen, as a 2D panel
beside the one 3D view (the mockup's Large button makes it an overlay). The
cards are the mission tree's: an icon, the title, the requirements each with
a tick when met, the reward, and one of four states joined by lines:

- **Done**: built; its card shows what it gives.
- **Now**: the open node whose job is in hand.
- **Open**: requirements met, its Assemble job on the board.
- **Locked**: a requirement not met. A node short of people reads "Needs 12
  people (8 now)"; a short goal shows its count.

It pans and zooms as M33 does (drag, wheel or pinch, zoom buttons, Fit), and
works at 390 px. Selecting a card shows its job card and moves the view to
its plot.

**14.5 Assemble jobs.** As before. An open node is an "Assemble the smithy"
job on the board, taken like any job. It sets out a construction site of
the building's preset on its plot (`building-planner` design 6 to 9, the
`building-site` record), built piece by piece with the hammer or the mallet.

- **The town stash pays most of the bill.** A piece takes its materials from
  the stash first; the player's pack pays only what the stash lacks.
- **Some builds need what the stash never holds** ("you bring"): rope for
  the well and the mill, cloth for the stall's awning, iron fittings for the
  smithy's roof (no nails anywhere, owner G26), glass for the inn's and the
  chapel's windows. The job card lists them apart. The pieces that need them
  stay ghosts until they are brought; the rest can be built.
- A site is finished when its last piece is placed; the job is handed in by
  itself then (no walk back to the board).

**14.6 Rewards.** An assemble job pays the node's coins (14.3) and town
reputation (goodwill, `townsfolk` design 7), +10; a plain job +5. A house
pays its people as well. Recommendation taken (ask only with screenshots).

**14.7 The town stash.** A town's store of building goods beside its food
store (decision 6): planks, logs, stone, thatch, shingles, clay and gravel.

- **Filled by** trade (a share of what the player sells the trader: 1 in 4
  of a building good), by delivery jobs (all of it), and by the town's own
  workshops each day once built.
- **Shown** on the board as a short list with counts, and at the hall as a
  heap of crates and logs by the door that grows with it.
- **Spent** only by assemble jobs; it is never sold back.

**14.8 Optional (owner, 2026-12-02).** The owner: "town growth is totally
optional, not required to advance in the tech tree. but it would be fun and
it would generate resources to help the player, and provide a place to spend
money". Growth gates nothing: no mission in any tree and no node of the tech
tree waits on a node of the growth tree. The `grow` mission of
`infrastructure-missions` stays an optional branch.

**14.9 What a grown town gives back.** Each built node serves the player as
its row in 14.3 says. A share of each workshop's daily output (1 in 4) can
go to the player's own plot chest (decision 13) instead of the stash, chosen
at the board.

**14.10 A place to spend coins.** On an assemble job the player can:

- **Pay into the stash**: coins buy a missing stash good at the trader's
  price plus a quarter;
- **Buy what you bring**: a "you bring" item bought from the town at double
  its price (iron fittings, glass, rope, cloth);
- **Commission it**: pay the whole remaining bill in coins (twice the goods'
  price) and the town's builders finish it over the next day.

The coins go to the town's purse, which counts as trade for the goals.

**14.11 Saves.** New optional records only, on the existing record path:
`town_growth` (id: the town's site id; the built and open nodes, the goal
counts, each site's placed pieces) and the stash as a field of `town_life`
with `#[serde(default)]`. A save without them opens with the world's hamlet
built, its counts zero and an empty stash, and runs as today. A node added
to the tree later opens by the same rule in an old town. No format change,
nothing dropped.

**Open questions:** none for the survey; the tree, its nodes, populations,
goals and rewards are recommendations taken (ask only with screenshots). The
owner's review of the Growth jobs scene is the gate.

### As built (2026-12-03)

The owner approved the Growth jobs tab for build on 2026-12-03 ("approved
means build"). Built on `claude/phase-2-1`. Recommendations taken (ask only
with screenshots) where the build had to choose:

- **The rule** is `pbd_core::town_growth::tree`, pure over
  `TreeConfig` (`assets/config/town_growth_tree.ron`, validated: parents
  before children, every bill good a stash good, every good priced, no
  nails) and the town's `Growth` record. Sixteen nodes: the fifteen of
  14.2 and 14.3 and the dock (`on_water`, a harbour). Each node carries
  its parents, people, goal, coins, reputation, the people its houses add,
  its preset, its service, its piece count, its bill in stash goods, what
  you bring and from which piece, and its daily output.
- **Population** is the town's households (`town_life`) plus its built
  houses' people. The board's standing line shows it, and the stage follows
  it (`tree::stage_of`, `village_at` 8 and `town_at` 24), never below the
  stage `town_life` holds (design 7).
- **The stash lives in the `town_growth` record**, not in `town_life`:
  `town_life` is the world's (its daily step is proposed as the world, and
  a player's line on it would refuse that step), and the stash is filled by
  what the player does. The record is written only as the player.
  Workshop output and finished commissions are brought to today when the
  player next touches the record (`Growth::daily`), so the world proposes
  nothing on it. No back pay for the days before a town's record is first
  written.
- **Trade** counts every good sold to the trader (single sales and basket
  deals); the stash takes 1 in 4 of a building good from the running total
  per good, so single sales add up. **Jobs**: every job handed in counts
  one. **Deliveries**: a gathering job's goods all go to the stash; a
  parcel delivery counts towards the goal but brings no goods.
- **Assemble jobs** are the growth record's own: an open node is an
  ASSEMBLE row on the board, taking it makes it the node in hand (Now), and
  its PLACE row strikes the next piece from the board, paid from the stash
  first and the pack after. The job is not one of the economy's `Job` rows,
  so it never takes a board slot. Pieces from `bring_from` on wait for what
  you bring; GIVE hands it over from the pack. The last piece pays the
  node's coins and goodwill (+10) and opens its children.
- **Cloth, glass and iron fittings** are goods (2026-12-03, second pass):
  rows in the goods table with icons drawn by
  `tools/art/town_goods_icons.py`, values (5, 6 and 2 coins), and iron
  fittings made at the forge (an iron ingot and a coal make 4). No kiln
  or loom exists yet, so glass and cloth are bought from the town (the
  "buy at double" option) until one does. No nails.
- **Coins** go to the town's purse, and every `coins_per_trade` (4) coins
  count as one trade for the goals.
- **The workshops' daily goods** (flour, iron fittings, hides) go to the
  stash or, by the board's SWITCH, a quarter to the player's plot chest,
  taken with TAKE at the board.

### As built, second pass (2026-12-03)

- **The building on its plot (14.5).** Taking an Assemble job sets out a
  real `building-site` of the node's preset (small size; the well as a
  traced well) on a plot of the town plan: the first growth-layout plot
  (`by: None`) of the node's kind (a house on a house plot, the well,
  chapel, school and wall on a civic plot, the stall, inn, bakehouse and
  dock on a market plot, the rest on a workshop plot), then any free plot
  that is not a field or pasture (`town_growth::sites`). The `town_growth`
  record keeps each node's site and cell (`sites`, optional). The player
  strikes it with the hammer or mallet through the planner's strike path;
  a growth site's piece is paid by the node's own bill, not the planner's
  cost table: the world site's pieces are spread over the node's pieces
  (`tree::pieces_for`) and each is paid stash first, pack after
  (`Growth::place_upto`). Pieces past `bring_from` wait for what you
  bring. The last piece finishes the node, pays its coins and goodwill,
  and says so. Furniture slots are not counted. The board's PLACE row is
  a debug build's only.
- **Old saves.** A node already built by the board's PLACE gets its site
  set out with every piece standing, so the building appears on its plot.
  A town whose plan has no free plot keeps the node and logs it; no site.
- **The card tree (14.4)** is a TREE button on the town plan screen: one
  card per node with Done, Now, Open or Locked, the first unmet need
  ("Needs 12 people (8 now)"), elbow lines to parents, drag to pan. The
  card clicked shows its assemble rows and the coin options as buttons,
  through the same `Shop::growth`. The mission tree's widget is bound to
  mission chains, so the growth tree is its own small view in the same
  stone kit and badges. No zoom buttons or Fit yet.
- **Services wired:** the market stall gives the trader a second shelf
  (`Trader::shelf`: it also sells goods whose town need is up to 1.5 times
  the first shelf's limit); the smithy's town mends tools for three
  quarters of the price (`tree::smithy_mend`). The mill's flour, the
  smithy's fittings and the tannery's hides are the daily output. Still
  recorded only, no system to read them yet: the inn's bed and respawn and
  its meals, the bakehouse's bread for sale, the stable's horses (every
  trader already sells a horse, `land-transport` design 10), the school's
  second job, the well's free water, the chapel's bell, the wall's safe
  nights, the dock's boats. Recommendations taken (ask only with
  screenshots).
- **Multiplayer:** protocol 9 (and its minimum): `Request::Growth { town,
  node, act, arg }` for take, give, strike, the three coin options and
  the output switch, served by the server on the town's record with the
  player's pack (`Server::growth`, the core's `Growth::serve`), refused as
  `Refusal::Growth`, the record sent to all. A joined player's board and
  strike send it; the coin options are charged to the player's own purse
  on their side first (the server holds no purses), so the server trusts
  the payment. Taking the plot chest's goods stays local.

Still not built: the tree's zoom and Fit and the selected card moving the
view to its plot; the stash heap by the hall (needs a baked prop from
`tools/art`, not drawn in this pass); a joined player's site pieces
placed through the server (the pieces are records the host keeps).

## Risks / Trade-offs

- **The steward is not built.** The growth process needs it. Task 2 builds
  the part of `world-persistence` decision 7 this needs (a clock, due
  periods, `evaluated_through`), behind that change's interface, and nothing
  more.
- **A town grows only as fast as the player builds.** That is the owner's
  idea; a town nobody builds for stays as it is (and may empty if nobody
  sells it food). One household a day keeps it readable when the player does
  build.
- **World towns now change.** They used to be fixed. Their template stays
  `Creation`'s and untouched but for the weathered flag; their plans,
  households and missions are new records.
- **Food drain.** A town eats every day. A player who sells nothing to a town
  and builds it no fields watches it empty. That is the loop's point (crops
  feed the pot and the town), but it could read as a chore; the numbers are
  config.

## Migration Plan

- A save with no `town_plan` or `town_life` records opens as today. On the
  first steward run under this change, world towns get both records
  (decision 10) as `Creation`; nothing else is written.
- No save format changes: two new record kinds on the existing record path.
- Rollback: an older build keeps the new records as text and runs no growth.

## Open questions for the owner

- None in the survey: G19 to G24 were answered on 2026-11-29 (decision 0).
- G19's "No starting towns" is answered (owner, 2026-12-02, decision 13):
  the player never founds a town, builds freely outside towns, and inside
  one builds only in a plot the town planner gives them.

## Decisions taken

- The owner's answers G19 to G24 and the approval for build (decision 0).
- The claim radii and spacing, plots and their kinds, the want missions and
  their coins, the needs and their numbers, the daily step, abandonment's
  numbers, world towns' growth records, the record kinds, the server rule:
  every one a recommendation taken (ask only with screenshots).
