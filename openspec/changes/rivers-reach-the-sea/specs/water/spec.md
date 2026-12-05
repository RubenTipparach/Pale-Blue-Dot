## ADDED Requirements

### Requirement: A river reaches the sea (generator version 17)
In a world of generator version 17 or later, every river's water SHALL join
the open sea: from its last reach, through water whose surface never rises,
to deep water, with no dry column between. Sea-level water shut in by land
SHALL NOT end a river; the river runs through it and on to the sea at the
sea's level. Worlds of earlier versions keep their rivers as they were made.

#### Scenario: Every mouth of a new world
- **WHEN** the columns of a version 17 world are flooded from the water in every river's last reach, through water no higher than the column before
- **THEN** every flood reaches the open sea

#### Scenario: A river that meets a landlocked pool
- **WHEN** a version 17 river runs into sea-level water that land shuts in
- **THEN** it leaves by a channel at the sea's level that reaches the open sea

#### Scenario: An older world
- **WHEN** a world of generator version 16 or earlier is opened
- **THEN** its rivers and their ground are what they were, cell for cell

### Requirement: A river meets the sea at the sea's level (generator version 17)
In a world of generator version 17 or later, a river's mouth SHALL hold
water at the sea's level beside the sea's own water. Where the river's
water is at the sea's level, its banks and levee SHALL NOT stand over ground
that is under the sea without the river; at the foot of a fall, where the
river is still over the sea, a levee over such ground SHALL stand no more
than a layer over that water.

#### Scenario: At a mouth
- **WHEN** the last column of a version 17 river's channel is read
- **THEN** its water stands at the sea's level and a neighbouring column is the sea's own water
