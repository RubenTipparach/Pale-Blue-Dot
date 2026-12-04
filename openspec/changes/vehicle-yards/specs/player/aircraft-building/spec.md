# Player: aircraft building

## Purpose

How a player builds chibi planes, helicopters and VTOLs from parts at a
hangar, with every flying number following from the parts. Proposed with the
M24 mockup; nothing here is built.

## ADDED Requirements

### Requirement: Aircraft are built and kept in a hangar

The aircraft builder SHALL open only at a hangar's workbench. A built
aircraft SHALL roll out of the hangar's doors, and its span SHALL fit the
door it rolls out of.

#### Scenario: Too wide for the door

- **WHEN** a design's span is wider than the hangar's door
- **THEN** the builder refuses it with both widths

### Requirement: Flying numbers follow from the parts

The builder SHALL work out each design's flying numbers from its parts at the
body's gravity and air density:
- mass;
- wing area, 1 m^2 per wing cell;
- stall speed;
- hover margin, rotor thrust over weight;
- top speed;
- balance, the centre of mass against the centre of lift;
- range.

The built aircraft SHALL fly with the same parts through the foil model that
flies the Kestrel.

#### Scenario: More wing, slower stall

- **WHEN** two wing cells are added to a plane
- **THEN** its stall speed falls by `sqrt(S / (S + 2))`, and nothing else
  about it changes except its mass, its balance and its range

#### Scenario: A helicopter hovers on its margin

- **WHEN** a helicopter's hover margin is under 1.0
- **THEN** it cannot leave the ground at full power, and the builder says so

### Requirement: The builder's checks are the ones a pilot would feel

The builder SHALL refuse to roll out a design unless every check passes, and
it SHALL name the failing one:
- a single main rotor has a tail rotor at least 3 m behind its mast;
- a plane stalls under the airfield's take-off speed;
- tilt nacelles come in mirror pairs;
- it has wheels, skids or floats;
- the cockpit has a clear view forward;
- the centre of mass is ahead of the centre of lift by no more than 1.5 m.

#### Scenario: No tail rotor

- **WHEN** a helicopter has a main rotor and no tail rotor
- **THEN** the check fails with "the main rotor's torque spins it: add a tail
  rotor"

### Requirement: An aircraft is a stored record with its livery

An aircraft SHALL be a stored record. The record SHALL hold:
- its stable ID;
- its parts grid and the part set's version;
- its livery (colours, a shark mouth, a nose number and the player's
  roundel);
- its pose in a named frame;
- its fuel and its damage.

Leaving it SHALL change its occupancy, never its existence.

#### Scenario: The livery survives a reload

- **WHEN** a player paints a nose number, leaves the aircraft on the apron and
  reloads
- **THEN** it stands where it was left, with the same number

### Requirement: An airship is built only in a hangar big enough for it

An airship, like every aircraft, SHALL be built only at a hangar's workbench,
and it SHALL be refused when its length or its envelope's height does not
clear the bay it is built in.

#### Scenario: An airship too tall for its bay is refused

- **WHEN** an airship's envelope stands taller than its hangar bay's door
- **THEN** the builder refuses it, naming the bay's height

### Requirement: Parts are made at a finished hangar's bench and rolled out from the pack

Each aircraft part SHALL be a good made at the hangar bench from the M24
page's materials, and the bench SHALL work only in a finished hangar. Rolling
a design out SHALL take its parts from the pack and write the aircraft's
record in one step, and SHALL be refused when a check fails or the pack is
short of a part.

#### Scenario: The bench of an unfinished hangar

- **WHEN** a player presses F on the bench of a hangar whose roof is not done
- **THEN** no panel opens, and the game says "Finish the hangar first"

#### Scenario: Sharky rolls out

- **WHEN** a player with every part of the Sharky preset in the pack rolls it out
- **THEN** the parts leave the pack, and the aircraft's record is in the save
  after a reload, parked on the apron
