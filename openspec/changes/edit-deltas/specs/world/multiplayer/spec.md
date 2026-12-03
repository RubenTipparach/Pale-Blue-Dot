## ADDED Requirements

### Requirement: A drifted region is caught up by what changed
A client whose copy of a region matched the server's digest at a sequence and
later differs SHALL ask to be caught up from that sequence, and the server
SHALL send only the cells of the region changed after it, each whole, when it
remembers that far back and that is smaller than the region; otherwise the
region whole. A client whose copy still differs after a delta SHALL ask for
the region whole.

#### Scenario: A few changes behind
- **WHEN** a client agreed at a region's sequence and four cells changed after it
- **THEN** the server sends only those four cells, and the client's digest then matches

#### Scenario: Too far behind
- **WHEN** the client's agreed sequence is older than the server remembers
- **THEN** the server sends the region whole
