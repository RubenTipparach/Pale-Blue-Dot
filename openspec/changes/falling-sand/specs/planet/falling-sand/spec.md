## ADDED Requirements

### Requirement: Disturbed sand falls
After an edit, the run of sand resting on the edited layer SHALL fall straight
down its column through air and water to the first other layer, what it fell
through rising in order into the room it left, writing only changed layers,
at most 64 per edit.

#### Scenario: Dug from under
- **WHEN** the layer under a stack of sand is dug out
- **THEN** the stack drops one layer and the top layer it left is air

#### Scenario: Into water
- **WHEN** sand is placed over a pond
- **THEN** it lies on the pond's bed and the pond holds as much water as before

### Requirement: Only an edit moves sand
Generated ground and saved edits SHALL never be scanned for unsupported sand;
sand already hanging SHALL stay until an edit lands on or right under it.

#### Scenario: An old save
- **WHEN** a save holding sand over air is opened and edited elsewhere
- **THEN** the sand stays, and falls once a block is placed right under it

### Requirement: Falls are authored world changes
The server SHALL settle every edit it takes, in single player and
multiplayer alike, and journal each fall through the durable path under the
author `@wsand:cell/<cell>`, sending it to every player as a change.

#### Scenario: Journaled
- **WHEN** a player digs under sand
- **THEN** the store holds the fall's writes under the sand author, after the dig
