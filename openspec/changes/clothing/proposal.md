# Proposal: clothing made at the loom and painted at the dye station

## Why

The owner, 2026-12-02: "loom should allow you to make custom shirts and
pants, a \"dye\" station should let players paint their own clothing via some
pixel art drawing on texture thing".

Today a character's shirt and trousers are colour swatches chosen on the
Character page (`player-character` decision 3), drawn on the townsfolk's
figure with its 16 by 16 cloth texture. The loom is planned in
`advanced-smelting` (cloth from wool or fibre). Nothing makes clothes, and
nothing lets a player draw on them.

## What Changes

A mockup first (CLAUDE.md, "Write it up before touching code"; the owner
asked for mockups of this pipeline), then the game on approval.

1. **The loom makes garments**: cloth, then shirts and trousers cut from it,
   each a garment the player owns and can wear.
2. **The dye station paints them**: a pixel-art painter on the garment's
   own texture, the figure's 16 by 16 cloth tile, in the game's palette,
   seen on the figure as it is painted.
3. **Wearing**: a worn shirt and trousers replace the Character page's cloth
   colours on the figure, for the player and for everyone who sees them.
4. **The mockup** is a new tab on M40, whose Character tab the owner
   approved.

## Capabilities

### New Capabilities

- `player/clothing`: garments, the loom's cuts, the dye station's painter,
  and wearing them.

### Modified Capabilities

None until the mockup is approved.

## Impact

- M40 gains a tab; the tracker and `mockup-work.md` follow.
- A garment's pixels travel with the player's look in multiplayer
  (`player-character` decision 6), as a protocol version.
- Saves: garments are new records; nothing old changes.
