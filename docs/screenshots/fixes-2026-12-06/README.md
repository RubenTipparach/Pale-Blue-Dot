# The fixes of 2026-12-05/06: stills in the game

The owner: "when fixes done, launch game via playtest mode and get screenshots
of all fixes". Taken 2026-12-06 on the M4 Max Mac (its GPU, Metal), the `fast`
build of `claude/phase-2-1` at `8a6755db` plus the two capture instruments
below, 2880 x 1800, saved at 1920 wide, JPEG quality 85. The normal renderer
and HUD; `--no-readout` hides the debug readout (it shows only in
`01-bench-new-world-locked.jpg`). Fixed-step `--capture` runs on new worlds
unless marked *real time*. They show the look, not how smoothly it runs.

Contact sheets: `contact-sheet-1.jpg` to `contact-sheet-6.jpg`, six stills a
page, each labelled.

`C` below is `--walk --spawn fields --weather-at 1800 --time 10 --no-readout`
on a new `--world`. A run with `--generator` has no `--world` (memory only).

## Two instruments added for these stills (measurement only)

- `PBD_YARD_SHOT=panel:<frame>` opens the first finished rail yard's panel,
  as F at its door does; `car:<code>:<frame>` puts that car's goods (and one
  of its good, so the lock rule's holding clause opens the recipe) in the pack
  and 20 frames later asks the panel's Build for it
  (`desktop/rail_yard.rs`; `land-transport` task 3.27).
- `PBD_WATER_SHOT=hand:<frame>:<press>` sows the wheat as the other variants
  do but leaves the hand empty, so F shows a growing crop's hint
  (`desktop/water_shot.rs`; `crop-water` design 10).

## The stills

