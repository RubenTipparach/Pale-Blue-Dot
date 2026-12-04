# Tasks

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). Built
after `early-power`, whose network every powered piece draws on, and beside
`crop-water`, whose rule the noria and the aqueduct irrigate by.

## 0. The write-up and the mockup
- [x] 0.1 This change: the owner's words, the drives, the set with its
      reasons, the numbers, what stays manual, what is cut, what waits for
      phase 5, saves, server authority, performance.
- [x] 0.2 M20's AUTOMATION tab (`docs/mockups/industry.html#automation`).
- [x] 0.3 Screenshots in `docs/screenshots/early-automation/` (headless,
      software rendered, said so).
- [x] 0.4 The owner's answers (G15 to G18, G24) folded in (design 15) and
      the approval for build recorded.
- [x] 0.5 Aqueducts (design 16, wood and stone) and powered belts (design
      17) written up.
- [x] 0.6 The Automation branch of design 7 placed in
      `infrastructure-missions` (its task 3.6).
- [ ] 0.7 M20's AUTOMATION tab shows the aqueducts, wood and stone, with a
      boat, and a powered belt (the mockup session).
- [ ] 0.8 The step's video, for the owner's batch.

## 1. Data
- [x] 1.1 `assets/config/automation.ron` (design 11, with `belt` and
      `aqueduct`) and its validation; a test that loads it and refuses a bad
      row (a zero settle, `grade_cells` past `liquid::RANGE`).
- [x] 1.2 The recipes of design 12 in `recipes.ron` (with the belt, the
      belt drive, the boat, the loader, the unloader and the gate); the
      `saw-bench` station row appended to `STATIONS`; names in the locale
      file; the aqueduct's bill a cell in `building_costs.ron`.

## 2. Rules (`pbd-core`)
- [x] 2.1 The standing order (design 6): a test that a powered grinder
      with a hopper of 10 stone and an empty bin makes 15 crushed stone in
      10 s at share 1 and in 20 s at share 0.5, and stops with "Bin full".
- [x] 2.2 Chutes: reach and drop refused outside the rule; a chain's
      settle moves at most `items_per_s` times the elapsed time.
- [x] 2.3 The settle (design 8): one journal line a chain; a player's take
      between settles is never put back; a settle never writes a standing
      order or a switch.
- [x] 2.4 Irrigation: the noria's flume cells handed to `crop-water` as
      irrigated while the noria turns; a test with `crop-water`'s rule that
      an irrigated cell never dries below 0.65.
- [x] 2.5 The fish trap's catch from the fish map, rolled on the server;
      the same catch for the same cell and world time.
- [x] 2.6 The daylight switch and the lever split and join networks
      (`early-power` 13.2); a test with the worked example of design 3.
- [x] 2.7 The hired hand's day, wages and leaving when unpaid.
- [x] 2.8 The electric fence, Survival only: a predator within reach turns
      away; nothing in an Explorer world.
- [x] 2.9 Belts (design 17): rise and length refused outside the rule;
      moves at the share; holds at 0; draws only while carrying.
- [x] 2.10 `automation::aqueduct` (design 16): tracing by `hex_line`, the
      grade (refused uphill and past `grade_cells` on one level), the span
      and height per build, the source and fresh or salt, the gate, the
      outlet's cells (irrigated by `crop-water`, none for salt).
- [x] 2.11 Boats: launches, travel and unloading settled in closed form; a
      full bin holds boats; no boats, no launch. Test: the flour scenario in
      the spec, 40 s a 20-cell run.
- [x] 2.12 The wooden aqueduct burns in a wildfire as a fence does, and the
      run stops at the gap; the stone one does not.

## 3. In the world (`pbd-app`)
- [x] 3.1 The hopper, bin, chute, saw bench, noria, flume, feed hopper, fish
      trap, switch, lever, fence, belt cell, belt drive, loader, unloader,
      gate, trestle and boat as baked, textured, smooth-shaded models in
      `assets/models/`, lit as the terrain is (`tools/art/automation_props.py`,
      the trestle in `wall_props.py`). How they look: for the desktop
      session's playtest.
- [x] 3.2 The aqueduct's channel, piers and arches cut in code from the
      settlement set's planks, timber and stone; its water a generated
      surface, one mesh a run (As built: a still-water ribbon, not water's
      own shader; the channel's side walls are not cut yet). How it looks:
      for the desktop session's playtest.
- [x] 3.3 Staking an aqueduct: the ghost, red cells with the refusal, the
      bill; built piece by piece with the mallet (stone) or a hammer (wood)
      on the site path. How it plays: for the desktop session's playtest.
- [x] 3.4 Items and boats in transit drawn in batches, no entity per item;
      an app test that a chute moving 2 items a second and an aqueduct
      floating a boat every 4 s add no entities.
- [ ] 3.5 Panels: Run on its own, the drive's state line, the slots, the
      loader's and unloader's boat slots. Built: the "Run on its own" plaque
      on the windmill's and the saw bench's panels, each store's slots
      beside the pack (the loader's and unloader's boats in their own
      slots), the state on the eye's line, and the drive's state on the
      station panel's line (2026-12-01). The hired hand's hiring at a
      town's board (2026-12-01): a Hands heading lists the player's grinders
      and mixers, HIRE pays `HIRE_DAYS` of wages out of the purse and
      writes the `hired-hand` record in one line, `automation::hire_at_board`
      (`a_hand_is_hired_at_the_board_for_a_hand_station`). Left: how it
      all plays, for the desktop session's playtest.

## 4. Proof
- [ ] 4.1 Before-and-after screenshots, for the desktop session's playtest.
- [ ] 4.2 The bot leaves a farmstead running (a noria field, an aqueduct
      field and boats of flour) and comes back to full bins and grown
      crops, for the desktop session's playtest.

## 5. Phase 4 mechanical only (design 18, owner 2026-12-04)
- [x] 5.1 The write-up: design 18, the proposal and the spec delta.
- [x] 5.2 A belt drive and a saw bench beside a shaft's end or a gearbox
      take the shaft network's share (`early-power` task 6.6); the belt
      drive's recipe without copper wire.
- [x] 5.3 A grinder, a mixer or a saw bench on a shaft takes a standing
      order (`station_drive`; the grinder's and the mixer's panels have the
      plaque).
- [x] 5.4 The `daylight-switch`, `lever` and `electric-fence` recipes and
      the `daylight` mission behind the gate; `hopper` and `noria` on their
      new parents (`early-power` task 6.4).
- [ ] 5.5 How a shaft-driven belt and saw bench look and play, for the
      desktop session's playtest.
