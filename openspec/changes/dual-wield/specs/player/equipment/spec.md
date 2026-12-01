## ADDED Requirements

### Requirement: Two hands, left button and right button
The player SHALL have two hands, drawn with the selected hotbar item in the
left and the tool slot's tool in the right, and the tool slot box SHALL sit at
the right end of the hotbar, in the HUD and in the pack. When dual wielding (a
tool in the tool slot and a hotbar item held in the left hand: a weapon or a
light) the left button SHALL work the left hand and the right button the
right. Otherwise the left button SHALL work the one thing in hand and the
right button SHALL place or use the hotbar item. One rule
(`inventory::Hands`) SHALL decide it, in single player and on the server.

#### Scenario: Dual wielding
- **WHEN** the tool slot holds a tool and the selected hotbar item is a weapon
  or a light
- **THEN** the right button digs with the tool slot's tool and the left button
  works the hotbar item
  (`inventory::tests::dual_wield_puts_each_button_on_its_hand`)

#### Scenario: One thing in hand
- **WHEN** only one of them is in hand, or the hotbar holds a tool, a block, a
  good or nothing
- **THEN** the left button swings the tool in front (a hotbar tool, else the
  tool slot's) or digs bare, and the right button places or uses
  (`inventory::tests::one_thing_in_hand_is_on_the_left_button`)

#### Scenario: A rod in front
- **WHEN** the rod is the tool in front
- **THEN** neither button digs (`inventory::tests::a_rod_in_front_digs_nothing`)
