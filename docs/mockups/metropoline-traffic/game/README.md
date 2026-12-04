# M42's copies of the game's own files

Byte-identical copies, so the page shows the game's art (docs/mockups/ART-DIRECTION.md):

| File | Source |
| --- | --- |
| `metropoline_ships.glb`, `metropoline_ships.ron` | `assets/models/props/` (baked by `tools/art/metropoline_ships.py`) |
| `metro_ship.png`, `metro_ship_glow.png` | `assets/textures/settlement/` (the same script) |
| `metro_glass*.png`, `metro_hab*.png`, `metro_deck.png`, `metro_roof.png` | `assets/textures/settlement/` (`tools/art/metropoline_city_art.py`) |
| `metro_street.png`, `metro_street_glow.png` | `docs/mockups/intro-cutscene/game/` (`tools/art/metropoline_art.py`, M41's street) |

`metropoline_ships.gltf.json` is that `.glb` repacked as glTF JSON with its buffer inline (artifacts do not
serve `.glb`), the same meshes; the page loads it with three.js's GLTFLoader. Repack it when the ships are re-baked.

Everything else on the page (the new hulls and their textures, pad markings, lane lines, lamp pools)
is mockup-only and drawn by `../craft.js` and `../app.js`.
