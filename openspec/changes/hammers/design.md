# Design: hammers

## Context

**The owner, 2026-11-29:** "We need to introduce hammers to carpentry". And,
asked what the hammer is for: "Hammer for assembling houses, wooden
structures etc".

What the game does today (read from `claude/phase-2-1` at `11f79179`):

- **The mallet** (`building-planner` design 6 and its "As built" notes) is a
  good, `mallet`, one to a stack, carried in the pack, not the tool slot
  (the slot is four tools in a fixed saved line). Its recipe is 1 log and 1
  stone at the workbench, open from the start (`recipes.ron`, code
  `mallet`); its value is 4 (`values.ron`); its icon is
  `assets/items/goods/mallet.png` (`tools/art/planner_icons.py`).
- **The strike** is `desktop::construction::strike`: F held on a ghost
  within `reach_m` (4 m); with no mallet in the pack F says "Needs a mallet"
  (`site.needs_mallet`) and nothing happens. The first stroke counts on the
  press, then one every `stroke_s` (0.5 s) while F is held. A piece takes
  `strokes_of(piece)` strokes (`building_planner.ron`: wall 3, floor 2,
  roof cell 2, stair 4, post 1, lantern 1, door 1); the HUD note shows "2 of
  3". On the last stroke the piece's goods leave the pack and the piece is
  placed. Marked pieces are taken down the same way; furniture is set in its
  slot by hand, without the mallet.
- **Nothing is drawn.** The held model is whatever tool is in the tool slot,
  standing still; the mallet has no model in the hand ("the first-person
  mallet swing waits for a mallet model in `held-swing`", building-planner
  design, "As built").
- **No wear.** Survival's tool wear (`survival-mode` design 11) counts the
  four slot tools, the rod, the straw and the weapons; the mallet is none of
  them.
- **The carpenter's bench** (`furniture` design 1) makes ten pieces from
  planks, rope and iron; it asks for no tool.
- **Phase 4a** (being built now) puts more on the same site path, each "built
  piece by piece from the pack with the mallet": town walls (palisade, stone
  wall, gates, towers), wells (`building-planner` design 13 to 22), and the
  aqueduct's runs, piers and arches (`early-automation` design 16.5).

So the hammer is not a new action. It is the tool of an action the game
already has, given the tiers, the hand, the stroke and the wear that every
other tool has.

## Goals / Non-Goals

**Goals**

- The hammer is the building tool: it assembles every piece on a
  construction site, houses and wooden structures first (the owner's words),
  stone and wells too.
- A line of tiers like the other tools, where a better hammer builds faster.
- The mallet in a save stays a working tool, under its own id.
- A first-person stroke, timed to the site's beat, in the approved hand.
- Baked, textured models and outlined icons.
- One rule for single player and the server.

**Non-Goals**

- Nails as a good (design 8; asked in the survey).
- Repairing placed pieces or furniture: nothing damages them yet (design 7).
- A hammer as a weapon. Survival's weapons are their own line.
- A hammer for townsfolk at work: they keep `townsfolk`'s own work motion.
- Changing the bench's job times or the recipes of the ten pieces.

## Decisions

### 0. Owner answers (survey, 2026-11-29)

These overrule the decisions below where they disagree.

- **G27, two tools by material.** The owner: "Mallet would make more sense
  for stone masonry. Hammer for wood stuff" (picked option 0, one hammer,
  and the note overrules it). So:
  - the **mallet** strikes stone pieces: the stone wall's footing, courses,
    walk and parapet, a stone tower, a well's lining and parapet, the stone
    aqueduct's runs, piers and arches;
  - the **hammer** strikes wood pieces: a house's floors, walls, stairs,
    posts, lanterns and roof cells, the palisade's bank, logs and rails, the
    wood aqueduct, and the carpenter's bench;
  - a piece's tool comes from its material in the piece table
    (`building_costs.ron`, a `tool: Mallet | Hammer` per row; a piece of both,
    a timber well house on a stone lining, is split into its stone and wood
    pieces already);
  - F on a ghost whose tool is not in the pack says **"Needs a mallet"** or
    **"Needs a hammer"**, and nothing is struck.
