# Design: land-transport

## Context

Phase 5 is mass transportation. Its land half is carts and horses, cars and
trains on their tracks (the owner, 2026-11-21: "add cars and cars and carts,
and horses and trains (and tracks) mockups to phase 5"; 2026-11-22: "Roads
and cars mockup?"). It runs on the roads phase 3 builds (`townsfolk` design
10, 10a, 11, 31, 34):

- a road cell is a hex cell 2.833 m flat to flat with a dirt or gravel top;
- where a road climbs, the cell's top is one plane rising one layer (1 m)
  from the middle of the edge it is entered by to the middle of the edge it
  leaves by: 19° straight through (a 35% grade), 22° round a 60° bend;
- a ford dips the road a layer into shallow water on a gravel bed;
- a timber bridge is a plank deck on posts whose top is the road's height;
- lamps stand by the roads near towns.

**Status:** the hand cart and the horse cart are built (decisions 9 to
14, owner 2026-11-22); track, stations and steam trains are being built
(decisions 15 to 24, owner 2026-12-04); cars, trucks and the covered wagon
wait for the owner to ask. The mockup
is M38, `docs/mockups/land-transport.html`. Every choice below that is not
the owner's own word is marked **recommendation taken (ask only with
screenshots)**: CLAUDE.md's rule is that a question goes to the owner only
with something to look at, and the mockup's screenshots are that something
when the owner reviews it.

## Goals / Non-Goals

Goals:
- show every land vehicle the owner named at the game's scale, on the game's
  road cells, beside a 1.55 m townsperson;
- settle the geometry questions a hex world raises for wheels and rails;
- say what is stored, so a cart left on a road is still there next session.

Non-Goals:
- driving controls, gears, fuel, or a vehicle's menu (a later change, after
  the owner picks from the mockup);
- road building by the player (that is `townsfolk` design 31);
- airships, sea ships and sailing (M23, M24, `steer-and-sail`);
- performance: nothing here is measured.

## Decisions

### 1. Scale and look

| Thing | Size |
| --- | --- |
| Townsperson (M5's block head) | 1.55 m |
| Horse | 2.4 m nose to tail, 1.5 m at the withers |
| Two-wheeled cart and horse | 5.5 m; wheels 1.2 m; track 1.56 m |
| Covered wagon and horse | 7.0 m; wheels 1.1 and 0.84 m; 2.5 m to the cover |
| Early car | 3.6 m, wheelbase 2.4 m, 1.6 m wide, 1.9 m to the roof |
| Small truck | 4.9 m, wheelbase 3.0 m, 1.9 m wide, 2.3 m to the crates |
| Tank engine, coach, open wagon | 5.1, 4.6 and 4.0 m; 1.8 m wide; 2.95 m above the rail |
| Track | metre gauge, sleepers 1.8 m, ballast bed 2.2 m wide |

Low-poly, flat-shaded, pixel-textured at 16 px a metre with nearest
sampling, in the ground's palette; no outlines. Every vehicle fits inside
one road cell's width (the widest, the truck, 1.9 m in 2.833 m).

### 2. What a road vehicle needs from a road cell

A road vehicle reads only the road: per cell, its top (flat, or the slope's
plane), whether it is a bridge deck (whose top is then the road height), and
its surface (dirt, gravel, ford) for speed and sound. All of it is CPU
terrain data the road already stores; nothing needs a GPU readback.

- **Slope.** A layer a cell is the steepest road. A horse walks it at about
  70% of its pace; an early car climbs it in low gear at about 60%. The
  mockup slows both on the grade. **Recommendation taken (ask only with
  screenshots):** no road is steeper than a layer a cell, as phase 3 already
  rules; vehicles do not stall on it.
- **Bends.** A road bends 60° in one cell, never more. A vehicle drives the
  bend as an arc from the middle of the cell before it to the middle of the
  cell after it, tangent to both straights: a radius of `W / tan 30° = 4.9 m`
  (twice the 2.45 m arc that fits inside the one cell). The arc passes 0.76 m
  inside the bend cell's centre, so it never leaves the road. When the next
  cell bends too, the arcs halve (2.45 m), which carts and cars take at
  walking pace. A 120° turn in one cell is not a road. **Recommendation
  taken (ask only with screenshots):** wheels follow this arc rather than the
  cell centres, so a road needs no extra bend cells.
- **Inside corners.** A 1.6 m car on the 4.9 m arc puts its inside wheel
  about 0.1 m past the bend cell's inner edge. So the cell on a bend's inside
  must hold nothing taller than a wheel's hub (a wall, a fence, a tree): the
  road builder keeps it clear. **Recommendation taken (ask only with
  screenshots).**
- **Width.** Every vehicle fits in one cell, so two cannot pass. **Recommendation
  taken (ask only with screenshots):** roads stay one cell wide, with a
  two-cell passing place at each roadside lamp on the world's roads between
  towns (`townsfolk` design 34 already spaces those lamps).
- **Bridges and fords.** A bridge deck is the road at its own height, so a
  vehicle crosses it as it crosses gravel; no weight limit in phase 5. A ford
  is driven at half speed by a car and full speed by a horse. **Recommendation
  taken (ask only with screenshots).**

### 3. How a vehicle sits on the road

Every vehicle is placed from points on its path, never from physics on
voxels:
- a four-wheeled vehicle stands on its two axles: yaw from the line between
  them, pitch from their heights on the road;
- a two-wheeled cart points from its axle to its horse's collar, so on a
  climb it tilts with the horse;
- a wagon's front axle turns on its kingpin toward its pole and horse;
- a horse stands on its own two ends, and walks its legs only while it moves;
- wheels turn by the distance travelled; a parked vehicle's wheels stand
  still.

The mockup places vehicles this way; the game does the same in `pbd-core` as
a pure function of the road and the distance along it, so single player and
the multiplayer server agree.

### 4. Track on a hex grid

- **Straights** run from cell centre to cell centre along one of the six hex
  directions, 2.833 m a cell. So every straight lies on the grid.
- **Curves** turn 60° and start and end on cell centres: `k` cells along the
  old heading and `k` along the new one. The chord is then `k·√3·W` at 30°
  to both, so the arc's radius is `k·√3·W`: 4.9 m for `k = 1`, 9.81 m for
  `k = 2`, 14.7 m for `k = 3`. Six curves close a loop; the mockup's loop is
  straights of 10, 5, 5, 10, 5, 5 cells and six `k = 2` curves (147 m round).
  **Recommendation taken (ask only with screenshots):** track comes in
  straights and the `k = 2` and `k = 3` curves; `k = 1` (4.9 m) is too tight
  for a train, and is a road's bend instead.
- A curve does not pass through the cells between its ends at their centres.
  Its cells are those its bed covers, and they belong to the track piece.
- **Switches** (not in the mockup) are a straight and a curve sharing their
  first cell.

### 5. Grades, and the cells under the track

A train cannot climb a layer a cell. **Recommendation taken (ask only with
screenshots):** the steepest track is one layer over six cells (1 in 17,
5.9%); one over eight is the default the track tool lays.

The world keeps whole cells. Track lies on a ballast bed whose top follows
the grade:
- cells under the bed taller than the layer below the bed are **cut** down to
  it, making a cutting one cell wide with the terrace's own cell sides as its
  walls;
- cells lower than that layer are **filled** up to it, making an embankment of
  whole cells;
- the bed's sloped bank makes up the part of a layer between, as a road
  cell's wedge does.

The mockup's loop climbs a one-layer terrace on its south straight and comes
back down on its north: half of each grade runs on a bank over the low ground
and half in a cutting through the high. The cut and fill are terrain edits by
the player (or a town), on the durable path, as a road's are.

### 6. Stations

A platform is a row of cells one layer above the bed, beside a straight. The
hex boundary leaves a gap of 0.4 to 0.6 m to a 1.8 m train, so the platform
carries a timber edge that reaches to 0.2 m. A hut, a bench and two lamps.
**Recommendation taken (ask only with screenshots):** platforms are built on
straights only.

### 7. Light

Everything placed in the world is lit as the terrain is (CLAUDE.md,
2026-11-18): `LitByField` and `LitLikeTerrain` on every vehicle, animal and
piece of track. Lamps on vehicles (a cart's lantern, headlamps, the engine's
lamp, a coach's windows) are lights in the cell light field like any lantern:
a cart in a cutting at night is as dark as the cutting, and its lantern
lights it and the cutting's walls. Headlamps are a cone of 30° to 20 m.

### 8. How vehicles are saved

Following `world-persistence` and `vehicles` (getting out of a vehicle
changes who is in it, never whether it exists):
- **A road vehicle** is a stored record: its ID, its kind, its pose in the
  body's frame (`WorldPos`, f64, frame named), its cargo, damage and owner,
  and the ID of the animal in its shafts, if any. It is written on the
  durable path when it stops, is loaded, or changes hands; not every frame.
- **A horse** stays an animal record (`animal-husbandry`); hitching writes
  both records in one transaction, so neither can be saved half-hitched.
- **A train** is an ordered list of its cars' IDs and its place on its track:
  the track piece's ID and the distance along it. Each car is a vehicle
  record of its own, so a wagon left in a siding is still there.
- **Track and its bed** are stored edits, laid by the player: the pieces
  (straight or curve, start cell, heading, `k`), and the cut and fill as
  ordinary cell edits naming their author.
- Nothing about this changes an existing save's format; it adds record kinds,
  read as absent by an older save.

## Phase 3: hand carts and horse carts (owner, 2026-11-22)

**The owner, 2026-11-22:** "wheeled vihecles will move slower without the
road (like 1/4 speed), we also need to add basic carts to phase 3 as well,
and horse carts too". So the hand cart and the horse cart move from phase 5
to phase 3, beside the roads they run on (`townsfolk` design 39 to 41) and
the town tree that teaches them (`town-missions-tree`, the Carts branch).
**Cars, trucks, trains and track stay in phase 5**, and so do the ridden
horse and the covered wagon: the owner named carts and horse carts, and the
rider and the wagon are mass transport's (recommendation taken, ask only
with screenshots). Decisions 1 to 8 above hold for the carts as written;
what follows adds to them. Shown first in M38 version 2: the Carts and
horses tab marks the hand cart and the horse cart as phase 3, and a new
Road or not tab drives the two carts side by side on a gravel road, a dirt
track and open ground.

### 9. Wheels are slow off the road

Every wheeled vehicle (the hand cart and the horse cart now; the wagon, the
car and the truck in phase 5) moves at its road speed times the factor of
the surface under its wheels:

| Surface | Factor | Why |
| --- | ---: | --- |
| Gravel road (the player's or the world's), a bridge deck, a town's lanes and streets | 1.0 | what a road speed means |
| Dirt track (the world's village roads, a player's old dirt cell) | 0.6 | packed earth, rutted; between gravel and open ground |
| Ford | 0.5 | decision 2's half speed for a car, now for every wheel |
| Anything else: grass, sand, snow, scree, a marked cell not yet paved | 0.25 | the owner's "like 1/4 speed" |

- **The rule is one function in `pbd-core`**, `roads::wheel_factor`, read
  off the road piece (or its absence) under each axle, with the factors in
  `roads.ron` (`wheel: (gravel: 1.0, dirt: 0.6, ford: 0.5, off_road:
  0.25)`). A vehicle with its axles on two surfaces takes the lower factor,
  so a cart half off the road is slowed: the road is worth staying on.
  Recommendation taken (ask only with screenshots) for dirt and the ford;
  the off-road quarter is the owner's.
- **The climb multiplies it**: decision 2's slowing on a layer a cell (a
  horse to about 70%) applies on top, on and off the road.
