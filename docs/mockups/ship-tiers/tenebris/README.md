# Tenebris JS rocket parts

Copied byte for byte from [RubenTipparach/tenebris](https://github.com/RubenTipparach/tenebris) at `ef9865166349c7a3c4ae09acdd20640daf85b4fd` (MIT) by `tools/art/tenebris_ship_art.py`:

- `command_module.png`: `public/textures/rocket_parts/command_module.png`
- `command_module_face.png`: `public/textures/rocket_parts/command_module_face.png`
- `medium_fuel_tank.png`: `public/textures/rocket_parts/medium_fuel_tank.png`
- `medium_fuel_tank_face.png`: `public/textures/rocket_parts/medium_fuel_tank_face.png`
- `medium_engine.png`: `public/textures/rocket_parts/medium_engine.png`
- `medium_engine_face.png`: `public/textures/rocket_parts/medium_engine_face.png`
- `launch_tower.png`: `public/textures/technology/launch_tower.png`
- `launch_tower_face.png`: `public/textures/technology/launch_tower_face.png`

Made here by the same script:

- `nose_module.png`: `command_module.png` with its blue window painted in the hull's panel grey.
- `models.js`: `public/models/command_module.obj`, `medium_fuel_tank.obj` and `medium_rocket_nozzlel.obj` as triangle lists with their own UVs and normals, and two new command modules baked as six-sided lofts: `cupola` (six glass panes) and `soyuz` (a descent module under an orbital module).
- `cupola_module.png`, `soyuz_module.png`: their 64 px sheets, drawn in the command module's palette.
