# Tasks: hammers

## 1. The write-up and the mockup

- [x] 1.1 This change: proposal, design, the `player/hammers` delta, tasks;
      `openspec validate --all` passes.
- [x] 1.2 M36's Hammer tab (`tool-motion.html#hammer`): a timber house
      assembled piece by piece, nailing at the bench, the four tiers in the
      hand, today beside proposed, day and night by lantern, the stroke's
      and the rule's sliders and their RON.
- [x] 1.3 Screenshots in `docs/screenshots/hammers/` (Playwright Chromium,
      SwiftShader: software-rendered stills): each tier in hand, the
      stages, night, phone.
- [x] 1.4 `docs/mockups/mockup-work.md` (M36's row, the log) and the
      tracker's M36 card.
- [x] 1.5 Survey G25, G26, G27 with their screenshots.
- [ ] 1.6 Published to M36's link and the survey's (the parent session).
- [x] 1.7 The survey answers folded in (design 0): mallet for stone,
      hammer for wood, hexel tools, a noise fade-in and no nails or pegs.
- [x] 1.8 M36's Hammer tab redone to the answers: the hexel mallet and
      hammers, a stone work site for the mallet, the noise fade-in.
- [x] 1.9 The owner's approval of the redone Hammer tab for build (2026-11-29:
      "All hammering tools approved").
- [x] 1.10 M33's Town tab: the tools root and the wood and stone paths
      (version 14, approved 2026-11-29: "Mission tree looks good , approving").

## 2. The rule (pbd-core)

- [x] 2.1 `goods`: `stone-hammer`, `bronze-hammer`, `iron-hammer` (one to
      a stack, values 8, 30, 40), a `hammer_tier(good)` lookup with the
      mallet at tier 0, and `best_hammer(pack, wear)`; tests.
- [x] 2.2 `building::planner`: `hammer_strokes` and `first_stroke_s` in
      the tunables, validated; `strokes_for(piece, tier)`; a test pinning
      design 3's table.
- [x] 2.3 `recipes.ron`: the three recipes (design 9); the recipe test.
- [x] 2.4 The station queue: the carpenter's bench refuses a furniture job
      without a hammer (`Refused` with its reason); tests.
- [x] 2.5 Survival wear: `wear.hammer_uses`, the `hammer` map in the wear
      record (absent reads full), the spend on place, take-down and
      furniture, broken hammers, repair inputs; tests including an old
      save's wear record.

## 3. The game (pbd-app)

- [x] 3.1 `desktop::construction::strike`: the best hammer, strokes by
      tier, the first stroke at `first_stroke_s`, "Needs a hammer"; an app
      test on the schedule.
- [x] 3.2 Locale keys (design 14); `site.needs_mallet` kept, since the
      mallet still strikes stone pieces (design 0); the locale lint passes.
- [x] 3.3 Town tree: the tools root and the wood and stone paths (design 13); its
      test.
- [x] 3.4 The server's strike and the bench's check through the same core
      functions (design 15): the server strikes no site and queues no
      station in this build, so it counts `draw` only (As built); the
      protocol stays 6.
- [x] 3.5 `held`: the `hammer` block in `held.ron` with `validate`, the
      four-stage stroke on the site's schedule, the hammer drawn while F
      strikes a site; tests pinning the impacts on the stroke events and no
      pop on letting go.
- [ ] 3.6 Drawn striking at a running bench with F held (design 6), on the
      plank, no peg. Not built (As built).
- [x] 3.7 The site piece's noise cutaway fade-in from its stroke count
      (design 0), on the site material, lit as the terrain.
- [x] 3.8 Each piece row's `tool` (Mallet or Hammer) in
      `building_costs.ron` and "Needs a mallet" or "Needs a hammer" by it.

## 4. Art

- [x] 4.1 The mallet and three hammers as hexel tools (design 0): their
      hexes in `assets/models/held_tools.ron` from `tools/gen_held_tools.py`;
      looked at close up before use.
- [x] 4.2 `tools/art/hammer_icons.py`: three icons and the broken look,
      `goods.rs` rows, `PROVENANCE.md`.

## 5. Checks

- [x] 5.1 `cargo fmt`, clippy, `cargo test`, `openspec validate --all`
      (the one failure left is `fish::tests::the_baked_bodies_are_the_builders`,
      known and unrelated).
- [ ] 5.2 The stroke and the tiers in the game, by day and at night, and
      the noise fade-in on a struck piece, for the desktop session's
      playtest (not ticked from the cloud).
- [ ] 5.3 Frame cost on real hardware, for the desktop session (not
      measured in the cloud).
