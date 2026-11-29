## ADDED Requirements

### Requirement: The field guide has a plants tab

The field guide SHALL have a Plants tab beside its Fish tab, listing every
crop of the roster. Each crop's entry SHALL show the climates it grows in,
its days to ripe, the produce and seeds a ripe crop gives, where its seeds
come from, a small map of the planet with where it can grow marked by the
planting rule, and a "Show on map" button that opens the map with that
crop's plant overlay.

#### Scenario: Show a crop on the map

- **WHEN** the player presses "Show on map" on a crop's entry
- **THEN** the map opens with the plant overlay of that crop

#### Scenario: The overlay is cleared on leaving

- **WHEN** the map is closed with a plant overlay up
- **THEN** the map next opens without it

#### Scenario: Opened on the seed in hand

- **WHEN** the player presses J holding a crop's seed
- **THEN** the guide opens on the Plants tab at that crop
