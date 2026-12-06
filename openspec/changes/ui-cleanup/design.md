# Design: clean up the game's screens

The owner, 2026-12-04: "Before we proceed with implementing I'd like to focus
on UI cleanup" ("Game's screens"). Written from the code and the kit's art in a
cloud session (no GPU, no game run, no screenshots of the game: those are the
desktop session's, tasks 0). File and line references are at `4874a4a9` on
`claude/medieval-city-html-mockup-8692xs`.

The one instrument used: a Python reading of the kit's PNGs (`assets/ui/`),
sampling one texel per native pixel along each piece's middle row and column to
find where its rim, groove and face start. No code in the repository was
changed for it.

## 1. The owner's three notes, traced

The owner, 2026-12-04, verbatim: "A couple of things the x to close pack seems
messy and out of place. 9 slice seems everywhere. The text on goals panel needs
better padding so they don't overlap borders". These go first in the work
(section 6).

### 1.1 "the x to close pack seems messy and out of place"

How it is drawn: `menu::close_x` (`desktop/menu.rs:1129-1146`), spawned by
`lintel_in` (`menu.rs:1099-1100`) on the lintel's *parent*, so every panel with
a lintel gets one.

- **It is a wide plaque squeezed narrow.** It is `ui_kit::plaque` (the 48 x 22
  native button piece, slice 8) with `min_width: 18`, `height: 22`. Bevy's UI
  slicer draws a corner at `border x min(target / image, max_corner_scale)`
  over *both* axes (`bevy_ui_render` 0.18.1, `ui_texture_slice_pipeline.rs:729`):
  18 / 48 = 0.375, so its 8 px rims are drawn 3 px. Every other plaque in the
  game has 8 px rims; the X's are three eighths of that, so it reads as a
  different, thinner object.
- **It hangs off whatever node it was spawned in.** `position_type: Absolute,
  top: -10, right: -10` (`menu.rs:1135-1137`) is measured from the lintel's
  parent. On a panel whose lintel is a direct child (the forge, the guide) that
  is the panel's corner, 10 px outside it. On the pack the lintel is spawned in
  the slot column (`pack.rs:582`, inside `top`, inside the column, inside the
  frame's 14 px padding), so the X lands over the frame's rim and the first
  slot row's corner, on no grid of its own.
- **Its glyph is a letter, not the kit's icon.** The label is the kit font's
  "X" (`menu.close: X`, locale line 1981) at padding 6/6/8/0, while the kit
  has a rendered close icon (`icon-close`, 11 x 11, in `slices.json` and
  `docs/mockups/ui/rendered/hires/icon-close.png`, stone and oak) that was
  never copied to `assets/ui/` or loaded (`ui_kit::STONE`,
  `ui_kit.rs:216-239`).
- **It is the panel's only control that floats.** Every other control sits on
  the panel's face, inside the frame; the X straddles the edge.
- **Three of the pack's panels make three Xs, then hide two**
  (`menu::one_close_x`, `menu.rs:1158-1188`, by screen position each frame),
  which is a symptom of the X belonging to a lintel rather than to a screen.
- `pack.rs:516` still says "No close button"; the comment is stale.

Other closes in the game, none the same as this one:

| Where | What | Locale |
| --- | --- | --- |
| every lintel (`menu.rs:1129`) | 18 x 22 squeezed plaque, "X", hung at -10/-10 | `menu.close: X` |
| the mission tree's side card (`mission_tree.rs:991-994`) | the same squeezed plaque, in the card's header row, inside the frame | `mission_tree.close: X` |
| the planner (`planner.rs:1297-1305`) | a 176 px plaque reading "Close" | `planner.close: Close` |
| the growth tree's card (`growth_tree.rs:248`, `:361`) | a plaque reading "CLOSE" | `town_growth.card.close: CLOSE` |
| Dead, Sleep, path picker, site HUD, tool picker | none | |

**Proposal: one close button, drawn and placed by the kit.**
- A square stone (and oak) plaque piece of its own, 16 x 16 native, with the
  kit's `icon-close` inlaid in it, in all five states (idle, hover, pressed,
  focus, disabled): drawn by `tools/art/ui_panels_blend.py` beside the button
  plaques, so its rims are the plaque's rims at full size, never a squeezed
  wide plaque (recommendation taken, ask only with screenshots).
- Placed by the panel builder (4.1), not by the lintel: in the panel's
  top-right corner, **inside** the frame, its top edge on the content inset's
  top line and its right edge on the inset's right line, level with the
  lintel's centre line. It sits on the face like every other control.
- One per screen: the screen's builder places it on the rightmost panel of
  the screen, so `one_close_x` goes.
- The mission tree's card, the planner and the growth tree take the same X
  in their own corner; "Close" and "CLOSE" go.
- Its glyph is the icon; the `menu.close` key stays for its tooltip.
- Placement is for the owner's eye: task 1.5 shoots the pack, a station and
  the pause menu with it, for the survey.

### 1.2 "9 slice seems everywhere"

Read as: the 9-slice joins show (lines along rims, corners that do not match
their sides, rims of different thickness from panel to panel). Four causes,
each measured.

**A. Every sliced piece has a ring of the render's background round it.**
Along the middle row of each piece, the outermost native pixel (8 texels of the
8x render) is the Blender world's slate, opaque, on every sliced stone and oak
piece:

| Piece | Outer native px | The next one in |
| --- | --- | --- |
| `stone/frame` | `#3f5263` a=255 | `#586f82` (moulding) |
| `stone/tooltip` | `#405264` a=255 | `#546a7c` |
| `stone/button-idle` | `#3f5163` a=255 | `#3a4e60` |
| `stone/lintel` (oak) | `#425464` a=255 | `#8c6d55` (oak) |
| `oak/frame` | `#3e4e5e` a=255 | `#74594a` (oak) |
| `oak/button-idle` | `#415262` a=255 | `#775b4a` (oak) |
| `oak/tab-open` | `#435362` a=255 | `#8e6f57` (oak) |

The baked rock panels (`assets/ui/rock/`) do not have it: their outside is
transparent. So every lintel, every oak plaque and every oak frame is outlined
in slate blue, and every stone piece in a slate line a shade off its rim; and
because a slice's sides are stretched, that line runs the full length of every
side. This is the line the mission-tree mockup found in its tooltip
(`starter-missions` design, "the seam lines the owner saw") and fixed there with
trimmed copies (`mission-tree/ui/*-tooltip-trim.png`); its note says the lasting
fix is in the art and "waits for a request". The game never got either fix.

**B. A node smaller than its piece gets fractional corners.** The slicer's
corner scale is `min(target / image over both axes, 1 / s)`
(`ui_kit::slicer_at`, `ui_kit.rs:403-417`; Bevy as above). The kit caps it at
`1/s` so corners stay native, but nothing stops a node being smaller than its
piece, and then the corner shrinks below native, to a fraction of a native
pixel, sampled linear:

| Node | Piece | Corner drawn at |
| --- | --- | --- |
| the X, 18 x 22 (`menu.rs:1133-1139`) | button 48 x 22, slice 8 | 0.375: 3 px |
| `ui_kit::key_cap`, 19 x 19 (`ui_kit.rs:686-711`), the F prompt and fishing keys | button 48 x 22 | 0.396: 3.2 px |
| `menu::key_cap`, 18 x 18 (`menu.rs:1914-1932`), the Input page's caps | oak tooltip 24 x 18 | 0.75: 4.5 px |
| any `frame` (48 x 48, slice 14) under 48 px tall or wide | frame | up to 14 px shrunk |

So the same piece has different rims on different nodes, and the fractional
ones blur across their joins.

**C. Sides with detail are stretched.** Every slicer uses
`SliceScaleMode::Stretch` for sides and centre (`ui_kit.rs:413-414`).
`slices.json` measures how far each piece's side strip is from plain
(`plain_sides_changed_px`): `frame` 14, `map-frame` 46, `bar` 40,
`button-hover` 36, `oak/button-hover` 78, `lintel` 22. Those strips are not
flat colour, so stretching them smears their detail along the side; on a wide
panel the frame's moulding reads as streaks, and a hovered plaque's studs
stretch into bars.

**D. The baked rocks are stretched.** A rock panel is "the approved base rock
baked at that panel's own size and drawn stretched to it", never repeated
(`interface-look`, "A rock frame never shows a repeat"). But:
- every bench station (`craft::spawn_station_bench`, `craft.rs:819-842`) draws
  the 268 x 152 `rock/pack` at `height: max(152, need)`: the workbench's 78
  recipes need about 306, so its rim is drawn twice as thick top and bottom as
  at the sides;
- the hold (`pack.rs:657-666`) and the furniture container
  (`furniture.rs:580-588`) give the same rock a fixed width and a content
  height;
- the pack itself is no longer its rock: it moved to the stretched stone
  `frame` (`pack.rs:553-563`), so the spec's scenario ("its rock is the render
  made at 268 x 152, drawn whole") no longer describes it.

**And the mission tree's fix** (bug list, "9-slice seams when zooming the
tree": "Zoom is virtual: frames are never scaled") is the right rule, held in
one file: it keeps cards at whole native sizes at every zoom. The rest of the
game has no such rule.

**Proposal: seamless slices, in the kit, for every panel.**
1. **No ring.** The bake trims it: `ui_kit::bake` clears the outermost native
   pixel of every sliced piece to transparent and the slice margins stay as
   they are (the ring is outside the rim). The lasting fix is in the art:
   `ui_panels_blend.py` renders with a transparent film, re-run where Blender
   is available; the bake's trim stays as the guard, and a test fails on any
   sliced piece whose outer pixel is opaque (5.1).
2. **No node smaller than its piece.** The kit's builders set a sliced node's
   `min_width` and `min_height` to the piece's native size, and a node that
   must be smaller uses a piece drawn at that size (the 16 px close, a 16 x 16
   key cap piece: 4.5). A test walks every spawned sliced node in each
   screen's app test and fails on one below its piece (5.2).
3. **Plain sides stretch; detailed sides tile.** A piece whose side strip is
   not plain gets `SliceScaleMode::Tile` for its sides, its period the strip's
   length, from a `sides: "tile"` in `slices.json` (the field is already there
   and is read by nothing). Or the piece is re-rendered with a plain strip.
   Which, per piece, is for the owner's eye (task 2.6).
4. **Whole native sizes and positions.** Every sliced node's size and offset is
   a whole number of native pixels: no `percent()` sizes on a framed node, no
   fractional `px()`. Bevy rounds layout to physical pixels, so at a whole UI
   scale a whole native size is a whole number of screen pixels.
5. **A rock is never stretched.** A panel that grows takes the stone `frame`
   (as the pack already does), or a rock baked at the sizes it is drawn at; a
   rock drawn at any size but its own fails a test (5.3).
6. **Linear stays** for the kit (the owner's exception, `interface-look`).
   Once A to D are fixed, the joins are continuous texels of one render; if a
   line still shows at a join on the screenshots, the next step is a one-texel
   gutter per slice in the bake, not nearest sampling.

### 1.3 "The text on goals panel needs better padding so they don't overlap borders"

The goals panel is the HUD's mission tracker (`missions.rs:74-178`, "the one
mission the player is on, its icon and title, then each objective").

- **Its padding is inside the frame's border.** It draws the stone `frame`
  (slice 14) with padding left 10, right 10, top 8, bottom 13
  (`missions.rs:109-114`). Measured on `stone/frame.png`, the moulding is 9
  native px and the groove inside it 4 more, on every side: the face starts at
  13 on the left, top and bottom alike. So the title sits 5 px into the
  moulding at the top and every line 3 px into it at the sides.
- **The comment's reason does not hold.** "The frame's bottom edge is thicker
  than its top" (`missions.rs:107-108`): measured, it is not; top and bottom
  are both 13 to the face. The extra 5 at the bottom was a patch for the
  last line touching the rim, which every line does at the sides.
- **Its lines never wrap.** `KitText` draws one glyph node per character in a
  row (`ui_kit.rs:782-900`), with no line breaking, and the panel has a
  `min_width` (150) and no `max_width`, so a long objective or hint (`jobs` "Take a parcel to
  {town}  {have}/{count}" with a long town name) widens the panel across the screen instead of wrapping
  inside it.
- **Its check box is a whole piece shrunk.** `check-off` (12 x 12) drawn at
  9 x 9 (`missions.rs:150-156`): 0.75 of a native pixel a texel, linear, so
  the box is soft beside sharp text.
- The same too-small padding is on the other HUD and in-play frames: the site
  panel 8 (`construction.rs:1865`), the build palette 8 (`build_mode.rs:1353`),
  the boat panel's bottom 10 (`boat.rs:181`), and 12 on the dock, hangar, ship
  builder, town plan, planner and growth tree (`dock.rs:78`,
  `hangar_screen.rs:176`, `ship_builder.rs:106`, `town_plan.rs:274`,
  `planner.rs:769`, `growth_tree.rs:117`).

**Proposal: content inset from the frame, wrapping text, nothing clipped.**
- `slices.json` gains, per frame piece, its **content inset**: where the face
  starts, measured off the art (`frame` 13, `oak/frame` 13, `tooltip` 6,
  `map-frame` 22), written by `ui_panels_blend.py` from the render. The
  panel builder (4.1) pads by the inset plus one spacing step (4.3): 13 + 2 =
  **15** native px for a frame. A caller cannot set the padding.
- `KitText` wraps: a `max_width` on it, or on its panel, breaks lines at
  spaces into rows of glyph nodes (one row node per line). Body text
  (`Text`, VT323) already wraps in Bevy given a width.
- The tracker gets a `max_width` (recommendation taken: 200 native px, about
  forty kit-font characters) and wraps its title, rows and hints in it, the
  hint indented under its row's text, not its check box.
- A line that cannot break (a single long word) is cut with an ellipsis at
  the inset, never drawn over the frame.
- The check box is drawn at its own 12 x 12.
- Seen on screenshots by the owner (task 3.6).

## 2. Inventory of the screens

"Kit" means the screen's frame and controls come from `ui_kit`
(`nine`/`rock`/`plaque`/`KitText`); "hand-rolled" means flat
`BackgroundColor`/`BorderColor` boxes or colours of its own. Padding is the
frame's content padding, native px (the frame's face starts at 13).

| Screen | File | Built with | Frame, padding | Close | Top problems |
| --- | --- | --- | --- | --- | --- |
| Crosshair | `hud.rs:31-44` | hand-rolled | none | | 2 x 2 px placed by its top-left corner at 50%/50%, so 1 px off centre; own colour, not a token; the comment says "three pixels" |
| Near-field and position readout | `hud.rs:45-60` | hand-rolled (instrument) | none | | VT323 9 px, own colour; on in play by default (an instrument; `stone-and-wood-ui` already recommends it behind its key) |
| Hotbar, tool slot, hand | `slots.rs`, `equipment.rs` | kit | slots | | tool picker rows hand-padded 3/2 (`equipment.rs:167`) |
| Compass bar | `compass_bar.rs` | kit | compass strip | | fine |
| Interact prompt, fishing keys | `interact.rs:477-545` | kit (`ui_kit::key_cap`) | key cap | | key cap's corners at 0.40 (1.2 B) |
| Item toasts | `toasts.rs:130-170`, `:258` | hand-rolled | dark srgba row | | not the kit's face; own colour |
| Goals panel (mission tracker) | `missions.rs:74-178` | kit frame | 10/10/8/13 | | owner's note 3 (1.3) |
| Pack, craft, stats, hold, chest | `pack.rs:516-710`, `craft.rs`, `survival_panels.rs:114`, `:366` | kit | 14 | X via lintel | owner's note 1; rock stretched (hold); stale "No close button" comment |
| Workbench and bench stations (carpenter, grinder, mixer, kilns, mill, loom, windmill, boiler, saw bench, hangar bench) | `craft.rs:807-900` | kit (rock) | 14 | X | 268 x 152 rock stretched to content height (1.2 D) |
| Forge | `forge.rs:49-140` | kit (rock) | 14 | X | fixed 268 x 152 with 14 recipe rows of 26 px: about 364 px in about 120, no scroll, so most rows fall out of the rock; a second station layout (list) beside the benches' grid |
| Campfire (kitchen) | `kitchen.rs:65-140` | kit `framed` 372 | 14 | X | no scroll on its dish list |
| Mission tree (O) | `mission_tree.rs` | kit, with hand-rolled night backdrop | cards: tooltip; side: 14 | own X in side card | side card `max_height: 88%` with clip: long help is cut off, no scroll (`:972-978`); VT323 at 9, 10 and 13 |
| Path picker | `path_picker.rs:120-200` | kit | 16 | none | VT323 11 (the only 11) |
| Map (M) | `map_screen.rs:930-1160` | kit frame, hand-rolled backdrop | map-frame; drawer 14 | X | backdrop colour `srgb(0.03,0.07,0.13)` not a token (`:937`, also `guide.rs:851`); help line types keys (3.6); explanatory notes (3.8) |
| Field guide (J) | `guide.rs:180-200` | kit `framed` 420 | 14 | X | fine apart from the shared backdrop colour |
| Breeding (N) | `breeding.rs:36-60` | kit `framed` 600 | 14 | X | own `SIRE`, `DAM`, `WARN` colour consts (`:36-38`), outside the palette test |
| Talk, trade, job board | `talk.rs:160`, `:1256`, `:1305`, `:1844` | kit, `scroll_list` | 14 | X | the one screen that scrolls with a bar; the model for the others |
| Sleep picker | `survival_places.rs:126-140` | kit `framed` 180 | 14 | X | fine |
| Dead | `survival_play.rs:432` | hand-rolled | red full-screen tint | none | no lintel, flat colour |
| Survival HUD (left stack, heat line) | `survival_play.rs:180-430`, `:466-507` | hand-rolled bars | flat fills | | stat colours repeated in `survival_panels.rs:72-75`, `:303-309`; flat fills where the kit has a bar and fills (`slices.json` `fill-health`, `fill-stamina`, `fill-breath`, unloaded) |
| Building planner | `planner.rs:763-1305` | kit | 12 | "Close" plaque | 12 inside a 13 rim; its own close |
| Construction site HUD | `construction.rs:1857-1880` | kit frame | 8 | | 8 inside a 13 rim |
| Build mode palette, kit picker | `build_mode.rs:1340-1450` | kit frame | 8 | | 8 inside a 13 rim; own highlight colours |
| Town plan | `town_plan.rs:268-280` | kit | 12 | X | 12 |
| Growth tree | `growth_tree.rs:110-190` | kit | 12, map-frame | "CLOSE" plaque | 12; its own close |
| Pump house, gantry (dock) | `dock.rs:72-90` | kit | 12 | X | 12 |
| Ship builder | `ship_builder.rs:96-210` | kit | 12, `max_width: 560` | X | **`kit.nine(Set::Stone, "slot")` at `:159`, `:198`: there is no piece "slot"** (`ui_kit::STONE` has `slot-idle` etc.), and `UiKit::image` panics on an unknown key (`ui_kit.rs:348-353`); cells are bare `Button`s with no hover piece; selection painted with an own srgba |
| Hangar bench, aircraft assembly | `hangar_screen.rs:119-240` | kit | 12, `max_width: 560` | X | the same `"slot"` key at `:130`; bare `Button`s |
| Boat menu | `boat.rs:170-200` | kit | 14/14/14/10 | X | bottom 10; opens on C, which no other panel uses |
| Furniture container | `furniture.rs:575-600` | kit (rock) | 14 | X | rock stretched |
| Vehicle instruments | `vehicles/hud.rs:25-50` | hand-rolled | dark srgba box | | the old debug-overlay look; own colours |
| Chat | `chat_ui.rs:70-90` | bare text | none | | no face behind it |
| Title, pause, settings, saves | `menu.rs:960-2150` | kit (oak) | 14 | X (oak) | two key-cap designs (1.2 B); tab and plaque paddings by hand (`:1300-1307`, `:1593-1598`) |
| Character page | `character_ui.rs:118-150` | kit, by hand | plaque padding 6/6/8/0 | | rebuilds `ui_kit::plaque` by hand with a different padding |
| Multiplayer (join) | `join_ui.rs:94-160` | kit (oak) | 14 | X | a slider track used as a text field |
| Overlay legend | `overlay_ui.rs:82-90` | kit | 14 | | fine |
| Intro talk bar | `intro_talk.rs:271-275` | kit | `PAD + 4` | | its own padding constant |
| World name on arrival | `arrival.rs:140-150` | kit text | none | | centred at 28% |
| Loading screen | `loading.rs:560-600` | kit (rock) | slab | | VT323 at 8 and 10 |
| Frame graph (F3) | `frame_graph.rs` | hand-rolled (dev) | | | a developer overlay, exempt |

## 3. Findings by kind

### 3.1 A crash, if it reads as it looks

`ship_builder.rs:159`, `:198` and `hangar_screen.rs:130` ask the kit for
`"slot"`. The kit loads `slot-idle`, `slot-hover`, `slot-selected` and
`slot-disabled` (`ui_kit.rs:219-222`) and `UiKit::image` panics on a key it
does not have. Both screens are spawned at `PostStartup`
(`ship_builder.rs:557`, `hangar_screen.rs:536`). Read this way, the game
panics on boot. It came in with `f527d532` ("work in progress (untested, the
agent was stopped)") and is on `main` too. Not run here (a cloud session does
not boot the game); task 0.1 is an app test that spawns both screens on
`ui_kit::install_bare`, which settles it. If it panics, the fix (`slot-idle`
and the slot's hover states) is a bug fix ahead of the cleanup.

### 3.2 Frames and pieces

- The ring of render background round every sliced piece (1.2 A).
- Nodes smaller than their pieces (1.2 B).
- Stretched detail and stretched rocks (1.2 C, D).
- The spec's rock requirement no longer describes the pack (1.2 D).
- Bars drawn as flat colour in the survival HUD where the kit has its bar and
  fills (`survival_play.rs:251-285`, `survival_panels.rs:147-165`).
- `icon-close`, `icon-back`, `icon-gear`, `icon-map`, `icon-pack`, the
  scroll pieces and the health/stamina/breath fills are in `slices.json` and
  rendered in `docs/mockups/ui/rendered/`, but not in `assets/ui/` and not
  loaded (`ui_kit::STONE`, `OAK`).

### 3.3 Spacing: every panel picks its own

Frame padding in use: 8, 10, 12, 14, 16 and mixed (10/10/8/13, 14/14/14/10).
Gaps in use: 1, 2, 3, 4, 5, 6, 8. Plaque label paddings: 10/10/8/0 (the kit),
6/6/8/0 (`character_ui.rs:128`, the X), 8/8/7/0 (`menu.rs:1598`), 5/5/7/0
(`menu.rs:1307`), 8/8/4/3 (`mission_tree.rs:769`), 8/8/5/3
(`path_picker.rs:145`). Positions on the HUD are px literals with no shared
grid: the tracker at left 6 / top 62, the site panel at right 8 / top 130, the
toasts at right 8 / above the hotbar + 34, the readout at left 4 / top 36. Only
`framed()` (`menu.rs:1073-1085`) and `pack::RIM` (`pack.rs:507`) name a value,
and `RIM` is reused by files that are not the pack (`survival_panels.rs:119`,
`:368`, `furniture.rs:586`).

### 3.4 Type: five body sizes, two label sizes

VT323 (`Text`, `menu::body`) is set at 8 (`loading.rs`, the frame graph), 9
(13 uses: chat, the join page, the map, the tracker's sub lines), 10 (12
uses: settings rows, the tree's side text), 11 (`path_picker.rs:155`, the
only one) and 13 (`mission_tree.rs:990`, the only one). The kit font is at
size 1 everywhere and 2 for four titles. Recommendation taken (ask only with
screenshots): two body sizes, **10** for lines and **13** for a card's title,
and the kit font at 1 for labels and 2 for a screen's title only; 8, 9 and 11
go (a 9 becomes 10; the dev overlays keep theirs).

### 3.5 Close: five behaviours

- Panels with a lintel: Esc, Tab (`stone-and-wood-ui`, "Tab closes what is
  open") and the squeezed X.
- The mission tree's side card, the planner, the growth tree: their own
  close (1.1).
- Dead, Sleep, the path picker: no X.
- The boat menu: C opens and shuts it (`boat.rs:94-103`), and it closes with
  the pack (it stands in the pack's screen), so Esc shuts both.
- The construction stakes use Esc for "stop moving a stake"
  (`construction.rs:99`), a second meaning of Esc in play.
The owner on Esc (2026-11-14: "In desktop esc will do just fine") and the X
(2026-11-22: "Maybe you can add a little x to all the stone menus") both
stand: one X per screen, the same everywhere, and Esc and Tab doing what it
does.

### 3.6 Key prompts: two glyphs, and keys typed into sentences

- Two key-cap designs: `ui_kit::key_cap` (stone button, 19 px; the F prompt,
  fishing keys, the boat and vehicle panels) and `menu::key_cap` (oak
  tooltip, 18 px; the Input page). Both shrink their piece (1.2 B).
- Keys typed into text, which a rebind does not follow (`interface-look`:
  every key can be changed):
  - `map.help`: "M close  Esc close  wheel zoom  drag pan  right-click mark
    Home find me" (locale 1942, shown at `map_screen.rs:1152`);
  - `breeding.close_kin`: "F {f}  close kin: hardiness -{hardiness}%, litters
    -{litters}%";
  - mission helps: "Press I or Tab to open your pack and craft with what you
    gathered." (2278); "Hold the rod (G), hold the left button and let go to
    cast." (2224); "At the workbench (F), make a stone pickaxe and a stone
    shovel." (2347); "Open the map (M), right-click a place at least 200 m away
    to mark it, and walk there." (2266); and about fifteen more with "(F)",
    "(M)", "(I)", "(J)" or "Press F".
  - Proposal: keys in a sentence are a placeholder filled from the binding
    table (`{key:interact}`), drawn as the one key glyph inline, so a rebind
    shows everywhere.

### 3.7 States and focus

- Bare `Button`s with no hover or pressed piece: the ship builder's and
  hangar's cells (`ship_builder.rs:158`, `:197`, `hangar_screen.rs:129`), the
  tool picker's rows (`equipment.rs:163`), painted with own srgba highlights
  (`ship_builder.rs:543`, `build_mode.rs:1443-1444`).
- Keyboard: no screen can be worked without the mouse. `button-focus` is
  drawn and `Plaque::focus` exists (`ui_kit.rs:908`, `:935`) but nothing moves
  focus: no arrow-key or Tab navigation in any menu. Proposal: arrow keys and
  Enter move and press the focused plaque on the out-of-play menus (title,
  pause, settings, saves) first, with Bevy's `bevy_input_focus` directional
  navigation; in-play panels after. A recommendation; it changes behaviour, so
  it is a later step (6, step 9).
- The palette test (`ui_kit::tests::no_ui_file_keeps_its_own_palette`,
  `ui_kit.rs:1306-1334`) covers 11 of the 45 UI files, and only `const`
  colours; inline `Color::srgb` in `hud.rs`, `toasts.rs`, `vehicles/hud.rs`,
  `survival_play.rs`, `ship_builder.rs`, `build_mode.rs`, `planner.rs`,
  `map_screen.rs`, `guide.rs` passes it.

### 3.8 Text the player reads (CLAUDE.md "Game text is plain", "Notes stay out of the game")

Lines that explain with a colon, carry a design reference or read as notes,
with the screen that shows them:

| Key | Line | Problem |
| --- | --- | --- |
| `map.layer.biomes_note` | "Each place's biome over the grayed base (survey M3)." | a survey reference in the game |
| `map.the_planet_note` | "The planet as it looks: each place its ground's top block, shaded by relief, the sea by its depth." | a design note |
| `map.fish_note` | "{species}: where a school can spawn now, over the grayed base." | explains the drawing |
| `map.plant_note` | "{crop}: where it can be grown, over the grayed base." | the same |
| `map.weather_note` | "{overlay} now, {low} to {high} {unit}, over the grayed base." | "over the grayed base" |
| `map.help` | "M close  Esc close  wheel zoom  drag pan  right-click mark  Home find me" | a key wall on screen; keys typed |
| `breed.incubator_set_needs_lamp_beside` | "Incubator set: it needs a lamp beside it" | colon that explains |
| `breed.paired_they_will_mate_next` | "Paired: they will mate at the next morning check" | colon that explains |
| `breeding.close_kin` | "F {f}  close kin: hardiness -{hardiness}%, litters -{litters}%" | key typed; colon |
| `fauna.wild` | "wild only: it cannot be tamed" | colon that explains |
| `fauna.fish_wild` | "wild only: fish are kept in tanks, not pens" | colon; over-described |
| `aircraft.runway` | "Stalls at {speed} m/s: takes off from a runway" | colon that explains |
| `aircraft.hovers` | "Hovers: lifts {margin} of its weight" | colon |
| `menu.that_world_open_load_another` | "that world is open; load another first" | lower case, a semicolon |
| `menu.made_with` | "{world} was made with {why}" | reads oddly |
| `controls.build_view` | "architecture mode: a camera over the plot, panned with the move keys and turned with a right drag; double-click to walk there" | a paragraph in an Input row |
| `controls.place` | "place or use the hotbar item, wind the line in; with two items held, the right hand's tool" | the same |

Proposed plain lines (recommendation taken, ask only with screenshots; the
locale lint holds them): "Biomes", "The planet", "Where {species} spawn now",
"Where {crop} grows", "{overlay}: {low} to {high} {unit}"; `map.help` goes
(the controls are in Settings, Input); "Needs a lamp beside it", "Will mate at
dawn", "Close kin: hardiness -{hardiness}%, litters -{litters}%", "Can't be
tamed", "Can't be kept", "Needs a runway", "That world is open", the two
Input rows cut to their verb ("Architecture view", "Place or use").

Left alone: the intro's lines and its hint ("Press O to open missions at any
time, and pick any available missions you like to unlock new gear!",
`intro.hint`), which are the intro script of `intro-cutscene` design 23o; the
field guide's entries, which are the guide's prose; the mission helps' wording
beyond their typed keys.

Case: buttons and titles are capitals, rows and lines sentence case, but four
`menu` lines are lower case ("no worlds yet", "just now", "could not delete
{world}: {error}", "that world is open; ..."). Recommendation taken: sentence
case for every line that is not a button or title.

### 3.9 Size: panels that cannot fit

The smallest native window the UI scale draws in is 450 px tall (a 900 px
window at scale 2, or 1350 at 3; `ui_kit::ui_scale_for`), and about 600 wide
(a 4:3 window). Panels that are fixed in height and hold a list that grows:
the forge (14 rows, about 364 px, in about 120), the kitchen, the breeding screen, the ship
builder's palette, the hangar's parts; the mission tree's side card clips
(`overflow: clip`) with no way to see the rest. The talk screen's
`scroll_list` (`scroll_list.rs`) is the game's one scrolling list and the
model.

## 4. The rules

### 4.1 One panel builder

`ui_kit::panel(kit, set, title)` builds every panel over the world: the frame
(stone, or oak out of play), the lintel with its title, the X in the corner
(1.1), the content inset (1.3), a column of children, and, given a max
height, a `scroll_list` body. Its width is a whole native number; its height
grows with its content up to the window's 450-native budget, then scrolls.
`menu::framed`, `menu::lintel`, `menu::timber_lintel`, `close_x`,
`one_close_x`, and the per-file `Node { padding: ... }` on a frame all go into
it. A screen of several panels (the pack and its craft and stats) is one
`ui_kit::screen` holding the X once.

### 4.2 One type scale

| Token | Face | Size | Use |
| --- | --- | --- | --- |
| `TYPE_TITLE` | kit font | 2 | a screen's title on its lintel (the four that are 2 today) |
| `TYPE_LABEL` | kit font | 1 | plaque, tab and section labels, key caps, counts |
| `TYPE_CARD` | VT323 | 13 | a card's or side panel's title |
| `TYPE_BODY` | VT323 | 10 | every line of body text |

`menu::body` takes a token, not a number. Recommendation taken (ask only with
screenshots).

### 4.3 One spacing scale

Native px: `S1 = 2`, `S2 = 4`, `S3 = 6`, `S4 = 8`, `S5 = 12`. Gaps and
margins are one of them; a panel's padding is the frame's content inset plus
`S1` (1.3). HUD pieces stand on one margin from the window's edges (`S3`) and
stack with `S2` between them, from a single HUD layout table rather than px
literals in each file. Recommendation taken.

### 4.4 One palette

Every colour a UI file draws is a `ui_kit` token. New tokens for what files
keep today: `BACKDROP` (the map and guide's `0.03,0.07,0.13`), the survival
stats' colours (one table), `SIRE`, `DAM`, `WARN`, `PICK` (a chosen cell).
The palette test reads every UI file, and inline `Color::srgb` too (5.4).

### 4.5 One key glyph

`ui_kit::key_cap` is the only key glyph, drawn from a key-cap piece at its own
native size (16 x 16 for one character, growing in whole native px with the
name), with the bound key's name from the binding table. `menu::key_cap`
goes. A sentence that names a key holds a `{key:<slot>}` placeholder, drawn
as that glyph inline.

### 4.6 One close

The X of 1.1, once per screen, in the corner inside the frame; Esc and Tab as
today (`stone-and-wood-ui`); a panel that opens on a key also shuts on it
(I, M, J, O, N, C). No other close plaques.

### 4.7 Every screen fits

Every screen fits a 600 x 450 native window at the UI scale, or its list
scrolls through `scroll_list`; nothing is clipped without a scroll bar, and
nothing runs off the window.

### 4.8 States

Every clickable node is a `Plaque` (or a slot with its hover and selected
pieces): idle, hover, pressed, disabled, focus, from the kit. No bare
`Button` painted with its own highlight.

## 5. Tests that hold the rules

1. Every sliced piece's outermost native pixel is transparent after the bake.
2. In each screen's app test, no node with a sliced `ImageNode` is smaller
   than its piece; every sliced node's size and offset is a whole number of
   native px.
3. A rock is drawn at exactly its baked size.
4. No UI file keeps a colour of its own, `const` or inline (every file under
   `desktop/`, the dev overlays marked `//! locale: dev` exempt).
5. A framed panel's padding is its piece's content inset plus `S1`; no file
   sets padding on a frame.
6. Every body `TextFont` size is a type token.
7. One `CloseX` per open screen, inside its panel's rectangle.
8. Each screen's laid-out height at 600 x 450 native fits the window or its
   body is a `scroll_list`.
9. No locale line names a key outside a `{key:...}` placeholder (in the locale
   lint).
10. Every key the kit asks for exists (`STONE`, `OAK`, `ROCKS` against
    `slices.json`), and every screen spawns on `install_bare` (3.1).

## 6. Order of work

0. The boot test (3.1). The before-screenshots are dropped (owner,
   2026-12-04: "No comparison needed"); the desktop shoots after only.
1. **The X** (owner's note 1): the close piece, the panel builder's corner,
   one per screen.
2. **The seams** (owner's note 2): the bake's trim and the art's transparent
   film, minimum node sizes, tiled detailed sides, no stretched rocks.
3. **The goals panel** (owner's note 3): content insets in `slices.json`, the
   builder's padding, `KitText` wrapping, the tracker moved onto them.
4. The panel builder for every panel over the world, screen by screen, in
   the order the player meets them: pack and craft, workbench and stations
   (the forge onto the bench layout), campfire, missions, map, guide, talk,
   breeding, sleep, dead, path picker, planner, site, build palette, town
   plan, growth tree, dock, ship builder, hangar, boat, furniture.
5. The out-of-play menus (title, pause, settings, saves, join, character)
   onto the same builder in oak.
6. Type and spacing tokens, the HUD layout table.
7. The palette (new tokens, the wider test) and the survival bars on the
   kit's bar.
8. Key glyphs and `{key:...}` placeholders; the locale lines of 3.8.
9. Keyboard focus on the out-of-play menus (a behaviour change, written up
   here and built after the owner has seen 1 to 8).

Each step ends with its tests, `openspec validate --all`, fmt and clippy in
the cloud, and its after-screenshots owed by the desktop.

## 7. For the owner's eye (desktop screenshots, then the survey)

The owner approved the build, 2026-12-04: "I want you to send it. Then show
me only new stuff. No comparison needed". So the before set (tasks 0.2) is
dropped, and each item below goes to the survey with its after screenshots
only, never a before or a side-by-side.

- The X: its size, its corner, stone and oak (task 1.5).
- The seams: the pack, the workbench, a lintel and an oak plaque after the
  trim; and per detailed piece, its tiled sides (task 2.6).
- The goals panel's inset and wrap width (task 3.6).
- The two body sizes (task 6.4).
- The new plain lines of 3.8 where they show (task 8.4).

## 8. Recommendations taken (ask only with screenshots)

Everything in sections 1 to 4 that is not the owner's own words: the 16 px
square close in the corner inside the frame; trimming the ring in the bake;
tiling detailed sides; the content inset plus 2; a 200 px tracker width; the
type and spacing tokens; one key glyph and key placeholders; sentence case;
the plain lines of 3.8; keyboard focus later. Each goes to the survey with its
screenshots once the desktop has shot it.

## 9. As built (2026-12-04, a cloud session)

Built on the owner's word ("I want you to send it"), in the order of section
6, as far as the tasks record. Choices made while building, each a
recommendation taken (ask only with screenshots):

- **The close and key pieces without Blender.** `tools/art/ui_kit_finish.py`
  cuts a 16 x 16 square from each plaque render by a block map: the
  plaque's top and left bevel (two native px), an 11 x 11 patch of its plain
  face (clear of the studs and the inner groove), its lower bevel and shadow
  (two), the background ring transparent. The close carries `icon-close`
  inlaid; the key is the bare square, 9-sliced 3/2/2/3 to grow with a name.
  The script also writes the `"sides": "tile"` flags and the content insets,
  and is run after any render of the kit (`ui_panels_blend.py` rewrites
  `slices.json` from the drawn kit's rows).
- **Where the X stands.** Inside the frame at the inset (13, 13 from the
  top-right corner). The lintel stays pegged on the frame's top edge as
  before; its row now reserves the X's height, so the first line under it
  starts at inset + 16 + 2 = 31 native px, clear of the X. Panels are about
  11 px taller for it.
- **Tiled sides** are the pieces whose side strip measured 10 or more native
  px off plain: the frame, the lintel, the map frame, the bar, the hovered
  stone and oak plaques and the disabled oak plaque.
- **No slice below its piece** is held by one kit system
  (`hold_slice_minimums`) for every node, not a rule each screen keeps.
- **Lists that outgrow a 450 px window** (the forge, the campfire, the
  breeding body) scroll with the wheel through the existing
  `menu::WheelScrolls`; the talk screen's scroll bar on them waits for the
  panel builder.
- **Keys in a line** are `{key:<act>}`, filled with the bound key's name
  from the binding table; drawing it as the stone glyph inline is still
  open (the body font's `Text` cannot hold an image).

## 10. The cross-marks at the frame's corners (owner, 2026-12-04)

The owner, on a picture of the stone frame: "you still have the ugly lines
breaking up the stone frame", "and its all messy looking", then "you can just
improve the ui and render as html", "then fix it in engine". Then, on a close
crop of the frame's bottom-right corner with two marks circled, "these lines
need to go", and the correction that sets the scope: "not the frame design, I
like the frame design", and "DO NOT CHANGE ANYTHING ELSE ON THE FRAME".

So the frame's design, colours, bevels, grooves, iron corner brackets, size,
slice, inset and tile flag all stay as they are. Only the circled marks go.

### 10.1 What the marks are (measured off the PNGs)

Two things in the art script draw a short dark line across the moulding a
little way in from a corner, where the corner slice meets its side:

- **The quoin joints** (`ui_panels_blend.py`, `r_frame`): a 0.8 native px
  cut, 0.5 deep, painted the stone's darkest step, at native 12.5 and 35.5
  on both axes, across the moulding (`d < 7.6`), in each corner. In the
  8x render they are render columns 95 to 104 and 279 to 288 (rows, on the
  side bands): mean luminance 22 to 37 against 53 to 56 either side, on the
  top band; 9 to 19 against 72 to 92 on the right band, where the cut's
  wall falls in shadow. These are the circled marks: on the right side
  "a short dark horizontal line crossing the vertical moulding grooves", on
  the bottom "a short dark vertical line crossing the horizontal ones".
- **The step where a corner meets its side** (`Field.tex`): a stretching
  band's surface texture varies only across the band, the corner's ramps
  from the band's to its own, but the ramp starts from a flat 0.5 instead of
  the band's value. So the rough relief steps on the slice line, and Cycles
  draws the step as a one-to-three texel line: on the stone frame's right
  band render row 272 is luminance 51 against 75 above it, next to the
  joint, so the two read as one mark at the corner; on every stone plaque
  (idle, hover, pressed, disabled, focus) rows 112 to 114 at the
  bottom-right corner are 7 to 30 against 82 to 89, with a matching column
  at 320 across the lower groove; on the stone tooltip the same at its
  bottom-right. Light comes from the upper left, so the step shows dark on
  the bottom and right and pale on the top and left.

Everything else at a join is the design and stays: the parallel moulding
grooves, the mitre, the brackets and studs, the lintel's end notches (a
board's ends, between its lines, not across them).

### 10.2 The fix

At the source and in the committed art:
1. `ui_panels_blend.py`: `r_frame` loses the quoin joints, and `Field.tex`
   ramps a corner's base from the band it borders (weighted by the distance
   to each band), so a re-render draws no step. Blender is not on the cloud
   container, so this waits for the next render of the kit.
2. `ui_kit_finish.py` heals the committed pieces now, from the raw render in
   `docs/mockups/ui/rendered/hires/` (so running it again changes nothing):
   each mark is a strip along its side, and every texel in it is the linear
   blend, along the side, of the texels just outside the strip, so the
   grooves and the bevel run straight through. On the frame the strip runs
   from outside the joint to the slice line, across the moulding only
   (render 0 to 76 from the outer edge). On the other pieces, a slice line
   whose first corner line is more than 12 levels off the band beside it is
   healed over four texels on the corner's side.
3. Nothing else changes: the same sizes, slices, insets and tile flags, no
   code. The healed pieces are diffed against the committed ones and every
   changed texel must lie in a mark's strip (`docs/screenshots/ui-cleanup/`,
   the diff images and counts), and each piece is laid out at 60 x 40,
   200 x 110 and 600 x 300 native and its joints looked at 4x before it
   ships.
4. The UI mockup (M29, `docs/mockups/ui.html`) gets a tab with the game's
   screens laid out from the healed pieces at UI scale 2: the pack with its
   craft panel, the goals tracker, the workbench, the pause menu and a key
   prompt.

### 10.3 As built (2026-12-04, a cloud session)

- **Healed** by `ui_kit_finish.py` (texels changed of the 8x piece; every
  one inside a mark's strip, alpha untouched): the stone frame 10193, all
  in its eight joint strips (0 outside); the stone plaques idle 964, hover
  1202, pressed 972, disabled 244, focus 958; the tooltip 353; the lintel
  568 (its bottom corners, where the band meets the corner, not its end
  notches); the compass 279; the shut oak tab 435. The closes and key caps
  are cut from parts of the plaques the heal does not touch, and are
  unchanged. The oak frame, the oak plaques, the map frame and the bar had
  no mark by the measure (their joins differ from their bands because the
  design does there: grain, the channel's ends, the rock blocks), and are
  unchanged.
- **Checked** with `tools/art/ui_slice_check.py`, which bakes each piece
  for UI scale 2 as `ui_kit::bake` does and lays it out at 60 x 40,
  200 x 110 and 600 x 300 native as the slicer does: the corners of every
  sliced piece at 4x, and the changed texels of each healed piece, are in
  `docs/screenshots/ui-cleanup/joints/` (`diff.txt` holds the counts). The
  frame's grooves and bevel now run unbroken into each corner at every
  size; the brackets, studs, grooves and mitres are as they were.
- **The source** (`ui_panels_blend.py`): the quoin joints are gone from
  `r_frame` and `Field.tex` ramps a corner from its bands. Not re-rendered
  (no Blender here): the committed pieces are the old render healed.
- **Found while laying out the pack**: since the title board began
  reserving the close's height (1.1), its row takes 16 px in a column
  where the craft panel's foot still counted 5, so the craft row covered
  the last recipe by 5 px and the panel was 11 px short. The foot and
  `craft::column_height` now count `menu::TITLE_ROW` (the close's height,
  pinned by `the_title_row_takes_the_close_height`).
- **The mockup**: M29's Screens tab (version 2), drawn from these pieces;
  `docs/screenshots/ui-cleanup/screens-*-1440.png` and `-430.png`.

## 11. Stone title boards on the stone panels (owner, 2026-12-04)

The owner, on the PACK and CRAFT boards over the pack's panels: "these need
to be stone themed". The title board (`lintel`, 40 x 16, slice 5/9) is one
piece, carved oak, and `menu::title_board` hangs it on every panel, the
stone ones in play (pack, craft, growth tree, stations) and the timber
menus out of play (pause, settings, worlds, join) alike.

The plan, keeping the board's shape, size, slices and carving:

- the wood board becomes the oak set's piece, `oak/lintel` (same art, same
  slices.json row); the timber menus keep it;
- `stone/lintel` is the same board recoloured into the kit's STONE ramp by
  luminance (each texel's place between the WOOD ramp's darkest and lightest
  mapped onto the STONE ramp), by `tools/art/ui_kit_finish.py`, so the two
  never drift: the wood board is the source and the stone one is made from
  it on every run;
- `title_board` takes the panel's set: a stone panel gets the stone board,
  a timber menu the oak board. The title stays cut in `OAK_LABEL`'s near
  black on both: the stone board's face is light (the STONE ramp's upper
  steps), where white would read at about 2.4:1 and the dark cut at over 7.

Nothing else on the frames changes.

## 12. The close on the frame's corner (owner, 2026-12-05)

The owner, on the game's pack and craft capture with the X inside the
craft frame's top-right corner: "Why not just put the x on the corner?".
The close moves onto the frame's corner: its 16 px square stands 3 native
px past the frame's top and right edges, over the corner of the moulding
(`ui_kit::CLOSE_OUT`), on every panel that has one. Design 1.1's place on
the inset is replaced; the piece, its states and what it does are not.

The owner, on the capture with the X 3 px out: "it sticks out a bit much,
can you nudge it in a bit more". `CLOSE_OUT` is 1 native px (2 screen px at
UI scale 2).

## 13. Scroll grooves stood on end (owner, 2026-12-05)

The owner, on the WORLDS screen: "scroll bar got screwed". The groove stood
as a tall dark strip past the panel's right edge, a small cap at its top.

Traced:

- The groove was the stone `slider-track` (a lying piece, 32 x 8, slice 3)
  drawn straight into an 8 px wide, list-tall node. Design 1.2 B's
  `hold_slice_minimums` holds every sliced node at least its piece's size,
  so the node was widened from 8 to 32 px and pushed out past the frame.
- A lying piece stretched upright draws its long side as a flat dark box:
  the end caps sit at the left and right, not at the top and bottom, so
  only the top slice row read as a "cap".
- The worlds list (`overflow: scroll_y`) kept its rows' min-content width,
  so nothing shrank to leave the groove room inside the frame.

The rule: a lying kit piece used upright is stood on end, never stretched.
`ui_kit::on_end` spawns it as the groove's first child, absolutely placed,
laid out as long as its parent is tall (`on_end_box`) and turned a quarter
round its middle; `stand_on_end` keeps it the parent's length each frame.
Its corners stay at native size at the kit's whole-number scale, and the
parent (the clickable groove) carries no image, so no minimum widens it.
The worlds list takes `flex_basis: 0, min_width: 0`, so the groove sits
inside the frame beside it at the list's height.

Every vertical scroll groove takes it: the worlds list (`menu.rs`), the
guide's panes (`guide.rs`) and the talk lists' bar (`scroll_list::bar`).
The pump house's upright gauge has the same fault and is left to its own
rework in progress (`vehicle-yards` 17).

The grip stays the oak `slider-knob` at its native 9 x 13, its top as far
down as the list is scrolled. A grip that grows with the shown share would
stretch an unsliced piece off the whole-number scale; it waits for a sliced
grip piece (recommendation taken, ask only with screenshots).

Two worlds of one name: copied saves keep the name they were saved under
(`saves/yard-cp`, `yard-cp-night19`, `yard-cp-ckpt-2` all read YARD-CP).
A row whose name another row shares shows its folder beside its date and
mode; no save is renamed.
