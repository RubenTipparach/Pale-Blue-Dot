# Player: infrastructure tree

## Purpose

A third mission tree, for phase 4a: stoneworks, roads, town walls, a town
grown on the grid and early power. Proposed; nothing here is built.

## ADDED Requirements

### Requirement: The infrastructure tree is its own tree

The infrastructure tree SHALL be read from its own file, counted into its
own record (`infrastructure_missions`) and shown on its own tab of the
Missions screen. Every mission SHALL have exactly one parent but the root, no
mission of another tree SHALL be its parent, and an extra need across trees
SHALL be a hidden `after` gate.

#### Scenario: Three trees, three records

- **WHEN** an infrastructure mission is done
- **THEN** the `infrastructure_missions` record changes and neither the
  starter tree's `missions` record nor the `town_missions` record does

### Requirement: The tree opens with the town's first job

The infrastructure tree SHALL open when the town tree's "A job from the
board" is done, and its tab SHALL not be shown before then.

#### Scenario: The first job handed in

- **WHEN** the player hands in the job that finishes "A job from the board"
- **THEN** the infrastructure tree is open at its root, "Build a grinder"

### Requirement: The roads belong to the infrastructure tree

The missions Build a grinder, Crush stone, Build a mixer, Mix gravel, Mark a
road, Pave it and Join a town SHALL be missions of the infrastructure tree
under their existing ids, and not of the town tree, whose Carts branch SHALL
hang off "A job from the board".

#### Scenario: The town tree without roads

- **WHEN** the town tree is shown
- **THEN** it has no road mission, and "Make wheels" opens once "A job from
  the board" is done

### Requirement: A save keeps every road mission it has done

On opening a world whose town record holds any moved road mission, the game
SHALL write the infrastructure record with each moved mission done, or open
with its counts, as the town record had it, SHALL leave the town record as it
was, and SHALL never pay a moved mission's coins a second time.

#### Scenario: Paved before the move

- **WHEN** a world whose town record has "Pave it" done and "Join a town" at
  0 of 1 is opened with this tree for the first time
- **THEN** the infrastructure tree has "Pave it" done and "Join a town"
  open, the purse is unchanged, and the town record is unchanged

### Requirement: Power is a branch of the infrastructure tree

Early power's missions SHALL be the infrastructure tree's Power branch, its
first mission hanging off "Build a grinder" with a hidden gate on the starter
tree's "The iron age".

#### Scenario: A grinder but no iron

- **WHEN** "Build a grinder" is done and the starter tree's "The iron age" is not
- **THEN** "Cut gears" is locked, and opens when "The iron age" is done

### Requirement: A recipe a mission leads to is locked until that mission

Every recipe made at the workbench or by hand that belongs to a mission
branch SHALL be named in the unlocks of a mission of that branch, and SHALL
NOT be craftable at any station until a mission naming it is done, unless
the world already holds what it makes. Every recipe a mission asks for
SHALL be open once the missions before it are done.

#### Scenario: The tank engine before and after

- **WHEN** a world has not done "A freight car" and holds no tank engine
- **THEN** the tank engine shows as a locked silhouette naming that
  mission, and it cannot be built
- **AND WHEN** "A freight car" is done
- **THEN** the tank engine can be built at a finished rail yard

#### Scenario: A world that already made one

- **WHEN** a world saved before this change has a coke oven placed
- **THEN** the coke oven's recipe stays open, whatever its missions

### Requirement: Towns ask for structures and pay for them well

A town SHALL post at most one asked structure at a time, chosen from the
structures of its stage (a trading post, house, inn, market stall or well
from the village, a church from the town stage), and SHALL hand it in, paying coins scaled
by the preset's piece count with a floor, when a site of that preset is
finished inside its claim. The player MAY build the same structure unasked.

#### Scenario: An inn for a village

- **WHEN** a town asks for an inn and the player finishes an inn site inside that claim
- **THEN** the mission is handed in and pays at least the asked-build floor

#### Scenario: Built elsewhere

- **WHEN** the player finishes an inn site outside the asking town's claim
- **THEN** the town's ask stays open and nothing is paid
