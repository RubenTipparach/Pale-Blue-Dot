## ADDED Requirements

### Requirement: A crop grows by its moisture
Every crop cell SHALL have a moisture level from 0 (dry) to 1 (waterlogged)
that falls on world time at the climate's drying rate, and the crop SHALL
grow at the rate the configured moisture curve gives: no growth when dry,
fastest in the optimum band, slower again when soaked. Growth SHALL be
derived from the stored moisture and growth in closed form, writing nothing
while the crop grows.

#### Scenario: Watered to the optimum
- **WHEN** a wheat crop is held at moisture 0.65 by a flume for a game day
- **THEN** it has grown one and a half game days' worth

#### Scenario: Waterlogged
- **WHEN** a crop stands at moisture 1.0 for a game day
- **THEN** it has grown 0.4 of a game day's worth

### Requirement: A dry crop says how long it has, then withers
A crop whose moisture reaches 0 SHALL stop growing and show "Needs water"
with the game hours left, counting down from 24. Water added before the
countdown ends SHALL keep its growth. At 0 hours left the crop SHALL wither
for good; the use key SHALL clear a withered crop and give one seed.

#### Scenario: Watered in time
- **WHEN** a crop has been dry for 20 game hours and is watered from the bucket
- **THEN** it grows again from where it stopped

#### Scenario: Left dry
- **WHEN** a crop has been dry for 24 game hours
- **THEN** it is withered, and using it clears the plot and gives one seed

### Requirement: Bucket, rain, flume and aqueduct water crops; salt water does not
F with a water bucket SHALL add the configured share of moisture and use a
tenth of the bucket; rain SHALL add moisture each game hour on a cell open to
the sky in the loaded area; a cell watered by a running noria flume or
aqueduct outlet SHALL not dry below the irrigated level. Salt water SHALL
water nothing.

#### Scenario: A flume and a storm
- **WHEN** a cell under a running flume is rained on all day
- **THEN** its moisture rises past the irrigated level and its crop slows

#### Scenario: Salt water
- **WHEN** an aqueduct fed from the sea runs to a field
- **THEN** no cell of the field is watered

### Requirement: No crop in an existing save dries or dies on load
The first time a world opens under this rule a single record SHALL note the
world time. A plot with no moisture of its own SHALL be read by the old rule
up to that time and as watered to the configured migrated level from it, so
that every crop is at the stage it had and none withers on load. No plot
SHALL be written on load.

#### Scenario: An old field
- **WHEN** a save with crops sown before this change is opened
- **THEN** every crop is at the stage it had before, and none withers within the first game day

### Requirement: The water rule is the server's
The moisture, growth and wither rule SHALL be one set of pure functions in
`pbd-core`, run by the server (the host in single player), which alone
writes plot records; a joined player's watering SHALL be a request the
server accepts by the same rule. A step over many hours at once SHALL give
the same records as stepping hour by hour.

#### Scenario: A joined player waters
- **WHEN** a joined player and the host each water a crop from the bucket
- **THEN** both plot records hold the same moisture by the same rule
