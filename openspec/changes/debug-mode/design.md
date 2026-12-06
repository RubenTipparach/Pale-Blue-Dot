# Design

## 1. Detecting the fast profile

`[profile.fast]` inherits `release`: it has no `debug_assertions`, and
Cargo's `PROFILE` variable says `release` for it. A cargo feature cannot be
switched on by a profile. What does differ is the output directory:
`target/fast/...`. `build.rs` sets the `pbd_fast` cfg when a component of
`OUT_DIR` is `fast`, and declares it with `rustc-check-cfg`. This is the one
reliable signal and costs nothing at run time.

`debug_mode::COMPILED = cfg!(pbd_fast)`; `debug_mode::init(args)` runs once
in `main` and applies `--debug` / `--no-debug` (the last one wins). A
release build is never in debug mode unless `--debug` is passed. Tests never
call `init`, so they are not in debug mode even in a fast build, and the rules
are tested through explicit `_as(.., free)` forms rather than the global.

## 2. Free building, in the one place costs are paid

Every build cost goes through three functions in `construction.rs`
(`take_goods`, `take_from_hold`, `give_goods`) or `ships::lay_down`. In
debug mode:

- `take_goods` and `take_from_hold` return the pack or crate unchanged and
  never report a shortfall;
- `give_goods` (a scaffold taken down) gives nothing back, since nothing
  was taken, so debug mode never makes stock;
- `lay_down` answers every "have" with plenty and takes no block.

What is written to the save is the pack and crate as they were, so a save
made in debug mode holds no stock the player did not have. The builder's
palette shows `debug_mode::STOCK` (99) for each block through
`debug_mode::shown`, which is the same flag the rule reads.

## 3. The hex grid

The ship's cells are axial hexes; the grid shows them pointy-top, rows
across, odd rows half a well along, as `cell_at` already mapped them (row 2
is axial row 0). This matches `hex_ship::deck::outline`, whose corners are
at 30 degrees plus multiples of 60 (pointy along the rows).

The wells are a new kit piece, 24 x 28 native px, drawn flat in the stone
slot's tones with the kit's ink 1 px outline by `tools/art/ui_hex_slot.py`:
`slot-hex-idle`, `slot-hex-hover`, `slot-hex-filled`. The slanted rows'
half widths are `round(12 (d + 0.5) / 7)`, so neighbours add to 12 and the
wells tessellate at 24 across and 21 down.

The grid is one node holding absolutely placed wells; its
`RelativeCursorPosition` is turned to fractional axial coordinates
(x = 24 (q + r/2), y = 21 r) and cube-rounded (`ship_builder::hex_at`), so a
click in a well's pointed tip goes to that hex, never to the square
round its neighbour.

## 4. The panel's fit

Every well and slot is drawn at its native size (24 px; the old 26 px
stretched it), at the kit's whole-number UI scale. The frame has no fixed
width and fits its content: the two navigation rows side by side, the grid
with the palette under it in rows of twelve, the preview to the right, the
checks and Lay below. The frame itself is the shared nine-slice, whose
crisp edges are the UI cleanup's.

## 5. The preview

The design is meshed by `ships::design_meshes`, the function a ship afloat
is drawn with (no second mesher), and rasterised on the CPU into a 112 px
image shown at its own size beside the grid (`desktop/ship_preview.rs`).

Not a second `Camera3d`: some 120 queries in 70 files read every `Camera3d`
(the render scale retargets them, the sky, water, cloud and light passes
attach to them), and a builder preview must take none of that. A small
z-buffered orthographic rasteriser with nearest texels is a few hundred
triangles at 112 x 112, run only when the design, the turn or a texture it
waited on changes, and only while the builder is open.

Lit by a fixed studio light (a key from the upper left over an ambient
floor, on the mesh's own normals), not the field: the preview is UI, not a
place in the world; there is no ground or cell light to take, and an
inventory icon likewise keeps its own look. The textures are the ships' own
settlement textures.

The viewer turns it by dragging across it; it never turns on its own.

## 6. A still

`--menu ship-builder` opens the builder with no yard and the first preset in
hand, for a capture; Lay finds no yard there and does nothing. It needs
`--walk`: a still with no walking leaves the ships out, and the builder's
systems wait for `Ships`.

## 7. The design drop-down

The owner, 2026-12-05: "make a drop down for presets". The design was
picked with Back and Next round its name; that walks every design in turn
to reach one. It becomes a drop-down, and Back and Next go.

- **The button** is a stone plaque with the design's name and the kit's
  arrow (`tools/art/ui_arrow.py`, drawn pointing right) turned to point
  down. Nothing new is drawn.
- **The list** is every design the buttons cycled through, in the same
  order: Empty design, then each preset. There are no saved designs yet;
  when there are, they join the end of this list. Each entry is a plaque;
  the current design's is held down (latched), and the keyboard's
  highlight is the plaque's focus piece.
- **Picking** an entry takes that design (as Next landing on it did: the
  draft replaced, the layer set to its lowest) and shuts the list. Esc, a
  click anywhere off the list or the button again shuts it and changes
  nothing; that click does nothing else (it does not lay a cell).
- **Keys** while it is open: Up and Down move the highlight, Enter picks,
  Esc shuts. They are read in `PreUpdate` before the menu's own Escape, so
  Esc shuts the list and not the builder.
- **Above the panel, inside its layer.** The list hangs from the button,
  placed absolutely, and the top row it is in carries a local `ZIndex`
  over its siblings, so it draws over the grid and the preview but stays
  inside the builder's own stacking (no new `GlobalZIndex`).
- **Long lists scroll**: past six entries the list is a scroll box, kept
  scrolled to the highlight; the wheel moves the highlight.
- **Shared.** No screen had a drop-down (settings, saves and the menu use
  plaques and steppers). The open, highlight and pick rules are
  `ui_kit::DropList`, engine-free and tested, for the next screen that
  needs one; the builder owns its nodes.

## 8. The ship builder's still opened empty (2026-12-05)

Found in `docs/screenshots/shipyard-day/09-ship-builder.png`: the builder
opened with empty wells, no block icons or counts, a black preview and no
design name, and `--menu ship-builder-list` opened no list.

Not a regression from the day's merges. Bisected by capture on one build:
`--capture <png> --walk --menu ship-builder` paints the builder full (the
Rowing Launch, the 99s, the preview), and the same line without `--walk`
paints it empty. A `--capture` without `--walk`, `--fly` or `--tour` is a
bare photo of the planet (`photo` in `desktop.rs`), which leaves out the
walking plugins and with them `ShipsPlugin`; the builder's systems run only
while `Ships` exists, so nothing painted the panel.

The fix is to the capture path only: a `--menu` that names the ship
builder, its list, the crane or the pump house
(`menu::menu_needs_walker`) is taken on foot, never as a bare photo. No
rule changes; a player always has the walker's world.
