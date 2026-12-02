# World: town growth

## Purpose

How the world's towns grow on the hex grid as the player builds for them,
mostly through their house missions, how they empty when their needs fail
over world time, and how all of it is stored so that no save loses a town or
anything a player made.

## ADDED Requirements

### Requirement: The player founds no town and the town builds nothing

The game SHALL offer no way to found or charter a town. Every building added
to a town SHALL be the player's, built on the building planner's site path;
the town growth process SHALL never set out a site, raise a piece, pave a
cell or repair a house.

#### Scenario: A village short of beds

- **WHEN** a village has a household waiting, no free bed and a free house plot for many days
- **THEN** no site appears on the plot, and the board holds a house mission for that household

### Requirement: A town's claim and plan are its own

Each world town SHALL have a claim of the cells within the hex distance its
stage names (never less than its template's footprint), never coming within
the configured gap of another town's claim, and a plan of plots and streets
inside it. The first plots SHALL be laid once by a versioned rule outside the
template's footprint, authored as the world's creation; the player SHALL be
able to paint more.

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
- **THEN** the plot is shown red with "Needs a street" and the plan is
  unchanged

#### Scenario: A plot along the road

- **WHEN** the player paints three cells beside the world road as a house
  plot
- **THEN** the plan holds a house plot of those three cells, by exact key,
  authored by the player

### Requirement: Wants are posted as missions and a house mission grows the town

Once a world day the town growth step SHALL list the town's wants and post
each it can name on the town's board as a mission, at most the configured
number open. When a household wants to move in and no bed is free, the
mission SHALL be to build a house for that household. A house mission SHALL
be handed in when a house with beds is finished on a house plot or in the
claim, and that household SHALL move in at the next dawn.

#### Scenario: A house for a family

- **WHEN** the player finishes a cottage with its beds on a house plot while
  the board holds "Build a house for the Ashdown family"
- **THEN** the mission is handed in for its coins and the Ashdown household
  lives in the cottage after the next dawn

### Requirement: The needs are shares counted from records

The town's needs SHALL be counted by one function in `pbd-core` from its
records alone: housing from beds in finished houses, food from the town
store, water from wells and open water in the claim, work from worked plots
and buildings, and, at town stage, power from its stoves, boilers and lamp
posts on a live line. Each SHALL be a share of what its residents need, with
the numbers from `assets/config/town_growth.ron`. Power SHALL NOT gate a
stage.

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

A town SHALL become a village at 8 people with a well and a built market
plot, and a town at 24 people with a workshop, an inn and a paved road joined
to another town. A stage once reached SHALL be kept, with its claim and
unlocks, whatever the population does after.

#### Scenario: A village

- **WHEN** a hamlet of 8 has a well and a built market stall at dawn
- **THEN** it is a village and its claim grows

#### Scenario: A town that shrinks

- **WHEN** a town falls to 15 residents
- **THEN** it is still a town and keeps its claim and unlocks

### Requirement: An empty house goes dark, then weathers, and is never removed

A house with no residents SHALL be drawn with its lamps and candles unlit
once it has been empty the configured days. A template house empty for the
configured longer time SHALL gain the weathered flag and be drawn with its
kit's weathered textures. No piece SHALL be removed by abandonment, and a
building the player built SHALL never be weathered.

#### Scenario: Empty ten days

- **WHEN** a town's house has had nobody in it for ten world days
- **THEN** at night its door lamp and windows are dark

#### Scenario: The player's empty house

- **WHEN** a house the player built for a mission has stood empty for sixty
  world days
- **THEN** its record has no weathered flag and all of its pieces stand

### Requirement: World towns keep what they are when growth begins

The first steward run under this change SHALL give every world town a
`town_life` and a `town_plan` record, authored as the world's creation,
holding its stage by kind, its template's people as households, a starting
store, and its first plots. No template building SHALL be moved or rebuilt.

#### Scenario: An old save

- **WHEN** a save written before this change is opened
- **THEN** every town has the buildings and people it had, and each world
  town has a `town_life` record whose households are those people

### Requirement: Growth runs only on the world clock

The town growth process SHALL run on the world clock, which advances only
while the world is played, and SHALL step every due world day in order; a
step for many days at once SHALL give the same records as stepping them one
by one.

#### Scenario: Closed overnight

- **WHEN** a world is closed and opened again a day later in real time
- **THEN** no world day has passed and no town has grown or emptied

#### Scenario: Catching up

- **WHEN** the steward steps three due days at once
- **THEN** the records equal those of three single steps

### Requirement: Town land is protected

The server SHALL refuse every player's dig and place on a cell inside a
town's claim (within its `town_plan` radius of the claim's centre, plus half
a cell), as `TownLand`, except on a cell of a plot the town planner gave
that same player; outside every claim it SHALL refuse nothing for being near
a town. The rule SHALL be the same for single player and for every player of
a multiplayer world, and it SHALL NOT change or remove an edit already saved.

#### Scenario: A town cell

- **WHEN** a player digs or places on a cell in a town's claim that is not in their own plot
- **THEN** the server refuses it as town land, nothing is journaled, and the game says "Town land"

#### Scenario: The player's own plot

- **WHEN** a player digs or places on a cell of a plot the town planner gave them
- **THEN** the edit is decided by the usual rules, as anywhere else

#### Scenario: A guest

- **WHEN** a guest in a hosted world digs in a town's claim outside their own plot
- **THEN** the host's server refuses it as town land, as it refuses the host

#### Scenario: Outside towns

- **WHEN** a player digs or places on a cell in no town's claim
- **THEN** nothing is refused for town land

#### Scenario: An old save

- **WHEN** a save holds an edit in what is now a town's claim
- **THEN** the edit stays in its column; only new edits are refused
