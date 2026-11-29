## Why

The owner, 2026-11-28: "Bake all models that as models. No need to generate
them with code. Add this to Claude md and apply. The only thing generated via
code are terrain meshes and houses". CLAUDE.md, "Models are baked, not built in
code", now says so, with the run-time-shaped exceptions (water, sky, roads,
anything spanning two points, cell-built things, build previews) and the rod's
correction (2681ca4d: the rod is baked and bends on the GPU).

Today most models in the world are assembled from boxes and vertices by the
game at run time, and several (fish schools, the rod, flames, carts) rewrite a
mesh asset as they move. A moving model should be joints or transforms over a
mesh made once, offline.

## What Changes

- A bake step: `cargo run --profile fast -p pbd-app --example bake_models`
  runs today's builder code once per model and variant and writes glTF
  binaries (`.glb`) under `assets/models/<kind>/`, with skin joints where the
  model moves. The picture is the builders' own, not redrawn.
- A test per baked kind that the committed file is what the bake produces
  now (a stale bake fails `cargo test`), and that the file's geometry equals
  the builder's within 1e-4.
- The game loads the baked file and never builds the model's mesh. Motion is
  joints or transforms; variation is a baked variant, a tint or a scale.
- First conversion: the herd animals (`husbandry`). Then fish schools, then
  the rest in the order of design 4.

## Capabilities

### New Capabilities

- `models`: how a model in the world is made (a baked file) and moved.

## Impact

- `crates/pbd-app/src/models.rs` (glb writer and reader), `husbandry/baked.rs`,
  `husbandry.rs` (draw from the baked herd), `examples/bake_models.rs`,
  `assets/models/herd/`.
- Saves: none. A baked model is derived art; nothing a save names changes.
- Frame cost: not measured here (no GPU runs in this session); the desktop
  measures. The herd already built its mesh once per layout, so the saving
  there is the build at spawn and meshes shared between animals; the fish
  schools are where frame time is expected to move.
