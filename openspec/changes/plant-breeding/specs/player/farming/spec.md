## ADDED Requirements

### Requirement: Crops carry a strain of five traits
Every seed, cutting and sown crop SHALL carry a strain whose traits (climate
reach, water need, growth speed, pest resistance, yield) are whole steps
within `max_step` of the wild type, with the sum of positive steps at most
`trait_budget`. A seed, crop or stack saved without a strain SHALL read as
the wild type and grow exactly as before.

#### Scenario: An old seed
- **WHEN** a save written before strains is opened
- **THEN** every seed and crop is the wild type and its growth is unchanged

#### Scenario: Stacks keep strains apart
- **WHEN** a wheat seed of a bred strain is added to a pack holding wild wheat seed
- **THEN** it goes to its own stack

### Requirement: Traits change growth, water, climate, pests and yield
A crop's growing days, unwatered pace, sowing climates, pest chance and
produce SHALL follow its strain's steps through the effects in
`botany.ron`; watering SHALL still multiply its pace by `water_speed`.

#### Scenario: Reach past the native climate
- **WHEN** a wheat strain at climate +2 is sown one band outside wheat's climates
- **THEN** it is sown

### Requirement: Crosses are drawn by the server, seeded
Crossing two cuttings of one species at a botany bench SHALL be decided by
the server and SHALL give `cross_seeds` seeds whose traits are drawn from
the parents', seeded by the world, the bench, the parents and the bench's
cross count, so the same crosses replay the same. A client SHALL never draw
a strain.

#### Scenario: Replay
- **WHEN** the same world replays the same crosses in the same order
- **THEN** the strains are identical

#### Scenario: Different species
- **WHEN** a wheat and a turnip cutting are crossed
- **THEN** nothing is made and the note says "Same kind of plant only"

### Requirement: A strain becomes stable and may be named
A strain selfed `stable_after` times in a row without change SHALL be
stable, its selfings SHALL not drift, and its author MAY name it once.
Harvests SHALL give seeds of the plot's own strain.

#### Scenario: Naming an unstable strain
- **WHEN** the player names a strain that is not stable
- **THEN** it is refused with "Only a stable strain can be named"

### Requirement: Pests strike crops and resistance answers
Once per game day a growing crop SHALL roll, seeded by world, cell and day,
for each pest whose season and climate hold, at `pest_chance` scaled by its
pest resistance. A struck crop SHALL slow or stop and lose yield as
configured, SHALL never die, and SHALL be cleared by plant spray.

#### Scenario: A hardy strain
- **WHEN** a strain at pests +5 and a wild crop grow side by side
- **THEN** the hardy strain's daily chance is a quarter of the wild crop's
