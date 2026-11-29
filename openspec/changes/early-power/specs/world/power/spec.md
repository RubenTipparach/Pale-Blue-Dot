# Power Specification

## ADDED Requirements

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
A windmill SHALL turn only its own stones and the one machine on its floor,
and SHALL join no network, until a later tier brings batteries.

#### Scenario: A windmill beside a pole
- **WHEN** a windmill stands within a cell of a pole
- **THEN** the pole's network gains no supply from it