| file | command | what it shows |
| --- | --- | --- |
| `01-bench-new-world-locked.jpg` | `C` minus `--no-readout`, `--yaw 270 --pitch -25 --craft bench 4 --frames 200` | 1. A new world's workbench: every recipe a mission leads to is a silhouette; the picked iron pickaxe says LOCKED. |
| `01-bench-after-missions.jpg` | `C --yaw 270 --pitch -25 --missions 45 --craft bench 4 --frames 400` | 1. After the scripted starter steps: stone pick, shovel and rod open in the top row, the rest still locked. The panel's words are missing (see below). |
| `02-rail-yard-planner.jpg` | `PBD_PLAN_SHOT=give,planner:rail-yard,size:0` `C --frames 150` | 2. The `rail-yard` preset (3 x 2) in the building planner, RAIL YARD in the presets list. The instrument opens it directly; in play it lists after the `track` mission. |
| `02-rail-yard-finished-spur.jpg` | `PBD_PLAN_SHOT=give,site:rail-yard,size:0,build:999,view,dist:28,tilt:35` `C --frames 300` | 2. The yard set out and all 27 pieces struck; on the frame it finished it laid its 8-cell spur out of the door (log: "yard 1 laid its track 1 of 8 cells"). |
| `02-rail-yard-panel.jpg` | as above without `view`, plus `PBD_YARD_SHOT=panel:200` | 2. The yard's panel under RAIL YARD: wagon, coach and tank engine, locked on a new world. The plaque's BUILD word, the name and the counts are missing (see below). |
| `02-rail-yard-engine-on-spur.jpg` | the finished-yard command plus `PBD_YARD_SHOT=car:tank-engine:150 --frames 320` | 2. Build at the yard set a tank engine on the spur at the door ("rail: yard 1 built a tank-engine as car 7"). |
| `03-pack-craft-label.jpg` | `C --pitch -10 --craft pack-pick --frames 200` | 3. CRAFT on the pack's craft panel with planks picked. |
| `03-bench-craft-label-missing.jpg` | `C --yaw 270 --pitch -25 --craft bench 4 --frames 300` | 3. **Fault**: the workbench panel's plaque (CRAFT/LOCKED), the recipe's name and the input counts are blank. |
| `04-missions-fishing-bait.jpg` | `C --menu missions --missions 45 --tree-select bait --frames 150` | 4. The Fishing branch: Make a fishing rod, then Dig for bait (one objective, "Dig up bait 0/3"), then Go fishing; the "1 · FISHING" plaque fits its words. |
| `04-missions-water-with-a-can.jpg` | the same, `--tree-select watering-can` | 4. Farming's new "Water with a can" (make a can, water crops with it 0/3), after Water the field. |
| `04-missions-fit.jpg` | the same, `--tree-select fit` | 4. The whole tree fitted to the screen. |
| `05-crop-hint-ripe-in-hours.jpg` | `PBD_WATER_SHOT=hand:100:130` `C --frames 160` | 5. F on wheat sown 3 h ago, never watered, empty hand: "WHEAT: RIPE IN 54 GAME HOURS" under "CHECK WHEAT". |
| `06-chili-owner-spot-planted.jpg` | `--walk --at 13.910 7.611 --pitch -45 --time 10 --hold-pointer --hold chili-seed --farm 5 --generator 17 --no-readout --frames 240` | 6. The owner's swamp plot: "PLANTED CHILI". |
| `06-chili-fields-refused.jpg` | the same at `--at 23.7034 -0.7026` | 6. Temperate fields: "NEEDS A HOT CLIMATE". |
| `07-bucket-full-in-right-hand.jpg` | `PBD_WATER_SHOT=full:100` `C --frames 160` | 7. A bucket of water in the right hand, the arm from the bottom right; "WATER WHEAT 10 OF 10 LEFT". |
| `07-bucket-empty-prompt.jpg` | `PBD_WATER_SHOT=empty:100` | 7. The empty bucket: "WATER WHEAT  THE BUCKET IS EMPTY". |
| `07-bucket-watered.jpg` | `PBD_WATER_SHOT=full:100:130` | 7. F with the full bucket: "9 OF 10 LEFT", "WATERED WHEAT". |
| `07-can-watering.jpg` | `PBD_WATER_SHOT=fullcan:100:130` | 7. The full watering can, F: "9 OF 10 LEFT", "WATERED WHEAT". |
| `08-torch-left-pickaxe-mining-night.jpg` | `PBD_WATER_SHOT=torch:100 --walk --spawn fields --weather-at 1800 --time 22 --no-readout --tool pickaxe --break 30 --frames 260` | 8. 22:00: a torch in the left hand, the pickaxe in the right digging a pit with the left button held. |
| `09-first-workbench.jpg` ... `09-walked-through-benches.jpg` | *real time*: `--showcase bench-place-check --hold block:workbench --showcase-stills <dir> --no-readout` | 9. The first bench set down; the second aimed at the grass beside it and placed beside it (log: "PLACE past the Workbench ... ok"); the two side by side; after walking through them, looking back. |
| `10-campfire-pit-day.jpg` | `--walk --spawn fields --weather-at 1800 --yaw 270 --pitch -28 --campfire 4 --time 10 --no-readout --frames 200` | 10. The placed campfire drawn as the camp's baked fire pit. |
| `10-campfire-pit-night.jpg` | the same, `--time 22` | 10. At night, its light on the ground round it. |
| `10-campfire-aimed-break-refused.jpg` | `C --yaw 270 --pitch -32 --campfire 3 --tool hand --break 2 --frames 260` | 10. The eye on the pit ("F OPEN CAMPFIRE") and the strike refused: "EMPTY THE CAMPFIRE FIRST" (the instrument cooks flatbread in it). |
| `11-reef-fish-under-water.jpg` | `--walk --at 13.832 9.921 --yaw 90 --pitch -20 --time 10 --rain 0 --generator 17 --no-readout --frames 240` | 11. The owner's beach: the reef fish are small specks under the surface over the reef; none above the water. |
| `12-river-mouth-owner-shore-g18.jpg` | `--walk --at 13.620 8.303 --yaw 315 --pitch 6 --generator 18 --time 11 --rain 0 --no-readout --frames 240` | 12. The owner's mouth on a new generator-18 world, from the shore. |
| `12-river-mouth-owner-above-g18.jpg` | `--fly --at 13.620 8.303 --height 45 --yaw 315 --pitch -50` (same rest) | 12. From 45 m: one fall with white water into a channel to the bay. |
| `12-river-mouth-b-rapids-above-g18.jpg` | `--fly --at 17.25 41.75 --height 45 --yaw 113 --pitch -50` (same rest) | 12. Mouth b: the rapids down the gorge, white water at the foot. |
| `13-intro-hold-space-hint.jpg` | *real time*: `PBD_INTRO_PRESS_AT=22 PBD_INTRO_SHOTS=<dir>,20,22.5,27 --intro` | 13. 22.5 s: "Hold Space to skip" in the bottom-right corner over the dialog bar's end. |
| `13-intro-cabin-console.jpg` | the same run, 27 s | 13. The cabin's console stations behind Zib and Quo, the hint gone. |
| `13-intro-warp-141s.jpg`, `13-intro-warp-143s.jpg` | *real time*: `PBD_INTRO_FROM=134 PBD_INTRO_SHOTS=<dir>,139,141,143,145 --intro` | 13. The jump to Metropoline: the tunnel in its colours, the glow blooming ahead of the saucer, the streaks. |

