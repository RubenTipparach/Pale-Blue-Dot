# Design: conifer-shading

## 1. How it was measured

A cloud session with no GPU: nothing was rendered and no capture was taken.

- Texture tones: PIL over the committed PNGs, Rec. 709 luminance per texel,
  sorted, 5th and 95th percentiles.
- Normals and AO: a scratch binary (in the session's scratchpad, not
  committed) that calls `pbd_core::tree_kit::build(species, v)` for the four
  variants and walks every leaf vertex (vines excluded). "Outward" is the
  normal's horizontal part dotted with the unit vector from the trunk axis
  to the vertex. It is a measurement instrument only; no game code was
  changed.

| | Pine | Birch | Oak |
| --- | ---: | ---: | ---: |
| Leaf vertices (4 variants) | 14,040 | 2,304 | 4,608 |
| Mean normal y | 0.672 | 0.731 | 0.751 |
| Share with n.y > 0.7 | 0.49 | 0.77 | 0.71 |
| Mean outward | **0.114** | 0.227 | **0.450** |
| Mean abs outward | 0.215 | 0.349 | 0.485 |
| Leaf `ao` | 0.7 to 1.0 | 0.7 to 1.0 | 0.7 to 1.0 |

| Tile | Colours | Luma p5 | Luma p95 | p95 / p5 |
| --- | ---: | ---: | ---: | ---: |
| `settlement/needles.png` | 31 | 60.8 | 71.7 | **1.18** |
| `settlement/leaves.png` | 54 | 82.0 | 122.7 | 1.51 |
| `flora/bark_birch.png` | | 115.1 | 254.2 | 2.21 |

## 2. Why it reads flat at twilight

The leaf colour is `mix(species_mean, texel, 0.45)`, times
`mix(0.45, 1, ao)`, lit by `amb(n) + sun_air(elev)*max(dot(n, sun), 0)*shadow`.

- Albedo: the needle texels' spread of about 11 becomes about 5 after the
  pull to the mean, under one shared mean for every pine on the planet.
- Sun: at twilight the sun is a few degrees up and reddened and dimmed by
  `sun_air`. With the normals nearly up and barely outward, `dot(n, sun)`
  is small and close to the same on both sides of the crown.
- Sky: the SH ambient for near-up normals is near one value, and it is most
  of the light at twilight.
- Occlusion: the same 0.84 to 1.0 along every card, so the crown's inside
  is as light as its outside.

The oak escapes part of this because its cards carry `n_out`; the pine is
the species with the most cards (14,040 leaf vertices) and none of it.

## 3. Options and cost

