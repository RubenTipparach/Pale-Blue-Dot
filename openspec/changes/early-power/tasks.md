# Tasks

Planning only. Nothing below the mockup starts until the owner asks for it
(CLAUDE.md, "Write it up before touching code").

## 0. The write-up and the mockup
- [x] 0.1 This change: the owner's words, the tree, the recipes, the mills,
      the lines, no batteries, the first appliances, `power.ron`'s shape.
- [x] 0.2 M33 version 10: the POWER tab (`#power`) and the MILLS tab
      (`#mills`, one lazy 3D view, lit at night, still until Turn); icons by
      `tools/art/early_power_icons.py`, sails and wheel textures by
      `tools/art/early_power_art.py`.
- [x] 0.3 Screenshots in `docs/screenshots/early-power/` (headless,
      SwiftShader, said so); the tracker's M33 card and roadmap step 4a
      updated in the repo.
- [ ] 0.4 The owner approves the mockup for build on the tracker.
- [ ] 0.5 The step's video, for the owner's batch.
- [x] 0.6 Design 13, how power works (2026-11-29): the network, the tick,
      supply, demand and the share, what the player sees, saves,
      multiplayer and the hand-over to M20; `power.ron` gains its `network`
      block and the two means; spec delta `specs/world/power/spec.md`.
- [x] 0.7 M20's EARLY GRID tab (`docs/mockups/industry.html#early-grid`):
      the valley, Day and Night, flow and wind, Shut sluice and Calm, the
      readout; screenshots in `docs/screenshots/early-automation/`
      (headless, software rendered).
- [ ] 0.8 The owner answers design 13.11 on the survey, with the EARLY GRID
      screenshots.

## 1. Data
- [ ] 1.1 `assets/config/power.ron` with its validation; a test that loads it
      and refuses a bad row.
- [ ] 1.2 The recipes of design 3 in `recipes.ron`, names in the locale file.
- [ ] 1.3 The Power branch of design 2 in `infrastructure_missions.ron`
      (`infrastructure-missions` task 3.5), not a file or record of its own.

## 2. Rules (`pbd-core`)
- [ ] 2.1 The windmill's wind share and rise rule; tests at 2, 5, 9 and 22 m/s.
- [ ] 2.2 The water mill's output from flow; the sluice.
- [ ] 2.3 The network: poles in reach, joins, supply and demand per tick, the
      share; a test that a shut sluice stops every appliance the same tick.
- [ ] 2.4 Joins and splits (design 13.2): a test that breaking the middle
      pole of a run gives two networks on the next tick, the one without a
      mill at share 0, and that the union-find gives the same ids whatever
      order the records were added in.
- [ ] 2.5 The share in twentieths and the worked example of design 13.5
      (6.0 kW for 7.0 kW is 0.85) as a test.
- [ ] 2.6 Station checkpoints (design 13.6): a job's progress across three
      share changes equals the integral, and a load with the checkpoint
      dropped recomputes the same progress from the records and the clock.
- [ ] 2.7 Server authority (design 13.9): clients get `(network, share)`
      and never publish one; an app test with a server and a client world.

## 3. In the world (`pbd-app`)
- [ ] 3.1 The windmill, water mill, poles, wire and lamps as textured,
      smooth-shaded models, lit as the terrain is.
- [ ] 3.2 Placement messages; the station panels show the wind or the kW.
- [ ] 3.3 Lamps dim with the published share; motors, bellows and stones
      turn at it; the wheel stands with the sluice shut (design 13.7).

## 4. Proof
- [ ] 4.1 Before-and-after screenshots; the bot plays the Power branch
      (for the desktop session's playtest).
