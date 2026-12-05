## ADDED Requirements

### Requirement: One rule decides where a crop grows
Whether a crop grows at a place SHALL be decided by one rule, read from the
place's direction and height: a place has its biome's climate and its
band's (cold past the cold latitude or above the mountains, hot where the
moisture is a desert's or a jungle's, temperate between, none under the
sea), and a crop SHALL grow there if it grows in either. The planting check,
the seeds found by digging or tilling, and the field guide's plant map SHALL
all ask this rule.

#### Scenario: A swamp in the jungle
- **WHEN** the player plants chili seed on tilled soil in a swamp whose
  moisture is the jungle's
- **THEN** the chili is planted

#### Scenario: Chili in the fields
- **WHEN** the player plants chili seed on tilled soil in temperate fields
- **THEN** nothing is planted and the note says "Needs a hot climate"

### Requirement: A seed is found only where its crop grows
A seed turned up by digging or tilling a grassy cell SHALL be the seed of a
crop that grows at that place by the planting rule, and a wild plant SHALL
stand only where its crop grows by the planting rule, on every generator
version a save can name.

#### Scenario: Digging in the fields
- **WHEN** the player digs grassy cells in temperate fields
- **THEN** no chili seed is found and no wild chili grows there

#### Scenario: Digging in the desert
- **WHEN** the player digs desert sand
- **THEN** some cells turn up chili seed, which plants on tilled soil there
