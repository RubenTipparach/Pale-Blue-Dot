# Power Specification

## ADDED Requirements

### Requirement: Phase 4 power is mechanical only
While the build plays phase 4, the power a new world offers SHALL be
mechanical: windmills, water wheels, shafts, gearboxes and trestles. The
recipes and missions of electric power (the dynamo and the water mill that
takes it, copper wire, power poles, the electric lamp, stove and boiler,
motors and bellows) SHALL NOT be offered until the build plays phase 5,
and the gate SHALL be one validated config file, with no electric rule
removed from the game.

#### Scenario: A new world at the workbench
- **WHEN** a player in a new world finishes "Cut gears"
- **THEN** the workbench offers the millstone and not copper wire or the dynamo

#### Scenario: The build plays phase 5
- **WHEN** the gate's phase is set to 5
- **THEN** the electric recipes and missions are offered as they were built

### Requirement: Electric power already in a save keeps working
A world that holds electric pieces from before the gate SHALL open
unchanged, and its mills, poles, lamps, stoves, boilers, belts and fences
SHALL run by the rules they were built with. A recipe whose product the
world already holds, or that a mission done in that world opened, SHALL
stay offered. A mission done SHALL stay done and its coins SHALL NOT be
paid again.

#### Scenario: An old save with a line
- **WHEN** a save with a water mill, poles, a lamp and a stove on one line is opened
- **THEN** its journal is unchanged, the line has its share, the lamp is lit and the stove's clock runs

### Requirement: A water wheel drives a shaft network
A water wheel SHALL be set only beside moving water, SHALL make its rated
power times its flow's share of the full flow, and SHALL give it only to a
shaft network that reaches it; it SHALL join no electric network.

#### Scenario: A wheel on a full river
- **WHEN** a water wheel on water flowing at the full flow or faster is joined by a shaft to a saw bench with a job
- **THEN** the network's supply is the wheel's rated power less the shaft's loss, and the saw bench runs at the network's share

The requirements below that speak of the line, poles, lamps, the stove,
the boiler and the clutch describe the electric half as it is built and
kept; under the gate they apply to worlds that hold those pieces, and to
every world from phase 5.

### Requirement: A network is the set of joined power nodes
Mills, power poles and appliances SHALL be stored records, and a network SHALL
be derived from them: a pole SHALL join every pole within 4 cells, and a mill
or an appliance SHALL join a pole within 1 cell. Networks SHALL never be
saved, and SHALL be rebuilt in record-id order whenever a node is added or
removed, so every machine derives the same networks.

#### Scenario: Breaking the middle pole of a run
- **WHEN** a run of five poles joins a water mill to a lamp and the third pole is broken
- **THEN** on the next tick there are two networks and the lamp's network has no supply

### Requirement: Every appliance on a network runs at one share
Each tick, a network's share SHALL be its supply divided by its demand,
capped at 1 and rounded down to twentieths, and 1 when nothing draws. Every
appliance on it SHALL run at that share of its speed and every lamp SHALL
give that share of its light. Nothing SHALL be stored between ticks.

#### Scenario: A line asked for more than it has
- **WHEN** a water mill gives 6.0 kW to appliances drawing 7.0 kW
- **THEN** the share is 0.85, and the grinder, the bellows, the mixer and every lamp run at 85%

### Requirement: A shut sluice stops the line at once
A water mill whose sluice is shut SHALL give no power, and on that tick every
appliance on its network with no other source SHALL stop and every lamp SHALL
go dark. A stopped station's queue SHALL wait and lose nothing.

#### Scenario: The sluice shut at night
- **WHEN** the sluice of the only mill on a lit line is shut at night
- **THEN** every lamp on the line is dark on the next tick, and a half-done grinder job finishes when the sluice opens

### Requirement: A powered station's progress stays derived
A station on a network SHALL write one checkpoint (world time, work done,
new share) when its network's share changes, and its progress SHALL be
derived from the last checkpoint and world time. A checkpoint lost SHALL be
recomputed from the stored records and the clock.

#### Scenario: Three share changes during one job
- **WHEN** a job runs through shares of 1, 0.5 and 0.85
- **THEN** its progress equals the sum of each share times the time it held

### Requirement: The server alone publishes a share
In multiplayer the server SHALL compute every network's share with the core
rule and send each change to clients, and a client SHALL never publish a share.

#### Scenario: A client breaks a pole
- **WHEN** a client's request to break a pole is accepted
- **THEN** the server rebuilds the networks and both machines show the new shares from its next tick

