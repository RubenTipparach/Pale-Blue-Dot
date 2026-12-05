# Debug mode

## ADDED Requirements

### Requirement: A fast build is in debug mode
A build made with the `fast` profile SHALL run in debug mode, and a release
build SHALL NOT unless `--debug` is passed; `--no-debug` SHALL turn it off.

#### Scenario: The flags override the build
- **WHEN** a fast build is started with `--no-debug`
- **THEN** build costs are paid as in play

### Requirement: Building is free in debug mode
In debug mode every build cost SHALL be met and SHALL take nothing from
the pack or a supply crate, and the save SHALL hold no stock the player
did not have.

#### Scenario: An empty pack pays a bill
- **WHEN** a site piece or a ship is paid for from an empty pack in debug mode
- **THEN** it is paid and the pack is unchanged

### Requirement: The ship builder's grid is hexes
The ship builder SHALL draw its design grid as hex wells at the hex
spacing, and SHALL map the cursor to a cell through hex coordinates.

#### Scenario: A click in a well's tip
- **WHEN** the cursor is inside a well's pointed tip
- **THEN** that well's cell is chosen, not its neighbour's

### Requirement: The ship builder previews the design
The ship builder SHALL show the design drawn from the ships' own mesher,
turned only by the viewer, and redrawn only when the design or the turn
changes.

#### Scenario: A placed cell shows
- **WHEN** a block is laid on the grid
- **THEN** the preview is drawn again with it
