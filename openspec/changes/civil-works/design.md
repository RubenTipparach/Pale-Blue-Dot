# Design: civil-works

## Context

Phase 4a is infrastructure (CLAUDE.md, "The first game loop"); this change
is its civil engineering part. The owner's words, 2026-11-29: "mockup stuff
for rest of phase 4". The roadmap step: "Wells, retaining walls, culverts,
stone bridges, ferries and mill races, each a blueprint built piece by
piece". Two other changes carry the rest of phase 4a: power and automation
(`early-power`, `early-automation`) and town growth (`town-growth`). This
change does not touch them; where a civil work meets them it says so.

What the code already has, and this design leans on:

- **Cells.** A cell is 2.833 m flat to flat and 1 m a layer
  (`openspec/specs/planet/scale`). A placed block keeps its material
  (`world/editing`), each on the edit log through the durable path.
- **The building planner** (`pbd_core::building::{plan, site, costs,
  scaffold}`): a plan in its own axial coordinates charted onto the planet
  at an origin, a turn in sixths and a base layer (`chart_plan`); a site
  record (`building-site`, schema 1) whose built state is derived from the
  `piece` records (`site::is_built`); the diff that marks built pieces a
  changed plan drops (`site::diff`, `next_down`); scaffolding put up and
  taken down by the site (`scaffold_bays`, `scaffold_cost`); the mallet's
  strokes; the world setting Planned or Free.
- **Roads** (`pbd_core::roads`): stakes and marked cells (`road-plan`),
  paving with gravel, a deep-water crossing bridged with a plank deck at
  most `max_bridge_cells` (6) long, refused past that with
  `Clash::TooWideToBridge` ("Too wide to bridge"); cut and fill of up to two
  layers.
- **Water** (`pbd_core::liquid`): a source or a flowing cell at a level 7 to
  0; a side neighbour gives its level less one, a flowing cell above gives
  its level plus `DROP_BOOST` (4), capped at `LEVEL_MAX` (7), within `RANGE`
  (8); `RENEW` (3) sources make a source. Generated water is never queued;
  only an edit beside it starts it moving.
- **Logs** (`pbd_core::log_drive::step`): a log moves with the water's
  surface current and stops where the water stops or is too shallow.
- **Street steps** (`path-stairs`): one cell of stone steps in six risers of
  0.167 m where a path climbs a layer.

## Goals / Non-Goals

**Goals:**
- Six works and a seventh that clearly fits: a well, a retaining wall, a
  culvert, a stone bridge, a cable ferry, a mill race, a flight of steps.
- For each: what it does in play, how it is laid out, its pieces and goods
  and tier, and how it meets the water's rule and the cells.
- One way to build all of them, the building planner's.
- What is cells and what is a record; saves; the server's rule.
- A mockup tab the owner can judge.