### Requirement: A stove, a boiler and a belt draw on the line
An electric stove SHALL draw its configured kW while it cooks, a hot water
boiler while it heats and a powered belt while goods are on it, each at its
network's share like every other appliance; at a share of 0 each SHALL stop
and lose nothing.

#### Scenario: Supper on a low river
- **WHEN** a mill making 3 kW feeds two stoves cooking and a boiler heating
- **THEN** the share is 0.85 (in twentieths), and each stove cooks and the boiler heats at 85% of its speed

### Requirement: The windmill makes no electricity in this tier
A windmill SHALL turn only its own stones, the one machine on its floor and
a shaft network joined to it, and SHALL join no electric network, until a
later tier brings batteries.

#### Scenario: A windmill beside a pole
- **WHEN** a windmill stands within a cell of a pole
- **THEN** the pole's network gains no supply from it

### Requirement: A windmill's output follows the wind's speed and its facing
A windmill SHALL face one of twelve ways, set when it is placed and turned a
twelfth at a time in its panel, each turn a stored record line. Its share
SHALL be its wind share (from the minute mean of the wind's speed) times its
facing share, `max(0, cos a)` raised to the configured exponent, where `a`
is the angle between the way its sails face and the way the minute mean of
the wind's level vector comes from. A windmill whose record has no facing
SHALL keep a facing share of 1.

#### Scenario: Head on, at an angle and side on
- **WHEN** a windmill in a full wind faces the wind head on, 60 degrees off, and 90 degrees off
- **THEN** its facing share is 1, 0.5 and 0, and its sails stand when it is 0

#### Scenario: A windmill from an older world
- **WHEN** a world saved before windmills had a facing is opened
- **THEN** each of its windmills runs at its wind share as before, until a player turns it

### Requirement: Shafts and gearboxes carry turning power on their own network
Wooden shafts, gearboxes and trestles SHALL be stored blocks. A shaft SHALL
run along one of its cell's three axes or up, joining the two cells along it;
a gearbox SHALL join every face of its cell; a source or a consumer SHALL
join through its one socket. A shaft network SHALL be derived from these
records in record-id order, never saved, and SHALL never join an electric
network.

#### Scenario: A run that turns
- **WHEN** two shafts meet at an angle in one cell without a gearbox
- **THEN** they are not joined, and with a gearbox in that cell they are one network

### Requirement: A shaft is set where it can stand
A level shaft SHALL not be set in a pentagon cell, and a shaft SHALL not be
set without a solid block, a trestle, a gearbox, a source or a consumer
within the configured span along its run. A level shaft set across the end
of another SHALL be refused, since a turn needs a gearbox. A shaft whose
support is taken away SHALL join no network until it has one again.

#### Scenario: A trestle broken under a run
- **WHEN** the trestle that holds the far end of a run is broken
- **THEN** the shafts past the span of the last support stand still and read "Needs a support", and the rest of the run is its own network

#### Scenario: A level shaft in a pentagon
- **WHEN** a player sets a level shaft in one of the twelve pentagon cells
- **THEN** it is refused with "Needs a gearbox here"

#### Scenario: A shaft over open ground
- **WHEN** a player sets a shaft three cells past the last trestle
- **THEN** it is refused with "Needs a support"

### Requirement: A shaft network loses a little to each piece and is capped
A shaft network's delivered power SHALL be its sources' power times
`(1 - loss_per_cell)` for every shaft cell and `(1 - loss_per_gearbox)` for
every gearbox in it, capped at the configured `cap_kw`, and its share SHALL
be the share rule of the electric network, in twentieths.

#### Scenario: A windmill and a water mill drive the dock pump
- **WHEN** a windmill gives 2.6 kW and a water mill on its clutch's shaft gives 6.0 kW to a network of 10 shafts and 3 gearboxes with a 2.0 kW dock pump on it
- **THEN** the network delivers 7.46 kW and the pump runs at a share of 1

#### Scenario: A weak wind, side on
- **WHEN** only a windmill at a wind share of 0.6 and a facing share of 0.5 drives that network
- **THEN** the share is 0.35 and the pump drains at 0.35 of its rate

### Requirement: A water mill's clutch picks the line or the shaft
A water mill SHALL give its power to its electric line when its clutch is at
Line, and to a shaft network joined to its axle when it is at Shaft, never
to both; a mill with no clutch in its record SHALL be at Line.

#### Scenario: Turning the clutch to the shaft
- **WHEN** a water mill feeding lamps is set to Shaft
- **THEN** the lamps' network has no supply from it and the shaft network gains its kW from the next tick

