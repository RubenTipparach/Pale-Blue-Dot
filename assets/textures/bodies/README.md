# Aubade's bodies

`map_<id>.png` (128 x 64, equirectangular, Sweaft-64 palette, sampled nearest): one map for each body of
`assets/config/aubade.ron` but Tenebris, whose ground is the game's own terrain. Byte-identical copies of
M1's maps in `docs/mockups/planets/`, drawn by `tools/art/planets_art.py` and
`tools/art/star_systems_art.py` (Chloe, Walter, Boota and Catsby since 2026-12-01). Redraw them there
and copy them here; the game draws each as a basic sphere (`intro-cutscene` design 23c).

`map_home.png` (Tenebris) and `map_<world>_v1.png` (Sequoia, Necromoria, Solaria, Metropoline) are made
from the worlds' own generators by `tools/art/world_maps.py` (`intro-cutscene` design 23t): the sphere
seen from afar is the planet the engine draws up close. Sequoia's catalog row names `sequoia_v1`.
