## ADDED Requirements

### Requirement: Two hands, left button and right button
The player SHALL have two hands. The left hand SHALL hold the tool slot's tool
and act on the left button. The right hand SHALL hold the selected hotbar
slot's item and act on the right button. One rule (`inventory::Hands`) SHALL
decide what each hand holds, in single player and on the server.

#### Scenario: A tool picked on the hotbar
- **WHEN** the selected hotbar slot holds a tool
- **THEN** that tool is in the right hand and is the one drawn in front, the
  right button swings it, and the tool slot's tool stays in the left hand
  (`inventory::tests::a_hotbar_tool_is_in_the_right_hand`)

#### Scenario: Something else picked on the hotbar
- **WHEN** the selected hotbar slot holds a block, a good or nothing
- **THEN** the right hand swings no tool, the right button keeps that item's
  use, and the tool slot's tool is the one drawn
  (`inventory::tests::a_hotbar_item_leaves_the_tool_slot_in_front`)
