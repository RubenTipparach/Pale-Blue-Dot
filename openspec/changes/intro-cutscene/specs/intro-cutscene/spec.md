## ADDED Requirements

### Requirement: A bedroll and a night's sleep close the trunk
The starter trunk SHALL have two missions after Fire: Bedroll (craft and
place a bedroll made from plant fibre) and Sleep (sleep in it). The branches
SHALL open when Sleep is done, except that a branch already open in a saved
world SHALL stay open.

#### Scenario: An old world
- **WHEN** a world saved with Fire done and its branches open is opened
- **THEN** its branches stay open, and Bedroll and Sleep are offered

### Requirement: The intro plays once, then the player picks a branch
Sleeping SHALL run the clock to night, and then the intro cutscene SHALL
play once per world. On waking, the player SHALL be offered the branches to
choose which to follow first; every branch SHALL stay open whatever is
chosen.

#### Scenario: Sleeping by day
- **WHEN** the player sleeps in the bedroll at noon
- **THEN** the sky turns to night, the cutscene plays, and the branch
  picker opens by the bedroll in the morning
