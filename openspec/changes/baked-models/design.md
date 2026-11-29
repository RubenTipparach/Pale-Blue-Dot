## 1. The rule

CLAUDE.md, "Models are baked, not built in code" (owner, 2026-11-28, with
035624c1 and 2681ca4d). In code stay: terrain, houses and the building
planner's pieces, water, sky/clouds/atmosphere/rain/snow, roads and paths,
anything spanning two points (fishing line, ropes, power lines, rails, track),
anything built from cells, and build previews (planner ghosts, survey lines,
the crack overlay). Everything else is a baked file. Trees, grass tufts, crops
and plants are baked per species and stage and only scattered by code;
particles are a baked sprite or mesh that code moves; a baked model that
flexes (the rod) bends on the GPU, never by rewriting vertices.

## 2. Inventory (2026-11-28, `claude/phase-2-1` at 2681ca4d)

Every run-time mesh site in `crates/pbd-app/src` and `crates/pbd-core/src`,
test code left out, found by searching for `Mesh::new`, `insert_attribute`,
`meshes.add` (Bevy primitives included), `meshes.get_mut` and the core's
geometry builders. Paths are under `crates/`; line numbers at 2681ca4d.
"Rebuilt" says whether the mesh asset is rewritten per frame, on a change,
or made once. Rows marked (?) are to be confirmed when their kind is
converted.

### Bake + GPU motion (rewritten as it moves, or flexes)

| Site | What | Rebuilt | Varies / animates | Plan |
|---|---|---|---|---|
| pbd-app/src/fish.rs:2412,2434,2449 (`schools`), 1013 (`life_script`), 1169 (`lineup` debug), 2059-2092 (prewarm) | fish schools, every fish in one mesh | per frame | swimming, fade, heading, species tint | one baked body per species; instanced transforms and the existing body-wave vertex stage |
| pbd-app/src/held.rs:1087-1100 (`bend_rod`) | the fishing rod | on every bend change | bend | baked rod; bend in the vertex shader from one value, or a joint chain (CLAUDE.md) |
| pbd-app/src/held.rs:1347 `hand_mesh`, 1581, 1859 (`shade_hands`) | first-person hands and sleeve | rewritten as the hand turns or the light changes | look tint, light | baked hand per look; light in the material, not vertex rewrites |
| pbd-app/src/held/light.rs:486 `flame_mesh`, 1227 (`hold_lights`) | held torch flame | per frame | flicker | baked flame, flicker by transform or shader time |
| pbd-app/src/held/placed.rs:124,144,273,345 | placed torch flame | per frame | faces the eye, flicker | baked flame card, billboard and flicker in the shader |
| pbd-app/src/wildfire/fx.rs:103,121,181,208,399,409,702 | wildfire flames, sparks, smoke puffs (`draw_flames`), prewarm quad | per frame | flicker, drift | baked particle sprites/meshes moved by code (instanced) |
| pbd-app/src/tree_fx.rs:522,564,639 | falling leaves and chips | per frame | fall | baked leaf/chip card, instanced |
| pbd-app/src/fish/places.rs:2432,2436 (`tiles`/`write_mesh`), 2781-2800 | sea-place life and vent smoke (?) | per frame | motion, smoke | baked bodies and puffs moved by transform |
| pbd-app/src/fish/places.rs:2082 (`swaying_mesh`), 2735,2743 | kelp and swaying sea pieces | once (`sway_vertex.wgsl` already sways on the GPU) | sway | bake the meshes; GPU sway stays |
| pbd-app/src/vehicles/carts.rs:1202-1215 | hand cart and horse cart parts | per frame | wheel turn, tilt | baked body and wheel, moved by joints/transforms |
| pbd-app/src/vehicles/carts.rs:1257-1267 | the horse or plodder in the shafts (`rig::Builder`) | per frame | gait | the herd's baked variants (section 5), posed by joints |
| pbd-app/src/vehicles/carts/riding.rs:297-310 | the ridden animal | per frame | form, coat, gait | the herd's baked variants, posed by joints |
| pbd-app/src/husbandry.rs:2264, husbandry/rig.rs:319 (`skin`) | herd and wild land animals | once a layout; joints pose it | species, genome coat/pattern/size, young stage, lying | **baked in this change** (section 5) |
| pbd-app/src/weapon_models.rs:140,168; held/weapon.rs:227,254,290 | weapons, bow string, weapon hand | once; the string is a scaled unit mesh | string draw | bake; the string stays a scaled baked unit |

