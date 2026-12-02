# Ship Building Specification

## Purpose
Ocean ships built of the world's own hex cells (`vehicle-yards`, M23). What
is here is built: a ship's design is solved from its cells, checked, and
floated. The drydock, the builder's panel, the stored record and walking the
decks are still in `openspec/changes/vehicle-yards`.

## Requirements

### Requirement: A hex ship's numbers are solved from its cells as the M23 builder solves them
A hex ship design SHALL be a map of `(q, r, layer)` cells of the world's
size (2.833 m flat to flat, 1 m a layer) to blocks from
`assets/config/ships.ron`, in the ship's own frame with the bow along `+q`.
Its mass, waterline, draft, metacentric height, freeboard, sail area, speeds,
hold, berths, power and endurance SHALL be solved from its cells as the M23
page solves them: the waterline by bisection, flooding every compartment
whose opening it covers and solving again.

#### Scenario: Every preset floats where the page floats it
- **WHEN** each of the eight presets in `ships.ron` is solved
- **THEN** its mass, waterline, GM, freeboard, sail area and speeds match
  `docs/mockups/drydock.html`'s numbers for it

### Requirement: The builder's checks are typed results with their numbers
The checks SHALL be typed results carrying their numbers, never text: a helm
aft on a deck, a rudder hung aft below the waterline, masts stepped on the
keel, floating with at least 1 m of freeboard, GM above zero, every cell
joined, at least two cells in the beam, sails hung from a mast, headroom, a
walk from the gangway to the helm, the machinery's fuel, funnel, shielding
and propellers, and the dock's size. A design SHALL pass only when no check
refuses it.

#### Scenario: An unreachable helm is refused
- **WHEN** the helm stands on a deck with no ladder or stair to it
- **THEN** the checks refuse the design with `HelmUnreachable`

#### Scenario: A one-cell-wide hull is refused
- **WHEN** a hull is one cell wide
- **THEN** the checks refuse it with `TooNarrow`

### Requirement: A hex ship floats by fourteen samples a cell
A hex ship afloat SHALL be buoyed by fourteen samples for each buoyant cell
(seven sub-columns, each two half-layers), whose volumes sum to the cell's,
with the same buoyancy and heave damping as the lofted hulls.

#### Scenario: A dropped ship settles at its solved draft
- **WHEN** a preset is dropped onto calm sea and left for 30 s
- **THEN** its centre of mass stands within 0.1 m of the solved KG less the
  waterline, upright within 2 degrees
