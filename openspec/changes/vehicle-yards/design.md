# Design: vehicle-yards

## Context

The proposal quotes the owner. Three asks:
- larger fabricators, cranes and printers;
- drydocks and ships made of hex blocks that the player walks;
- chibi aircraft built in a hangar with a builder.

This design fixes what each mockup shows and the rules its numbers come from,
so that the pages agree with each other and with the game.

What the game gives us:
- **The cell.** 2.833 m flat to flat and 1 m tall on every body. Its plan
  area is (sqrt 3 / 2) x 2.833^2 = 6.95 m^2, so a full cell is 6.95 m^3.
- **Gravity.** The game's 1 g is 25 m/s^2 (`SURFACE_GRAVITY_MPS2_PER_G`), and
  craft feel it.
- **Densities.** Sea water is 1025 kg/m^3 and air 1.225 kg/m^3
  (`pbd_core::vehicle`).
- **Hulls.** A hull floats by its cells (`hull::float`), and a buoyancy cell
  may be at most a third of the beam (`HullSpec::validate`).
- **Foils.** Every lifting surface is one foil model: wings, rotors, sails
  and keels (`openspec/specs/player/vehicles`).
- **Walking on a deck.** The walker stands on a craft's deck in the craft's
  frame, through a turn and under way (`sail-the-cog` 3.1, 3.2, built).
- **Building pieces.** The town's cut puts walls on cell edges and floors in
  cells, and a storey is three layers (`player-building`, `tenebris-towns`).

## Decisions

### 1. Three pages, three ids

| Id | Page | Title | Answers |
| --- | --- | --- | --- |
| M22 | `docs/mockups/construction.html` | Cranes and Printers | M3's note: advanced fabricators, cranes, printers for buildings |
| M23 | `docs/mockups/drydock.html` | Drydock and Hex Ship Builder | drydocks; ocean ships of hex blocks, walked while they sail |
| M24 | `docs/mockups/hangar.html` | Hangar and Chibi Aircraft | chibi planes, helicopters, VTOLs; a hangar; a builder like M4's |

Each page follows `docs/mockups/ART-DIRECTION.md`:
- **The game's own art first**, copied byte-identical into
  `docs/mockups/<page>/game/` with a README that names each source.
- **New art from the balatro-pixel-art kit**, made by `tools/art/<page>_art.py`.
- **Nearest sampling** everywhere.
- **The ground** is the game's hex columns.
- **The HUD** where one is shown: the debug line and the hotbar.
- **The tracker link** sits under the title.
- **Lit at night** (CLAUDE.md): every lamp lights what is near it wherever
  the camera is, night is dark between pools, and the moon is dim. Day, dusk
  and night buttons, with night the default.

### 2. M22: the fabricator ladder past M3

The owner, on the first version of the page (2026-11-12): "you should have
medeival cranes/scaffolds for building older style houses too, those metal
cranes are for building new homes, and 3d printer is kind of for smaller
homes and general assembly of like planes and parts and stuff."

So the yard builds three ways, one per era of building:

| Way | Machine | Builds | Load |
| --- | --- | --- | --- |
| Old | Timber scaffold and a treadwheel crane: a wooden jib, a rope and a wheel walked by a worker or the player | Old-style houses, the towns' own kits: stone and timber walls raised piece by piece from the scaffold's planks | About 1 t, close in (rated 6 t m, 1.5 t hook) |
| New | Steel tower crane | New homes: a larger modern house set in panels | 120 t m, 8 t hook |
| Printed | Hex printer | Small homes printed a layer a pass; and parts: a printer bed that prints aircraft and vehicle parts (a wing, a propeller, a fuselage section) for the assembly bay and the hangar | Its gantry's span |

The scaffold is pieces on the cut too: poles at cell corners, planks on
layer lines, ladders between, so a player stands on it to set the next
course, and it is taken down piece by piece when the house is done.

The ladder, M3's fabricator upward:

| Tier | Machine | Makes | Needs |
| --- | --- | --- | --- |
| 4 | Assembly bay | Large items, delivered as a crated object in the world, not a pack stack: a mast, a wing pair, an engine, a wall panel, a hull section | Fabricator parts; power from M20's grid |
| 5 | Hex printer | A building, one 1 m layer per pass, printed into the plot's cells | A blueprint (M6), printstone fed by hopper |
| 5 | Tower crane | Lifts crated items into place | A footing of four stone cells |
| 5 | Gantry crane | Lifts along rails, over a bay or a drydock | Rails on cell edges |

- **The printer prints the town's pieces.** These are floors in cells, walls
  on cell edges, and solid cells for footings, because the town's cut is what
  a building is (`player-building`). A layer is 1 m, and the head traces that
  layer's wall lines. One storey is three passes. Each finished layer is one
  world edit through the durable path, with the printer named as its author
  (CLAUDE.md, "The player is not the only author of change"). A print that
  stops part-way leaves the layers it finished: they are real and saved.
- **The crane's load chart is a moment.** A tower crane lifts at most
  `M / r` at radius `r`, with `M` its rated moment, never more than its hook
  limit. The page's crane is rated 120 t m with an 8 t hook limit, so it lifts
  8 t out to 15 m and 3 t at its 40 m tip. A load past the chart is refused
  with the number. The cab is a seat: slew, trolley and hoist are the three
  controls, and mouse look stays raw.
- **Crated items** are records with a stable ID, a mass and a footprint in
  cells. They take the same durable path as a ship. A crate set down snaps to
  the cut, and a crate lifted into a printed building's frame becomes its
  piece.

The page:
1. **The yard** in 3D, three building sites side by side:
   - **old**: a stone-and-timber house of the towns' kit going up inside a
     timber scaffold, with a treadwheel crane lifting a beam;
   - **new**: a larger modern home set in panels under the steel tower
     crane, whose slew, trolley and hoist controls move the hook and whose
     load chart refuses an overload;
   - **printed**: the hex printer printing a small home, a slider running it
     from bare plot to roof, and a parts printer bed beside it printing a
     wing and a propeller for the assembly bay.
   Also the assembly bay, stacked crates and a site office.
2. **The assembly bay's queue**: large recipes with mass, footprint, time and
   inputs (icons from M3 where they exist).
3. **The printer's pass plan**: one layer drawn in plan with the head's path.
4. **The ladder table** above, and the save rules.

### 3. M23: ocean ships are hex cells in their own frame

- **The cell is the world's cell**: 2.833 m across, 1 m a layer (the owner:
  "made of hex blocks"). A ship's blocks are cells. Its rails, masts, helm,
  ladders and lanterns are the town's pieces, placed on cell edges and in
  cells as a house's are, so walking a ship is walking a building.
- **A ship's grid is flat and its own.** A ship is a body that moves, not a
  patch of the planet. Its cells are keyed `(q, r, layer)` in the ship's
  frame on a flat axial grid, with the bow along `+q`. The no-flat-grid rule
  (CLAUDE.md) is about faking a sphere, and a ship is not one. From the keel
  laid in the drydock onward the ship is in its own frame, so floating it out
  converts nothing.
- **It floats by sub-cells.** `hull::float` wants a buoyancy cell at most a
  third of the beam. Each hex cell is therefore floated as seven sub-cells
  (its centre and six around it at half the circumradius), each about 1.07 m
  across and 0.5 m tall. That meets the rule for any ship two cells (5.67 m)
  or more in the beam. **A hex ship is at least two cells in the beam.**
  Smaller craft stay lofted: the Tern and the Loon.
- **Which cells keep the sea out.** Hull, keel, ballast and bulkhead cells
  are solid or sealed. A hold or cabin cell is buoyant when it is enclosed: no
  open side below the waterline, and the cell above it decked. An open cell
  below the waterline floods. Its compartment fills by the bilge model the
  cog already uses (`BilgeSpec`).
