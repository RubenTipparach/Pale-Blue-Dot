# Player: ship building

## Purpose

How a player builds an ocean ship out of the world's own hex cells in a
drydock, floats it out, and walks its decks while it sails. Proposed with the
M23 mockup; nothing here is built.

## ADDED Requirements

### Requirement: A ship is made of the world's cells, in its own frame

An ocean ship's blocks SHALL be cells of the world's size: 2.833 m flat to
flat and 1 m a layer. They SHALL be keyed `(q, r, layer)` on a flat axial grid
in the ship's own frame, with the bow along `+q`. Its fittings (rails, masts,
helm, ladders, lanterns) SHALL be the town's pieces, placed on its cell edges
and in its cells. A ship SHALL be at least two cells in the beam.

#### Scenario: A ship's cell is a ground cell's size

- **WHEN** a ship's hull cell is measured flat to flat
- **THEN** it is 2.833 m, the same as a cell of the ground it sails past

#### Scenario: A one-cell-wide hull is refused

- **WHEN** the builder is given a hull one cell wide
- **THEN** the check fails with "a ship is at least two cells in the beam"

### Requirement: A hex ship floats by its sealed cells

A hex ship SHALL float by `hull::float`, with each hex cell sampled as seven
sub-cells so that a buoyancy cell is at most a third of the beam. Hull, keel,
ballast and bulkhead cells SHALL keep the sea out. A hold or cabin cell SHALL
be buoyant only when it is enclosed below the waterline and decked over. An
open cell below the waterline SHALL flood its compartment through the bilge
model.

#### Scenario: The solved draft is where it floats

- **WHEN** a ship's waterline is solved from its cells and it is set on calm
  sea
- **THEN** it settles within 0.1 m of that draft

#### Scenario: A breach floods

- **WHEN** a hull cell below the waterline is broken
- **THEN** the compartment behind it fills, and the ship sits lower and lists
  toward the breach

### Requirement: The builder's checks keep a ship sailable and walkable

The builder SHALL refuse to float out a design unless every check passes, and
it SHALL name the failing one. The checks are:
- a helm on the main deck;
- a rudder below the waterline, aft;
- every mast stepped on a keel cell;
- it floats with at least 1 m of freeboard;
- its metacentric height is above zero;
- every cell is joined to the rest;
- a walker can walk from the gangway to the helm over walkable floors, steps
  of one layer, and ladders.

#### Scenario: An unreachable helm is refused

- **WHEN** the helm stands on a deck with no ladder or stair to it
- **THEN** the check fails with "the helm cannot be walked to from the
  gangway"

#### Scenario: A top-heavy design is refused

- **WHEN** a design's centre of mass is above its metacentre
- **THEN** the check fails with its GM in metres and "capsizes"

### Requirement: A drydock builds a ship dry and floats it out

A drydock SHALL be a basin of world cells below sea level, closed by a gate
and drained by a pump. A ship SHALL be built in it on keel blocks while it is
dry. Flooding it SHALL float the ship off its blocks at its draft, and opening
the gate SHALL let it out. The dock's size SHALL cap the ship's length, beam
and depth.

#### Scenario: The ship lifts at its draft

- **WHEN** a dry dock with a finished ship is flooded
- **THEN** the ship stays on its blocks until the water reaches its draft, and
  then floats

#### Scenario: A ship too big for the dock is refused

- **WHEN** a design is longer than the dock
- **THEN** the builder refuses it with the dock's length and the design's

### Requirement: A dock floods gradually and is pumped out by work

