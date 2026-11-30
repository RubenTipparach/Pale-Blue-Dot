## Context

The starter tree (`starter-missions`, `assets/config/missions.ron`) runs a
trunk from Gather by hand to Fire, then every branch needs Fire. Storage
also needs Fire and is a trunk leaf.

## Decisions

1. **One mission after Fire: A night's sleep** (owner, 2026-11-30: "Sleep
   and bedroll should be one mission"). Its three objectives: craft
   `block:bedroll` from plant fibre (6 fibre) at hand, place it, and sleep in
   it (a new objective kind, `sleep`). The bedroll is the one Survival already has
   (`survival-mode` task 6.3: `Good::BEDROLL`, its mesh in `survival_places.rs`,
   its texture by `tools/art/bedroll_texture.py`), made available in every
   world; no second bedroll is made. Every branch's `needs: ["fire"]` becomes
   `needs: ["sleep"]`, except in a world where a branch is already open,
   which keeps it (saved progress is never taken back).
2. **Sleeping is the night coming.** Interacting with the bedroll by day
   lies the player down and runs the clock fast to 22:00, the sky turning
   as it goes; at night it is 22:00 already and the scene begins.
3. **The cutscene's shots** (M41 `#cutscene`, about 75 s, skippable with
   Esc after the first play):
   1. Asleep by the fire under the stars; a light grows overhead.
   2. The saucer hangs over the camp; its beam lifts the player.
   3. Inside: two aliens; through the round window the camp, then the
      planet, fall away.
   4. A dead world under a dim red star.
   5. An ecumenopolis, its night side all city light.
   6. A solarpunk world, green, with orbital gardens.
   7. The aliens: "What path will you take?"; beams of light into the
      player's eyes.
   8. The vortex: the game's technologies fly past (windmill, gear, cart
      wheel, train, rocket, reactor, station ring).
   9. Morning by the bedroll; the branch picker.
4. **The aliens and the saucer are our own.** Smooth, one-piece bodies in
   the game's palette, lit as the scene is (night rule, no outlines).
5. **The branch picker** lists the branches off the trunk with their first
   mission; picking one pins it on the missions screen and the compass.
   Explorer and Survival both play it; in Survival it is the path picker
   the tree already has (`survival-mode` design 18).

## Open questions (recommendations taken, ask only with screenshots)

- Bedroll recipe: 6 fibre (recommended) or fibre and a hide.
- The cutscene plays once per world (recommended), or again from the
  bedroll on request.
