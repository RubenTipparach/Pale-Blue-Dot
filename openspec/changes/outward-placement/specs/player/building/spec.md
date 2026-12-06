## ADDED Requirements

### Requirement: Shift places a block on the far side of the aimed block
With a block in hand, a place click while Shift is held SHALL put the block into the cell the view ray leaves the aimed block by (a side, five at a pentagon, or the bottom), when that cell is empty, and SHALL place nothing when it is not. A place click without Shift SHALL place as before.

#### Scenario: Bridge outward from a pillar top
- **WHEN** a player on a pillar looks down at its top near the edge and Shift-places a block
- **THEN** the block goes into the side neighbour at the pillar's top layer

#### Scenario: Aimed at the middle
- **WHEN** the ray leaves the aimed block by its bottom into solid ground
- **THEN** nothing is placed with Shift, and without Shift the block goes on top

#### Scenario: A pentagon cell
- **WHEN** the aimed block is in one of the twelve pentagon cells
- **THEN** the far-side block goes into one of its five side neighbours
