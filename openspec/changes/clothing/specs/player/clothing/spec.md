# Player: clothing

## ADDED Requirements

### Requirement: The loom makes garments a player can wear

The loom SHALL cut shirts and trousers from cloth into the player's
wardrobe, and a worn garment SHALL be drawn on the player's figure.

#### Scenario: A shirt from the loom

- **WHEN** the player cuts a shirt at the loom with 3 cloth in the pack
- **THEN** the cloth is taken and a blank shirt is in the wardrobe

### Requirement: The dye station paints a garment's texture

The dye station SHALL let the player paint a garment's 16 by 16 texture in
the game's palette, with only colours whose dye is carried, and SHALL save
the pixels to the garment.

#### Scenario: A locked colour

- **WHEN** the player has no blue dye
- **THEN** blue cannot be painted with
