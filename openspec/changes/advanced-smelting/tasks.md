# Tasks

## 1. The mockup

- [x] 1.1 M20's Smelting tab (version 8, https://claude.ai/artifact/JSsYHdcAh1Luhn9poMhGWC#smelting): the stations in 3D at work, day and night, the pipeline flow and the recipe table. Verify: published to M20's link, on the tracker; day and night screenshots in `docs/screenshots/mockup-smelting/`.
- [x] 1.3 M20 Smelting tab, the steel ladder (version 9) (design 1): the coke oven and blast furnace, then the advanced blast furnace and the rolling mill on a hydro dam's power line, steel bar and plate, and the coal plant they open. Verify: republished to M20's link, on the tracker; screenshots in `docs/screenshots/mockup-smelting/`.
- [x] 1.2 The owner's review of the tab: approved (owner, 2026-12-03: "I'm approving all those stations", "build them", "ONLY THE ONES RELEVANT TO balloons and boats", "under smelting"). Verify: the stage in `mockup-work.md`.

## 2. The game (after approval)

- [x] 2.1 The stations balloons and boats need (owner, 2026-12-03), from design 1 and 3, as station blocks with their recipes: the coke oven (coke), the blast furnace (steel ingot), the advanced blast furnace (a charge of 8 steel ingots, powered), the rolling mill (steel bar and plate, powered), the glass kiln (glass), the loom (cloth) and the tar kiln (tar). Not now: the wire drawer, rubber, the control board, the electrolyser, hydrogen, the gas well and helium. Verify: the station, recipe, goods and locale tests.
- [x] 2.1a The goods coke, steel ingot, steel bar, steel plate, glass, cloth and tar, appended to `GOODS`, with 16 px icons drawn by a committed script in `tools/art/` and their manifest rows. Verify: the goods table test; the icons' palette check.
- [x] 2.1b The advanced blast furnace and the rolling mill run only on power from the line, as the early grid's appliances do; hydro power in the game today is the water mill (`early-power`), so the mill runs from a water mill's line until a hydro dam is its own structure (recommendation taken, ask only with screenshots). With no power they take no job and say so. Verify: a core test that an unpowered mill refuses and a powered one rolls.
- [x] 2.1c Each station is a recipe to make it (its block) at the workbench or forge, from materials the game has. Verify: the recipe book test.
- [ ] 2.1d Their blocks' look in the world: baked models or block art like the forge's and the grinder's. For the desktop session's playtest: how they look in the game.
  - [x] 2.1d.1 The models baked by `tools/art/smelting_props.py` (`assets/models/props/smelting_props.glb`), in settlement textures, placed on their cells by `desktop::smelting` lit as the terrain is. Verify: `the_smelting_models_are_baked_textured_and_smooth`; the bake's `--check`.
  - [ ] 2.1d.2 How they look in the game, by day and at night, and the panels in use: for the desktop session's playtest.
- [ ] 2.2 The hot air balloon (design 4). Verify: written up with its own mockup step in `vehicle-yards`.
- [ ] 2.3 The electrolyser and hydrogen; helium pockets and the gas well. Verify: written up with their mockup.
- [x] 2.4 Rung 2 on a shaft (owner, 2026-12-04: "no electrical stuff yet, still mechanical"): the rolling mill and the advanced blast furnace are shaft consumers and their recipes take no motor; one a save has on a line still runs from it. Built and tested in `steam-and-coal-power` (design 7, tasks 2.5 and 3.2), which replaces 2.1b's "only on power from the line".
