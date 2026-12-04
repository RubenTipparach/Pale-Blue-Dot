## ADDED Requirements

### Requirement: A night's sleep closes the trunk
The starter trunk SHALL have one mission after Fire, A night's sleep: craft
a bedroll from plant fibre, set it down, and sleep in it. The branches SHALL
open when it is done, except that a branch already open in a saved
world SHALL stay open.

#### Scenario: An old world
- **WHEN** a world saved with Fire done and its branches open is opened
- **THEN** its branches stay open, and A night's sleep is offered

### Requirement: The intro plays once, then the player picks a branch
Sleeping SHALL run the clock to night, and then the intro cutscene SHALL
play once per world. On waking, the player SHALL be offered the branches to
choose which to follow first; every branch SHALL stay open whatever is
chosen.

#### Scenario: Sleeping by day
- **WHEN** the player sleeps in the bedroll at noon
- **THEN** the sky turns to night, the cutscene plays, and the branch
  picker opens by the bedroll in the morning

### Requirement: A far world is drawn in its own ground's colours
A world seen from afar SHALL be drawn in a map baked from its own generator,
its own tilesets and its own water, and SHALL give way to its near drawing,
and back, by a screen-door cross-fade of a fixed time that starts when the
camera crosses the moment of the change, never by a blend over distance.

#### Scenario: Coming down to Sequoia
- **WHEN** the camera comes within the visit's reach of Sequoia
- **THEN** the far sphere, in Sequoia's own ground and sea colours, fades
  out over the near planet in one second and is gone