- **Walking is not changed**: the walker keeps design 10a's gravel 1.15 and
  dirt 1.0. Only wheels read this table. A ridden horse is not wheeled and
  keeps its pace off the road (phase 5).
- **Where the cart cannot go**: a step of more than a layer between cells
  stops a wheel, as a wall does; off the road that is most of a hillside, so
  a cart crosses country slowly and only where it is gentle.

### 10. The hand cart and the horse cart

- **The hand cart**: two wheels, a plank bed with low sides, two handles,
  pulled by the player walking between them. About 2.2 m long with its
  handles, 1.3 m wide, wheels 0.9 m. **Road speed 6 m/s** (the walker's 8
  m/s, slowed by the load), so 1.5 m/s off the road. **Hold: 9 slots** of the
  pack's stacks.
- **The horse cart**: decision 1's two-wheeled cart, its horse in the
  shafts, the player on the seat. **Road speed 9 m/s**, faster than walking
  (the reason to have one), 2.25 m/s off the road. **Hold: 24 slots.**
  Recommendation taken (ask only with screenshots) for the speeds and holds.
- **Built at the workbench**, unlocked by the town tree:

| code | secs | inputs | outputs |
| --- | ---: | --- | --- |
| `wheel` | 4 | 4 planks, 1 iron ingot (its tyre) | 1 wheel |
| `hand-cart` | 6 | 2 wheels, 8 planks, 2 rope | 1 hand cart |
| `horse-cart` | 8 | 2 wheels, 14 planks, 4 rope, 2 leather (the harness) | 1 horse cart |

- **Placed and stored as a vehicle.** A made cart is a good in the pack
  (`hand-cart`, `horse-cart`, stack 1), as the raft is (`river-craft`).
  The place button on dry ground sets it down: it becomes a vehicle record
  (decision 8: its id, kind, pose in the body's frame as a `WorldPos` in
  `f64`, its hold, damage, owner and the id of the horse in its shafts),
  written on the durable path, and the good leaves the pack in the same
  line. Picking an empty cart up (interact, then TAKE UP in its menu) turns
  it back into the good.
- **Using it.** The interact key at the handles takes up a hand cart (the
  player walks it; the camera stays the player's own, mouse look raw as
  ever); at the seat it boards a horse cart. The interact key again lets go
  or steps down. **Letting go changes who is with the cart, never whether it
  exists** (CLAUDE.md): the record stays where it stood, with its hold and
  its horse, boardable by anyone, in every save.
- **The hold** opens with the vehicle menu key (C), beside the pack, as a
  boat's hold does (`river-craft`, M34 version 6). A cart's hold is part of
  its record, so goods in a cart left on a road are there next session.
