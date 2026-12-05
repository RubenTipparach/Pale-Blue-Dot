## ADDED Requirements

### Requirement: A player can drop or destroy what they carry
A player SHALL be able to drop the held hotbar stack with Q, drop a stack by dragging it off the pack onto the background, and destroy a stack by putting it into the pack's trash slot. A dropped stack SHALL float as a pickup beyond the pickup magnet, and both SHALL be saved on the durable path.

#### Scenario: Drag off the pack
- **WHEN** a player in the pack picks up 99 sand and clicks the background
- **THEN** the sand is gone from the pack and floats in front of them as a pickup

#### Scenario: Trash
- **WHEN** a player puts 99 soil into the trash slot
- **THEN** the soil is gone and the save's next load agrees

### Requirement: A drop rests on the surface under it
A dropped item SHALL fall to the first surface under it (terrain, a built floor or a ship's deck, as the walker meets them) and rest there; it SHALL sink to the bed through water; and it SHALL fall again when the surface under it is dug away.

#### Scenario: A drop over air
- **WHEN** a drop is made over a dug-out cell
- **THEN** it falls and rests on the ground below it

#### Scenario: Dug from under
- **WHEN** the block under a resting drop is dug
- **THEN** the drop falls to the next surface down