A shipyard's dock SHALL let the sea in through its gate's sluices at
`fill_cells_per_s` cells a second while flooding, the gate still holding the
water's own flow, and its gate SHALL open only once the basin is full to the
sea's level, else "Flood the dock first". Draining SHALL take water only while
something works the pump: the player's strokes by hand, or a mechanical
source's share of `pump_cells_per_s`. Each hand stroke, a press of F at the pump
house that pushes its lever down over `lever_down_s`, SHALL lift a basin layer's cells over
`hand_strokes_per_layer` out of the basin's own water cells, the top layer
first, journaled through the durable path; holding F on SHALL give no more,
and the lever SHALL rise over `lever_rise_s` once F is let go, so each stroke
is a press, a release and a press. The pump house SHALL show the water left in
layers, as words and as a gauge. A stroke SHALL be refused with the gate open, "Shut the
gate first", or with the basin dry, "The dock is dry". With nothing working it,
nothing SHALL drain and the pump house SHALL say "Press F to pump". A ship
SHALL be laid down only in a dry dock.

#### Scenario: The dock fills over time

- **WHEN** the pump house is told to flood a dry dock
- **THEN** the basin fills from its floor a few cells a second, and the gate
  stays shut until it is full

#### Scenario: Nobody at the pump

- **WHEN** a flooded dock is told to drain and nothing works its pump
- **THEN** no water leaves it, and the panel says "Press F to pump"

#### Scenario: Pumped by hand

- **WHEN** the player presses and releases F at the pump house of a flooded dock
  with its gate shut
- **THEN** each stroke lifts a layer's cells over `hand_strokes_per_layer`, the
  top layer first, and the readout falls a layer each `hand_strokes_per_layer`
  strokes

#### Scenario: Holding F is one stroke

- **WHEN** the player holds F down at the pump house
- **THEN** the lever goes down and lifts one stroke's water, and nothing more
  moves until F is let go and pressed again

#### Scenario: A stroke against an open gate

- **WHEN** the player works the pump with the gate open to the sea
- **THEN** no water moves and the pump house says "Shut the gate first"

#### Scenario: A dry dock

- **WHEN** the player works the pump of a dry dock
- **THEN** no water moves and the pump house says "The dock is dry"
### Requirement: A player walks a hex ship's decks under way

A walker SHALL stand on a hex ship's walkable cells in the ship's frame, as on
the cog's deck. They SHALL stay on the deck through a turn and under way, and
climb its ladders and stairs.

#### Scenario: Standing through a turn

- **WHEN** a walker stands on the main deck while the ship turns at its
  fastest rate
- **THEN** the walker stays on the same deck cell

### Requirement: A ship is a stored record that never changes shape by itself

A ship SHALL be a stored record. The record SHALL hold:
- its stable ID;
- its cells with their blocks, and its pieces;
- the block set's version;
- its pose in a named frame;
- its hold and its flooding.

Placing or breaking a ship's block SHALL be an edit in the ship's frame
through the durable path, naming its author. A block retuned after a ship was
built SHALL keep the ship's numbers, or migrate them on open, and never change
its cells.

#### Scenario: A built ship survives a block retune

- **WHEN** a hull block's mass is retuned in a later version and an old world
  is opened
- **THEN** the ship has the same cells, and it floats as it did

### Requirement: A ship is built only in a shipyard beside the ocean

A hex ship SHALL be laid down only in a shipyard (the drydock), and a
shipyard SHALL be sited only where a cell of sea (shallows, shelf or deep
water, not a river or a lake) is within reach of its footprint and its ground
is no lower than the sea and at most `shore_layers` above it. A refused site
SHALL name which rule failed.

#### Scenario: A yard on a lake shore is refused

- **WHEN** a shipyard is set out beside a river or a lake with no sea within
  reach
- **THEN** it is refused with "needs the ocean beside it"

#### Scenario: A yard on a cliff over the sea is refused

- **WHEN** a shipyard's ground stands more than `shore_layers` above the sea
- **THEN** it is refused with "too high above the sea"

### Requirement: A ship's blocks change in a shipyard, and out of one it is only broken, slowly

