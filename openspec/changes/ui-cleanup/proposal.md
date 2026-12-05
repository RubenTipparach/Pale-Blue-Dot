# Proposal: clean up the game's screens

## Why

**The owner, 2026-12-04: "Cool. Before we proceed with implementing I'd like
to focus on UI cleanup"**, and, asked which UI: **"Game's screens"**.

Then the owner's first three notes, the same day, verbatim:

> "A couple of things the x to close pack seems messy and out of place. 9 slice
> seems everywhere. The text on goals panel needs better padding so they don't
> overlap borders"

The kit is real (`crates/pbd-app/src/ui_kit.rs`, built by
`stone-and-wood-ui` section 1; `openspec/specs/interface-look`), and most
screens draw from it. But forty-odd UI files each lay their panel out by hand
on top of it: every panel picks its own padding (2 to 16 native px), its own
text sizes (VT323 at 8, 9, 10, 11 and 13 px), its own close (an X plaque, a
"Close" plaque, a "CLOSE" plaque, or none), its own way of drawing a key, and
its own height, fixed or grown. The three things the owner saw first are each
a symptom of that, and each has a cause that can be measured in the code and
the art (design 1):

1. **The pack's X** is a 48 x 22 button plaque squeezed to 18 x 22, which Bevy's
   slicer draws with its rims shrunk to three eighths of every other plaque's,
   hung 10 px outside whatever node it was spawned in (on the pack, the slot
   column, not the panel).
2. **"9 slice seems everywhere"** has four causes: every sliced piece of the
   kit carries an opaque one-native-pixel ring of the Blender render's
   background (measured: slate `#3f5263` round brown oak and blue stone); any
   node smaller than its piece gets fractional corners; the sides of pieces
   with detail in them are stretched, not tiled; and the baked rock panels,
   meant to be drawn whole, are stretched to whatever height a station needs.
3. **The goals panel** (the HUD mission tracker) pads its text 8 to 13 px inside
   a frame whose moulding and groove are 13 px deep on every side, and its lines
   never wrap.

## What changes

A write-up first, as CLAUDE.md asks; approved for build by the owner on
2026-12-04 ("I want you to send it").

- **The owner's three notes first**, each fixed once in the kit so every panel
  gets it (design 1, tasks 1 to 3): one close button, seamless 9-slices, and a
  content inset taken from the frame.
- **One panel builder** in the kit: frame, lintel, X, content inset and
  scroll, so a panel cannot pick its own padding or close (design 4.1).
- **One type scale, one spacing scale, one key glyph, one close behaviour**
  (design 4.2 to 4.6).
- **Every screen fits the smallest window it can be drawn in** (450 native
  px tall), or scrolls (design 4.7).
- **Game text** that breaks CLAUDE.md's rules (explaining colons, design
  references, keys typed into sentences) is rewritten plain (design 3.8).
- **An after-screenshot of every changed screen** from the desktop session,
  named, so the owner can review the new screens at once (tasks 0.3; the
  owner, 2026-12-04: "show me only new stuff. No comparison needed").

Every visual decision beyond the owner's words is a recommendation taken (ask
only with screenshots), and is marked so in the design. Anything that needs the
owner's eye is a task for the desktop session's screenshots, then the survey.

## What does not change

- The look the owner chose: smooth rock and stone in play, carved oak out of
  play, the kit's pixel font for labels, VT323 for body text
  (`interface-look`). This change makes the kit hold; it does not restyle it.
- Behaviour: keys, what each screen does, `MenuOpen` and the quiet screen of
  `menus-and-a-quiet-screen`. The one exception is the close: every panel with
  a lintel gets the same X and the same Esc, which some lack today (design 3.5).
- Saves: the UI holds no saved state.

## Impact

- `crates/pbd-app/src/ui_kit.rs` (the panel builder, the slicer, the bake's
  trim, a word-wrapping `KitText`, type and spacing tokens), and every screen in
  `crates/pbd-app/src/desktop/` moved onto it, one at a time.
- `assets/ui/` (the trimmed pieces; a small square close piece), drawn by
  `tools/art/ui_panels_blend.py`; `assets/locale/locale_en.yaml` (the lines
  in design 3.8).
- Tests: the kit's existing ones, plus a test per rule (design 5).
- Frame time: none expected (the same number of image nodes, or fewer). Not
  measurable from a cloud session; the owner's desktop runs `perf_suite.py`
  if a task moves it.
