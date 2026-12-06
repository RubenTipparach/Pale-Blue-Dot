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

### Requirement: A river's water meets the sea's top in one surface
Water drawn on the sea's layer (the first layer over the sea's level) SHALL
come down to the sea's level at every edge it shares with the sea's open
top, so a river's spill over the sea and the sea's top meet with no step and
no face standing over the sea. Corners that falling water touches are drawn
by the waterfall rule. This is drawing: the rule's water is not changed, and
it holds for worlds of every generator version.

#### Scenario: A fall's spill over the sea
- **WHEN** flowing water stands on the sea's layer beside the sea's open top
- **THEN** its drawn top is at the sea's level along that edge, and no side face stands over the sea there

### Requirement: A river comes down to the sea without terraces (generator version 18)
In a world of generator version 18 or later, along a river's last four
lattice cells to the sea, the river's water SHALL come down at most a layer
from one ceiling sample to the next (rapids), except a fall, one a reach, where
easing it would cut the river more than 8 m under its own level (a cliff
coast); it SHALL NOT come down as flat pools with steps of two to eight
layers between them. Its mouth's reach SHALL widen to twice the river's
width at the sea. Worlds of earlier versions keep their rivers as made.

#### Scenario: A river's last cells
- **WHEN** the water's ceilings along a version 18 river's last four cells are read down to the sea
- **THEN** every step between samples is a layer or less, or a fall of more than eight layers

#### Scenario: An older world
- **WHEN** a world of generator version 17 or earlier is opened
- **THEN** its rivers, their pools and their ground are what they were, cell for cell

### Requirement: Fast water is white
A flowing top whose flow runs faster than the configured speed SHALL be
drawn with white water streaked along its flow, in every world. Falling
faces and tops at a fall's lip SHALL keep the waterfall rule's look.

#### Scenario: Rapids
- **WHEN** a flowing top runs at the fastest speed the mesher gives
- **THEN** it is drawn whitened, by at most the configured weight
