# Tasks

The owner, 2026-12-04: "Before we proceed with implementing I'd like to focus
on UI cleanup". Written up; no code until the owner asks for it. Each step ends
with its tests, `openspec validate --all`, `cargo fmt --all -- --check` and
clippy in the cloud; screenshots are the desktop session's.

## 0. Before

- [x] 0.1 An app test that spawns the ship builder and the hangar on
      `ui_kit::install_bare`, to settle whether `kit.nine(Set::Stone, "slot")`
      (`ship_builder.rs:159`, `:198`, `hangar_screen.rs:130`) panics on boot
      (design 3.1). If it does, fix it on its own, ahead of the cleanup.
      Done: `UiKit::image` panics on a name the kit lacks and `slices.json`
      has no `slot`, so the three calls now name `slot-idle`. The guard is a
      test over every literal piece name in the code instead of one screen,
      `ui_kit::tests::every_piece_the_code_names_is_in_the_kit` (fails on the
      old `"slot"`, passes now).
- [ ] 0.2 For the desktop session's screenshots, then the survey: a
      before-screenshot of every screen, at 1920 x 1080 (UI scale 2), by day,
      on the `fast` build, into `docs/screenshots/ui-cleanup/before/`, named:
  - [ ] `hud-play.png` (crosshair, hotbar, compass, readout, goals panel)
  - [ ] `hud-goals-long.png` (the goals panel with a delivery job tracked)
  - [ ] `hud-prompt.png` (the F prompt on a ripe crop)
  - [ ] `hud-toasts.png` (three item toasts)
  - [ ] `hud-fishing-keys.png` (rod out at water)
  - [ ] `hud-survival.png` (a Survival world's left stack)
  - [ ] `hud-site.png` (a construction site's panel)
  - [ ] `hud-build-palette.png` (build mode with the kit picker open)
  - [ ] `hud-vehicle.png` (a craft's instruments while driven)
  - [ ] `title.png`, `pause.png`, `settings-picture.png`,
        `settings-input.png`, `settings-character.png`, `saves.png`,
        `multiplayer.png`
  - [ ] `pack.png`, `pack-x-closeup.png` (the X at 4x crop), `pack-chest.png`,
        `pack-hold.png`, `pack-stats.png` (Survival)
  - [ ] `workbench.png`, `forge.png`, `campfire.png`, `carpenter.png`,
        `coke-oven.png`, `hangar-bench.png`
  - [ ] `missions-tree.png`, `missions-side.png`, `path-picker.png`
  - [ ] `map.png`, `guide.png`, `breeding.png`
  - [ ] `talk.png`, `trade.png`, `board.png`
  - [ ] `sleep.png`, `dead.png`
  - [ ] `planner.png`, `town-plan.png`, `growth-tree.png`
  - [ ] `dock-pump-house.png`, `ship-builder.png`, `hangar-assembly.png`
  - [ ] `boat.png`, `furniture-container.png`, `chat.png`, `loading.png`
  - [ ] `seams-lintel-4x.png`, `seams-oak-plaque-4x.png`,
        `seams-workbench-rim-4x.png` (4x nearest crops of a join)
  - [ ] the same set at 1600 x 900 into `before/900/`, for the fit rule
- [ ] 0.3 The before set on a review page added to the mockup tracker
      (Misc), linked from the survey's question on the order of work.

## 1. The X (owner's note 1)

- [ ] 1.1 A 16 x 16 square close piece in stone and oak, five states, with
      `icon-close` inlaid, rendered by `tools/art/ui_panels_blend.py` with its
      `slices.json` rows (needs Blender; the desktop or a session with bpy).
- [ ] 1.2 `ui_kit::close_button`, placed by the panel builder in the corner
      inside the frame (design 1.1); `menu::close_x` and `one_close_x` go.
- [ ] 1.3 The mission tree's side card, the planner and the growth tree take
      it; `planner.close` and `town_growth.card.close` go from the locale.
- [ ] 1.4 Tests: one `CloseX` per open screen inside its panel; pressing it
      does `Screen::back`.
- [ ] 1.5 For the desktop session's screenshots, then the survey: the pack,
      the workbench and the pause menu with the new X.

## 2. The seams (owner's note 2)

- [ ] 2.1 `ui_kit::bake` clears the outermost native pixel of every sliced
      piece; a test fails on any opaque outer pixel (design 5.1).
- [ ] 2.2 `ui_panels_blend.py` renders with a transparent film; re-run for
      every sliced piece (needs Blender).
- [ ] 2.3 Sliced nodes get `min_width`/`min_height` of their piece; key caps
      take a piece of their own size; a test walks each screen (design 5.2).
- [ ] 2.4 `sides: "tile"` in `slices.json` read by `slicer_at` for pieces
      whose side strip carries detail.
- [ ] 2.5 Station benches, the hold and the furniture container on the stone
      frame, or on rocks baked at their sizes; a test (design 5.3).
- [ ] 2.6 For the desktop session's screenshots, then the survey: the 4x
      crops of 0.2 again, after; per detailed piece, tiled sides against a
      re-rendered plain strip.

## 3. The goals panel (owner's note 3)

- [ ] 3.1 A content inset per frame piece in `slices.json`, measured off the
      art by `ui_panels_blend.py` (frame 13, oak frame 13, tooltip 6,
      map-frame 22).
- [ ] 3.2 The panel builder pads by the inset plus `S1`; no file sets a
      frame's padding (design 5.5).
- [ ] 3.3 `KitText` wraps at a width, by words; a word too long is cut with
      an ellipsis.
- [ ] 3.4 The tracker on the builder: inset, `max_width` 200, rows and hints
      wrapped, the check box at 12 x 12; the stale "bottom edge is thicker"
      comment goes.
- [ ] 3.5 The site panel, the build palette and the boat panel on the same
      inset.
- [ ] 3.6 For the desktop session's screenshots, then the survey: the
      tracker with a short and a long objective.

## 4. Every panel over the world on the builder

- [ ] 4.1 `ui_kit::panel` and `ui_kit::screen` (design 4.1), with a
      `scroll_list` body past the height budget.
- [ ] 4.2 Pack, craft, stats, hold, chest.
- [ ] 4.3 Workbench and the bench stations; the forge onto the bench layout.
- [ ] 4.4 Campfire, missions (tree side card with a scroll), map, guide.
- [ ] 4.5 Talk, trade, board, breeding, sleep, dead, path picker.
- [ ] 4.6 Planner, site, build palette, town plan, growth tree.
- [ ] 4.7 Dock, ship builder, hangar (their cells as slots with states),
      boat, furniture.
- [ ] 4.8 Fit test at 600 x 450 native for every screen (design 5.8).
- [ ] 4.9 For the desktop session's screenshots: the after set, named as
      0.2, into `docs/screenshots/ui-cleanup/after/`.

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
      `PICK`); the duplicated survival colours become one table.
- [ ] 7.2 The palette test reads every UI file, inline colours too.
- [ ] 7.3 The survival bars on the kit's bar and fills (copy the rendered
      fills into `assets/ui/` and load them).
- [ ] 7.4 Toasts and the vehicle instruments on the kit's tooltip face.

## 8. Keys and text

- [ ] 8.1 One `ui_kit::key_cap`; `menu::key_cap` goes.
- [ ] 8.2 `{key:<slot>}` placeholders in the locale, drawn as the glyph; the
      typed keys of design 3.6 moved onto them; the locale lint refuses a
      typed key.
- [ ] 8.3 The lines of design 3.8 rewritten plain; sentence case for lines.
- [ ] 8.4 For the desktop session's screenshots, then the survey: the map's
      legend and the breeding screen with the new lines.

## 9. Keyboard focus (later; a behaviour change)

- [ ] 9.1 Arrow keys and Enter on the title, pause, settings and saves,
      drawn with `button-focus`; written up in detail before it is built.
