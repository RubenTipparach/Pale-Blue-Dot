## ADDED Requirements

### Requirement: A felled tree may drop saplings
The log that fells a tree SHALL give, in the same saved line, the number of
saplings the cell's roll gives under `saplings.ron` (`drop_chance`,
`drop_count`), the same for the same cell every time, and only if they all
fit in the pack.

#### Scenario: Felling a tree that drops
- **WHEN** the player takes the last log of a tree whose roll drops saplings
- **THEN** the log and the saplings are in the pack, saved in one line

### Requirement: A sapling is planted where a tree was felled
The right button with a sapling in hand on grass, dirt or soil with air over
it, in a cell whose tree is felled and where no sapling grows, SHALL plant
it through the server's rule, spending one sapling, saving a `sapling`
record with the slots in one line; it SHALL refuse anywhere else.

#### Scenario: Planting on open ground
- **WHEN** the player plants a sapling on a cell that grew no tree
- **THEN** nothing is planted and the sapling stays in hand

### Requirement: A planted sapling grows back into its tree
When `grow_days` game days have passed since planting, the world SHALL stand
the cell's tree again and mark the sapling grown in one durable store under
the `sapling` process; the tree SHALL then be felled as any other. A save
with no `sapling` record SHALL be unchanged.

#### Scenario: Growth across a reload
- **WHEN** a sapling is planted, the save is closed and reopened, and the
  game days pass
- **THEN** the cell's tree stands and can be felled again