While a ship stands in a finished shipyard its blocks SHALL be placed from the
pack and broken at a wooden block's strength, and a placement SHALL be refused
when it would leave the ship failing a check it passed. Out of a shipyard no
block SHALL be placed, and a block SHALL take `breaking.time_factor` (10)
times as long to break as a wooden block with the same tool. Each change SHALL
be written to the ship's record at once, naming its author, and the ship
SHALL float on its cells as they are; breaking its last cell SHALL remove it.

#### Scenario: Ten times harder at sea

- **WHEN** a player holds a stone axe on a ship's hull cell at sea
- **THEN** it breaks after ten times a wooden block's time, the hull good
  goes to the pack, and the ship's record no longer holds the cell after a
  reload

#### Scenario: Normal strength in the shipyard

- **WHEN** the same ship is back in its shipyard
- **THEN** a hull cell breaks in a wooden block's time, and a rail from the
  pack is placed on its deck

#### Scenario: A placement past the basin is refused

- **WHEN** a player in a shipyard places a hull block that would make the ship
  longer than the yard's basin
- **THEN** nothing is placed, and the game says "Too big for this yard"

#### Scenario: Nothing is placed at sea

- **WHEN** a player places a ship block at a ship out of any shipyard
- **THEN** nothing is placed, and the game says "Change ship blocks in a shipyard"

#### Scenario: A hole below the waterline floods its compartment

- **WHEN** a hull cell beside a hold is broken below the waterline
- **THEN** that hold floods and the ship sits deeper, or sinks to the bottom
  if what is left cannot hold its weight

### Requirement: A ship is hammered together in the dock one layer at a time

Confirming a design in the ship builder SHALL set it out in the yard's dry
dock as a ship site, taking nothing from the pack, with one ghost piece for
each layer of the design. F with the layer's tool (the mallet for a mostly
stone layer, a hammer otherwise), aimed at any layer of the site, SHALL
strike the lowest unbuilt layer, taking that layer's blocks from the yard's
supply crate and the pack on its last stroke. Striking the last layer SHALL make the ship, written in the same
durable write. A site SHALL NOT be a ship: it is not floated or boarded, and
the dock SHALL refuse to flood while one is in it. Laying down again with a
site in the dock SHALL keep the built layers the new design keeps and make
the rest ghosts again, their blocks back in the pack. A ships file written
before sites SHALL open unchanged.

#### Scenario: A confirmed design is one piece per layer

- **WHEN** a preset is laid down in a finished, dry yard
- **THEN** a ship site with one unbuilt piece per layer is written, the pack unchanged, and no ship exists

#### Scenario: Layers are struck from the keel up

- **WHEN** F is held aimed at the second layer while the lowest is unbuilt
- **THEN** the lowest layer is struck, and it is the one marked

#### Scenario: The last layer makes the ship

- **WHEN** every layer has been struck
- **THEN** the site is gone and a ship with the design's cells rests on the keel blocks

#### Scenario: The dock is not flooded round a half-built ship

- **WHEN** Flood is pressed at the pump house with a ship site in the dock
- **THEN** it is refused with "Finish the ship first"

### Requirement: The basin is climbed out of by the staging's ladder

A built shipyard staging SHALL carry an upright ladder from the dock floor
to the coping. A walker pressing toward it SHALL climb it and step off onto
the coping at its top, a walker walking out over its top SHALL climb down
it, and a swimmer SHALL climb out of a flooded basin by it. The bot's route
model SHALL climb it only where the walker's own grip holds the body.

#### Scenario: Up the ladder onto the coping

- **WHEN** a walker at the ladder's foot faces it and holds forward
- **THEN** it climbs to the top and stands on the coping, never in the air

#### Scenario: Out of the water

- **WHEN** a swimmer in a flooded basin presses toward the ladder
- **THEN** it takes hold and climbs out onto the coping

#### Scenario: The route model agrees with the walker

- **WHEN** the route model plans a way out of the basin
- **THEN** it goes up the ladder a layer at a time, and not where the walker does not grip it
