# Tasks

## 1. Debug mode
- [x] 1.1 `build.rs` sets `pbd_fast` for a `target/.../fast/` build.
- [x] 1.2 `debug_mode` with `--debug` / `--no-debug`; test
      `debug_mode::tests::the_build_decides_and_the_flags_override`.

## 2. Free building
- [x] 2.1 `take_goods`, `give_goods`, `take_from_hold` free in debug mode;
      test `construction::tests::debug_mode_pays_every_bill_and_takes_nothing`.
- [x] 2.2 `ships::lay_down` has every block and takes none in debug mode.
- [x] 2.3 The builder's palette shows 99 in debug mode.

## 3. Hex grid
- [x] 3.1 `tools/art/ui_hex_slot.py`: `slot-hex-idle`, `-hover`, `-filled`,
      in `slices.json` and the kit's stone pieces.
- [x] 3.2 Wells at the hex spacing; clicks and hover through `hex_at`; test
      `ship_builder::tests::the_cursor_maps_through_hex_coordinates`.

## 4. Panel fit
- [x] 4.1 Native-size wells, the palette in rows of twelve, the frame fitted.
- [ ] 4.2 The frame crisp: waits on the shared nine-slice fix.

## 5. Preview
- [x] 5.1 `ships::design_meshes` shared by a ship afloat and the preview.
- [x] 5.2 CPU preview, drawn on change only, turned by dragging; test
      `ship_preview::tests::a_mesh_draws_and_nothing_draws_nothing`.

## 6. Proof
- [ ] 6.1 Before and after GPU stills of the builder (`--menu ship-builder`).