- **A horse is bought, not tamed** (the owner said "tamed or bought"; the
  game has no horse: `animal-husbandry`'s home roster is the hen, the
  woolback and the plodder). A stable keeper in every town of the larger
  sizes sells horses for 120 coins (`values.ron`; a stable is a role in the
  town's roster, standing at a hitching rail). Buying writes a kept-animal
  record (`animal-husbandry`) of a new species, `horse`, appended to the end
  of the home roster (append-only, as its file requires) with a new status,
  **Bought**, that no wild herd rolls: wild herds are rolled from the
  tameable species only, so every existing world's herds stay as they are,
  animal for animal (a test pins it). A horse is fed and kept like the herd
  (wheat, turnip and turf) and gives leather as the owner asked of horses
  (`small-boats` design 2e). Taming wild horses is left for later, as it
  would change what herds a world rolls. Recommendation taken (ask only with
  screenshots).
- **Hitching.** The interact key with a led horse (it follows after buying,
  as a tamed animal does) at a horse cart's shafts hitches it; both records
  are written in one transaction, so neither is saved half-hitched (decision
  8). Unhitching at the shafts lets the horse follow again, or tie it to a
  hitching rail.
- **Lit like the ground**: `LitByField` and `LitLikeTerrain` on each cart and
  horse; a horse cart's lantern is a light in the cell field (decision 7).
- **Not in phase 3**: passing places (decision 2) wait for the world's
  traffic of phase 5; a phase 3 road has one cart at a time on most of it.

### 11. How the carts are built (written before the code, 2026-11-23)

The owner, 2026-11-22: "Get all these systems in the game". How decisions 9
and 10 go into the code, reusing what the boats already have rather than a
second vehicle system:

- **The surface table** is `roads::WheelFactors` in `roads.ron` (`wheel:
  (gravel: 1.0, dirt: 0.6, ford: 0.5, off_road: 0.25)`), read by one
  function, `roads::wheel_factor(&factors, &[WheelGround])`: the lower of
  the factors under the axles. `WheelGround` is `Gravel`, `Dirt`, `Ford`,
  `Bridge`, `Town` or `Off`; a bridge deck and a town's lanes read 1.0. The
  app reads it off the road cell under each wheel (the world's roads and the
  player's own cells in `RoadNet`, which is where the paved cells of
  `townsfolk` design 40 land) and a town's footprint (`ground::cleared`).
  The walker's own road speed (design 10a) is untouched.
- **A cart is a vehicle record in the journal**, kind `cart`, schema 1, its
  id from the fleet's own counter (`Fleet::next_id`, which every cart id
  keeps it above), so ids never collide with a boat's and **the hold is the
  boats' own `hold` record** keyed by that id, moved by the pack's own
  clicks under C. A boat's hold keeps its ten slots; a hold now has the size
  its vehicle gives it (9 for a hand cart, 24 for a horse cart), and an old
  ten-slot record reads as it did. The cart record's body is its kind, its
  frame (`planet:0`), its pose in the body's frame in `f64` (a point and a
  heading), its owner, its damage and the id of the horse in its shafts.
  Setting a cart down writes the record and the slots without the good in
  one line (`store_with_hands`), and taking it up writes the slots with the
  good and the record marked taken in one line: neither can be half done.
  The cart's own whole-file `vehicles.ron` is untouched, so every save's
  craft read and write exactly as before.
- **Hitched is the cart's record alone**: a horse is hitched when a cart
  names it. So hitching is one line and cannot be saved half-hitched
  (decision 8's "both records or neither" holds because there is one
  record to write). The horse's own animal record keeps its life; a
  hitched horse is drawn in the shafts, not by the farmyard, and when it is
  unhitched its record's home becomes the cell beside the cart and it
  follows again. Unhitching never ends or drops the animal.
- **Stepping is kinematic**, in `pbd-core` (`vehicle::cart`): a cart has
  no hull, and is not stepped by the boats' rigid body. Its pose is a
  body-local `f64` point on the ground with a heading, like the townsfolk
  (`townsfolk` design 25), its up taken in `f64` before any cast; a step
  moves it along its heading at its road speed times the wheel factor, and
  the app stands it on the same ground query the boats use (`ground_under`).
  A step of more than a layer stops it, as a wall does.
- **The hand cart is pulled on foot.** F at its handles takes them up: the
  walker walks as ever, its camera its own and its mouse look raw, its pace
  held to the cart's road speed times the factor, and the cart follows a
  handle's length behind. F again lets go: the record stays where it
  stands, with its hold.
- **The horse cart is driven from its seat.** F at the seat boards it: the
  walker is carried on the seat with the walking camera (raw look), and W
  and S drive the horse on and back, A and D turn it. F again steps down
  beside it. Without a horse in its shafts it does not move.
- **The horse is a new species, appended** to the home roster with a new
  status, `Bought`, and a new body plan, `Horse`. Wild herds are rolled
  from every species but a bought one, so the existing worlds' herds stay
  animal for animal (a test pins every square). A bought animal is a kept
  animal record with `via: Bought`; its record reads in every older build's
  fields at their defaults. The town's trader sells it for 120 coins
  (`values.ron`), written as the animal and the purse in the store; the
  stable keeper of decision 10 waits for the townsfolk's roster to have
  one (recommendation taken, ask only with screenshots).
- **Models** are built in code as shaped forms, never boxes left as parts:
  a wheel is a hub, spokes and a rim swept as one ring with a bevelled
  tyre; a bed, its sides, the shafts and handles are bevelled timbers
  meeting with chamfers; the horse is one lofted body whose neck, head and
  legs are swept out of it with tapering sections, in the game's blocky
  low-poly look. Each carries `LitByField` and `LitLikeTerrain`. Wheels
  turn by distance over their radius, and the horse walks by the
  `animation` skill's rule: its gait phase advanced by ground distance over
  its stride, so its feet do not slide.
- **The town tree's events**: placing a cart raises `Place` with the
  cart's code; the hitch raises the tree's `hitch` (`horse`); metres moved
  with something in the hold raise `haul` (`cart`) and metres on road cells
  raise `Travel` (`cart-road`). Where the tree has not added a kind yet,
  `carts::missions` holds the function it calls.

### 12. Textured and smooth: the carts, the horse and the herd (2026-11-23)

The owner, on the captures of decision 11: "Make sure things have
textures", then "I didn't like flat shaded crap". CLAUDE.md now says it
for every model ("Every model is textured").

