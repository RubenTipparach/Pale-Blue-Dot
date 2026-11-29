# Design: town-growth

## Context

Phase 4a, infrastructure, has three parts worked on beside each other: early
power (`early-power`), town walls and wells (presets of the building planner,
`building-planner` design 13 to 22; civil works were dropped, owner
2026-11-29) and town building. This is town building: how a player founds, plans
and grows a town on the hex grid, and how towns grow by themselves.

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
- **The day** is 2,880 s of play (`pbd_core::daylight::DAY_S`, 48 minutes).

## Goals / Non-Goals

**Goals:**
- A player can found a town, plan it on the hex grid, and watch it fill as
  its needs are met.
- Towns grow by themselves over world time and shrink when their needs fail,
  through the same records and the same construction sites the player uses.
- One rule in `pbd-core` for single player and the server.
- Every old save opens with its towns as they were.

**Non-Goals:**
- Town walls and wells themselves: they are `building-planner` presets
  (design 13 to 22); this change only counts them.
- Power itself: `early-power` designs mills, lines and lamps; this change
  reads whether a town's lamps are on a live line.
- New building kinds: every building a town raises is a `building-planner`
  preset.
- Taxes, a town treasury, town politics, factions, crime. Later, if asked.
- Moving a house, or a town building outside its claim.
- Phase 4b's survival (`survival-mode`): a hungry town does not starve its
  people to death; they leave.

## Decisions

All of these are recommendations taken (ask only with screenshots) unless a
line quotes the owner. The open questions at the end go to the survey with
the mockup's screenshots.

**1. A town is founded by raising a town hall with a charter.**
- **The charter** is a good, bought for 100 coins at the hall of any town at
  village stage or bigger ("Town charter"). It ties founding to the coins the
  player earns from trade and jobs (`townsfolk` 5), and it means a player has
  met a town before founding one.
- **The town hall** is a preset in the planner's library, in three sizes
  (`hall-small`, `hall`, `hall-large`), each with a plan table inside. It is
  set out and built like any site. It needs a charter in the pack to be set
  out; the charter is used up when the hall's last piece goes in.
- **Finishing the hall founds the town**: a `charter` record is written
  (author: the player), its claim is drawn, and the town is a hamlet with
  nobody in it yet.
- **Where it may stand:** its claim (decision 2) must not overlap another
  town's claim, world town or player's, with at least 6 cells between them,
  and the hall must stand on dry land the planner's rules allow. The refusal
  is the planner's own (`build.refused.claim`, "Too close to Brindlemoor").

**2. A claim is a ring of whole cells round the hall.**
- Hex distance from the hall's door cell: 8 cells at hamlet, 12 at village,
  16 at town (217, 469 and 817 cells; 23, 34 and 45 m at 2.833 m a cell).
- It grows with the stage, never shrinks, and stops short of another claim:
  a cell that would bring two claims within 6 cells stays outside.
- It is drawn at the plan table, and in the world by boundary stones on the
  streets that cross it (a baked prop, lit as the ground).
- Inside a claim only its town's plots are planned. A player may still build
  anything there from a blueprint; a building on no plot is the player's own
  and counted by the town only for what it is (a house's beds count, decision
  4).

**3. The town plan marks plots and streets on the grid.**
- **Plots** are runs of 1 to 12 whole cells, contiguous, inside the claim,
  of one kind:

| Kind | For | Counts as |
| --- | --- | --- |
| House | a cottage, house or townhouse preset | beds |
| Field | crops, tilled by the town | food, work |
| Pasture | a pen and its herd (`animal-husbandry`) | food, work |
| Market | a stall or a shop | work, the trader's shelf |
| Workshop | smithy, carpenter, mason, mill | work |
| Civic | a well, a lamp post, a bench, the green | water, light |

- **Every plot fronts a street**: at least one of its cells touches a street
  or road cell (the world's, the player's paved ones, or a street marked in
  the plan). A plot that fronts nothing is refused red ("Needs a street").
