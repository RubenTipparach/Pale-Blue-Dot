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
- [x] 4.2 The frame crisp: the shared nine-slice re-slice on a rescale and
      main's `ui-cleanup` panel rules (merged 2026-12-05).

## 5. Preview
- [x] 5.1 `ships::design_meshes` shared by a ship afloat and the preview.
- [x] 5.2 CPU preview, drawn on change only, turned by dragging; test
      `ship_preview::tests::a_mesh_draws_and_nothing_draws_nothing`.

## 6. Proof
- [x] 6.1 The after still on the RTX 3070:
      `docs/screenshots/debug-mode/ship-builder-after.png`
      (`--capture <abs path> --walk --menu ship-builder --frames 240`). No
      before still: the old build had no way to open the builder without a
      finished yard; the owner's own screenshot stands for it.

## 7. Design drop-down
- [x] 7.1 `ui_kit::DropList` (open, highlight, pick); test
      `ui_kit::tests::a_drop_list_opens_steps_and_picks`.
- [x] 7.2 The builder's Back and Next replaced by the drop-down: the
      button, the list over the panel, clicks, Esc, Up, Down, Enter.
- [x] 7.3 The still with the list open (`--menu ship-builder-list`):
      `docs/screenshots/debug-mode/ship-builder-drop-down.png`, RTX 3070.

## 8. The ship builder's still (design 8)

- [x] 8.1 `--menu ship-builder`, `ship-builder-list`, `crane` and `pump`
      captures are taken on foot (`menu::menu_needs_walker`). Verify:
      `a_ship_builder_capture_is_taken_on_foot`; the stills
      `docs/screenshots/shipyard-day/09-ship-builder.png` and
      `09-ship-builder-list.png` retaken full, RTX 3070.
