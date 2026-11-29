# Tasks

Planning only. Nothing below the mockup starts until the owner asks for it
(CLAUDE.md, "Write it up before touching code"). Built after `early-power`,
whose network every powered piece draws on.

## 0. The write-up and the mockup
- [x] 0.1 This change: the owner's words, the three drives, the set of nine
      with their reasons, the numbers, what stays manual, what is cut, what
      waits for phase 5, saves, server authority, performance.
- [x] 0.2 M20's AUTOMATION tab (`docs/mockups/industry.html#automation`):
      the set working in one farmstead, items moving only while Run machines
      is pressed, Day and Night for the daylight switch; textures by
      `tools/art/early_automation_art.py`.
- [x] 0.3 Screenshots in `docs/screenshots/early-automation/` (headless,
      software rendered, said so) by `tools/art/early_automation_shots.js`.
- [ ] 0.4 The owner answers the open questions on the survey, with the
      screenshots, and approves the tab for build on the tracker.
- [ ] 0.5 The Automation branch of design 7 placed in
      `infrastructure-missions` by that change's owner.
- [ ] 0.6 The step's video, for the owner's batch.

## 1. Data
- [ ] 1.1 `assets/config/automation.ron` with its validation; a test that
      loads it and refuses a bad row (growth below 1, a zero settle).
- [ ] 1.2 The recipes of design 12 in `recipes.ron`; the `saw-bench`
      station row appended to `STATIONS`; names in the locale file.

## 2. Rules (`pbd-core`)
- [ ] 2.1 The standing order (design 6): a test that a powered grinder
      with a hopper of 10 stone and an empty bin makes 15 crushed stone in
      10 s at share 1 and in 20 s at share 0.5, and stops with "Bin full".
- [ ] 2.2 Chutes: reach and drop refused outside the rule; a chain's
      settle moves at most `items_per_s` times the elapsed time.
- [ ] 2.3 The settle (design 8): one journal line a chain; a player's take
      between settles is never put back; a settle never writes a standing
      order or a switch.
- [ ] 2.4 Watering: a watered crop's stage at 1.5 times the elapsed time; a
      test that no crop anywhere is behind where it is without the change.
- [ ] 2.5 The fish trap's catch from the fish map, rolled on the server;
      the same catch for the same cell and world time.
- [ ] 2.6 The daylight switch and the lever split and join networks
      (`early-power` 13.2); a test with the worked example of design 3.
- [ ] 2.7 The hired hand's day, wages and leaving when unpaid.
- [ ] 2.8 The electric fence, Survival only: a predator within reach turns
      away; nothing in an Explorer world.

## 3. In the world (`pbd-app`)
- [ ] 3.1 The hopper, bin, chute, saw bench, noria, flume, feed hopper, fish
      trap, switch, lever and fence as baked, textured, smooth-shaded models
      in `assets/models/`, lit as the terrain is.
- [ ] 3.2 Items in transit drawn in batches, no entity per item; an app
      test that a chute moving 2 items a second adds no entities.
- [ ] 3.3 Panels: Run on its own, the drive's state line, the slots.

## 4. Proof
- [ ] 4.1 Before-and-after screenshots, for the desktop session's playtest.
- [ ] 4.2 The bot leaves a farmstead running and comes back to full bins,
      for the desktop session's playtest.