- **Streets** are marked in the plan as cells marked for paving, the same
  marks the road planner leaves (`townsfolk` 39a, the lime dust); they are
  paved as any road is, by the player or (decision 7) by the town.
- **A plot is the player's mark, not a building.** It changes no cell; it is
  a field in the `charter` record. A plot already built on cannot be moved
  or redrawn smaller than its building.
- **Each plot has a flag**: "the town may build here" (on by default) or
  "kept for me". The town's builder only uses plots with the flag on.
- **The plan table** is a screen at the hall: a 2D plan of the claim on the
  hex grid beside the world, a brush per kind, the streets, the needs
  readout (decision 5), and a list of what the town wants next. The same
  plan is open from the map (M) when the player stands in the claim. The
  M15 Plan scene is it.

**4. Population is households in beds.**
- A **household** is 1 to 4 people (two on average, seeded) living in one
  house. Every resident is a row in the town's `town_life` record:
  household id, house (a building id), the day it moved in, and the seed its
  look is derived from (`townsfolk` 16).
- **Beds** are the bed slots of a house's furniture (`building-planner`
  presets: a cottage 2, a house 4, a townhouse 6). A house has beds once its
  last piece is in and a bed stands in it.
- **A world town starts full**: its template houses are already lived in, as
  the people derived today are (`townsfolk` 20); those people become its
  first households when its `town_life` record is written (decision 10), so
  nobody a player has met disappears.

**5. The needs.** Each is a share: what the town has against what its people
need, shown as a bar on the needs readout. Per resident per world day, from
`assets/config/town_growth.ron` (first guesses the owner tunes in M15):

| Need | Wanted | Met by |
| --- | --- | --- |
| Housing | a bed each, and 2 free to grow | beds in finished houses |
| Food | 1 food a day | the town store's food goods, used oldest first |
| Water | one well per 16, or 8 within 4 cells of open water | wells (`building-planner` design 18), a river or lake cell in the claim |
| Work | one job per 2 residents | field cell 0.5, pasture 1, stall 2, workshop 3, inn 3, hall 1 |
| Power (town stage) | 1 kW per 16 residents at night | the town's lamps on a live line (`early-power`) |

- **Food** is the first loop's: a good's `food` value (wheat and carrots 1,
  an egg or a milk 1, a fish 2, a cooked dish 3, raw meat 2). The town store
  is filled by its own fields and pasture (a worked field cell yields 0.5
  food a day, a worked pen 2) and by food the player sells at its market,
  which goes into the store as well as paying the player.
- **Light** before power: a hamlet and a village light their streets with oil
  lanterns and fires, as every town does today. Power is a need only at
  town stage, and only for growth past 48 (decision 6).

**6. The daily step, and moving in.** Once a world day, at dawn, the
`town-growth` process steps every town (decision 11 runs it):
1. The store pays the day's food; water, work and power are counted.
2. **A household moves in** when beds are free for it, food and water are
   both met in full, and work is met to 75% or more. One household a day at
   most, so a town fills at a pace a player sees (a hamlet of 12 in about a
   week of world days, about five hours of play).
3. **A household leaves** when food or water has been short three days
   running (the newest household first). One a day at most.
4. **A stage is reached** (decision 7) and the claim grows with it.
5. Wants are listed for the board and the builder, most pressing first: beds
   short before food, food before water, water before work, work before
   power.

**7. Three stages, reached and kept.**

| Stage | Reached at | Also needs | Unlocks |
| --- | --- | --- | --- |
| Hamlet | the hall finished | | claim 8; the board's jobs; a trader on market day (every fourth day) |
| Village | 16 people | a well and a market plot built on | claim 12; a resident trader; `ask` jobs; the town builds houses, fields and pens |
| Town | 48 people | a workshop, an inn, a paved road to another town | claim 16; a second shelf and goodwill rate; the town builds workshops, stalls and streets; power as a want |

