# Automation Specification

## ADDED Requirements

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

### Requirement: Watering only speeds a crop
A tilled cell within the reach of a noria's flume SHALL be watered, and a
watered crop SHALL grow 1.5 times as fast. An unwatered crop SHALL grow
exactly as it does without this change.

#### Scenario: A field half in the flume's reach
- **WHEN** wheat is sown on cells inside and outside a flume's reach at the same moment
- **THEN** the watered wheat is ripe first and the rest ripens when it would have without the noria

### Requirement: Nothing in transit is an entity
Goods moving on a chute or through a hopper SHALL be drawn from the chain's
settled state in batches and SHALL NOT be entities or physics bodies.

#### Scenario: A busy chute
- **WHEN** a chute moves 2 items a second for a minute
- **THEN** the number of entities in the world does not change
