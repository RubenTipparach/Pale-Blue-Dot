# World: town growth

## Purpose

How a player founds, plans and grows a town on the hex grid, how towns grow
and empty by themselves over world time, and how all of it is stored so that
no save loses a town or anything a player made.

## ADDED Requirements

### Requirement: A town is founded by finishing a town hall with a charter

The game SHALL let a player set out a town hall preset only with a town
charter in the pack, and SHALL found a town when the hall's last piece is
built: the charter is used up, a `charter` record is written with the player
as its author, and the town is a hamlet with a claim round the hall.

#### Scenario: Raising a hall

- **WHEN** the player builds the last piece of a town hall site with a
  charter in the pack
- **THEN** the charter is gone from the pack, a `charter` record names the
  player as founder, and the town is a hamlet with no residents

#### Scenario: No charter

- **WHEN** the player tries to set out a town hall with no charter in the
  pack
- **THEN** the site is refused with its reason and nothing is written

### Requirement: A claim is whole cells round the hall and never overlaps another

A town's claim SHALL be the cells within a hex distance of its hall's door
cell that its stage names, and SHALL never come within the configured gap of
another town's claim. A hall whose hamlet claim would break the gap SHALL be
refused before it is set out.

#### Scenario: Too close to a town

- **WHEN** a town hall is aimed where its claim would come within the gap of
  a world town's claim
- **THEN** the hall's ghost is red with the claim's reason naming that town

#### Scenario: A claim grows with the stage

- **WHEN** a hamlet becomes a village
- **THEN** its claim's radius is the village's, short of any other claim

### Requirement: Plots are runs of whole cells that front a street

The town plan SHALL hold plots of 1 to the configured most cells, each
contiguous, inside the claim, of one kind (house, field, pasture, market,
workshop or civic), not overlapping another plot, with at least one cell
touching a street or road cell. A plot that breaks a rule SHALL be refused
with its reason and SHALL NOT be stored.

#### Scenario: A plot off the street

- **WHEN** the player paints a house plot none of whose cells touches a
  street, a marked street or a road
- **THEN** the plot is shown red with "Needs a street" and the charter is
  unchanged

#### Scenario: A plot along the road

- **WHEN** the player paints three cells beside the world road as a house
  plot
- **THEN** the charter holds a house plot of those three cells, by exact key,
  with the town's flag on

### Requirement: The needs are shares counted from records

The town's needs SHALL be counted by one function in `pbd-core` from its
records alone: housing from beds in finished houses, food from the town
store, water from wells and open water in the claim, work from worked plots
and buildings, and, at town stage, power from its lamps on a live line. Each
SHALL be a share of what its residents need, with the numbers from
`assets/config/town_growth.ron`.

#### Scenario: A well short

- **WHEN** a town of 20 has one well and no open water
- **THEN** its water share is 16 of 20

#### Scenario: Food sold at the market

- **WHEN** the player sells ten fish at a town's market
- **THEN** the town's store holds twenty food more and the player is paid

### Requirement: People move in and leave one household a day

Once a world day the town growth step SHALL move one household into free
beds when food and water are met in full and work is met to the configured
share, and SHALL move the newest household out when food or water has been
short the configured number of days running. No more than one household SHALL
arrive and one leave in a day.

#### Scenario: A town with room

- **WHEN** a town has four free beds, its food and water met and its work
  met to 80% at dawn
- **THEN** one household moves into the free beds and none leaves

#### Scenario: A hungry town

- **WHEN** a town's food has been short three days running at dawn
- **THEN** its newest household leaves and its house is empty

### Requirement: Stages are reached and never lost

A town SHALL become a village at the configured population with a well and a
built market plot, and a town at the configured population with a workshop,
an inn and a paved road joined to another town. A stage once reached SHALL be
kept, with its claim and unlocks, whatever the population does after.

#### Scenario: A village

- **WHEN** a hamlet of 16 has a well and a built market stall at dawn
- **THEN** it is a village and its claim grows

#### Scenario: A town that shrinks

- **WHEN** a town falls to 30 residents
- **THEN** it is still a town and keeps its claim and unlocks

### Requirement: The town builds only where it may and never over the player

From village stage the town builder SHALL set out at most one site a day for
its most pressing want it can answer, on a free plot of the right kind with
the town's flag on, from a preset whose bill is in the town store, authored
as the town. Every proposal it makes SHALL be checked whole against the yield
set, and one that touches a cell, piece or record field the player touched
SHALL be refused and SHALL write nothing.

#### Scenario: Building a house

- **WHEN** a village is short of beds and has a free house plot with its flag
  on and a cottage's bill in its store
- **THEN** a cottage site is set out on that plot, authored by the town, and
  the bill leaves the store

#### Scenario: A plot kept for the player

- **WHEN** the only free house plot is marked kept for the player
- **THEN** the town sets out no house site

#### Scenario: A player's piece in the way

- **WHEN** a site the town would set out covers a cell the player dug
- **THEN** the proposal is refused whole and nothing is written

### Requirement: An empty house goes dark, then weathers, and is never removed

A house with no residents SHALL be drawn with its lamps and candles unlit
once it has been empty the configured days. A town-built or world house
empty for the configured longer time SHALL gain the weathered flag and be
drawn with its kit's weathered textures. No piece SHALL be removed by
abandonment, and a building the player built SHALL never be weathered.

#### Scenario: Empty ten days

- **WHEN** a town's house has had nobody in it for ten world days
- **THEN** at night its door lamp and windows are dark

#### Scenario: The player's empty house

- **WHEN** a house the player built has stood empty for sixty world days
- **THEN** its record has no weathered flag and all of its pieces stand

### Requirement: World towns keep what they are when growth begins

The first steward run under this change SHALL give every world town a
`town_life` record, authored as the world's creation, holding its stage by
kind, its template's people as households, a starting store, and growth plots
laid by a versioned rule outside its template's footprint. No template
building SHALL be moved or rebuilt.

#### Scenario: An old save

- **WHEN** a save written before this change is opened
- **THEN** every town has the buildings and people it had, and each world
  town has a `town_life` record whose households are those people

### Requirement: Growth runs only on the world clock

The town growth and town builder processes SHALL run on the world clock,
which advances only while the world is played, and SHALL step every due
world day in order; a step for many days at once SHALL give the same records
as stepping them one by one.

#### Scenario: Closed overnight

- **WHEN** a world is closed and opened again a day later in real time
- **THEN** no world day has passed and no town has grown or emptied

#### Scenario: Catching up

- **WHEN** the steward steps three due days at once
- **THEN** the records equal those of three single steps
