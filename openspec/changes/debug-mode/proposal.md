# Debug mode, and the ship builder's hex grid and preview

## Why

The owner, playtesting the shipyard (2026-12-04): "when game is launched in
fast mode, automatically think of that as debug mode (add flag if you need)
and let me just get resource for building ships, also fix ui scaling here,
and when in fast mode, the resources are infinite so they always are at 99
and never go down, the grid should be a hex grid as well", and "a 3d ship
preview on the side".

The ship builder's grid was square wells in offset rows (the cells it edits
are hexes), its 24 px wells were stretched to 26 px, its palette wrapped
inside a 560 px frame that left empty space, and testing a design meant
gathering every block first.

## What changes

- **Debug mode.** A `fast` build is in debug mode; a release build is not.
  `--debug` and `--no-debug` override either.
- **Free building in debug mode.** Every build cost (a ship's blocks at Lay,
  a site's pieces from the pack or its supply crate, a scaffold) is paid
  without taking anything, and every "have" succeeds. The builder shows 99
  of each block. Nothing fake is written to the save: the pack and crates
  are left as they were.
- **A hex grid.** The builder's grid is pointy-top hex wells (a new kit
  piece, `slot-hex-*`, drawn by `tools/art/ui_hex_slot.py`), laid at the hex
  spacing; the cursor and clicks map through axial hex coordinates.
- **Panel fit.** Wells at their native size, the palette in rows of twelve
  under the grid, the frame sized to its content.
- **A 3D preview** of the design beside the grid, drawn from the ships'
  own mesher, turned by dragging, redrawn only on change.

## Impact

`pbd-app`: `debug_mode.rs` (new), `build.rs`, `construction.rs`
(`take_goods`, `give_goods`, `take_from_hold`), `ships.rs` (`lay_down`,
`design_meshes`), `desktop/ship_builder.rs`, `desktop/ship_preview.rs` (new),
`ui_kit.rs` (three stone pieces listed), `desktop.rs` and `menu.rs`
(`--menu ship-builder`, the flags). Saves are untouched.
