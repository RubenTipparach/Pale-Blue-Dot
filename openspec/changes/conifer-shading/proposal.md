# Proposal: conifers lit as rounded crowns, not one flat green

## Why

The owner, 2026-12-01, on a screenshot of a snowy conifer forest at
twilight: "shading on these trees in twilight seems flat, perhaps its
because they are all one color for the leaves?" In the shot the pine and
fir sprays are one dark green: no lit side against a shade side, no darker
inside, no lighter tips. The trunks read. A pale birch behind them is flat
as well.

## What was found

Measured in a cloud session (no GPU, nothing rendered). The numbers come
from the committed PNGs and from `pbd_core::tree_kit::build` run over all
four variants (a scratch instrument, design 1; not committed).

- **The needle texture is nearly one tone.** `textures/settlement/needles.png`
  has 31 colours whose luminance runs 60.8 to 71.7 (of 255) between the 5th
  and 95th percentile, a ratio of 1.18. The broadleaf `leaves.png` runs 82
  to 123, a ratio of 1.51. The shader then pulls every leaf texel 55% of
  the way to the species' mean (`LEAF_DETAIL = 0.45`), so what reaches the
  screen of the needles' spread is about 5 of 255.
- **The needle cards face up, not out.** A pine's leaf normals average
  n.y = 0.67 and only 0.11 toward the outside of the crown (mean absolute
  0.22). The oak's, built with an outward normal (`leaf_card`'s `n_out`),
  average 0.45 outward. The pine never passes `n_out`, and `leaf_card`
  flips every normal to point up. So a pine's sun side and shade side take
  nearly the same `dot(n, sun)`, and at twilight, with the sun near the
  horizon and the sky's light coming mostly from above, every card takes
  nearly the same light.
- **The only occlusion is along each card.** `ao` runs 0.7 at a card's
  root to 1.0 at its tip, the same on every card, shown as
  `mix(0.45, 1, ao)`: 0.84 to 1.0. Nothing is darker toward the trunk or
  the crown's lower inside.
- **No wrap, back light or per-tree variation on leaves.** The leaf path in
  `planet_surface.wgsl` is the terrain's own `amb + sun*max(dot(n, sun), 0)`;
  a tree's seeded `random(input.seed)` is read only for the deciduous
  autumn.
- The birch in winter is bare twigs and its six-sided trunk, whose bark
  has range (luminance 65 to 254); its flatness is the same lighting term
  and the uniform `ao`, and is lesser.

## What changes (proposed, not built)

Recommended, all build-time or texture work:
1. Needle normals bent outward from the crown's axis, as the oak's are.
2. A crown occlusion baked into each leaf vertex's `ao`: darker toward the
   trunk and toward the bottom of the crown.
3. A needle tile with a real ramp: a darker base, mid needles, lighter
   tips, in the same palette, drawn by a committed script in `tools/art/`.
4. A small per-tree value and hue shift on evergreen leaves.

Held back unless the mockup shows it is needed: a wrap or back-light term
on needles.

This is a look change. It goes to the owner as a mockup (today against
proposed, by day, at twilight and at night) before any game code changes.

## Impact

- `pbd_core::tree_kit` (pine and krummholz normals, leaf `ao`), the baked
  impostors, which are drawn from the near model and follow it.
- `assets/textures/settlement/needles.png` and a new `tools/art/` script.
- `planet_surface.wgsl`'s `tree_albedo_bare` (per-tree shift).
- Saves: none. A tree's look is picked from its id at draw time; where trees
  stand is `flora::grows_tree`'s and does not change.
