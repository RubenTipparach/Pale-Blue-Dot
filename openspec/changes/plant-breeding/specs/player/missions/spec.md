## ADDED Requirements

### Requirement: A Botany mission tree of its own
The game SHALL offer a Botany mission tree, separate from the starter and
town trees, opened when the starter tree's farming step is done, whose steps
run from making a hand lens to a stable, named strain that grows in every
climate, each paying coins from `botany.ron` and unlocking the botany bench,
plant spray and greenhouse frame recipes along it.

#### Scenario: Opening the tree
- **WHEN** the player finishes the starter tree's farming step
- **THEN** the Botany tree is offered with "Make a hand lens" as its first step

#### Scenario: Bench unlock
- **WHEN** the player takes their second cutting
- **THEN** the botany bench recipe is unlocked