### Bake (made once in code today)

| Site | What | Rebuilt | Varies | Plan |
|---|---|---|---|---|
| pbd-app/src/held.rs:461 `meshes`, 1310 `bevy_mesh`, 1454, 1483 | held tools (hexel meshes), dirt clump | once | none | bake each tool |
| pbd-app/src/held.rs:1221 (`tint_held`) | held tool head | on a tier change | tier tint | baked head; tier as a material tint |
| pbd-app/src/held/light.rs:399,411-580,869,895,938 | torch haft and head, lantern iron and panes, mushroom stalk and cap, their hands | once | none | bake |
| pbd-app/src/held/placed.rs:65,109,110 | placed torch haft and head | once | none | bake |
| pbd-app/src/vehicles/oar_hand.rs:103 | rower's hands on the oars | once | none | bake |
| pbd-app/src/desktop/farm.rs:1249 `clumps_mesh`, 1276, 1312-1321 | crop clumps, wild plants, hearth flame cards | once (stages are materials) | growth stage | bake per crop and stage |
| pbd-app/src/desktop/farm.rs:1315 | chimney | once | none | bake |
| pbd-app/src/desktop/farm.rs:1194 `model_parts`, 1202 `polys_mesh`, 1334-1362; pbd-core/src/furniture/model.rs:414 `polys`, 808 `carpenter_top`, 869 `drafting_top`, 943 `placed`, 974 `station_chest`, 990 `workbench` | furniture and stations | once | none | bake each piece |
| pbd-core/src/settlement/pieces/dressing.rs:674 `laid_paddle` | a laid paddle (dressing) | once | size | bake, size as scale |
| pbd-app/src/husbandry.rs:606,621 | pen post prewarm | once | none | bake (or the fence's own piece) |
| pbd-app/src/logs.rs:370,425,459,460 | felled log, bark and cut ends | once | none | bake |
| pbd-app/src/drops.rs:317,368,425; desktop/drops_view.rs:92,134; desktop/survival_play.rs:850 | dropped items (icon prism, flat card, weapon part), dropped bag | once an item | item | bake the prism and card; the icon stays the item's texture |
| pbd-app/src/desktop/survival_places.rs:621,652,695 | bedroll | once | none | bake |
| pbd-app/src/roads/paving.rs:792 | survey stakes and pegs | once | which shape | bake each shape |
| pbd-app/src/fish.rs:2119,2124,2152,2157 | float, bobber, hook, sinker | once; moved by transform | none | bake (tackle) |
| pbd-app/src/fish/places.rs:2031-2050, 2253 `mesh_of`, 2725, 2945 (`ornaments`) | glow prewarm, vent glow, standing sea ornaments | once a tile | none | bake |
| pbd-app/src/townsfolk.rs:678-680, 899-906, 1007, 1254, 1406 (`spawn_figure`) | townsfolk body parts, eyes, lashes, mouth cells | once a figure (?) | look per person; expression swaps meshes | bake the kit per part; looks as tints; mouth and eyes as texture cells |
| pbd-app/src/townsfolk.rs:730-830 (`card_mesh`, `cell_mesh`) | townsfolk face cards (far LOD) | once a person | expression | bake the card; expression as texture cells |
| pbd-app/src/wildfire/fx.rs:518 `tree_mesh`, 649, 654 | charred snags (bark and crown) | on a snag change | tree | bake per tree species |
| pbd-app/src/critters.rs:289,295,296 | critter props: stick, urchin, stone | once | none | bake |
| pbd-app/src/planet_trees.rs, clutter*.rs | trees, grass tufts | GPU instanced (?) | species, stage | audit: baked per species and stage, scattered by code (CLAUDE.md) |

### Already baked

| Site | What | Plan |
|---|---|---|
| pbd-app/src/critters.rs:212,271 | beaver, river otter, sea otter (`.bin`, skinned) | move to `.glb` when convenient |
| pbd-app/src/vehicles/model.rs:137,242 | the loon craft (Blender `.glb`, split at load) | none |

### Stays code (CLAUDE.md exceptions)

| Site | What | Rebuilt | Why |
|---|---|---|---|
| pbd-app/src/builds.rs:433,473,628 | player-built houses and their door leaves | once; doors on swing | house |
| pbd-app/src/towns.rs:1400-1507,1694,1794; pbd-core/src/building/door.rs:229; pbd-core/src/settlement/pieces.rs:373 | town buildings, door leaves, building pieces | once a town; doors on change | house |
| pbd-app/src/field_light.rs:1464,1545,1727 | town meshes' baked light (vertex colours) | on a re-bake | house lighting data |
| pbd-app/src/roads.rs:523-615; roads/models.rs:193 | road chunks and road shapes | per chunk | road |
| pbd-app/src/roads/planner.rs:669-921 | road planner ghosts, ghost cards, lantern ghost | on a plan change | build preview |
| pbd-app/src/desktop/build_mode.rs:1076-1166; desktop/construction.rs:443-539 | build-mode and construction ghosts | on change | build preview, house |
| pbd-app/src/desktop/cracks.rs:64-150 | dig crack overlay | on change | crack overlay |
| pbd-app/src/water_flow.rs:360,377,1784; desktop/survival_places.rs:563 | poured and flowing water, still-water pool | on a tick change | water |
| pbd-app/src/weather.rs:512,523,934 | rain and snow shower streaks | per frame | rain/snow |
| pbd-app/src/sky.rs:519-536; desktop/scene.rs:95,149,157 | atmosphere, moon, stars | once | sky |
| pbd-app/src/fish.rs:2162,2167,2916 | fishing line | per frame | spans two points |
| pbd-app/src/husbandry.rs:2385,2391 | pen fences | on a piece change | spans posts (the post itself is baked) |
| pbd-app/src/fish/places.rs:2709,2717 | reef rock and ice floes of a sea tile | once a tile | terrain-like (?) |
| pbd-app/src/vehicles/draw.rs:19-576 | rafts' and boats' hulls lofted from their craft data, paddle blade sized by area, tube, raft logs, crew capsule, anchor rode, lantern | once a craft; parts by transform | player craft and the rode (two points); the oar, anchor and lantern meshes are baked when carts are (?) |

## 3. The bake pipeline

- `crates/pbd-app/src/models.rs`: a small glTF 2.0 binary writer (positions,
  normals, linear vertex colours, UVs, JOINTS_0 and WEIGHTS_0, indices; one
  mesh per variant; a skin per mesh whose joints are nodes at the rest pose
  with identity inverse binds, so the file opens posed in Blender) and a
  reader over the `gltf` crate that returns Bevy meshes.
- Each kind has a `bake()` beside its builder that returns the file's bytes
  and a sidecar `.ron` (the variants and what the game needs to pick one).
- `examples/bake_models.rs` writes every kind's files.
- The builders stay in the crate as the bake's source and the tests'
  reference; the game's systems never call them for a baked kind.
- Tests: the committed bytes equal `bake()` now (a stale bake fails), and
  each baked mesh equals the builder's within 1e-4.

## 4. Migration order

1. Herd animals (this change).
2. Fish schools (a per-frame rewrite; frame time).
3. The rod's GPU bend, the held tools and the flames (held, wildfire).
4. Carts and harness, the boats' oars.
5. Kelp and swaying plants (sway into the shader), falling leaves.
6. Townsfolk kit; crops by stage; weapons, logs, bedroll, drops, stakes.
7. Audit trees and tufts (row 23); critters' `.bin` to `.glb`.

## 5. The herd

- `rig::place` stays the pose: one placed box (a joint) per hide box.
- A variant is one layout of boxes: the sequence of (hide row, tile cell,
  tint, tile cuts). The bake runs every species in the home roster by sex,
  coat, morph, pattern, stance (standing, lying) and every genome size step,
  keeps each distinct layout once, and writes its skinned mesh (`rig::skin`,
  unchanged) to `assets/models/herd/herd.glb`, with the layouts in
  `herd.ron`.
- The game loads every variant once at startup into shared mesh handles. An
  animal picks the variant whose layout equals its boxes; its joints are
  `rig::joint(placed, baked, basis)` as today, so a box's stretch is its
  joint's scale.
- Where no variant has the same tile cuts (a neck stretched in a graze past a
  tile boundary), the variant with the same rows, cells and tints is used
  and the box is stretched by its joint: the one visible difference from
  today, a hide tile stretched by under one tile instead of a new tile cut.
  Standing animals of every genome match exactly.
- Young stages are the root's scale, as today. The coat is the variant's
  vertex tint.

## 7. The water life's bodies and the schools

Step one (built): every body `fish/bodies.rs` builds (each M9 fish's four
variants and every other model in `MODELS`) is baked by the same bake step
into `assets/models/fish/bodies.glb`, one mesh a body: the rigid base first,
then each moving part, every part's vertices weighted to its own joint at
its pivot (so the file opens assembled in Blender). The numbers the game
needs besides the geometry (kind, sway, length, nose, spine, span, wave row,
each part's name, pivot, yaw and vertex count) are in `bodies.ron`. The game
loads its bodies from the file; the builders run only in the bake and its
test. The look is unchanged: the loaded bodies equal the builders' within
1e-4 (positions; colours and UVs exactly).

Step two (built): a school's creatures are entities drawn from the baked
bodies; no school mesh is laid or modified per frame.

- Each body's meshes are added once at startup (`fish::draw::LifeBodies`,
  from `bodies::baked_meshes`): the base, in its own model space, with what
  is fixed of its body wave per vertex (`u`, `d`, the axes a body length
  (`Z * spine`, `Y * spine`), its table row, and `swim_wave.y` one where
  it waves), and each moving part. Same attributes as before, so the same
  prewarmed pipeline (no `LATE_PIPELINE`).
- A school's root keeps its `Faded` and `LitByField`; each creature is a
  child entity sharing its body's mesh, placed by `bodies::placed` (its
  origin, forward, up, scale and a dabbler's upending, exactly what
  `emit_with` did to each point); each moving part is a child of its
  creature placed by `bodies::parts_placed` (pivot, turn, stretch).