- **G25, the line.** There is no choice, only a note: "These tools should look more like existing
  tools made out of hexagons". The mallet keeps its id, recipe and icon, and is
  now the masonry tool, one tier, `mallet: 1.0`. The hammer line is three
  tiers, `stone-hammer`, `bronze-hammer` and `iron-hammer` (design 2's
  recipes), with `hammer_strokes = (stone: 1.0, bronze: 0.6, iron: 0.4)`, so
  the first wood hammer takes today's counts. The mallet leaves the wood
  line: a world built with the mallet today has its standing pieces kept,
  and a wood piece still to strike needs a stone hammer, made at the
  workbench from 2 stone, 1 planks and 1 rope, open from the start.
- **The look (G25's note).** The mallet and the three hammers are hexel tools,
  as the pickaxe, shovel and axe are: hexes in `assets/models/held_tools.ron`,
  written by `tools/gen_held_tools.py` and meshed by `hexel::mesh` with its
  face shades, in the held material. They replace design 11's lofted
  `bake_hammers.py` forms. The hexes are each tool's data; no mesh is built for
  one tool alone.
- **G26, no nails ever, and no pegs drawn.** The owner: "No nails ever
  please. Simplify this to show some kind of shader noise alpha cuttaway
  fade in pattenr". No nail good, no peg drawn or modelled. A piece being
  struck is drawn as itself through a noise alpha cutaway: a fixed noise per
  piece, its pixels shown where the noise is under the piece's progress
  (strokes landed over strokes needed), eased up over 0.15 s on each impact,
  so it fills in stroke by stroke and is solid on the last. The ghost shows
  until the first stroke. The progress is drawn only, from the strike's
  stroke count in memory, never saved.
- **An unfinished piece costs nothing and reverts (owner, 2026-11-29).**
  The owner: "Similar to mining, not finishing hammering a piece doesnt
  consume hammer durability or resources. The shader animation just reverts
  it back if the part wasn't completed". Goods leave the pack and a use of
  wear is spent only on the stroke that places the piece. Letting go of F,
  or the aim leaving the piece, before then sets its strokes back to 0, as
  the game's strike does today, and the cutaway runs back to the ghost over
  `revert_s` (0.3 s, drawn only); the bench's drawn peg (design 6) is
  dropped, and the stroke there lands on the plank.

- **The face meets the work (owner, 2026-11-29, on the Hammer tab).** The owner: "the hammer is oriented wrong. The flat end of the hammer should
  point towards the target that we are hammering". The head's axis is
  across the handle in the plane of the swing: at the hit the striking face
  is square onto the piece along the stroke's travel, the peen behind it; at
  rest the face points forward and down at the crosshair. It holds for the
  mallet and every hammer, in the mockup and in `held.ron`'s grip.
  Then (owner, the same day): "The hammer orientation shouldnt change
  depending on where the target is. The target im talking about is the
  crosshair". So the stroke is one fixed motion in view space, like the
  punch: the flat face points at the crosshair at rest, stays turned to it
  through the windup, and drives along the view ray toward it at the hit,
  for every piece and for the mallet alike. Nothing in the stroke depends on
  what is struck; the aimed blend tried in M36 version 19 is dropped.

Every decision below is a recommendation taken (ask only with screenshots)
unless it says it is asked. The three asked in the survey are marked with
their ids; their answers are in decision 0.

### 1. What the hammer does: it assembles everything on a site

The hammer is the one tool F strikes a construction site's piece with, for
every structure the building planner sets out:

- **houses and wooden structures** (the owner's "assembling houses, wooden
  structures"): floors, walls (a wall's door leaf comes with it), stairs,
  posts, lanterns and roof cells, storey by storey;
- **phase 4a's site work**: the palisade (bank, logs, rails, gate), the
  stone wall (footing, wall, walk and parapet, gate, towers), wells and well
  houses, and the aqueduct's runs, piers and arches, timber or stone;
- **later pieces on the same path** (docks, bridges a planner sets out) with
  no new rule;
- **taking a marked piece down** (design 7).

**Stone work uses the hammer too; there is no mason's tool.** Weighed:

| | One hammer for all site work (recommended) | A mason's tool for stone |
| --- | --- | --- |
| Tools to make and carry | one line | two lines, and a site of timber and stone needs both |
| What the player learns | F with a hammer builds the site | which pieces want which tool |
| Phase 4a | walls, wells and aqueducts already say "the mallet" | each stone piece gains a tool rule and a refusal line |
| The tiers' worth | every piece is faster with a better hammer | split across two lines |

A stone hammer setting a stone course, a bronze hammer setting it faster, is
what a player expects. A chisel or a trowel can come later as a look on the
stroke (a different head on the same tier) without a rule of its own. Asked
as **G27** with screenshots of the house frame and the stone wall struck with
the same hammer.

Furniture at the bench is secondary (design 6).

### 2. The line: the mallet stays as the wooden tier

| Tier | Good id | Name | Head | Made |
| --- | --- | --- | --- | --- |
| 0 | `mallet` (unchanged) | Mallet | a turned wooden head | workbench, 1 log, 1 stone (unchanged) |
| 1 | `stone-hammer` | Stone hammer | a shaped stone, lashed with rope | workbench, 2 stone, 1 planks, 1 rope |
| 2 | `bronze-hammer` | Bronze hammer | a cast bronze head, a face and a cross peen | workbench, 2 bronze ingot, 1 planks |
| 3 | `iron-hammer` | Iron hammer | a forged iron head, a face and a cross peen | workbench, 2 iron ingot, 1 planks |

- **The mallet is not replaced.** It is the hammer a new player can make on
  day one from a log and a stone, and every save that holds one keeps it
  working with no migration: same id, same recipe, same icon, same name
  ("mallet" in the locale's goods, "MALLET" on its recipe card). Replacing
  it would mean either renaming a saved good (a migration for nothing) or a
  dead good in old packs. Asked as **G25** with screenshots of the four
  tiers in the hand.
- **Tier gates are the materials'**, as for every other tool
  (`tool-crafting` decision 6): bronze ingots need the forge and mixed ore,
  iron ingots the same; nothing else locks a recipe. All three recipes are
  open from the start, like the mallet's, so a planned world's house mission
  is never locked behind them.
- **Hammers are goods, one to a stack, in the pack**, like the mallet
  (building-planner "As built": the tool slot is four tools in a fixed saved
  line; a fifth would widen it). A better hammer does not replace a worse
  one; both can be carried, and both can be dropped, traded or stored.
- **Values** (`values.ron`, goods): stone hammer 8, bronze hammer 30, iron
  hammer 40, first guesses in step with the pickaxes' materials.

### 3. A better hammer takes fewer strokes; the beat stays

The site's beat is `stroke_s`, the same for every hammer: one steady rhythm
is what makes the stroke read (the `animation` skill, "The beat comes from
the rule"). The tier changes how many strokes a piece takes:

```
strokes = max(1, round_half_up(base * hammer_strokes[tier]))
hammer_strokes = (mallet: 1.0, stone: 0.75, bronze: 0.6, iron: 0.4)
```

| Piece (base) | Mallet | Stone | Bronze | Iron |
| --- | ---: | ---: | ---: | ---: |
| wall (3) | 3 | 2 | 2 | 1 |
| floor, roof cell (2) | 2 | 2 | 1 | 1 |
| stair (4) | 4 | 3 | 2 | 2 |
| post, lantern, door (1) | 1 | 1 | 1 | 1 |

The mallet's column is today's table, so a world built with the mallet plays
exactly as it does. Town-wall, well and aqueduct pieces take their own base
counts from their rows when those rows land; the multiplier applies to them
unchanged. A test pins this table.

**The first stroke lands one swing after the press.** Today the first stroke
counts on the press, which a drawn stroke cannot meet: the hammer must rise
before it falls. The rule gains `first_stroke_s` (0.23 s, the default
stroke's windup, anticipation and hit): the first stroke counts that long
after F is pressed, then one every `stroke_s` while F is held, through piece
after piece. It adds 0.23 s to the first piece of each press and nothing
after; it is a rule constant, never read from the drawing.

### 4. Which hammer strikes

- F on a ghost uses **the best hammer in the pack**: the highest tier; among
  equals in Survival, the one with the most uses left.
- With no hammer (the mallet counts), F says **"Needs a hammer"** once, as
  today's line did, and nothing is struck.
- Explorer and Survival alike. In Survival a broken hammer is not a hammer
  (design 5) and the next best is used.
- The hammer in use is the one drawn in the hand while F is held on a site
  (design 10). Off a site the hand holds the slot's tool as today.

### 5. Wear, in Survival only

As `survival-mode` design 11, with hammers in its table:

- **A use** is a piece placed, a marked piece taken down, or a piece of
  furniture made at the bench with the hammer in the pack. A stroke on a
  piece left half struck costs nothing.
- **Uses by tier** (`survival.ron`, `wear.hammer_uses`): mallet 40, stone
  60, bronze 160, iron 320, the tool tiers' numbers with the wooden mallet
  below the stone tier. First values, not a balance claim.
- **Broken, never lost**: at zero the hammer is a broken hammer in the same
  pack slot, its icon cracked, the line "Hammer broke" once; it no longer
  strikes.
- **Repair** at the workbench for half its head materials, rounded up (the
  recipe's inputs other than `handle_goods`, where log, planks and rope
  are): the mallet 1 stone, the stone hammer 1 stone, the bronze hammer 1
  bronze ingot, the iron hammer 1 iron ingot. A town's
  smith or trader repairs it for coins, as any tool.
- **Saving**: the `wear` record gains an optional `hammer` map, good id to
  uses left, for the hammer in use of each kind; absent reads full, so every
  save reads unchanged. A use is written in the same journal line as the
  piece it placed.

### 6. The carpenter's bench asks for a hammer

- A furniture recipe is queued only when a hammer (any tier, not broken) is
  in the pack: refused, nothing taken, with "Needs a hammer". The hammer is
  not an input and is not used up; in Survival the job's finish spends one
  use of the best hammer carried when it was queued.
- The job's time is unchanged (`recipes.ron` `secs`). A better hammer does
  not make furniture faster: the bench is a station on world time, and two
  speed rules for one bench is one too many.
- **Nailing at the bench, drawn only**: holding F at a bench whose job is
  running plays the hammer's stroke on the work on its top (a plank, a peg
  driven in), on the site's beat. It never changes the job's time. It is
  the bench's life while the player waits, not a minigame.
- The town tree's Carpentry missions stay as they are; they are met with
  the mallet as well as any hammer.

### 7. Taking down and repair

- **Taking down** is the planner's existing path (`building-planner` design
  7): a marked piece, struck with the hammer like a ghost, top first,
  `refund_share` of its goods back. Strokes by tier as design 3. Free
  building's Remove is unchanged.
- **Repair is not in this change.** No placed piece or piece of furniture
  takes damage today. When `wildfire` burns a piece or a storm breaks one,
  the hammer repairs it on the site path with its goods; that change names
  it.

### 8. Nails: not now

Weighed:

| | No nails (recommended) | Iron nails from the forge |
| --- | --- | --- |
| A house before iron | built with the mallet, as today | blocked until the forge and iron |
| Goods to haul | the piece's own planks | planks and a nail count per piece |
| What it adds | nothing to learn | a forge recipe (1 iron ingot to 12 nails) and a line on every bill |
| Old saves | unchanged | every site's bill grows |

A piece's planks already pay for its pegs. The banded chest and the gate
doors already ask for iron where iron shows. The mockup shows the stroke
driving a wooden peg, and an iron nail for comparison. Asked as **G26**
with screenshots of both at the bench.

### 9. Recipes

At the workbench, beside the tools (`recipes.ron`, codes never renamed):

| Code | Station | Secs | Inputs | Output |
| --- | --- | ---: | --- | --- |
| `mallet` | workbench | 2 | 1 log, 1 stone | `mallet` (unchanged) |
| `stone-hammer` | workbench | 3 | 2 stone, 1 planks, 1 rope | `stone-hammer` |
| `bronze-hammer` | workbench | 4 | 2 bronze-ingot, 1 planks | `bronze-hammer` |
| `iron-hammer` | workbench | 4 | 2 iron-ingot, 1 planks | `iron-hammer` |

The tool recipes give a `tool:` output to the tool slot; these give goods to
the pack, as the mallet's does. A recipe-tree screen shows them in the
workbench's Tools branch after the mallet.

### 10. The stroke in first person

Built with the `animation` skill, in the hand of `hand-model` (its grip on a
handle, the axe's grip pose), on the shoulder arc of `held-swing`. A hammer
is a short tool swung from the elbow and the wrist, so it raises less and
cocks more than the pick, and its head bounces off wood.

| Stage | What it does | Curve |
| --- | --- | --- |
| Windup | the forearm lifts on the elbow's arc (`raise_rad`), the wrist cocks the head back (`windup_rad`) | ease out |
| Anticipation | a little further back, held (`anticipate_rad`, `anticipate_s`) | slow ease into a hold |
| Hit | the head drives down onto the piece at the crosshair (`strike_rad`, the arm `extend_m`) and holds on contact (`impact_hold_s`) | t cubed, fastest at contact |
| Recoil | the head bounces back off the wood (`bounce_rad`) with an overshoot, then eases to rest or straight into the next windup (`recover_s`) | quick kick, then ease out |

- **Timed to the rule**: each impact lands on a stroke event of design 3 (the
  first at `first_stroke_s`, then every `stroke_s`). A stroke longer than
  the beat shortens its windup, anticipation and recover in proportion,
  never the hit; the first stroke of a press fits its windup and
  anticipation into `first_stroke_s`.
- **Heavier heads swing slower** within the beat: a weight per tier
  (`mallet_weight` 1.15, `stone_weight` 1.2, `bronze_weight` 1.0,
  `iron_weight` 0.95) scales the windup, anticipation and hold. The beat
  does not move.
- **Secondary action** on each impact: the piece shakes (as the tree does
  on a punch), a puff of sawdust or stone grit, the hit marker; the last
  stroke pops the piece in (0.85 to 1.0 scale over 0.1 s) and a bigger puff.
  The sound reads from the same schedule.
- **Drawn only**: the drawing never feeds the strike count, the goods or the
  placement. Letting go of F eases to rest over `recover_s`, no pop.
- **Tunables**, a `hammer` block in `assets/config/held.ron`, one source of
  defaults, checked by `validate` (times and sizes positive, the stroke's
  fixed part, strike plus hold plus recoil, under `stroke_s`):

| Name | Default | Unit | What |
| --- | ---: | --- | --- |
| `windup_s` | 0.12 | s | the lift |
| `raise_rad` | 0.12 | rad | the forearm's lift on the shoulder arc |
| `windup_rad` | 0.42 | rad | the wrist's cock |
| `anticipate_s` | 0.06 | s | the held coil |
| `anticipate_rad` | 0.08 | rad | further back at the top |
| `strike_s` | 0.05 | s | the fall |
| `strike_rad` | 0.50 | rad | the head's drive past rest |
| `reach_rad` | 0.05 | rad | the arm's drop at the hit |
| `extend_m` | 0.04 | m | the arm's stretch at the hit |
| `impact_hold_s` | 0.03 | s | held on contact |
| `arm_follow` | 0.45 | 0..1 | the share of the head's turn the forearm follows: the hammer is swung from the wrist |
| `recoil_s` | 0.07 | s | the bounce |
| `bounce_rad` | 0.22 | rad | how far the head bounces back |
| `recover_s` | 0.14 | s | the ease to rest |
| `lag_s` | 0.02 | s | the head trailing the fist |
| `overlap_rad` | 0.05 | rad | the head's overshoot at the hit |
| `exaggerate` | 1.0 | x | raise, bounce and kick together |
| `camera_kick_rad` | 0.0 | rad | an optional kick on impact |
| `mallet_weight`, `stone_weight`, `bronze_weight`, `iron_weight` | 1.15, 1.2, 1.0, 0.95 | x | the head's weight |

And in `building_planner.ron`, the rule's: `stroke_s` 0.5 (unchanged),
`first_stroke_s` 0.23, `hammer_strokes` (1.0, 0.75, 0.6, 0.4).

### 11. Models: baked, textured, one form each

`tools/art/bake_hammers.py`, committed, writes
`assets/models/tools/{mallet,stone_hammer,bronze_hammer,iron_hammer}.glb`
(Blender headless, the same way the props are baked) and their rows in
`assets/models/held_tools.ron` (grip, butt, rotation, scale, the hand's grip
of the axe). The game loads them; it never builds a hammer's mesh.

- **One form fitted to the handle, never a block on a stick** (CLAUDE.md,
  "No obvious primitives"). The handle is an oval section swept along its
  length: a swelled butt, a slim neck, thickening into the head; its top
  end shows through the head's eye, flush. The head is lofted along its
  axis from shaped sections: the face round and a little proud, the cheeks
  squarer and taller round the eye, the peen tapering to a blunt edge
  across the handle. The stone hammer's head is an irregular, rounded
  stone, wider where the lashing holds it. The mallet's head is a turned
  barrel with chamfered ends.
- **Detail painted, not modelled**: the wedge (a dark line across the
  handle's end in the eye), the bands round the eye and the worn bright
  ring on the face, the stone hammer's rope lashing, the end grain on the
  mallet's faces, the leather wrap on the bronze and iron grips.
- **Textures**: the game's own, sampled nearest: `weapon_haft` and
  `weapon_wood` for the handles and the mallet's head, `weapon_stone`,
  `weapon_bronze` and `weapon_iron` for the heads, `rope` and
  `weapon_leather` for the lashing and the wrap. The bands, the wedge and
  the worn face go in a new 32 px texture per head drawn by the bake script
  from those, with their manifest rows.
- **Smooth-shaded** across the handle's and the head's curves (16 segments
  round the head, 12 round the handle), hard only at the face's rim and the
  peen's edge.
- **Sizes**: the mallet 0.30 m long, its head 0.13 m by 0.08 m; the
  hammers 0.30 to 0.33 m, their heads 0.12 to 0.14 m. In the hand they are
  drawn 1.6 times that, as the axe is drawn larger than life, with the
  face turned 35 degrees forward of left so the eye sees the head from the
  side (the axe's blade points left); `held_tools.ron` carries both.
- **Lit** as the hand is: the light at the eye (`held` draws held models
  with the light field at the eye), so a hammer in a cave or at night is as
  dark as the hand holding it. A hammer dropped in the world is an icon
  (CLAUDE.md, "No outlines in the world", dropped items).

### 12. Icons

`tools/art/hammer_icons.py` (the `planner_icons.py` style: 16 px, flat tones
lit from the top left, a 1 px dark outline, no anti-aliasing, the planks'
wood ramp, stone's greys, bronze's and iron's ramps) writes
`assets/items/goods/{stone-hammer,bronze-hammer,iron-hammer}.png` with their
rows in `goods.rs` and `PROVENANCE.md`. The mallet's icon stays. A broken
hammer's icon is the same with a crack, as the broken tools'.

### 13. Missions: the tools first, then two paths (owner, 2026-11-29)

The owner, approving the Hammer tab: "All hammering tools approved. Can you
also add hammer/mallet crafting before we start carpentry. Also two
carpentry paths, one stone and the other wood". The town tree's Carpentry
branch becomes a root of two tool missions and two paths
(`town-missions-tree` design 14):

| Id | Path | Mission | Objective | Needs | Coins |
| --- | --- | --- | --- | --- | ---: |
| `hammer` | tools | Make a hammer | craft `stone-hammer\|bronze-hammer\|iron-hammer`, 1 | `first-job` | 10 |
| `mallet` | tools | Make a mallet | craft `mallet`, 1 | `first-job` | 10 |
| `carpenter` | wood | (unchanged) | the carpenter's bench, made and placed | `hammer` | 10 |
| `chair` to `find` | wood | (unchanged) | as today | as today | 105 |
| `house` | wood (moved from Houses) | (unchanged) | 6 walls, a door, a roof | `hammer` | 40 |
| `mason` | stone | Lay stone | build 4 stone pieces (`stone`) | `mallet` | 10 |
| `well` | stone | Dig a well | build `well`, 1 | `mason` | 15 |
| `draw` | stone | Draw water | draw water at a well, 3 | `well` | 5 |
| `stone-wall` | stone | Raise a stone wall | build 8 `rampart` | `draw` | 25 |
| `tower` | stone | Build a tower | build `tower`, 1 | `stone-wall` | 20 |

- The branch is drawn as the two tools side by side, the wood path under the
  hammer and the stone path under the mallet. The Houses branch keeps
  `logs`, now after `house` in the wood path's column.
- New objective kind `draw` (water drawn at a finished well), counted where
  `Request::DrawWater` is answered; `build` gains the names `stone` (any
  piece whose tool is the mallet), `well`, `rampart` and `tower`.
- **Saves**: a mission done stays done. A world that made the bench before
  this change keeps `carpenter` and everything after it done, with `hammer`
  shown open beside it (the tree's rule for a mission added later); a world
  that built a house keeps `house` done in its new place. Coins already paid
  are never paid again.
- **Starter tree**: unchanged.
- **Infrastructure missions** (phase 4a): their wall, well and aqueduct
  objectives say nothing about the tool; the right tool for each piece meets
  them.

### 14. Locale

Plain, the way a game says it (CLAUDE.md, "Game text is plain"):

| Key | Text |
| --- | --- |
| `goods.stone-hammer.name` | stone hammer |
| `goods.bronze-hammer.name` | bronze hammer |
| `goods.iron-hammer.name` | iron hammer |
| recipe card names | STONE HAMMER, BRONZE HAMMER, IRON HAMMER |
| `site.needs_hammer` | Needs a hammer |
| `survival.wear.hammer_broke` | Hammer broke |
| `town_missions.hammer.title` | Make a stone hammer |

`site.needs_mallet` goes in the same commit that stops using it (the lint
fails on an unused key). `goods.mallet` keeps "mallet".

### 15. Multiplayer: one rule, the server's

`pbd_core::building::planner::strokes_for(piece, tier)` and
`pbd_core::goods::best_hammer(pack, wear)` are the rule, called by the
desktop's strike and by the server alike. The server reads the striker's
pack and wear, counts the strokes on its own clock from the client's held F,
places the piece and spends the use in one journal line; a client draws its
own predicted stroke and the server's count wins. The bench's requirement
is checked where the queue is checked, on the server for a server's world.

### 16. Saves

- Nothing is renamed and no format changes. `mallet` stays `mallet`; its
  recipe code stays `mallet`.
- Three new goods are new ids; an older build that meets one in a pack
  keeps it as an unknown good, as for any good added since.
- The `wear` record's `hammer` map is additive; absent reads full.
- A site half built with the mallet goes on with any hammer; a piece's
  strokes so far are not saved (today's rule), so nothing carries over.

## The mockup (M36, the Hammer tab)

`docs/mockups/tool-motion.html#hammer`, a new tab on Tools in Hand (CLAUDE.md,
"Update the existing artifact"):

- **Build** (first, the owner's "assembling houses, wooden structures"): a
  timber house on a hex floor, its back walls up, the next pieces as the
  planner's cyan ghosts; hold to strike, piece by piece, the wall shaking on
  each impact and popping solid on its last stroke, the eye turning to the
  next ghost, then the roof.
- **Bench**: a plank on the carpenter's bench, a peg (or an iron nail, the
  G26 comparison) driven home stroke by stroke.
- **Today and Proposed** in one view: today, the slot's axe stands still in
  the hand while the count rises on the press and every 0.5 s; proposed,
  the hammer's stroke lands on each count.
- **Tiers**: mallet, stone, bronze and iron in the hand, the strokes a piece
  takes changing with them.
- Day and night (the bar's switch), lit at night by a lantern on a post at
  the house and on the bench; Slow x0.25 and Show poses; sliders for the
  rule (`stroke_s`, `first_stroke_s`, the tier multipliers) and the stroke,
  printing the RON blocks.
- The hand is `hand-model`'s, gripping the hammer where it grips the axe.

Approximated in the mockup: the hammers are built in the page's script from
the same shapes the bake script will write, not loaded from glTF; the house
pieces are plain panels in the settlement textures, not the planner's cut
pieces; the ghost is a flat cyan tint.

## Risks / Trade-offs

- **The first stroke is 0.23 s later.** A rule change made for the drawing's
  sake. Without it the first impact would be drawn after the piece already
  counted. The delay is once per press.
- **Bronze and stone take the same strokes for a wall.** Rounding a base of
  3; the stair and floor tell them apart. If the owner wants every tier to
  differ on every piece, the base counts double (6, 4, 8, 2) and the beat
  halves; that is a look change and goes to the survey.
- **Four hammers in a pack** if a player keeps them all. They stack one each
  and can be stored; only the best strikes.
- **A cloud session cannot judge the stroke's feel**: the screenshots are
  software-rendered stills (SwiftShader). Smoothness is the owner's, on the
  mockup and then in the game.

## Migration Plan

None: no saved shape changes (design 16). The game code lands after the
owner's approval of the Hammer tab.

## Open Questions

None. G25, G26 and G27 were answered on 2026-11-29 (decision 0). The Hammer
tab of M36 shows the answers and waits for the owner's approval for build.

## As built (2026-11-30, tasks 2, 3 and 4)

Built on `claude/phase-2-1` in a cloud session: implemented and unit tested,
not played (CLAUDE.md, "Cloud sessions implement and unit test"). Every
departure below is a recommendation taken (ask only with screenshots).

- **The rule is one module**, `pbd_core::building::hammer`: `SiteTool`
  (`Mallet`, `Hammer`), `Striker` (the mallet and the three hammers, by
  good), `hammer_tier`, `best_striker` and `best_hammer` (the highest tier
  carried and not broken), `strokes_for(base, mult)` and the strike's
  `StrikeClock`, whose strokes land at `first_stroke_s` after the press and
  every `stroke_s` after it. `Tunables::strokes_for(piece, striker)` scales
  a piece's base strokes.
- **One multiplier map**, `hammer_strokes: (mallet: 1.0, stone: 1.0,
  bronze: 0.6, iron: 0.4)` in `building_planner.ron`, the mallet's beside
  the hammers' (the mockup printed `mallet_strokes` apart).
- **Each piece row is `(tool, goods)`** in `building_costs.ron`, and
  `CostTable::tool_of` reads it. By material: a straw or timber house is
  struck with a hammer throughout; a stone house's walls, doorways,
  windows, floors and stairs with the mallet, its posts, lanterns and roof
  with a hammer; a half-timber house's floor with the mallet and the rest
  with a hammer; a door leaf hung in its doorway with a hammer. A town
  wall's stone course and tower, a well's lining and parapet, and its shaft
  (a new `well_shaft: (Mallet, [])` row, dug and paid for with nothing)
  with the mallet; the palisade's bank and logs, the windlass and the well
  house's roof with a hammer.
- **Wear** is kept by the good's code in an optional `hammers` map of the
  `wear` record (absent reads full), so two hammers of one tier wear as
  one and the tier alone chooses. A use is written in its own line after
  the piece's line, not in the same one. A piece of furniture spends its
  use when it is queued at the bench, where its planks are taken, not at
  the job's finish. "Hammer broke" is the survival line already shown for
  every tool, `{tool} broke`, with the hammer's name. Repair is the
  workbench's and the smith's `Mend`, with a `Mend::Striker`.
- **The stroke's weights are the mockup's version 20**: mallet 1.3, stone
  1.15, bronze 1.0, iron 0.95 (design 10 had 1.15, 1.2, 1.0, 0.95), with
  `fade_s`, `revert_s` and `drive_m` in the same `hammer` block of
  `held.ron`. `HammerSettings::fits` holds the strike, the hold and the
  recoil at the heaviest weight under `stroke_s`, and a test holds the
  shipped block to it.
- **The face's turn toward the crosshair is found from the model**
  (`held::hammer::calibrate`, the mockup's `calibrateHammer`): each tool's
  face point rides in `held_tools.ron` (`face`), and the four tools are
  held in the axe's grip and hand, as on the page.
- **The noise cutaway** is a twelfth vec4 of the field-lit row (`build`,
  from `field_light::Assembling` on the piece's root), cut in
  `field_lit.wgsl`'s main pass with the mockup's noise and its warm edge.
  No new pipeline: the struck piece is drawn with the plots' own town
  materials, lit as the terrain is (`LitByField`, `LitLikeTerrain`, the
  terrain's sun and shadows). Not cut in a prepass, as architecture mode's
  cutaway is not: the piece casts its shadow whole. It is cut as the ghost
  is (`building::cut::cut`), without the plot's footings, and drawn whole
  for 0.1 s past its placing, until the plot draws it.
- **Old saves and the town tree**: the tree's own rule marks a done
  mission's parents done (`starter-missions`, "The first mission"), so a
  world that made the bench or built the house before this change has
  `hammer` done with them, quietly and unpaid, rather than shown open; the
  mallet is open beside it. The hammer mission is "Make a hammer" (M33
  version 14), not design 14's "Make a stone hammer". The branches are
  `tools`, `wood` and `stone`; `houses` keeps the logs and is named LOGS.
- **`build` names**: `well` counts once, when the windlass finishes a well;
  its other parts count as `well-part`, which no mission names. `stone` is
  counted beside the piece's own name for every piece struck with the
  mallet. A stone path mission's icon is the stone's or the water
  bucket's: no well or wall icon exists yet.
- **The server** strikes no site's piece and queues no station today (a
  site is single player in this build), so nothing there calls the strike
  or the bench's check; it counts `draw` where `Request::DrawWater` is
  answered. The protocol is unchanged at 6.
- **Left for later**: the drawn stroke at a running carpenter's bench (task
  3.6); the broken icons are drawn but the pack slot still shows a broken
  hammer with its whole icon; a weapon or a light in the right hand is not
  put away while a hammer strikes (only the slot's tools are).

The `loading_terrain` test (found while checking this change's build): its
old path never planned the roads that the loading path plans and stores
(`townsfolk` design 11, `f49c2306`), so the two paths' records differed in
their `road` and `road-net` records on `f5610c86` as on the branch head.
The old path now plans them as the roads' own step does.
