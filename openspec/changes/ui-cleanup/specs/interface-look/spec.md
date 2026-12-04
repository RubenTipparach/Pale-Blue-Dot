# Interface look: the screens cleaned up

The owner, 2026-12-04: "Before we proceed with implementing I'd like to focus
on UI cleanup" ("Game's screens"), and "the x to close pack seems messy and out
of place. 9 slice seems everywhere. The text on goals panel needs better
padding so they don't overlap borders". Design: `design.md`. None of this is
built; each requirement moves to `openspec/specs/interface-look/spec.md` in the
commit that makes it true, with its test.

## ADDED Requirements

### Requirement: A 9-slice shows no seam

Every sliced piece of the kit SHALL be drawn with no ring of the render's
background round it (its outermost native pixel transparent after the bake), at
a node no smaller than the piece's native size in either axis so its corners are
their native size, at a whole number of native pixels in size and offset, with a
side that carries detail tiled rather than stretched. A baked rock panel SHALL
be drawn only at the size it was baked for.

#### Scenario: An oak lintel over the pack

- **WHEN** the pack opens at UI scale 2
- **THEN** no texel of the lintel's outer native pixel is drawn opaque, so no
  slate line runs round the oak

#### Scenario: A small control

- **WHEN** a key cap or a close button is drawn
- **THEN** it is drawn from a piece of its own size, and its rims are the same
  number of native pixels as every other plaque's

#### Scenario: A long station

- **WHEN** the workbench, whose recipes need a panel taller than the baked
  pack rock, opens
- **THEN** its panel is the stone frame grown to fit, not the rock stretched

#### Scenario: A corner meets its sides

- **WHEN** the stone frame, a plaque or a tooltip is drawn at any size
- **THEN** no dark line crosses its moulding or bevel where a corner slice
  meets a side: each side's grooves and bevel run unbroken into the corner

### Requirement: One close button on every screen over the world

Every screen with a panel over the world SHALL show one close button, the same
square piece in stone or oak with the kit's close icon, in the top-right corner
of its rightmost panel inside the frame, and pressing it SHALL do what Escape
does there. No screen SHALL carry another close control.

#### Scenario: The pack and its craft panel

- **WHEN** the pack opens with its craft panel beside it
- **THEN** one close button stands inside the craft panel's top-right corner,
  and pressing it shuts the pack

#### Scenario: The planner

- **WHEN** the building planner is open
- **THEN** its close is that button, and it carries no "Close" plaque

### Requirement: Text stands inside a panel's face

A framed panel's content SHALL be inset from its frame by the frame's content
inset (where the art's face starts, read from `slices.json`) plus one spacing
step, set by the kit and not by the screen; its lines SHALL wrap within the
panel's width, and a word too long for it SHALL be cut with an ellipsis inside
the inset. No text SHALL be drawn over a frame's moulding.

#### Scenario: The goals panel with a long objective

- **WHEN** the tracked mission's objective is longer than the tracker's width
- **THEN** it wraps onto a second line inside the frame, and every line's
  glyphs lie inside the frame's face

### Requirement: One type scale and one spacing scale

Body text SHALL be set in VT323 at one of two sizes (10 for lines, 13 for a
card's title) and labels in the kit's font at size 1, or 2 for a screen's
title. Gaps, margins and HUD offsets SHALL be one of the kit's spacing steps
(2, 4, 6, 8, 12 native px). Developer overlays behind a key are exempt.

#### Scenario: A settings row and a recipe row

- **WHEN** the settings page and the workbench are opened in turn
- **THEN** their lines are the same size, and the gaps between their rows are
  the same step

### Requirement: Every colour on a screen is a kit token

No UI file SHALL draw a colour of its own, as a constant or inline; every
colour SHALL be a token of `ui_kit`. Developer overlays behind a key are
exempt.

#### Scenario: The map's backdrop

- **WHEN** the map and the field guide are opened
- **THEN** their backdrops are the one `BACKDROP` token

### Requirement: One key glyph, bound to the binding table

A key shown on any screen SHALL be drawn as the kit's one key glyph with the
name of the key currently bound to that action, including a key named in a
sentence, which SHALL be a placeholder of the action and not a typed letter.

#### Scenario: A mission's help after a rebind

- **WHEN** the player rebinds interact from F to K and reads the workbench
  mission's help
- **THEN** the help shows K's glyph where it showed F

### Requirement: Every screen fits the smallest window

Every screen SHALL fit inside a window of 600 x 450 native pixels at the UI
scale, its lists scrolling in the kit's scroll list where they do not fit;
nothing SHALL be clipped without a scroll bar or run off the window.

#### Scenario: The forge at a 900 px window

- **WHEN** the forge, with its fourteen recipes, opens in a 1600 x 900 window
- **THEN** every recipe can be reached, by scrolling its list if it does not fit

### Requirement: Every control shows its state

Every control a player can click SHALL be drawn from the kit's pieces in its
idle, hovered, pressed and disabled states, and no control SHALL paint its own
highlight.

#### Scenario: A ship builder cell

- **WHEN** the pointer moves over a cell of the ship builder
- **THEN** the cell is drawn in the kit's hovered slot piece
