# Tasks

The owner, 2026-12-04: "Before we proceed with implementing I'd like to focus
on UI cleanup". Written up, then approved for build (0, below). Each step ends
with its tests, `openspec validate --all`, `cargo fmt --all -- --check` and
clippy in the cloud; screenshots are the desktop session's.

## 0. Before

The owner approved building it, 2026-12-04: "I want you to send it. Then
show me only new stuff. No comparison needed". Approved means build
(CLAUDE.md). Every "before" shot below is dropped; the desktop owes the after
shots only (0.3), and a choice that was to go to the survey with before and
after screenshots goes with the after shots alone.

- [x] 0.1 An app test that spawns the ship builder and the hangar on
      `ui_kit::install_bare`, to settle whether `kit.nine(Set::Stone, "slot")`
      (`ship_builder.rs:159`, `:198`, `hangar_screen.rs:130`) panics on boot
      (design 3.1). If it does, fix it on its own, ahead of the cleanup.
      Done: `UiKit::image` panics on a name the kit lacks and `slices.json`
      has no `slot`, so the three calls now name `slot-idle`. The guard is a
      test over every literal piece name in the code instead of one screen,
      `ui_kit::tests::every_piece_the_code_names_is_in_the_kit` (fails on the
      old `"slot"`, passes now).
- [x] 0.2 ~~A before-screenshot of every screen.~~ Dropped by the owner,
      2026-12-04: "I want you to send it. Then show me only new stuff. No
      comparison needed". No before set, no side-by-side.
