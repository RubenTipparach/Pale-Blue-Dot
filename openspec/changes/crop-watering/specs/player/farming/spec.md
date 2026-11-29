## ADDED Requirements

### Requirement: A crop is watered from the bucket with F
With a water bucket in the selected slot, F on a growing crop that is not
ripe and was not watered in the last `water_days` SHALL water it: no water
block is placed, one `bucket_waterings`th of the bucket is used, and the
crop grows `water_speed` times as fast for `water_days`. The bucket SHALL
become an empty bucket when its sips and waterings together use it up. A
watering SHALL count for the starter missions' pour water step, as a poured
block does.

#### Scenario: Ten waterings
- **WHEN** the player waters ten crops from one full water bucket
- **THEN** no water block is placed and the bucket in hand is empty

#### Scenario: An old plot
- **WHEN** a plot line saved before watering existed is read
- **THEN** it reads as never watered and grows as it did

### Requirement: Sowing says what it does and why not
With a seed selected, F on bare tilled soil SHALL offer and do the sowing,
named "Plant <seed>". A refused sowing SHALL say plainly why: the ground is
not tilled, something is growing there, or the climates the crop needs.

#### Scenario: Chili in a meadow
- **WHEN** the player sows chili seed on tilled soil in a temperate meadow
- **THEN** nothing is sown and the note says "Needs a hot climate"
