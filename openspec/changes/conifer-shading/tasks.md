# Tasks

- [x] 1. Measure the needle tile's tones and the pine's leaf normals and
      AO against the oak and birch; write this change
- [x] 2. Mockup before game code (CLAUDE.md: a look change is the owner's,
      with screenshots): pines and a birch, today against proposed (A to
      D, and E as a toggle), by day, at twilight and at night with a lamp,
      running the game's leaf terms; on the tracker (M13 version 7, the
      Conifers tab, `#conifers`; the needle tile by `tools/art/needles_ramp.py`)
- [ ] 3. The owner approves the mockup (approved means build)
- [ ] 4. A: pine and krummholz cards bent outward from the crown axis; a
      `tree_kit` test that the pine's mean outward normal is at least the
      oak's
- [ ] 5. B: crown occlusion in leaf `ao`; a test that inner and lower
      cards are darker; re-measure the impostor brightness match
- [ ] 6. C: needle ramp tile from a committed `tools/art/` script, with its
      manifest row; a test of its luminance spread
- [ ] 7. D: per-tree value and hue shift on evergreen leaves
- [ ] 8. fmt, clippy, the tree and shader tests, `openspec validate --all`
- [ ] 9. Screenshots of a snowy conifer forest at twilight, before and
      after: for the desktop session's playtest
- [ ] 10. Frame cost on the desktop (`perf_suite.py`); not measurable in
      the cloud session
