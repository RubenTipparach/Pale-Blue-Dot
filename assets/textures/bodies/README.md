# Aubade's bodies

`map_<id>.png` (128 x 64, equirectangular, Sweaft-64 palette, sampled nearest): one map for each body of
`assets/config/aubade.ron` that has no ground of its own. They are placeholders: byte-identical copies of
M1's maps in `docs/mockups/planets/`, drawn by `tools/art/planets_art.py` and
`tools/art/star_systems_art.py` (Chloe, Walter, Boota and Catsby since 2026-12-01). Redraw them there
and copy them here; the game draws each as a basic sphere (`intro-cutscene` design 23c).

A world the engine draws up close (Tenebris, and Sequoia, Necromoria, Solaria and Metropoline on the
intro's voyage) has no map here: from afar it is drawn in a map baked at run time from its own generator,
tilesets and water (`crates/pbd-app/src/desktop/body_albedo.rs`, `intro-cutscene` design 31; owner,
2026-12-03: "Pixel art is placeholders only"). A catalog row names its generator (`generator: Some(..)`).
Metropoline's lit night side from afar is baked at run time too (`body_albedo::bake_night`, `intro-cutscene` design 52).
