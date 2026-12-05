# Design

## 1. Drawn, not solid

`Material::modelled()` (pbd-core): `Chest | Workbench`. It is a draw fact
only. `Column::solid` is unchanged, so collision (the contact tier reads
cells, not drawn runs), the light field, aiming, digging and the save are
untouched.

- `Column::drawn_runs` builds its runs from `solid && !modelled`, so the GPU
  record has no cap or walls for the cell: the run under it ends at its
  floor and draws a cap there, and a neighbour's walls face into it.
- `planet_column::pack_materials` writes the cell's render code as air (0),
  so the shader's neighbour reads (a wall's open stretch, the cap's
  occluders) see it as open, the same as the runs.
- Measured callers of `drawn_runs` outside the draw (the cave-spawn search
  in `desktop.rs`, two tests) only look for air gaps two metres high or
  more; a one-metre modelled cell is never one.

## 2. The models

Both in `pbd_core::furniture::model`, in the furniture's frame (x across, y
up, z to the front, origin on the floor under the middle):

- `station_chest()`: `polys(Kind::Chest)` scaled 1.25 (1.1 m by 0.62 m,
  0.6 m tall), so it reads at the size of a cell's contents.
- `workbench()`: top 1.6 m by 0.7 m, 0.09 m thick, its face 0.88 m up; four
  legs 0.09 m square tapering to 0.07 at the foot; stretchers 0.15 m up on
  all four sides; a boards shelf on them; a vise jaw block at the right end
  of the front with a turned iron screw and a timber handle through it; a
  mallet (turned handle, timber head) and a chisel (iron blade, timber
  handle) on the top.

## 3. Standing it

`farm::show` already spawns a view per placed chest and workbench near the
eye. For a modelled cell it stands the model at the cell's FLOOR (layer
altitude, not the top), turned to face the player who set it down, or the
cell's own north when unknown, with `LitByField` and `LitLikeTerrain`. The
strap, hasp and vise dressing on the old hex goes.

## 4. Known limits

- Standing on a chest: the collision top is still the cell's, 1 m up, so a
  player stood on a 0.6 m chest stands 0.4 m above its lid. Rare; a lower
  collision top would be a change to the contact tier, asked for separately.
- The coarse heightfield tiers far off still draw the cell as a bump of
  wood. A chest is never far enough off to be seen there.

## 5. Checks

- A test: a column with a chest on its top layer has its drawn runs end
  below it and its `solid` still true there.
- Close-up captures of each model in the game, before and after, from 2 m
  and 4 m, at day and at night by a lamp (CLAUDE.md: models are looked at
  close up before they are shown), in `docs/screenshots/station-models/`.

## 6. Walked through by the player (owner, 2026-12-05)

The owner: "chests and workbenches shouldn't have collision", then "for the
player at least". `Material::passes_player()` (pbd-core): `Chest |
Workbench`. `Material::stops_player()` is the one rule the player's body
goes by: not air, water, a light or `passes_player`.

- The walker stands by `Column::player_contact` (through
  `PlanetContact::stand_player`, read only by `walking::footprint_in`): the
  floor and ceiling of the runs that stop the player. A chest or a
  workbench is walked through at the ground's height, not stepped onto.
- Everything else keeps `Column::contact` and `Column::solid`: drops resting
  on it, creatures and the herd (`husbandry`), combat's floors, carts and
  vehicles, fish, river walks, light and water, the aim ray and digging. F
  and the dig still find the cell as before.
- Placing: a chest or a workbench set where the player stands is neither
  refused nor lifts the player (`place-underfoot` applies to blocks that
  stop the player only).
- The server does not simulate bodies; its placement rule is unchanged, so
  single player and multiplayer agree.
- Other stations on the same path stay solid to the player, as nothing the
  owner said covers them: the carpenter's bench, the drafting table, the
  forge, the grinder, the mixer, the tanning rack, the still, the hopper,
  bin, chute, saw bench, feed hopper, fish trap, windmill, water mill,
  power pole, stove, boiler, belts and the aqueduct pieces. A light (the
  campfire, torches, lanterns) was already walked through. Adding one is a
  line in `passes_player`.

## 7. Placing beside a station (the owner's "I can't place workbench")

The owner, 2026-12-05: "bug: I can't place workbench", "clicking enough
times lets me place under my feet", "it's also second workbench".

### Measured

A scripted run (`assets/showcase/bench-place-check.ron`, `--hold
block:workbench`, the Mac, 2026-12-05): the first workbench placed in cell
...174 layer 147 beside the player. Turned 60 degrees and aimed at the grass
beside it, the right button:

| click | what the ray met | place target | result |
| --- | --- | --- | --- |
| 1-3 | the first bench's cell, 1.25 m off | the player's own cell, layer 148 (the head) | refused, silently ("is where the player stands") |
| 4 | the bench's cell | the player's own cell, layer 147 (the feet) | placed under the feet, player lifted |
| 5 | the bench's top | the bench's cell, layer 148 | placed ON the first bench |
| 6-7 | the bench's cell | own cell, layer 149 | refused, silently |

The cause: the station's cell is a whole hex, 2.8 m across and 1 m high, to
the ray, and its model (1.6 m by 0.7 m) stands in the middle of it. The
grass round the bench inside its hex is not reachable: the ray stops on the
invisible top or side of the cell (the F prompt reads OPEN WORKBENCH with
the crosshair on grass), and the place target is the air before that hit,
which from beside the bench is the player's own cell. The head's layer is
refused with no note; the feet's layer is the `place-underfoot` lift. So a
first workbench in the open places, and a second one beside it does not,
except "under my feet" or on top of the first.

### The rule

When the ray's hit is a chest or a workbench, a block in hand is set:
1. the ray is marched again through what the player walks through, to the
   ground it meets past the station; if the cell in front of that ground
   is open, there;
2. else (that cell is the station's) the free cell beside it, open and on
   solid ground, whose centre is nearest the point the ray met the ground
   (`pbd_core::aim::beside`, ties to the lower key). The player's own cell
   is taken only when no other is free: aimed past a bench from beside it,
   the nearest cell to the grass was often the one the player stood in, and
   the bench landed on the player instead of where the crosshair was;
3. else nowhere, with the note "No room here".
Digging and F are unchanged: the hex is still the station's to them.

A block that stops the player and is refused for the player's body now
says so: "You're in the way" (it was silent).

### After

The same run on the fix (`docs/screenshots/station-models/`):
- `second-bench-before-aimed.jpg`: the crosshair on the grass beside the
  first bench, inside its hex (before the fix this click was refused);
- `second-bench-after-placed.jpg`: one click, "PLACE past the Workbench in
  cell ...174: cell ...269", the second bench stands beside the first
  where the crosshair was; nothing refused, nothing stacked, nobody lifted;
- `two-benches-side-by-side.jpg`: the pair from a few steps back.
Clicked again and again (an earlier run of the fix), each click set the
next bench in the next free cell round the first, nearest the aim.

The walker passing through is proven by an app test (a walker driven into
a row of workbenches, then chests, keeps to the ground's height and goes
3 m in; the same row in stone is stepped onto), not by a still: the
scripted walk did not frame it.
