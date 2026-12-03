## ADDED Requirements

### Requirement: The player's character is a townsperson's figure
The player's character SHALL be a `townsfolk::look::Look`, drawn by the
same figure code as the townsfolk, with every choice drawn from M5's parts
and palettes.

#### Scenario: A chosen look
- **WHEN** the player chooses a build, a hair style and a shirt colour
- **THEN** their figure is drawn with them by the townsfolk's own code

### Requirement: The look belongs to the install
The look SHALL be kept beside the saves, read by every world and sent to
every host. A world SHALL need nothing new for it. An install with no saved
look SHALL roll one from its key, the same each time.

#### Scenario: An old world
- **WHEN** a world saved before this change is opened
- **THEN** it opens unchanged, and the player is drawn with their saved or
  rolled look

### Requirement: The body is seen only from outside
The player's figure SHALL be drawn in third-person and chase views and in
other players' games, seated in the pose of the craft or mount it rides.
First person SHALL show only the hands.

#### Scenario: Rowing in the chase view
- **WHEN** the player rows and looks from the chase view
- **THEN** their own figure sits at the oars with its hands on the handles

### Requirement: Women and the hairstyles
The figure SHALL offer a Body of Man or Woman, Legs of Trousers, Skirt or
Dress, and every hairstyle to every body. Each hairstyle SHALL be one shell
fitted to the head with its tails grown from it, and no fringe SHALL come
below the brows. A townsperson SHALL be rolled a woman about half the time by
a roll after every other: in worlds of the generator version that adds it,
and in an older world's towns the player has not been to.

#### Scenario: A woman with a ponytail
- **WHEN** the player chooses Woman, Skirt and Ponytail
- **THEN** their figure has the woman's torso, a skirt, and a ponytail grown
  from the hair's shell

#### Scenario: An old world's people
- **WHEN** a world made before this roll is opened
- **THEN** every townsperson in a town the player has been to looks exactly
  as before

#### Scenario: An old world's town never visited
- **WHEN** a town of a world made before this roll stands for the first time,
  away from the player and with nothing of theirs in it
- **THEN** about half its people are women

