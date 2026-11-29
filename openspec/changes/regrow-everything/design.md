## Context

Trees are the generator's: `flora::grows_tree` on a cell's roll says which
cells stand one, `tree_kit::pick_word` its species, and the GPU foliage pass
draws it from the tree kit (`planet_trees.rs`). A `tree` record counts the
logs taken; `trees_taken` hides a felled one. Cacti are a tree species of
the desert. Ferns and grass tufts are GPU decoration drawn on grassy tops;
nothing on the CPU holds them. `tree-saplings` added a generic `sapling`
good that resets a felled cell's `tree` record after `grow_days`.

## Decisions

All below are recommendation taken (ask only with screenshots), except the
owner's request itself.

1. **A propagule per plant.** `pbd_core::regrow::PLANTS` is an append-only
   roster: code, good, what it grows (`Grows::Tree(species)`, `Fern`,
   `Grass`), its climates (the crops' `farming::Climate`) and its ground.
   Every `tree_kit::Species` has its row; `Krummholz` maps to the pine
   (it is the pine stunted at the tree line).

   | Plant  | Good            | Climates        | Ground         |
   | ---    | ---             | ---             | ---            |
   | oak    | oak sapling     | temperate       | grass or dirt  |
   | birch  | birch sapling   | temperate, cold | grass or dirt  |
   | kapok  | kapok sapling   | hot             | grass or dirt  |
   | palm   | palm sapling    | hot, temperate  | earth or sand  |
   | acacia | acacia sapling  | hot, temperate  | grass or dirt  |
   | pine   | pine sapling    | cold, temperate | earth or snow  |
   | willow | willow sapling  | temperate       | grass or dirt  |
   | cactus | cactus cutting  | hot             | sand           |
   | fern   | fern frond      | temperate, hot  | grass or dirt  |
   | grass  | grass seed      | all three       | bare dirt/soil |

2. **A planted plant is its own record, never the generator's.** `plant`
   (schema 1) by cell key: `{plant, layer, planted_s, logs}`. Planting on a
   felled generated tree's stump writes a `plant` record too and leaves the
   `tree` record felled, so the GPU draw keeps the generated tree hidden and
   the planted species is what stands. Nothing about generation changes.
3. **Growth is derived**, as a crop's is: `Planted::stage` from
   `planted_s`, the clock and `regrow.ron`'s days (tree 3, cactus 2, fern 1,
   grass 0.5 game days; 3 stages). No world process runs and nothing is
   written while it grows; time passes only while the world is played.
4. **The draw** (`regrow_view.rs`) spawns one entity per planted plant near
   the eye, lit as the terrain is (`LitByField`, `LitLikeTerrain`) and
   faded in and out (`Faded`) like the crops. A tree is the species' own
   tree-kit model (variant 0), the same model and the same 32 px tiles the
   GPU draw uses, turned into a Bevy mesh once at start: its bark tile, and
   its leaf tile cut by the shader's `leaf_mask` (ported as
   `tree_kit::leaf_mask`), sampled nearest. The kit is the trees' bake
   (CLAUDE.md: trees are baked per species and code scatters them); this
   reuses it rather than building a mesh. A young plant is the grown model
   scaled by its stage (`Planted::scale`: 0.15 at planting to 1 grown), a
   scale the rules allow. Ferns and grass are clumps of crossed cards of
   baked pixel sprites (`tools/art/regrow_icons.py`), the crops' way.
5. **Drops.** The log that fells a tree, generated or planted, gives that
   tree's species' propagule at `saplings.ron`'s existing roll
   (`regrow::felled_drop`), in the same saved line as the log. Digging a
   grassy cell that turns up no crop seed may give grass seed (one cell in
   `grass_seed_one_in`, 3) or, where the biome grows ferns
   (`flora::BIOME_FLORA[..].fern > 0`) and the climate suits one, a fern
   frond (one in `frond_one_in`, 5), by a hash of the cell key.
6. **Grass regrows as cover, not as a block** (the owner asked for "some
   way"; this is the simplest that fits). Grass seed is sown on bare dirt
   or soil; grown, it stands a cover of grass-tuft cards on that cell. The
   cell's material stays dirt: changing it would be a world edit, and a
   world process may not change a cell the player has dug
   (`world-persistence` decision 6), which is every bare cell the player
   made. Recommendation taken (ask only with screenshots).
7. **Planting** is the server's rule (`regrow::accept::plant`, called by
   `Server::plant_propagule`, reached by `WorldSave::decide_plant_propagule`):
   the held slot holds a propagule; nothing grows or stands there (a crop,
   an old sapling, a standing planted plant, or a generated tree the app
   reports standing); the ground suits; air is over it; the climate is one
   of the plant's. Refusals map to the protocol's `Growing`, `NotTilled` and
   `Climate`; the app asks the same rule first for its plain note: "Needs
   sand", "Needs grass or dirt", "Sow it on bare dirt", "Too cold here",
   "Too hot here", "Needs a hot climate".
8. **A grown planted tree is felled as a generated one is**: the axe ray
   finds it, each stroke's log is counted on its `plant` record, the last
   drops its sapling; once spent it is no longer drawn and the cell is free
   to plant again.
9. **The old `sapling`** (`tree-saplings`) keeps its own rule: it regrows a
   felled cell's own tree. New fellings give species saplings, so no new
   generic saplings appear, and old ones in a pack still plant.
10. **The guide** lists the regrow plants after the crops in its Plants tab,
    each with its icon, where it grows on the planet (its climates and its
    ground, the same rule planting checks), its ground, its growing time and
    where its propagule comes from.

## Saves

A new record kind, `plant`; `logs` has a serde default. The goods are
appended rows, saved by code. No generator version moves; old saves are
untouched and the old `sapling` record keeps its meaning.

## Risks and limits

- Multiplayer: a joined client has no request for planting yet (as for
  saplings); it is refused with a note.
- The walker does not collide with a planted tree's trunk (the generated
  trees' collision is the GPU set's rule); recorded for the playtest.
- A planted tree is drawn at full detail at every distance inside the
  crops' draw range; it has no impostor. A forest of hundreds planted near
  one spot would cost frame time; not measured (no performance run in this
  change).
- Digging away the ground under a planted plant hides it (the draw needs
  its ground block solid with air over it); its record stays.
