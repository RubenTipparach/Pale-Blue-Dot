## ADDED Requirements

### Requirement: Strawberries, potatoes, onions and tomatoes are farmed
The crop roster SHALL include strawberry, potato, onion and tomato, each
with its seed and produce goods, its climates and its tuning in
`farming.ron`, sown, grown and harvested by the same rules as the other
crops, and its seeds found as theirs are.

#### Scenario: Potatoes in the cold
- **WHEN** the player sows seed potatoes on tilled tundra soil
- **THEN** they are planted and ripen into potatoes

### Requirement: Fruit trees are planted and bear fruit that grows back
The regrown plants SHALL include apple, orange and lemon trees, each from
its own sapling, planted by the regrow rule in its climate. A grown fruit
tree SHALL bear fruit that F picks into the pack, saved on its `plant`
record, and the fruit SHALL hang again after `fruit_regrow_days`.

#### Scenario: Picking oranges
- **WHEN** the player presses F at a grown orange tree with fruit
- **THEN** its oranges are in the pack and the tree is bare until they
  grow back

### Requirement: The new produce is food
Strawberries, oranges and lemons SHALL be eaten raw as fruit; baked potato
and garden stew SHALL be cooked at the campfire from the new crops.

#### Scenario: A garden stew
- **WHEN** the player cooks a potato, an onion, a tomato and a water bucket
  at a lit campfire
- **THEN** a garden stew is made
