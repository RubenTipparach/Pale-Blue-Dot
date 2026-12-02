# Tenebris JS rocket parts

Copied byte for byte from [RubenTipparach/tenebris](https://github.com/RubenTipparach/tenebris) at `cc4dac54a5b1b3bc2dc6146e86f2344310a7df94` (MIT) by `tools/art/tenebris_ship_art.py`:

- `command_module.png`: `public/textures/rocket_parts/command_module.png`
- `command_module_face.png`: `public/textures/rocket_parts/command_module_face.png`
- `medium_fuel_tank.png`: `public/textures/rocket_parts/medium_fuel_tank.png`
- `medium_fuel_tank_face.png`: `public/textures/rocket_parts/medium_fuel_tank_face.png`
- `medium_engine.png`: `public/textures/rocket_parts/medium_engine.png`
- `medium_engine_face.png`: `public/textures/rocket_parts/medium_engine_face.png`
- `fuel_tank_mk2.png`: `public/textures/rocket_parts/fuel_tank_mk2.png`
- `fuel_tank_mk3.png`: `public/textures/rocket_parts/fuel_tank_mk3.png`
- `large_fuel_tank.png`: `public/textures/rocket_parts/large_fuel_tank.png`
- `cryo_tank.png`: `public/textures/rocket_parts/cryo_tank.png`
- `cargo_bay.png`: `public/textures/rocket_parts/cargo_bay.png`
- `cargo_bay_mk2.png`: `public/textures/rocket_parts/cargo_bay_mk2.png`
- `cargo_bay_mk3.png`: `public/textures/rocket_parts/cargo_bay_mk3.png`
- `large_cargo_bay.png`: `public/textures/rocket_parts/large_cargo_bay.png`
- `reactor_core.png`: `public/textures/rocket_parts/reactor_core.png`
- `compact_reactor_core.png`: `public/textures/rocket_parts/compact_reactor_core.png`
- `stage_separator.png`: `public/textures/rocket_parts/stage_separator.png`
- `vacuum_engine.png`: `public/textures/rocket_parts/vacuum_engine.png`
- `nuclear_thermal_engine.png`: `public/textures/rocket_parts/nuclear_thermal_engine.png`
- `nuclear_pulse_drive.png`: `public/textures/rocket_parts/nuclear_pulse_drive.png`
- `gas_core_engine.png`: `public/textures/rocket_parts/gas_core_engine.png`
- `ion_drive.png`: `public/textures/rocket_parts/ion_drive.png`
- `ion_thruster.png`: `public/textures/rocket_parts/ion_thruster.png`
- `fusion_drive.png`: `public/textures/rocket_parts/fusion_drive.png`
- `fusion_torch.png`: `public/textures/rocket_parts/fusion_torch.png`
- `fission_fragment_drive.png`: `public/textures/rocket_parts/fission_fragment_drive.png`
- `launch_tower.png`: `public/textures/technology/launch_tower.png`
- `launch_tower_face.png`: `public/textures/technology/launch_tower_face.png`

Made here by the same script:

- `nose_module.png`: `command_module.png` with its blue window painted in the hull's panel grey.
- `models.js`: `public/models/command_module.obj`, `medium_fuel_tank.obj` and `medium_rocket_nozzlel.obj` as triangle lists with their own UVs and normals, and two new command modules baked as six-sided lofts: `cupola` (six glass panes) and `soyuz` (a descent module under an orbital module); and the two-to-one pieces: `tall_tank` (6 m, the medium tank's layout, panel rows repeated) and `collar` (4 m of the command module's panel band); and the 6 m command modules: `body3` (3 m of the command module's band) under `cone` or `cone_plain` (3 m, drawn on `command_cone.png`), `cupola_tall` (3 m of glass) and `soyuz_tall` (6 m).
- `command_cone.png`: the 3 m cone's trapezoid tiles drawn in Tenebris's way, with Tenebris's own top cap pasted in.
- `cupola_module.png`, `soyuz_module.png`: their 64 px sheets, drawn in the command module's palette.
