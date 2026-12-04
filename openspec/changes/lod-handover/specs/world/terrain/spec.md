# Terrain: the column tier hands over at a landing

## ADDED Requirements

### Requirement: A cell whose record a landing changes dissolves

When a fine set lands and dissolves from the one it replaces, every finest
cell both sets lay whose drawn record differs between them (a cell entering or
leaving the column tier, reconciled in one set and not the other) SHALL be
drawn from the old set's record in the old half of the dissolve and from the
new set's in the new half, and its column faces SHALL be drawn in the new half
only, so it changes over the dissolve and not in one frame. The dissolve SHALL
end `lod_fade_s` after the landing.

#### Scenario: A cave mouth enters the tier

- **WHEN** a landing brings a cave mouth's cell into the column tier
- **THEN** its lowered cap and its voxel faces dissolve in over `lod_fade_s`, and nothing is dithered after it

#### Scenario: The handover bits do not outlive a landing

- **WHEN** the landing after next writes the half a handover bit was set in
- **THEN** the next dissolve names the other bit, and no stale mark lists a cell twice
