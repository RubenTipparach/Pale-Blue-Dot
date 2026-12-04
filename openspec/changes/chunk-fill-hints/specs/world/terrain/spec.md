# Terrain: a column no cave can reach is built without the carve

## ADDED Requirements

### Requirement: The fill hint never changes a column

The column tier SHALL build a column whose direction no gathered worm can
reach as the solid generated column with its edits applied, skipping the cave
carve and the seals, and that column SHALL be identical, layer for layer, to
the one the full carve builds, including where the column holds edits.

#### Scenario: A tier built with and without the hint

- **WHEN** the column tier is built at the same anchor with the fill hint on and off
- **THEN** every column, record and light word is the same