- [ ] 0.3 For the desktop session's screenshots (after only), at 1920 x 1080
      (UI scale 2), by day, on the `fast` build, into
      `docs/screenshots/ui-cleanup/`: one shot of each changed screen, named
      as the screen (`pack.png`, `workbench.png`, `forge.png`,
      `hud-goals.png` and the rest listed in the final group's report), plus
      4x nearest crops of a few joins: `x-closeup-4x.png` (the pack's close),
      `seams-lintel-4x.png`, `seams-oak-plaque-4x.png`,
      `seams-workbench-rim-4x.png`. These go on the survey with the after
      shots only, where a choice is the owner's.

## 1. The X (owner's note 1)

- [x] 1.1 A 16 x 16 square close piece in stone and oak, five states, with
      `icon-close` inlaid, rendered by `tools/art/ui_panels_blend.py` with its
      `slices.json` rows (needs Blender; the desktop or a session with bpy).
      Done without Blender: `tools/art/ui_kit_finish.py` cuts the square from
      each plaque render by a block map (its bevel, an 11 x 11 plain face, its
      lower bevel; the background ring left transparent) and inlays the
      rendered `icon-close` (sunk a pixel when pressed, half strength when
      disabled), into `assets/ui/{stone,oak}/close-{idle,hover,pressed,disabled}.png`
      with their `slices.json` rows. Four states: the close is never a menu's
      default choice, so it has no focus piece. A Blender render of a square
      plaque of its own is optional later; run the script after any render.
- [x] 1.2 `ui_kit::close_button`, placed by the panel builder in the corner
      inside the frame (design 1.1); `menu::close_x` and `one_close_x` go.
      Done: `ui_kit::close_button` (a `Plaque` with `close: true`, drawn whole
      at 16 x 16, its states swapped by `paint_plaques`, tooltip "Close") and
      `ui_kit::close_corner` (absolute at the frame's inset, top and right).
      `menu::lintel` puts it on the frame (the lintel's parent must be the
      frame); the pack and its craft panel, whose titles stand in a column,
      take `menu::title_board` and `menu::close_x` on the frame. The title
      board's row now reserves the X's height, so the first line starts clear
      of it. `one_close_x` stays until the panel builder (4.1) holds the X once
      per screen; it still shows only the rightmost.
- [x] 1.3 The mission tree's side card, the planner and the growth tree take
      it; `planner.close` and `town_growth.card.close` go from the locale.
      Done: the side card's X is the square close (in its header row); the
      planner's "Close" plaque and `PlanButton::Close` go (its lintel's X and
      Esc remain); the growth tree's corner X shuts the tree
      (`GrowthButton::Close`) and both card CLOSE plaques go.
      `planner.close`, `town_growth.card.close` and `mission_tree.close` are
      out of the locale; `menu.close` reads "Close" for the tooltip.
- [ ] 1.4 Tests: one `CloseX` per open screen inside its panel; pressing it
      does `Screen::back`. Partly done:
      `pack::tests::the_pack_is_framed_in_its_own_rock` checks five closes
      (stats, pack, craft, hold, chest), each the square piece, a child of its
      frame, at the inset; `ui_kit::tests::the_close_and_the_key_are_pieces_of_their_own_size`
      checks its states. The press still goes through `MenuAction::Back`
      unchanged; a per-screen walk waits for the panel builder (4.1).
- [ ] 1.5 For the desktop session's screenshots, then the survey: the pack,
      the workbench and the pause menu with the new X.

## 2. The seams (owner's note 2)

- [x] 2.1 `ui_kit::bake` clears the outermost native pixel of every sliced
      piece; a test fails on any opaque outer pixel (design 5.1). Done:
      `bake(.., trim)`, set for every piece with a slice;
      `no_sliced_piece_keeps_the_renders_background_ring` at scales 1 to 4
      (and that the lintel's ring was opaque before).
- [ ] 2.2 `ui_panels_blend.py` renders with a transparent film; re-run for
      every sliced piece (needs Blender). Optional later: the bake's trim
      covers it, so the game needs no re-render.
- [x] 2.3 Sliced nodes get `min_width`/`min_height` of their piece; key caps
      take a piece of their own size; a test walks each screen (design 5.2).
      Done kit-wide rather than per screen: `ui_kit::hold_slice_minimums`
      raises the min size of every node drawing a sliced kit piece to the
      piece's (`no_slice_is_drawn_smaller_than_its_piece`). The key cap is the
      new 16 x 16 `key` piece (`ui_kit::key_cap`, `key_cap_in` for oak), the
      Input page's caps and rebind caps included; `menu::key_cap` is gone.
      Whole native positions are not yet tested.
- [x] 2.4 `sides: "tile"` in `slices.json` read by `slicer_at` for pieces
      whose side strip carries detail. Done: `ui_kit_finish.py` marks the
      pieces whose `plain_sides_changed_px` is 10 or more (frame, lintel,
      map-frame, bar, button-hover, oak button-hover and button-disabled);
      `UiKit::slicer` tiles their sides at one texel a screen pixel, and
      `paint_plaques` swaps the mode with the piece
      (`detailed_sides_tile_and_plain_sides_stretch`).
- [x] 2.5 Station benches, the hold and the furniture container on the stone
      frame, or on rocks baked at their sizes; a test (design 5.3). Done: the
      benches, the forge, the hold and the container are the stone frame at
      the pack rock's width, grown to fit; the pack test fails on any
      `rock/pack` drawn. Only the loading slab still draws a rock, at its
      own size.
- [ ] 2.6 For the desktop session's screenshots, then the survey: the 4x
      crops of 0.3 (after only); per detailed piece, the tiled sides as built.

- [x] 2.7 The cross-marks at the corners (design 10): the frame's quoin
      joints and the corner-to-side steps healed in the committed pieces by
      `ui_kit_finish.py`, every changed texel inside a mark's strip; the
      source fixed in `ui_panels_blend.py` for the next render. Done
      (design 10.3); the joints checked at three sizes by
      `ui_slice_check.py`. The craft foot counts the title row
      (`menu::TITLE_ROW`).
- [x] 2.8 The M29 mockup's "Screens" tab: the game's screens from the healed
      pieces at UI scale 2. Done (version 2, to publish).
- [ ] 2.9 For the desktop session's screenshots: the four corners of the
      frame and a plaque in the game.

## 3. The goals panel (owner's note 3)

- [x] 3.1 A content inset per frame piece in `slices.json`, measured off the
      art by `ui_panels_blend.py` (frame 13, oak frame 13, tooltip 6,
      map-frame 22). Done by `ui_kit_finish.py` (the measured values),
      read as `Piece::inset`.
- [x] 3.2 The panel builder pads by the inset plus `S1`; no file sets a
      frame's padding (design 5.5). Done as `UiKit::panel_padding` (15),
      used by `menu::framed` and every hand-built frame (tracker, site, build
      palette, boat, dock, hangar, ship builder, town plan, planner, growth
      tree, path picker, overlay legend, map drawer, mission card, benches,
      forge); `pack::RIM` is 15 and pinned to the kit by a test. The test
      that no file sets a frame's padding waits for the panel builder (4.1).
- [x] 3.3 `KitText` wraps at a width, by words; a word too long is cut with
      an ellipsis. Done: `KitText::wrap(width)`, `ui_kit::wrap_words`, one
      row of glyphs a line (`kit_text_wraps_by_words`).
- [x] 3.4 The tracker on the builder: inset, `max_width` 200, rows and hints
      wrapped, the check box at 12 x 12; the stale "bottom edge is thicker"
      comment goes. Done (`missions::TRACKER_W`); the hint is indented under
      its row's words.
- [x] 3.5 The site panel, the build palette and the boat panel on the same
      inset.
- [ ] 3.6 For the desktop session's screenshots, then the survey: the
      tracker with a short and a long objective.

## 4. Every panel over the world on the builder

- [ ] 4.1 `ui_kit::panel` and `ui_kit::screen` (design 4.1), with a
      `scroll_list` body past the height budget.
- [ ] 4.2 Pack, craft, stats, hold, chest.
- [ ] 4.3 Workbench and the bench stations; the forge onto the bench layout.
      Partly done: the benches and the forge are on the stone frame grown to
      fit (2.5), and the forge's fourteen rows scroll with the wheel past
      seven (`menu::WheelScrolls`). The forge keeps its list layout; the
      bench layout for it waits for the panel builder.
- [ ] 4.4 Campfire, missions (tree side card with a scroll), map, guide.
      Partly done: the campfire's dishes scroll with the wheel past nine rows;
      the map drawer and the side card pad by the inset; the map and guide
      backdrops are `ui_kit::BACKDROP`. The side card's scroll is open.
- [ ] 4.5 Talk, trade, board, breeding, sleep, dead, path picker.
      Partly done: the breeding body scrolls with the wheel past 360 px; its
      colours are kit tokens (`SIRE`, `DAM`, `WARN`).
- [ ] 4.6 Planner, site, build palette, town plan, growth tree.
- [ ] 4.7 Dock, ship builder, hangar (their cells as slots with states),
      boat, furniture. Partly done: the ship builder's and the hangar's cells
      and palette wells are `ui_kit::slot_button`s (`SlotState`, painted by
      `ui_kit::paint_slots` in the idle, hover, selected and disabled slot
      pieces); their own srgba highlight is gone. The furniture container is
      on the stone frame (2.5).
- [ ] 4.8 Fit test at 600 x 450 native for every screen (design 5.8).
- [ ] 4.9 For the desktop session's screenshots: the after set of 0.3.

## 5. The out-of-play menus

- [ ] 5.1 Title, pause, settings (every tab), saves, join, character on the
      builder in oak; the hand-made plaque in `character_ui.rs` goes.
- [ ] 5.2 For the desktop session's screenshots.

## 6. Type and spacing

- [ ] 6.1 `TYPE_*` tokens; `menu::body` takes a token; 8, 9 and 11 go.
- [ ] 6.2 `S1` to `S5`; gaps and margins on them.
- [ ] 6.3 One HUD layout table for the HUD pieces' offsets.
- [ ] 6.4 For the desktop session's screenshots, then the survey: body text
      at 10 against today's 9 and 10.

## 7. Palette and bars

- [ ] 7.1 New tokens (`BACKDROP`, survival stats, `SIRE`, `DAM`, `WARN`,
      `PICK`); the duplicated survival colours become one table. Partly done:
      `BACKDROP`, `SIRE`, `DAM`, `WARN` (`PICK` is not needed: a picked cell
      is the `slot-selected` piece). The survival table is open.
- [ ] 7.2 The palette test reads every UI file, inline colours too.
- [ ] 7.3 The survival bars on the kit's bar and fills (copy the rendered
      fills into `assets/ui/` and load them).
- [ ] 7.4 Toasts and the vehicle instruments on the kit's tooltip face.

## 8. Keys and text

- [x] 8.1 One `ui_kit::key_cap`; `menu::key_cap` goes. Done: the `key`
      piece (2.3), `key_cap_in` for oak; the Input page's caps and its
      rebind caps use it.
- [ ] 8.2 `{key:<slot>}` placeholders in the locale, drawn as the glyph; the
      typed keys of design 3.6 moved onto them; the locale lint refuses a
      typed key. Done but the glyph: `{key:<act>}` (the binding table's act,
      `interact`, `map`, `pack`, `guide`, `missions`, `tool_wheel`) is filled
      by `pbd_core::locale::fill` from the names `controls::publish_key_names`
      publishes whenever `KeyBinds` changes, so a rebind shows; the eighteen
      typed keys (the mission helps, the intro hint, sit and lie down, the
      pack left on death) use it; `locale_lint::names_a_typed_key` fails the
      build on "(F)" or "Press F" (`tests/locale.rs`
      `a_typed_key_is_refused`). Drawn as the key's name in the body text,
      not yet as the stone glyph inline (VT323 `Text` cannot hold an image;
      that needs the line split into runs).
- [x] 8.3 The lines of design 3.8 rewritten plain; sentence case for lines.
      Done as design 3.8 proposed, with three changes: `breeding.close_kin`
      keeps the kinship coefficient ("Close kin, F {f}: hardiness ..."; its
      F is the inbreeding coefficient, not a key), `aircraft.runway` keeps
      its speed ("Takes off from a runway at {speed} m/s"), and
      `aircraft.hovers` reads "Lifts {margin} of its weight". `map.help` and
      its line on the map are gone. The Input rows stay lower case, as every
      Input row is. `menu.made_with` is left as it is (no plainer line
      proposed).
- [ ] 8.4 For the desktop session's screenshots, then the survey: the map's
      legend and the breeding screen with the new lines.

## 9. Keyboard focus (later; a behaviour change)

- [ ] 9.1 Arrow keys and Enter on the title, pause, settings and saves,
      drawn with `button-focus`; written up in detail before it is built.

## 11. Stone title boards (design 11)

- [x] 11.1 `oak/lintel` is the wood board; `stone/lintel` made from it in the STONE ramp by `ui_kit_finish.py`.
- [x] 11.2 `title_board` takes the set: stone panels the stone board and `LABEL`, timber menus the oak board.
- [ ] 11.3 For the desktop session's screenshots: the pack and craft boards in stone, the pause menu's still oak.

## 12. The close on the corner (design 12)

- [x] 12.1 `close_corner` stands the X on the frame's top-right corner, `CLOSE_OUT` past its edges; the pack test pins it.

## 13. Scroll grooves on end (design 13)

- [x] 13.1 `ui_kit::on_end` / `stand_on_end`: a lying piece stood on end in its parent; `on_end_box` is tested.
- [x] 13.2 The worlds list, the guide's panes and `scroll_list::bar` draw their groove on end; the worlds list shrinks to leave it room.
- [x] 13.3 A world whose name another shares shows its folder.
- [ ] 13.4 The pump house's gauge, with its rework (`vehicle-yards` 17).
- [ ] 13.5 A sliced grip piece, so the grip's length can follow the shown share.
- [ ] 13.6 For the desktop session's screenshots: the worlds list with more than ten worlds.
