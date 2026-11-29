## ADDED Requirements

### Requirement: The field guide reads as a wiki

The field guide's species list SHALL scroll, with a visible scroll bar while
it is longer than the page, and the wheel SHALL scroll the pane under the
pointer. The entry SHALL scroll too when it is longer than the page. Each
species' entry SHALL show a small map of the planet with the water where it
can spawn now highlighted, decided by the spawner's own rule, and a "Show on
map" button that opens the map with that species' fish overlay.

#### Scenario: A long roster

- **WHEN** the roster is longer than the list's height and the wheel turns
  over the list
- **THEN** the list scrolls and its scroll bar shows

#### Scenario: Show on map

- **WHEN** the player presses "Show on map" on a species' entry
- **THEN** the map opens with the fish overlay of that species
