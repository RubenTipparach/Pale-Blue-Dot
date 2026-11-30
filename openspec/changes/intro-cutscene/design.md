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
   3. Inside, in first person: the cabin and two aliens (decisions 6, 7).
   4. Outside, one take: the saucer rises from the camp through the
      planet's levels of detail and out of the system (decision 8).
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

6. **The abduction ends in first person** (owner, 2026-11-30: "as the player
   is hovering in third person transition to first person as the player is
   sucked up and hold the first person view"). The beam shot starts in the
   chase view of the sleeper drawn out of the bedroll; as the lift begins the
   camera glides into the player's eyes, looking up into the beam, and stays
   there into the saucer: the interior is seen with the player's own eyes.
7. **The ship's interior** is a round cabin under the dome: ribbed walls in a
   new alien panel texture, a ring of round windows, a curved console with
   lit glyphs, a floor of hex plates, a beam well where the player rose in,
   and a star chart turning above the console. The aliens stand at the
   console. It is lit by its own lamps (block light), as every mockup is.
8. **The departure is one take that shows the planet's LOD** (owner:
   "Starting with the space craft hovering just above the ground to going to
   space and leaving the solar system all in one take"). Seen from outside,
   the saucer rises from the camp; the camera follows, and the planet hands
   from one level of detail to the next as the height crosses each band:
   - the camp's hex cells, trees and fire (the near tier);
   - a ring of coarser cells out to the horizon (the far tier, four cells to
     one), bent onto the sphere;
   - the whole planet, its map painted from the terrain's own tiles, with its
     atmosphere's limb;
   - the system: the moon, a ringed gas giant and the star, passed and left
     until the star is one more point.
   Each hand-over is a dither cross-fade that starts when the height crosses
   its band and ends over its fade time (CLAUDE.md, "A fade is a moment in
   time, never a place"). The bodies sit on the gold-standard ladder (the
   home planet at R = 1200 m, level 9).
9. **Three planet kits, for worlds that will be explorable** (owner:
   "Generate detailed asset kits for each planet type, along with
   structures ... Reuse as much as you can, the city one will probably have
   to introduce new city type blocks (we'll have to use lod for the
   ecumenopolis), these planets will all be explorable in game eventually").
   Each kit is a tab of M41 with its pieces laid out, by day and at night:
   - **The dead world**: lunar regolith cells and craters, basalt and scree;
     a dead town in the game's own stone, brick and slate, roofless and
     broken; dead trees (the game's tree with no leaves); a fallen windmill,
     leaning power poles, a holed water mill and a half-buried Loon (the
     game's baked props in rust tints); a red dwarf's dim light.
   - **The ecumenopolis**: new city blocks on the hex cell, each a cell
     across and a storey or more high: a tower module, a podium, a
     skybridge, a landing pad, a spire, a vent stack, a maglev rail, with new
     textures (a window facade and its night glow, a panel, a pad, a roof,
     a vent) by a committed script, `tools/art/city_blocks_art.py`. The
     whole surface is city, so it is drawn in three tiers: the blocks
     near; each district merged into one textured mass with its lit windows
     painted on, middling; and the planet's night-light map far. The tab
     shows the three tiers by distance, with a switch to tint each tier.
   - **The green world**: terraced garden towers of timber and the game's
     leaves, glass domes, solar canopies (a new texture), the game's
     windmills and water mills, aqueducts on their trestles (the game's
     wall props), crops, orchards and still water, monorail; and the
     orbital garden rings seen from orbit.
   Every piece is one of: the game's terrain cells and atlas, its settlement
   textures, its baked props (power, automation and wall props, the Loon),
   its tree, M5's figure, or a new block textured by a committed script.
   In the game the new pieces are baked models and new cell kinds, written
   up in their own change when those worlds are built (`star-systems`).

## Open questions (recommendations taken, ask only with screenshots)

- Bedroll recipe: 6 fibre (recommended) or fibre and a hide.
- The cutscene plays once per world (recommended), or again from the
  bedroll on request.
