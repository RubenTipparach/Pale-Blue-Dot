## ADDED Requirements

### Requirement: Every wild plant has its own propagule
Each tree species SHALL have its own sapling good, the cactus a cutting, the
fern a frond and grass a seed, each in the append-only goods table with an
icon and a locale name. Felling a tree SHALL drop its own species' sapling
at `saplings.ron`'s roll, in the same saved line as the log. Digging a
grassy cell that gives no crop seed MAY give grass seed, or a fern frond
where the biome grows ferns, the same for the same cell every time.

#### Scenario: Felling a palm
- **WHEN** the player takes the last log of a palm whose roll drops
- **THEN** a palm sapling is in the pack with the log

### Requirement: Propagules are planted on open ground where they grow
The right button with a propagule in hand SHALL plant it through the
server's rule on ground of its kind (earth, sand, earth or snow, or bare
dirt for grass) with air over it, in one of its climates, where nothing
grows or stands, spending one and saving a `plant` record with the slots in
one line. It SHALL refuse anywhere else, with a plain note.

#### Scenario: A cactus off sand
- **WHEN** the player plants a cactus cutting on grass
- **THEN** nothing is planted and the note says "Needs sand"

#### Scenario: A fern in the cold
- **WHEN** the player plants a fern frond on tundra grass
- **THEN** nothing is planted and the note says "Too cold here"

### Requirement: A planted plant grows and is drawn while it grows
A planted plant's stage SHALL be derived from its planting time and the
clock; it SHALL be drawn at its stage's size while growing and at full size
once grown, lit as the terrain is. A grown planted tree SHALL be worked for
logs as a generated one is and, once spent, free its cell.

#### Scenario: Growth across a reload
- **WHEN** a sapling is planted, the save is closed and reopened, and its
  days pass
- **THEN** the record reads back and the tree is grown and can be felled

### Requirement: Old saves and the old sapling are unchanged
A save holding no `plant` record SHALL load unchanged; the generic `sapling`
good SHALL keep its rule of regrowing a felled cell's own tree.

#### Scenario: An old pack
- **WHEN** a save from before this change with saplings in the pack opens
- **THEN** the saplings are there and plant on a felled tree's ground