| Option | What | Frame cost | Other cost |
| --- | --- | --- | --- |
| A. Outward normals | Pine and krummholz cards pass `n_out` from the crown axis at the card's height, mixed with the card normal as the oak's are (0.6 out, 0.4 card), the krummholz's axis leaning to its lee | none (build time) | impostors rebake (startup, as now); the mid and far rings follow because they are baked from the near model |
| B. Crown occlusion | Leaf `ao` times a crown term: by radial depth (radius over the whorl's branch length) and by height in the crown, darker low and inside; kept in the existing 8-bit word | none (build time) | the impostor brightness match (`NEAR_CROWN_SHADE`, words 10 to 12) is re-measured, so near, mid and far stay one colour |
| C. Needle ramp | A 32 px tile with three to four steps (dark base, mid, lighter tips toward v = 1), drawn by a committed `tools/art/` script with its manifest row; `LEAF_DETAIL` may need to rise for needles alone so the ramp survives the pull to the mean | none | asset and script; the species mean in the kit header follows the new tile |
| D. Per-tree shift | Evergreen leaves times a seeded value 0.92 to 1.08 and a hue nudge within the biome's greens, from `random(input.seed)` | a few ALU per leaf pixel | none |
| E. Wrap or back light | `max((dot(n, sun) + w)/(1 + w), 0)` for needles, or a thin back light when the sun is behind the crown | a few ALU per leaf pixel, in the shared fragment path | a second rule for "lit like the terrain"; must stay in the field's sun and shadows (CLAUDE.md) |

## 4. Recommendation

A, B and C together, with D. They are build-time or asset work, cost no
frame time, keep the leaves lit by exactly the terrain's sun, sky field and
shadows, and add no outline or contrasting detail (the "one art style"
rules). A and B give the crown a lit side, a shade side and a dark inside;
C gives the needles tips; D stops a forest being one tree repeated.

E is held back. With A in, the sun side already gains; a wrap term is a
new lighting rule just for leaves, and is added only if the twilight
mockup still reads flat.

The birch gets B's occlusion on its twigs and is otherwise left; it is
revisited on the mockup.

## 5. The mockup first

Per CLAUDE.md (a look change is the owner's, with screenshots; mockups lit
at night; one 3D view per tab), a mockup shows a stand of pines and a birch
today against proposed, by day, at twilight and at night with a lamp,
running the game's own leaf terms. The game code waits for the owner's
approval of it. This change does not build the mockup.

## 6. Note on "Models are baked"

The trees are still built in code at startup by `tree_kit`, not loaded as
glTF, although CLAUDE.md lists trees as baked per species. This change does
not move them; if the trees become baked files first, A to C go into the
bake script instead, unchanged in substance.

## 7. Approved, and as built

The owner approved the mockup for build on 2026-12-02 ("Approved", on
M13's Conifers tab, version 7). Built on `claude/phase-2-1` with the tab's
default tunables, which live in `assets/config/conifer_shading.ron`
(`pbd_core::tree_kit::ConiferShading`, parsed and validated, all unitless
fractions): outward 0.6, crown inner AO 0.5, crown low AO 0.65, needle
detail 0.7, tree value 0.08, tree hue 0.04, wrap None (E stays held back;
the validation refuses a wrap).

- **A.** `tree_kit::shade_crown` bends each pine and krummholz needle
  card's normal toward the horizontal way out of the crown's axis,
  `normalize(mix(n, out, 0.6))`, the mockup's term. The pine's axis is its
  trunk; the krummholz's leans to the lee as its trunk does, and stands on
  over the flag stem. Measured: the pine's mean outward rose from 0.114 to
  at least the oak's (a test holds it). Branch snow reads the card's own
  facing: `TreeVertex::card_up`, packed in the normal word's top byte, and
  carried to the fragment in `split.z` (a vine's card is -1 there now,
  where it was 1).
- **B.** The leaf `ao` times the mockup's crown term,
  `mix(inner, 1, smoothstep(r / reach)) * mix(low, 1, t)`, the pine's
  reach its builder's own `(1 - t) * 2.3 + 0.35`, the krummholz's its
  longest lee branch (1.85 m). The impostor brightness match was
  re-measured: the near crown shade is now a species header word (11)
  measured off the leaves, 0.87 for every broadleaf as before, 0.754 for
  the pine and 0.702 for the krummholz; the shader reads the word where it
  read the constant. The mid and far cards are baked at startup from the
  near model, so they carry A and B.
- **C.** `tools/art/needles_ramp.py` writes
  `assets/textures/flora/needles_ramp.png` (luma p5 38.5, p95 108.8, ratio
  2.82 against the old tile's 1.18) and the mockup's copy, byte for byte;
  its row is in the new `assets/textures/flora/manifest.ron`, and
  `KIT_TILES` loads it in place of `settlement/needles.png`, which the
  settlement set keeps. The leaf detail is a species header word (7):
  `LEAF_DETAIL` (0.45) for every broadleaf, 0.7 for the conifers.
- **D.** `tree_tint` in `planet_surface.wgsl`: the conifer's near needles
  and its impostor crown pixels times `1 +- value` and the hue nudge, both
  from the tree's seed (words 13 and 14, nought on every other species).

As built, recommendation taken (ask only with screenshots):
- B goes on the conifers' needles only. The mockup also darkened the bare
  birch's twigs by the crown term; that is bark in the game's kit and was
  left, as design 4 left the birch for the mockup.
- D is applied to the far impostor crowns as well as the near cards, so a
  tree does not change colour when it crosses from near to mid.
- The new tile goes into `assets/textures/flora/` with a manifest of its
  own, rather than over `settlement/needles.png`, which the settlement set
  still lists and keeps.

Saves: none. Only the trees' look changes; where they stand
(`flora::grows_tree`) and the generator version do not.

Not measured in the cloud: the frame cost (task 10; D adds a few ALU per
leaf pixel, A to C none) and the look on a GPU (tasks 9 and 11), both for
the desktop session's playtest.


## Owner note: green under the snow (2026-12-02)

On the in-game before shot: "Those are all white. Are they green on the
bottom? Less snow close to the middle". Branch snow on evergreen needles is
now scaled by the leaf's shade (root-to-tip and crown occlusion): it rests on
the outer, upper tips, and the crown's inside, its underside and the needles
near the trunk stay green. `tree_snow`, `reach = smoothstep(0.62, 0.95, shade)`.