- **A stage is never lost.** A town that shrinks below its stage's number
  keeps the stage, its claim and its unlocks, and shows its empty houses.
  The owner's rule that what a player made outlives every change reads
  directly onto this: a player who grew a town keeps having grown it.
- **World towns** start at the stage of what they are: a village at village,
  a walled town, harbour or cave town at town, every other kind at village.
- The `grow` mission (`infrastructure-missions`) counts a stage reached by a
  town the player founded or raised a building for.

**8. Who builds.**
- **The player** builds from blueprints, as `building-planner` has it: a site
  set out on a plot (or anywhere in the claim), built from the pack. A plot
  with a player's site on it is the player's; the town never builds there.
  Raising the preset a want names, inside the claim, hands in an `ask` job.
- **The town** builds on its own once it is a village, as a second process,
  `town-builder`, once a world day:
  - it takes the first want it can answer (a house for beds, a field for
    food, a well for water, a stall or workshop for work, a lamp post on the
    line for power), a free plot of that kind with the town flag on, and the
    smallest preset of that kind that fits;
  - it needs the preset's bill (`building_costs.ron`) in the town store
    (planks, stone, thatch, iron); building goods the player sells at the
    market go to the store, and the trader's restock adds a little every
    day;
  - it sets out a `building-site` whose author is the town
    (`Author::World { process: "town-builder", kind: "charter", id }`) and
    raises it a few pieces a day (one piece per 8 residents, at least one),
    drawn as townsfolk at work on it when the player is near;
  - it paves marked streets in the claim the same way, a cell a day, from
    gravel in its store.
- **The town never changes the player's work.** Every proposal of the two
  processes goes through the yield set whole (`records::YieldSet::check`):
  a cell, piece or record field the player touched refuses it, and the
  process takes the next want. A player who adds a piece to a town site makes
  that piece the player's; the town builds round it. A plot marked "kept
  for me" is never used.
- **A world town grows the same way**, on plots its growth layout gives it
  (decision 10) and never inside its template's footprint.

**9. Abandonment: dark, then weathered, never torn down.**
- **A house with nobody in it** for 10 world days goes dark: its door lamp
  and its windows' candles are not lit, its door is shut. That is derived
  from the residents, not stored, so it lights again the night someone moves
  back.
- **Empty for 30 world days** it weathers: its building record gains
  `weathered: true` and it is drawn with its kit's weathered textures (grey
  boards, mossed thatch, stained plaster: new 32 px textures in the settlement
  set, drawn by a committed script in `tools/art/`). No piece is removed and
  no mesh is rewritten; a texture is chosen.
- **A player's building never weathers.** It may stand dark if nobody lives
  in it, but the world writes nothing to it.
- **A town with nobody in it** for 30 world days closes its board and its
  trader leaves. Its charter, plan, buildings and stage stay. When its needs
  can be met again (the player fills its store), people move back in.
- **Reversed by moving in**: a weathered house that gets a household is
  repaired by the town builder over a few days, a world-authored change to
  the town's own record.

**10. World towns get a growth record when growth first meets them.**
- The first time the steward runs under this version, every world town is
  given a `town_life` record, written with `Author::Creation` (the
  persistence rule for what is generated once when a world is first opened
  under a new version). It holds its stage (decision 7), its households
  (decision 4), an empty store topped up to a week of food, and its growth
  plots.
- **Its growth plots** are laid once by a rule: house plots along its streets
  just outside the template's footprint, fields beyond them, inside its
  claim, never on a cell the player has touched or the road crosses. The
  rule has a version (`growth_layout: 1`) stored with the record, so a later
  rule never moves a plot in a world that has one (the same rule as
  `settlement::record::LAYOUT_VERSION`).
- A world town's template buildings are `Creation`'s and are never changed
  by growth except for the `weathered` flag of decision 9.

