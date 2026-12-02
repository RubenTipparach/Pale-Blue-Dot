# Tasks

- [x] 1. Measure the needle tile's tones and the pine's leaf normals and
      AO against the oak and birch; write this change
- [x] 2. Mockup before game code (CLAUDE.md: a look change is the owner's,
      with screenshots): pines and a birch, today against proposed (A to
      D, and E as a toggle), by day, at twilight and at night with a lamp,
      running the game's leaf terms; on the tracker (M13 version 7, the
      Conifers tab, `#conifers`; the needle tile by `tools/art/needles_ramp.py`)
- [x] 3. The owner approves the mockup (approved means build): approved
      for build on M13's Conifers tab, version 7 (owner, 2026-12-02:
      "Approved"), with the tab's default tunables
- [x] 4. A: pine and krummholz cards bent outward from the crown axis; a
      `tree_kit` test that the pine's mean outward normal is at least the
      oak's
- [x] 5. B: crown occlusion in leaf `ao`; a test that inner and lower
      cards are darker; re-measure the impostor brightness match
- [x] 6. C: needle ramp tile from a committed `tools/art/` script, with its
      manifest row; a test of its luminance spread
- [x] 7. D: per-tree value and hue shift on evergreen leaves
- [x] 8. fmt, clippy, the tree and shader tests, `openspec validate --all`
- [ ] 9. Screenshots of a snowy conifer forest at twilight, before and
      after: for the desktop session's playtest, on a GPU. A lavapipe pair
      was taken in the cloud on the owner's ask ("Get in game screenshot",
      2026-12-02): `docs/screenshots/conifer-shading/game-*-twilight.jpg`
- [ ] 11. The in-game look check of A to D on a GPU (crown sides, inside,
      tips, a stand's variety, branch snow, near to mid to far match): for
      the desktop session's playtest
- [ ] 10. Frame cost on the desktop (`perf_suite.py`); not measurable in
      the cloud session