- **Numbers from the cells**, worked out live by the builder:
  - **Mass**: the sum of each block's mass.
  - **Displacement and draft**: the waterline is found by bisection where
    the weight of the submerged volume equals the mass. A full submerged cell
    displaces 6.95 m^3, or 7.12 t of sea.
  - **Freeboard**: from the waterline to the lowest open deck edge.
  - **Stability**: `GM = KB + BM - KG`, where `BM` is the waterplane's
    second moment about the centreline over the displaced volume. Above
    0.5 m reads "stiff", 0 to 0.5 m "tender", and below 0 "capsizes".
  - **Sail area**: 2.83 m^2 per sail cell. A sail cell is above the main
    deck and joins a mast through other sail cells on its layer, so a yard
    can span the ship (the mockup's D4). Counting only the cells beside the
    mast, the sloop carries 57 m^2 and makes 2.4 m/s on a reach; counting
    along the yard, 147 m^2 and 6.0 m/s.
  - **Hull speed**: `sqrt(g L / 2 pi)` with the game's g of 25 m/s^2, which
    is 2.0 sqrt(L) m/s for a waterline of L metres.
  - **Speed on a reach**: hull speed x min(1, SA/D / 18), where SA/D is the
    sail area over the displaced volume to the 2/3. That is the
    sail-area-to-displacement ratio sailors use.
  - **Hold and berths**: counted from the hold and cabin cells.
- **Checks**, each with its reason:
  - a helm, at the stern on the main deck;
  - a rudder below the waterline, aft;
  - each mast stepped on a keel cell;
  - it floats with freeboard of at least 1 m;
  - GM above 0;
  - every cell joined to the rest;
  - the beam at least two cells;
  - headroom: a walkable floor has two clear layers above it, or a hatch and
    ladder;
  - **a walker can get from the gangway to the helm.** A flood fill over
    walkable floors, steps of one layer, and ladders.
- **The drydock** is world cells: a basin cut into the shore below sea level.
  - Its walls step down in altars, as a stone dock's do.
  - Its floor has keel blocks, and a caisson gate closes it to the sea.
  - A pump house drains it, and a gantry crane runs on rails along both
    sides.
  - States: **flooded, draining, dry, flooding, gate open**. A ship built
    dry floats as the dock floods and is warped out through the gate.
  - The dock's size caps the ship. The page's dock takes a ship 10 cells long
    and 5 rows wide (28 x 13.1 m), 7 layers deep from keel to waterline.
- **Odd rows (the mockup's D2).** A ship's grid keeps the world's half-cell
  offset between rows, so a hull is the same to port and starboard only
  with an odd number of rows. The presets have three (the sloop, 8.2 m) and
  five (the three-master, 13.1 m). The check still allows two rows, the
  least that floats by the sub-cell rule.
- **Block masses are the mockup's own** (D5), chosen so the presets float
  and stand: the sloop draws 0.45 m, the trader 1.22 m and the three-master
  1.39 m, with GM 5.5, 5.2 and 2.4 m. Hex ships float high and stiff. Real
  numbers come with the build.
- **Saves.** A ship is a stored record. It holds:
  - its stable ID and its cells with their blocks, keyed in its frame;
  - its pieces and the block set's version;
  - its pose in a named frame, its hold, and its flooding.
  Placing or breaking a ship's block is an edit in the ship's frame through
  the durable path, with its author named. A retuned block keeps its old
  numbers for ships already built, or migrates them forward on open. A
  player's ship never changes shape on its own.

The page:
1. **The drydock** in 3D, with a ship on its keel blocks under the cranes.
   - A water slider runs the five states. The ship lifts off its blocks as
     the water reaches its draft, then the gate swings and the ship floats
     out.
   - The game's Tern and Loon are moored at a jetty beside it for scale.
   - At night: floodlights, lamp posts along the copings, welding flashes
     on the hull, the pump house windows and the ship's own lanterns.
2. **The builder**: a hex grid per layer.
   - Layer tabs run from the keel up to the castle, and a side profile draws
     every layer with the solved waterline.
   - A palette, presets, live stats and the checks.
   - "Float it out" puts the design in the dock.
3. **Walk the deck**: a first-person view aboard the ship as it sails a
   slow circle. The walker stays on the deck while the horizon turns.
4. **How the numbers follow**, the blocks, a progression from a two-cell
   sloop to a three-masted ship, the save rules, and the questions.

Oars and the gangway (the owner, 2026-11-13: "why do these ships have so
many planks? whats that all about? also planks should have a toggle to
extend or not"). A bench station rows one oar a side, shipped along the rail
unless she is rowing; a gangway cell runs out one plank, stood up against the
rail unless toggled out (the dock's button, or G aboard), and it comes in
when she gets under way. The sailing, rowing and walking rebuild of the same
day is `steer-and-sail` design section 9.

### 4. M24: chibi aircraft, built in a hangar

- **Chibi**: these are the owner's reference pictures read as proportions.
  - The canopy is about a third of the body.
  - The fuselage is short and fat, the wings stubby and thick, and the wheels
    big.
  - The rotors are fat-bladed, and the colours are bright.
  - Made of boxes and prisms with pixel textures, never spheres or capsules
    (ART-DIRECTION). An octagonal prism is the round thing.
  - Liveries are the player's: base colour, trim, a shark mouth, a nose
    number and a roundel of the player's own. There is no real air force's
    insignia.
- **A hangar is required.** The builder opens at the hangar's workbench, and
  an aircraft is kept in a hangar bay. A built aircraft rolls out of the
  doors to the apron, the runway or the helipad. A bay's door width caps the
  span.
- **The builder is M4's**: a top-view grid of 1 m cells with the nose to the
  right. The owner, seeing it (2026-11-12), first asked for parts made on
  3x3 tables and assembled on a smaller plane table ("the tail part is kind
  of a different shape, but we can probably compress that into another 3x3
  piece"), then: "naw actually this grid thing is AWESOME!". The 1 m grid
  stays. Its parts come from the hex printer (decision 2).
  - Mirror painting is on by default.
  - Parts include: cockpit, fuselage, nose prop engine, jet, wing, tailplane,
    fin, main rotor mast, tail rotor, tilt nacelle, landing gear, float, fuel
    tank, cargo and gun-free utility pods.
  - A live 3D preview of the chibi built from the grid sits beside it, with
    the livery.
  - **The grid shows the paint** (the owner, 2026-11-12: "would be nice for
    the grid pieces to actually get colors too"). Each piece on the grid is
    drawn in its colour: the livery's base, or its trim where the livery puts
    trim. A paint brush colours single pieces from the same swatches,
    overriding the livery there, and the preview follows. The painted icons
    are palette swaps made by the art script, so every colour stays in the
    kit's palette. A piece's colour is saved with the aircraft's parts grid.
- **Numbers from the parts**, at the game's g:
  - **Wing area**: 1 m^2 per wing cell.
  - **Stall speed**: `sqrt(2 m g / (rho S CLmax))`, with CLmax 1.4.
  - **Hover margin**: rotor thrust over weight. Thrust is from momentum
    theory, `(2 rho A)^(1/3) P^(2/3)` x 0.8, where A is the disc area. Above
    1.1 it can hover.
  - **Top speed**: `(2 P eta / (rho Cd A_front))^(1/3)`.
  - **Balance**: the centre of mass must be ahead of the wing's centre of
    lift, by 0 to 1.5 m.
  - **Range**: fuel over burn at cruise.
- **Checks a pilot would feel**:
  - a single main rotor needs a tail rotor at least 3 m behind its mast;
  - a plane needs wings that stall under 45 m/s to take off from the page's
    runway. A VTOL that stalls above it still passes, with a note that it
    takes off vertically (Puffin stalls at 52 m/s);
  - a VTOL's nacelles must sit in mirror pairs;
  - wheels or floats to stand on;
  - a cockpit with a clear view forward.
- **The foil model flies them.** Each wing cell is a foil segment and each
  rotor a disc of foils, as the Kestrel's are. A chibi aircraft flies by the
  same rules as the Kestrel, which stands in the hangar as a scale reference.
- **Saves**: an aircraft is a stored record like a ship, with its parts
  grid (each part with its paint), livery, pose, fuel and damage.

The page:
1. **The airfield** in 3D: the hangar with its doors open, the presets parked
   inside and on the apron, the runway, the helipad, a windsock and the
   Kestrel.
   - At night: runway edge lights, threshold lights, helipad lights, a
     beacon flashing white and green, the warm hangar interior and nav
     lights on every craft.
   - Nothing turns on its own (the owner: "dont auto spin anything lol"):
     parked rotors and props stand still, and the views turn only when
     dragged.
2. **The builder** with presets:
   - **Sharky**, a prop fighter after the owner's first reference, with a
     shark mouth and a nose number;
   - **Bumble**, a utility helicopter after the second;
   - **Puffin**, a tiltrotor VTOL, a chibi cousin of the Kestrel;
   - **Gull**, a floatplane;
   - **Dart**, a little jet.
   "Roll out" puts the design on the apron.
3. **How the numbers follow**, the parts, the hangar's rules, the save rules,
   and the questions.

### 5. Questions are asked with pictures, or taken as recommended

By the owner's rule, a question goes to the survey only with screenshots
beside it. Each page lists its decisions with a recommendation. The ones
judged by eye go to the survey with the page's screenshots:
- **The chibi proportions** (M24).
- **How blocky a hex hull reads** (M23).
Everything else is "recommendation taken (ask only with screenshots)".

Asked on 2026-11-12 as **A1** (chibi proportions) and **A2** (whole-cell hulls)
in the survey (https://claude.ai/artifact/HvNgkEFwnJkadM3Y3ELqi9), each with
the mockups' screenshots. The rest of decisions 2 to 4, and the decisions
each page lists (C1 to C8, D1 to D6 and H1 to H6 on the pages), are
recommendations taken (ask only with screenshots), recorded under the
survey's Already decided.

The mockups' links:
- M22 Cranes and Printers: https://claude.ai/artifact/5sn7jHG2And3p5G18tyngJ
- M23 Drydock and Hex Ship Builder: https://claude.ai/artifact/YC3SViwisspS7kfu4BhMkE
- M24 Hangar and Chibi Aircraft: https://claude.ai/artifact/Jcb3oo89Vb8puHfaBUBWAm

### 6. Building the ships (the owner, 2026-12-02)

The owner, 2026-12-02: "lets get working on mass transit, starting with
shipyard, then moving to airships". That is the request to build group 5
(ships), then group 6 (aircraft). M23 is not marked approved on the
tracker. The owner's survey answer A2 ("ocean ships of whole cells, as
drawn") and this request are what the build goes on. The tracker's approval
stays the owner's to tick; `mockup-work.md` records the build as started on
this request.

The build order, each step proved by tests before the next:

1. **The core model** (`pbd_core::vehicle::hex_ship`), a port of the M23
   page's builder, which is the reference:
   - the block set as validated data, `assets/config/ships.ron`, with the
     code's defaults written out and a test holding the two together. Its
     masses, kinds and powers are the page's (D5): the presets float where
     the page says;
   - a design is a map of `(q, r, layer)` in axial cells to a block id, the
     bow along `+q`. The page's offset rows convert by its own `axial()`;
   - **hydrostatics** as the page solves them: mass and KG; the
     compartments of hold, cabin, hatch, mast and machinery cells and the
     height each opens to the sea at; the waterline by bisection, flooding
     every compartment whose opening it covers and solving again; draft, KB,
     the waterplane's second moment (each cell's own hexagon moment added),
     BM and GM; length, beam, sheer and freeboard; the main deck, the sail
     cells hung from a mast, sail area, hull speed and speed on a reach; hold
     and berths; the power, wetted area, resistance, top speed and range of
     `steer-and-sail` decision 4;
   - **the walk**: the page's flood fill from the gangway over floors with
     headroom, steps of one layer and ladders;
   - **the checks**, each a typed result carrying its numbers, never text.
     The builder's panel turns them into locale keys when it is built (CLAUDE.md,
     "No text in code");
   - **the float** for the dynamic ship: each hex cell is seven sub-columns
     (its centre and six at half the circumradius), each split into two
     half-layer samples, so a sample is about 1.07 m across and 0.5 m tall.
     Fourteen samples of 0.496 m^3 make the cell's 6.95 m^3 exactly. The hex
     ship has its own `float` beside the lofted hulls' (`hull::float` assumes
     cubes), with the same buoyancy and heave damping.
   Proof: the page's numbers for every preset (draft, GM, sail area), a check
   test each with its failing case, and a dropped ship settling on calm sea
   within 0.1 m of its solved draft.
2. **The record**: a ship as a stored record (stable id, cells, block-set
   version, pose in a named frame, hold, flooding), and an edit to its cells
   through the durable path with its author.
3. **The drydock** (5.3) and **walking the decks** (5.4) in the app, the
   cells meshed by code as player-built craft are (CLAUDE.md, "Models are
   baked": player-built ships are the exception).
4. **The builder panel** at the drydock, with its text from the locale file.

Steps 3 and 4 are looked at on the desktop: a cloud session proves them by
app tests and leaves the playtest open (CLAUDE.md, "Cloud sessions implement
and unit test").

### 7. Where ships and airships are built (the owner, 2026-12-02)

The owner, 2026-12-02: "airships require a hangar to build them, shipyards
are required for building ships, and must be built next to the ocean (or on
that elevation next to ocean".

- **A ship is built only in a shipyard.** The drydock is the shipyard
  (decision 8: a fixed blueprint): the builder opens at its office, and a hex
  ship is laid down only on its keel blocks. No ship is built on open ground or in the pack.
- **A shipyard stands beside the ocean, at the ocean's height.** Its site is
  allowed when both hold:
  - **next to the ocean**: a cell of sea within `sea_reach_cells` (1: a
    neighbour) of its footprint's seaward edge. Sea is water the game
    classes as `Shallows`, `Shelf` or `Deep` (`fauna::water_class`); a river
    or a lake is not the ocean, and does not count;
  - **at that elevation**: its footprint's ground is no lower than the sea
    and at most `shore_layers` (2) above it. A yard on a cliff top over the
    sea is refused: a ship built there could not be floated out.
  The refusal names which one failed ("Needs the ocean beside it", "Too high
  above the sea", or "Needs dry ground" for a footprint under the sea), from
  the locale file.
- **An airship, like every aircraft, is built only in a hangar** (decision 4:
  the builder opens at the hangar's workbench and a bay's door caps the
  size). An airship's length and its gas envelope's height are what its bay
  must clear, so a hangar is built big enough for the airship it is to hold.
  A hangar has no rule about where it stands, beyond the building planner's.

These are recorded as the owner's rules. The numbers (`sea_reach_cells` 1,
`shore_layers` 2) are recommendations taken (ask only with screenshots), and
live in `ships.ron` beside the dock's size.

### 8. The construction kit: fixed blueprints, set out from the aerial view (the owner, 2026-12-02)

The owner, 2026-12-02, on the shipyard and the hangar: "so we should focus on
the contruction kit for those, allow a player to go into "drone" mode and plot
a location for these buildings blue prints. the exact blueprint must be used
for these structures".

So the shipyard and the hangar are built the way the building planner builds
a house (`building-planner` decisions 5 and 6: a site set out as a ghost and
built piece by piece with the mallet and the pack's goods), with two
differences: the blueprint is fixed, and it is set out from the aerial view.

- **Fixed blueprints.** A yard is one of a short list of blueprints shipped in
  data, each used exactly as drawn:
  - **Shipyard**: the drydock of design 3, a basin 10 cells by 5 rows cut 7
    layers below the sea, its stepped stone walls, the caisson gate on its
    seaward side, keel blocks on its floor, the gantry crane's rails along
    both copings, the pump house and the yard office where the ship builder
    opens;
  - **Hangar**: decision 4's hangar, a bay with its doors, the workbench where
    the aircraft builder opens, and its apron;
  - **Airship hangar**: a taller, longer bay whose doors clear an airship's
    envelope (decision 7), with its mooring mast outside.
  The planner opens a fixed blueprint to look at, never to edit: no tool, no
  size, no kit, and no "save as my blueprint". A site set out from one cannot
  be changed mid-build (`building-planner` decision 7 does not apply); it can
  only be finished or taken down whole. What a yard does (the ship builder at
  its office, the aircraft builder at its workbench, the dock's gate and pump)
  works only once every piece of its blueprint is built, so a yard is always
  exactly the drawn yard.
- **Pieces past a house's.** A yard's blueprint needs pieces the planner does
  not have yet: the basin (cells dug out, as `dig` digs them, each one a
  piece struck with the pick in the yard's order), dressed stone dock walls,
  the caisson gate, keel blocks, crane rails and the gantry, the hangar's big
  doors, the workbench and the office's builder desk. Each is a baked model
  or a planner piece (CLAUDE.md, "Models are baked": the gate, the gantry and
  the doors are models; walls, floors and dug cells are the planner's and the
  terrain's own), with its goods in `building_costs.ron`.
- **Aerial view** (the owner, 2026-12-02: "I'm asking for a camera system to
  not move too far away from the player, but provide an arerial view"). With
  a yard's blueprint chosen in build mode, a key lifts the view into an
  aerial camera tethered to the player:
  - it rises to `aerial_height_m` (recommendation: 30 m) over the player and
    looks down at `aerial_pitch_deg` (recommendation: 55 degrees);
  - it slides at most `aerial_reach_m`, 50 m, from the player and stops
    there: it never wanders off (the owner, 2026-12-02: "50 m is max
    distance"). That is enough to see the whole shipyard (28 x 13 m) with
    room round it;
  - raw mouse look as everywhere; the player's body stays where it stood, so
    to set a yard out further away the player walks there first.
  - The whole blueprint is a ghost on the ground under the view's aim, turned
    a sixth at a time with the wheel, and checked live as it moves:
    `building-planner` decision 5's checks, then the yard's own (decision 7:
    the ocean beside a shipyard, at the sea's height). A refused spot tints
    the ghost and names the first failed rule, as the planner does.
  - For a shipyard, the sea cells within reach of its gate are marked on the
    water, so the player sees where the ocean counts.
  - Place sets the site out (stakes and lime lines, as decision 5 there) and
    drops back to the player's eyes; Esc drops back without setting out.
  - It is a camera, not an item or a creature, and it is never called a
    drone (the owner, 2026-12-02: "I dont want it to be called literal
    drone").
- **Mockup first.** The aerial view is a look and a camera the owner judges by eye,
  so it is shown first as a new tab of M6, the building planner's page
  (CLAUDE.md, "Update the existing artifact"): the aerial view over a coast setting
  out the shipyard, refused on a lake and on a cliff, then the hangar on a
  field, at night with the yard's lamps.

### 9. Building the yards and the hangar's two screens (the owner, 2026-12-02)

The owner, 2026-12-02: "for now implmement the hangar and shipyard
structures,. then implment the UI to interact with the hangar to craft parts
from raw materials, and to assemble the parts into a vehicle". The build, in
the game's own mechanisms:

- **The structures are fixed presets** (decision 8). `blueprints.ron` gains a
  `yards` list: the shipyard, the hangar and the airship hangar, each one
  size of the planner's preset shape (footprint, storeys, kit, roof, doors,
  windows), charted by `chart_plan` and built piece by piece like a house.
  The site carries `yard: Some(kind)` so it is never changed mid-build. A
  shipyard is refused where `yard_site` refuses it (decision 7). This first
  shipyard is the yard's building on the shore; the dug basin, the caisson
  gate and the gantry are pieces the planner does not have yet, and come in
  task 7.3 with their baked models.
- **The hangar bench** is a station like the workbench: a block made by a
  recipe and placed, opened with F, its queue a `station` record. It works
  only standing inside a finished hangar or airship hangar
  (`yard::working`); anywhere else F on it says "Needs a finished hangar".
- **Crafting parts from raw materials** is the bench's recipe list, in the
  generic bench panel every station shares. Each part is a good (stack 1,
  its own 16 px icon): cockpit, fuselage, prop engine, wing, tailplane, fin,
  rotor mast, tail rotor, tilt nacelle, landing gear, float, fuel tank,
  cargo pod, and for airships the gas cell, gondola, engine pod, airship
  fin, ballast tank and mooring cone. Each costs the real materials the M24
  page names (steel, glass, cloth, rubber, control boards, plate), not
  stand-ins: the owner, 2026-12-02, stopped a plan to make them of iron,
  bronze and leather ("Woah hang on. Do not sub"), and asked instead for
  "alloy and advanced smelting stuff" ("Steel is an alloy between iron and
  coal", "Glass comes from sand"). So the parts wait on the smelting
  pipeline, which is mocked up first (M20) and written up as its own change
  (`advanced-smelting`). Airships start with a hot air balloon (the owner:
  "start with hot air baloon first, since it requires just basic hot air"),
  then hydrogen, then helium from underground pockets (`advanced-smelting`
  design 4).
- **Assembling a vehicle** is the bench's second screen, the M24 builder:
  - a top-view grid (13 by 11 cells of 1 m for an aircraft; 18 by 7 cells
    of 2 m for an airship in an airship hangar);
  - the parts carried in the pack as the palette, each with its count;
  - the M24 page's checks and numbers, ported to `pbd_core::vehicle::aircraft`
    and tested against the page as the ships are;
  - **Roll out**, allowed when every check passes and the pack holds every
    part on the grid. It takes the parts and writes the aircraft record in
    one step, so a crash never keeps both or loses both. The record is the
    aircraft's own file in the save, beside the ships'.
- **Not in this step:** drawing the aircraft in the world and flying it
  (task 6.2 with the foil model), the livery, and the shipyard's basin and
  ship builder screen. A rolled-out aircraft is a saved record until then.

### 10. The shipyard is built in three stages (the owner, 2026-12-03)

The owner, 2026-12-03: "ok shipyard now, it will be built in stages. stage 1:
clear out the dig site, stage 2: build the ship yard structure, stage 3:
build scaffolding". The shipyard is a fixed blueprint (decision 8) set out
from the aerial view by the ocean rule (decision 7), and then built in three
stages, each finished before the next can start, the way a well is dug then
lined (`building-planner` design 18, `building::well`):

1. **Clear the dig site.** Every cell of the yard's footprint above its
   floor, and every cell of the basin down to its floor (`basin_layers`
   below the sea), is a dig piece: struck with the pick like any cell
   (`dig`), the cell's own goods to the pack, in the yard's order (top
   layer first, landward first, so the seaward wall of earth holding the
   sea back is dug last and the basin never floods while being dug: the
   caisson gate is built in stage 2 before that wall is opened).
   The stage is done when every dig piece is gone. Water does not enter a
   dug basin through the earth wall; the last seaward cells are dug in
   stage 2, behind the gate.
2. **Build the yard's structure.** The pieces of decision 8, from the
   pack's goods with the mallet, as a house's are built: the stepped stone
   dock walls lining the basin, the floor, the caisson gate (a baked model),
   then the seaward cells behind it opened, the keel blocks on the floor,
   the crane rails along the copings, the pump house and the yard office.
   The stage is done when every structure piece stands.
3. **Build the scaffolding.** Staging along both sides of the basin, from
   the floor to the coping: timber poles, board walks at each layer and a
   ladder bay, the building planner's own scaffold (`building::scaffold`:
   its poles, boards, rope collars and ladder), so the walker reaches every
   layer of a hull laid on the keel blocks. Done when every bay stands.

**Only a yard with all three stages done works** (`yard::working`): the
ship builder opens at the office and a hull is laid on the keel blocks.

- **Saved as the site's stage**, derived from its pieces like a well's
  progress, never a separate flag that could disagree with them: stage 1
  while any dig piece remains, stage 2 while any structure piece is
  missing, stage 3 while any scaffold bay is missing, then done. A site
  from before stages (no shipyard site has been saved yet: yards were never
  set out in a released build) needs no migration.
- **The panel** names the stage and its count, plain and short: "Clear the
  dig site 12/140", "Build the yard 30/64", "Build the scaffolding 4/12",
  from the locale file. A piece of a later stage is refused with "Finish
  clearing first" or "Finish the yard first".
- **Numbers** (recommendations taken, ask only with screenshots):
  `basin_layers` 7 below the sea as decision 3 draws it, the footprint of
  decision 8 (28 by 13 m), and scaffold on both long sides. They live in
  `blueprints.ron`'s shipyard row, never in code.
- **The look** of each stage (the dug pit, the finished dock, the staging)
  is the desktop session's playtest; M6's Aerial view tab and M23 already
  draw the finished yard.

### 11. Making the shipyard good (the owner, 2026-12-03)

The owner, 2026-12-03, on the first cut of decision 10: "Ok fix it. Make
shipyard good". The first cut left the shipyard as rules with stand-in
props and no water. This decision closes what it left rough:

1. **Real models, not stand-ins.** Each yard prop is rebuilt as a model
   with more than one material, shaped to read at a glance and looked at
   close up before it ships (CLAUDE.md, "No obvious primitives", "Every
   model is textured"):
   - `caisson_gate`: a curved timber caisson the width of the dock mouth,
     planked in weathered boards, banded in iron, with a walkway and rail
     along its top, two sluice wheels and the dark tide line painted on;
   - `keel_block`: squared oak courses with tapered wedges on top and the
     grain and end checks painted in;
   - `pump_house`: a stone engine house with a pitched shingle roof, a brick
     chimney, a door and lit windows, and the pump's walking beam showing
     through an opening;
   - `yard_office`: a two-room timber office with a porch, board walls, a
     shingle roof, windows that light at night and a sign board;
   - `gantry_crane` (new): two braced timber-and-iron legs on wheels on the
     rails, a beam across the dock, a trolley and a hook on a rope; its
     trolley and hook are separate nodes so the game moves them by
     transforms, never by rewriting the mesh;
   - `coping_lamp` (new): a lamp post along each coping every few cells,
     its light in the cell light field at night.
   They are baked by the committed script, with a contact sheet rendered in
   a headless browser for review (`docs/screenshots/shipyard-props/`).
2. **The dock holds and lets in the sea.** The gate is a wall to the water
   rule (`liquid`): shut, no water passes it. The pump house's panel works
   the dock through five states: **dry, flooding, flooded, draining, gate
   open**:
   - **Flood** opens the gate's sluices: the sea's water enters by the
     water rule's own flow, from the gate's cells, until the basin is level
     with the sea (flooded);
   - **Open gate** is allowed only when flooded (the level is the sea's);
     the gate swings and the basin is open water a ship floats out by;
   - **Shut gate** closes it again (the basin stays flooded);
   - **Drain** runs the pump: it takes `pump_cells_per_s` water cells out of
     the basin a second (recommendation: 4), deepest last, each one an edit
     through the durable path authored by the yard, until it is dry.
   The state is derived from the water in the basin and the gate's record
   (open or shut), not a flag that could disagree with the cells. Only a
   finished yard (decision 10) has a working gate and pump.
3. **The gantry crane** is a stage 2 piece placed after its rails, built
   from the pack like the rest; in the finished yard it runs along the
   rails, and its trolley across, when the player uses its lever (a later
   task lifts ship blocks with it; here it moves).
4. **The aerial view** for setting the yard out (decision 8, task 7.4),
   built now: tethered within 50 m and 30 m up, the live ghost and its
   checks, the sea cells that count marked, Place and Esc.
5. **The F strike** on yard pieces gets its own app test, not only the
   helpers it calls.
6. **The tree is left clean**: the clippy hits in `pbd-app`, the stale fish
   bake test and the origin guard on `townsfolk.rs`, which were failing
   before this branch, are fixed on it, so the PR merges green.

10.1 notes (the bake, 2026-12-03). The six props are baked by
`tools/art/shipyard_props.py` into `assets/models/props/shipyard_props.glb`
and `shipyard_props.ron`, their own textures (`caisson_wet`,
`caisson_tide`, `oak_end`, `yard_window`/`_glow`, `lantern_glass`/`_glow`,
`yard_sign`) drawn by `tools/art/shipyard_art.py`. Each prop is a root node
named by its id with one mesh node per material under it, every prop's
first mesh named by the id; the crane's `gantry_trolley` and `gantry_hook`
are child nodes of `gantry_crane`, with a one-metre `gantry_rope` under the
trolley scaled in y to the hook. Windows and lantern glass carry an
emissive map at factor 0, raised at night. The table's rows are per mesh
(`part`, `node`, `texture`, `glow`), as `smelting_props.ron` is; the app
still draws the one-mesh stand-ins of `wall_props.glb` until its loader
reads this file. Contact sheets: `docs/screenshots/shipyard-props/`.

Numbers (recommendations taken, ask only with screenshots):
`pump_cells_per_s` 4, a coping lamp every 4 cells, the gantry's speed 1.5
m/s along and 1 m/s across, in `blueprints.ron`'s shipyard row.

### 12. Ships built, afloat, and safe on the shore (the owner, 2026-12-03)

The owner, 2026-12-03: "make sure you can build ships, the ships actual
float on water and don't flip when they hit the shore". Three things, each
proved by tests in the cloud and played on the desktop:

1. **Building a ship.** The ship builder (task 5.6) opens at the finished
   yard's office: the M23 builder's grid of hex cells by layer, the block
   palette from the pack, the core's checks (`hex_ship::checks`, the page's
   numbers), and **Lay down**, allowed when every check passes and the pack
   holds every block. Laying down takes the blocks and writes the ship's
   record (task 5.5a's `ShipFile`, through the durable path, task 5.5b) in
   one step, the ship sitting on the dry dock's keel blocks. Flooding the
   dock (decision 11) floats it; opening the gate lets it out.
2. **Afloat in the world.** A laid-down ship is an entity in the world, its
   cells meshed by code as player-built craft are, lit as the terrain is,
   its pose a body-relative `f64` in its record and a local `f32` under the
   floating origin. Each physics step it floats by `hex_ship::float` (the
   fourteen samples a cell) against the water under each sample: the sea,
   the flooded dock, a river or a lake, wherever the game's water is, and
   rests on the keel blocks when the dock is dry. It is walked and steered
   by the cog's paths (5.4, `steer-and-sail`).
3. **It does not flip on the shore.** When a sample is below the ground
   under it (the terrain column, or a solid cell), it is pushed out along
   the planet's up at that sample, never along a slope's normal, with a
   stiff spring and heavy damping, and the hull's speed into the ground is
   taken away with friction. The push acts at the sample, so a grounded
   ship heels only as its own hull shape and weight allow, and buoyancy and
   its GM right it as the tide or a tow lifts it. Two guards hold it:
   - the contact push is capped so it can never add more than the ship's
     weight of lift at one sample;
   - the angular speed from contacts is damped hard, so a ship driven onto
     a beach stops, settles on its keel or bilge and stays upright.
   A ship that the builder's checks passed (GM positive) never ends upside
   down from running aground. One that is overturned (its GM negative after
   flooding, decision 3) can still capsize: that is the sea, not the shore.

4. **The same shore physics for every boat** (the owner, 2026-12-03:
   "Make sure the physics fixes rafts and tubes too"). The raft, the tube
   and every made boat that floats by `vehicle::hull::float` take the same
   ground contact: one shared contact step in core, used by the hex ship
   and the hull float alike (CLAUDE.md, "one authoritative implementation"),
   with the same caps and damping, so a raft or a tube driven or drifted
   onto a beach or a rock stops and stays upright too.

Proof in the cloud:
- the raft and the tube, pushed at their top speed onto a beach and onto a
  ledge, stop, never heel past the limit, and are upright once floated off
  (core tests through the shared contact step);
- a laid-down ship's record round-trips through a reload, and lay-down
  takes exactly the blocks (app test);
- a preset dropped in calm water settles at its solved draft, upright
  (already: `a_dropped_ship_settles_at_its_solved_draft`), and the same in
  a flooded dock (app or core test);
- **a ship driven at its top speed onto a sloping beach, and onto a rock
  ledge, stops within a few metres, never rolls or pitches past
  `grounding_max_heel_deg` (recommendation 25 degrees), and is upright
  within 2 degrees once floated off** (core test of the float and contact
  step together);
- a ship on dry keel blocks rests level and does not creep.

The feel, the look and steering it out of the dock are the desktop
session's playtest.

### 13. The hangar and the airship hangar built in the game (the owner, 2026-12-03)

The owner, on M6 version 7's Yards tab (2026-12-03, relayed by the
coordinator): "Looks good. Build it in game". The tab
(`docs/mockups/building/yards.js`, its hangar and airship hangar section)
is the reference: what each is, its stages and their order, and its piece
counts. Recommendations taken throughout (ask only with screenshots); how
they look and play is the desktop session's playtest.

1. **Blueprints.** Two more rows in `blueprints.ron`'s `yards`, as task 8.1
   asks, the sizes the mockup draws: the **hangar**, a bay of 6 cells by
   4 rows (about 17 by 10 m), walls 6 m, the barrel roof rising 3.2 m over
   them, an apron 6 cells by 2 rows before its doors; the **airship
   hangar**, taller and longer, 12 cells by 5 rows (about 34 by 12 m),
   walls 13 m, the roof rising 7 m, an apron 12 by 2 and a walk two cells
   wide out to its mooring mast 8 rows from the doors. A row names its
   kind; the shipyard's own numbers (basin, pump, gantry) default and are
   checked only on a shipyard, a hangar's (`hangar: (...)`) only on a
   hangar, so the shipyard's row reads as it did.
2. **Set-out.** From the aerial view (design 8), on dry land: no ocean rule
   (design 7), only the planner's own checks: every cell of the footprint
   (bay and apron, and the mast's walk) is land with no water on it, and
   its ground within one layer of the doors' cell's; the floor is laid at
   the doors' cell's ground. Refused with "Needs dry ground" or "Too
   uneven". The site keeps its plan (`hangar: Some(HangarPlan)` beside
   `shipyard`, read as none from an older site, written only when set).
3. **Pieces and stages.** `Shape::Yard` pieces, with `Part` variants
   appended (append-only; a part's id is saved): `hangar-floor`,
   `hangar-wall`, `hangar-header`, `roof-rib`, `roof-sheet`, `gable`,
   `hangar-door`, `hangar-bench`, `mooring-mast`, `hangar-lamp`. Five
   stages, appended to `yard::Stage` before `Done`, in the mockup's order:
   - **Floor and apron**: a flag a cell, the bay's and the apron's cells,
     nearest the doors first;
   - **Walls**: a bay of wall a cell, stone base, boarded wall and timber
     post, down the left side, across the back, up the right; then the
     doors' header;
   - **Roof**: the iron ribs back to front, the iron sheets between them,
     both sides of the barrel, then the two boarded gables; the ribs one
     every 2.4 m of the bay's depth or so (at least three), a rib's and a
     sheet's index carried in its piece's layer over the walls' top;
   - **Doors and bench** (and the mooring mast): six sliding door leaves,
     the workbench at the back, the mast at the walk's end;
   - **Lamps**: two either side of the doors, one on the apron, two inside
     at the back (and one by the mast).
   Each stage is built only once the one before is done (`yard::may_build`,
   as the shipyard's). Counts on the shipped rows: the hangar 36 floor, 15
   walls, 15 roof, 7 doors and bench, 5 lamps; the airship hangar 92 floor
   (bay, apron and the walk), 23 walls, 18 roof, 8, 6.
4. **Costs** in `building_costs.ron`, from goods the game already makes:
   floor stone; a wall bay stone, planks and logs; the header logs and iron
   fittings; a rib steel plate (iron ingots would be rung 1's; steel is the
   balloons' and boats' rung, `advanced-smelting`) and iron fittings; a
   sheet steel plate; a gable planks; a door leaf planks, iron fittings and
   rope; the bench planks and iron fittings; the mast steel bars, steel
   plate and stone; a lamp glass and iron fittings.
5. **The panel.** Each stage's line and count from the locale file
   (`hangar.stage.*`), as the shipyard's; "Hangar finished" when done.
6. **Working.** `yard::working` turns true when every piece is built, the
   shipyard's rule; the hangar bench (8.4) only needs that, later.
7. **Models.** The door leaf, the workbench and the mooring mast are baked
   (`tools/art/hangar_props.py`, like `shipyard_props.py`, into
   `assets/models/props/hangar_props.glb` and its table, with a contact
   sheet in `docs/screenshots/hangar-props/`); the lamps are the shipyard's
   baked coping lamp. Walls, floor and roof are the planner's own pieces,
   generated by the cut (`cut_yard`): stone, boards, timber posts, an iron
   barrel roof of ribs and sheets, boarded gables. All are lit as the
   terrain is, and the lamps light the cell light field at night.

Proof in the cloud: core tests that each preset charts and passes the
planner's checks, the stage order and each stage's refusal, and the piece
counts above; app tests that F builds a piece and a later stage's piece is
refused with its reason.

**As built (2026-12-03).** `building::hangar` holds the spec, the layout,
the set-out rule, the pieces and the cut; the counts above are what the
shipped rows chart. Where the build differs from the plan, or settles
what the plan left open:
- A hangar's walls and barrel roof are straight lines across the hex
  rows, and a piece knows only its cells, so the per-plot cut cannot
  draw them. `hangar::structure` cuts them from the site's laid plan in
  the bay's own frame (`BayFrame`, from the laid cells' middles: `x` along
  the front row, `z` from the back row to the front). The app draws them
  and stands the walker on them as it does the sites' scaffolding
  (`construction::hangar_cuts`, in `builds::sync`). The per-plot cut
  draws nothing for a hangar's parts.
- A roof rib's, a sheet's, a door leaf's and a lamp's index in the bay is
  carried in its piece's layer over the floor. That keeps every piece's id
  its own. Aiming at such a piece looks that many metres up, which suits
  the ribs and is a little high for a door leaf or a lamp (the desktop
  session's playtest, 13.6).
- Both hangars' doors are baked leaves: `hangar_door` (2.75 by 5.15 m) and
  the airship hangar's own `airship_door` (5.6 by 12.15 m). The lamps are
  a hangar lamp of their own, baked from the coping lamp's shape, so a
  plot's props keep the field's bake lanes. Contact sheets are in
  `docs/screenshots/hangar-props/` (software rendered).
- The Blueprint slot offers every yard, so the hangars are set out from
  the aerial view as the shipyard is; a refused hangar shows its reason
  and no ghost.

### 14. A ship's blocks change in a shipyard; out of one it is only broken, ten times harder (the owner, 2026-12-03)

The owner, 2026-12-03, in order (relayed by the coordinator):
1. "ship blocks cannot be changed once its laid. A ship can be broken, but
   it takes much longer to do than a regular wooden block";
2. told that "laid" meant pressing Lay down: "then what I said was false";
3. "yes you can modify blocks on the ship ANYTIME it is in DOCK";
4. "right, and blocks on ships should be aboutg 10x stronger , which means
   an axe would take 10x more effort to break it than wood planks";
5. "thisis only outside of a dock though";
6. "on docks it is normal strength" and "by dock I mean shipyard";
7. on a hull overhanging the quay: "it should not, that would require a
   bigger yard".

So the first rule is withdrawn and the rule is:

1. **In a shipyard, a ship's blocks change freely.** A ship whose middle
   stands over a finished shipyard's basin (the site's laid basin cells:
   `Shipyards`, kept with the keel blocks) is in the shipyard, on the keel blocks or afloat in the flooded dock, gate open
   or shut. There its blocks are placed and broken at normal strength:
   a cell breaks in a wooden block's time with the tool in hand (the wood
   row of `dig.ron`, the row a plank-built block such as a chest is on),
   and a ship block's good in hand is placed into the empty cell the eye
   ray crossed just before the ship. A placement must keep the ship valid:
   the cell is empty, it touches one of the ship's cells (side, above or
   below), and no builder check fails afterwards that passed before (a
   damaged ship can still be mended block by block). A refused placement
   says why ("That cell is taken", "Must touch the ship", or the check's
   own words).
   **A ship fits its yard's basin.** The builder's dock check (10 cells
   by 5 rows by 7 layers of draft, the shipyard preset's basin) was a
   warning on the M23 page; now Lay down refuses a design too big for the
   basin, and a placement that would take a ship past it is refused, both
   "Too big for this yard" (`ship.lay.too-big`). A bigger ship needs a
   bigger yard: a larger shipyard preset is future work, not built here.
2. **Out of a shipyard** (at sea, on a river or a lake) nothing is placed
   ("Change ship blocks in a shipyard"), and a block breaks in
   `breaking.time_factor` times a wooden block's time with the same tool:
   **10** in `ships.ron`, the owner's number. A stone axe takes 0.6 s on a
   wooden block and 6 s on a ship's block at sea. Bare hands break neither.
   A ship brought back into a shipyard changes freely again.
3. **What a break yields.** The block's own good (`ship-<block>`), one, to
   the pack (recommendation taken, ask only with screenshots): what
   lay-down took for that cell comes back. With no room in the pack the
   block stays ("No room in the pack").
4. **The record.** Each change is written at once through the durable path
   lay-down uses (`WorldSave::snapshot_ships`, the pack's line with it),
   and kept in the record's `edits` list: the cell, its block, placed or
   broken, and the author's token (`@p` for the single player,
   `records::Author`), skipped when empty so an older ships file reads and
   writes as it did.
5. **The hull after a change.** The ship is solved again from its cells
   (`hydro::solve`, the builder's compartments rule) and its float rebuilt
   about the same reference point and motion: a hole at or below the
   waterline opens its compartment to the sea, that compartment floods
   and the ship sits deeper; if the cells left cannot hold its weight it
   sinks to the bottom and rests there by the ground contact (decision
   12), its record kept. No slow flooding (kept simple). Its cells are
   drawn again and its deck re-cut for the walker.
6. **The last cell.** Breaking it removes the ship's record and entity;
   the helm, if held, is let go.
7. **The ray.** It meets a ship before the ground behind it, so a click on
   a hull never digs or places the terrain on its far side. A ship block's
   good in the hotbar's held slot places on a click whatever tool is in
   the tool slot; otherwise the tool breaks (recommendation taken, ask
   only with screenshots). A ship is in a shipyard when its centre of
   mass stands over one of a finished shipyard's basin cells. Which cell the
   ray meets, the times, the placement rule and the record's edits are
   core (`hex_ship::breaking`), one rule for a client and a server.

Proof in the cloud: core tests that a ship block takes a wooden block's
time in a shipyard and ten times it out of one for every tool and tier
(and hands refused), the ray's nearest cell and the empty one before it,
placement refused out of a shipyard, on a taken cell, off the ship and on
a failing check, a hole under the waterline flooding its compartment, the
last cell leaving no ship, and the record's edits round-tripping. App tests
that a shipyard's footprint holds a ship on its keel blocks and not one at
sea, that a block is placed in the shipyard, refused at sea and placed
again back in the shipyard, each written at once; that holding an axe on a
ship's block out of a shipyard breaks it at ten times a wooden block's
time and in one at a wooden block's; and that breaking keeps the record
through a reload and the last cell removes the ship.

### 15. The aircraft parts, the hangar bench and the assembly screen (tasks 8.2 to 8.5)

The owner, 2026-12-03 (relayed by the coordinator): "continue with aircraft
stuff". Decision 9's two hangar screens on the finished hangars of
decision 13. Where decisions 4, 9 and 13 leave a point open, or the M24
page has moved on from them, it is settled here; every point is a
recommendation taken (ask only with screenshots) unless quoted.

1. **The page is the reference.** `assets/config/aircraft.ron` is the M24
   page's part table (`MOD` and `AMOD`), its grids (13 by 11 cells of 1 m,
   nose to +x, centre row 5; 18 by 7 cells of 2 m, centre row 3), its five
   plane presets and two airships, and its constants at the game's g
   (25 m/s^2): air 1.225 kg/m^3, `CLMAX` 1.8, 3 m^2 a wing cell, a runway
   stall of 32 m/s, a bay door of 12 m; helium 0.17 and hydrogen 0.09
   kg/m^3, a fill of 0.7, a scale height of 3300 m and the airship shed's
   door of 20 by 16 m. Decision 4's first numbers (CLmax 1.4, 1 m^2 a wing
   cell, 45 m/s) are the page's earlier ones, retuned on it since ("chibi
   planes fly like toys"); the page wins. `pbd_core::vehicle::aircraft`
   ports its `stats` and `checks` (`plane`) and its `airshipStats` and
   `airshipChecks` (`airship`), each check a typed result whose words are
   in the locale file (`aircraft.check.*`), as the ship builder's are. The
   tests hold every preset to the page's numbers (mass, centre of mass,
   stall, hover margin, top speed, range, width; envelope, lift, free lift,
   ceiling for both gases), every preset passing, and a failing case for
   each check.
2. **The bay's door.** The page's 12 m door is the plane check, and its
   20 by 16 m shed door the airship's. The game's hangar opens 6 cells
   (about 17 m) and its leaves stand 5.15 m, wider than the page's door,
   so the page's check is the tighter one and stays (the chibi planes stand
   under 4 m).
3. **The aircraft record.** `aircraft::record`: an `AircraftRecord` with
   its stable id, the part set's version, the kind (plane or airship), its
   grid as `(x, y, part)` cells, the gas for an airship, its livery (base
   and trim colour names from the page's nine paints, a shark mouth, a nose
   number, a roundel; a preset's own livery, else the page's default teal
   and sunny), its frame and pose (body-relative f64, as a ship's), its
   fuel (kg, full when rolled out) and damage (0 to 1), and its owner. The
   world's aircraft are their own file in the save, `aircraft.ron` beside
   the ships', written whole through `WorldSave::snapshot_aircraft` (the
   ships' durable path); a save from before aircraft has none and reads as
   none. A per-piece paint brush (decision 4) is not in this step; the
   record has room for it (`paint`, empty).
4. **The part goods.** Each of the 21 parts is a good, `part-<name>` as
   `aircraft.ron` names it, appended to `goods::GOODS`. Stack **16**, not
   decision 9's 1: Sharky alone is 16 wing cells, and a pack of single
   parts could not carry one plane. Their 16 px icons are reduced from the
   page's own 32 px part icons (`tools/art/hangar_art.py`'s, in the
   livery's base colour) by `tools/art/aircraft_part_icons.py`, which takes
   the most common colour of each 2 by 2 block and redraws the UI icons'
   1 px outline round the result.
5. **What a part costs.** The page's costs, in goods the game makes:
   steel ingot, glass, cloth, planks, copper ingot and bronze ingot as
   named; the page's "alloy plate" is the rolling mill's **steel plate**
   (the owner: "Steel is an alloy between iron and coal"); its "circuit"
   is `advanced-smelting`'s **control board** and its "polymer" that
   change's **rubber**. Those two are brought forward from
   `advanced-smelting` design 3's table, by its recipes and on stations
   already built, so nothing is a stand-in (the owner: "Do not sub"):
   rubber is 1 tar and 1 leather at the tar kiln, a control board is 2
   copper wire and 1 steel plate at the workbench. Each part is one
   recipe at the hangar bench, taking a few seconds of world time as the
   workbench's do.
6. **The hangar bench is the hangar's bench piece.** Decision 13 made the
   bench a piece of the hangar (`Part::HangarBench`, baked), so decision
   9's placed block is not built. The station is a `STATIONS` row,
   `hangar-bench`, with no block; its queue is a station record at the
   bench piece's cell under the layer `station::YARD_BENCH_LAYER`
   (`u16::MAX - 1`, which no ground layer reaches), so the generic bench
   panel, its queue and its saved line are the workbench's. F on the bench
   of a finished hangar or airship hangar opens its parts panel; on one
   not yet finished it says "Finish the hangar first" (`hangar.unfinished`).
7. **The assembly screen** (Screen `Hangar`), opened from the parts
   panel's Assemble plaque and back with its Parts plaque:
   - the plane grid, 13 by 11 buttons, nose to the right; a click lays
     the chosen part, again clears it;
   - the design cycled through empty and the five presets;
   - the palette: the 15 plane parts with the pack's count of each;
   - the checks, failing first, in words from the locale file; the bill's
     shortfall; Roll out with its refusal under it.
   **Roll out** (`aircraft::roll::check`): refused, in this order, when the
   hangar is not finished, a craft already stands on its apron, the design
   fails a check (the first failing one named), or the pack is short of a
   part (the first, with how many). Allowed, it takes the parts and writes
   the record in one step through the durable path; if the write fails the
   parts go back. The record's pose is the apron's middle at the floor's
   ground, nose out of the doors, upright on the planet's up, at rest.
8. **Not in this step.** Drawing the aircraft in the world and flying it
   (task 6.2, the foil model), painting it, and airships at the airship
   hangar's bench: the airship's numbers and checks are ported and tested,
   but there is no lifting gas in the game yet (hydrogen waits on the
   electrolyser, `advanced-smelting` 2.3), so the airship grid comes with
   the gas. A rolled-out aircraft is a saved record parked on its apron
   until then.

Proof in the cloud: core tests of the presets against the page, a failing
case per check, the record's round trip and an older save's none, the
roll-out's refusals in order and its bill; app tests that F on a finished
hangar's bench opens the parts panel and on an unfinished one says why,
that a part is made at the bench, and that a preset rolls out (the parts
gone, the record saved and back after a reload) while a failing design and
a short pack are refused; the goods, icons, recipes and locale tests. How
the screens look and the panel's feel are the desktop session's playtest.

### 16. The dock's water: flooded gradually, pumped out by hand or by a mill (the owner, 2026-12-03)

The owner, 2026-12-03 (relayed by the coordinator): "water must fill before
the doors open, so we should have a system that gradually lets water in, and
before a ship can be built the player must pump water out, or use some kind
of mechanical power (windmill or watermill) to pump out water". And on how
that power reaches the pump: the mill's power is carried to it by wooden
shafts and gearboxes, Timberborn-style, and a windmill turns to face the
wind. Those are written up and mocked up in `early-power` (design 15, M20's Shafts tab), not here.

Decision 11 had the sluices let the sea in by the water rule's own flow (all
of it in a few seconds) and the pump drain the basin for free at
`pump_cells_per_s`. Now:

1. **Flooding is metered.** Flood opens the gate's sluices, but the gate
   still holds the water rule's flow; the sluices let in `fill_cells_per_s`
   cells a second (`blueprints.ron`, **5.0**: the 350-cell basin in about
   70 s), the lowest dry basin cell first, in key order within a layer
   (`dock::fill`), each written as water and journaled under the yard's
   author, as the pump's cells are. Only an open gate passes the rule's own
   flow (`Works::passes`, now Open alone). Recommendation taken (ask only
   with screenshots): the rate, and filling from the floor.
2. **The gate opens only on a full basin**, level with the sea, else
   "Flood the dock first" (`dock.refused.flood_first`). This was already
   the rule; with metered flooding it now takes the fill's time.
3. **Draining needs work.** Drain still sets the works; the pump takes
   cells only while something works it (`dock::PumpDrive`):
   - **a hand at the pump**: the pump house panel open and the use key (F)
     or its Pump plaque held, at `hand_pump_cells_per_s` (**1.5**, about
     4 min for the basin). Superseded by design 17: the hand works by
     strokes on the hammer's beat, `hand_strokes_per_layer`;
   - **mechanical power**: a source's share, 0 to 1, at `pump_cells_per_s`
     times the share (**4.0** at the whole share, about 90 s);
   - with both, the faster (`dock::pump_rate`); with neither, nothing
     drains and the panel says "Needs power or a hand at the pump"
     (`dock.needs_work`, `dock::needs_work`).
   Recommendation taken (ask only with screenshots): the two rates, the
   faster of the two rather than their sum, and the hand being the panel
   held open rather than a separate handle piece.
4. **Lay down still needs a dry dock** ("Drain the dock first",
   `ship.lay.not-dry`): unchanged, so a ship cannot be built until the
   basin has been pumped out.
5. **The power input is a small interface.** The app's `DockDrives` holds,
   per shipyard site, whether a hand is at the pump and a mechanical share
   (`set_share`). The existing power network (`early-power`'s electric
   lines) has no link to the pump house, and wiring one would build what the
   shafts are about to replace, so nothing feeds the share today: hand
   pumping is the game's only way to drain until the shafts land. The
   shafts and gearboxes of `early-power` will connect to the pump house by
   setting its share; the powered path is proved through the interface.
   **Built 2026-12-04 (`early-power` design 15.4 and 16.3):** a shaft or a
   gearbox that meets the built pump house on any side, 1 to 3 layers over
   its foot, makes it a consumer on that shaft network (2.0 kW while the
   dock drains), and the host's power tick sets the pump's share from the
   network's each world second; with nothing turning the shafts the share
   is none and the hand works the pump as before. The panel says `Pump 85%`
   or `By hand` while it drains.
6. **Saves.** No `Works` variant is renamed; the dock's record is
   unchanged. The new rates are yard preset fields (data, not save), each
   `serde`-defaulted and validated above zero on a shipyard. A save left
   flooding under the old rule simply keeps filling at the metered rate.

Proof in the cloud: core tests that Flood brings nothing in by the rule
alone, fills at its rate from the floor, refuses the gate part full and
stops at the sea's level; that the pump's rate is none with nothing, the
hand's by hand, the powered rate by its share, the faster of both, and that
the panel's words come only when told to drain with water left and nothing
working it; app tests that the sluices fill the basin under the yard's
author and the pump drains nothing alone, by hand at its rate and through a
mill's share at its rate. How the fill and the pumping look and feel is the
desktop session's playtest.

## Risks

- **Hex hulls are blocky.** A hull of whole 2.833 m cells cannot curve, so a
  bow is a stepped point. The owner asked for blocks, and the mockup shows how
  it reads. The pieces (rails on edges) soften the deck line.
- **Big ships, many cells.** A three-masted ship of 10 x 4 x 9 is about 250
  cells, or 1,750 buoyancy sub-cells a tick. That is affordable on the CPU,
  but it is a number to measure when built, not now.
- **The chibi aircraft fly in 25 m/s^2.** Their stall speeds come out higher
  than the same aircraft on Earth (the 1 g is 2.5 times Earth's). The page
  shows the numbers as they fall out. A lighter chibi or bigger wings is the
  lever.
- **Software rendering.** The pages are screenshotted in a cloud container
  without a GPU (SwiftShader). The pictures show the look, not the frame
  rate.

## Owner answers (survey, 2026-11-22)

- **A1: the aircraft as drawn** (decision 4 stands).
- **A2: ocean ships of whole cells, as drawn** (decision 3 stands); sloped hull pieces can still be added later without changing a saved ship.

## Implementation notes (group 9)

Tasks 9.1 to 9.5, and the part of 8.1 the shipyard needs (its preset in
`blueprints.ron`, set out with `yard` on the site by the ocean rule). The
hangar and the airship hangar, the aerial view (7.4), the gantry crane and
the ship builder's screen are not in this step. Recommendations taken
throughout (ask only with screenshots); the look of each stage is the
desktop session's playtest (9.6).

- **The preset in data.** `blueprints.ron` gains `yards`, one row a yard:
  `(id: "shipyard", kind: Shipyard, basin_cells: 10, basin_rows: 5,
  basin_layers: 7, coping_layers: 1, walk_layers: 3)`, read by
  `building::shipyard::YardPreset` and validated on load (a basin at least
  4 by 3 with odd rows, so the keel blocks have a middle row; depths above
  zero; a walk every two layers or more). No number of the yard is in
  code.
- **Where each piece goes.** The blueprint is drawn on the planner's plan
  grid and laid on the planet's cells by `PlanCells`, its origin and turn
  the site's chart, as a house is:
  - the **basin** is `Rect(10, 5)`, about 27 by 10 m between cell middles
    (28 by 13 m to its edges); its **seaward end** is the last cell of each
    row at plan `+x` (5 cells), the bank of earth that holds the sea back;
  - the **coping** is the ring of cells round the basin but for the
    **mouth**, the ring cells beside only the seaward end: the sea the yard
    opens onto, and where `yard_site` looks for the ocean;
  - the basin's floor is `basin_layers` under the sea's first air layer
    (layer `sea - 7`), the coping `coping_layers` over it (`sea + 1`);
  - the ground of every footprint cell is read when the site is set out and
    kept in the site's `shipyard` plan (`ShipyardPlan { preset, sea,
    ground }`), beside `yard: Some(Shipyard)`: what is dug is fixed then.
- **The pieces, stage by stage** (`Shape::Yard { cell, across, layer,
  part }`, a new piece shape appended to `Shape`; its slot names the part,
  so a saved piece's id is stable):
  1. **Clear the dig site**: a `Dig` piece for every layer of every basin
     cell but the seaward end, from the floor up to its ground, and every
     coping layer over the coping. Listed top layer first, landward first.
     With the shipped preset on ground one layer over the sea, 8 layers a
     cell: 360 basin cells, plus the coping's (20 on a test coast whose long
     copings stand two over the sea: 380 in all).
  2. **Build the yard**: the caisson `Gate` on the middle row's seaward
     edge (1); the seaward bank's `SeaCut` pieces, dug from the top down
     behind it (5 cells, 8 layers on that ground: 40); the `DockFloor` (50);
     a stepped `DockWall` on every edge between the basin and the coping
     (one piece floor to coping: 47); the `KeelBlock`s down the
     middle row but its seaward cell (9); a `CraneRail` on each long coping
     cell but the office's (19); the `PumpHouse` at the landward end and the
     `Office` at the near corner of a long side (1 each): 168 in all on that coast.
  3. **Build the scaffolding**: a `Scaffold` bay for each basin cell on a
     long side (20, both sides), staging from the floor to the coping with
     a board walk every `walk_layers` (3) layers, the building planner's
     own `scaffold` (its poles, boards, rope collars and ladder), the
     boards standing out from the dock wall into the basin.
- **The stage rule** is `building::yard`, one rule for single player and
  the server: `stage(pieces, built)` is the first stage with a piece not
  built (a site with none is done); `may_build` refuses a stage 2 piece
  while any dig piece remains ("Finish clearing first"), a stage 3 piece
  while stage 2 is unfinished ("Finish the yard first"), a seaward bank
  cell before the gate stands ("Build the gate first"), a floor or wall in
  a seaward cell before its bank is dug ("Dig it out first") and a keel
  block before its floor ("Lay the floor first"). The dig's order (top
  layer first, landward first) is the order the pieces are listed, offered
  and pointed to; it is not a refusal, since the pick can only reach the
  exposed cell. `yard::working` is true only when every piece is built and
  the stage is `Done`.
- **The sea is kept out by the order, not the water rule.** The seaward
  bank is no stage 1 piece, and none of it may be dug before the gate
  stands, so whatever order the player digs in, the basin is never open to
  the sea first. The gate as a barrier to the water (flooding and pumping
  the dock) is task 5.3's.
- **Dig pieces are dug as any cell is** (`dig`): the pick's break time and
  tier, and the cell's own goods, finds and drops to the pack, through the
  durable edit path; when the dug cell is a dig piece of a shipyard site,
  the piece's record is written after it with the hands as they stand. A
  dig piece the stage rule refuses is not dug, and the refusal is said. A
  dig piece whose cell is already air (a cave, or a cell the player dug
  before the site) is recorded with F, at no cost; F on a solid one says
  "Dig it with a pickaxe".
- **Structure pieces and bays** are struck with the mallet or a hammer from
  the pack's goods, as a house's pieces are, through the same strike, its
  tools by the piece's row.
- **Costs** (`building_costs.ron`, `yards`; first guesses): a dug cell
  nothing; a cell of dock floor 4 stone and 2 gravel; a dock wall 12 stone
  and 2 cement; the caisson gate 12 log, 24 planks, 6 iron ingots and 2
  rope; a keel block 2 log and 2 planks; a cell of crane rail 2 iron ingots
  and a plank; the pump house 16 stone, 6 planks, 2 iron ingots and 2
  cement; the office 16 planks, 6 log and 6 stone; a scaffold bay 6 planks
  and a rope. The stone pieces are struck with the mallet, the timber and
  iron ones with a hammer.
- **What is drawn.** Dug cells are the ground's own hole and draw nothing;
  a dig piece ready to dig is shown by the ghost as a tinted slab on its
  cell's top. The floor, the stepped walls and the rails on their
  sleepers are cut in code (the planner's pieces, and a rail spans two
  points); the caisson gate, the keel blocks, the pump house and the office
  are baked models added to `tools/art/wall_props.py`'s set
  (`wall_props.glb`), each lit by the field as the terrain is. These four
  models are modest first cuts, to be judged in the playtest.
- **The panel** names the stage and its count from the locale file: "Clear
  the dig site 12/380", "Build the yard 30/168", "Build the scaffolding
  4/20".
- **Saves.** `Shape::Yard`, `SiteBody::shipyard`, the costs' `yards` and
  the presets' `yards` are additions; every site and piece saved before
  reads unchanged, and no shipyard site was ever saved before this.

## Implementation notes (group 10)

Tasks 10.2 to 10.6 (decision 11's points 2 to 6). Task 10.1, the props'
models, is the art's own commit; the app is wired to them by name
(`gantry_crane` with its child nodes `gantry_trolley` and `gantry_hook`,
`coping_lamp`). Recommendations taken throughout (ask only with
screenshots); how the yard looks and plays is the desktop session's
playtest (10.7).

- **Numbers in the shipyard's row** (`blueprints.ron`, `yards`, validated
  on load): `pump_cells_per_s: 4.0`, `lamp_every_cells: 4`,
  `gantry_along_m_s: 1.5`, `gantry_across_m_s: 1.0`, `aerial_height_m:
  30.0`, `aerial_reach_m: 50.0`, `aerial_pitch_deg: 55.0`. Each above zero;
  the pitch between 20 and 89 degrees.
- **The dock's record** is its own kind, `shipyard-dock` (schema 1), one a
  site, its id the site's: `Dock { works, gantry_cm }`. `works` is what the
  pump house was last told: `Shut`, `Flood` (the sluices open), `Open` (the
  gate swung) or `Drain` (the pump running). No record reads as `Shut`
  with the gantry parked at the landward end, so every shipyard saved
  before this reads as it stood: shut and dry. The site's own record is not
  touched, so its chart never moves.
- **The dock's water** is counted, never stored: every basin cell from the
  floor layer up to the sea's first air layer (`sea`, exclusive), 50 cells
  by 7 layers on the shipped preset, and how many of them hold water
  (a source or a flowing cell).
- **The five states** are derived from `works` and that count
  (`building::dock::state`): `Open` is **gate open**; otherwise a basin
  full to the sea is **flooded**; with the sluices open and the basin not
  yet full it is **flooding**; otherwise an empty one is **dry**, and a
  part-full one **draining** while the pump runs and **flooding** otherwise (a basin part
  full with the gate shut, by a bucket or a dig, offers Flood and Drain to
  finish it).
- **The actions** (`building::dock::act`, one rule for single player and
  the server), each refused with a plain reason from the locale file:
  - every action: refused unless the yard works (all three stages done):
    "Finish the yard first";
  - **Flood**: refused with the gate open ("The gate is open") or the basin
    full ("Already flooded"); sets `Flood`;
  - **Drain**: refused with the gate open ("Shut the gate first") or the
    basin dry ("Already dry"); sets `Drain`;
  - **Open gate**: refused unless the basin is full ("Flood the dock
    first"), or already open ("The gate is open"); sets `Open`;
  - **Shut gate**: refused unless the gate is open ("The gate is shut");
    sets `Shut`.
  The record is written as the player's, through the durable path.
- **The gate is a wall to the water rule.** The gate's edges are every
  edge between a seaward basin cell and a mouth cell
  (`shipyard::Laid::gate_edges`). While the gate is built and the works are
  `Shut` or `Drain`, the rule's grid has no neighbour across those edges,
  at every layer: `liquid::Grid::around` leaves them out, so neither the
  rule's flow, the sea's flood at a tier's build, nor the fill after an
  edit crosses them, and the sea's reach (`dry-holes`, `sea_joined`) stops
  at them too. `Flood` and `Open` let water across: the gate's cells and
  the mouth's are queued for the rule, the sea's reach is walked again,
  and the sea comes in by the rule's own flow (the basin is joined to the
  sea, so it fills as sources) until it is level with the sea. In the app
  the closed edges are a set by cell key the tier reads
  (`dock::closed_edges`), refreshed when a dock record or a gate piece
  changes; a tier built after that copies it in. The core holds the rule
  (`dock::Gated`, a grid with edges taken out) and its tests run on a small
  grid of its own.
- **The pump** takes `pump_cells_per_s` water cells a second while the
  works are `Drain`, the highest layer first ("deepest last"), in key
  order within a layer: each one an edit to air, journaled under the
  yard's author (`@wyard:building-site/<id>`) as the water's own changes
  are (`WorldSave::accept_yard_water`: the pump only ever drains water, so
  it does not pass the yield set, as the rule's own water does not). The
  drained cell is written to the tier without queueing the rule, so the
  water beside a part-drained layer does not renew it; a reload queues the
  saved water again, and a cell the rule renews then is simply pumped
  again.
- **The pump house panel** opens with F on the built pump house of a
  working yard (a new screen, `Screen::Dock`): its name, the dock's state
  ("Dry", "Flooding", "Flooded", "Draining", "Gate open") and four buttons,
  Flood, Drain, Open gate, Shut gate; a refused press says its reason under
  them. F on the pump house of an unfinished yard says "Finish the yard
  first".
- **The gantry crane** is a stage 2 piece, `Part::Gantry` (appended), one
  a yard, standing on the landward rail cell of the long side away from
  the office, struck with the hammer from `yards.gantry_crane` (10 log, 12
  planks, 8 iron ingots, 2 rope: first guesses). It may not be built until
  every crane rail stands ("Lay the rails first", `Refused::RailsFirst`,
  appended). Its travel (`building::gantry`): along the rails from the
  landward rail cell's middle to the seaward one's, and its trolley across
  the basin between the outer rows' middles, in metres on the plan;
  `drive` moves it by `gantry_along_m_s` and `gantry_across_m_s` and stops
  it at either end. It moves only in a working yard. In the app F on the
  built gantry opens the same panel with four held buttons (along each
  way, across each way); the position is written to the dock record
  (`gantry_cm`) when the panel shuts, as the player's. The baked
  `gantry_crane` is drawn at the gantry's place along the rails, and its
  `gantry_trolley` and `gantry_hook` nodes moved across by their
  transforms, never by rewriting the mesh.
- **The coping lamps** stand along both long copings, one every
  `lamp_every_cells` rail cells (the cells counted landward first), drawn
  as the baked `coping_lamp` once the yard works, and lit in the cell light
  field at night by the dusk-lit lamps' path (`ColumnTier::set_dusk`) as
  the town's lamps are.
- **The aerial view** (decision 8, task 7.4) is architecture mode's camera
  (`build_view::BuildView`) entered tethered: with a yard's blueprint in
  hand, Z in build mode raises it to `aerial_height_m` over the player at
  `aerial_pitch_deg`, and every pan, turn or zoom is pulled back so the
  camera's eye never stands more than `aerial_reach_m` along the ground
  from the player's feet (`BuildView::tether`). The ghost under the
  cursor is the yard's blueprint, checked live by the ocean rule then the
  planner's, the first failure named; the mouth's sea cells are marked
  with the ghost (their tint the ocean's when they count, the refusal's
  when they do not); a click sets the site out and drops back to the
  player's eyes, Esc drops back without. The set-out is one function
  (`aerial::yard_set_out`) the view and its test share.
- **Tests.** Core: the dock's states from works and water; each action and
  refusal; a shut gate holds the sea, Flood fills the basin to the sea's
  level by the rule, Open refused until full, Drain empties it at its rate
  highest first (on `dock::Gated` over a small grid); the gantry's order
  (refused before the rails) and its travel limits and speeds. App: the
  panel's actions through the durable path, the pump's edits authored by
  the yard, and the dock's state the same after a reload; the aerial view
  setting a shipyard out on a coast and refusing it on a lake, its camera
  never past 50 m; F on yard pieces through the strike system itself (a
  dig piece marked dug, a later stage's piece refused with its reason, a
  structure piece built from the pack).
- **The tree made clean** (decision 11.6): the clippy hits (a negated
  partial comparison, a needless borrow, `sort_by_key`, a literal bool in
  `assert_eq!`, a field set after `Default`, a loop index, and systems
  with many parameters allowed as the others are); the origin guard's
  `townsfolk.rs`, whose visitor's up is taken through `up_of` from the
  body's centre in f64 as the rest of the file does; and the fish bake
  test, whose cause is recorded in the commit that fixes it.
- **Saves.** `Part::Gantry`, `Refused::RailsFirst`, the costs'
  `gantry_crane` (defaulted for a table without it) and the dock's record
  kind are additions. A shipyard site saved before reads with its gantry
  piece unbuilt (its stage goes back to stage 2 until it is struck, as a
  new piece of a fixed blueprint would; no shipyard has been finished in a
  released build), and with no dock record reads shut.

## Implementation notes (group 11)

Decision 12 and its point 4. This step builds the shore physics (11.3 and
11.3b), which every later part of the group stands on; the ship builder
at the office (11.1), the laid-down ship in the world (11.2) and walking
and steering it (11.4) follow on it. Recommendations taken throughout (ask
only with screenshots); the feel is the desktop session's playtest (11.5).

- **One grounding step** (`pbd_core::vehicle::ground`), used by the hex
  ship's float and by every hull-float boat (the Loon, the tube and the
  raft) in place of the boats' three contact legs:
  - the hull is sampled where it can touch: the hex ship's buoyancy
    samples, a boat's hull cells, each at its foot, each carrying its
    share of the hull (its volume over the whole);
  - a sample whose foot is below the ground under it is pushed out along
    the planet's up at that sample, never along the slope: a spring of
    `stiffness_hz` against the sample's share of the mass, damped at
    `damping_ratio` (over critical: damped hard), and never more than
    `max_push_weights` of the whole hull's weight at one sample;
  - friction against the ground's motion, Coulomb at `friction` times the
    push, and no more than the damper would take, so a grounded hull stops
    without chattering;
  - while any sample is aground the hull's turning is taken out at
    `angular_damping_per_s`, about its own axes, so a hull driven onto the
    shore stops and settles instead of pitching up or rolling over.
- **Numbers in data**, one file both read (`assets/config/grounding.ron`,
  validated): `stiffness_hz` 1.5, `damping_ratio` 1.5, `max_push_weights`
  1.0, `friction` 0.6, `angular_damping_per_s` 4.0 and
  `grounding_max_heel_deg` 25 (the limit the tests hold a grounded hull
  to). First guesses; the tests below pass on them with the worst heel
  under 5 degrees.
- **Tests** (core): the sloop and the steamer, under way at their top
  speed (the sloop's reach speed), run onto a beach rising one in eight
  and onto a rock ledge standing half a metre out of the sea, their way
  taken off when they strike; the raft and the tube paddled at full
  stroke onto a beach and onto a rock shelf just under the water. Each
  stops (the ships within their own length of first touching, the boats
  within 8 m), never heels or pitches past `grounding_max_heel_deg`, and
  once the water deepens under it again floats off and comes back to how
  it rests afloat within 2 degrees (upright for the ships; the tube rests
  at about 2.6 degrees with its paddler, as it did before). Every
  existing boat test still passes. The grounding's spring is per foot
  and the friction is shared among the feet touching, capped by the whole
  hull's critical damper, so a grounded hull stops dead without
  chattering.
- **Saves.** Nothing saved changes: the boats' `contacts` rows stay in
  `vehicles.ron`, read and no longer used by the float, so an older file
  reads as before.

### The rest of group 11: building, afloat, walked and steered

The coordinator relayed the owner's ask (2026-12-03: "make sure you can
build ships, the ships actual float on water"): 11.1, 11.2 and 11.4 on the
shore physics above. Recommendations taken throughout (ask only with
screenshots); how it looks and plays is the desktop session's (11.5).

- **Block goods (11.1).** Each of the 28 blocks is a good, `ship-<block>`
  (`ship-keel`, `ship-oar-bench` ...), stack 16, appended to
  `goods::GOODS`; `Block::good()` names it. Their 16 px icons, in the item
  set's manner with the UI's 1 px outline, are drawn by
  `tools/art/ship_block_icons.py` into `assets/items/goods/`. Recipes:
  the timber, rope and canvas blocks at the carpenter, the iron and the
  machinery at the forge, from goods the game already makes (planks, logs,
  rope, cloth, tar, iron fittings, iron and steel, copper, coal, stone,
  glass). Every block can be made; the blocks' `level` gates them when
  there is a progression to gate by. The numbers are in `recipes.ron` and
  the station's defaults, held together by their test.
- **The bill and Lay down (11.1, core `hex_ship::lay`).** A design's bill
  is one good per cell. `lay::check` refuses, in this order: the yard not
  finished, the dock not dry, a ship already on the blocks, the design's
  first failing check (`checks::check`), and the first block the pack is
  short of, with how many it needs. Laying down takes the bill from the
  pack and writes the ship's record (`ShipRecord`, frame `planet:0`) in
  one step through `WorldSave::snapshot_ships` (the durable path; 5.5b);
  if the write fails the goods go back.
- **Where it is laid.** On the keel blocks: the design's lowest layer's
  foot on their tops (1.1 m, the keel block's baked height), its plan's
  middle over the keel row's middle, its bow toward the gate, upright on
  the planet's up there.
- **The builder panel (11.1, `desktop::ship_builder`).** F on a finished
  yard's office opens it (an unfinished one says why). It shows: the
  design's name and a preset drop-down (the eight presets, or empty), the
  layer shown with its up and down, that layer's cells as a grid of
  buttons (click to lay the chosen block, again to clear it), the palette
  of blocks with the pack's count of each, the checks in words from the
  locale file (`ship.check.*`), the bill's shortfall, and Lay down with its
  refusal under it. The design in hand lives while the game runs, by yard.
- **Afloat (11.2, core `hex_ship::afloat`).** `Afloat` holds the ship's
  rigid body (its centre of mass, in the body's frame in f64), its
  samples and feet, and steps: gravity, `float::float_on` with the water
  under each sample (a closure: the surface's radius and its velocity, or
  none), the hull's resistance along its way and a keel's against its
  sideslip, the drive and the rudder, and the shared grounding. Its pose
  is the record's reference point. In the app (`pbd_app::ships`) the water
  is the game's: the column tier's water at a sample (the sea's drawn
  sheet and waves where that water is the sea's, a river's or a lake's
  own surface over it, none in a dry dock), and the sea under the sea's
  level off the tier; the ground is `vehicles::ground_under` and the keel
  blocks' tops. A ship comes to rest and its pose is written; it sleeps far
  from the camera as the boats do.
- **Its look (11.2).** Its cells are meshed by code (CLAUDE.md: player-built
  ships and craft), hex prisms with the faces between two cells left out,
  each block in a settlement texture at the manifest's scale (timber,
  planks, iron, canvas, stone), lit as the terrain is
  (`LitByField`, `LitLikeTerrain`).
- **The helm (11.4).** `ships.ron` gains `helm`: the rudder's turn at top
  speed (`turn_deg_per_s` 5), how fast sideslip is taken off
  (`sideslip_per_s` 1.2) and the telegraph's step (`telegraph_step`
  0.25, astern to -0.5). Ahead is the design's top speed under power or
  its reach speed under sail, the drive the hull's resistance at that
  speed times the telegraph: sails drive at their reach as an engine
  would until steer-and-sail brings the wind to them. On deck, F within
  reach of the helm takes it (and lets it go); held, W and S move the
  telegraph a step, A and D put the rudder over while held, and the
  walker stands at the wheel (its pace held at nought).
- **Walking the decks (11.4).** The deck riding the cog had
  (`sail-the-cog` design 6, removed with it) comes back for hex ships:
  `hex_ship::deck::solids` cuts a design into the walker's solids and
  floors in the ship's frame (every solid cell a floor on top and a wall
  to the walker, poles and machinery walls, clear cells open), the ship
  stands in the walker's pieces as `Piece::Ship`, and a walker on a deck
  is carried by the deck's motion over the tick, its feet kept in the
  deck's frame; stepping off hands it the deck's way.
- **Tests.** Core: the bill, each lay refusal; a preset afloat in a flooded
  dock settles at its draft and upright; on dry keel blocks it rests level
  and does not creep; full ahead makes its speed and the rudder turns it;
  the deck cut stands the walker on the helm's floor and walls its solid
  cells. App: a preset laid down at a finished yard (the goods gone, the
  record written, the ship back after a reload), a failing design and a
  short pack refused; a walker stands on a hex ship's deck through a turn
  and leaves it with its way; the helm taken steers the ship.

## Desktop playtest of PR #176 (2026-12-03)

- **Instrument: `--yard-kit <smelt|yard>` (measurement only).** The PR's playtest list
  plays "with the materials in the pack", and no launch path puts a shipyard's
  or a hangar's goods there short of hours of mining and smelting. Like
  `--survival-kit`, `--yard-kit smelt` tops the pack up once a world with the seven
  `advanced-smelting` stations, a water mill, power poles and the chains' inputs;
  `--yard-kit yard` with the goods the yards' and hangars' pieces cost
  (`building_costs.ron`, `yards`) and a set of ship blocks. Each carries a
  stack of dirt for the bot's get-out routine and leaves the pack room for what it
  digs (one kit of everything filled the pack, and the bot, unable to take a dug
  cell or find a block to stand on, was held in a pit). The bot's `Tap` also
  learns the build-mode keys (B, Z, K, G, R, Ctrl, Page Up/Down, End, minus, the
  digits). It changes no
  rule: a world without the flag plays as before. Findings from the run are
  recorded below as they are made.
- **Bug 1, fixed: the game panicked on the first frame of play** ("the UI kit
  has no slot", `ui_kit.rs`). The ship builder's grid and palette asked the
  stone set for a piece named `slot`; the set has `slot-idle`, `slot-hover`,
  `slot-selected` and `slot-disabled`. Every launch of a merged main crashed
  as the builder panel was spawned. Fix: the builder's slots use `slot-idle`.
- **Run notes (2026-12-03, desktop, fast build).** All seven stations were
  set down from the pack in an Explorer world by day
  (`docs/screenshots/shipyard-playtest/A1-stations-day.png`). Not yet seen:
  the chains, any station at night, the shipyard, the ship and the hangars.
  `--spawn beach`, `--spawn mouth` and `--at` on this seed put the walker
  inland, under an overhang or under water, and the bot's `Shore` and
  `DeepShore` walks of 300 m stalled under overhangs ("No room above")
  without reaching a coast, so the yard run is still owed.
  - **Open, for the owner's eye:** the advanced blast furnace reads as a
    brick chimney with two dark cylinders stood beside it, and the tar and
    glass kilns as plain cones (CLAUDE.md, "No obvious primitives").
  - **Open:** one `LATE_PIPELINE` on a skinned, vertex-coloured mesh a
    second after `READY` at the river-mouth spawn (a creature's pipeline,
    not one of this change's).- **Second sitting (2026-12-03).**
  - **Blueprint ghost: not a bug.** It does show. The first stills were taken
    before the queued B, 9 and wheel inputs had run. With the inputs played
    first, the hangar's ghost stands at the aim, refused with "Needs dry
    ground" (`E1-hangar-ghost-needs-dry-ground-day.png`). Z with the shipyard
    in hand raises the tethered aerial view, and the footprint is refused with
    "Too high above the sea" (`B1-aerial-refused-too-high-day.png`,
    `B2-aerial-ghost-small-beach-day.png`). Neither is a pass of B: no place
    was found that the yard takes. The panel does not name the plan in hand.
    That is a gap for the owner to weigh, not a fix made here.
  - **Bot under a roof: fix made, not yet seen to work.** A pillar the game
    refuses for want of head room is counted (`digging::NO_ROOM_ABOVE`). When
    the count moves during a get-out, the routine digs up for 4 s before it
    builds again. In this sitting the routine was held twice in a trench and
    gave up after 45 s, but neither stall was a refused pillar, so the new
    branch never ran. A trench walk that ends nowhere is still open.
  - **`--spawn coast`: added, misses.** It finds dry ground 0.5 to 3 m up,
    with sea at least 6 m deep 25 m and 60 m off on some bearing. On this
    seed it moved the spawn 1.5 km and landed 42.6 m up in a forest.
    `--spawn beach` landed 60 m up in a desert. `column::surface_m`, which
    both read, and the ground the world draws disagree here (rivers and
    canyons carved after?). This is open. A start taken from the bot's
    `DeepShore` goal (`--at 27.06 19.17`) put the walker by the sea, but in a
    cliffed inlet where the shipyard is too high.
  - **Bot inputs added:** `Site(seconds)`, which works a construction site
    piece by piece with F held (and the pick on a piece F will not take);
    `Tap("Dock:Flood|Drain|OpenGate|ShutGate")`; and
    `Tap("Builder:Lay|Drop|Entry<n>")`. The yard kit carries a mallet and an
    iron hammer. None of these has run yet.- **Third sitting (2026-12-03).**
  - **Bug, fixed: `--spawn coast` and `--spawn beach` landed 40 to 60 m up.**
    The cause was not `surface_m`. A measurement test at the coast spawn's
    direction reads the same 41 m the walker stood on, and the coast search
    read 1 m at the direction it chose. The difference was the new world's
    start rule (`walking::new_world_start`, `taller-mountains` decision 8): it
    walks a start to the nearest level plain, about a kilometre inland. Both
    spawns are now exact starts, as `--at` is. `--spawn coast` also asks for
    a low shore 15 m back and 15 m along.
  - **Finding for the owner (screenshots B4, B5): on a natural coast no
    shipyard passes.** The rule (`hex_ship::site::yard_site`) wants the
    whole footprint within `shore_layers: 2` of the sea, and its mouth on
    the ocean. Within 200 m of a low coast start, 843 origin and turn pairs
    were tried: 361 too high, 481 under water, 1 with no ocean at the mouth.
    A player has to level the ground first (here 7 to 9 cells dug or filled),
    and nothing in the game says so. Recommendation, not yet taken: say
    which cells are off the band, or widen the band.
  - **Bug, fixed: the site compass pointed at a piece its stage still
    holds** (a crane rail while the basin was still to dig).
    `next_piece_near` now skips them.
  - **Testing aids added:**
    - `PBD_YARD_FIND`, a search for a site that passes, and a levelling plan.
    - The bot's `Level(raise|lower|stand|replan|keep|target)` acts, and
      `Tap("TurnUp|TurnDown")` for shift and the wheel.
    - The `Site` act now tells dig pieces from built ones.
    - `--yard-kit yard` tops the pack up every 5 s. The yard's bill (786
      stone, 215 planks, 100 crushed stone, 96 cement) is more than a pack
      holds, so a player would fetch from a store.
  - **The set-out works.** With the site levelled, the aerial ghost turns
    green and the shipyard is set out (B4). It is still there after a quit
    and reload (B6). Stage 1 shows its dig marker and count (B5).
  - **Open:** the aerial view at the edge of the loaded area shows white
    void and stretched streaks (B3).  - **Stage 1, open (B7, B8): 284 of 366 dig pieces done, the rest not
    reached.** The bot digs the basin piece by piece with the pick, about
    4 s a piece. The last pieces are cells already open (the ghost prisms
    hang in air over the basin, B7). The rule marks such a cell done with
    F, but F offers nothing at them, aimed at the mark or under it. Whether
    this is the bot's aim or the rule's `buildable` on an open cell is not
    yet known, and stage 2 onward was not reached.
  - **Bug in my own aid, fixed:** the bot's next-piece search
    (`aimed_or_nearest` with no look) read every piece's ground every frame,
    and the frame fell to 14 fps (p50 69 ms). It now runs every half second,
    and the frame is back at 54 to 60 fps. The game's own code was not at
    fault.
  - **The pit routine left the basin alone.** The get-out routine was
    building pillars of dirt in the basin while the bot dug it, read as a
    pit. `Site` is now exempt, as `Dig` and `Mine` are.  - **Bug, fixed: in the basin, F took a later stage's piece over the dig
    piece under it.** At the bottom of the basin, the dock floor (stage 2)
    and the last dig pieces stand in the same cells. `aimed_target` scored
    them by angle and distance alone, so F offered "Build dock floor",
    refused it for its stage, and the dig piece behind it could not be
    reached. A held piece now scores below one F can work now. The bot
    also needed fixing: it stood on a pillar over the basin, out of F's
    reach. It now digs down to a piece below it, or climbs to one above.- **Fourth sitting (2026-12-03 to 12-04): stage 1 stops at 322 of 366.**
  - **Bot fix: watches and guards now see the act that is running.** They
    read the shot's own act (a `Wait`), not the act queued over the control
    port. So the dig guard stopped the pick at any cell under water, and the
    pit watch built pillars of dirt in the basin. Both now read the queued
    act first.
  - **What still holds the bot:**
    - A palm on a rim cell answers the pick with "Cut down the tree first",
      and the bot's axe pass has not felled it yet.
    - Pieces the bot cannot reach from where it stands send it back and
      forth: rim cells overhead from the basin floor, cells under it from a
      pillar. The pillar dirt it placed earlier also turned dug cells back
      into dig pieces.
  - **Not a game bug.** A player levels a basin top down from the rim. The
    bot's site walk does not plan routes up and down steps, so the yard's
    later stages (floor, walls, gate, rails, gantry, lamps, dock panel)
    were not reached. C, D and E were not reached either.
  - **Next:** give the bot a basin plan that digs a layer at a time from the
    rim (a stair cut first), and felling as its own act.- **Plan: the bot's basin dig and felling (2026-12-04), before code.**
  These are showcase bot acts, playing through the player's own inputs.
  No game rule changes.
  - **`Fell`.** Before it digs a basin cell, the bot checks the cell's
    tree. If the cell grows a tree the axe has not felled (the rule the pick
    obeys, `digging::under_standing_tree`), the bot takes the axe to its
    trunk with the chop act's own walk and stroke until the axe has had all
    its logs, then walks over what it dropped.
  - **`Basin(seconds)`.** The yard's dig pieces are read every half second
    by the game (`construction::YARD_DIGS`: cell, layer and mark of each
    dig piece buildable now).
    - The bot digs the highest layer still standing, nearest piece first,
      standing on the cells of that layer that are not dug yet. When a layer
      is gone it drops a metre onto the next.
    - A cell already open is marked with F.
    - The pick is held long enough for ore.
    - It never stands in the cell it digs.
  - **A walk-out stair, then the stair.** The asked-for "stair cut at one
    end first" is kept as a rule on the dig order:
    - The cells nearest one end of the basin (along its long axis) keep a
      staircase. The end cell keeps every layer, the next keeps all but the
      top layer, and so on.
    - At any depth the bot can walk out a step at a time, and nothing is
      placed in the footprint.
    - The stair's own cells are dug last, from the top down, as the bot
      walks down them. The last steps are left by cutting a step into the
      bank beyond the yard's end, outside the footprint.
  - **No pillar in a yard.** The get-out routine does not run during
    `Basin`. Its own exits are the stair and a cut step outside the
    footprint.
  - **A checkpoint save.** The world with the yard just set out (levelled,
    accepted, stage 1 untouched) is copied aside, and each run starts from a
    copy. A rebuild no longer replays the levelling.
- **Cross-notes (2026-12-04).** The owner's two building changes are written
  up in `building-planner` design, "Blocks as scaffolding" and "A supply
  crate per site". Both apply to yards:
  - Blocks placed in or near a yard are scaffolding and crumble when it
    completes. This replaces the dropped ladder piece and lets the bot
    pillar inside a basin.
  - A yard's goods are deposited in its supply crate.
- **Frame time at the yard (14 fps, p50 48.7 ms, p99 256 ms, owner's
  screenshot).** Measured with `--frame-log` (run48):
  - `cpu_main` p50 15.7 ms, with a 65 ms frame every 0.5 s.
  - The spikes are my bot aid: the twice-a-second search for the bot's
    next piece and the yard's dig list (`aimed_or_nearest` with no look,
    and `YARD_DIGS`). They checked all 553 pieces against all 355 built
    ones.
  - They now run only while a showcase bot works a site (`BOT_SITE`), and
    the no-look search only reads pieces within 15 m.
  - The F aim reads ground only near the eye (it was 2 ms a frame).
  - A `cargo build` beside the game made it worse in the owner's last
    view; builds no longer run while a game is open.- **Stutter while the yard is built (owner: "theres a lot of stutter",
  run62).** Over the last 1500 frames: wall p50 16.8 ms, p99 341 ms, max
  1994 ms. The spikes were all main-thread CPU.
  - **The trigger.** Every built piece is an edit, so the light field's
    version moved about once a second.
  - **The cost.** On each move the town-outside bake re-checked whether its
    five towns' light had changed (`bake_town_outsides`, "town bake kept:
    5 towns": 125 to 528 ms). It looked up every probe's finest cell again
    (`contact.finest_cell`) before digesting the field there.
  - **The fix.** The probe cells are looked up once per fine set and
    reused. The digest is the same check on the same cells, so the
    picture is unchanged.- **Site: a standstill runs the get-out routine, never a tunnel
  (2026-12-04).** `875486fd` made the `Site` act, still for 4 s, cut toward
  its piece at any height, and it tunnelled into hillsides.
  - Still 4 s with the piece no more than 1.2 m above the feet: the shared
    get-out routine (`unstick_watch`, `StuckBy::Held`: pillar, step, dig
    up), then a replan from where it ends up.
  - A piece more than 1.2 m above: the step cut up toward it, as before.
  - Blocks it places inside the site are scaffolding (building-planner,
    "Blocks as scaffolding") and are left until the yard completes.
- **The yard kit stocks the whole bill (2026-12-04).** The panel's first
  line read 30 of 80: the crate held a fixed seven stacks of stone and two
  of planks, and nothing the kit list lacked.
  - `--yard-kit yard` now fills the site's crate once with
    `site::still_needed` (every good the unbuilt pieces need), full stacks
    while its twenty slots last, the rest riding on that good's last stack.
    It is a measurement crate, never a player's.
  - The pack keeps its tools and one stack of dirt; building goods never go
    in it (owner: "not sitting in my damn inventory"). Spoil over half the
    pack goes to the crate (unchanged).
- **The bot reads the game's refusal (owner, 2026-12-04, screenshot at
  49/167, F "Build seaward bank" over "Build the gate first": "your bot
  should read this text lol").** The `Site` act kept striking a piece the
  game refused. It now acts on the same refusal the player is shown, by its
  cause, never by matching the shown words:
  - **A yard's "X first"** (`yard::Refused`, its locale key
    `shipyard.refused.*` / `hangar.refused.*`): the refusal names the part
    wanted (`Refused::wants`: the gate, the rails, the floor, a dig piece,
    the stage's parts). The bot's next-piece search takes only those pieces,
    anywhere on the site, until none is left, and the bot walks to it.
  - **"Cut down the tree first"** (`farm.tree_first`, counted by the dig
    as `TREE_FIRST`): the bot runs `Fell` on the cell.
  - **A good short** (`site.needs`, counted as `SITE_SHORT`): with
    `--yard-kit yard`, the crate is stocked with the bill again, once per
    shortage.
  - A refused piece is never struck again while its refusal shows. Each
    one goes in the readout: "game says: build the gate first, going to the
    gate".
- **Build(shipyard), run74: stalled on step 3, the gate (2026-12-04).**
  `BOT_STUCK step=3 act="build caisson-gate at 1326167586/138 with hammer"
  detector=no-change expected="piece of step 3 standing" observed="not
  standing after 180 s"`.
  - **Cause.** The gate is an edge piece on the basin's floor (layer 138):
    its own cell is the seaward bank, still solid to the top (its sea-cut
    digs wait on the gate), and its other side (`across`) is the dug basin.
    The act walked to the piece's reference by distance along the ground
    only, so it stood on the bank's top, 7 m over the gate, where F reaches
    nothing.
  - **Fix.** Each planned piece has a stand point. An edge piece (`across`
    not its own cell) is struck from the `across` cell at the piece's
    layer, inside the dug basin. Any other piece is struck from beside its
    own place. The act walks to the stand point, and counts it reached only
    within a metre along the ground and a metre and a half in height. It
    then aims at the piece.
  - **Caught sooner (coordinator, 2026-12-04).**
    - *At plan time:* each reach step names its stand point ("reach
      1326167586/138 from <across>/138"). The plan should also check that
      the route reaches the stand and that F there reaches the piece,
      height included, and refuse an unreachable stand as a plan error
      before the bot moves. The stand is named now. The route and reach
      check is planned (`bot-pathfinding`), not built.
    - *The reach detector (built):* at the stand point, F must aim the
      planned piece with the planned verb within 5 s. Otherwise BOT_STUCK
      (`prompt-mismatch`) names the stand point and what F showed. The 180 s
      no-change detector stays as the last net.
  - **run75: the open side, not `across` (2026-12-04).** The gate's
    `across` cell was the solid bank and its own cell the dug basin, so the
    bot stood still on the bank's top, over its stand. The stand is now the
    open side of the two at the piece's layer (air or water), read from the
    world as it is.
- **The plan's dry run (coordinator for the owner, 2026-12-04: stop
  finding plan errors one live run at a time).** Before the bot's first
  input, `bot_plan::dry::dry_run` checks every step of the site plan
  against the loaded world, with the digs before each step taken out:
  - a stand point is open, with head room and ground under it;
  - F from it reaches the piece within the planner's reach, height
    included;
  - a route of walks, one-layer steps and drops leads to it from the last
    stand, within two rings of the site;
  - `yard::may_build` allows the piece at that step.
  Each failing step goes into `plan-<goal>.txt` with its reason. The act
  stops with BOT_STUCK (`off-plan`) unless there are none. The bot never
  moves on a plan with a failing step.
  - **First dry run, run77: 4 failing steps of 277**, all "no route" from
    the basin floor (layer 138) up to stands on the rim (140 to 145). The
    basin's sides are sheer. A player climbs out by a pillar, and blocks
    placed in a site are scaffolding. So the route model gains the pillar
    move (up a layer in place where the head has room). The act builds the
    pillar with the shared get-out routine when its stand is over 1.2 m up
    and it has not moved in 3 s.
  - **Replaced (coordinator: no reacting): the climb is a planned step.**
    The route model has no free pillar. Where the walk cannot reach a stand
    above the floor, `plan_climbs` inserts one scaffold stair before that
    step: heights 1, 2 .. n of dirt on a line of floor cells, the tallest
    beside the stand's cell. Each is a step: "place scaffold dirt at
    cell/layer xk, climb to layer". The stair stays, and later steps reuse
    it, because the dry run routes over it by step-ups. The act walks onto
    each base and runs `Pillar(k)`. A step not done in 180 s is BOT_STUCK
    with its diagnosis, never a fallback.
- **run82: the walk, not the plan (2026-12-04).** With zero dry-run
  failures the bot still stalled on step 2, the gate. `BOT_STUCK step=2
  ... detector=no-change ... not standing after 180 s`. The act walked with
  the showcase's general `walk_to`, which plans its own legs and tunnels
  ("digging through toward the goal"). It never took the drop into the
  basin that the dry run had routed.
  - **Fix.** The act walks the dry run's own route. Each piece step carries
    the stand the dry run chose (`dry::stands`). The act asks
    `dry::walk_path` for the route from its feet's block to that stand, on
    the world as it is: walks, steps up of one with a jump, and drops. It
    steers block by block and routes again only when off the route.
  - No route is `BOT_STUCK ... detector=no-route`, never a tunnel.
- **run84: water in the route model.** The bot spawned swimming in the sea
  beside the yard. Its route dropped "through" the sea to the floor at 138,
  which a swimmer cannot do, so it pressed W against the bank and stayed.
  Water (a column's water block, as `feet_wet` reads it) now
  floats the walker: a block at a water surface is
  standable, and a drop through water is a dive (looking down and swimming;
  run86: the basin is flooded, so the gate is struck from its floor under
  water). Climbing out onto a bank is
  the step-up move, with its jump.

## Found 2026-12-04: a site piece built through the player

The walker frozen at `yard-cp` stood inside a site piece's slab: the piece
was built while the bot's body was in its block, and the dry run had chosen
that very block as the stand. Two rules now:

- **Build and push (replaces "Stand clear", owner, 2026-12-04: "stand clear
  should not be a thing", "it should just build and push player").** F on a
  site piece over the player's body builds it. The walker, finding no room
  where it stands on its next tick, is pushed to the nearest open standing
  spot, sideways or up, whichever push is shortest (`walking::free_standing`,
  `swimming` 6.4), logged `PLAYER_PUSHED` with the distance. The refusal and
  its key `site.stand_clear` are gone.
- **The dry run's stands.** A stand is never one whose body blocks the piece
  fills, and every built piece's filled blocks are solid for the stands and
  routes of the steps after it
  (`a_stand_is_never_inside_the_piece_it_builds_or_one_built_before`).

The walker's footprint rescue (`swimming`, the same date) stays, for saves
like `yard-cp` that already hold a body inside a piece.

## 10b. A dig piece is dug with F and the right tool (owner, 2026-12-04)

The owner: "rock = pickaxe, sand/soil = shovel", and "F should just use
those tools if equipped". Before, F on a shipyard dig piece only marked an
already open cell dug and otherwise said "Dig it with a pickaxe"; the cell
was dug with the mouse.

- **One tool rule.** `pbd_core::inventory::Tool::for_material(material)`: the
  pickaxe for stone, rock and ore, the shovel for everything else (soil,
  dirt, sand, gravel). The bot's `tool_for` and its build step call it; there
  is no second copy. Pinned by `rock_takes_the_pickaxe_and_earth_the_shovel`.
- **F digs with the game's own dig.** Held F on a dig piece whose block's
  tool is in either hand sets `digging::SiteDig` to that hand, and
  `dig_and_place` reads it as that hand's button held: the same break time,
  stroke beat, crack overlay, drops, finds and durable edit as a click, and
  `record_yard_dig` marks the piece dug when the cell clears. No parallel
  dig. An open cell is still marked dug on the press.
- **The wrong tool or none.** The press says `shipyard.needs_shovel`
  ("Needs a shovel") or `shipyard.needs_pickaxe` ("Needs a pickaxe");
  `shipyard.dig_with_pick` is gone.
- **The prompt.** A dig piece is offered as `Act::Dig`, "Dig {thing}"
  (`interact.act.dig`), not "Build".
- **The bot** holds F at the stand with the tool `Tool::for_material` names, the
  input a player now uses, not the left button.


## The pump house works before the yard is finished (owner, 2026-12-04)

The owner: "pump house should totally work without having to finish the
whole thing". Until now the pump house's panel opened only once every
piece of the yard was built (`yard::working`, decision 10), so a yard
with five scaffold bays left could not flood or drain its dock.

What the pump physically does (`dock::act`, `dock::work_water`): it lets
the sea in through the sluices, pumps the basin dry, and opens and shuts
the gate. That needs only three things, and nothing else of the yard:

- the pump house itself;
- the caisson gate, which holds the sea out of the basin;
- every dock wall, which holds the basin's water in.

`dock::pump_ready(pieces, built)` is that rule, one for the panel, the
water's tick and the server. F on the pump house opens its panel once it
holds; otherwise F names the first missing piece: "Build the gate first",
"Build the dock walls first". Keel blocks, rails, the gantry, the office,
the floor and the scaffolding do not stop the pump. The gantry, the
office's ship builder and the coping lamps still wait for the whole yard,
and say how many pieces are left ("5 yard pieces left", `building-planner`,
"Where is the next piece"). Test: `dock::tests::the_pump_works_once_it_
the_gate_and_the_walls_stand`.

## The dock wall's top z-fights the coping ground (owner, 2026-12-04)

The owner, at night at their yard (`yard-cp`, about 45.915 S 3.008 E):
"z fighting", a speckled patch of stone and dark ground where the dock
wall meets the coping.

**Cause.** The coping is dug down to its layer `top`, so the ground's
top there is `layer_altitude(top)`, the bottom of that layer
(`column::layer_altitude`). A dock wall (`cut_yard.rs`, design 10) is
three stepped prisms, and the top step's top was cut at exactly the same
height, `plan_y(cell, top)`, and reaches `WALL_BACK_M` (0.6 m), plus 0.3 m
past each corner, back over the coping cell. Over that strip the wall's
stone cap and the terrain's top face are one plane, up-facing both, and
the depth test picks between them per pixel. Ruled out: the water (the
basin's water stands at sea level, a layer under the coping), the dug
cell's side faces (the wall's face stands 0.05 m or more in front of the
cell edge), and a ghost drawn over the built piece (the ghost is the
site's, and goes when the piece is built).

**Fix, at the source.** The top step's top stands `FLOOR_LIFT_M` (0.03 m)
over the coping ground: the same lift, for the same reason, as the dock
floor's top over the basin's dug floor. The lower steps are unchanged;
the top step is 3 cm taller, which is all that changes in the picture. No
depth bias. Test: `shipyard::tests::dock_wall_tops_clear_the_coping_ground`
(every up-facing wall vertex near the coping height stands over it by
more than half the lift; it fails on the flush top).

## Walking the dock walls (owner, 2026-12-04)

The owner: "walls of ship yard have no way for me to walk on them".

**Cause.** A dock wall (`cut_yard.rs`, `Part::DockWall`) was cut as three
stepped prisms, each a `Solid` and nothing else; the gate likewise one
`Solid`. The walker's one collision path for built pieces (`Meets` in
`walking.rs`, over `PlayerStructures`' `BuildingSolids`, which the bot's
route model `passes` runs too) stands only on a piece's `Surface`s and
treats a `Solid` as a wall with no top: `Solid::holds` lets feet already
at its top through, but nothing ever puts the feet there, and a body over
a solid with no ground under it sinks through it. So the wall's top was
stood on only where the coping's terrain happened to be under the feet:
the 5 cm overhang over the basin, the 0.3 m run past each corner, and any
wall standing over coping ground lower than its top had no floor, and the
walker dropped down its face. The 3 cm lift of the top step (the
z-fighting fix above, `224024b1`) made it worse: the top's solid now
stood 3 cm over the coping ground with only `Solid::holds`'s own 3 cm
allowance and the 1.5 cm contact skin between a walker on the coping and
a refused step. The gate's top was never a floor. Ruled out: the bot's
cell model (`PieceBlocks` walls the basin-coping edge from the floor to
the coping, which is the face; walking along the wall is walking the
coping cells, which it already allows) and `Shape::filled_blocks` (the
walker does not read it).

**Fix, at the source, one path.** Each wall step and the gate is cut as
what it is: a floor at its drawn top (`Surface::Floor`, the top step at
the lifted height), and a solid face up to `TOP_STEP_UP_M` (0.1 m) under
it. The band under the top is a step up, as a terrain ledge is, so a
walker on the coping steps onto the top and off it at the walker's own
climb, and below the band the face is still a wall from the basin. The
mesh is unchanged. Both the walker and the bot's route model read these
pieces through `Meets`, so they agree. No save changes: the cut is
derived from the built pieces.

Test: `shipyard::tests::a_walker_walks_on_the_dock_walls_and_the_gate`
(for every wall: from the coping ground in onto the top, along its length
and back off without being held, standing at the drawn top; the face
held from the basin floor and a metre under the top; the gate's top
stood on and its face held).

## 17. The player pumps the dock out by hand (owner, 2026-12-04)

The owner, 2026-12-04: "need to fix pump house so players can manually pump
out the water themselves". Then, on the pump house panel's screenshot (a
FLOODED dock, "Needs power or a hand at the pump" under its buttons): "also
fix this horrendous ui to proper nineslice scaling".

**What the pump did before (measured on the owner's save `yard-cp`).** The
hand pump of design 16 was built: Drain set the works, and while the panel
was open with F or the Pump plaque held, `run_pumps` took
`hand_pump_cells_per_s` (1.5) cells a second. The save's journal holds the
owner's eight presses of Drain (`rec @p shipyard-dock 1 1 (works:Drain)`)
and one Open, and **not one water edit by the yard's author**: the pump
never took a cell. The hand was only a held button with no beat, no sound,
no motion and no level shown, and only after Drain had been pressed first; a
click of Pump held for one frame moved a fortieth of a cell, and the basin
reads FLOODED until its first cell goes. At 1.5 a second the 350-cell basin
also wanted four minutes of a held key. Nothing in the panel said hold F,
and nothing changed while it was held. The owner could not tell it was
pumping, and it was not, in any way they could see. (The game was running
for the owner's playtest, so the cause is read from the code and the
journal, not reproduced in a bot run.)

**Now, recommendation taken (ask only with screenshots):**

1. **F held at the pump house works the pump by hand.** F on a built pump
   house opens its panel, as before; held on, or held again with the panel
   open, or the Pump plaque held, it pumps. Drain need not be pressed
   first: the first stroke shuts the sluices and sets the works draining,
   the dock's record written as the player's through the durable path.
2. **Strokes on the hammer's beat.** The first stroke lands
   `first_stroke_s` after the press, then one every `stroke_s`
   (`building_planner.ron`, 0.23 s and 0.5 s: the mallet's and every
   hammer's). Each stroke lifts a set volume out over the gate to the sea:
   a basin layer's cells over `hand_strokes_per_layer`
   (`blueprints.ron`, **24**: 50 cells a layer, about 2 a stroke). The
   part of a cell left over carries to the next stroke, so a layer's 24
   strokes lift exactly its 50 cells (`dock::stroke_cells`,
   `dock::stroked`). The 7-deep basin is 168 strokes, about 85 s of F.
3. **The real water.** The cells lifted are the basin's own water cells,
   the top layer first (`dock::pump`, unchanged), written as air in the
   tier the flow sim runs on (`apply_pumped`) and journaled under the
   yard's author (`accept_water_by`), as the powered pump's are. The level
   drops layer by layer through those cells; nothing cosmetic.
4. **The readout.** The panel shows the basin's water in layers, "Water 5
   layers" (`dock.water`, one/other), counted from the cells
   (`dock::wet_layers`), four times a second while it is open.
5. **Refused only for real reasons** (`dock::hand_stroke`): the gate open
   to the sea, which would only refill it, "Shut the gate first"
   (`dock.refused.shut_first`, the panel's own word for the gate); the
   basin already dry, "The dock is dry" (`dock.refused.dry`, which Drain
   also says now). The pump's own readiness (the house, the gate and the
   walls built) still comes first.
6. **Survival.** Each stroke costs `pump_stroke_pts` stamina
   (`survival.ron`, **0.5**), a `Burst::PumpStroke` through the server's
   `survival_act`, as a jump or a throw is. Explorer worlds spend nothing.
7. **The hand rate is gone.** `hand_pump_cells_per_s` is replaced by
   `hand_strokes_per_layer`; `pump_rate` is the powered share alone, and
   the panel's words when draining with nothing at the pump say "Hold F at
   the pump" (`dock.needs_work`). No save changes: the dock's record and
   its `Works` are unchanged, and the preset fields are data.
8. **Flooding is unchanged**: Flood's sluices and the gate as design 16.
9. **Powered pumping comes later.** A water mill or windmill on the
   shafts and gearboxes of `early-power` sets the pump house's share
   (`DockDrives::set_share`, design 16 point 5); nothing feeds it yet.

**The pumping motion is owed, not reused.** The held motions in the game
are a tool's swing (the hammer's strike, the dig strokes), the bare fist's
punch, the rod's cast and the oars' row. None is a hand working a pump
handle: the hammer would show a hammer swung at nothing, the fist a punch.
A pump handle's stroke (both hands down on the handle on the beat, up on
the off-beat) is a new motion, and motion is mocked up beside today's
before the game changes (the `animation` skill). Until then the strokes are
read from the readout and the falling water.

### The panel's 9-slice (the owner's "horrendous ui")

**Found.** The kit's 9-slice is set up as designed: pieces baked for the
whole-number UI scale, corners capped at their native size
(`max_corner_scale` one over the scale), sides stretched along their length
only. But when the window's height crosses a scale step after the panels
are built (a window opened at 900 and maximised to 1440, or moved to
another screen), `ui_kit::follow_window` bakes the kit again at the new
scale and re-slices **only the nodes marked `KitPiece`**. Most panels'
frames are spawned with `kit.nine(...)` alone: their image is the new bake
but their slicer keeps the old scale's margins, so the corners are cut
across the wrong texels, the bevels come out uneven and the rim smears.
Unmarked 9-slices (all shared by the same bug): the pump house and gantry
panel, the boat panel, build mode's hint, the construction site panel, the
craft panels, the forge, the kitchen, the growth tree, the hangar screen,
the join page, the missions panel and mission tree, the pack's panels, the
path picker, the planner, the ship builder, the survival panels and the
death screen, the town plan, and the loading screen.

**Fixed in the shared place.** `follow_window` re-slices every sliced kit
node, marked or not, finding an unmarked node's piece by its image
(`UiKit::key_of`). One change, every panel above.

**The pump house panel itself:**
- the line under the lintel that said "Pump house" again is cut; the
  lintel carries the title (the gantry's when the panel is on it);
- its X sits inside the frame's top-right corner (`menu::lintel_inside`)
  instead of overhanging it. Other panels keep the corner X of
  `stone-and-wood-ui` until the owner says otherwise;
- the four actions sit in two even columns and Pump across both, so no
  plaque is left alone on a wrapped row;
- the frame stays sized to its content.

Proof in the cloud sense (unit and app tests): core tests that a stroke
lifts a layer's cells over its strokes with the carry exact, that the hand
stroke is refused only for an open gate or a dry basin, that strokes drop
the level a layer at a time in the gate's test row and that the shipped
basin is 60 to 120 s at the hammer's beat; the app test that a hand stroke
is refused with the gate open, allowed shut, and that twelve strokes lift
25 cells of the top layer, 24 empty it and the readout falls a layer, under
the yard's author and back after a reload; the desktop tests that strokes
land on the beat and that F or the Pump plaque held is a hand at the pump;
the UI kit test that a rescale re-slices a marked and an unmarked panel.
How it plays and the panel's before-and-after stills are the desktop
session's (the game was open for the owner's playtest while this was
written).

Capture instrument: `--menu pump` (and `--menu crane`) loads a world and,
once it settles, opens the pump house panel (or crane mode) of the shipyard
nearest the eye, for stills only (`desktop/yard_capture.rs`).

## 18. A ship is hammered together in the dock, one layer at a time (owner, 2026-12-05)

The owner: "player still has to go hammer the boat together", then "hammering
boat: 1 layer at a time" and "only when the lowest layer is complete does the
game allow you to hammer the next one".

**How it worked.** Lay down in the builder (`pbd_app::ships::lay_down`) took
the whole bill of blocks from the pack (none in debug mode) and wrote the
finished ship record on the keel blocks at once. Nothing was struck.

**How it works now.** Lay down sets the design out as a ship site
(`pbd_core::vehicle::hex_ship::build::ShipSite`, `pbd_app::ships::set_out`):
the same yard, dock-dry, occupancy and design checks as before, but nothing
taken from the pack. Each layer of the design is one piece:

- **Order.** Layers are struck from the keel up: only the lowest unbuilt
  layer is ever struck (`build::may_strike`), so nothing floats. F aimed at
  any layer of the site works that lowest layer, as F on any cell of a dig
  works the nearest (the owner, 2026-12-05: "instead of this message pop up
  'finish layer below' just build it bro"; the refusal and its
  `ship.site.layer_below` key are gone). Its strokes and the stroke
  feedback land on that layer. Its reach is measured from the eye to the
  nearest of its cells (`ships::strike_target`); out of reach, F says "Too
  far" and the NEXT PIECE tick and the marker point at it. Test:
  `f_on_an_upper_layer_strikes_the_lowest`.
- **Tool.** By the layer's material, as every site piece (`hammers` design
  0): the mallet where most of its cells are stone blocks (a block whose
  recipe's largest input is stone, the ballast), a hammer otherwise
  (`build::layer_tool`); the best unbroken one carried, `hammer::best_striker`.
- **Strokes.** `ships.ron` `build: (layer_strokes: 2, cells_per_stroke: 6)`:
  two strokes and one more for each six cells, times the tool's share in
  `building_planner.ron` (`hammer_strokes`) through `hammer::strokes_for`, on
  the site's own beat (`first_stroke_s`, `stroke_s`) and `StrikeClock`.
- **Materials.** The layer's full bill of blocks, from the yard's supply
  crate first and the pack for the rest (`supply_of`, `split_goods`,
  `take_from_hold`, `take_goods`, free in debug mode), taken on the placing
  stroke only.
- **Shown.** The built layers drawn as the ship's own cells (lit as the
  terrain is); the lowest unbuilt layer in the sites' ready ghost and the
  rest in their waiting ghost, the same materials, dimmed and pulsed with
  every site's. The hammer marker and the compass's NEXT PIECE tick point
  at the lowest unbuilt layer's middle only.
- **Complete.** Striking the last layer removes the site and writes the
  ship's record in the same write (`ships::strike_layer`): the ship enters
  the world as a laid-down one did, resting on the keel blocks, ready to
  float when the dock floods.
- **Not a ship before.** A site is not a `HexShip`: it is not stepped,
  floated, walked as a deck or boarded. **The dock refuses to flood while
  a ship is being built in it** (`dock::Refused::ShipUnbuilt`, "Finish the
  ship first"), the simpler of the two rules (no water round ghosts, no
  half a hull to float). Recommendation taken (ask only with screenshots).
- **Changed mid-build.** Lay down again with a site in the dock takes the
  new design over it (`ShipSite::redesign`): the built layers that the new
  design keeps cell for cell, from the lowest up, stay built; the first
  changed layer and every one above are ghosts again, and the blocks of any
  built layer no longer standing go back to the pack (none in debug mode,
  which took none), refused with "No room in the pack" if they do not fit.
  The same shape as a building-planner site edited mid-build.
- **Durable.** Sites are kept in the ships file beside the ships
  (`ShipFile::sites`, `#[serde(default)]`, skipped when empty), written whole
  with the pack's line through `WorldSave::record_pack` and `snapshot_ships`
  at every set-out and every struck layer. A ships file from before has no
  sites and reads unchanged; a ship already laid down whole in an old save
  stays a ship.

**Why not a planet `Piece`.** Building-site pieces are keyed on the planet's
cells (`Shape`, charted on a `Patch`), and the ship's cells are in its own
frame, turned along the keel line. The ship site reuses the site system's
rules and resources (striker, strokes, clock, goods, supply crate, wear, the
shown stroke, the ghost materials, the markers and the tick) and keeps only
its aim (a ray against its own cells) and its record of its own. The
construction strike runs first; the ship site's strike acts only when no
planet piece is aimed.

Tests: `build_tests` in `hex_ship::build` (one piece per layer, the
order rule, a half-built site is no ship and the last layer makes one, the
bill and strokes, a redesign), `ships::tests` (set out, struck to a ship,
the dock refusing to flood), the locale test. In-game feel for the desktop
session's playtest.

**Built layers are stood on (owner, 2026-12-05: "built ship layers is
missing collision, please let me stand").** The first build drew the built
layers but gave them no collision, so the walker fell through. A site's
built layers are now a deck on the walker's one deck path, the same as a
finished ship's: `ships::move_ship_decks` keeps a `ShipDecks` entry for
every site with a built layer, its solids cut by `cut_deck` from the built
layers only (`ShipSite::split`) in the site's turned frame
(`ships::site_frame`), keyed by a small `SiteDeck` entity. `Meets`,
`WalkWorld` and the bot's route model all read `ShipDecks`, so they agree
with no new path. The ghost layers are not cut, so they are walked
through. When a layer is struck the deck is cut again in the same step.
When the last layer makes the ship, the site's deck stays until the
ship's own deck is in the list at the same frame origin, and both change
over in one step: no gap and no double deck.

Tests: `a_walker_stands_on_a_ship_sites_built_layer_and_falls_through_a_ghost`
(walking) and `a_sites_built_layers_are_a_deck_handed_to_the_ship` (ships).

## The dock's walls hold its water (owner, 2026-12-05)

The owner, at night in their drained basin (`yard-cp`): "water rendering not
working right here", "this area where there's water isn't fully drained",
"the water surface hexes", "also a wall on the shipyard is missing". From the
basin floor: hex-celled water tops overhead, a vertical face of water where a
dock wall should be beside the gate, a flowing sheet over the floor, and the
underwater tint on the lower walls.

**Measured, not guessed: the save's own cells.** The final material of every
basin cell, read back from `saves/yard-cp/edits.v1.log` (read only; the
basin is layers 138 to 144, the sea's first air layer 145):
- the pump took every one of the 350 basin cells (50 cells, 7 layers) to air,
  journaled under the yard;
- AFTER that the water rule wrote water back in: the two seaward basin cells
  of the first row (`1326159394`, `1326159395`) hold falling water (79) from
  layer 139 to 143, and the whole floor layer 138 holds flowing water at
  levels 64 to 71, a slope running away from that corner;
- the cell beyond the row's seaward end, `1326159396`, is not a basin cell:
  it is the coping's corner by the gate (its basin neighbours are not all
  seaward, so the layout makes it coping, not mouth). It was sand; the sea
  reached it, its sand fell (`falling-sand`, `@wsand` edits at layers 138 to
  144) and the rule made it still water from 138 to 143. That is the wall of
  water the owner saw, and the hex tops overhead are the falling cells' and
  its own.

**The cause.** Only the gate's edges were closed to the water
(`dock::closed_edges`). The dock walls (`DockWall`, on each basin-coping
edge) were drawn pieces, but the rule saw open edges there; the coping is the
ground the yard stands on. Where that ground is sand by the sea, it slumps,
the sea stands in the corner cell, and from there it pours round the shut
gate into the basin, faster than a hand pump lifts it. So the basin never
drained there, and the water drawn was real water the rule kept making: the
sim and the mesher were both right about the cells; the cells were wrong.

**Why it looked like a timer** (owner: "must be a timer or something"):
every leaked cell in the log is the flow rule's (`@wwater:flow/0`), none
the yard's; no sluice, tide or reload wrote one. The pump's cells do not
queue the rule (`apply_pumped`), so a drained basin sits still until
something wakes the rule beside the slumped corner (a tier rebuild queues
every edited water cell, or a neighbour's flow), and then the sea comes
round the gate at a cell a tick (one a second).

This is a correctness bug, not a look change: nothing about how falling water
is drawn changes, so the waterfall rule's mockup does not apply.

**The fix.** Every edge round the basin is a dock wall's or the gate's
(`Layout::wall_edges` with `gate_edges`), and each BUILT dock wall's edge
is closed to the water at every layer whatever the works (`dock::gates`
through `dock::wall_barriers`, read from the built `DockWall` pieces, into
the one closed-edge set the rule's `water_sides_of` already reads for the
gate), so a fully built dock with its gate shut is watertight and water
crosses into or out of it only through the gate. A wall not built, or taken
down, is no barrier, and leaks at that edge. The gate's own edges open and close as before. In `yard-cp` the leaked
water then has no source: queued at the build as edited water, the falling
and flowing cells dry by the rule, and the pump lifts what stands.

Proven by `every_edge_round_the_basin_is_a_wall_or_the_gate` (pbd-core: the
two edge sets cover the basin's ring and the wall edges are the `DockWall`
pieces') and `the_pump_house_works_the_dock_and_it_comes_back` (the walls'
edges closed with the gate shut, and still closed with it open). The
underwater tint and the sea's sheet already follow the columns
(`dry-holes`); over a drained basin they were drawing the leaked water.
Stills of the basin before and after are owed by the desktop once the game
is closed.

**After the walls held (owner, 2026-12-05, "water rendering in empty bay").**
The save then holds no water in the basin's own layers (138 to 144 all
air); what is left is real and outside them:
- the sea standing in the coping cells beyond the walls (`1326159396`, the
  `132617986x` row and others, up to the sea's top layer), now held by the
  closed wall edges;
- a few cells the player dug under the dock floor (layers 136 and 137 of
  basin cells), which filled before the walls held and sit under the floor.

The teal sheets standing in the drained basin were the mesher's: it drew a
cell's sides from `sides_of`, which ignores closed edges, so the sea held
behind a wall drew a full water side into the dry basin across the wall,
with the water pass's refraction on it. The mesher now frames a cell with
`water_sides_of` (as the rule does), so no side, corner or top level is
taken across a closed edge (`water_flow::CellFrame`, `drawn_top_m`).
Proven by `water_behind_a_closed_edge_draws_no_side_across_it`.

Build ghosts (owner, the same day: "blueprint not rendering on top of
water pass"): every ghost is `AlphaMode::Blend`, which raises the scene's
alpha over dry ground to the ghost's own, and the water compose takes the
alpha as "water may stand here" (`dry-holes` design 10), so a ghost below
the sea's level over a drained basin was tinted and warped as water. The
terrain writes only nought or one, and a ghost over wet ground leaves one,
so the compose now takes a pixel for wet only where the alpha is whole
(`step(0.999, scene.a)` in `water.wgsl`'s compose): every ghost, site,
ship site, planner or build mode, is seen through air over dry ground and
through the water over wet ground, with no change to the ghosts' own
materials. The teal slabs high over the dock were the ship site's waiting
ghost layers (its mast and sails), in the blueprint tint, not water.

### The gauge and the lever (owner, 2026-12-05)

The owner played the panel (DRAINING, "Water 6 layers", the five buttons,
"Hold F at the pump") and asked for two changes, in the UI only, with no
hand animation: a gauge of the basin's water, and "I need to hold pump to
squeeze the pump down, let go of F for the lever to go up and press F again
to push it down". So the hammer-beat repeat of point 2 above is replaced:

1. **A press-and-release lever** (`dock::PumpLever`, one rule in core).
   F held at the open pump house (or the Pump plaque held) pushes the lever
   down over `lever_down_s`; at the bottom one stroke lands and lifts its
   water. Held on there it does nothing more: the lever is spent until F is
   let go. Let go, it rises over `lever_rise_s` and is armed again, so a
   press before it is fully up pushes down from where it is. The panel's
   F that opened it counts as the first press.
2. **The times in RON** (`blueprints.ron`, recommendation taken, ask only
   with screenshots): `lever_down_s` **0.35**, `lever_rise_s` **0.25**,
   `hand_strokes_per_layer` still **24**. At a steady rhythm a stroke is
   0.6 s, so the 7-deep basin's 168 strokes take about 100 s, inside the
   60 to 120 s asked for; the water per stroke is unchanged.
3. **The gauge**: a column beside the buttons, the kit's `scroll-track`
   well filled from the bottom with its `fill-breath` water fill to the
   basin's wet layers over its layers (`dock::gauge`), in whole native
   pixels (68 px of fill at full), read four times a second with the
   "Water N layers" line, so it falls and rises live.
4. **The lever**: a second `scroll-track` slot beside the gauge with the
   kit's `slider-knob` as the handle, moved down and up with the lever, in
   whole native pixels. No new art: the kit's pieces fit.
5. **The footer** says "Press F to pump" (`dock.needs_work`) when the dock
   drains and nothing works it.
6. Stamina is still one `Burst::PumpStroke` a stroke in Survival.

Tests: core `a_stroke_needs_a_press_a_release_and_a_press` (holding gives
one stroke, a release re-arms, a press mid-rise goes down from there, one
stroke a press-and-release cycle) and `the_gauge_reads_the_wet_layers`, and
the shipped basin's time now from the lever's times; the desktop's
`f_pushes_the_lever_down_and_letting_go_lets_it_rise` (the lever down and
held, then risen, and the handle and gauge at whole pixels).

**A pull drains a layer (owner, 2026-12-05: "each lever pull should drain
a layer").** `hand_strokes_per_layer` is **1**: one full pull, the lever to
the bottom, lifts the basin's top layer, all its cells at once, and the
gauge falls a layer. The 7-deep basin is 7 pulls; the 60 to 120 s target of
point 2 is dropped, and the lever's times (`lever_down_s` 0.35,
`lever_rise_s` 0.25) set only the feel. A pull lifts a layer's worth of
cells from the top down, so after a mill's share has taken part of the top
layer, a pull finishes it and takes the rest from the layer under it.
Survival: `pump_stroke_pts` **5.0** a pull, a hard effort now that each one
moves a layer (recommendation taken, ask only with screenshots). The app
test now has one pull lift the 50 cells of the top layer and the next the
layer under it, the readout falling 7, 6, 5.

## 19. The yard's props unlit at night, the coping lamps dead (owner, 2026-12-05)

The owner, at night at yard-cp (about 46.04 S 2.63 E): "elements not lit:
gate, pump house, workyard, also the lamps are not emitting a light halo
like the torch does". The sandstone coping, the dock walls and the ground by
the lamps take the lamps' light; the gate, the pump house, the office, the
gantry and the keel blocks stay flat dark, and the lamp heads look dead.

**Finding 1: the plot props bake their light from the wrong places.** Every
prop a cut places (the gate, the keel blocks, the pump house, the office,
the hangars' props, and the wall props beside them) is drawn under its
plot's root, which carries `LitByField` and `LitLikeTerrain`, and each mesh
carries a `BakedField`, so it is baked vertex by vertex as a town's outside
is (`field_light::bake_town_outsides`). That bake reads each vertex's
position as planet-local, as a plot's own meshes are. But a prop is one
shared mesh in the prop's own frame (a few metres round its foot), placed
by its holder's transform. So every vertex was baked at `up * ground` for
`up` the direction of a point near the planet's centre: the field read at
scattered places across the world, in no relation to the yard, the same
bake written into the one mesh every instance shares. At night that reads
no sky and no lamp: dark. Fixed by giving each placed prop its own mesh
with its holder's transform baked into its vertices (positions placed,
normals turned by the inverse scale), spawned straight under the plot's
root, so its positions are planet-local as the bake expects
(`builds::placed`).

**Finding 2: the lamps' glass and the windows lose their glow.**
`yard_props::glow_at_night` raises the emissive of the props' plain
`StandardMaterial`s at night. But every one is under a `LitByField` root,
and `take_the_field` swaps it for a field-lit copy made once; and a
terrain-lit mesh's emissive is dropped unless its root carries
`GlowsAtNight`. So the glass never burned. Fixed: the glowing materials
carry their full night emissive from the start, the coping lamps' roots
and the plot props' holders carry `GlowsAtNight`, and the shader burns it
by the night's share (`field_lit.wgsl`), as Metropoline's windows do; the
CPU system is gone. The lamp glass burns at the terrain lanterns' own HDR
glow, `(1.0, 0.80, 0.46) * lamp_glow` (6.0, `config.rs`), so the lite
bloom gives it the same halo a lantern block and a torch's flame have; the
windows keep 2.5.

**The light the lamps cast was already right.** A finished yard's coping
lamps are lamps in the cell light field (`planet_column`, "a finished
shipyard's coping lamp"), which is the light on the coping and the ground
round them. No Bevy point light is added; the fix costs nothing a frame
beyond the props' own meshes, which were drawn before (a few thousand
vertices more memory for the per-instance meshes, baked once).

The gantry and the lamps themselves are drawn on their own roots (they
move, or are placed per frame) and are lit at their bounds' corners, not
baked; the night stills that check them are owed (the build at the time
started on a crash in unrelated in-progress UI work), for the desktop
session.

**The pump's own pictures (owner, 2026-12-05: "needs a custom pump image,
not the scrollbar lol").** The gauge and the lever stop borrowing the kit's
scroll bar. `tools/art/ui_pump.py` draws them as pixel art in the kit's
ramps (STONE, IRON, WOOD, BREATH), with the stone ink for the 1 px outline
and flat tones lit from the top left. They are written at the kit's 8
render px a native px, listed in `assets/ui/slices.json` and in the kit's
`STONE` list so they load:
- `pump-body`, 32 x 48: a cast-iron hand pump banded on a stone plinth,
  its spout to the right and the handle's pin on its cap;
- `pump-handle-up`, `-mid`, `-down`, 32 x 48 on the body's canvas: the
  long oak handle alone, drawn over the body. The panel shows the frame
  for the lever's travel (`handle_frame`): down while F is held, rising on
  release;
- `pump-tank-0` to `pump-tank-7`, 24 x 48: the basin as a stone well cut
  open, a tick on its wall at every layer, and water filled band by band
  from the floor with a bright surface line. The panel shows the frame
  for the wet layers (`tank_frame`).
The basin and the pump sit side by side at native size, left of the
buttons, which are unchanged. The first gauge named `scroll-track`,
`fill-breath` and a stone `slider-knob`, which are not loaded, and the game
panicked at startup (fixed in `f6d68bf1`). So the kit's test that every
piece the code names is in `slices.json` now also requires it in `STONE`
or `OAK`, and `every_pump_picture_is_in_the_kit` checks each pump picture's
name, list and size. Recommendation taken (ask only with screenshots): the
art and its three handle frames.

## 21. The crane carries the builder (owner, 2026-12-05)

The owner, on a sloop site whose mast, yard and sail layers stand far over
the hull: "I can't hammer the mast so there needs to be a way to either:
let player climb masts/sails or use the crane to do it", then "when using
the crane, camera should be hovering over the shipyard so I can use
wasd/shift ctrl", and the keys: F builds with the crane, Tab leaves it.

**What was there.** A ship site is struck one layer at a time from the
keel up (design 18), with F from the eye within the site's reach (5 m).
The hull's layers are stood on, but a mast's layers rise ten to twenty
metres over the basin's floor, above anything the player can stand on, so
the first mast layer could never be struck and the ship never finished.
The gantry crane (design 11) only ran along its rails and its trolley
across, from its panel's four held buttons; its hook hung at one height.

**What changes.**

- **The hook moves up and down.** `gantry::Place` gains `hook_m`, the
  hook's platform above the basin's floor, held between the floor and the
  preset's `gantry_hook_top_m` (20 m) and moved at `gantry_hook_m_s`
  (1.5 m/s) by the lever's new `lift` (`gantry::drive`). The gantry still
  runs only along its rails and its trolley only across the basin's outer
  rows: `Travel::hold` stops all three at their ends.
- **Crane mode.** "Work the crane" on the gantry's panel (F at the
  gantry's lever opens it, as before) switches to a crane view. The
  walker stays where it stood, still and held; it is not carried, so no
  floor moves under it and there is nothing for the walker's collision or
  the route model to meet. (The brief's first shape, a platform the
  walker rides, gave way to the owner's camera: a platform that is a
  walker floor stays a possible later step, on the shared deck path, if
  the owner wants to ride it.)
- **The crane camera.** Hovering above and behind the dock: from the
  gantry's landward end, 14 m over the coping and 12 m back from the
  hook along the rails, looking at the hook. It follows the hook as it
  moves. The mouse turns it within limits: yaw 60 degrees either side of
  down the dock, pitch 25 to 75 degrees down, raw displacement with no
  easing. This is its own camera mode: the first-person rule of raw mouse
  look with no smoothing still holds for the walker's view, and is
  unaffected. Recommendation taken (ask only with screenshots).
- **The keys, through the game's bindings.** A new controls group,
  `crane`, live only in crane mode (`Live::Crane`), so the remap and the
  controls page treat it as every other group: W/S along the rails, A/D
  the trolley across, Shift raises the hook, Ctrl lowers it, F builds,
  Tab leaves. Its readers read the default keys, which the remap sets from
  any rebind. While crane mode is live the on-foot group is not, so W does
  not also walk.
- **F builds at the hook.** F strikes the site's lowest unbuilt layer
  when it is within the site's reach (5 m) of the hook's platform,
  measured from the hook instead of the eye (`gantry::hook_reaches`: the
  height from the platform to the layer's span and the plan distance from
  the hook to the layer's middle). Everything else about the stroke is
  design 18's: the order, the tool from the pack, the strokes on the
  site's beat, the materials from the supply crate and the pack, the
  durable write. Out of reach it says the site's usual "Too far".
- **Tab leaves.** The camera goes back to the walker's eye where it was
  left, looking where it looked. (Not Esc, which keeps opening the pause
  menu, and not F, which builds.)
- **Button prompts.** While crane mode is live, a small group of key caps
  in the HUD's lower left, clear of the compass and the hotbar: the UI
  kit's `key` piece with the bound key's name (`{key:...}`) and a short
  label from the locale: Move, Raise, Lower, Build, Leave
  (`crane.move`, `crane.raise`, `crane.lower`, `crane.build`,
  `crane.leave`).
- **The hook is drawn.** The rope's scale follows `hook_m`, the hook
  hangs at its foot, with the small plank cradle under it lit by the
  field as every yard prop.
- **Survival.** The walker is not carried, so nothing falls. Building
  from the crane costs the stroke's stamina as building by hand does.
- **Durable.** The hook's height saves in the dock's record beside the
  gantry's place (`Dock::gantry_hook_cm`, `#[serde(default)]`, written
  when the crane is left as the gantry's place is). A record from before
  has none and hangs the hook at the top, where it was drawn, so a save
  opens unchanged.

**The bot.** The planner gets a "work crane" move later: where a ship
site's next layer is out of reach of every stand the route model knows,
it plans walking to the gantry's lever, crane mode, driving the hook over
the layer's middle to within reach, F to the layer's strokes, and Tab.
Not in this change; until it lands, a bot building a ship stops at the
first layer out of reach with a `SHOWCASE_STALL` naming it.

**Follow-on: climbing a built mast.** Once built, a mast could be climbed
as the staging's upright ladder is (`Surface::Ladder`, design 20). The
ladder surface is still being landed by its own agent (uncommitted when
this was written), so the mast's ladder is a short follow-on task (21.6),
not this change: a built mast layer's cells cut a `Surface::Ladder` up the
mast's aft face in `deck::solids`, so the walker and the route model
read it through the one deck path.

**Built.** First the core (`97667dee`): the hook's travel and drive, the
reach rule, the preset's two numbers and the record's field. Then crane
mode (`desktop/crane.rs`), with these choices as built (recommendation
taken, ask only with screenshots):
- **The hook's top is 16 m** over the basin's floor, not 20: the baked
  gantry's girders stand 8.75 m over its rails and the rails 8 m over the
  floor, so the hook hangs under the girders. A mast layer up to about
  21 m is in reach.
- **The camera is the architecture view's** (`BuildView`, with a `crane`
  flag so build mode leaves it alone): it eases toward the hook and holds
  the walker's pose, which Tab hands back unchanged. The mouse turns it by
  a right drag, as build mode's does, within the limits above.
- **No new controls group.** The crane reads its keys as their on-foot
  defaults after the remap (W, A, S, D, Shift, F, and Tab, the pack's
  second key), so a player's rebinds hold, and then takes the keyboard for
  the frame so the pack, build mode and the click see nothing. Ctrl is no
  on-foot slot, so it is fixed. The prompts name the key bound in each
  default's place (`crane::bound`). A `crane` group with its own `Live`
  context, rebindable apart from walking, is left for the controls
  page's next change.
- **F from the hook** is `ships::hook_target`: the nearest site's lowest
  unbuilt layer, `Ok` within the site's reach of the platform. The stroke
  is design 18's own (`ship_site::strike` with the crane's F).
- **The hook is drawn at its height**, the rope scaled from the drum to
  it (`dock::HookDrop`). The cradle is not drawn yet: it needs a baked
  model (21.5).

Tests: `the_hook_rises_to_a_masts_layer_and_stops_at_its_ends` (riding
the crane raises the hook to a mast layer's reach, from the floor it does
not), `the_gantry_stays_on_its_rails` (every lever, every place inside
its travel), `the_gantry_runs_its_rails_and_stops_at_the_ends`, and the
dock record's old-save read.
## 20. Climbing out of the basin: the staging's ladder (owner, 2026-12-05)

The owner: "I should also be able to climb out the ladder portion of the
yard too", pointing from the basin floor at the staging: the poles, the
board walks at two heights and the slanted ladders between them.

**What was there.** The staging is the planner's scaffold
(`building::scaffold`), cut once per board walk (`YardPreset::walks`,
every `walk_layers` = 3 from the floor: walks at 3 m and 6 m, the coping
at 8 m). Each walk's cut put its stair ladder (`Surface::Flight`, 0.25 m
rises on 0.22 m runs) off the *same* first bay, from the dock floor up to
that walk. A flight is boxed down to its base, so the 6 m ladder's box
swallowed the 3 m one: only the 6 m walk was reachable, and nothing at all
went from it to the coping, 2 m higher. The dock wall's three steps rise
2.7 m each. The basin could not be left on foot; no ladder in the game was
climbable as a ladder, only walked as a steep stair. There was no rope,
vine or ladder climbing anywhere (searched "ladder" and "climb": the water
climb of `swimming` 4 and the scaffold's flight are all there is).

**What changes.**

- **An upright ladder, `Surface::Ladder`.** A surface that holds no
  floor: its rails' plan line (`at`), the side it is climbed from
  (`face`), its half width, its feet's span (`bottom`, `top`) and the
  `landing` stepped off onto at the top. `Surface::grip` is the one rule
  of who holds it: a body whose feet are within 0.35 m of the held line
  (0.35 m out from the rails), across its width, its feet from half a metre
  under its foot to its top; at the top it is also taken hold of from the
  landing behind it, to climb down. The walker (`walking::ladder_step`)
  and the bot's route model (`WalkQuery::passes`) both ask it.
- **The walker on a ladder.** Moving toward the ladder's face climbs,
  away from it climbs down, at 1.6 m/s: a walker on the ground facing it
  and pressing W walks up it, and one on the landing walking out over it
  goes down it. Held, the body is placed on the ladder each tick, its
  speed nought and counted as standing, so no fall is read off it. At the
  top it steps off onto the landing with the water climb's eased rise and
  step (`Climb`); Space near the top does the same, and Space lower down
  lets go. Going down, it lets go where the feet meet a floor or the
  ground. It works the same from the water: a swimmer pressing toward a
  ladder takes hold and climbs out, which is how a flooded basin, whose
  walls no swimmer climbs, is left.
- **Survival.** Climbing a ladder costs stamina as any climb does
  (`stamina.spend.climb_pts_per_m`): the survival tick counts every metre
  risen on a ladder, where a step up counts only rises over 0.2 m a tick. A
  winded climber (`survival-mode` design 12, `can_climb_out` off) hangs on
  and can only go down.
- **The staging gets one upright ladder, floor to coping.** Off the board
  walks' outer edge of the built bay with the lowest cell
  (`scaffold::staging_ladder_bay`, the one rule the cut and the route model
  read), its rails two poles and its rungs plank, in the scaffold's own
  textures, stepped off onto the dock wall's top behind it
  (`scaffold::staging_ladder`). Each walk's stair ladder now goes off a
  different bay (`scaffold_laddered`), so no flight stands inside another,
  and none off the upright ladder's bay.
- **The bot.** `PieceBlocks` knows the ladder's blocks (over the bay's
  block, up to the coping); the route model moves a layer up or down
  between two of them only where the walker itself says it holds there
  (`passes` asked on one cell, never short-cut by the plan's digs), and
  off the top onto the landing where `passes` says so. So a route out of
  the basin goes up the ladder, and the route model and the walker agree.
  Driving the bot's keys up a ladder (facing it and holding W) is the
  desktop's playtest.

Recommendation taken (ask only with screenshots): one upright ladder per
yard, rather than one per bay; pressing away climbs down rather than
letting go, so a ladder can be gone down at all, with Space to let go.

**One-way platforms (owner, 2026-12-05).** "Like old school nintendo
games, you can jump up and your head would go through a platform but your
feet would land on it." A scaffold's boards (the yard's staging and a
house's scaffold alike) are no longer solids but `Surface::Platform`: a
convex outline and a top. `BuildingSolids::stand_in` takes its top as a
floor within the walker's reach, as any floor, and never as a ceiling,
and it is in no solid, so a body under it walks and jumps freely and its
head passes up through it; feet that come down onto it stand on it, and
walking off its side falls. The route model reads it through the same
`stand` (`WalkQuery::piece_solid`): the platform's block is stood on and
the block under it is open. The walks are 3 m apart and a jump rises
about 2.9 m, so a bay's walks are still reached by its stairs and the
upright ladder; a jump reaches a platform where one stands within it. No
drop-through on a down key (recommendation taken, ask only with
screenshots: the ladder is the way down).

## 21b. Nothing in hand under the crane's view (2026-12-05)

Found in `docs/screenshots/shipyard-day/07-crane-mode-day.png`: crane mode
held the camera over the dock, and the first-person shovel and hand were
still drawn across the right of it. The hold systems (`held::hold`,
`hold_lights`, `hold_weapons`) show the tool whenever the walker is active,
and under crane mode (and build mode) the walker stays active, only its eye
is not the camera.

Fix: `held::put_away_under_view` runs after the hold systems and hides
every held tool, fist, light and weapon while `BuildView::on` (crane mode
or build mode). The hold systems set each one's visibility every frame, so
leaving the view draws them again on the next. Pinned by
`the_tool_is_put_away_under_the_build_view`.

The tall pale-blue upright planes standing in the basin in the same still
are the site's ghosts: the blueprint tint (`ghost_colour`) of unbuilt site
pieces, here the staging's upright ladders that 28f5e4ee added to the yard
(design 20), which the older `yard-cp` save has not built. They are
expected, not a bug, and go once those pieces are built.

## 21c. The gantry stands square (owner, 2026-12-05)

The owner, on `docs/screenshots/shipyard-day/07-crane-mode-day.png`: "The
gantry should be parallel. They shouldn't be out of sync like that", then
"Beam should never be diagonal. No functional reason".

**How it worked.** `Yard::gantry_feet` set each foot on its own rail row
by the plan's `x` (`plan::middle`), interpolated between that row's cells.
The two rail rows are six plan rows apart, and the chart does not lay a
plan row's `x` level across rows on the ground: measured on `saves/yard-cp`
(a test reading a scratch copy), the rails themselves are parallel (0.03
degrees apart) but the feet stood a constant 2.65 m apart along the dock at
every place, so the beam ran diagonally across the basin.

**How it works now.** The gantry is one rigid frame with one place along
the dock. The dock's axis is the two rails' run averaged and laid flat on
the ground (`Yard::dock_axis`). The record's single `along_m` is mapped to
one distance on that axis, between the ends both rails reach, and each foot
is where its rail's polyline crosses that distance (`cross_at`). The beam
then has no component along the axis: square at every place, at the rail
ends, and for every saved place. The dock record already keeps one place
(`gantry_cm`, along and across), never a place per leg or per rail, so old
saves load as they are: their place is clamped to the travel as before and
stands square. No layout or save format changes.

Test: `dock::tests::the_gantry_feet_stand_level_along_the_dock_axis`, on
yards set out in five spots and turns, at eleven places from end to end and
places read from records (one before the hook was kept, one past each end):
both feet within a centimetre of the same distance along the axis, the
beam's cosine to it under 0.001. Still:
`docs/screenshots/shipyard-day/07-crane-mode-square.png`.

## 22. A drained dock stays drained across a reload (owner, 2026-12-05)

The owner: "yard drainage not persistent between save load?" Drained by the
pump house, quit, loaded: the basin full or part full again.

**Measured in the save** (`saves/yard-cp/edits.v1.log`, read only). The
pump's cells are journaled: each drain is a run of `@wyard:building-site/1
<cell> <layer> 0` lines (350 at line 4590, 111 at 5214, 98 at 5461, 350 at
5576), so candidate 1 (the pump not durable) is out, and the dock's record
says `Drain` throughout (candidate 3 out). After three of the drains the
rule, `@wwater:flow/0`, writes water back into basin cells only: 47 cells
at 4946, 50 at 5099, 50 at 5332, 13 floor cells at 5560. The refills at
5099 and 5332 are byte for byte the same 114 lines, each following a drain
and the start-of-session pack lines (5325 to 5331): no play makes the same
114 writes twice. It is the same world built the same way: a load.

**The cause.** A tier's build floods every air cell under sea level the sea
reaches (`flood_from`, `volumetric-water` phase 2), and it reads which
edges water may not cross from `dock::closed_edges()`, a process-wide copy
that only `follow_gates` writes. `follow_gates` runs in `Update`, once the
planet exists. The loading thread builds the world's first fine set before
it, so that build saw no closed edges, or the last world's: the sea walked
through the dock walls into the drained basin as derived water, and the rule
then settled it and journaled the settled water, which is what the next
load reads back. `gate_changed` later closed the edges, but a flood already
made is not undone by closing them.

**The fix.** The closed edges (and the coping lamps) are a function of the
save's records alone, so they are put in place from the save before any
planet is built from it: `dock::prime(&save)` computes them with the same
`gates` the systems use and sets both, called by the loading thread before
`PreparedPlanet::build`, by `rebuild_planet`, and by `create_planet` when
it builds the planet itself. Every flood and every rule tick after a load
then sees the walls. Saves already holding the journaled refill keep it:
the pump drains it again (no save is rewritten).

Pinned by `a_reloaded_dock_has_its_walls_before_the_planet_is_built` (the
reopened save's primed edges are every wall and the shut gate) and
`the_builds_flood_stops_at_a_closed_edge` (the build's flood does not cross
a closed edge into a drained cell, and does without it).

## 23. The mouth's corners, the teal basin, holes under the floor (owner, 2026-12-05)

The owner, on `docs/screenshots/shipyard-day/07-crane-mode-square.png`:
"Missing segment, bottom of yard still teal", then "a problem with ocean
depth" and "You have code that tints underwater blocks". Asked with it: a
drained dock with holes dug under the sea's level, tested as a matrix.

**The missing segment: the mouth's corners.** Retaken from a scratch copy of
`saves/yard-cp`, it is there in today's build. The layout (shipyard.rs
`layout`) gives every edge round the basin to a dock wall or to the gate,
and `every_edge_round_the_basin_is_a_wall_or_the_gate` already held that,
corners included. The gap is in what is drawn: the 10 by 5 basin's seaward
end zigzags (the end cells `(9, 0)`, `(9, 1)`, `(8, 2)`, `(8, 3)`, `(7, 4)`),
and the two outer rows' end cells meet the mouth on a slant, sides 5 and 1,
half a cell BEHIND the gate's face. Those two edges are gate edges, so no
dock wall stood on them, but the gate is one straight slab across the mouth
on the gate cell's side 0 (12.8 m), and it does not reach back to them: at
each corner the stepped wall stopped at the last coping edge and the gate
began half a cell further out, and the ground beyond showed through. The
water was never at fault there: the gate closes those edges for the rule.

The fix: `Layout::corner_edges` is the gate edges whose middle stands
behind the gate's face (two, one each side of the gate's row, mirror images
across it), and the gate's piece, when cut (`cut_yard`, `Part::Gate`),
finds those two edges on the planet from its own cell and the mouth cell
across its face and cuts a dock wall's steps on each, solid and walked on
as any dock wall. They stay gate edges for the water, so nothing about the
rule changes. First tried as two new `DockWall` pieces: piece ids are by
shape, so every yard, `yard-cp` included, gained two pieces left to build,
and an unfinished yard has no pump and no coping lamps (the retaken still
came back dark, the pump refused `WallsFirst`). Drawn with the gate, no
save changes and no yard reopens. Pinned by
`the_mouths_corners_are_the_two_gate_edges_behind_its_face` and
`the_gate_walls_the_mouths_corners` (the gate cut alone holds a walker out
of both corners halfway up the dock, at three turns).

**The teal: the water compose tinting dry buildings under the sea's level.**
Measured on the scratch copy with the pump's instrument (`PBD_DOCK_WATER=1`
logs each working dock's wet cells by layer, from the tier): the basin from
its floor (138) to the sea (145) holds no water; 13 cells in holes under
the floor do (4 at layer 136, 9 at 137), out of sight under the dock's
floor piece. The terrain's own underwater tint
(`planet_surface.wgsl`) already follows the column's own water top
(`column_water_top_m`), so a dry dug column is not tinted. The teal is the
dock's floor and walls, which are a player building's meshes
(`builds::spawn_plot`, field-lit): they write a whole alpha like any opaque
mesh, and the water compose (`water.wgsl`) takes a whole alpha under the
sea's level as "water may stand here" (`dry-holes` design 10, 83792a73) and
fogs it with the sea's depth colour, by depth under sea level. The fix: a
root marked `DryUnderSea` (every player building's) has its field row's
`high.w` one, and `field_lit.wgsl` writes a nought alpha for it, as the
terrain does over a dry column. A known limit, recommendation taken (ask
only with screenshots): a flooded dock's walls under its water lose the
compose's underwater fog, though the water's own sheet still lies over
them. The per-column answer for buildings (a building fragment wet only
where its column holds water over it) is left for when that is seen.

**Holes under the floor: the pump reaches them.** The pump took only the
basin's cells from the floor to the sea, so water in a hole dug under the
floor stayed. `dock::sump_cells` is every basin cell from `SUMP_LAYERS`
(8) under the floor to the floor; the pump takes their water too, after
the basin's (highest first), and the dock does not read dry while a hole
holds water (`dock::with_sump`, full still by the basin alone). Solid
ground there is never touched: only water cells are pumped. In `yard-cp`
the dock's record says `Drain`, so the 13 cells are lifted once the pump
works (a hand at it, or a share).

**Only the dock's own layers are walled (owner, 2026-12-05).** The owner:
"Dock should only block dock area". A built dock wall, and the shut gate,
hold water across their edge only over the layers the dock occupies: the
wall's drawn span, from the basin's floor layer (`YardPreset::floor`) up to
the coping's (`YardPreset::top`, exclusive), as `cut_yard` draws the wall.
Under the floor and over the coping the edge is open ground or water like
any other. Before this, a closed edge held at every layer from the bed to
the sky, so a tunnel dug under a wall could never leak.

It is one structure, `dock::Closed`: a map from an edge (`dock::edge`) to
its layer span (`dock::Span`, half-open), built by `dock::gates` from
`dock::closed_edges` (the gate) and `dock::wall_barriers` (the built walls),
each across `Yard::span` (`dock::dock_span`), a second barrier on the same
edge widening the span (`dock::close`). `dock::crosses(closed, a, b,
layer)` is the one test, a map lookup as the set was. The rule
(`ColumnTier::water_around`), the build's flood (`flood_from`, through the
same grid, seeded after `dock::prime`), the sea's reach (`sea_joined`) and
the mesher (`water_sides_of(slot, layer)`, `CellFrame::at`) all read it, so
all agree layer by layer.

**The rule for holes and the sea.** So:
- a tunnel under a wall, from the sea or flooded ground, below the basin's
  floor, takes the sea in;
- the basin is joined to the sea by it only if the tunnel is opened to it:
  a hole dug through the floor into the tunnel, or a hole straight down from
  the basin at a wall's foot that runs under the wall's span. The rule's
  water does not climb a shaft (Luanti's rule: water comes from above and
  the sides), so the opened basin is joined to the sea, not filled from
  under; the dry check below treats it as the sea's all the same;
- holes in the floor that reach no sea stay dry, and so does anything
  inside the wall's span (the basin's own layers behind the wall);
- holes in the coping under the sea's level fill only if they reach the sea
  some other way.

The pump still drains the holes under the floor (`dock::sump_cells`, 8
layers), but one joined to the sea under a wall refills, and that is right
under this rule. The dry check is honest about it: `dock::Reader::material`
reads a cell the tier has joined to the sea (`ColumnTier::sea_joined_at`,
through what is not solid) as water even when the pump has just emptied
it, so a dock joined to the sea never reads dry and the pump keeps working
it; the way to dry it is to fill the tunnel.

The matrix (`planet_column` water tier,
`a_drained_dock_with_holes_under_the_waterline_keeps_the_sea_out`), each
after the build's flood and 64 ticks of the rule, the walls spanning the
floor's layer to over the coping: floor holes 1, 2 and 3 deep, a hole at
the coping wall's foot, the basin's bottom layer beside the sea wall, a
coping hole under sea level and a tunnel under the coping wall stay dry,
basin and ground alike, with no tint; a tunnel under the sea wall sealed by
a layer of floor fills and the basin is not joined to the sea; the same
tunnel with a hole through the floor, and a hole at the sea wall's foot
under the floor, join the basin to the sea (what the dry check reads), and
the rule's water stands in the ground under the floor only. The same hole with the walls open floods and is
tinted. The span itself: `a_barrier_spans_exactly_its_layers` (pbd-core:
open under the span and at its top, closed across it, either way round)
and `water_behind_a_closed_edge_draws_no_side_across_it` (the mesher draws
the side under a wall's span). The pump's side:
`the_pump_lifts_the_water_in_holes_under_the_floor`. The gate's corner on
the plan is `the_gate_walls_the_mouths_corners`.

Still: `docs/screenshots/shipyard-day/07-crane-mode-fixed.png`, RTX 3070,
from a scratch copy of `yard-cp` (`--walk --menu crane --time 12 --frames
1500`), deleted after.

### 23b. The corner still open in the game (owner, 2026-12-05)

The owner, on `07-crane-mode-fixed.png`: "Corner still missing. Fix it.
This dock is considered finished so that corner should be filled in".

**Measured** on a scratch copy of `yard-cp`, with the gate cut's instrument
(`PBD_YARD_CORNERS=1` logs each corner edge and joint the gate's cut
draws, in its frame) and close stills from the coping
(`--walk --at 46.06 2.68 --yaw 230`, the scratch save's pose cleared so
`--yaw` and `--pitch` apply). The first cut found its corners by laying the
plan's ideal hexes on the plane from the gate's cell, then (first try) the
nearest patch cells: in the game that found none, and laid by geometry
alone the edges stood up to 0.4 m off the real cell corners the side
walls are cut on (the grid's distortion two and three cells from the
gate). The stills showed it: at the SE corner, a slot from the coping to
the floor between the side wall's end and the corner wall, the mouth's
bank (brown earth, dark ground) behind it.

**The fix.** The gate's cut walks the plan from the gate's cell to each
corner's basin cell over the cells' real neighbour lists (the mouth cell
across the gate's face is plan side 0; each step reads the side it came
in by), and cuts the corner wall on the real edge, so it shares its end
exactly with the side wall. The wedge the two walls' backs leave at their
joint, which elsewhere the coping's ground fills but here opens onto the
mouth's bank, is filled with stone to the coping's top. Nothing in the
save changes; both corners of the finished dock are drawn whole. Stills:
`docs/screenshots/shipyard-day/07-crane-corner-fixed.png` (the SE corner
from the coping, continuous stone from the floor to the coping meeting
the gate) and `07-crane-mode-fixed.png` (retaken), RTX 3070.
