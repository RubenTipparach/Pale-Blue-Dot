# Design: building-planner

## Context

`player-building` is built (phase 3, `claude/phase-2-1`): pieces on the
planet's own cells (B1), one rule function each with the first to fail as
the reason (B2), each piece a `piece` record on the durable path (B3), the
plot's pieces cut like a town's (B4), and build mode on N with a palette, a
ghost and a whole-blueprint fill (B5). Its decision 5 makes a blueprint a
template's building; decision 7 makes free building a world setting and the
only one that exists. Doors, the build camera (task 4.5) and the footing
(decision 8) are being built beside this write-up; furniture is its own
change (`furniture`).

The owner (2026-11-23) asks for presets for houses and buildings, for the
player to design structures and build to blueprints instead of free
building, for a building planner that can change a building mid-build, and
for a mockup to fine-tune.

## Goals / Non-Goals

**Goals:**
- A planner screen that designs a structure on the hex grid, checked by the
  same rule functions as build mode.
- A preset library fitting the towns, editable and savable as the player's
  own blueprints.
- A blueprint set out in the world as a construction site, checked whole,
  turned in sixths, built piece by piece from the pack.
- A site changed mid-build: what is left updates, what is dropped comes
  back.
- Blueprints and sites as stored records, old saves unchanged.
- A mockup with the numbers the owner will tune.

**Non-Goals:**
- Furniture itself: the planner marks a furniture slot; what fills it is
  `furniture`'s.
- Towns building from player blueprints (phase 4, town building).
- Multiplayer sharing of blueprints (phase 3b carries records already; a
  shared library is later).
- New kits or materials. Kits whose material does not exist yet (brick) are
  shown and locked in planned worlds, "Needs bricks".

## Decisions

**0. The planner is for outside the towns (owner, 2026-12-02).** "the house
builder is mainlty for outside of the town. the town itself should be
preplanned with buildings from the start". The planner and its presets build
out in the world beyond a town. A town is laid out with its buildings from
the start by the world; it is not drawn in the planner. Recorded in M6's
info modal.

**1. A plan is in its own coordinates, charted onto cells when set out.**
- A plan is a list of plan pieces on a flat hex grid of its own: axial
  `(q, r)` from the plan's origin cell, a side `0..5`, a storey `0..`. The
  same six kinds as `building::Shape`, plus a furniture slot:
  - `Wall { cell, side, storey, opening }` (outer walls and inner walls);
  - `Floor { cell, storey }`;
  - `Stair { foot, side, storey }` (the head is the foot's neighbour across
    `side`);
  - `Post { cell, corner, storey }`;
  - `Lantern { cell, storey }`;
  - `Roof { storey, shape }`, fitted over the storey's cells not under a
    floor of the storey above, by `blueprint::fit_roof`;
  - `Slot { cell, storey, side, kind }`, a furniture slot: `kind` one of
    `furniture` design 2's pieces (bed, table, chest, bench, chair...), `side`
    0 to 5 for its back to that side or 6 for the cell's middle, exactly as
    `building::Shape::Furniture` (`furniture` design 3) stands.
- Charting a plan onto the planet is the template charting
  `building::blueprint` already does (`chart(patch, first, at, turn, ..)`),
  generalised to plan pieces: the origin on the aimed cell, side 0 on the
  cell's side `turn`, the ground storey on `base_over`. Each plan piece
  becomes the `Piece` build mode would place there, with the plan's kit.
- *Why its own coordinates:* a plan drawn at a table has no place yet, and
  the same blueprint is set out many times, anywhere, at any of six turns.

**2. The planner checks a plan with build mode's rules.**
- The planner charts the plan onto a flat stand-in patch: a hex disc of the
  plan's radius with no pentagons and its ground at storey 0. It runs
  `building::check_layout` on the charted pieces, so `held_up`, `headroom`,
  `stair_cut`, `landing`, `room`, `roof_overlap` and `opening` are the
  game's own functions, with their `build.refused.<rule>` reasons.
- The planner's own checks are only what a plan has and a piece does not:
  - `plan_size`: more cells than `max_cells` or wider than `max_radius`
    (so a site always cuts in one plot, `PLOT_M`), "Too big to plan";
  - `storeys`: more than `max_storeys`, "Too many storeys";
  - `way_in` (a warning, not a refusal): no door on the ground storey,
    "No way in".
- A broken rule shows on the plan where it breaks: the piece red, its
  reason in the checks list. A plan with a refusal can be saved as a
  draft; it cannot be set out.
- *Why not new rules:* one rule set for towns, build mode and the planner is
  what `player-building` decision 3 is for. A plan accepted at the table is
  refused in the world only by the world (decision 5).

**3. The planner screen.**
- **Opened** at a drafting table (`drafting-table`, a station made at the
  workbench from 6 planks and 2 rope, its recipe unlocked by the town tree's
  house mission), with F; or in build mode with O (free in build mode, from
  B5's list: I, K, N, O, U, Y; recommendation taken, ask only with
  screenshots). Aimed at a site or at a player's house, O opens that one.
- **Layout**, in the stone-and-wood UI (M29): the plan in the middle, seen
  from above, one storey at a time with the storey below faint under it;
  the presets and the player's blueprints on the left; the checks and the
  bill of materials on the right; the storey picker, the kit and the roof
  shape over the plan. A turnable 3D preview of the whole plan uses the build
  camera (`player-building` task 4.5) once that is built.
- **Tools:** Room (paint and erase cells on this storey; outer walls follow
  the room's edge), Wall (an inner wall on an edge), Door and Window (on any
  wall), Stair (a foot cell, then the wheel turns it), Lantern, Slot (bed,
  table, chest, bench, chair, any of `furniture` design 2; the wheel turns it), Erase. Ctrl-Z undoes.
- **Outer walls are drawn by the room.** Painting cells makes their outside
  edges walls; an opening on an outer edge stays when the room grows past it
  only if the edge is still outside. So a plan cannot have a missing wall by
  accident, which is the jankiness free building has.
- **Names.** A saved blueprint takes a name the player types; the presets'
  names are locale keys (`blueprint.preset.<id>`).

**4. Presets: data, sized, and the towns' own.**
- `assets/config/blueprints.ron` holds the presets as plans, each with an id,
  a locale key, its kit, and three sizes (small, standard, large). Ids are
  saved in a site's record, so a preset id is never renamed once shipped.
- The library at first (standard size, cells x storeys):
  | Preset | Kit | Small / standard / large (cells x storeys) | Notes |
  | --- | --- | --- | --- |
  | Straw hut | straw | 1x1, 1x1, 2x1 | the first night's shelter, cone roof |
  | Cottage | timber | 2x1, 3x1, 6x1 | a door, windows, table, bed and chair slots |
  | Two-storey house | fieldstone | 3x2, 6x2, 8x2 | a stair and its landing, beds upstairs |
  | Townhouse | half-timbered | 6x2, 6x3, 8x3 | narrow, for a town lane, a stair each storey |
  | Workshop | timber | 4x1, 6x1, 8x1 | a double door, a bench slot |
  | Shop | half-timbered | 3x1, 6x1, 8x1 | front windows, a counter (table) slot |
  | Barn | timber | 6x1, 8x1, 12x1 | a double door, store slots |
  | Stable | timber | 3x1, 4x1, 8x1 | a double door, for the horse cart (`land-transport` 10) |
  | Warehouse | fieldstone | 6x1, 12x1, 15x1 | a double door, chest slots |
  | Tower | fieldstone | 7x2, 9x3, 12x3 | a stair a storey, a flat roof with a parapet |
