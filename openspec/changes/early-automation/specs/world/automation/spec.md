# Automation Specification

## ADDED Requirements

### Requirement: Phase 4 automation runs on mechanical power
While the build plays phase 4, a belt's drive, a saw bench, a grinder and a
mixer SHALL take their share from a shaft network that reaches them, and
the recipes of the daylight switch, the lever and the electric fence SHALL
NOT be offered until the build plays phase 5. A piece of any of these
already placed in a world SHALL keep working by the rule it was built with.

#### Scenario: A belt beside a gearbox
- **WHEN** a belt's drive stands beside a gearbox on a shaft network at a share of 0.5 with goods on the belt
- **THEN** the belt carries at half its rate, and draws on the shaft network and on no line

#### Scenario: A lever in an old save
- **WHEN** a save with a lever set off on a line is opened
- **THEN** the line past the lever is still cut


### Requirement: A powered station with a standing order runs on its own
A station with power and a standing order SHALL queue the order's recipe,
taking its inputs from the hopper over it, whenever the hopper holds them and
the bin beside or under it has room for the outputs, and SHALL put each
finished job's outputs in the bin. A station with no power, no hired hand,
an empty hopper or a full bin SHALL queue nothing and lose nothing.

#### Scenario: A grinder runs out of stone
- **WHEN** a motor grinder with a standing order for crushed stone has 4 stone in its hopper
- **THEN** it makes two jobs of crushed stone into its bin and then waits with "Hopper empty"

### Requirement: Chutes move goods only downhill
A chute SHALL join a bin to a hopper at most 2 cells away and at least 1
layer lower for each 2 cells, and SHALL move at most 2 items a second. A
chute that would run level or uphill SHALL be refused.

#### Scenario: A chute placed level
- **WHEN** the player sets a chute from a bin to a hopper on the same layer
- **THEN** it is refused and nothing is taken from the pack

### Requirement: A chain settles as one line by the world
The automation world process SHALL settle each chain of joined pieces every
10 world seconds, when one of its pieces is opened, and when its network's
share changes, and SHALL write each settle as one journal line naming the
chain as its author. A settle SHALL move goods from what the slots hold at
that moment and SHALL never write a field the player wrote.

#### Scenario: The player takes flour between settles
- **WHEN** the player takes all the flour from a windmill's bin 4 s after a settle
- **THEN** the next settle adds only the flour made since and does not put back what was taken

### Requirement: The noria and the aqueduct irrigate by the crop water rule
A tilled cell within the reach of a running noria's flume, or of an
aqueduct's outlet carrying fresh water, SHALL be irrigated: by `crop-water`'s
rule it SHALL not dry below the irrigated level while the water runs. An
aqueduct carrying salt water SHALL irrigate nothing.

#### Scenario: A field half in the flume's reach
- **WHEN** wheat is sown on cells inside and outside a flume's reach at the same moment and no one waters it
- **THEN** the irrigated wheat grows on and the rest needs water once its cells dry

### Requirement: An aqueduct runs downhill on the water rule's grade
An aqueduct, wood or stone, SHALL be traced from a source to an outlet and
SHALL be refused where it rises, where it runs further on one level than the
water rule's range, where a support is taller than its build allows, or where
a span between supports is longer than its build allows. Its water SHALL be
fresh or salt by its source and SHALL never become liquid cells of the water
rule.

#### Scenario: A trace uphill
- **WHEN** the player stakes an aqueduct whose next cell is a layer higher than the last
- **THEN** the ghost is red at that cell with "Runs uphill" and nothing is set out

#### Scenario: Wood against stone
- **WHEN** the player stakes a run 6 layers above the ground at a support
- **THEN** a wooden build is refused with "Too high" and a stone build is accepted

### Requirement: Aqueduct boats carry goods downhill
A loader on an aqueduct with boats in its slots SHALL put up to one stack of
one kind into a boat at most once every launch time, the boat SHALL float to
the outlet at the configured speed while water runs, and an unloader there
SHALL put its cargo into the bin under it and keep the empty boat. A full bin
SHALL hold the boats in the channel and lose nothing.

#### Scenario: Flour down the valley
- **WHEN** a windmill's flour bin is chuted into a loader with boats at the head of a 20-cell aqueduct
- **THEN** the flour arrives in the bin under the unloader 40 s after each launch, and the boats wait in the unloader

### Requirement: A powered belt moves goods level or a little uphill
A belt run SHALL move goods from a bin to a hopper at most the configured
items a second, rising at most one layer per 2 cells over at most 12 cells,
at its network's share, and SHALL stop and hold its goods at a share of 0.

#### Scenario: A belt with no power
- **WHEN** the sluice is shut on the mill that feeds a belt carrying gravel
- **THEN** the belt stops with "No power" and the gravel on it stays

### Requirement: Nothing in transit is an entity
Goods moving on a chute, a belt, through a hopper or in an aqueduct's boats,
and the boats themselves, SHALL be drawn from the chain's settled state in
batches and SHALL NOT be entities or physics bodies.

#### Scenario: A busy chute
- **WHEN** a chute moves 2 items a second for a minute
- **THEN** the number of entities in the world does not change
