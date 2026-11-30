# Player: hammers

## Purpose

The hammer line: the tool a construction site's pieces are struck with, in
the mallet for stone pieces and three hammer tiers for wood pieces, how many
strokes a piece takes with each, which tool strikes, how a struck piece fades in, its wear in Survival, the carpenter's bench's need of
one, and its stroke in the hand.

## ADDED Requirements

### Requirement: Stone pieces are struck with the mallet, wood pieces with a hammer

Each construction site piece SHALL name its tool by its material: the
mallet for stone pieces (stone wall courses, footings, walks and parapets,
stone towers, a well's lining and parapet, the stone aqueduct's pieces), a
hammer for wood pieces (a house's pieces, the palisade, the wood aqueduct).
F on a ghost piece within reach SHALL strike it only when its tool, not
broken, is in the pack; otherwise the game SHALL show "Needs a mallet" or
"Needs a hammer" and strike nothing. A marked piece being taken down SHALL
need the same tool.

#### Scenario: Building a wall with a stone hammer

- **WHEN** the player holds F on a ghost house wall with a stone hammer and
  the wall's goods in the pack
- **THEN** the wall is placed on its last stroke and its goods leave the
  pack

#### Scenario: No hammer

- **WHEN** the player presses F on a ghost floor carrying only a mallet
- **THEN** "Needs a hammer" shows and nothing is struck or taken

#### Scenario: A stone wall course

- **WHEN** the player presses F on a ghost stone wall course carrying an
  iron hammer and no mallet
- **THEN** "Needs a mallet" shows and nothing is struck or taken

### Requirement: The mallet keeps its id

The good `mallet` SHALL keep its id, recipe code, recipe and name. A save
holding a mallet SHALL open with it in the pack, striking stone pieces, and
every piece already placed SHALL stay placed.

#### Scenario: An old save's mallet

- **WHEN** a world saved before this change, with a mallet in the pack and a
  stone wall half built, is opened
- **THEN** the mallet is in the pack, the built courses stand, and the mallet
  strikes the next ghost course

### Requirement: The best hammer carried strikes, and a better tier takes fewer strokes

A wood piece SHALL be struck with the best hammer in the pack: the highest
tier, and among equals in Survival the one with the most uses left. A piece
SHALL take `max(1, round_half_up(base * mult))` strokes, where `base` is the
piece's stroke count and `mult` is the tool's entry in `hammer_strokes`
(mallet 1.0; stone 1.0, bronze 0.6, iron 0.4) by default. The beat SHALL be
`stroke_s` for every tool; the first stroke of a press SHALL count
`first_stroke_s` after F is pressed and each next one `stroke_s` after the
last.

#### Scenario: A wall by tier

- **WHEN** a house wall (base 3) is struck with a stone hammer, a bronze
  hammer and an iron hammer in turn
- **THEN** it takes 3, 2 and 1 strokes

#### Scenario: Two hammers carried

- **WHEN** the pack holds a stone hammer and an iron hammer
- **THEN** a ghost stair (base 4) takes 2 strokes

#### Scenario: The first stroke after the press

- **WHEN** F is pressed on a ghost post (one stroke) at time t
- **THEN** the post is placed at t + `first_stroke_s` and not before

### Requirement: A struck piece fades in through a noise cutaway

A ghost piece SHALL be drawn as its ghost until its first stroke lands, and
from then as itself through a fixed noise alpha cutaway whose shown share
is the piece's strokes landed over strokes needed, solid on the last. The
game SHALL draw no nail or peg. The cutaway SHALL be drawn only, from the
strike's stroke count in memory, and SHALL NOT change what counts or is placed.

#### Scenario: Let go before the last stroke

- **WHEN** a house wall that needs 3 strokes has taken 2 and F is let go
- **THEN** no goods leave the pack, no wear is spent, the wall's strokes go
  back to 0, and its cutaway runs back to the ghost

#### Scenario: Half struck

- **WHEN** a house wall that needs 2 strokes has taken 1
- **THEN** about half of the wall is drawn, in a noise pattern, and the rest
  is not

### Requirement: Hammers wear in Survival and are never lost

In a Survival world each placed piece, each marked piece taken down and
each piece of furniture made with a hammer carried SHALL spend one use of
the hammer that struck or was carried, out of `wear.hammer_uses` by tier. At
zero uses the hammer SHALL become a broken hammer in the same slot that does
not strike, and SHALL be repaired at the workbench for half its head
materials, rounded up. In Explorer a hammer SHALL never wear. A save without
hammer wear SHALL read every hammer as full.

#### Scenario: A hammer breaks

- **WHEN** a Survival player's only hammer has one use left and they place a
  wall with it
- **THEN** the wall is placed, "Hammer broke" shows once, and the next F on
  a ghost says "Needs a hammer"

#### Scenario: Explorer

- **WHEN** an Explorer player places a hundred pieces with a stone hammer
- **THEN** the stone hammer is as it was

### Requirement: The carpenter's bench needs a hammer carried

A piece of furniture SHALL be queued at the carpenter's bench only while a
hammer, not broken, is in the pack (the mallet does not count); otherwise the bench SHALL refuse it with
"Needs a hammer" and take nothing. The hammer SHALL NOT be an input and
SHALL NOT be used up, and the job's time SHALL NOT depend on the hammer's
tier.

#### Scenario: A chair without a hammer

- **WHEN** the player queues a chair at the bench with planks and no hammer
- **THEN** it is refused with "Needs a hammer" and the planks stay

#### Scenario: A chair with a stone hammer

- **WHEN** the player queues a chair with planks and a stone hammer
- **THEN** the chair is queued and the hammer stays in the pack

### Requirement: The hammer's stroke is drawn on the site's beat

While F strikes a site's piece, the mallet or hammer that strikes SHALL be drawn in
the first-person hand and swung in four stages (windup, anticipation, hit,
recoil) whose impact lands on each stroke event of the strike rule. The
drawing SHALL NOT change when a stroke counts, what is placed or what is
taken, and letting go of F SHALL ease the hand to rest without a jump.

#### Scenario: The impact on the count

- **WHEN** a stone wall course (base 3) is struck with the mallet from a
  press at time t
- **THEN** the drawn impacts are at t + `first_stroke_s`, then
  `stroke_s` and 2 `stroke_s` after that, the last on the course's placing

#### Scenario: Letting go mid-stroke

- **WHEN** F is let go at the top of a windup
- **THEN** the hammer eases back to rest over `recover_s`

### Requirement: Hammers are recipes at the workbench

The stone hammer (2 stone, 1 planks, 1 rope), the bronze hammer (2 bronze
ingot, 1 planks) and the iron hammer (2 iron ingot, 1 planks) SHALL be made
at the workbench into the pack, open from the start like the mallet's
recipe, each one to a stack.

#### Scenario: Making a bronze hammer

- **WHEN** the player queues a bronze hammer at the workbench with 2 bronze
  ingots and a plank
- **THEN** the ingots and the plank are taken and a bronze hammer lands in
  the pack
