# Tasks: civil-works

Phase 4a, civil engineering. Section 1 is this write-up and the mockup; the
rest waits for the owner to look at M6's Civil works tab and ask for the
build (CLAUDE.md, "Write it up before touching code").

## 1. The write-up and the mockup

- [x] 1.1 This change: proposal, design, tasks and the `world/civil-works`
      spec delta; `openspec validate --all` passes.
- [x] 1.2 M6 version 4: the Civil works tab (`#civil`) in
      `docs/mockups/building.html`, its code in
      `docs/mockups/building/civil.js`: the river valley, the stone bridge
      by build stage, the culvert, the retaining wall, the well, the mill
      race with its head gate, the blueprint panel, day and night; the
      renderer made when the tab first opens and stopped when it is hidden;
      the notes in the info modal.
- [x] 1.3 The bill's icons: gravel and the mallet copied byte-identical
      from `assets/items/goods/` into `docs/mockups/building/game/items/`;
      the dressed stone and mortar stand-ins copied from M33's
      (`tools/art/infrastructure_icons.py`) into
      `docs/mockups/building/civil/`.
- [x] 1.4 Screenshots in `docs/screenshots/civil-works/`: every build
      stage, day and night, the race shut, phone width (headless Chromium,
      software rendering, in a cloud session; no frame times taken).
- [x] 1.5 `infrastructure-missions` design: a pointer to this change at its
      end.
- [ ] 1.6 Published (the owner's session), the tracker's M6 row and
      `mockup-work.md`, and questions C1 to C6 in the survey with the
      screenshots.

## 2. Core (`pbd-core`), waits on a request

- [ ] 2.1 `civil::plan`: the civil plan's pieces (design 1) in cells and
      layers, charted at an origin, a turn and a datum, or along stakes;
      a test that every preset charts at all six turns to the same pieces
      turned.
- [ ] 2.2 Measure what an older build does with an unknown material code in
      the edit log, and pin it with a test, before any material lands
      (design 14).
- [ ] 2.3 Materials `DressedStone`, `Rubble`, `Gate` and the soffit shape
      bit; a placed one keeps its material (`world/editing`).
- [ ] 2.4 The works' rules (design 4 to 11): the water table, the wall's
      footing and cut, the bridge's fit and span limits, the race's grade
      from `liquid::DROP_BOOST`, the culvert's depth, the ferry's reach;
      a test per refusal with its reason.
- [ ] 2.5 The site machinery made generic over the piece (`building::site`'s
      diff, progress, removal, temporary works), with the house site's tests
      unchanged.
- [ ] 2.6 The race opened and shut by the water rule, end to end in a test:
      water reaches the wheel pit and the tail, and dries when shut.
- [ ] 2.7 The `civil-site` record (schema 1); built derived; an old save
      opens unchanged (a digest test of a saved world before and after).

## 3. The game (`pbd-app`), waits on a request

- [ ] 3.1 The planner's Civil list and the stakes' civil ghost.
- [ ] 3.2 The arch soffit and the culvert cover in the mesher, the ashlar
      courses along the curve.
- [ ] 3.3 Baked models: the windlass, the water wheel, the bollard, the
      ferry raft, in `assets/models/` by a bake script in `tools/art/`.
- [ ] 3.4 The rope span, the centring, the gate's F, the well's bucket, the
      ferry's pull; `LitByField` and `LitLikeTerrain` on every root.
- [ ] 3.5 Locale keys under `civil.*` (design 12).
- [ ] 3.6 The water mill reads a falling cell as full flow (design 9), in
      `early-power`'s build.
- [ ] 3.7 Unit and app tests; `openspec validate --all`, fmt, clippy.
- [ ] 3.8 For the desktop session's playtest: build each work in a planned
      world, by day and at night, and the race turning a mill.
