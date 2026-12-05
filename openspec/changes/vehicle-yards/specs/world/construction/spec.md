# World: construction

## Purpose

How things too big for a pack are made and put in place: the assembly bay's
crated items, the hex printer that prints a building layer by layer, and the
cranes that lift them. Proposed with the M22 mockup; nothing here is built.

## ADDED Requirements

### Requirement: Large items are crated records in the world

The assembly bay SHALL deliver an item too large for a pack as a crate in the
world, not as a pack stack. A crate SHALL be a stored record with a stable ID,
a mass and a footprint in whole cells. A crate SHALL be saved when it is made
and every time it moves, through the durable path.

#### Scenario: A mast is crated, not stacked

- **WHEN** the assembly bay finishes a mast
- **THEN** a crate holding the mast stands in the bay's out-cell with its
  mass and footprint, and the player's pack is unchanged

#### Scenario: A crate survives a reload where it was set down

- **WHEN** a crane sets a crate down and the world is closed and opened
- **THEN** the crate is in the same cells with the same ID

### Requirement: The hex printer prints a building one layer at a time

The hex printer SHALL print a blueprint's pieces onto the plot's cells: floors
in cells, walls on cell edges, and solid footing cells. It SHALL print one
1 m layer per pass, from the lowest layer up. Each finished layer SHALL be one
world edit through the durable path that names the printer as its author. A
print that stops part-way SHALL leave every finished layer in place.

#### Scenario: A storey is three passes

- **WHEN** the printer prints a one-storey blueprint
- **THEN** it makes three passes, and after each one the layer it finished is
  saved as an edit authored by the printer

#### Scenario: A stopped print keeps its finished layers

- **WHEN** the printer runs out of printstone after four layers
- **THEN** the four layers stand, and the fifth has no partial pieces

#### Scenario: A printed wall is a town piece

- **WHEN** a walker walks into a printed building
- **THEN** its walls stand on cell edges and its floors in cells, exactly as a
  town building's do

### Requirement: A crane lifts within its load chart

A tower crane SHALL lift at most its rated moment divided by the hook's
radius, and never more than its hook limit. A lift past the chart SHALL be
refused with the load, the radius and the limit. The cab SHALL be a seat with
slew, trolley and hoist controls, and the camera's mouse look SHALL stay raw.

#### Scenario: A load at the tip is refused

- **WHEN** a crane rated 120 t m with an 8 t hook limit is asked to lift 4 t
  at 40 m
- **THEN** the lift is refused with "4.0 t at 40 m: the chart allows 3.0 t"

#### Scenario: Close in, the hook limit holds

- **WHEN** the same crane lifts 8 t at 10 m
- **THEN** the lift is allowed, and 9 t at 10 m is refused by the hook limit

### Requirement: Yards are built from fixed blueprints set out from the aerial view

The shipyard, the hangar and the airship hangar SHALL each be built from one
fixed blueprint, used exactly: the planner SHALL show it without letting it be
edited, a site set out from it SHALL NOT be changed mid-build, and a yard
SHALL work only once every piece of its blueprint is built. The player SHALL
set a yard's site out from the aerial view, an aerial view held within
`aerial_reach_m` across the ground and `aerial_height_m` above the player, with the whole blueprint as a ghost checked live
against the world and the yard's own siting rules.

#### Scenario: A yard's blueprint cannot be edited

- **WHEN** the player opens the shipyard's blueprint in the planner
- **THEN** it is shown with no tools to change it and no way to save a copy

#### Scenario: A part-built shipyard builds no ship

- **WHEN** a shipyard site has pieces still to build
- **THEN** its office does not open the ship builder

#### Scenario: The aerial view sets out a shipyard on the coast

- **WHEN** the player in the aerial view aims the shipyard at a sea shore at the
  sea's height and presses Place
- **THEN** the site is set out there and the view drops back to the player

### Requirement: A shipyard is built in three stages

A shipyard site SHALL be built in three stages, each finished before the next
starts: clearing its dig site (every cell of its basin and coping dug with the
pick, the cell's own goods to the pack), building the yard's structure (the
caisson gate, the dock's floor and walls, keel blocks, crane rails, pump
house and office, from the pack's goods), and building its scaffolding down
both long sides. The stage SHALL be read from the site's pieces, never kept
beside them. The seaward bank of earth SHALL be dug only once the caisson gate
stands, so the basin is never open to the sea before it. The numbers (the
basin's size and depth, the coping, the staging's walks) SHALL come from the
yard's row in `blueprints.ron`. A shipyard SHALL work only with all three
stages done.

#### Scenario: A piece of a later stage waits

- **WHEN** the player strikes the caisson gate while a dig piece remains
- **THEN** it is refused with "Finish clearing first", and a scaffold bay
  struck while the yard is unfinished is refused with "Finish the yard first"

#### Scenario: The bank holds until the gate stands

- **WHEN** the dig site is cleared and the gate is not built
- **THEN** a cell of the seaward bank is not dug, with "Build the gate
  first", and once the gate stands it is

#### Scenario: A dig piece is dug and kept

- **WHEN** the player digs a cell of the dig site with the pick
- **THEN** the cell is dug as any cell is, its goods go to the pack, the
  panel's "Clear the dig site" count moves on, and both survive a reload

### Requirement: A rail yard lays its own line out of its door

A rail-yard site SHALL, once its every piece is built, have a track laid
from the cell across its door's wall straight out by the track's own rules,
once, and the cells of that spur SHALL NOT be taken up.

#### Scenario: The yard finished

- **WHEN** the last piece of a rail yard is built on open, level ground
- **THEN** a track of up to eight cells runs straight out of its door