## After the fix: the station words (2026-12-06)

The missing words below were found and fixed (`starter-missions` design,
"The CRAFT word never goes missing"): the station layer was parked by
`ui_park` when its words were rebuilt, and Bevy's layout never attached the
new glyphs. Unparking now marks every child list under the screen changed.
Ten fresh capture runs of the `fast` build with the fix, each a new world,
the same commands as above:

| file | runs | what it shows |
| --- | --- | --- |
| `craft-label-contact-sheet.jpg` | all 10 | The craft row of every run: `--craft bench` x5 and `--craft bench-can` x3 (LOCKED, STONE PICK, the input counts), and the rail yard panel x2 (LOCKED, the counts, OPENS WITH: LAY A LINE). The word drew in 10 of 10. |
| `craft-label-counts-sheet.jpg` | 4 more, after the count fix | The craft row with each input's count given room (`starter-missions` "An input's count has room"): the workbench (6/3, 12/2), the can (12/4, 4/1), the rail yard twice (0/4, 491/12, 0/4, which before ran together as `0/194/12`). |
| `craft-label-bench-1.jpg` | bench, after the count fix | The whole workbench panel: LOCKED, the inputs' counts, the grid's counts. The line under the row, STONE PICK, is the queue's job (the instrument queues a stone pickaxe half made), not the picked recipe. |
| `craft-label-bench-can-1.jpg` | bench-can, after the count fix | The same on the watering can's recipe: 12/4, 4/1. |
| `craft-label-rail-yard-1.jpg` | yard, after the count fix | The rail yard panel (`PBD_PLAN_SHOT=give,site:rail-yard,size:0,build:999,dist:28,tilt:35 PBD_YARD_SHOT=panel:200`): LOCKED on a new world, 0/4, 491/12 and 0/4 apart, the line. |
| `craft-label-missions-under-tabs.jpg` | 1 | `--menu missions --missions 45 --tree-select bait`: the tree clipped below the tab band, "A chest" stops under the plaques instead of being drawn beneath them. |

## What these stills do not show, and what looks wrong

- **The station panels' words go missing (fix 3 is not holding in these
  runs).** On the workbench (`--craft bench`, `--craft bench-can`) the CRAFT
  or LOCKED plaque, the recipe's name and the input counts were blank in 6 of
  7 runs, with or without the debug readout; one run showed them
  (`01-bench-new-world-locked.jpg`). The rail yard's BUILD plaque was blank
  too. The hotbar's counts and every HUD line drew. The pack's own CRAFT
  (`03-pack-craft-label.jpg`) drew. Not proved here whether a player opening
  the bench with F sees the same: a scripted F (`PBD_KEY_SCRIPT=150:KeyF` at
  `--craft bench-view 2.5`) did not open the bench in a capture (no prompt
  showed). For the desktop playtest.
- **No workbench still with CRAFT on an open recipe**: the bench instrument
  picks the iron pickaxe, locked on these worlds, and its words drew blank.
- **Breaking the campfire**: the `--campfire` instrument cooks in it, so the
  strike is refused ("Empty the campfire first"); the pit gone and the item
  back is not shown.
- **Standing inside a workbench**: the showcase walks through the pair, but
  no frame is taken with the eye inside a bench.
- **The reef fish** read only as small specks at this distance; whether they
  sit at the right depth is better judged in play.
- The mission tree's "A chest" card scrolls under the tab bar
  (`04-missions-fishing-bait.jpg`, top left): the tab plaques overlap it.
