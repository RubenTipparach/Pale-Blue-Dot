# Proposal: hammers

## Why

**The owner, 2026-11-29:** "We need to introduce hammers to carpentry", and
the same day, on what the hammer is for: "Hammer for assembling houses,
wooden structures etc".

Today a construction site's pieces are struck with the mallet
(`building-planner` design 6): a good made at the workbench from a log and a
stone, carried in the pack, F on a ghost piece within 4 m, one stroke every
`stroke_s` (0.5 s), 1 to 4 strokes a piece. It is one tool with no tiers, it
is never drawn in the hand (the first-person swing waited "for a mallet
model in `held-swing`"), it never wears, and the carpenter's bench does not
ask for it. Every other tool the player works with has a stone, bronze and
iron tier, a model in the hand, a four-stage stroke and Survival wear. The
tool that builds every house, wall, well and aqueduct has none of that.

## What Changes

- **Owner answers (survey, 2026-11-29; design 0)**: the mallet strikes
  stone pieces and the hammer wood pieces ("Mallet would make more sense
  for stone masonry. Hammer for wood stuff"); both are hexel tools like the
  pickaxe and axe ("These tools should look more like existing tools made
  out of hexagons"); no nails ever, and a struck piece fades in through a
  noise alpha cutaway instead ("No nails ever please. Simplify this to show
  some kind of shader noise alpha cuttaway fade in pattenr"). The bullets
  below are the first plan; where they disagree with design 0, design 0
  holds.
- **The hammer is the building tool.** It assembles a construction site
  piece by piece: a house's floors, walls, doors, stairs, posts, lanterns
  and roof, and every other structure on the site path, the palisade and
  the stone town wall, gates, wells, the wooden aqueduct's runs, piers and
  arches, and whatever later joins that path (docks, scaffold bays that the
  player strikes). One tool covers all site work, timber and stone alike;
  there is no separate mason's tool (design 1).
- **A hammer line in four tiers**: the **mallet** stays, unchanged, as the
  first and wooden tier, and the **stone hammer**, **bronze hammer** and
  **iron hammer** follow it, made at the workbench like the other tools.
  The mallet keeps its id `mallet`, its recipe (1 log, 1 stone) and its
  name, so every save that holds one keeps a working tool and nothing
  migrates (design 2).
- **A better hammer takes fewer strokes.** The beat stays `stroke_s`; the
  strokes a piece takes are scaled by the hammer's tier (mallet 1.0, stone
  0.75, bronze 0.6, iron 0.4, rounded, never below 1). A wall is 3, 2, 2
  and 1 strokes (design 3).
- **The best hammer carried is the one used**; "Needs a hammer" replaces
  "Needs a mallet" when none is carried (design 4).
- **It wears in Survival**, one use a piece placed or taken down and one a
  piece of furniture made, by tier like the other tools, broken but never
  lost, repaired at the workbench (design 5).
- **The carpenter's bench asks for a hammer** in the pack before it queues a
  piece of furniture; the hammer is not used up (design 6). Holding F at a
  bench with a job running plays the nailing stroke on the work on its top,
  drawn only.
- **Taking a piece down** stays the planner's marked-piece path, struck with
  the hammer; **repair** waits for something that damages a placed piece
  (design 7).
- **No nails** for now: a piece's own planks pay for its pegs (design 8;
  asked in the survey with screenshots).
- **The stroke in first person**: windup, anticipation, hit and recoil on the
  elbow's arc, the head bouncing off the wood, its impact landing on the
  site's stroke event, in the hand of `hand-model` (design 10).
- **Baked models** for the three new hammers and the mallet, from a
  committed bake script, in the game's pixel textures with the wedge, the
  bands and the grip painted in (design 11); **icons** with the 1 px UI
  outline (design 12).
- **Missions**: a stone hammer in the town tree's Carpentry branch; the
  starter tree is unchanged (design 13).
- **The mockup first**: a Hammer tab on M36 (`tool-motion.html#hammer`):
  assembling a timber house piece by piece, nailing at the bench, each tier
  in the hand, today beside proposed, by day and by lantern at night.

## Capabilities

### New Capabilities

- `player/hammers`: the hammer line, which hammer strikes, strokes by tier,
  wear, the bench's requirement, and the drawn stroke.

### Modified Capabilities

- `player/building-planner`: a site's piece is struck with a hammer (any
  tier, the mallet included) instead of the mallet alone. Written here as
  the hammers delta; the building planner's own requirement text changes
  in the commit that builds it.

## Impact

- Data: `recipes.ron` (three recipes), `values.ron` (three goods),
  `building_planner.ron` (`hammer_strokes`, `first_stroke_s`), `held.ron`
  (a `hammer` block), `survival.ron` (`wear.hammer_uses`),
  `town_missions.ron` (one mission), `locale_en.yaml` (names and one line).
- Code: `pbd_core::goods` (three goods, a `hammer_tier` lookup),
  `pbd_core::building::planner` (strokes by tier), `desktop::construction`
  (the strike reads the best hammer), the station queue (the bench's
  requirement), `held` (the hammer's stroke), survival wear.
- Art: `tools/art/bake_hammers.py` writes
  `assets/models/tools/{mallet,stone_hammer,bronze_hammer,iron_hammer}.glb`;
  `tools/art/hammer_icons.py` writes three icons.
- Saves: none change shape. A mallet stays a mallet; the wear record gains
  an optional `hammer` entry (absent reads full).
- Multiplayer: the server reads the striker's pack and counts the strokes
  with the same function (design 15).
- Not measured: the frame cost of a fourth held model and its stroke (a
  cloud session has no GPU).