**Non-Goals:**
- A weir or dam that raises a river (M20's tier II; decision 10).
- Aqueducts, canals and locks (phase 5; decision 15).
- The world building civil works by itself (the world's roads using stone
  bridges, a town sinking its own well): later, on the same path
  (decision 14).
- The missions: `infrastructure-missions` owns them; this change gives them
  the `works` events they count.
- Any change to generation. Nothing here is a new generator version.

## Decisions

**1. One way to build: a civil site, built piece by piece.**
- A civil work is a **civil plan** set out as a **civil site** and built
  piece by piece with the mallet, the way a house is (`building-planner`
  design 5 to 7): its pieces are ghosts, a piece buildable now is a full
  ghost and one waiting on others is faint, F with the tool in the pack
  strikes it, the goods come out of the pack on the last stroke, the HUD
  shows "{left} of {total} left" and the bill still needed, and the site can
  be changed mid-build by a diff that marks built pieces the new plan drops.
- **A civil plan is in cells and layers, not rooms and storeys.** Its
  pieces are of five kinds:
  - `Cell { at, layer, material }`: a block placed (dressed stone, rubble,
    gravel fill, packed earth);
  - `Cut { at, layer }`: a block dug out (a race's channel, a well's shaft);
  - `Edge { at, side, layer, kind }`: a piece on a cell edge (a parapet, a
    well's lining course, a gate frame, a rail), the building module's
    `Shape::Wall` family in a civil kit;
  - `Model { at, side, layer, kind }`: a baked model placed (a windlass, a
    water wheel's axle seat, a ferry landing's bollard);
  - `Temp { at, layer, kind }`: the site's own temporary works (an arch's
    centring, a cofferdam is not in this tier), put up and taken down by the
    site like scaffolding, their goods given back.
- `at` is an axial cell from the plan's origin and `layer` is from the
  plan's datum (the ground under its origin when set out), charted onto the
  planet exactly as `chart_plan` charts a house: origin on the aimed cell,
  turned in sixths. A linear work's cells come from its stakes instead
  (decision 2).
- **Tools.** The mallet strikes cells, edges, models and temporary works; a
  `Cut` is dug with the shovel or the pickaxe as any dig (`dig` rules), and
  counts as built when the cell is air (or water, once the water arrives).
- *Why its own plan:* `building::plan::Plan` is rooms painted on storeys,
  whose outside edges become walls. A bridge has no rooms and a well goes
  down, not up. The site machinery (diff, progress, removal, ghosts, the
  HUD) is the same functions, made generic over the piece; recommendation
  taken (ask only with screenshots).
- *Why a separate record kind:* `building-site` already means a house site,
  and two shapes of plan in one kind would make each reader guess; the
  planner's own "As built" chose `building-site` over `site` for the same
  reason.

**2. Laid out with stakes or set out whole.**

| Work | Laid out | What the player gives |
| --- | --- | --- |
| Well | whole, from the Civil list | the cell (the well is one cell and its six neighbours' edges) |
| Retaining wall | stakes along its foot | the line (2 to 12 cells), the height (1 to 3 layers), which side holds the ground |
| Culvert | whole, on a road plan's marked cell over running water, or on a stream before the road | nothing else: it fits the channel it is put over |
| Stone bridge | two stakes, one on each bank | the axis; the planner fits abutments, piers and arches to the gap (decision 6) |
| Ferry | two stakes, one on each bank | the crossing; the landings and the rope follow |
| Mill race | stakes from the river's bank to the wheel pit and on to the tail | the line; the planner sets the bed's steps to the rule's grade (decision 9) |
| Steps | stakes up a slope | the line; a flight cell on every cell that climbs a layer |

- **Stakes are the road's** (`townsfolk` 39): the same good, the same
  driving and taking back, the same search between stakes (with the work's
  own limits instead of the road's: a race may run level; a wall follows any
  line). While stakes are in hand with a linear civil blueprint picked in
  the planner's Civil list, the next stake shows the work's ghost along the
  line at half strength.
- **Set out** costs nothing, as a house site: the `civil-site` record is
  written, stakes stand at the work's ends and corners and lime lines are
  painted into the cells' tops along its outline (`townsfolk` 39a's look,
  never an outline drawn round it).
- **Checked whole** before it is set out, the first failure named
  (decision 12's words): the works' own rules (decisions 4 to 10), and the
  planner's world checks (a pentagon, a town's footprint, a player's edit in
  the way, `building-planner` design 5).

**3. Cells, pieces, models and spans.**

| What | Is | Saved as | Why |
| --- | --- | --- | --- |
| Piers, abutments, an arch ring (its soffit shape on the cells), spandrel fill, a deck, a culvert's cover and lining, a retaining wall, a race's lining and bed, steps' blocks | **cells** | edits (the edit log), material `DressedStone`, `Rubble`, `Gravel` or earth | they carry load, hold ground or hold water: the walker, collision, light, water and digging all read cells |
| A race's channel, a well's shaft | **cuts** (cells made air) | edits | water and the walker read them as any dug cell |
| A race's head gate | a **cell** with two states | an edit each way (`Gate` shut, air open) | the water rule reads cells, so a gate must be one (decision 9) |
| Parapets, a well's lining courses and parapet ring, a gate's frame, rails, coping | **pieces** on cell edges | `piece` records (building's B3) | thin parts on an edge, as walls are; collision and light already read pieces |
| A windlass, a water wheel, a ferry raft, bollards | **baked models** | the piece or craft record that places them | CLAUDE.md, "Models are baked": glTF in `assets/models/`, never built in code |
| A ferry's rope | a **span** drawn in code | its two anchors in the `civil-site` record | "whatever spans two points" is code (CLAUDE.md) |
| An arch's centring | a **temporary work** | the `civil-site` record's bays standing | like scaffolding: the site puts it up and takes it down |
| The water in a race, a culvert, under an arch, at a well's foot | **water cells** | the water's own edits (authored by the water), or one edit by the well (decision 4) | the water rule moves it; nothing here moves water by hand |

- **The arch's curve is a shape on its cells, like a road's slope.** An arch
  cell is a `DressedStone` cell with a **soffit** shape on its surface word
  (as a road cell carries its slope, `world/roads` "A road is its own shape
  over its ground"): its underside is cut by the arch's arc (its span, rise
  and its place in the ring), smooth across the ring, with the ashlar courses
  following the curve. The walker's and a craft's collision read that shape,
  as they read a road's slope, so a raft under a haunch meets the stone
  where it is drawn. Water, light and digging read the cell whole: the water
  never stands above the springing, and a dug arch cell is gone whole. The
  culvert's cover uses the same cut with a shallow rise. Recommendation
  taken (ask only with screenshots): a stepped arch read whole would leave
  invisible stone under the haunches or stone the walker passes through.
- **Edge pieces in a row are drawn as one run.** A parapet or a coping is
  a piece on each edge it stands on, but the mesher joins the pieces on a
  row of edges into one wall, mitred where two edges meet, with one coping
  along it, so a bridge's parapet reads as one wall following the cells and
  never as a row of boxes (CLAUDE.md, "No obvious primitives").
- **New materials**, codes from the free range in `terrain::Material`:
  `DressedStone` (ashlar, the settlement set's `stone` texture), `Rubble`
  (mortared fieldstone, `fieldstone`), `Gate` (planks in a frame). Each is a
  placed block that keeps its material (`world/editing`). No generator
  places them, so no world's ground changes.

**4. The well.**
- **In play:** a source of fresh water anywhere the water table is in reach:
  a bucket filled at the windlass is fresh (`survival-mode`'s drink), a town
  or farm far from a river gets water, and the well's lamp is a place to
  stop at night. F at the windlass draws a bucket; the source cell at the
  well's foot is never used up (the well draws, it does not take the cell).
- **Layout:** set out whole on one cell. The plan digs the cell's column
  down until it reaches the **water table** (below), lines it, and builds the
  head.
- **The water table** is derived, never saved: the higher of sea level and
  the ground's top less `well_depth` layers for the biome (grassland and
  forest 5, steppe 7, desert 12, tundra 6 under the frost), and within
  `well_river_reach` (6) cells of a river or lake, that water's surface. It
  is read only by a well site, so digging anywhere else is as dry as today.
- **Pieces:** `Cut` the shaft cells; `Edge` lining courses on the shaft's six
  edges through every layer of loose ground (dirt, sand, gravel, clay), rock
  left bare; a parapet ring (six curved courses of dressed stone, one
  piece each, with a rounded coping, 0.8 m high); two posts and the
  windlass (a baked model); a small shingle roof on the posts (optional in
  the plan).
- **Water:** when the shaft's last `Cut` reaches the water table, the well
  writes one source at the shaft's foot, an edit authored by the well site.
  It is the only water this change places. The source sits in a hole walled
  by ground and lining, so the rule leaves it where it is.
- **Goods and tier:** the mason's tier (`infrastructure-missions`'
  `mason`). A lining course 1 dressed stone; the parapet 6 dressed stone and
  2 mortar; the posts and windlass 2 log, 1 rope, 1 bucket. A typical
  grassland well (three layers of earth) is 18 + 6 = 24 dressed stone.

**5. The retaining wall.**
- **In play:** a terrace. Ground does not slump here and this change does
  not make it (that would change how every old world behaves); what a wall
  gives is a level place on a slope:
  - a building site behind or below a wall counts its footing as level:
    the wall's face is the step `max_footing` would otherwise refuse
    ("Too steep here");
  - a road along a wall may cut or fill up to the wall's height (3 layers),
    past the road's own 2 (`world/roads`, "Cut and fill");
  - its face is a bank the water treats as rock: the side of a race on a
    slope, the edge of a quay.
- **Layout:** stakes along its foot; height 1 to 3 layers; the planner asks
  which side holds the ground and cuts or fills the other side level with
  the wall's top or foot.
- **Pieces:** `Cell` per cell and layer of `Rubble` (mortared fieldstone),
  or `DressedStone` for a dressed face; a coping course (an `Edge` piece of
  dressed stone along the top, bevelled); the cut or fill behind or in
  front as `Cut` or `Cell` of earth.
- **Goods:** a rubble cell 1 block of stone and 1 mortar; a dressed cell 1
  dressed stone and 1 mortar; the coping 1 dressed stone a cell.

**6. The stone bridge.**
- **In play:** a road across water too deep to ford, wider than a plank deck
  reaches and that never rots; boats, rafts and logs pass under its arches.
- **Layout:** two stakes, one on each bank. The planner finds the gap's
  cells along the axis and fits the bridge:
  - an **abutment** on each bank (dressed stone from the bed or the bank's
    rock up to the deck);
  - **piers** in the water where the gap is wider than one arch, each one
    cell, founded on the bed;
  - an **arch** over each opening between two supports;
  - spandrel fill over the ring, the deck at the road's height, parapets on
    the outer edges, and approach ramps that slope a layer a cell as a road
    does.
- **Span limits by material** (`civil.ron`, `spans`):

| Bridge | Clear span of one arch or beam | Longest bridge | Tier |
| --- | --- | --- | --- |
| Plank deck on log trestles (today's road bridge) | 1 cell between trestles | 6 cells (`max_bridge_cells`) | gravel, built |
| Rubble arch (fieldstone in mortar) | 1 cell (2.8 m) | 6 cells | mason |
| Dressed stone arch | 3 cells (8.5 m) | 10 cells | mason, after the culvert |
| Iron truss | 6 cells | 18 cells | phase 5 (industry) |

  Water wider than the longest bridge is the ferry's (decision 7).
- **The arch's shape:** segmental, its rise `arch_rise` (0.3) of its clear
  span, rounded up to whole layers (a 3-cell arch rises 3 layers, a 1-cell
  arch 1), springing at or above the water's surface, so the opening
  clears the water by at least `arch_headroom` (2) layers at its crown. The
  ring is the layer of cells the arc passes through, its crown cell one
  layer (1 m) deep under the deck.
- **Order:** abutments and piers first; then the **centring** (timber ribs
  and lagging on legs in the river, a temporary work, 6 planks and 2 log a
  cell of span); then the ring, laid from both springings; the crown cell is
  struck last (the keystone) and needs both haunches built; then the
  centring comes down (its goods back) and the spandrels, deck and parapets
  go on. A ring cell is buildable only on built centring or a built
  neighbour in the ring, so the order is the rule's, not a script.
- **Water:** a pier is a cell placed in water: an edit, so its neighbours
  are queued; generated river water is source cells, which stay sources, so
  the river runs round it. The openings are open cells.
- **Logs and craft:** `log_drive::step` already stops a log where the water
  is blocked; a pier is blocked water, an opening is not. A raft or a boat
  passes an opening whose headroom over the surface is at least its own
  height (a raft 1 layer, the cog does not).
- **Goods:** a ring or pier cell 1 dressed stone and 1 mortar; spandrel fill
  1 rubble cell (1 stone, 1 mortar); a deck cell 2 gravel on the fill; a
  parapet edge 1 dressed stone. A 3-cell dressed arch with its abutments,
  45 dressed stone, 23 mortar, 18 gravel and 2 stone, with 18 planks and 6
  logs lent to the centring and given back (the mockup's bill, 64 pieces).

**7. The ferry.**
- **In play:** water too wide to bridge (more than 10 cells, "Too wide to
  bridge" today), crossed on a raft pulled hand over hand along a rope.
- **Layout:** two stakes on the two banks; the rope runs between them, at
  most `ferry_reach` (40) cells (113 m).
- **Pieces:** at each bank a **landing**: two to three cells of plank deck
  on log piles stepping down to the water (`pier-landfall`'s jetty pieces);
  a **bollard** at each (a baked model) holding the rope; the **rope**, a
  span drawn in code, 1.5 m over the water, sagging to 1 m mid-river; the
  **ferry raft**, a baked model (`river-craft`'s raft, larger, with a rail
  and a pulley post), a craft record.
- **Crossing:** F on the raft's pulley post pulls it along the rope at
  `ferry_pull` (1.2 m/s); the current (`vehicles::fresh_water`, as logs and
  rafts read it) pushes the raft sideways against the rope and is taken by
  it, so it never drifts off the line. The raft's place is one number along
  the rope, server-owned in multiplayer.
- **Water and logs:** the rope is not a collider for logs or craft in this
  tier (a log passes under; a sail would foul it, and sails cross it at
  their own risk in phase 5); recommendation taken (ask only with
  screenshots).
- **Goods:** each landing 8 planks, 4 log; bollards 2 log; the rope 1 rope
  every 4 cells; the raft 12 planks, 4 log, 2 rope.

**8. The culvert.**
- **In play:** a road over a stream or a race stays dry and paved, where it
  fords today (a shallow ford is gravel in the water) or decks.
- **Layout:** set out whole on a road plan's marked cell over running water,
  or on a stream before the road is marked (a marked road then treats it as
  dry ground at the cover's top). One cell per lane of road over it.
- **Pieces:** the **channel** stays as it is (the water's own cells); the
  stream's sides at the channel's layer are lined with `DressedStone` cells
  where they are not already rock; a **cover** cell of dressed stone over the
  channel, its underside a shallow arch (decision 3); **headwalls** as edge
  pieces on the two faces where the channel enters and leaves, up to the
  road; a road cell paved on top.
- **Fits:** the stream's water must be one layer deep under the cover; a
  deeper stream is "Too deep for a culvert" and is bridged instead.
- **Water:** the channel is open cells, so flowing water runs through by the
  rule; the cover is an edit beside water that queues it, and it carries on
  as before. **Logs** stop at a culvert's mouth: the cover leaves no
  headroom, which `log_drive` reads as blocked.
- **Goods:** the cover 2 dressed stone and 1 mortar; lining 1 dressed stone a
  cell; headwalls 2 dressed stone each; 4 gravel for the road over it.

**9. The mill race.**
- **In play:** a channel that takes water from a river to a water mill's
  wheel and back, so a mill can stand off the river and turn at full output
  even where the river is slow. It is the civil works' link to power
  (`early-power` design 5).
- **The rule decides the grade.** Water on a level bed loses a level a cell
  (7, 6, 5, 4 ...) and gains `DROP_BOOST` (4) where it falls a layer, capped
  at 7. So a race that steps its bed down one layer at least every
  `race_step` (4) cells carries water at a level for any length; a level
  reach may run up to 6 cells (the level falls to 1 and still flows). The
  planner sets the steps from the stakes and refuses a line that cannot keep
  the grade ("The race cannot fall here").
- **Where it is worth cutting:** a race only gains a fall at the wheel where
  the river falls more than the race between its head and its tail: across
  a bend's neck, beside rapids or a fall. The planner shows the fall at the
  wheel pit it would get; under one layer it refuses ("No fall for a wheel").
- **Pieces:**
  - the **head gate**: a `Gate` cell in the race's first cell beside the
    river, in a dressed stone frame (edge pieces); F opens it (the cell
    becomes air: an edit) and shuts it (the cell becomes `Gate`: an edit);
  - the **channel**: `Cut` cells at the river's water layer (the first reach)
    stepping down by the rule's grade, lined with `DressedStone` (or
    `Rubble`) cells on its sides and bed where the ground is loose;
  - the **wheel pit**: a cut one layer or more below the race's last reach,
    the mill's wheel hung in it, the fall onto the wheel;
  - the **tail race**: cut cells from the pit back to the river below.
- **Water:** opening the gate is an edit beside a river source, which queues
  it: water runs down the race by the rule, falls into the wheel pit and
  runs out by the tail. Shutting it stops the feed: the flowing cells lose
  their source and dry by the same rule. Nothing moves water by hand.
- **The mill reads the fall** (`early-power` design 5): a wheel whose cell is
  **falling** water reads full flow (1.2 m/s and above, its rated 6 kW);
  a wheel in flowing water reads that water's flow as today. With the gate
  shut the race is dry and the wheel stands (0 kW): it is the sluice
  `early-power` asks for, made of a cell. Recommendation taken (ask only with
  screenshots); `early-power` keeps its text, and this is the rule its build
  reads.
- **If the tail cannot reach the river**, the water spreads `RANGE` cells
  from its last fall and stops, as any poured water does; it never floods
  past that. The planner warns ("The tail does not reach the river") but
  allows it, since a pond below a mill is a choice.
- **Logs** stop at the gate's grating (a trash rack, part of the gate
  frame): a log drive cannot be led into a race.
- **Goods:** the gate 4 planks, 1 iron ingot (the winch) and its frame 4
  dressed stone; lining 1 dressed stone a cell side; the pit's walls 8
  dressed stone; the mill itself is `early-power`'s.

**10. No weir or dam in this tier.**
- Luanti's rule never raises water behind a wall: sources do not build up,
  and generated river water never moves. A weir across a river here would
  only block it. Raising a river needs a dam that fills by a rule of its own,
  which is M20's tier II (`infrastructure-missions` keeps "A dam stays M20's
  tier II"). Recommendation taken (ask only with screenshots).
- What the race takes instead is the river at its own level, which needs no
  weir.

**11. Steps on a slope.**
- **In play:** a path that climbs a slope in a flight of stone steps instead
  of a metre's jump each layer, so a town's paths and a mill's yard walk.
- **Layout:** stakes up the slope; every cell where the line climbs a layer
  becomes a step cell, every other cell a paved landing.
- **Pieces:** the step cell is `path-stairs`' street step (six risers of
  0.167 m, one cell), built of `DressedStone`; landings are paved road cells.
  The world's towns already cut them; this lets the player.
- **Goods:** 3 dressed stone a step cell, 2 gravel a landing.

**12. Refusals and plain text.** Every word is a locale key under
`civil.*`, short and plain, the first failure named: "Too wide for this
arch", "Too wide to bridge", "Too deep for a culvert", "The race cannot fall
here", "No fall for a wheel", "The tail does not reach the river", "No water
here", "Too steep here", "Something is in the way", "Needs a mallet",
"Needs {count} {good}". Ghosts are a tint of the shape, never an outline.

**13. Goods and the tier.**

| Good | Made at | Takes | Makes | From |
| --- | --- | --- | --- | --- |
| `mason-bench` | workbench | 4 planks, 4 block:stone, 1 iron ingot | 1 block | `infrastructure-missions` |
| `dressed-stone` | mason's bench | 1 block:stone | 1 | `infrastructure-missions` |
| `mortar` | mixer | 2 sand, 1 crushed stone, 1 water bucket | 4 | `infrastructure-missions` |
| `gate` | workbench | 4 planks, 1 iron ingot | 1 | new |

- The tier is the masonry tier after the grinder, the mixer and gravel. The
  works open in `infrastructure-missions`' order (well, retaining wall,
  culvert and race, stone bridge, ferry), each blueprint shown in the Civil
  list once its mission opens it (`bp-*`), by the same open rule as a
  recipe. Steps open with the retaining wall.
- `infrastructure-missions` proposed a bill per blueprint; this change's
  bills (decisions 4 to 11) replace those numbers when that change is built.
- `civil_costs.ron` holds every number, with a `cost_scale` like the
  planner's. A Free world builds civil works whole at no cost, as it does a
  house (`building-planner` design 11).

**14. Records, saves and the durable path.**
- **`civil-site`**, the player's, schema 1, id counted up and never reused:
  the work's kind and preset, its chart (origin cell key, turn, datum
  layer) or its stakes (cell keys in order), its parameters (height, spans,
  which side holds the ground), the ids of pieces marked for removal, the
  temporary works standing, and for a ferry its two anchors. Written on set
  out, on every plan change and when a temporary work goes up or down, with
  the pack in the same journal line.
- **Built is derived:** a `Cell` piece is built when the cell's edit holds its
  material; a `Cut` when the cell is air or water; an `Edge` or `Model` when
  its `piece` record exists. Striking a piece writes the edit or the piece
  record and the pack in one journal line; nothing in the site record
  changes. A gate's state is its cell, nothing else.
- **Water a work changes** is the water's own edits (authored by the water,
  `world/water`), and the well's one source is an edit authored by its site.
- A finished site keeps its record (so it can be changed later); its stakes
  and lime lines go.
- **Old saves:** they have no `civil-site` records and no new materials, and
  open unchanged. No generator changes, so no generator version moves. A
  world-made change never overwrites a player's civil cells (CLAUDE.md,
  "The player is not the only author of change").
- **An older build opening a newer world** keeps the `rec` lines as text
  and meets new material codes in the edit log; what it does with an unknown
  code today is measured and pinned by a test before the materials land
  (task 2.2), and the materials are added only if that leaves the older build
  a playable world (stone where it cannot read).

**15. Multiplayer (phase 3b): one server rule.**
- The rules are one module, `pbd_core::civil`, run by the server for every
  client: setting out, every stroke, a gate opened or shut, a bucket drawn, a
  ferry pulled. A client asks; the server checks with the same functions,
  writes the journal and sends the change; a client's ghost is only a
  preview.
- The water a gate starts is ticked by the server's water, as all water is.
- The ferry raft's place along the rope is the server's; a client draws it
  where the server says and predicts only its own pull.
- Civil cells are edits, so they are in the per-region checksums already.

**16. Phase 5 and later.**
- **Aqueducts** wait for phase 5 (M20, M28 in the roadmap's mass transport):
  a race carried across a valley on a row of arches. They need this change's
  arch and race rules both, and a channel cell that holds water over air (a
  lined trough the water rule treats as a bed), which is new.
- Canals and locks, iron truss bridges, the dam and the weir (M20 tier II),
  the world's own roads choosing stone bridges and culverts (a new roads
  version, new worlds only), and towns sinking their own wells
  (`town-growth`'s call) all build on these records and rules.

**17. Tunables** (`assets/config/civil.ron`, validated, units named):

| Tunable | Default | Unit | What it changes |
| --- | --- | --- | --- |
| `spans` | plank 1/6, rubble 1/6, dressed 3/10 | cells (clear span / longest) | decision 6 |
| `arch_rise` | 0.3 | of the clear span | an arch's rise |
| `arch_headroom` | 2 | layers | the least clearance at the crown over the water |
| `race_step` | 4 | cells | the most a race runs before its bed steps a layer |
| `race_level_reach` | 6 | cells | the longest level race |
| `well_depth` | grass 5, steppe 7, desert 12, tundra 6 | layers | the water table under the ground |
| `well_river_reach` | 6 | cells | a river's surface sets the table within this |
| `ferry_reach` | 40 | cells | the longest rope |
| `ferry_pull` | 1.2 | m/s | the raft's speed pulled |
| `wall_height_max` | 3 | layers | the tallest retaining wall |
| `strokes` | cell 3, edge 2, model 2, temp 1 | strokes | how long a piece takes |
| `cost_scale` | 1.0 | x | every civil cost |

## The mockup (M6 version 4)

`docs/mockups/building.html`, a fourth tab `#civil`, "Civil works", beside
Planner, Site and Free building; its code is
`docs/mockups/building/civil.js`. One river valley, by day and at night:

- a dressed stone bridge of one 3-cell arch over the river, with a **build
  stage** control: set out (stakes, lime lines, the whole ghost), abutments,
  centring, the ring from both springings, the keystone, the centring struck
  and the spandrels, deck and parapets, finished; the bill done so far
  against the whole;
- the road crossing the mill race on a **culvert** (its cover's shallow arch
  and headwalls, the water running through);
- a **mill race** from a head gate on the river, its bed stepping down a
  layer after 4 cells, to a wheel pit and back by a tail race, with the
  water running in it, and a **Head gate** control that shuts it (the race
  drains and the wheel stands still);
- a **retaining wall** of mortared fieldstone holding the slope behind the
  mill's levelled yard;
- a **well** on the east bank with its parapet, posts, windlass and lamp;
- a 2D **blueprint** of the bridge's elevation beside the 3D view, the
  stage's pieces filled in;
- lit at night by the bridge's lamps, a brazier at the works, the well's
  lamp and the mill's door lamp and windows, each lighting what is near it;
  the moon as dim as the game's night.

Mockup-only, and not a claim about the game: the windlass, the water wheel
and the mill house are drawn in code (in the game they are baked models and
an `early-power` building); the dressed stone and mortar icons are M33's 16 px stand-ins
(`tools/art/infrastructure_icons.py`) until the game has its own.
Screenshots: `docs/screenshots/civil-works/` (headless Chromium, software
rendering, in a cloud session; no frame times taken).

## Owner answers

None yet. The open questions (tasks 1.5) go to the survey with the
screenshots beside them; until answered every call above is a
recommendation taken (ask only with screenshots).

## Open questions for the owner

- **C1. The dressed arch's span.** 3 cells (8.5 m) a span, 10 cells
  longest, piers between (recommended), or 2 cells a span with more piers,
  or 4 cells with taller arches. Screenshot: the finished bridge.
- **C2. The centring.** Show the timber centring as its own built and
  struck stage (recommended), or have the ring go up without it. Screenshot:
  stages 2 and 3.
- **C3. The well's depth.** A derived water table, 5 layers under grassland
  and 12 under desert, a river's surface near one (recommended), or a fixed
  depth everywhere. Screenshot: the well.
- **C4. The race's grade.** A step a layer at least every 4 cells, the
  water rule's own grade (recommended), or a smooth slope that the rule
  would need changing for. Screenshot: the race and its step.
- **C5. The gate as the mill's sluice.** Shutting the head gate stops the
  mill (recommended), or keep the separate sluice at the mill house too.
  Screenshot: the race shut and drained.
- **C6. The culvert's logs.** Logs stop at a culvert's mouth (recommended),
  or culverts pass logs. Screenshot: the culvert.
