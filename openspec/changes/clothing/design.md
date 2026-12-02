# Design: clothing

## Context

- The figure (`pbd_core::townsfolk::figure`) is drawn with a 16 by 16 cloth
  texture tinted by the look's shirt and trousers colours
  (`docs/mockups/npcs/fig_cloth.png` in the mockups).
- The look is the install's, in `saves/character.ron`, and travels in
  `Hello` (`player-character` decisions 2 and 6).
- The loom (`advanced-smelting` design 3) makes cloth from 3 wool or 4
  fibre.
- A pack item has no per-item data (`Item` is a kind and a count), so a
  painted garment cannot be a stack.

## Decisions

### 1. Garments are records, worn from a wardrobe

A garment is a stored record: its id, its kind (shirt or trousers, more
later) and its 16 by 16 pixels as indices into the game's palette. The loom
makes a blank one, white cloth, into the player's **wardrobe** (a short list
beside the pack, opened from it), not into a pack slot, because two painted
shirts are not the same item and cannot stack. Wearing picks one shirt and
one pair of trousers from the wardrobe. Recommendation taken (ask only with
screenshots); the mockup shows it.

### 2. The loom's cuts

| Cut | Takes | Makes |
| --- | --- | --- |
| Cloth | 3 wool, or 4 fibre | 1 cloth |
| Shirt | 3 cloth | a blank shirt in the wardrobe |
| Trousers | 3 cloth | blank trousers in the wardrobe |

Numbers are recommendations, tuned on the mockup.

### 3. The dye station's painter

- **The canvas is the garment's own texture**: the 16 by 16 tile the figure
  wears, shown large beside the figure wearing it, which turns by dragging.
  A pixel painted shows on the figure at once.
- **Tools**: pencil, fill, picker and eraser (back to the cloth's white),
  undo, mirror left and right (a shirt's two sides alike).
- **The palette is the game's** (the balatro-pixel-art kit's), so a painted
  garment sits in the world like everything else.
- **Dyes are goods**: each colour of the palette needs its dye in the pack;
  painting with it uses none, but a colour whose dye is not carried is shown
  locked. Dyes are made at the station from plants and minerals (red from
  chili, yellow from wheat straw, green from fern, blue from kelp, black
  from charcoal, white from stone). Recommendation taken; the mockup shows
  the list.
- **Done** saves the garment's pixels to its record in one step.

### 4. Worn clothes on the figure

A worn garment's texture replaces the look's cloth tint on that part of the
figure, untinted. With nothing worn, the Character page's colours stand, so
nothing changes for a player who never weaves. In multiplayer the look sends
each worn garment's pixels (256 palette indices each); a garment the host
cannot read falls back to the colours.

### 5. The mockup first

A **Loom and dye** tab on M40, in the game's UI kit, lit like the world:
the loom with its cuts, the wardrobe, and the dye station's painter with the
figure wearing the garment as it is painted, at night by the workshop's
lamps. Descriptive text in the info modal.