- What is per creature goes in its field row, the row its `MeshTag` already
  names (`field_light::FieldRow` grows two vec4s, `swim` and `tint`, from a
  `field_light::Swimmer` component the school sets each frame).
  `swim_vertex.wgsl` reads the row by `get_tag`: `swim_params` takes the
  row's phase, amplitude and bend for a vertex that waves, `swim_tint`
  multiplies the colour. A mesh laid with its wave in its vertices (the
  capture instruments' `life_script` and `lineup`) carries no row wave
  (`w` zero) and is bent as before.
- A part reads no field of its own: `field_light::FieldFrom` copies its
  creature's lighting and fade into its row.
- A school whose creatures change (one caught, one gone under for good) has
  its creatures spawned again from the same meshes.
- The old `build` (one mesh a school) is kept under `#[cfg(test)]` as the
  reference the test compares against.

What could change in the picture:
- each creature is lit from the field at its own bounds instead of the
  school's (the field is smooth over a school, so the same within its
  interpolation; parts take their creature's);
- normals of sliver triangles (almost no area) are computed in model space,
  not a kilometre from the origin: rounding only;
- Bevy culls each creature by its own bounds; a tail bent past its body's
  box at the screen's edge could be culled a frame early.
Cost: one field row per creature and part (rows rewritten per frame) and the
field read at each creature's eight corners when it moves, instead of one per
school; the desktop A/B measures it against the old per-frame mesh.

## 8. Cart and ridden animals

The animal in a cart's shafts (`vehicles/carts.rs` `draw`) and the ridden
animal (`vehicles/carts/riding.rs` `draw`) were laid into a mesh every frame
by `carts::model::puller`. They are now drawn by `husbandry::draw_puller`
from the herd's baked variants, posed by joints, in the cart's model space
(-Z forward, the basis `[-Z, Y, X]`). The bake adds the ridden stance (the
blanket where a rider sits, `rig::Pose::saddled`) to its stances.

Differences: an animal whose species record is missing (no roster entry for
its record) was drawn as a default horse and is now not drawn; the
standing-tile rule of section 5 applies to a grazing neck as for the herd.

## 6. Out of scope

Everything that stays in code (section 1); the look of any model (this change
moves where a mesh is made, not how it looks); critters and the loon (already
baked).
