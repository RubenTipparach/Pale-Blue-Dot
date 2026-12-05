## ADDED Requirements

### Requirement: A chest and a workbench are drawn as models
A placed chest or workbench SHALL be drawn as a model standing in its cell,
not as a hex of terrain. The cell SHALL stay solid (to all but the player, below): blocking
light, aimed at, dug and saved as before.

#### Scenario: The terrain does not draw a chest's cell
- **WHEN** a column holds a chest on its top layer
- **THEN** its drawn runs end below the chest, and the chest's layer is still solid

### Requirement: The player walks through chests and workbenches
A placed chest or workbench SHALL NOT stop the player's body, and SHALL stay
a block to everything else (drops, creatures, carts, light, water, the aim
ray, digging).

#### Scenario: Walking into a workbench
- **WHEN** the player walks on level ground into a cell holding a workbench or a chest
- **THEN** the player passes through it at the ground's height, and a stone block in the same place is still stepped onto

### Requirement: A block aimed past a station is set beside it
A block placed with the ray on a chest or a workbench SHALL go on the ground
the ray meets past it if that cell is open, else in the free cell beside the
station nearest where the ray met the ground, and SHALL be refused with a
note only when there is none.

#### Scenario: A second workbench beside the first
- **WHEN** the player aims at the grass beside a placed workbench, inside its cell, and places another
- **THEN** the new workbench stands in the free cell beside the first nearest the aim, not on top of it and not under the player