- Doors, windows, lanterns and slots are laid out by rule from the
  footprint (the door on the front's middle edge, two side by side for a
  double door, windows spread round each storey, a lantern in each
  storey's middle), so a size is only a footprint and a storey count. The
  mockup's three sizes are these; every one passes the planner's checks.
- **Every plain building of the settlement templates** (`assets/settlements/`,
  `blueprint::plain`) is in the library too, under the town's name, as
  `player-building` decision 5 has them. So the towns' houses are presets
  without being copied by hand.
- A preset is edited like any plan; saving it makes the player's blueprint
  (decision 9). The preset itself never changes.

**5. Setting out a site: checked whole against the world.**
- In build mode the Blueprint slot holds the presets and the player's
  blueprints (the wheel steps them, as B5's blueprint choice). The whole
  plan is a ghost at the aim; the wheel with shift turns it a sixth
  (`rotation_step`, 1 sixth; the grid allows nothing finer).
- The whole plan is checked before anything is set out, the first failure
  named:
  - charting: a pentagon under or beside it, "A five-sided cell";
  - the ground: more than `max_footing` layers between its highest and
    lowest cell under the ground floor, "Too steep here" (a footing,
    `player-building` decision 8, fills up to that);
  - in the way: a solid block (a player's edit or a rock above the ground
    floor), a tree, a road cell or a town's footprint, "Something is in the
    way". Each of these takes only the block it is on, never its whole
    column (owner, 2026-11-23: "The tree being in the way thing should only
    apply to the block three is actually on. Not the whole column"): a tree
    refuses only the plan's pieces in its cell on the ground storey, so a
    storey can stand over it once that cell is left out of the ground floor,
    and a road cell or a lamp likewise;
  - existing pieces: any piece of the plan failing the slot rule against
    pieces already in the world, "Something is already here";
  - and `check_layout` on the charted pieces with the world's own, so a plan
    against a town's wall is refused as a single piece would be.
- **Place sets it out.** It costs nothing and takes nothing: the site record
  is written (decision 9), survey stakes stand at its outer corners and lime
  lines are painted along its outer walls into the cells' tops, in the
  paving marks' look and bits (`townsfolk` 39a: lime blended into the
  biome's own top, ragged, lit as the ground is; stakes of split timber with
  dyed cloth, one form each, `LitByField` and `LitLikeTerrain`).
- **The ghost.** Every piece still to build is drawn translucent, in the
  piece's own cut (as build mode's ghost, B5), tinted `ghost_tint` at
  `ghost_opacity`. Pieces that can be built now (held up by what is built)
  are at full ghost strength; pieces waiting on others at
  `ghost_waiting_opacity`. No outline: the ghost is a tint of the shape,
  never an edge drawn round it. A ghost is a preview and is not lit by the
  field; it is drawn only within `ghost_reach_m` of the player and on the
  map.

**6. Building a site, piece by piece.**
- **Mallet in hand, materials in the pack, interact on a ghost.** With the
  mallet (`tool:mallet`, a tool made at the workbench from 1 log and 1 stone,
  unlocked with the drafting table) in the tool slot, F on a ghost piece
  within reach (4 m) that is buildable now strikes it. A piece takes
  `strokes` strokes on the mallet's stroke beat (`held-swing`); held, F keeps
  striking and moves to the next buildable piece in reach, so walking a
  wall line with F held builds it, as paving does (`townsfolk` 40).
- On the last stroke the piece's goods are taken from the pack and the piece
  is placed: an ordinary `piece` record, through the same placement check as
  build mode, with the pack in the same journal line. Refused, nothing
  taken, with one plain line: "Needs a mallet", "Needs 4 planks", or the
  rule's own reason if the world changed under the site.
- **A furniture slot is filled, not struck.** With the slot's piece of
  furniture in the pack (made at the carpenter's bench, `furniture` design
  1), F on its slot places it: an ordinary `Shape::Furniture` piece record,
  checked by furniture's own rules (design 4 there). A slot left empty does
  not keep a site from finishing; it stays in the plan for later.
- **Order.** Any buildable piece can be struck: a floor on the ground, a
  wall on a built floor or the ground, an upper floor once what holds it is
  built, a roof once its room is closed. The compass bar shows a tick on
  the nearest buildable piece, as on a plan's next stake.
- **The HUD** shows the site while the player is within `ghost_reach_m`: its
  name, "12 of 38 left", and the bill of materials still needed against the
  pack, each good by its icon. The planner shows the same for the whole
  plan.
- **Scaffolding** (on by default, `scaffold`): when a storey above the
  ground has a buildable piece, the site puts up scaffolding round that
  storey's outer walls: timber poles lashed with rope, a board walk at the
  storey's floor line, outside each outer edge. It costs
  `scaffold_cost` (2 planks a bay, and a rope for every three bays), taken
  when it goes up and given back when the
  storey's walls are all built and it comes down. It is solid to the walker
  and climbed by its ladder bay, so the upper walls are in reach. A pole is
  one tapered hexagonal post, bound to its boards where they cross, lit as
  the ground is. *Off*, upper pieces are reached from built floors and
  stairs only. The scaffold is the site's waypoint look: like a plan's
  stakes, it shows where the work is next.

**7. Editing a site mid-build.**
- O on a site, or the site in the drafting table's list, opens the site's
  plan in the planner. Saving it changes the site; nothing changes until it
  is saved.
- The new plan is charted where the site is (same origin, turn, base) and
  diffed against the old, piece by piece, by piece id (the slot and class,
  B3):
  - **in both, same kit:** unchanged; built stays built, a ghost stays a
    ghost;
  - **only in the new plan:** a new ghost;
  - **only in the old plan, not built:** gone;
  - **only in the old plan, built:** **marked for removal** (`removal`
    "mark", the default): drawn with a pale chalk wash, struck with the
    mallet like a ghost, and taken down top first (the dependant rule,
    B2's removal), each giving back `refund_share` of its goods to the pack
    or, with a full pack, to a crate at the site;
  - **in both, kit changed:** the old piece is marked, the new kit's is a
    ghost on the same slot once it is down.
- Before saving, the planner lists what the change does: new pieces, pieces
  gone, pieces to take down, and the goods that come back.
- The changed plan is checked whole against the world (decision 5) with the
  site's own built pieces counted as its own; a plan the world refuses is not
  saved.
- `removal` "return" (a tunable, the mockup shows both): dropped built
  pieces come down at once on save and their goods go to the pack. Not the
  default: a wall vanishing from a menu is the jankiness the owner asked to
  avoid, and taking it down is a stroke the player sees.
- **A house outside any site** (built in a free world, or a world's old
  pieces) can be adopted: O on it charts its pieces into a plan with every
  piece built, and saving makes it a site. So every player building can be
  changed the same way.

**8. Costs.**
- `assets/config/building_costs.ron`: goods per piece class and kit, the
  roof per cell of its shape and material. The first table (goods are
  `pbd_core` codes; the kits' material families):
  | Piece | Straw / mud | Timber | Fieldstone, ashlar | Half-timbered |
  | --- | --- | --- | --- | --- |
  | Wall | 3 fibre, 1 log | 4 planks | 5 stone, 1 planks | 3 stone, 2 planks |
  | Door | 2 fibre, 1 log, 2 planks, 1 rope | 5 planks, 1 rope | 4 stone, 3 planks, 1 rope | 2 stone, 4 planks, 1 rope |
  | Window | 2 fibre, 1 log, 1 planks | 4 planks | 4 stone, 2 planks | 2 stone, 3 planks |
  | Floor | none (earth) | 2 planks | 3 stone | 3 stone |
  | Stair | 4 planks | 4 planks | 4 stone | 4 planks |
  | Post | 1 log | 1 log | 1 log | 1 log |
  | Roof, a cell | thatch: 3 fibre, 1 log | shingle: 3 planks | thatch: 3 fibre, 1 log; slate: 3 stone, 1 planks | thatch: 3 fibre, 1 log |
  | Lantern | 1 lantern | 1 lantern | 1 lantern | 1 lantern |
  | Furniture slot | none: filled by placing the furniture item |
- `cost_scale` scales every number (rounded up, never below 1 where the
  table has 1). Kits with a good the game does not have (brick, clay tile,
  marble) are locked in planned worlds with "Needs bricks" and their own
  locale reason.
- Free worlds ignore the table: they cost nothing, as today.

**9. Records.**
- **`blueprint`**, the player's, schema 1, id counted up and never reused:
  its name (the player's text, not a locale key), its kit, its preset id and
  size if it came from one, and its plan pieces. Stored in the world's
  journal like every record, so a world's blueprints are the world's; a
  library across worlds is a later question (it would be a profile file,
  not a world record).
- **`site`**, the player's, schema 1, id counted up: the plan copied in (a
  site never follows a later edit of the blueprint it came from), its kit,
  its chart (origin cell key, turn, base layer), the ids of pieces marked
  for removal, and its scaffold bays standing. Written on set out, on every
  plan change, and when scaffolding goes up or down, with the pack in the
  same line.
- **Built is derived:** a site's piece is built when a `piece` record of the
  same id and kit exists. Nothing in the site record changes when a piece is
  struck, so a site and its pieces cannot disagree, and a piece taken down
  by build mode in a free world is simply a ghost again.
- A site whose pieces are all built and none marked is **finished**: its
  stakes and lime lines go, the record stays (so it can be edited later).
- Both kinds go through `WorldSave::store` as `rec` lines, noted in the
  world's identity by `note_record_kinds` (B3's version bump). The edit log's
  line format does not change. An old save has neither kind and opens
  unchanged; an older build opening a newer world keeps the lines as text
  and draws the built pieces, which are ordinary piece records.

**10. Locale and game text.** Every word is a key in `locale_en.yaml`:
`planner.*` (tools, storeys, checks list, the change summary),
`blueprint.preset.<id>` and `blueprint.size.*`, `site.*` ("{left} of
{total} left", "Needs {count} {good}", "Too steep here", "Something is in
the way", "Something is already here", "No way in"), and the rule reasons
reuse `build.refused.<rule>`. Plain and short, as CLAUDE.md asks.

**11. Free building and planned building (extends `player-building` 7).**
- The world setting is `building: Planned | Free`, chosen when the world is
  made and saved with it.
  - **Planned** (the default for new worlds): the planner, presets, sites
    and costs. Build mode's palette is Blueprint, Build (the mallet's
    target, shown), Plan (O) and Take down; no single piece is placed
    outside a site, so a one-wall change is a plan edit of the house.
  - **Free**: today's build mode, single pieces and whole blueprints at no
    cost, plus the planner (a blueprint placed in a free world is filled
    whole at once, as B5).
- **Every world already made is Free**: the setting is missing from its
  save, and missing reads as Free, because that is how those worlds were
  built. Nothing in them changes.
- Recommendation taken (ask only with screenshots). M6's Site tab has a
  world-setting toggle that shows both, so the owner can try each; if the
  owner wants single pieces inside planned worlds after trying it, they are
  a plan edit away.

**12. Tunables.** `assets/config/building_planner.ron`, validated, units
named, defaults in one place:
| Tunable | Default | Unit | What it changes |
| --- | --- | --- | --- |
| `max_cells` | 24 | cells | the biggest plan |
| `max_radius` | 4 | cells from origin | fits one plot (`PLOT_M`) |
| `max_storeys` | 3 | storeys | the tallest plan |
| `rotation_step` | 1 | sixths | how far shift-wheel turns a ghost |
| `max_footing` | 2 | layers | the steepest ground a site sits on |
| `ghost_opacity` | 0.35 | 0..1 | a buildable ghost |
| `ghost_waiting_opacity` | 0.15 | 0..1 | a ghost waiting on others |
| `ghost_tint` | blueprint cyan | linear RGB | the ghost's colour |
| `ghost_reach_m` | 40 | m | how near the ghost and HUD show |
| `strokes` | wall 3, floor 2, roof 2 a cell, stair 4, post 1, lantern 1 | strokes | how long a piece takes |
| `stroke_s` | 0.5 | s | the mallet's beat (`held-swing`) |
| `reach_m` | 4 | m | how far F reaches a ghost |
| `scaffold` | true | | scaffolding for upper storeys |
| `scaffold_cost` | 2 planks a bay, 1 rope every 3 bays | | given back when it comes down |
| `removal` | mark | mark / return | dropped built pieces |
| `refund_share` | 1.0 | 0..1 | goods back from a piece taken down |
| `cost_scale` | 1.0 | x | every cost |
| preset sizes | small, standard, large | | each preset's three footprints |

## The mockup (M6 version 2)

`docs/mockups/building.html`, tabs `#planner`, `#site` and `#builder` (today's
build mode, "Free building"); the code of the new tabs is
`docs/mockups/building/planner.js`. It runs the plan model of decision 1,
the planner's checks of decision 2 (in M6's words), the presets of decision
4, the world checks of decision 5, building and scaffolding of decision 6,
the diff of decision 7 and the cost table of decision 8, with the tunables
of decision 12 as live sliders. Mockup-only, and not a claim about the
game: the stand-in furniture slot shapes (amber ghosts until `furniture` is
drawn), the plot and its neighbour, and the plan drawn flat in the planner
where the game will add the build camera's preview. Screenshots:
`docs/screenshots/building-planner/` (made with
`tools/mockup_building_planner_shots.js`, headless Chromium on SwiftShader in
a cloud session; no frame times taken).

**M6 version 3 (owner, 2026-11-24).** Two asks on the planner: "need
eraser here still" and "I also would like this to be able to toggle between
top down and isometric".
- **Erase has its own icon**, a rubber (`icon_eraser.png`, drawn by
  `tools/art/building_art.py`), not the pickaxe, which stays Free building's
  remove. It removes a door or window on an edge (the wall comes back), an
  inner wall, a stair, lantern or slot, and then the cell.
- **An outside edge can be clicked from outside.** Door, Window, Wall and
  Erase aimed at a room's outer edge from the cell beyond it act on the
  room's edge, where they used to say "Paint a room here first".
- **Top down or isometric**, a toggle beside the storeys. Isometric turns the
  plan 45 degrees and stands the walls up, the back outside walls full
  height and the near and inner walls cut low (a cutaway), so the floor, the
  doors and what is on it stay in sight and every tool still works on it.
  The choice is remembered on the device. In the game this is the build
  camera's preview (decision 12); the planner keeps both views.

## As built (2026-11-24): what the design left open

The owner approved M6 for the game on 2026-11-24 ("cool implement all the
phase 3 stuff!"). Building it needed these choices the decisions above leave
open. Each is a recommendation taken (ask only with screenshots).

- **The site record's kind is `building-site`.** `site` is already the kind
  of a city site (`pbd_core::sites::SITE_RECORD`), and two meanings of one
  kind would make a world's sites and its towns' sites read each other.
  `blueprint` is free and is used as designed.
- **The mallet is carried in the pack, not the tool slot.** The tool slot is
  four tools in a fixed saved line (`hand <tool> <four tiers>`); a fifth
  widens that line and every tool picker. A mallet is a good (`mallet`, one
  to a stack) and "in hand" for decision 6 means "in the pack": F on a
  ghost strikes when one is carried, else "Needs a mallet". Its recipe (1 log,
  1 stone at the workbench) is open from the start: in a planned world the
  town tree's house mission is built with it, so locking it behind that
  mission would leave the mission unreachable. The drafting table's recipe
  (6 planks, 2 rope) unlocks on the house mission as designed.
- **The drafting table is a block** (`Material::DraftingTable`, code 41),
  drawn in the workbench's wood with a sloped board on its top, set down like
  every station; F on it opens the planner. It queues no jobs.
- **A doorway's leaf comes with its wall.** A plan's door opening charts to
  the wall with its doorway and a door piece (`Shape::Door`) hung in it; the
  cost table's door row pays for both, and the leaf is placed on the wall's
  last stroke, in the same journal line. No door is taken from the pack.
- **Posts.** The planner has no post tool (the mockup has none); a plan keeps
  posts only when it is adopted from a house that has them.
- **The planner's stand-in patch** is a flat hex disc built for the check
  (`plan::flat_patch`): exact neighbours and corners, no pentagons, its
  ground at one layer, so build mode's rule functions run on it unchanged.
- **The game's rules decide, not the mockup's.** Where the mockup words a
  check its own way (a stair with no floor at its foot, an upper floor over
  nothing), the game reports the rule that breaks (`held_up`, `landing`...)
  with its `build.refused.*` reason. One consequence: a storey that leaves
  part of the one below open makes that part a flat roof, and two roofs a
  storey apart over neighbouring cells are refused (`roof_overlap`), as they
  are in build mode.
- **The world setting is the identity's `building` field.** Missing reads
  Free (every world made before); a world this build makes is written
  Planned. An older build ignores the field and plays the world as Free.
- **The plan is drawn as a picture.** The planner's plan view, top down and
  isometric, is painted on the CPU into one image the UI shows, redrawn only
  when the plan, the storey, the view or the hover changes; a click is
  mapped back through the same projection. The turnable 3D preview still
  waits for the build camera (decision 3).
- **Lime lines use the paving marks' bits.** A site's outline is marked as
  a loop of cells just inside its outer walls, each cell's band running to
  the cells before and after it on the loop, through the same `spare[2]`
  bits and texture as a road's marks (`townsfolk` 39a). So the lime runs
  through the outer cells' middles rather than exactly under the walls; the
  band and the stakes go when the site is finished.
- **What the first cut leaves out**, each said here so it is not
  mistaken for done: the scaffold had no ladder bay (since added, "The
  scaffold's ladder bay" below); "in the way" is a solid block or a standing plant (a tree, a cactus, a wild plant), not yet a
  road cell or a town's footprint; a marked piece taken down with a full
  pack is refused ("No room") rather than its goods left in a
  crate; in a planned world build mode's palette is unchanged but every
  slot except Blueprint, Remove and Furniture says "Build from a plan".
- **Turning.** Charting a plan one sixth on turns it one sixth: a plan
  turned k sixths and charted k sixths on stands on the same cells
  (`Plan::turned`, pinned by a test at all six turns).
- **No held-swing yet.** A stroke is F on the mallet's beat (`stroke_s`),
  with the compass tick and the count; the first-person mallet swing waits
  for a mallet model in `held-swing`.

### The captures' faults, found and fixed (2026-11-24, second pass)

The first captures (task 3.7) showed four faults. Each is a recommendation
taken (ask only with screenshots); the retaken captures are beside the old
in `docs/screenshots/building-planner/`.

- **A cactus stood inside a set-out cottage.** The whole-site check's "in
  the way" read `under_standing_tree`, which asks `grows_tree`. A desert
  cactus is scenery the tree draw draws but `grows_tree` is false for it
  (`tree_kit::grows_cactus`: it is never chopped), so it was never in the
  way. Measured in the capture's log: every ground cell under the cottage
  read "tree false" while a cactus stood in one. Fixed by asking what
  stands, not what can be chopped: `flora::stands_plant` (a tree not
  felled, or a cactus) and a wild plant not picked (`farm::wild_at`), on
  the ground block and the storey over it. The reason is build mode's own
  `site.refused.in_the_way`. Pinned by `flora::a_cactus_stands_in_its_cell`.
- **Scaffolding never went up.** Measured with the capture's log (a line
  per storey: walls built and whether scaffolding is wanted): on the real
  desert ground the two-storey house stood half its cells at layer 208 and
  half at 209, so in the capture's pass-by-pass striking the ground floors
  over the low cells were held up only by a neighbour's floor, came late,
  and the walls on them later still; meanwhile the upper floor and twelve
  upper walls went up over the finished half. 11 of 18 ground walls stood,
  and `wants_scaffold` asked for every wall below to be built first, so it
  never wanted any. The rule was stricter than the requirement ("a site
  with a buildable piece on a storey above the ground"). It now wants
  scaffolding round a storey whose own walls are not all built once the
  walls below are all built *or a piece of that storey already stands*;
  pinned by `scaffolding_is_wanted_while_a_storey_is_worked_on`, which
  strikes in both orders. The capture now strikes lowest first, one piece
  at a time, as a player goes up. The scaffold's plot was already drawn
  as a plot is (`builds::spawn_plot`: `LitByField` and `LitLikeTerrain` on
  its root, the settlement set's `plank`, `poles` and `rope` textures,
  smooth normals round the poles and hard only at the boards' edges); it
  had simply never been spawned.
- **The planner did not list a change before Save change** (decision 7).
  It now shows, over Save change, the pieces the change adds, the pieces it
  removes (ghosts dropped and built pieces marked, furniture slots not
  counted) and, in a planned world, the goods the built ones give back at
  `refund_share`, from the same `site::diff` that Save change applies
  (`construction::change_of`); "No change" when the plan is the site's.
- **The ghost glowed at night.** A ghost stays a preview the field does not
  light (decision 5), so instead of lighting it, it is dimmed with the sun:
  full by day, `ghost_night` (0.05, a new tunable) of it once the sun is
  down, along the terrain's own dusk curve (`Clock::daylight`). Measured in
  the night capture: at a first guess of 0.22 the ghost still read several
  times the ground's brightness; 0.05 is the terrain's own ambient floor.
  Its opacity is unchanged.
- **The lime line was faint** under the ghost floor. The terrain's lime band
  (`planet_surface.wgsl`, `townsfolk` 39a) is laid stronger: dust 0.94 at
  its middle and 0.70 at its edge (was 0.82 and 0.55), gaps in a tenth of
  its texels (was 0.18), and a little paler. It is the same band a road's
  survey marks use, so they read stronger too.

### The owner's answers on the captures (survey P3, P4, 2026-11-24)

- **P3, the ghost at night.** The owner: "The night is too faint, please
  make it glow a bit more at night". `ghost_night` goes from 0.05 to
  0.12. Judged in 22:00 captures: at 0.2 (the first try) the ghost is the
  brightest thing in the frame by far, its walls a flat bright cyan
  (`game-site-night-0.2.jpg`, kept beside it); at 0.12 it is a little
  softer and still glows plainly over the dark ground. Retaken in
  `game-site-night.jpg`. Still bright on lavapipe: the owner judges it on
  the desktop, and the number is one line of `building_planner.ron`.
- **P4, the lime line.** The stronger line is kept as it is.

### The scaffold's ladder bay (2026-11-24, task 3.5's note)

Written before the code. Design 6 says the scaffold is "climbed by its
ladder bay"; the first cut had none, so an upper storey's boards were
reached only from inside the house. The walker has no climbing state (a
ladder held and climbed hand over hand would be a new movement mode), and
it does not need one: it walks up any flight whose risers are under
`walking::HOLD_M` (0.35 m), on the flight's pitch line, as it climbs a
house's stair. So the ladder bay is a **ship's ladder**: steep open treads
between two stringers, which the walker walks up.

- **Where.** Off the first bay of the scaffold's list (its order is the
  storey's outer edges', so it is the same bay every time the scaffold is
  cut), running straight out from the board walk's outer edge, square to
  the wall. Its head is the board walk's outer edge; its foot is on the
  ground the scaffold's poles stand on.
- **Its shape.** `LADDER_RISE_M` 0.25 per tread (under `HOLD_M`), as many
  treads as the storey's floor line needs (12 for a 3 m storey), a run of
  `LADDER_RUN_M` 0.22 a tread, so a 3 m storey's ladder is 2.6 m out from
  the boards, about 49 degrees: steeper than a house stair (31), as a
  ladder is. Measured in the walker test: the walker climbs a flight's
  pitch line at its walking pace, so on the ladder its eye rises more
  than the 0.12 m a tick the stair tests bound (it did on every tick, at
  0.3 m a tread too), but never a whole tread at once; the ladder's test
  holds it under a riser a tick, with no tick in the air. `LADDER_HALF_M` 0.4 either side of its middle: wider than the
  walker's body (0.3 m round), narrower than a bay.
- **What the walker meets.** A `Surface::Flight` from the foot to the
  head, its last tread level with the boards, so the walk goes from the
  ladder onto the boards with no step. The stringers are not walls:
  the flight's own surface is what it stands on, as on a house stair.
- **How it is drawn.** Each tread a bevelled plank slab (the board walk's
  `slab`); two stringers of the scaffold's `poles` texture, each one slab
  laid along the pitch, cut square at the ground and at the boards; a rope
  collar where each stringer meets the board walk's pole line. Smooth
  where curved, hard at the planks' edges, as the rest of the scaffold.
  Lit as the scaffold is (it is part of the scaffold's plot).
- **Cost.** None extra: the ladder is part of the scaffolding, which is
  paid by the bay (`scaffold_cost`). Recommendation taken (ask only with
  screenshots).
- **Pinned by** a core test that the scaffold's solids carry the flight,
  its risers each under `HOLD_M` and its head level with the boards, and
  an app test that the walker walks up it onto the boards with no jump.

## Town walls and wells (phase 4a, 2026-11-29)

**The owner, 2026-11-29:** "I would get rid of civil works, just the
ability to build those town walls would be nice, you can roll that into the
ouse building/architecture system". And, the same day: "make the wells part
of the building planner too".

So the civil works change is withdrawn (its directory is deleted; git keeps
the record), and two things it held come here, as presets of this planner:
the town wall and the well. Bridges, culverts, retaining walls, ferries,
mill races and steps are dropped. Nothing here is built; the game code waits
for the owner to look at M6's Town walls tab (`building.html#walls`) and ask.

### 13. What a world town's wall is today

A player's wall matches the walls the world already raises, so it is read
off them, not invented:
- **Masonry cells** (`settlement::MasonryCell`, `assets/settlements/v1/town.json`):
  a whole hex column from the cell's ground (`from`) to the walk (`to`, 9
  over the datum on the walled town: 8 m over its ground on most of the
  ring). Cut by `settlement::pieces::cut_masonry`: sides in the town's
  `MasonryMaterial.wall` (`rubble`), the walk's top in `.top` (`flag`), a
  side drawn wherever its neighbour does not fill it (`town-gates`).
- **Merlons** on the edges named in the cell's `merlons` (the outward ones):
  two to an edge at 0.19 and 0.81 of it, `MERLON_M` 0.62 m wide, 1.2 m
  high, 0.5 m deep, solid.
- **A gate** is two masonry cells side by side whose `from` is 4 m over the
  passage's ground: a 5.67 m wide, 4 m high passage under a vault of
  dressed `stone` (`MasonryMaterial::vault`). The world's gates have no
  doors.
- **Stair towers** are one-cell buildings of the `tower` kit
  (`assets/config/kits.ron`: `stone` walls 0.5 m, a `slate` cone roof,
  `flag` floor), walls to 10 m, a newel stair to the walk at 7 m with a
  doorway onto it.
- **The ground steps** under the ring (the walled town is `terraced`): each
  cell stands on its own ground, so the walk steps where the ground does.
- There is no palisade in the world. Its logs are new pieces; its textures
  are the settlement set's `bark` and `timber`.

### 14. Wall pieces in the planner

A town wall is a **wall plan**: a plan of its own kind beside the house
plan of decision 1, made of a line of cells and the pieces the preset puts
on them. Its pieces, each with the planner's checks and the site's ghost:
- **Wall run**: one per cell of the line. Stone: a masonry cell cut by
  `cut_masonry`, the same function as the world's, from the cell's ground
  to the preset's walk height, rubble sides and a flag walk; one
  implementation for the world's walls and the player's. Palisade: a row of
  logs along the line through the cell (decision 17), on a low earth bank.
- **Merlons**: the parapet on the run's outward edges, the world's
  `MERLON_M` and spacing. In the cut they are one parapet with the run
  (the merlons rising from a low breastwork, their shoulders bevelled),
  not boxes set on the walk; the solids stay the world's boxes, so a walker
  meets the same wall.
- **Wall walk**: the run's flag top; where two runs differ by a layer, a
  three-tread stair is cut into the higher run's edge (CLAUDE.md, the
  owner's rule of 2026-11-14 that a step on a path gets stairs). A palisade
  has no walk.
- **Gate**: two runs side by side, a passage under them as the world's (4 m
  stone, 3 m palisade), and **gate doors**: two leaves of planks banded with
  iron, hung on the outer face, shaped to the passage's arch, opened and
  shut with F like a house door (a door piece, `player-building` B8, the
  same record). A palisade gate is two log leaves under a log lintel.
- **Towers**: a corner tower stands where the line turns, a wall tower on a
  straight run; both are the `tower` kit's one-cell tower with its newel up
  to the walk and a doorway onto it on each side the walk meets, its walls
  to the preset's tower height and a slate cone. The tower takes its cell's
  place in the line.
- **Wall stairs**: a straight stone flight against the run's inner face,
  rising four cells' length to the walk, so a wall without towers is still
  climbed. One stepped form fitted to the wall's face, cut as a stair piece.
- **Lights**: lantern brackets on the gate's faces and braziers on the walk,
  ordinary `Lantern` pieces (lit by the cell light field, `lamps-and-lanterns`).

### 15. Laying a wall out: traced on the hex grid

- **Traced like a road**, with survey stakes (`townsfolk` 39, the road
  planner, design 42). With a wall preset picked at the drafting table (or
  the Blueprint slot in build mode), the player drives a stake at each turn
  of the wall. The wall's line between two stakes is the straight hex line
  between their cells, `roads::hex_line`, the road planner's own function, so
  a wall and a road are traced the same way.
- **Closed or open.** Driving a stake on the first one closes the ring round
  the town; a wall may also run open (along a cliff, or a river bank). An
  open wall's ends are finished with a tower or a squared end.
- **It follows the ground in steps.** Each run stands on its own cell's
  ground and its walk is that ground plus the preset's height, so the walk
  steps by whole layers where the ground does (decision 14's stairs). A step
  of more than `max_footing` (2) layers between two runs is refused: "Too
  steep for a wall".
- **The gate** is set on the line with the gate piece: aimed at a run, the
  gate takes it and its neighbour along the line. A closed wall needs one
  gate before it can be set out ("No way in", the planner's `way_in`, a
  refusal for a closed wall rather than a warning). A world road or a
  player's road crossing the line becomes a gate's place by default.
- **Towers** fall at every stake where the line turns, and on a straight run
  every `tower_every` (8) cells, for a preset with towers; the planner can
  add or take one away on any run.
- **Checks**: decision 5's whole-site check, per cell of the line (a
  pentagon, a tree, a solid block, a piece already there: "Something is in
  the way"); the line may not cross a house, a town's footprint or another
  wall except at a gate; `max_wall_cells` (96) cells long. A wall against a
  world town's wall is allowed and meets it as two masonry cells meet.
- **On the map and in the planner** the wall plan is drawn as the planner's
  other plans are: the line's cells, stakes, gate and towers, red where a
  check fails.

### 16. Building a wall

- **A construction site**, exactly as a house (decision 6): the
  `building-site` record, stakes at every turn, lime lines along the line's
  cells, every piece a ghost, the count left and the bill, struck with the
  mallet from the pack.
- **Pieces in order of what holds them up**: a stone run is four pieces
  (the footing course to a layer, the wall to half its height, the wall to
  its walk, the walk with its parapet), so a long wall rises along its whole length, never one finished
  cell at a time; a tower is its body then its roof; a gate is its arch,
  then its doors; a palisade run is its bank, then its logs, then its rails.
  Scaffolding goes up beside a stone run above 3 layers, as for a house's
  upper storey (decision 6).
- **Changed mid-build like any blueprint** (decision 7): move a stake, add
  one, move the gate, add a tower, or swap the preset. The line is re-traced,
  the diff is by cell and piece: runs still on the line keep what is built;
  new cells are ghosts; built runs no longer on the line are **marked** and
  give back `refund_share` when taken down. A palisade swapped for stone
  marks its logs and ghosts the stone on the same cells.
- **Finished** when every piece is built: the stakes and lime go, the
  lanterns and braziers are lit at dusk as every lantern is.

### 17. Presets and materials

`assets/config/blueprints.ron` gains a wall group (ids never renamed):

| Preset | Height | Pieces | Materials | Goods (first guesses) |
| --- | --- | --- | --- | --- |
| `palisade` | logs 4 m | runs of logs on an earth bank, back rails, a log gate | `bark`, `timber`, `dirt` | 3 log a cell; gate 6 log, 2 rope |
| `stone-wall` | walk 5 layers, merlons 1.2 m | runs, gate with doors, wall stairs | `rubble`, `flag`, `stone` vault, `plank` doors, `iron` | 12 stone a cell; gate 10 planks, 2 iron ingot; stair 8 stone |
| `stone-wall-towers` | walk 8 layers (the world's), towers 10 m | the stone wall, with towers at every turn and every 8 cells | as above, towers `stone` with `slate` cones | as above; a tower 30 stone, 6 planks |

- All in the game's own settlement textures at the manifest's `repeat_m`,
  sampled nearest. The doors' leaves are `plank` with their iron bands
  painted into a new 32 px texture by a committed script in `tools/art/`
  (CLAUDE.md, "Every model is textured"), with its manifest row; the mockup
  uses the planks alone.
- **The palisade's logs are baked** (CLAUDE.md, "Models are baked"): three
  log variants (`assets/models/props/palisade_log_{a,b,c}.glb`, bark
  textured, sharpened, smooth across the round), placed by code along the
  line 0.32 m apart with a seeded lean and height, as trees are scattered.
  The bank and the stone runs are cut in code, as houses are.
- Costs go in `building_costs.ron` under the wall pieces; `cost_scale`
  applies; free worlds ignore them.

### 18. Wells (owner, 2026-11-29: "make the wells part of the building planner too")

- **Presets**: `well`, an open well, and `well-house`, the same under a
  shingle roof on four posts. One cell each, set out and built piece by
  piece like any blueprint.
- **Pieces**: the shaft (dug, one piece a layer, with the shovel or the
  pickaxe), the lining (fieldstone, one piece), the parapet (a fieldstone
  ring with a rounded coping, one form), the posts and windlass (a baked
  model), the bucket (filled by placing a bucket), and for the well house
  its posts and roof.
- **The water rule, kept simple**: a well's shaft goes `well_depth` (4)
  layers below its ground and holds water at its foot. The water is a look
  and a source of buckets, not a cell of the water rule: it never flows and
  never floods the shaft. A well can be dug on any ground with soil under it
  on a body with water; it is refused in a desert biome, on bare rock and
  on an airless body, "No water here".
- **What it gives**: F with an empty bucket fills it with fresh water
  (`survival-mode`'s drink), without using the well up; and it serves
  `well_serves` (16) residents of the town it stands in (`town-growth`
  design 6's water need).
- Goods: 10 stone, 2 log, 1 rope, 1 bucket; the well house adds 4 planks,
  2 log.

### 19. Saves and multiplayer

- **Pieces are cells or records, the same as houses.** A stone run, a tower
  and a gate's masonry are `piece` records with new shapes
  (`Shape::Rampart { cell, base, top, merlons }`, `Shape::Tower { cell,
  base, top }`); their solids and meshes are derived by `cut_masonry` and the
  tower kit's cut. Doors, stairs and lanterns are the existing shapes. A
  well's shaft is a dug cell column (the edit log, as any dig); its lining,
  parapet and windlass are pieces.
- **A wall site** is the existing `building-site` record with an optional
  wall plan (the stakes in order, closed or open, the gate's run, the towers
  added or taken away, the preset); the line's cells are re-derived from the
  stakes by `hex_line`, never stored. Serde default, so every existing site
  reads unchanged.
- **Old saves are unaffected**: they have no wall pieces or wall sites, and
  a world town's own wall stays derived from its template, as it is.
- **One server rule**: `pbd_core::building::wall` (tracing, the checks, the
  pieces of a run, the diff) runs in single player and on the server in
  multiplayer; a client sends stakes and strikes, never cells.

### 20. Town growth: a walled town

- A wall closed round a town's claim (`town-growth` design 1) with at least
  one gate makes it a **walled town**: the town record notes it, townsfolk
  read it as the world's walled towns' `townsfolk::Walls` (home inside the
  wall at night), and the map draws it.
- A town at town stage may ask for a wall on its board (`ask` kind
  `stone-wall`), and asks for a well when its water need is short
  (`ask` kind `well`). A town never raises a wall or a well by itself: it
  builds nothing on its own (owner, 2026-11-29, survey G21: "Nowhere";
  `town-growth` design 2). Every wall and well is the player's.
- Recommendation taken (ask only with screenshots) for everything in
  decisions 13 to 20 that is not the owner's words above. The survey's W28
  to W30 (asked with the Town walls tab's screenshots) were answered on
  2026-11-29 with the recommendations accepted: the two stone presets as
  drawn (Stone wall, walk at 5 layers; With towers, at 8, as the world's),
  the palisade as drawn (logs on an earth bank, a log gate, no walk), and the
  walk stepping with the ground, treads at each step. (recommendation
  accepted, each)
- **Approved for build** (owner, 2026-11-29: "Approved everything for build.
  Only thing that I wanted extra was aquaducts (made of stone or wood)"): the
  town walls and wells of decisions 13 to 22. The aqueducts the owner asked
  for are traced and built the same way, with survey stakes and the site
  path (`early-automation` design 16.5).

### 21. Tunables added

| Tunable | Default | Unit | What it changes |
| --- | --- | --- | --- |
| `max_wall_cells` | 96 | cells | the longest wall |
| `tower_every` | 8 | cells | towers on a straight run |
| `well_depth` | 4 | layers | how deep a well's shaft goes |
| `well_serves` | 16 | residents | how many a well serves (`town-growth`) |

### 22. The mockup (M6 version 5)

The Civil works tab is gone; **Town walls** (`#walls`, `docs/mockups/building/walls.js`)
takes its place. A hamlet of four houses round a well on stepped ground, a
plan canvas to trace the wall's stakes on the hex grid (a ring of six, or
open), the three presets, the ghost and the bill, the build stage by stage
(set out, footings, half height, the whole wall, the gate, towers, walk and
merlons, finished), the gate's doors open or shut, and a change mid-build
(marked runs). By day and at night, lit by the gate's lanterns, the walk's
braziers, the houses' windows and the well's lamp, each lighting what is
near it. Views: Gate, Corner, Walk, Well, All. Screenshots
`docs/screenshots/town-walls/`, software rendered in a cloud session.

### As built: town walls and wells (2026-11-29, a cloud session)

Built on the owner's approval of 2026-11-29 ("Approved everything for
build"), unit and app tested; nothing was played or captured (CLAUDE.md,
"Cloud sessions implement and unit test"). Where the build differs from
decisions 13 to 21, and why (recommendations taken, ask only with
screenshots; not the owner's words):
- **One rule** is `pbd_core::building::wall` (tracing, checks, towers, the
  gate, the pieces, `change`) and `building::well` (`water_here`, `draw`,
  `served`); the cut is `building::cut` with `cut_walls.rs`. The world's
  `settlement::pieces::cut_masonry` is split round a shared
  `masonry_column`, which cuts both the world's masonry cells and the
  player's runs; a test holds a player's run's solids to a world cell's of
  the same height, to the centimetre.
- **Courses are pieces, the column is one cut.** A stone run's four
  courses (to a layer, to half height, to below the walk, the walk with its
  merlons) are four `Shape::Rampart` records; the cut merges a cell's
  standing courses into one masonry column, so a finished run is exactly a
  world cell. Pieces are charted in order of how high their foot is over
  the ground, so a long wall rises along its length; a gate's runs over the
  passage are held up by the runs either side (a rule: a course beside a
  course reaching its foot).
- **The ground of each line cell is kept in the wall plan** (`ground`),
  read once when it is set out or changed: a later dig under a built wall
  never moves its pieces' ids. The line's cells are still never stored.
- **Merlons face out** of a closed ring (a cell's side whose neighbour is
  off the line and outside the ring's outline); on an open wall they face
  the right hand going from the first stake to the last.
- **A tower is one piece** (`Shape::Tower`), its body and its cone cut
  together, the `tower` kit's walls with a doorway and a floor across at
  each walk that meets it. Its newel stair is not built: a tower is reached
  along the walk, not climbed from the ground yet.
- **A palisade run is two pieces**, the earth bank (dirt sides, turf top)
  and the logs; the back rails are left out. The logs are baked props
  (`tools/art/wall_props.py`, three variants), placed 0.32 m apart along
  the line through the cell with a seeded lean and height, solid along
  them.
- **Gate doors are not built.** The gate is an open passage, as the world's
  gates are; the doors wait for their leaf texture and a gate-sized leaf.
  Braziers are not baked either: the gate's walk carries the `tower` kit's
  lanterns (ordinary `Lantern` pieces, lit by the field).
- **Scaffolding beside a stone run** and wall stairs (for a wall without
  towers) are not built. Neither is a wall meeting a world town's wall
  across a plot's edge: two runs in different plots each draw their side.
- **Wells**: a well's shaft is `Shape::Well` pieces, one a layer, each
  struck with the mallet and dug as it is struck through the dig's own edit
  path (the soil to the pack); its lining (fieldstone, with still water at
  its foot), parapet (one ring with a rounded coping, solid) and roof are
  cut in code as planner pieces; the windlass is baked. "No water here" in
  a desert, on bare rock or sand, and on a dry body (the home world has
  water under its soil, so `dry_body` is false until other worlds come).
  The bucket is filled by the core's `well::draw`; a joined player's F is
  `Request::DrawWater` (protocol 4).
- **Controls** in build mode's Blueprint slot, wall presets: a click drives
  a stake, on the first the ring closes, a click on a closed ring's line
  sets the gate and sets the wall out; Enter sets an open wall out,
  Backspace pulls the last stake, a right click pulls them all. A wall is
  changed mid-build by clicking one of its stakes with its preset in hand
  and clicking where it goes (Esc puts it back): `wall::change` re-traces
  it, keeps what still stands on the line, ghosts the new cells and marks
  the runs left off it, taken down with the mallet for their goods. Adding
  a stake to a set-out wall, moving its gate, adding or taking away a tower
  and swapping its preset are in the core's plan (`WallPlan`) and its
  `change`, with no control in the game yet; the planner screen has no
  wall tab.
- Tunables added (decision 21): `walls.max_wall_cells`, `tower_every`,
  `well_depth`, `well_serves` in `building_planner.ron`; strokes `rampart`,
  `tower`, `well`; costs `building_costs.ron`'s `walls`.

## Walls laid in cement (2026-11-29)

Owner, 2026-11-29: "Walls should comprise of both loose and crushed stone
and water. Water+ crushed rocks = cement a key ingredient for stone walls
and brick houses".

- **Cement** is a new good (`cement`, stack 32, 2 coins in `values.ron`,
  icon in `tools/gen_item_icons.py`), made at the mixer (`townsfolk` design
  41b): 2 crushed stone and a fresh-water bucket give 2 cement, the bucket
  given back. A sea bucket is not water for it.
- **Stone pays loose stone, crushed stone and cement.** In
  `building_costs.ron`: the stone family's wall 3 stone, 2 crushed, 1
  cement, 1 planks (was 5 stone, 1 planks); door and window likewise with 1
  cement; its floor 2 stone and 1 crushed. Half-timber's walls, doors and
  windows take 1 cement and 1 crushed in place of a stone. A town wall's
  rampart course is 2 stone, 1 crushed, 1 cement (was 3 stone); a tower 18
  stone, 8 crushed, 4 cement, 6 planks; a well's lining and parapet take
  cement too. Timber, straw, palisade and bank are unchanged. The brick
  kits stay locked (no bricks yet); when bricks come their row carries
  cement. Ratios a recommendation taken (ask only with screenshots).
- **Saves.** A site keeps the bill it was set out with: `SiteBody::bill`
  (absent, read as 0, in every site set out before) picks the frozen
  `building_costs_v0.ron`, never edited, for what is still to build, what a
  piece costs as it goes up and what it gives back when taken down; a site
  set out from now carries `BILL_CEMENT` (1) and pays today's table. A
  changed site keeps its bill. Nothing delivered is lost, and no refund
  hands out cement for a piece paid in stone. Pinned by
  `a_site_set_out_before_cement_keeps_its_bill`.

### Trading post, inn and church presets (owner, 2026-12-01)

Towns ask for them (`infrastructure-missions` design 11): "maybe in this
one phase 4 we can build trading posts, houses, Inns", "and churches".
Three presets in the planner's style, at three sizes like the others:
- `trading-post`: timber, a wide front with two doors and a counter
  window, chests inside;
- `inn`: half-timber, two or three storeys, beds above and tables below;
- `church`: stone, a long nave with a tower at one end.
Structures for now; the inn and trading post become working places later.
Docks and train stations wait for phase 5's ships and trains.

## Risks / Trade-offs

- **Two ways to build.** Free and planned worlds behave differently. Kept to
  a world setting, made once, so a world never mixes them; the planner is in
  both.
- **The planner is a big screen.** It is the largest UI the game will have.
  It reuses the stone-and-wood kit (M29) and build mode's pieces and icons;
  the preview waits for the build camera.
- **Charting at a slope.** A plan is flat; the ground is not. The footing
  (`player-building` 8) and `max_footing` decide how far a site may sit on a
  slope; beyond that it is refused, never bent.
- **Sites and towns.** A town growing yields to a site's cells as it yields
  to a player's edits (`world-persistence`): the site record names its cells
  as the player's from set out, so a town never builds into a half-built
  house.
- **Costs are new.** Every number in decision 8 is a first guess, in the
  mockup's sliders; the owner tunes them there.
- **A wall is long.** 96 cells of masonry is a big site; its pieces are
  four to a cell so the ghost and the HUD stay small, and only the cells
  within `ghost_reach_m` draw their ghost.

## Migration Plan

- New record kinds only; nothing read today changes. Worlds without the
  `building` setting read as Free (decision 11). Free worlds' existing piece
  records become adoptable houses (decision 7) without being rewritten.
- A digest of the piece records of a free-built test world is taken before
  this lands and held after it: the planner never touches pieces it was not
  asked to.

## Open Questions

- None for the owner without screenshots. The Site tab's world-setting
  toggle and the removal toggle are there for the owner to try; decisions 7
  and 11 are recommendations taken (ask only with screenshots) until the
  owner tunes them in M6.

## Blocks as scaffolding (owner, 2026-12-04)

The owner: "all blocks should be treated as scaffolding for when building
stuff, once construction is done, the player can hammer the door in and the
scaffolding crumbles", and "that way, no matter the size of structures
player can always climb in any direction". So there is no height limit and
no special climbing piece: placing blocks is how the player reaches any part
of any site. (A ladder piece was drafted first and dropped for this.)

- **What counts.** A block the player places inside an active construction
  site's footprint, or within 2 cells of it, is marked as that site's
  scaffolding. This covers pillars, steps and bridges. A site is active from
  set-out until it completes.
- **Recorded.** Each mark is a record (`scaffold` kind: site id, cell, layer,
  material) taken in the same transaction as the placement. It survives a
  reload.
- **The plan's cells win.** A scaffold block never stands for a plan piece:
  - It never counts as a built piece.
  - It never fills a dig piece's cell as far as the site is concerned. A
    dig piece is done when its cell is open, and a scaffold block in it is
    simply struck out with the pick when the bot or player gets to it.
  - Placing a scaffold block where a built piece stands is refused, as any
    placement into a solid cell is.
- **Completion.** The site's last piece (a house's door, a yard's last
  piece) is hammered in as today, and that completes the site. Every
  scaffolding block of that site then crumbles: a short dust burst (the
  dig particles) and the block-break sound, played per block. Its material
  goes back to the player, into the pack, or dropped at the player's feet
  as items where the pack is full (recommendation taken, ask only with
  screenshots).
  - A scaffold block the player has already dug out is not given back
    twice: only blocks still standing crumble.
- **The bot.** It builds scaffolding freely inside a site, and its stuck
  rule allows pillars there. This also ends the "pillars refill dug cells"
  problem: a pillar on a dig cell is scaffolding, not a plan cell.
- **Tests.** Core:
  - a placement in or near a site's footprint is marked;
  - a placement elsewhere is not;
  - completion lists the site's standing scaffold.

  App:
  - the marks survive a reload;
  - completing a site removes its scaffold and gives the blocks back;
  - a full pack drops them.

## A supply crate per site (owner, 2026-12-04)

The owner, on the shipyard panel's "99/46": "it should be deposited into a
supply crate".

- **The crate.** Every construction site gets a supply crate, set down with
  it at the site's edge: the nearest cell outside the footprint to the
  site's origin, on its ground. It is the game's own chest model and
  storage (`storage-chests`), recorded as the site's (`SiteBody::crate`).
- **Depositing.** The player puts materials in by F on the crate, which
  opens it like a chest, or by dropping a stack on it. Pieces are built
  from the crate's stock, not the pack.
- **The panel.** The site panel shows the crate's count against what is
  still needed (`{have}/{count}`), met in white and short in red as today.
- **Saved.** The crate's contents are saved as a chest's are.
- **On completion.** Anything left stays in the crate, which becomes a
  normal crate the player can empty or break.
- **Old sites.** A site set out before this has no crate. Its pieces are
  still built from the pack, so a save keeps playing (CLAUDE.md, "Saved
  games survive every change"). A crate is added to it the first time it
  is opened after this lands.
- **The bot and the yard kit.** The bot hauls goods into the crate (an act
  that opens it and moves each stack the site still needs). `--yard-kit
  yard` tops up the pack, and the bot deposits from it.
- **Correction:** the "99" counts on the shipyard panel were the yard kit's
  full stacks, not a display cap.

### The scaffolding mockup (2026-12-03)

The owner: "can you mockup how scaffolding grids work?". M6 version 8's
Scaffolding tab (`docs/mockups/building.html#scaffold`,
`docs/mockups/building/scaffold.js`) shows the two sections above on a small
house site and on the shipyard's basin:

- the zone (footprint and a 2-cell ring) as a faint ground overlay in build
  mode;
- a scaffold block drawn as the placed block's own texture, pale, with
  corner poles and rope lashing painted into the texture; the same block
  outside the zone is ordinary;
- a stair round the house to the eaves, and a stair down the basin's north
  row;
- the supply crate with its stock against what is still needed, Deposit
  from the pack, pieces built from the crate only;
- Hammer the door (or the gate) once every other piece is built, the
  scaffold crumbling into chunks that fade, and the toast "Scaffolding
  cleared, 34 blocks returned".

One difference to settle in the game: the mockup refuses a scaffold block
in any cell the plan owns, built or not (the ghost red, "Plan cell"), where
the section above refuses only a built piece's cell and lets a dig cell
take one. The mockup's rule is the brief's (recommendation taken, ask only
with screenshots); the dig-cell case stays as written above. Screenshots:
`docs/screenshots/scaffolding/`, rendered on the desktop's GPU.

## One rule: F with the tool in hand (owner, 2026-12-04)

The owner: "simplify build system". Approved for build the same day with
one change: "any tool in inventory".

**As approved (supersedes the rule and the `best_striker` row below):**
- F on a site piece works when the piece's tool is anywhere the player
  carries it: the hotbar, the pack or the tool slot. Nothing needs to be
  held.
- The best unbroken one is used: for a built piece, the hammer or mallet in
  `best_striker`'s quality order (so `best_striker` **stays**); for a dig
  piece, the shovel or pickaxe `Tool::for_material` names for its block, at
  the best tier carried (the tool slot's tier, or stone for a tool item in
  the slots), not broken.
- None carried: "Needs a X", one line.
- A dig through F digs at that tool's speed though it is not held
  (`digging::SiteDig` carries the tool and tier into `dig_and_place`), and
  the hand shows that tool while F strikes, through the held-tool display's
  own `in_hand` (`SiteStrike::dig_tool`), then the hand goes back.
- An open dig cell is marked dug on F's first stroke; take-down uses the
  piece's tool as building does; Fill stays apart.
- The bot holds F at its stand, with no tool switching for site work.

**F on any cell digs (owner, 2026-12-04: "if there's blocks to dig out,
pressing F on any cell will dig out stuff").** While a site has dig pieces
left, F aimed at any of its pieces digs: the aimed dig piece, else the
nearest dig piece in reach (`reach_m`) that the stages allow, the higher on
a tie (`nearest_dig`, pinned by `f_picks_the_nearest_dig_block_in_reach`).
`SiteDig` carries that block into `dig_and_place`, so the cracks show on
the block being dug, not on the aimed one. A build piece whose stage is
open is built instead; an aimed dig piece held by a stage, with no dig in
reach, says "Nothing to dig here" (`shipyard.nothing_to_dig`). The prompt
names the dig piece: "Dig {thing}".

**The view turns to the dug block (owner, 2026-12-04: "the camera should
move to the block that is being dug").** While F digs, the look turns to
the block's reference point, 95% of the way in `dig_look_turn_s` (0.15 s,
`building_planner.ron`), and holds on it while F is held; the raw mouse
still applies on top, and on release the look is the player's alone
(`walking::LookTurn`, `turn_look`, pinned by
`the_dig_look_turns_onto_the_block`). This is an exception the owner asked
for to CLAUDE.md's raw, un-eased mouse look: a scripted turn, not easing
of the mouse. The bot holds F in reach and does not wait on its aim.

**The rule.** F on any site piece uses the tool in the hand:
- the hammer builds wood pieces, the mallet stone pieces;
- the shovel digs earth, the pickaxe rock (`Tool::for_material`,
  `vehicle-yards` 10b);
- the wrong tool or none: one short line, "Needs a hammer", "Needs a
  mallet", "Needs a shovel", "Needs a pickaxe";
- no other refusal but the stage order and the goods a piece costs.

**Every special case in `desktop::construction::strike` today, and what
becomes of it:**

| Today | Becomes |
| --- | --- |
| `best_striker`: the best hammer or mallet anywhere on the hotbar, not broken | **Goes.** The held tool only; a broken one is "Needs a hammer" (`survival::striker_broken` still asked of the held one). |
| `site.needs_hammer` / `site.needs_mallet` | **Stays**, as the rule's "Needs a X". |
| `SiteTool` per piece (`costs.tool_of`, hammer by default) | **Stays**: it names which tool a piece takes. |
| Dig pieces: F with the right tool drives the left-click dig (`SiteDig`, 10b) | **Folds in**: the dig piece's tool is `Tool::for_material` of its block. |
| Dig piece over an open cell (air, water, lamp) marked dug on the press (`place_with_hands`) | **Folds in**: an open dig piece needs no tool and is marked on the first stroke with whatever is held. |
| `shipyard.needs_shovel` / `needs_pickaxe` | **Stays**, the same line. |
| `Act::Fill`: furniture set in its slot by hand on the press | **Stays apart**: furniture is carried, not struck; no tool. The one exception. |
| `Act::TakeDown`: marked pieces struck down, goods refunded | **Folds in**: the same tool as builds it; `build.needed_by` (a piece another stands on) **stays**, it is structural, not a refusal of the tool. |
| Held stages (`target.held`, `yard::may_build_in`, `Refused::*`) | **Stays**: the stage order. |
| Stand clear (`site.stand_clear`, `body_in`) | **Gone** (2026-12-04): built, the player pushed out (`PLAYER_PUSHED`). |
| Yard dig refused in `dig_and_place` (`yard_dig_refused`) | **Stays**: the stage order, said on the press. |
| Town land (`digging.town_land`) and under a standing tree (`farm.tree_first`), on dig pieces | **Stays**: they are the dig's rules, a dig piece is a dig. |
| Goods short (`site.needs`), crate then pack | **Stays**: a cost, not a tool refusal. |
| Town-growth node strike (`growth.strike`, paid from the town stash) | **Stays**: who pays, not how F works. |
| Well shaft dug as it is struck (`DigShaft`) | **Stays** as a result of building that piece. |
| Strokes counted to `need`, reset when the aim leaves | **Stays**: the hammer's beat (`building::hammer`). |
| Bot: `BOT_WANT` / `wanted_piece`, `plan_next` targets | **Stays**: targeting, not the rule. Its tool choice becomes "the piece's tool", one call. |

**Tasks when built:** drop `best_striker` from the strike for the held
tool; make the open dig piece a stroke; one `needs_line(tool)` for all four
lines; app tests for each row that changes.


## Aiming at a piece: the view meets what is drawn (owner, 2026-12-04)

The owner, in a shipyard's basin: "raycast is clunky, idk why it doesn't
show build wall when I'm looking right at it from a normal angle". Looking
square at a dock wall's face gave no F prompt; looking down at its foot or
corner gave "F Build dock wall".

**Cause.** `aimed_or_nearest` scored every piece by one point, its
`reference`: the mean of its cells' directions lifted by a fixed amount
(0.5 m for any yard piece). A dock wall is drawn from its layer to the
coping (`basin_layers + coping_layers`, 8 m on the shipped preset), but its
one point sat at its foot. The look had to fall within `1 - cos <= 0.08`
(about 23 degrees) of that foot, and the reach (`reach_m + 1`, 5 m) was
measured to it too, so a look at the face's middle from a few metres out
missed on angle and often on reach. Terrain and other solids played no
part; nothing else stood in front.

**Fix.** One shared ray-against-piece function in `build_mode.rs`:
`aim_span` gives each piece a vertical segment up the middle of what is
drawn and a radius round it (a dock wall or caisson gate from its layer to
the coping, half an edge wide; a rampart, tower or aqueduct over its
column; a yard's own-cell piece about its cell; every other piece its
reference point with no radius, aimed at exactly as before). `aim_at` finds
where the view meets that span and returns the point, its distance and how
far off the look it is (zero on a hit); `span_distance` is the span's
nearest to the eye. With a look, the site target uses `aim_at` for its
score and measures the reach to the point the view meets, and its reach
prefilters use `span_distance`. The bot's no-look nearest piece, the dig
rule ("F on any cell digs") and the view turn keep reading the reference
point and the `Target` this returns, unchanged.

**Test.** `build_mode::tests::a_dock_walls_face_is_aimed_at_square_on`: a
dock wall, an eye in the basin 3 m out, a look at the face's middle; the
old cone to the foot misses, the new aim hits within reach, a look away
does not, and a lantern is still aimed at its reference point.

## Where is the next piece (owner, 2026-12-04)

The owner, at a shipyard that looked finished: F on the pump house said
"Finish the yard first", the panel read "Build the yard 162/167" and
"25 of 553 left", and the compass's tick read "Next piece 0 m". "So I get
this message, but I'm not told where to go to fix it."

**Why the tick read 0 m.** The tick took the aimed piece first, whatever
it was, and only fell back to the nearest buildable one when nothing was
aimed. Standing at the pump house the aim (or the nearest piece in reach)
was most likely a piece the stages held (a stage 3 scaffold bay beside
the player while five stage 2 pieces were still to build elsewhere; read
from the code and the screenshot, not reproduced): the tick sat at
the player's feet on a piece F would refuse. The fallback was also cut at
`ghost_reach_m` (40 m), so a big yard's last pieces past that from the
player's end were never pointed at.

**The rule, one for every site.** `yard::nearest_open(pieces, built,
distance)` in the core picks a site's nearest piece that is not built and
that `yard::may_build_in` allows now (a house's, a wall's or a well's piece
always is; a yard's by its stage order). The compass's tick
(`next_piece_near`) takes it over every site with a piece within
`ghost_reach_m`, however far across that site the piece is. An aimed piece
whose stage is held is no longer the tick; an aimed piece that may be built
still is.

**The refusal counts.** F on a yard's works (the pump house, the gantry,
the yard office, a hangar's bench) before the yard is finished says how
many pieces are left: "5 yard pieces left", "1 hangar piece left"
(`dock.refused.pieces_left`, `hangar.pieces_left`, plural by `{count}`;
`construction::unfinished_note`). With none left to build but the yard
still not working (a piece marked to take down) it says the plain
"Finish the yard first".

**The ghosts to build now stand out.** The ghosts were already two
groups, buildable now (`ghost_opacity`) and waiting (`ghost_waiting_
opacity`). The buildable group now swells slowly, its opacity raised by up
to `ghost_pulse` (0.6) and back over `ghost_pulse_s` (1.6 s), through the
existing ghost material: a tint, never an edge. Both are tunables in
`building_planner.ron`, validated.

Proved by unit tests (`yard::tests`: the nearest piece the stages allow,
built and placeless pieces passed over, the next stage once one is done, a
house's piece always open, the refusal's count). How it reads in the
world is for the desktop's playtest.

## Hammer markers: where to finish (owner, 2026-12-04)

The owner, at the same shipyard after the NEXT PIECE tick went in: "can you
try and use something and see if the markers show up for where to finish
the build? I feel like these should be like hammer icons telling you where
to go to finish".

**What Part 1 found** (stills in `docs/screenshots/shipyard-markers/`,
`before-*.png`, the owner's `yard-cp` save at 162/167, GPU captures): the
compass's tick is there and points one way, but it is one tick on a strip
at the top of the screen; the five pieces left read nowhere in the view.
The ghosts that may be built now do swell, but a ghost 30 m off at night
is a faint cyan tint, and a dig piece has no ghost worth the name (it is a
cell of ground to take out). The player is told how many are left and
roughly which way, never where each one stands.

**The rule: one shared predicate.** `yard::open_pieces(pieces, built,
distance, range_m, cap)` in the core returns a site's pieces that may be
built now, nearest first, at most `cap`, within `range_m`. "May be built
now" is the one rule `nearest_open` already uses (not built, allowed by
`may_build_in` at the site's stage; a house's, wall's or well's piece
always is); `nearest_open` and `open_pieces` share it (`is_open`), so the
compass, the markers and the bot cannot disagree.

**Which site.** The player's site is the one `next_piece_near` already
picks: every site with a piece within `ghost_reach_m`, the one whose open
piece is nearest. Its open pieces get markers; no other site's do.

**What a marker is.** A screen-space HUD icon, a UI node, never a 3D
billboard (owner, through the coordinator: "the markers are on the UI
layer, so they don't scale or do anything funny"):
- the tool the piece wants, from the item icons the hotbar draws (their
  1 px outline is a UI icon's, so it stays): a hammer for a wood piece, the
  mallet for a stone piece (`costs.tool_of`), and for a dig piece the
  shovel or the pickaxe by `Tool::for_material` of the block in the cell;
- a fixed pixel size, a whole multiple of the UI kit's scale like the
  hotbar's icons; it never changes size with distance and has no
  perspective. Only its screen position follows the piece's aim point
  (`reference`, the same point the tick uses);
- no distance fade: shown inside `range_m`, gone past it.

**How many.** At most `cap` (8) markers, the nearest open pieces first,
so a 500-piece house site shows the eight next to the player, not a swarm.

**Off screen.** The nearest open piece, when it is behind the player or
outside the view, gets its icon pinned at the screen's side edge toward it (held in the middle band of the height, 0.3 to 0.7, off the compass and the hotbar) with
the compass's own pointer (`compass-pointer`) beside it turned to point
the way, so the player knows which way to turn. Only the nearest one; the
others show when turned to.

**Never over a panel.** The markers show only while playing on foot with
no panel or menu open: the game's own `Screen::Playing` and the walker's
captured cursor, the state every panel already sets, never a list of
panels. On the plain HUD their root sits at a global z below every HUD
panel (`GlobalZIndex(-1)`), so the site panel, the missions, the hotbar
and the compass draw over them.

**Cost.** A fixed pool of `cap` + 1 nodes spawned once; nothing spawned
or despawned in play. The open pieces are chosen every
`refresh_s` (0.25 s; a dig piece's block is read from the world for its
icon, only for the chosen few), and each frame only the chosen pieces are
projected (`world_to_viewport`) and their nodes moved, written only on a
change.

**Captures.** The markers are HUD like the compass and the site panel,
and show wherever those show, captures included; a demo that wants a
clean frame hides the HUD as it does now.

**Tunables** in `building_planner.ron`, `markers: (range_m, cap,
size_px, edge_px, refresh_s)`, validated.

Proved by unit tests (`yard::tests`: which pieces get a marker, nearest
first, capped, in range, a held stage's pieces left out). How they read in
the world: after stills at the same spots, `after-*.png`.

**The UI's layers (owner, 2026-12-04).** The owner's order, top to bottom:
menu, map, pack, goals and compass (the HUD), then the overlay (the
markers). The game had no shared z-order, only numbers set screen by
screen, so it is now one enum, `ui_kit::UiLayer` (`Overlay` -1, `Hud` 0,
`Pack` 20, `Map` 30, `Menu` 40), and the markers take `Overlay`. The other
screens are not moved to it in this change; where they stand today:
- match the order: the HUD roots (compass, hotbar, site panel) at the
  default 0; the station screens and talk (`menu::layer()` at 10), the
  map (9) and the pause blackout (9) all above the HUD;
- do not match: the map (9) sits *under* the pack (`pack.rs` 10, its
  drag layer 20) and the menus (`timber_layer` 10), where the owner wants
  it over the pack; the missions panel (`missions.rs` 12) and the mission
  tree (11, 12, 30) and the path picker (12, 25) sit above the pack and
  the menus though they are goals (HUD); toasts (6), the equipment panels
  (5, 15), the survival HUD (5, 10) and the husbandry hearts (5) are HUD
  above 0; growth tree 11, chat 8 and survival places 10 are unplaced.
  Moving each onto `UiLayer` is a later change.

**Revised after the first stills (2026-12-04, the coordinator's review:
"the markers don't read").** A bare item icon was lost on dark ground and
the 2x pointer read as a brown chip. Now:
- every marker is the hotbar's own slot well (`slot-idle`, 24 UI px) with
  the 16 px tool icon inside, so it reads on any ground, day or night;
- the off-screen badge is pinned to the left or right edge the player
  should turn toward, never low and central: `edge_px` (32) in from that
  edge, between 0.55 and 0.75 of the screen's height (below the site and
  missions panels, above the hotbar), lower for a piece below and higher
  for one above, with the arrow tilted the same way;
- the arrow is the kit's `compass-pointer` at three times its size, out
  past the badge's outer side. The kit has no other arrow piece; a
  purpose-drawn one is a later art task;
- a bare number on the edge badge counts the marked pieces off screen on
  that side when more than one is (no words, so no locale key).
Stills, all GPU, in `docs/screenshots/shipyard-markers/`: the owner's pose
(`after-night-owner-pose`), and a vantage on the coping 5 m back from the
pieces facing them and facing away, at night and at noon
(`after-night-toward`, `after-night-away`, `after-day-toward`,
`after-day-away`), and with the pack open (`after-panel-open`: hidden).

**Second revision (2026-12-04).** The arrow is now the kit's own `arrow`
piece: a 12 x 12 brass arrow with the stone ink's 1 px outline, drawn by
`tools/art/ui_arrow.py` (written at the kit's 8 render px a native px,
listed in `slices.json`, loaded with the stone pieces), drawn pointing
right and turned the way to go, tilted for a piece below or above.
On-screen badges closer than a badge's width merge into one
(`site_markers::merge`, nearest first: the merged badge keeps the nearest
piece's place and icon) with the count in the slot's corner, as the
hotbar shows a stack. The day stills are at noon of the save's own day
(the scratch save's `world_seconds`), which gives a blue sky; `--time` on a
loaded world did not.