**Audit** (phase 3's meshes built in code, and what they stand beside):

| Mesh | Today | Change |
| --- | --- | --- |
| Hand cart and horse cart: bed, sides, seat, shafts, handles, axle | flat vertex colour on a white material, every face flat-shaded | the settlement `timber` texture (grain along each piece, `repeat_m` 1.0 from the manifest), oak and pine as a tint of it |
| Wheels: rim, spokes, hub | flat colour, 16 rim segments, flat-shaded | rim and spokes in `timber` (grain along the rim and each spoke), the tyre and the hub's bands in `iron`; 24 rim segments; hub and spokes smooth round, the rim's chamfers kept as creases |
| The horse | flat colour, every face flat, 10 sides round | one smooth-shaded lofted form with more rings and sides, in the new `coat` texture (below) tinted by its genome's colours |
| The herd: meadow hen, woolback, plodder | boxes of flat colour, with its pattern and eyes as boxes stuck on (a primitive by CLAUDE.md's rule) | rebuilt as lofted forms of the horse's family (animal-husbandry design 16), smooth-shaded and in the `coat` texture |
| The pen, fences, incubator | settlement textures since animal-husbandry design 14 | none |
| The player's door, frame and leaf | `door` and the piece textures (player-building B8) | none |
| Townsfolk | their own texture atlas | none |
| Survey stakes | not in the game yet (the paving work builds them) | the paving change takes them in the settlement textures |

Out of phase 3 and left as they are, listed so they are not lost: the wild
critters (`critters.rs`, flat colours), the fishing bobber and line
(`fish.rs`), the farm's flat-coloured markers (`desktop/farm.rs`).

**Textures.** Wood and iron are the game's own: a cart is three meshes,
one per material, `timber` and `iron` from `textures/settlement`, sampled
nearest and repeated at the manifest's `repeat_m`, so a cart's timbers show
the grain at the size a town's beams do. Each lofted piece lays its UVs by
metres: across its section by the section's perimeter, along it by its
length, so the grain runs along every board, spoke and shaft and round the
rim. Nothing fits a hide, so a new texture is drawn: `coat.png`, a strip of
32 px tiles (short hair, long hair for a mane and tail, hoof horn, feather,
fleece, bare skin), drawn by `tools/art/coat_texture.py` (`--check` holds
the file to the script) with its manifest row. Its tiles are light neutral
tones with the detail painted in (hair strokes along the body, a darker
underside, horn bands, feather scallops, wool curls), and the animal's
colours from its genome tint it as vertex colours: a coat's variation tints
its texture, it never replaces it. On a lofted part the tile is laid once
round the section and repeats along it at square texels, so a hen and a
plodder show the same size of pixel for their size.

**Shading.** A lofted form shares its vertices round each ring and along
the loft, with normals averaged from the faces about them, so the light
rolls round a barrel, a neck, a leg or a hub. Hard normals stay only at
real creases: the chamfered edges of every timber and board, a loft's cut
ends (a hoof's sole, a timber's end grain). Rings are interpolated along a
smooth curve (Catmull-Rom through the authored rings) where a silhouette
bends, so a back, a neck and a belly read as curves.

**Drawing only.** No record, rule, config number or save changes. The
textured pipeline is the pen's (positions, normals, colours, UVs on a
textured `StandardMaterial`), already built behind the loading screen; the
herd's prewarm template is drawn textured too.

### 13. A plodder pulls the cart (owner, 2026-11-23)

The owner: "Also update horses - plodders like your carriage". **My
reading, recommendation taken (ask only with screenshots):** a tamed
plodder of the player's, the game's existing draft beast, may be hitched to
the horse cart as the bought horse is, and the horse is brought up to the
same quality as the plodder so the two read as one family of models.

- **Who may be hitched** is a short list in `pbd-core`
  (`vehicle::cart::PULLERS`: `horse`, `plodder`), found by species id in
  the home roster. Hitching takes the nearest kept animal of either within
  reach of the shafts, by the same one-record hitch (the cart's record names
  the animal), the same seat and the same `hitch` mission event.
- **Its speed is its own:** `vehicles.ron` `carts.plodder_mps`, **6 m/s**
  on gravel, two thirds of the horse's 9, the factor of decision 9 on top
  (1.5 m/s off the road). A cart reads the species of the animal its record
  names (the animal's own record) when it is driven, and takes the lower of
  the cart's road speed and the puller's. The horse stays the faster beast.
- **Saves:** nothing new is written. A cart record names an animal id as it
  always did, so an old save's cart and horse read exactly as before, and a
  plodder hitched in a new build reads back as a plodder. A missing
  `plodder_mps` in an older `vehicles.ron` takes the default.
- **Drawn** in the shafts by its own form (the plodder's), walked by its
  gait over its stride as the horse is; its name in the messages is its
  species' ("Plodder hitched").

### 14. Riding a plodder or a horse (owner, 2026-11-23)

The owner: "You should also be able to ride plodders as well". Riding was
phase 5's (ridden horses with the wagons); this pulls riding a kept plodder
into phase 3, and the bought horse with it (recommendation taken, ask only
with screenshots).

- **Mount: F on a kept plodder or horse of the player's** that is not in a
  cart's shafts, within 2 m. The prompt reads "Ride Plodder". It ranks
  after Collect and Feed (food in hand still feeds, a full pail is still
  taken) and before Let stay and Lead, so for these two species F rides
  rather than leads: a rider brings the animal where it is wanted (to the
  shafts, to a pen) and steps down there. **Dismount: F again** ("Get off
  Plodder"), ranked first with letting go of a cart. Getting off changes who
  is riding, never whether the animal exists.
- **A hitched animal cannot be mounted** until it is unhitched (the cart's
  record names it), and **riding never counts as hitching**: no `hitch`
  event, no cart record. A ridden animal cannot be hitched: it is not in the
  yard while ridden, so the shafts do not find it.
- **Moving.** W and S ride on and rein back, A and D turn, Shift runs. The
  camera is the walker's own, at the rider's eye on the animal's back
  (`eye_m` above its withers), mouse look raw as ever with no easing; the
  turn the animal takes carries the view round as the cart's seat does.
  The ride is kinematic in `pbd-core` (`vehicle::ride`), like a cart: a
  body-local `f64` point on the ground and a heading, eased to the asked
  speed at `accel_mps2`, stood on the ground query the carts use. An animal
  is not wheeled, so decision 9's surface factors do not apply; instead **a
  rise of more than `max_step_m` (1.1 m, one layer and a little) between
  steps refuses**, as a wall does, and it stands where it was.
- **Speeds** (`vehicles.ron`, `riding`): the species' `walk_mps` and
  `run_mps` in `husbandry.ron` are how each moves on its own and are slower
  than the walker's 8 m/s, so ridden speeds are their own rows. **Plodder:
  walk 3 m/s, run 6 m/s** (its pace in the shafts, decision 13); **horse:
  walk 4 m/s, run 12 m/s**, faster than the walker's 8 and slower than its
  sprint's 14 (recommendation taken). Turn 1.6 rad/s for both, accel 3 m/s^2.
- **Drawn** by the species' own form (animal-husbandry design 16), its gait
  phase advanced by distance over its stride so its feet never slide, a
  bridle-less saddle blanket painted on its back as a tint of the coat's
  vertices. The rider is the walker, seen from its own eye; the walker has
  no body drawn in first person, so there is no rider mesh to pose (a
  third-person rider waits for the townsfolk's body kit to carry one).
- **Saved on the animal's own record**: mounting writes its record with
  `ridden: true` (one line, a new field read as `false` from every older
  record), and getting off writes `ridden: false` with its home the cell it
  stands on. A save therefore never holds half a mount. **A reload while
  mounted comes back dismounted beside it**: on opening, an animal whose
  record says ridden is written back unridden with its home the walker's
  cell, and stands beside the walker, following (recommendation taken).
- **Missions:** a `ride` event (metres ridden, `ride` key) is raised so a
  town mission can count it; no mission is added to the tree now.

## Track, stations and steam trains (owner, 2026-12-04)

**The owner, 2026-12-04:** "next up train stations, train tracks, advancved
smelting, steam power, and coal power", then "implemenrt it", and the
correction: "no electrical stuff yet, still mechanical, but steam adds a
layer of efficiency to that which is dependent of water or wind".

What is the owner's: train tracks, train stations and the trains on them
are built now, and nothing about them is electric. **Everything else in
decisions 15 to 24 is recommendation taken (ask only with screenshots)**:
every rule, number, name and recipe. Cars, trucks and the covered wagon
stay where they were, waiting for a request. Steam, coal power and advanced
smelting are `steam-and-coal-power`, written the same day by another
session; decision 20 uses its fuel rule and adds none.

### 15. Not gated, and not electric

`steam-and-coal-power` design 1 keeps `phases.ron` at `now: 4` and leaves
steam ungated, because `now: 5` would offer the dynamo, wires and motors
the owner has said are not yet. Track and trains follow it: their recipes
are offered in a build that plays phase 4, and nothing is added to the
gate's `later` list. No recipe here takes copper wire, a dynamo or a
motor. There are no electric signals, lamps or powered rails: a station is
lit by the lantern blocks the game has, and the engine burns coal.

### 16. Track on the planet's own cells

Decision 4 drew track on a flat hex grid. The planet is a Goldberg sphere:
its cells vary about 9% in size and twelve are pentagons, so "k cells
along one of six headings" cannot be laid as fixed pieces. The same curves
come out of a rule on the cells:

- **A track is a chain of cells**, each across a side of the one before
  it. Its centre line runs through the cell centres.
- **At each cell the line goes straight on or bends 60 degrees.** Straight
  on is the side opposite the one it came in by (the neighbour whose
  centre is nearest the heading); a 60 degree bend is the side next to
  that. A sharper turn is refused. **A pentagon is refused** (it has no
  opposite side); the track goes round it.
- **Bends stand at least four cells apart**, and at least two from an end
  of an open track. Each bend is then rounded by an arc tangent to both
  straights that starts `k` cells before the bend cell and ends `k` after,
  with `k` the most the straights on both sides allow, up to 3: decision
  4's `k = 2` (9.8 m) and `k = 3` (14.7 m) curves, laid without choosing a
  piece. The arc leaves the bend cell's centre by about 1.5 m, so the bed
  runs over the cells inside the bend, as decision 4 says a curve does.
- **A loop closes** when the next cell is the track's own first cell and
  the two turns at the join pass the same rules.
- **No switches yet.** A track is one line or one loop. A siding is a
  second track. Decision 4 left switches out of the mockup; they wait for
  one.
- **No signals.** One train is driven at a time by a player on its
  footplate, and trains on one track stop short of each other.

**Laying it.** `rail-track` is a good (stack 64). The place button with it
in hand, aimed at dry ground: a cell across a side of a track's end
extends that track; a cell next to no track starts a new one. A cell that
holds track already, a wet cell, a pentagon, a turn too sharp, a bend too
soon and a bank too high (decision 17) are each refused with a short
line. The dig button held on a track's end cell takes that cell up and
gives the good back; a cell a car stands on is not taken up.

**The record.** `rail-track <id>`, schema 1: `base` (the index of its
first cell, so a cell added at the start does not renumber the others),
`cells` (keys, in order), `tops` (each cell's ground over the sea, m, as
it was when laid), `closed`, `gone`. Ids count up from 1 past every id the
records have held. A place on a track is `u`, a cell index with a
fraction: it stays true when the track grows at either end.

**Drawn** as a span generated in code, as roads and bridges are
(CLAUDE.md lists rails and cart track among what is generated): a ballast
bed 2.2 m wide in `gravel`, sleepers 1.8 m in `timber` every 0.7 m, two
rails a metre apart in `iron`, their running faces smooth along the
curve. One mesh set a track, rebuilt when it changes, its root carrying
`LitByField` and `LitLikeTerrain`. A buffer stop (baked, decision 21)
stands at each end of an open track.

### 17. Grades: the bed banks up, the player cuts

Decision 5 had the track tool cut and fill terrain cells. Built instead:

- **The rail's height is derived** from the stored tops: the lowest line
  that is nowhere under the ground it was laid on and nowhere steeper than
  one layer over eight cells (decision 5's default; one grade, not two):
  `h(i) = max over j of (top(j) - |i - j| / 8)`.
- **The bed makes up the difference** as a ballast bank under the
  sleepers, up to `max_bank_m` (3 m). A lay that would need a higher bank
  anywhere is refused ("Bank too high").
- **A cutting is dug by the player** with the game's own digging before
  the track is laid through it. Nothing is cut or filled by the track
  tool, so laying track never edits terrain, and taking it up leaves the
  ground as the player made it.

So a one-layer terrace is climbed on an eight-cell bank, and a hill is
crossed by digging a cutting first. Decision 5's embankments of whole
filled cells are not built.

### 18. Stations

- **A platform is ground beside the track.** A cell across a side of a
  straight track cell whose top stands 0.6 to 1.4 m over the rail there is
  a platform cell. The track's span draws the timber edge of decision 6
  along it, reaching to 0.2 m from a car's side. The player builds the
  platform itself from any blocks, a layer over the bed. Platforms are on
  straights only (decision 6).
- **The station house is a building-planner preset**, `station`: timber,
  a gable roof, two doors, four windows, slots for two benches and a
  table, at the planner's three sizes. It is drawn, set out and built
  piece by piece as every preset is (`building-planner`).
- **Its lamps are lantern blocks**, set by the player. Nothing electric.
- **A station does nothing to a train.** A train may be boarded, loaded
  and stoked anywhere it stands; the platform is where that is level with
  the door. Named stops and timetables wait for worked trains (hired
  crews are the roadmap's later).

### 19. The train

- **Three cars**, each a good (stack 1) set on a track with the place
  button aimed at it: the `tank-engine` (5.1 m), the `coach` (4.6 m) and
  the `wagon` (4.0 m), decision 1's sizes. Set down within reach of a
  standing train's end, a car couples to it; elsewhere it stands as a
  train of one.
- **Records** (decision 8): a `train <id>` holds its track, its place `u`
  (its front), which way it faces along the track, and its cars in order
  from the front, each with its id, its kind, whether it is turned round
  and, for an engine, its tender. A car has no record of its own (decision
  25). Car and train ids come from the fleet's counter, so a wagon's hold
  is the boats' and carts' own `hold <id>` record. Setting a car down
  writes the train and the slots without the good in one line; taking it
  up writes them back in one line.
- **Holds**: a wagon 24 slots, opened in the pack beside it as a cart's
  is. A coach and an engine have none.
- **Boarding.** F at the engine's cab takes the footplate (the prompt is
  "Drive Tank engine"); F at a coach boards it as a passenger. The walker
  is carried, its camera its own and its mouse look raw. F again steps
  down beside the car. Stepping down changes who is aboard, never whether
  the train exists.
- **Driving.** From the footplate W opens the regulator forward and S
  back; with neither the train slows to a stand. Its speed eases to the
  regulator's share of its top speed, 12 m/s on the level, less 4% a car
  behind the engine (never under half) and times 0.6 up a grade. It needs
  steam (decision 20): with none it rolls to a stand and the line reads
  "No steam". It is kinematic, in `pbd-core` (`rail::train`): a pure
  function of the track, the place and the time step, so single player
  and a host agree.
- **Ends and meetings.** A train stops with its end car at an open
  track's buffer stop. Run into a standing train on its track, it stops
  and **couples** to it. F at the gap between two cars of a standing
  train **uncouples** there: one record becomes two in one line.
- **Taking a car up**: the dig button held on the end car of a standing
  train, its hold empty and nobody aboard. An engine taken up loses the
  fire and water in its tender.
- **On the car's own wheels**: each car stands on two axle points on the
  line, its yaw and pitch from the line between them (decision 3), so it
  leans into a grade and swings through a curve. Wheels turn by the
  distance run, by a transform on each wheel's own mesh.

### 20. Steam: the other change's rule

`steam-and-coal-power` design 2 is the one fuel rule
(`pbd_core::steam`): the fuels' heats in `steam.ron` (log, charcoal,
coal, coke), a bucket of water worth `bucket_s`, and `steam::Tender`,
fire and water kept as seconds from a checkpoint with `tender.fuel_s` and
`tender.water_s` as the most it holds. A locomotive's tender is that
`Tender`, stored in its train's record; this change adds no fuel, no heat
and no number of its own.

- **Stoke**: F at the engine with a fuel in hand puts as much of the
  stack as the firebox takes in it
  ("Stoke Tank engine"). **Fill**: F with a `water-bucket` in hand pours
  it in and gives the `bucket` back. Each is one stored line, the train
  and the slots together.
- **It steams while it has fire and water**, and the fire burns whether
  or not the train moves, as that design says of every boiler: world time
  only, so nothing burns while the game is closed (CLAUDE.md).
- A water crane and a coaling stage at a station wait for the aqueduct
  feed that design names as the later answer to buckets.

### 21. Models

Baked by `tools/art/rail_models.py` into
`assets/models/props/rail_props.glb` with its table `rail_props.ron`
(`--check` holds the files to the script): the tank engine's body after
M38's `locoCar` (the boiler, smokebox, chimney and dome turned and
smooth, the tanks, cab and frames chamfered blocks grown into each
other), the coach, the open wagon, a driving wheel and a carrying wheel
as their own meshes (so a wheel turns by its transform), and the buffer
stop. Textured from the settlement set (`iron`, `plank`, `boards`,
`timber` and M38's paints `lt_*`), sampled nearest, the spokes, bands and
panel lines painted in the texture. Each car's root carries `LitByField`
and `LitLikeTerrain`. The engine's lamp is not lit yet: a carried light
in the cell field waits with the cart's lantern (decision 7).

### 22. Recipes and goods

At the workbench. No recipe takes nails or anything electric.

| code | secs | inputs | outputs |
| --- | ---: | --- | --- |
| `rail-track` | 6 | 2 iron ingot, 2 planks, 2 gravel | 4 rail track |
| `rail-wheel` | 6 | 2 steel ingot | 2 rail wheels |
| `wagon` | 10 | 4 rail wheels, 12 planks, 4 iron ingot | 1 wagon |
| `coach` | 12 | 4 rail wheels, 16 planks, 4 iron ingot, 2 glass | 1 coach |
| `tank-engine` | 20 | 6 rail wheels, 8 steel plate, 8 iron ingot, 1 steam boiler, 4 planks | 1 tank engine |

The engine takes the `steam boiler` block of `steam-and-coal-power`
design 4: a locomotive is a boiler on wheels. The cars are made, not sold
by a trader (as the carts are). Values in `values.ron` by their inputs.

### 23. Saves and multiplayer

- **Two record kinds are added** (`rail-track` and `train`, each
  schema 1; decision 25) and nothing else. No block, no material code, no
  generation change, no generator version, no change to any record a save
  holds. A save from before them holds none and opens unchanged, and a
  record a later schema wrote is left in the save as it was.
- **No protocol change** (12 stays). Every change is a record written
  through the save's one durable path, by the rules in `pbd-core`
  (`rail`), run by the host. A moving train is written when it comes to
  rest, as a cart is; showing a train in motion to a joined player is
  left for the multiplayer session, with the carts' same gap.
- **All positions are body-local `f64`** with the frame named, up taken
  from the point before any cast; the app's file is on
  `tests/origin_guard.rs`.

### 24. Missions

A Rail branch (lay track, set an engine on it, raise steam, drive, haul
a load) is not written into the tree in this step: the Steam branch it
would hang from is being added by the other session the same day, and
the two would edit one file's append-only ids at once. The events it
needs are raised now (`Place` with `rail-track` and each car's code,
`Travel` with `train`, `haul` with `train`), so the branch is config
only when it is added.

### 25. As built (2026-12-04)

Where the code departs from decisions 16 to 24. Each is recommendation
taken (ask only with screenshots).

- **Cars live inside the `train` record.** Decision 19 first gave each car
  a `rail-car` record. A car is never anywhere but in one train, so one
  record is one truth: coupling writes the joined train and then marks the
  other gone, uncoupling writes the rear and then the front, both in one
  stored line. Read back, a car named by two trains (a line cut short) is
  kept with the longer and dropped from the other, so no car is lost or
  doubled. The record kinds are `rail-track` and `train`.
- **`u` is the train's front**, not its middle: a car coupled on behind
  does not move it.
- **The arcs are tighter than decision 4's.** Measured on the laid line, a
  bend with two cells of straight either side rounds at about 7.7 m, not
  the 9.8 m of a regular hexagon: the planet's cells are a little under
  the mockup's flat grid at the test site, and the arc is fitted inside
  the straights it has. The rule (60 degrees, four cells apart) is as
  written; the core test pins the measured radius.
- **Track is taken up with `rail-track` in hand**, the dig button held one
  second on an end cell. With anything else in hand the dig button digs
  the ground as it always has. While the look is on a car, or track is in
  hand and the look is on a track's end, the railway claims the button
  (`RailClaim`) and the ground under it is not dug.
- **Closing a loop takes no good and opening one gives none**: the join is
  between two cells that both hold track already.
- **Two tracks whose ends meet are not joined.** A track grows only from
  its own ends; a second track laid up to it stays a second track.
- **A whole track is one span**, built again when the track changes.
- **A rider stands in the car** (on the footplate, the coach's floor, the
  wagon's bed), carried with it. The cars are solid bodies drawn from
  outside, so the view from inside a coach is through its back faces.
- **The coach is painted in M38's `lt_oxide` and `lt_canvas`.**
- **No smoke, sound or lit lamp yet.** No Rail mission branch (decision
  24). A train is not shown moving to a joined player (decision 23).
- **`rail-track` stacks to 64**, as the other building goods do.

## The rest of the railway (owner, 2026-12-05)

**The owner, 2026-12-05:** "Build the rest of train stuff." Then, the same
day:

- "3 types of train cars: freight, passenger, locomotive";
- "Locomotives require a coal cart to shovel fuel into the loco";
- "Tank engine is a better name sorry".

What is the owner's: the list decision 25 left unbuilt is built now
(joining tracks, smoke, the lamp, sound, the Rail missions, a moving train
seen by a joined player); there are exactly three kinds of car; a
locomotive is fed from a coal cart; the locomotive is called "Tank engine".
**Everything else in decisions 26 to 34 is recommendation taken (ask only
with screenshots)**: every rule, number, key and name not quoted above.
Switches and signals still wait for a mockup (task 3.11). Nothing here is
electric, and `phases.ron` stays at `now: 4`.

### 26. Three cars, and their names

The three built cars are the owner's three: the wagon is the freight car,
the coach the passenger car, the tank engine the locomotive. No fourth
kind is added. The names the player reads are "Freight car", "Passenger
car" and "Tank engine" (the owner's correction keeps the engine's). Only
locale text changes: the goods' codes (`wagon`, `coach`, `tank-engine`),
the `CarKind` names in a `train` record and the recipes' codes stay as
they are, so no save changes.

### 27. The coal cart

- **A coal cart is a freight car coupled next to the tank engine with fuel
  in its hold.** It is not a fourth kind and has no model of its own: the
  open wagon, as baked, with its hold's goods. (A baked heaped-coal look
  for a wagon that holds fuel is left for the desktop session to ask for
  with a screenshot.)
- **Fuel reaches the firebox only from it.** On the footplate, the dig
  button is a shovel stroke: one piece of fuel leaves the coal cart's hold
  and goes into the firebox, by `steam::Tender::stoke` and the fuels of
  `steam.ron`, as before. Held, it strokes again every 0.7 s
  (`shovel_every_s`). The freight car just behind the engine is tried
  first, then the one ahead; in it, the first slot that holds a fuel.
- **Refused, with a short line:** no freight car next to the engine
  ("Needs a coal cart"); one there with no fuel in it ("No fuel in the
  coal cart"); the firebox full ("The firebox is full").
- **F beside the engine with fuel in hand no longer stokes it.** The
  `Stoke` prompt is gone. Water is as it was: F with a water bucket in
  hand fills the tank. No shovel tool is asked for in hand, and there is
  no stroke animation yet (an animation goes through a mockup first).
- **Written** as two records in one store: the coal cart's `hold <id>`
  first, then the `train` with its tender. Stopped between the two, a
  piece of fuel is lost, never doubled.
- **Saves.** A train already in a save keeps the fire and water its record
  holds and burns them down as before; nothing is reset and no record
  changes shape. A test holds it.
- The mission event: a stroke that lands raises `Drive` with
  `tank-engine`.

### 28. Two tracks join into one

- **When.** A cell of track laid on from a track's end joins that track to
  another whose end cell is across a side of the new cell, if the one
  chain keeps decision 16's rules. And with track in hand, the place
  button aimed at a track's end cell that is already across a side of
  another track's end cell joins the two; that takes no good, as closing
  a loop takes none.
- **Refused** as any lay is ("Too sharp a turn", "Too soon after a bend",
  "Too steep here", "This track is full"), and while a car stands within
  `max_fillet + 1` cells of the join on either track ("A train is on it"):
  a join can put a bend at the meeting cells, and a bend's arc moves the
  line under whatever stands there. A lay whose join is refused still lays
  its cell; the tracks stay two.
- **The record.** The longer track keeps its id (the lower id on a tie);
  the other's cells are added at the meeting end, turned round if they run
  the other way, and the other is marked `gone` with its cells kept. Cell
  indices of the kept track do not move (`base` drops when cells are added
  at its start).
- **Trains on the track that went** are re-homed: the cell under a train's
  place is found in the kept track, its place and facing follow. One rule
  does it (`track::rehomed`), used at the join and again whenever a train's
  record names a track that is gone or wholly inside a longer one. So the
  three writes (the joined track, the other marked gone, each train moved)
  may be cut short anywhere and the world reads back whole: a track whose
  cells all lie in a longer track is not drawn twice, and a train naming
  it stands on the longer one.

### 29. Smoke

Puffs are the baked cards of `steam_props.glb` (`steam_smoke_*`,
`tools/art/steam_props.py`) in the fire's smoke material, moved by code as
the boiler's are. An engine with fire and water puffs from its chimney's
mouth: one puff a chuff while it runs (decision 31), one every 1.6 s
standing. A puff is left where it was born, in the body's frame, so a
running engine trails its smoke; it rises 2.4 m over 3.2 s, swelling and
thinning away by the boiler's own `puff_pose`, so none appears or vanishes
whole. Twelve puffs an engine at most. Drawn only.

### 30. The lamp

The tank engine's bake gains a brass lamp on its smokebox door
(`rail_models.py`). From dusk to dawn (the town lamps' switch), an engine
that has fire lights the ground ahead of it: a moving light in the short
list the field-lit shaders add per pixel, as the raft's lantern is
(`vehicles::lamps`), with the post lantern's level, tint and falloff from
`pbd_core::light::carried_light`. It casts no shadow, as no carried light
does, and nothing is saved. Decision 7's baked cell field cannot hold a
light that moves every frame; this is the game's one way for one.

### 31. Sound

By the `sound-effects` skill: recorded CC0 first, each original named in
`assets/audio/sfx/SOURCES.md` and `AUDIO_SOURCES.md`, mono, placed at the
car in the body's frame.

| cue | heard | from |
| --- | --- | --- |
| `train_chuff` | one exhaust beat | the chimney, four to a turn of the driving wheels (a beat every 0.66 m), never more than eight a second |
| `train_wheels` (loops) | wheels on rail | each train that moves, louder and higher with speed |
| `train_whistle` | the whistle | the place button on the footplate, with steam |
| `shovel_coal` | a shovel of coal | each stroke that lands |

Their levels and distances are `assets/config/audio/cues.ron` rows. A
whistle blown by one player is not sent to the others yet.

### 32. The Rail missions

A `rail` branch of the infrastructure tree, after the Steam branch's
`steel`, six missions, config and locale only. `Missions::knows` learns
the events the railway already raises (`Place` with `rail-track` and each
car's code, `Travel` and `Haul` with `train`, and decision 27's `Drive`
with `tank-engine`). No recipe is locked behind a mission: the railway's
recipes stay offered as they were, so no save loses one.

| id | title | objectives | needs | coins |
| --- | --- | --- | --- | ---: |
| `track` | Lay a line | place 12 `rail-track` | `steel` | 20 |
| `freight` | A freight car | place 1 `wagon` | `track` | 20 |
| `engine` | A tank engine | place 1 `tank-engine` | `freight` | 40 |
| `coal-cart` | The coal cart | drive `tank-engine` 4 (four strokes) | `engine` | 30 |
| `run` | Under steam | travel 200 m by `train` | `coal-cart` | 30 |
| `passengers` | Passengers and freight | place 1 `coach`, haul 200 m by `train` | `run` | 40 |

### 33. A train seen by a joined player

The host is the authority, as `multiplayer` design 8 has it: the host's
game steps every train and writes every rail record, and a joined game
draws what it is told.

- **Records.** The host's in-process server publishes the world's
  `rail-track` and `train` records to everyone joined, each one that is
  new or changed since it was last sent (`Server::publish_rail`, four
  times a second), and all of them to a player who joins
  (`Server::send_rail`), as `ToClient::Record`. Until now a record the
  host's own game wrote was never sent, so a joined player saw no track
  at all.
- **Motion.** While a train moves, and once more when it stands, the host
  sends `ToClient::Train { train, track, u, speed }` ten times a second:
  its place on its track and its speed along its facing. The joined game
  sets the train there and runs it on at that speed between messages, on
  its own copy of the track's line; the stopped message sets it down
  exactly. Nothing in it is an `f32` position: a place is a cell index on
  a track both games hold.
- **Protocol 13**, and the oldest spoken is 13: a version 12 game cannot
  read `Train`.
- **A joined player rides, and no more yet.** F boards any car as a
  passenger and steps down again. Laying and taking up track, setting cars
  down, driving, shovelling, filling, coupling and uncoupling are the
  host's: a joined player who tries is told "Only the host can do that".
  Those become requests the server decides when the railway's rules move
  into `pbd-server`, with the carts'. A dedicated server with no host
  game steps no trains; its tracks and standing trains are still sent.
- A joined game's smoke, lamp and sounds come from the same drawing code
  on what it was sent.

### 34. Saves, and what is still not built

- **No record kind, schema or field is added**; no generation change. A
  joined track is a `rail-track` record as before, the one that went is
  the `gone` record the format already had. A save from before this round
  opens with every record as it was; tests hold a pre-join save, a train
  with fire in its tender and a save with no rail record.
- **Still not built:** switches, sidings off one track and signals (task
  3.11, a mockup first); a joined player's own rail requests (decision
  33); the whistle heard by other players; a stroke animation and a
  heaped look for the coal cart (decision 27); a water crane and coaling
  stage (decision 20); cars and trucks.

### 35. A capture instrument: `--lay-rail`

The owner asked for stills of the trains (2026-12-05), and `--place-row`
cannot make them: track and cars are records, not blocks. `--lay-rail
<cells> [metres]` is a capture instrument beside it. In a capture launch
only, it lays a straight track of that many cells starting that far ahead
of the camera (8 m when no distance follows) and sets a tank engine, a
freight car and a passenger car on it, coupled, the freight car next to
the engine. It gives the pack the goods and calls the player's own `lay`
and `set_down`, so the still shows what laying by hand leaves, and it logs
what it placed. Normal play never runs it.

### 36. The bed reaches the ground beside it (2026-12-05)

The first still of a laid track (`docs/screenshots/land-transport/
rail-train-cloud.png`) showed the bed and the buffer stop hanging over the
ground where it dropped at the track's start. The banks were stood on the
track's own cells' ground only, and the bed was open at its ends.

- **The banks stand on the lowest ground under their feet**: the cell's
  own, or a lower cell's across a side that holds no track
  (`Track::foot_ground`), so a bank goes down to the ground beside it,
  along the whole track and at its end cells.
- **An open track's bed ends in a bank**, with its two corners, so nothing
  is seen under it from the end. The buffer stop stands on it as before.
- **A lay is refused past the bank limit beside the cell too.** The cell
  being laid is held to `max_bank_m` (3 m) over that same lowest ground
  (`Track::bank_at`), said as "Too steep here", and keeps its good. Only
  the cell being laid is held to it: a track already laid over a deeper
  drop stays, and its bank is drawn down to the ground however far that
  is. `Track::check`, which a saved track is read through, is unchanged.
- The banks are measured when the span is built. Ground dug away beside a
  laid track afterwards is not followed until the span is next rebuilt.

### 37. No track through a plant (2026-12-05)

The same still showed a cactus standing up through the rails.

- **A lay is refused where a tree not felled or a cactus stands**, said as
  "A plant is in the way", and keeps its good. **Recommendation taken (ask
  only with screenshots):** refusing is what a building site does
  (`building-planner` design 5, `pbd_core::flora::stands_plant_in`), and
  what digging does under a standing tree ("Cut down the tree first"). The
  player's road paving was the model asked for, but it neither clears nor
  refuses: its planner is handed a tree test that is always false, and a
  paved cell only loses its tufts. The world's own roads clear their
  trees, at the world's building, which a cell laid in play cannot do
  without changing what the world generated. A tree is felled first with
  the axe; a cactus is scenery that is never felled, so track goes round
  it.
- **A laid cell loses its tufts**, as a paved cell does: the track's cells
  join the bare cells the terrain is told of (`roads::paving::install`),
  on the frame the record is written.
- Not covered: a wild plant that can be picked (the farm's, in the
  desktop's code) does not refuse a lay; it is drawn through the bed until
  it is picked. Track laid before this round over a tree or a cactus
  stays, with the plant showing through; nothing is taken up for it.

## Rail yards, and the railway behind its missions (owner, 2026-12-05)

**The owner, 2026-12-05,** from the game: "similar to ships, boats can only
be constructed on rail yard buildings (which are just a house with a rail
road sticking out)", and on the workbench: "a lot of this stuff should be
locked until we've completed the mission to obtain the recipe".

**The reading taken.** "Boats" here are the trains: the message is about
the workbench, where the tank engine, the passenger car and the freight car
stood, and a rail yard builds rolling stock, not boats. Boats are already
built only at a finished shipyard (`vehicle-yards` design 6 to 12). What is
the owner's: rolling stock is built only at a rail yard; a rail yard is a
house with a railway running out of it; recipes stay locked until their
mission. **Everything else in decisions 38 and 39 is recommendation taken
(ask only with screenshots)**: the preset's shape and sizes, the spur's
length and how it is laid, where F works the yard, and which mission opens
what.

### 38. Cars are built at a rail yard

- **The rail yard is a building-planner preset**, `rail-yard`: a timber
  hall with a gable roof, one wide door on its front, two windows, a bench
  and a chest slot, at the planner's three sizes (3 by 2, 4 by 2 and 5 by
  2 cells, one storey). It is drawn, set out, built piece by piece and
  changed mid-build as every house is (`building-planner`); it is not a
  `vehicle-yards` fixed blueprint, because the owner's words are "just a
  house". Its plan recipe `bp-rail-yard` is unlocked by the Rail branch's
  `track` mission (decision 39), so the planner lists it once the first
  line is laid.
- **The spur.** When every piece of a rail-yard site is built, the yard
  lays its own track out of its door: the first cell is the one across the
  door's wall from the hall, and each next is straight on
  (`track::straight_on`), up to `spur_cells` (8) cells. Each cell is laid
  by the track's own rules (`Track::extended`: the grade, the bank under
  `max_bank_m`, no pentagon) and stops at the first cell refused, a wet
  cell, a tree or a cactus, or a cell that holds track already. It is a
  plain `rail-track` record written through the durable path, authored by
  the player, with no good taken: the yard comes with its line. It is laid
  once: a spur is not laid again while any track holds the yard's door
  cell, and a cell of a finished yard's spur cannot be taken up ("Part of
  the rail yard"), so no track is had for free. The player lays on from the
  spur's far end to join the yard to the network, as from any track's end.
  Not covered: the spur is not drawn as a ghost while the yard is being
  built; it appears on the frame the last piece stands.
- **Its builder screen.** F aimed at a finished rail yard's door from
  inside or outside it (within 5 m, "Rail yard") opens the yard's panel:
  the station panel every bench has, under the lintel "RAIL YARD", with the
  three cars' recipes (station `rail-yard`, no block: a row like the
  hangar bench's, its place the door cell at `station::RAIL_YARD_LAYER`).
  A locked car shows as its silhouette with the mission that opens it.
  An unfinished yard says "Finish the rail yard first".
- **Build** (the panel's plaque reads BUILD) does not queue a job. It takes the recipe's inputs from the
  pack and sets the car on the spur at the door end in one stored line,
  the train record and the pack together, as setting a car down does
  (decision 19): coupled to a standing train whose end is in reach there,
  else a train of its own facing out of the yard. It raises `Place` with
  the car's code, so "A freight car", "A tank engine" and "Passengers and
  freight" count it. Refused with a short line, taking nothing: no track at
  the door ("No track at the door"), no room on it ("No room on the
  track"), short of goods (the bench's own "Not enough for ..."), locked.
- **The workbench no longer makes cars.** `wagon`, `coach` and
  `tank-engine` move from the workbench to the `rail-yard` station; their
  codes, inputs and outputs are as they were. `rail-track` and
  `rail-wheel` stay at the workbench.
- **Saves.** A car good already in a pack (made at the workbench before
  this change) stays a good, and setting it down on any track works as it
  did, so nothing a player made is lost; a car taken up off a track is a
  good again and is set down the same way. Trains in a save are unchanged.
  No record kind, schema or field is added: the preset is a plan in a
  `building-site` record as every house's is, the spur a `rail-track`
  record. The station row is appended; a recipe's station is config, and a
  saved job for a car at a workbench queue (none could be older than
  yesterday's build) is finished and collected as the bench's code for it
  is unchanged.
- **Multiplayer.** As every rail change (decision 33): the host lays the
  spur and builds the cars; a joined player is told "Only the host can do
  that". The rules (the spur's cells, the yard working, the build's bill)
  are `pbd_core::rail::yard`, one implementation.

### 39. The Rail missions unlock the railway

Decision 32's "No recipe is locked behind a mission" is replaced
(`infrastructure-missions` design 13): `rail-track` and `rail-wheel` open
with `steel` (the Rail branch's parent), the `wagon` and the rail yard with
`track`, the `tank-engine` with `freight`, and the `coach` with `run`. Each
mission's own ask (a wagon, an engine, a coach set on a track) is open by
the time the mission is. A world that holds a car or track keeps its recipe
open by the lock rule's own holding clause.

## Risks / Trade-offs

- **One-cell roads jam.** Two carts meeting on a one-cell road cannot pass.
  The passing-place rule handles the world's roads; a player's road needs the
  player to leave room.
- **The 4.9 m bend is tight for a truck.** A real 3.0 m wheelbase on a 4.9 m
  arc tracks its rear wheels 1.0 m inside its front ones (0.6 m for the car's
  2.4 m), which would put them off the road. The mockup keeps both axles on
  the arc, as the game would. **Recommendation taken (ask only with
  screenshots):** both axles follow the drive line; there is no off-tracking.
- **Cuts and fills are big edits.** A grade across hilly ground cuts many
  cells. They go through the same edit path as digging, and are undone by
  the same means.
- **The mockup's light model** adds every lamp to every surface near it with
  no occlusion; the game's cell light field carries occlusion. The look is
  the target, not the method.

## Open questions

None for the owner yet. Every choice above is a recommendation taken (ask
only with screenshots); the mockup's screenshots go to the owner with M38 on
the tracker, and any choice they turn down comes back to this design.
