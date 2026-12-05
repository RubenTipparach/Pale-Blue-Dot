# World: land transport

## Purpose

Carts, wagons, ridden horses, cars and trucks on the road cells, and trains
on track laid on the hex grid: how each sits on what it runs on, and how each
is stored. The carts are phase 3 (owner, 2026-11-22); track, stations and
steam trains were asked for on 2026-12-04; cars and trucks wait.

## ADDED Requirements

### Requirement: Road vehicles fit the road cells

Every road vehicle (a ridden horse, a two-wheeled cart, a four-wheeled wagon,
an early car, a small truck) SHALL be no wider than 2.0 m, so that it fits
inside one road cell of 2.833 m. Its sizes SHALL be those of the M38 mockup,
beside a 1.55 m townsperson.

#### Scenario: The widest vehicle

- **WHEN** the small truck stands on a straight road cell
- **THEN** it is 1.9 m wide and both its sides are inside the cell

### Requirement: A road vehicle stands on the road's own surface

A road vehicle SHALL be placed from the road cells alone: each axle (or a
horse's two ends) at the height of the road under it, which is a bridge
deck's top, a sloped road cell's plane, or the cell's top. Its yaw SHALL come
from the line between its axles and its pitch from their heights. It SHALL
NOT need a GPU readback.

#### Scenario: On a climb

- **WHEN** a car's front axle is on a sloped road cell and its rear axle on
  the flat cell below
- **THEN** the car is pitched by the difference in their heights over its
  wheelbase

#### Scenario: On a bridge

- **WHEN** a cart crosses a timber bridge
- **THEN** its wheels stand on the deck's top, not on the ravine's floor

### Requirement: A bend is driven as an arc

A road vehicle SHALL drive a 60° bend in a road as an arc tangent to the
straights at the middle of the cell before the bend and the middle of the
cell after it (a radius of 4.9 m), or tangent halfway to those middles when
the next cell bends too (2.45 m). The arc SHALL stay on the road's cells.

#### Scenario: A single bend

- **WHEN** a car drives through one 60° bend between two straights
- **THEN** its drive line passes 0.76 m inside the bend cell's centre and
  never leaves the road cells

### Requirement: Vehicles slow on a climb

A road vehicle SHALL slow on a road cell that climbs: a horse to about 70% of
its pace and an early car to about 60% of its speed on a climb of one layer a
cell. It SHALL NOT stall there.

#### Scenario: A cart up the hill road

- **WHEN** a horse and cart go up a road climbing a layer a cell
- **THEN** they keep moving, at about 70% of their pace on the flat

### Requirement: Track lies on the planet's cells

A track SHALL be a chain of cells, each across a side of the one before
it. At each cell it SHALL go straight on or bend 60 degrees; a sharper
turn and a pentagon cell SHALL be refused. Bends SHALL stand at least four
cells apart, and each SHALL be rounded by an arc tangent to both straights
reaching two or three cells to each side of the bend cell.

#### Scenario: A loop closes

- **WHEN** six 60 degree bends are laid the same way round with straights
  of at least four cells between them
- **THEN** the last cell meets the first and the track is one closed loop

#### Scenario: A turn too sharp

- **WHEN** the player lays track onto a cell 120 degrees off the track's
  heading
- **THEN** it is refused and the good stays in the pack

### Requirement: Track climbs gently on a banked bed

A track's rail SHALL be nowhere under the ground it was laid on and
nowhere steeper than one layer over eight cells. Its ballast bed SHALL
make up the difference as a bank no higher than 3 m; a lay that would need
a higher bank SHALL be refused. Laying or taking up track SHALL NOT edit
terrain cells.

#### Scenario: A grade up a terrace

- **WHEN** track is laid across a one-layer step in the ground
- **THEN** the rail climbs it over eight cells on a bank, and no terrain
  cell has changed

### Requirement: Track is laid from the pack and taken up again

Track SHALL be a good, laid one cell at a time at a track's end or on
free dry ground, and taken up one cell at a time from a track's end with
the good given back. A cell a car stands on SHALL NOT be taken up.

#### Scenario: Laid and taken up

- **WHEN** the player lays four cells of track and takes the last up
- **THEN** the track is three cells and one track good is back in the pack

### Requirement: A station is a planner building and a platform

The building planner SHALL offer a `station` preset. A cell beside a
straight track cell whose top stands 0.6 to 1.4 m over the rail SHALL be
a platform cell, drawn with a timber edge reaching toward the cars. A
station SHALL use no electricity.

#### Scenario: A platform beside the track

- **WHEN** the player raises the ground beside a straight track by a layer
- **THEN** a timber edge is drawn along it at the height of a car's floor

### Requirement: A train is driven on steam

There SHALL be exactly three kinds of car: the tank engine (the
locomotive), the passenger car and the freight car. Each SHALL be made as
a good and set on a track, coupling to a train's end within reach. A
train SHALL be driven from the engine's footplate and SHALL move only
while its tender has fire and water, by the fuel rule of
`steam-and-coal-power`. It SHALL stop at an open track's end, and couple
to a standing train it meets. Stepping down SHALL change who is aboard,
never whether the train exists.

#### Scenario: No steam

- **WHEN** the regulator is opened on an engine whose tender has no fire
- **THEN** the train does not move

#### Scenario: A freight car left in a siding

- **WHEN** the player uncouples a loaded freight car, drives off and
  reopens the world
- **THEN** the freight car stands where it was left with its load

### Requirement: A tank engine is fed from a coal cart

A tank engine's firebox SHALL take fuel only from the hold of a freight
car coupled next to it, one piece a shovel stroke made from the
footplate. With no freight car next to it, or none holding fuel, a stroke
SHALL be refused with a short line and nothing SHALL change. A train
already in a save SHALL keep the fire and water its record holds.

#### Scenario: A stroke from the coal cart

- **WHEN** the player on the footplate makes a shovel stroke with coal in
  the freight car coupled behind the engine
- **THEN** one coal leaves that hold and the firebox has its heat more

#### Scenario: No coal cart

- **WHEN** the player makes a shovel stroke on an engine with no freight
  car coupled next to it
- **THEN** the note reads "Needs a coal cart" and the fire is as it was

#### Scenario: An engine saved with fire

- **WHEN** a world saved before the coal cart holds a train whose engine
  has fire and water
- **THEN** on opening it the engine has the same fire and water and steams

### Requirement: Two tracks whose ends meet join

A cell of track laid from a track's end onto a cell across a side of
another track's end SHALL make one track of the two, if the one chain
keeps the track rules; otherwise the cell SHALL be laid and the tracks
SHALL stay two. A train on either SHALL stand where it stood. A join
SHALL be refused while a car stands near the meeting cells. A join cut
short in the save SHALL read back with no track drawn twice and no train
lost.

#### Scenario: A gap closed

- **WHEN** two straight tracks in one line stand one cell apart and the
  player lays that cell
- **THEN** there is one track, and a wagon that stood on the second
  stands on the same cell of the one

### Requirement: Track stands on its ground and goes round plants

A track's bed SHALL bank down to the lowest ground under its feet, the
track's own cells' or lower ground across a side of them, along its whole
length, and SHALL end in a bank at an open end. A cell SHALL NOT be laid
where the rail would stand more than the bank limit over that ground, or
where a tree not felled or a cactus stands; a refused lay keeps its good.
A laid cell SHALL grow no tufts.

#### Scenario: Ground that drops at the track's start

- **WHEN** a track's first cell is beside ground 2 m lower
- **THEN** the bed's bank reaches that lower ground and the end is closed
- **AND** nothing of the bed or the buffer stop hangs over open air

#### Scenario: A cactus in the way

- **WHEN** the player lays track on a cell a cactus stands on
- **THEN** the lay is refused with "A plant is in the way"
- **AND** the track good stays in the pack

### Requirement: A steaming engine smokes, is heard and lights its way

A tank engine with fire and water SHALL puff baked smoke cards from its
chimney, left behind it as it runs and never appearing or vanishing
whole. A moving train SHALL be heard (an exhaust beat by its wheels'
turn, its wheels on the rail) from where it is, and its whistle from the
footplate. From dusk to dawn an engine with fire SHALL light the ground
ahead of it as a carried lantern does. None of it SHALL be read by a rule
or saved.

#### Scenario: Night on the line

- **WHEN** an engine with fire stands on its track after dusk
- **THEN** the ground before it is lit, and by day it is not

### Requirement: A joined player sees the host's railway

A hosted world SHALL send every track and train record to each joined
player, on joining and when one changes, and a moving train's place and
speed several times a second. A joined game SHALL draw the train moving
from them and SHALL write no rail record of its own; its player MAY ride
a car, and SHALL be told plainly that the rest is the host's.

#### Scenario: A train driven past a guest

- **WHEN** the host drives a train along its track
- **THEN** the joined game's copy of the train moves along the same track
  and stands where the host's stands when it stops

### Requirement: The infrastructure tree has a Rail branch

The infrastructure missions SHALL have a `rail` branch counted from the
railway's own events: track laid, each kind of car set down, fuel
shovelled from a coal cart, metres run and metres hauled by train. It
SHALL lock no recipe.

#### Scenario: A line laid

- **WHEN** the player lays twelve cells of track
- **THEN** the branch's first mission is done

### Requirement: Vehicles, trains and track are stored

A road vehicle SHALL be a stored record with its ID, kind, pose in the body's
frame (`WorldPos`, f64), cargo, damage, owner and the ID of the animal in its
shafts. A train SHALL be an ordered list of its cars and its place on its
track. Track pieces SHALL be stored records. All of them SHALL be written on
the durable path, and a save without them SHALL open unchanged.

#### Scenario: A cart left on the road

- **WHEN** the player leaves a loaded cart on a road, its horse still in the
  shafts, and closes the game
- **THEN** on opening the world the cart is where it was, loaded, with the
  same horse in its shafts

### Requirement: Vehicles are lit as the ground is

Every vehicle, animal and piece of track in the world SHALL carry
`LitByField` and `LitLikeTerrain`. Its lamps (a cart's lantern, headlamps, an
engine's lamp, a coach's windows) SHALL light the ground near them as the
field's lamps do.

#### Scenario: A cart in a cutting at night

- **WHEN** a cart stands in a cutting at night with its lantern out
- **THEN** it is as dark as the cutting's floor beside it

### Requirement: Wheels are slow off the road

A wheeled vehicle SHALL move at its road speed times the factor of the
surface under its wheels: 1.0 on a gravel road, a bridge deck or a town's
lanes, 0.6 on a dirt track, 0.5 in a ford, and 0.25 anywhere else,
including a cell marked for paving and not yet paved. With its axles on two
surfaces it SHALL take the lower factor. The climb's slowing SHALL apply on
top. Walking SHALL NOT read this table.

#### Scenario: Off the road

- **WHEN** a horse cart leaves a gravel road for open grass on the level
- **THEN** it moves at a quarter of its speed on the road

#### Scenario: One wheel off

- **WHEN** a hand cart runs with one wheel on gravel and one on grass
- **THEN** it moves at a quarter of its road speed

### Requirement: Hand carts and horse carts are vehicles with a hold

A hand cart and a horse cart SHALL be made at the workbench, set down from
the pack as a vehicle record with a hold, and taken up again only when
empty. Letting go of a hand cart or stepping down from a horse cart SHALL
change who is with it, never whether it exists.

#### Scenario: A loaded cart left on a road

- **WHEN** the player lets go of a hand cart holding goods, walks away and
  reopens the world
- **THEN** the cart stands where it was with the same goods in its hold

### Requirement: A horse is bought and never changes the wild herds

A horse SHALL be bought for coins from a town's stable keeper as a kept
animal of a species no wild herd rolls, so that every existing world's wild
herds stay as they were. Hitching a horse to a horse cart SHALL write both
records in one transaction.

#### Scenario: An old world's herds

- **WHEN** a world saved before horses is opened by a build with them
- **THEN** its wild herds are the same animals in the same places

#### Scenario: Hitching

- **WHEN** the player hitches a bought horse to a horse cart and the game
  stops at that moment
- **THEN** on reopening, either both records name each other or neither does

### Requirement: A plodder pulls the horse cart at its own pace

A kept plodder SHALL be hitched to a horse cart as a horse is, by the cart's
one record naming it, and the cart SHALL then run at the lower of its road
speed and the plodder's own (`carts.plodder_mps`, 6 m/s), the wheel factor
on top. A cart saved with a horse SHALL read back unchanged.

#### Scenario: A plodder in the shafts

- **WHEN** the player hitches a tamed plodder to a horse cart and drives it
  flat out on gravel
- **THEN** it reaches the plodder's speed, slower than a horse's, and on
  reopening the world the same plodder is in its shafts

### Requirement: Vehicles and animals are textured and smooth

Every cart, wheel and animal SHALL be drawn in a pixel texture sampled
nearest (the settlement set's wood and iron, or the drawn `coat`), its
genome's colours tinting it, with normals smooth across a body's curves and
hard only at real creases.

#### Scenario: Close up by day

- **WHEN** a player stands beside a horse cart and a plodder by day
- **THEN** the wood shows its grain along each piece and the plodder its
  coat, and neither shows flat facets across its curves

### Requirement: A kept plodder or horse can be ridden

The player SHALL mount a kept plodder or horse of theirs that is not
hitched, ride it at its own ridden speeds, and get off it again. Mounting and
getting off SHALL each write the animal's one record; getting off SHALL
change who rides it, never whether it exists, and riding SHALL never count as
hitching.

#### Scenario: A reload while riding

- **WHEN** the player is riding a plodder and the game closes
- **THEN** on reopening the world the player stands dismounted with the
  same plodder beside them


### Requirement: Rolling stock is built only at a finished rail yard

A tank engine, a passenger car or a freight car SHALL be made only at a
rail yard: a building-planner house preset whose every piece is built, with
a track running out of its door that the yard lays itself when it is
finished. Building one SHALL take its goods from the pack and set the car on
that track in one stored line. No workbench or other station SHALL make a
car, and a car good a world already holds SHALL stay usable.

#### Scenario: An unfinished yard

- **WHEN** a player works a rail yard with a piece still to build
- **THEN** no car can be built there, and nothing is taken

#### Scenario: An engine built onto the spur

- **WHEN** a player builds a tank engine at a finished rail yard with its
  goods in the pack and its mission done
- **THEN** the goods leave the pack and a tank engine stands on the yard's
  track by its door, in the same stored line

#### Scenario: An engine made before rail yards

- **WHEN** a world saved with a tank engine good in the pack is opened
- **THEN** the good is still there and can be set down on any track
