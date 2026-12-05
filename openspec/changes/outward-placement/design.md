# Design: place on the far side

## 1. The rule (`pbd_core::aim::beyond`)

`march` stops at the first sample in a solid layer (the dig target) and
names the last empty sample before it (the place target). `beyond`
continues the same ray from the dig target's distance, in the same 0.25 m
steps, for at most `BEYOND_M` (4 m, more than the longest chord through a
2.83 m x 1 m prism, about 3.1 m):

- a sample still in the dig cell and layer: keep stepping;
- the first sample in any other cell or layer is where the ray left the
  block. If that layer is not solid, it is the far place target; if it is
  solid, there is nowhere to put the block (`None`);
- a gap in the lookup is unknown, so `None`, as `march` never places into
  a gap.

The lattice is not a grid, so the face is not picked by a face index: the
cell the ray enters next IS the face's neighbour. That makes it the same
code for a hexagon's six sides, a pentagon's five, and the bottom (a ray
steeply down through the middle of the top leaves by the bottom).

## 2. How it maps onto a hex prism

Standing on a pillar and looking down at its top:

- aimed near the far edge, the ray crosses the side wall below the rim
  and leaves into the side neighbour at the same layer: the block bridges
  outward, level with the pillar's top layer;
- aimed at a corner, it leaves by whichever of the two walls it crosses
  first, the one the aim leans toward;
- aimed near the middle, it leaves by the bottom into the layer below,
  solid on a pillar: refused, nothing placed;
- aimed at a side face from beside the block, it leaves by the opposite
  side or the bottom.

No edge fraction is used: the owner's control is the explicit modifier,
not a guess from where on the face the ray lands.

## 3. The control

`HANDS` gets a chord row `SHIFT + RIGHT CLICK` ("place on the far side").
It is a chord, as the repro chord is: listed on the Input page, not
rebindable on its own, read as `KeyCode::ShiftLeft`/`ShiftRight` held
with the place click.

Clash, reported: Shift is sprint while walking (`walking.rs`). Holding it
while placing also sprints if the player is moving; standing still it
does nothing else. Because the binding layer remaps physical keys onto
their default codes, a player who rebinds sprint moves this modifier with
it. A separate rebindable slot defaulting to Shift is not possible in
today's binding model (two slots cannot share a default key; see
`controls::remap_keys`), so it stays a chord until the owner asks.

## 4. Where it applies

Only for a block in the hotbar slot (`Item::Block`), in the generic
placing path after seeds, saplings, propagules and buckets. Every refusal
the normal path makes (crop in the way, the player's body, town land,
power and automation rules, head room) applies to the far cell unchanged:
the far target simply replaces `target.place`.

## 5. The ghost

A faint unlit prism over the far cell, built by the crack overlay's own
prism builder (`cracks::prism`), shown while Shift is held with a block in
hand and `beyond` found a cell; hidden otherwise. It is a build preview,
generated in code (CLAUDE.md, "Models are baked": build previews).
