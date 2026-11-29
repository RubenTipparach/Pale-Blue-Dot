# World: civil works

## Purpose

How a player builds civil works: wells, retaining walls, culverts, stone
bridges, ferries, mill races and steps, each a civil blueprint set out as a
site and built piece by piece, made of cells where they carry load, hold
ground or hold water, and meeting the water by its own rule.

## ADDED Requirements

### Requirement: A civil work is set out and built piece by piece

A civil work SHALL be a civil blueprint set out in the world as a civil site,
from the planner's Civil list or with survey stakes for a linear work, at no
cost, and built piece by piece with the mallet, the shovel or the pickaxe,
each piece taking its goods from the pack on its last stroke. A site SHALL
be changeable mid-build by the building planner's diff, built pieces the new
plan drops being marked and taken down with their goods given back.

#### Scenario: Building a retaining wall

- **WHEN** the player drives two stakes four cells apart with a retaining
  wall picked, sets it out two layers high and strikes every ghost with the
  mallet and the goods in the pack
- **THEN** the wall's cells are placed one stroke-built piece at a time, the
  goods are taken as each is placed, and the site is finished when the last
  is placed

#### Scenario: A piece the pack cannot pay for

- **WHEN** the player strikes a ghost cell needing a dressed stone with none
  in the pack
- **THEN** nothing is placed or taken, and the game says "Needs 1 dressed
  stone"

### Requirement: Load, ground and water are held by cells

Every part of a civil work that carries load, holds ground or holds water
SHALL be a cell on the edit log that keeps its material. Thin parts on an edge (parapets, a
well's lining courses, a gate's frame) SHALL be piece records. An arch's
curved underside SHALL be a shape on its cells that collision reads, as a
road's slope is, while water, light and digging read the cell whole.

#### Scenario: Walking under an arch

- **WHEN** a raft passes under a finished arch whose crown is two layers over
  the water
- **THEN** the cells under the ring are open water and the raft passes,
  meeting the stone only where the ring's curve is drawn

### Requirement: A bridge spans no more than its material allows

A stone bridge SHALL be fitted to the gap between two stakes with an
abutment on each bank, a pier in the water between openings, and an arch
over each opening no wider than its material's clear span (one cell for
rubble, three cells for dressed stone), and SHALL be refused past its
material's longest bridge with the reason named. An arch's crown cell SHALL
be buildable only when both its haunches are built, and a ring cell only on
built centring or a built ring neighbour.

#### Scenario: A river eight cells wide

- **WHEN** the player stakes a dressed stone bridge across a river eight cells
  wide
- **THEN** the plan has an abutment on each bank, two piers and three arches,
  none wider than three cells

#### Scenario: A river twelve cells wide

- **WHEN** the player stakes a dressed stone bridge across water twelve cells
  wide
- **THEN** it is refused "Too wide to bridge" and nothing is set out

### Requirement: Water meets a civil work by its own rule

A civil work SHALL NOT move water by hand. A culvert's channel, an arch's
opening and a race's channel SHALL be open cells the water rule fills; a
race's head gate SHALL be a cell, and opening or shutting it SHALL be an edit
the water rule answers.

#### Scenario: Opening a head gate

- **WHEN** the player opens a finished race's head gate beside a river
- **THEN** water runs down the race by the rule, falls into the wheel pit and
  out by the tail race, and the mill on the pit reads full flow

#### Scenario: Shutting it

- **WHEN** the player shuts the head gate
- **THEN** the race's flowing water dries by the rule and the mill's wheel
  stands

#### Scenario: A culvert under a road

- **WHEN** a culvert is finished under a road over a running stream
- **THEN** the road cell is dry and paved, the stream runs on through the
  channel, and a log carried down the stream stops at the culvert's mouth

### Requirement: A race keeps the water rule's grade

A race SHALL step its bed down a layer at least every `race_step` cells, or
run level for no more than `race_level_reach` cells, and a line that cannot
SHALL be refused "The race cannot fall here".

#### Scenario: A long level line

- **WHEN** the player stakes a race nine cells long on ground that does not
  fall
- **THEN** it is refused "The race cannot fall here" and nothing is set out

### Requirement: A well finds the water table

A well whose shaft reaches the water table SHALL gain one source at its foot,
an edit authored by its site, and SHALL NOT lose it when a bucket is drawn.
Digging outside a well SHALL find no water table.

#### Scenario: Digging a well on grassland

- **WHEN** the player finishes a well's shaft five layers down under
  grassland
- **THEN** the shaft's foot is a water source, and a bucket drawn at the
  windlass is fresh water

### Requirement: Civil sites are stored records and old saves open unchanged

A civil site SHALL be a `civil-site` record (schema 1) written through the
durable path on set out, on every plan change and when a temporary work goes
up or down, with the pack in the same journal line. Whether a piece is built
SHALL be derived from the cells and piece records. A world saved before civil
works SHALL open unchanged, and no change in this capability SHALL be a new
generator version.

#### Scenario: Opening an old world

- **WHEN** a world saved before civil works is opened
- **THEN** it has no civil sites, every cell is as it was, and its generator
  version is the one it names

### Requirement: One rule for every player

The civil works' rules SHALL be one implementation in `pbd-core`, run by the
server in multiplayer for setting out, every stroke, a gate, a well's bucket
and a ferry's pull. A ferry raft's place along its rope SHALL be the
server's.

#### Scenario: Two players at one site

- **WHEN** two players strike the same ghost cell in the same tick
- **THEN** the server places it once, takes the goods from the first
  player's pack only, and both clients show it built