**11. Stored records, and the clock.**
- `charter` (schema 1, id: the hall's building id): founder, claim centre
  (an exact cell key) and radius, plots (cells by exact key, kind, flag),
  streets (cell keys), the hall's name. Written by the player, changed by the
  player's plan edits and by the claim growing with a stage (`town-growth`).
- `town_life` (schema 1, id: the town's, the site id for a world town and
  the charter id for a player's): stage, households, the store (goods and
  counts), the short-day counters, empty days per house, wants,
  `growth_layout`, and `evaluated_through` (the last world day stepped).
- Every change to either is an authored journal line: the player's plan
  edits as the player, the daily step as `town-growth`, sites and paving as
  `town-builder`. A building the town raises is a `building-site` and its
  `piece` records, as the player's are, under the town's author.
- **World time only while played** (owner, 2026-09-27, `world-persistence`
  decision 7): the processes step on the world clock, so a town does not
  grow or empty while the game is closed. A world day passes in 48 minutes of
  play, so catching up after a load is at most the day in progress; the
  steward still runs every missed day in order, and a test holds the
  closed form (many days at once) to the stepwise answer.
- **Old saves:** a save from before this change has no `charter` or
  `town_life` records. It opens with every town as it was: same buildings,
  same people (decision 4), and growth starting from there. Nothing is reset
  and nothing is relaid. A build that does not know these kinds keeps their
  lines as text (`records` keeps unknown kinds), so an older build opening a
  newer save loses nothing.

**12. Multiplayer: one rule, run by the server.**
- `pbd_core::town_growth` holds every rule as a pure function: `plot_check`
  (a plot's cells against the claim, the streets and other plots),
  `needs(&TownLife, &Inputs) -> Needs`, `step(day, &TownLife, &Inputs) ->
  Proposals`, `build_choice(&TownLife, &Charter, &Store, &Presets) ->
  Option<Site>`. No Bevy, no rendering.
- The server runs the steward and writes the records; a client sends plan
  edits as intents, which the server checks with `plot_check` and writes as
  that player's lines. Clients draw what the records say. A plan edit by
  another player on the same charter is refused unless the founder allows
  it (later, with `multiplayer`'s permissions; until then the founder alone).

**13. Performance: a far town is a record.**
- The daily step is arithmetic over records: a few hundred towns a day,
  each a few dozen rows, once every 48 minutes. No agent walks, no path is
  found, no mesh is built for a town the player cannot see.
- People are drawn only near (at most 32, within 60 m, `townsfolk` 24), now
  from households instead of the template, the same count.
- A town site is drawn like the player's (`building-planner`), and a
  weathered house is a texture choice. Nothing here adds a draw per resident
  or a light per house beyond what a house of today has.
- No frame cost is claimed: none of this is built or measured.

**14. Ties to the rest of phase 4.**
- **Roads** (`townsfolk`): the Town stage needs a paved road from the claim to
  another town; the infrastructure tree's `two-towns` counts the same join.
  Streets marked in the plan are paved the road's way.
- **Power** (`early-power`): a line into the claim lights the town's lamp
  posts at night and counts as the power need; a motor-driven mill or
  grinder in a workshop plot counts as work.
- **Wells** (owner, 2026-11-29: "make the wells part of the building
  planner too"): a well is the building planner's `well` or `well-house`
  preset (`building-planner` design 18), set out and built piece by piece
  like any blueprint, by the player or as a growth plot; each serves
  `well_serves` (16) residents and is the water need.
- **Town walls** (owner, 2026-11-29: "just the ability to build those town
  walls would be nice, you can roll that into the ouse
  building/architecture system"): a wall closed round the claim with a gate
  makes a walled town (`building-planner` design 20). A town at town stage
  may ask for one on its board; it never raises a wall by itself.
- **Trade** (`townsfolk` 6, 7, 37): food and building goods sold at the market
  fill the town store; a village's trader stays, a town's has two shelves.
- **Town missions** (`infrastructure-missions` branch 3): the wants feed the
  board's `ask` jobs ("Build a well", "Build a house"); `grow` counts stages.

**15. The mockup: M15, two new scenes.** M15's scenes are already its tabs
(each is a bare `#anchor`, one 3D view, built when chosen). It gains:
- **Grow** (`#grow`): one founded town on a world road at hamlet, village and
  town (a stage control), its plots on the grid (lime dust for plots the town
  may build on, ochre for plots kept for the player, empty or built), a
  needs panel (housing, food, water, work, power) with who built each
  building, a toggle for needs failing (two houses dark and weathered), day
  and night. At night it is lit by its own lanterns, fires, windows and (at
  town stage) its lamp posts on the line.
- **Plan** (`#plan`): the plan table: the hall just raised beside a world
  road, a 2D plan of the claim with a brush per plot kind and the streets,
  the needs it would meet, and the plots drawn into the world as they are
  painted.
- The descriptive text is in the page's info modal.

## Risks / Trade-offs

- **The steward is not built.** Both processes need it. Task 2 builds the
  part of `world-persistence` decision 7 this needs (a clock, due periods,
  `evaluated_through`), behind that change's interface, and nothing more.
- **A town builds slowly on purpose.** One household a day and a few pieces
  a day keep a town readable as it grows and keep the step cheap. If it feels
  slow, the numbers are config.
- **World towns now change.** They used to be fixed. Their template stays
  `Creation`'s and untouched; only their growth plots, their households and
  the weathered flag change.
- **Food drain.** A town eats every day. A player who sells nothing to a town
  and gives it no fields watches it empty. That is the loop's point (crops
  feed the pot and the town), but it could read as a chore; Q4 asks.

## Migration Plan

- A save with no `charter` or `town_life` records opens as today. On the
  first steward run under this change, world towns get their `town_life`
  records (decision 10) as `Creation`; nothing else is written.
- No save format changes: two new record kinds on the existing record path.
- Rollback: an older build keeps the new records as text and runs no growth.

## Open questions for the owner (to the survey, with screenshots)

- **Q1. How is a town founded?** (a) a charter bought at a town's hall for
  100 coins, then a town hall raised; (b) a hall raised from its preset, no
  charter; (c) a charter crafted at the drafting table. Recommendation (a):
  it ties founding to coins earned and to a town already met.
  Screenshot `docs/screenshots/town-growth/plan-day.png`.
- **Q2. How are plots laid?** (a) painted cell by cell, any shape of 1 to 12
  cells fronting a street; (b) fixed lots dealt along each street (two cells
  deep). Recommendation (a): it is the same hex brush as the planner and lets
  a plot follow a river or a slope. Screenshot `plan-day.png`.
- **Q3. Where may the town build by itself?** (a) on plots the player marked,
  unless kept; (b) anywhere free in its claim; (c) nowhere, the player builds
  every building. Recommendation (a): the town grows where the player asked
  and never surprises them. Screenshot `grow-village-day.png`.
- **Q4. The stage numbers.** Village at 16 people with a well and a market;
  town at 48 with a workshop, an inn and a paved road to another town.
  Recommendation: those. Screenshots `grow-hamlet-day.png`,
  `grow-village-day.png`, `grow-town-day.png`.
- **Q5. How does an empty house look?** (a) dark, then weathered textures,
  never torn down; (b) dark, then collapsing to a ruin over time.
  Recommendation (a): nothing a save holds is lost, and it can be lived in
  again. Screenshot `grow-village-failing-night.png`.
- **Q6. Power at town stage.** (a) a want that lights the lamp posts and lets
  a town grow past 48; (b) required to become a town; (c) only a look.
  Recommendation (a). Screenshot `grow-town-night.png`.

## Decisions taken

- Founding by charter and hall, the claim radii and spacing, plots and their
  kinds, the needs and their numbers, the daily step, the stages, the town
  builder's rules, abandonment's two steps, world towns' growth records, the
  record kinds, the server rule: every one a recommendation taken (ask only
  with screenshots); Q1 to Q6 go to the survey with the mockup.
