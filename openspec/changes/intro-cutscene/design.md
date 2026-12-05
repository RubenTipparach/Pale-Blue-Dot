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
3. **The cutscene's shots** (M41 `#cutscene`, about 2 min 40 s, skippable
   with Esc after the first play):
   1. Asleep by the fire under the stars; a light grows overhead.
   2. The saucer hangs over the camp; its beam lifts the player.
   3. Inside, in first person: the cabin and two aliens (decisions 6, 7).
   4. **The voyage, one unbroken take** (decisions 8, 10): outside, the
      camera follows the saucer up from the camp, past the home system's
      other worlds, to three other stars, down to the surface of each of
      their worlds and back up, and out.
   5. The aliens: "What path will you take?"; a dish drops from the
      ceiling and fires into the player's head (decision 11).
   6. The vortex: technology advancing, era by era, from the windmill to
      the starship (decision 12).
   7. Morning by the bedroll; the branch picker.
4. **The aliens and the saucer are our own.** Smooth, one-piece bodies in
   the game's palette, lit as the scene is (night rule, no outlines).
5. **The branch picker** lists the branches off the trunk with their first
   mission; picking one pins it on the missions screen and the compass.
   Explorer and Survival both play it; in Survival it is the path picker
   the tree already has (`survival-mode` design 18).
   Its title is **"Where to next?"**, not the aliens' "What path will you
   take?" (owner, 2026-12-01: "this question doesn't really make sense for
   the next steps missions. instead of showing that, just show Where to
   next? and maybe show some icons on those"). Each branch shows the game's
   own item icon: Fishing the rod, Farming wheat, Herding the yard hen,
   Mining the pickaxe, Building the stone hammer, Storage the chest. The
   aliens still ask their question in the cabin; the picker is the game's
   own screen and says it plainly.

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

10. **The voyage is one take, with no cuts** (owner, 2026-12-01: "when the
    ship leaves the planet and flies to another star I don't want any cuts.
    The ship will fly down to each planet and the camera will follow it so
    you can see the details on each planet and fly back up to space.
    Basically I want unedited single take of following the spaceship
    around. Hence why we use floating precision. Maybe a fly by of a couple
    more planets and moons in the abductee system would be cool"). Version
    6 cut from the departure to each world (an orbit, a dip to black, a
    flight over its kit); version 7 makes the departure and the three
    worlds one shot, about 2 minutes:
    - **The route.** Up from the camp slowly (decision 8), then most of
      an orbit of the home planet (owner, 2026-12-01: "fly up the
      tenebris planet slowly and orbit around for a bit then zoom to
      visit other planets"): about 20 s rising 1.5 km (the cells hand over to the whole planet at 900 m), then a short arc of the orbit (owner, 2026-12-01: "ship spends way too much time orbiting home planet, cut that down to about 1/4": about a quarter of version 8's orbit time), spiralling out to 2.1 km up, the camera above and behind the saucer looking down at the planet turning below it, over the night
      side to the sunlit side and round, before it speeds away. Then
      fly-bys in the home system: the moon (R 300 m), a frozen world (R 2400 m), and the
      ringed gas giant (R 9600 m) with two moons of its own (R 600 m, 300
      m); out past the star; across to the dead world's red dwarf, down to
      its surface, along it, up; across to the city world's star, down onto
      its night side, between its towers, up; across to the green world's
      star, down by day, over its gardens, up and away. Radii sit on the
      gold-standard ladder.
    - **The camera follows the saucer** from behind and above along its
      heading; near a world, "up" is that world's up, so the horizon
      stays level as it comes down and goes up. Nothing jumps: every leg
      starts where the last one ends, in position, heading and speed.
    - **The camera never flips** (owner, 2026-12-01: "camera flips multiple
      times when ship goes to hyperspace ... these unexplained flips make it
      look cheap"). Near a body "up" is that body's up; far from every body
      (past a few radii) it is the leg's own up, which turns smoothly about
      the line of travel from the up the saucer left with to the up it will
      arrive with. The camera is a rig: rules give where it wants to be
      and which way is up, and it chases them at a capped rate (70 degrees a
      second round the saucer, 45 for its roll, its up carried along with
      the view), so a target that jumps makes it swing, never cut. Measured
      at 60 frames a second over the whole voyage, no frame turns more than
      6 degrees (version 8: 58 frames over 8 degrees, the worst 167). Up is always square to the heading out there, so it can
      never pass through it, and the frame of reference changing halfway
      between two stars changes nothing on screen.
    - **Fly-bys are framed on the body** (owner, 2026-12-01: "camera not
      getting good shots of neighbouring planets and gas giant moons"):
      while the saucer passes a body the camera rises above and behind it
      and looks down past it at the body below, as in the orbit of home,
      eased in and out over a second and a half. The gas giant's second
      moon gets its own pass.
    - **Speed by a factor, not a step.** Between bodies the saucer's
      distance from where it left grows by a factor each second and its
      distance to where it is going shrinks by one, so a 300 m moon and a
      4-light-year crossing both take seconds and both read as flight.
      Between stars the near dust streaks past as it speeds up.
    - **Floating origin, as the game does it** (CLAUDE.md, "All position
      math stays in the floating origin"). Every body and kit has its
      position stored in double precision; each frame the camera's
      position is subtracted before anything goes to the GPU in 32-bit
      floats, so whatever is near the camera is exact, whether the camera
      is at the camp or four light years out.
    - **Scaled space for what is very far.** A body further than the far
      plane is drawn at the far plane's distance, scaled by the same
      factor, so it covers the same angle; with the logarithmic depth
      buffer that keeps a star, a gas giant and a garden tower 30 m away
      in one frame without clipping.
    - **Each world's levels of detail as at home.** Below a height its
      kit (decision 9) fades in over its fade time and its sphere fades
      out; above it, the other way round. The fade starts when the
      saucer crosses the height and runs for its time (CLAUDE.md, "A fade
      is a moment in time"). The sky turns from black to the world's own
      sky, and its haze closes in, as the saucer comes down through the
      air; the dead world has none.
    - **Light** comes from each system's own star: the dead world's red
      dwarf at dusk, the city world's star behind the planet (its night
      side), the green world's star high overhead.
    In the game this is the same scene played through the real planet
    renderer and its levels of detail (`star-systems`, `ship-tiers`); the
    mockup is its storyboard.

11. **The question: a dish comes down and fires into the player's head**
    (owner, 2026-12-01: "the last scene with the info beam you got it
    wrong, a giant dish like ray gun should pop down from the ceiling and
    shoot the player in the head, also the player was facing the wrong
    direction, we should be facing the aliens"). Still in first person:
    - the player faces the two aliens across the cabin, both in view,
      from the first frame of Aboard to the end of the question;
    - "What path will you take?"; then a hatch in the dome opens and a big
      dish on an arm drops out of the ceiling between the player and the
      aliens, swings to aim at the player's eyes, charges (rings of light
      run in to its focus) and fires one beam straight into the view;
    - the beam fills the frame white, and the white is the way into the
      vortex. The aliens' own beams of version 6 are gone.
    The dish is made of the cabin's own pieces (the alien panel, the
    game's iron, the mint light), one lathed form with no part stuck on.

12. **The vortex shows technology advancing** (owner, 2026-12-01: "the
    tech should be more advanced, use things like cars, trains, power
    plants, spaceships, planes, etc as well showing the tech advancing").
    The models fly past in the roadmap's order, so the player sees the
    road ahead from the windmill to the starship:
    - the first loop's and phase 4's: the windmill, the water mill, the
      noria, the canoe, the power pole;
    - mass transport: the hand cart and the horse cart, a car, a steam
      train, a sailing ship, an airship;
    - flight and industry: an aeroplane, a coal plant, a refinery;
    - nuclear and rocketry: a reactor, a rocket;
    - space: a station, a fusion ship, an antimatter starship.
    Each is the model its own mockup already builds (M38 land transport,
    the industry page, the hangar, ship tiers, stations), taken into one
    shared kit with those pages' textures, so the vortex shows what those
    pages show. They come in eras: each era's models arrive together, the
    tunnel's colour shifts from warm to cold as the eras pass, and the
    speed rises.
    *Superseded by design 33 (owner, 2026-12-03): the vortex flies the
    game's own models and M38's approved cars and engine, not a shared kit
    of made-up stand-ins; planes and rockets wait for M24 and M21.*

13. **The abduction, the saucer and the lift-off, again** (owner, 2026-12-01,
    on version 9's screenshots: "getting sucked up into the spaceship needs
    work, the ship needs to be more detailed, there needs to be a light
    source coming from the bottom of the ship. bottom of the ship should
    have an opening into the interior"; "the ship flying up looks
    unnatural, like it snapped to 90 degrees flying away. it should
    gradually rise with a dynamic camera that starts out tangent to the
    surface and angles up slightly to view down towards the ground. the
    ship should transition from y = up from surface to having the world up
    value by the time it reaches orbit"; "dude is not facing aliens";
    "replay is broken, the ship is tilted. this only happens when you
    scrub through the timeline"):
    - **The saucer** is one lathed hull with more to it: a stepped
      underside of the alien panel in rings, a rim band of lamps set into
      it, an upper hull of the game's iron with a ring of windows under the
      dome, and an **opening in its belly**: a round well up into the
      cabin, its walls and ceiling lit from inside. The cabin of decision 7
      sits above that well (the beam well in its floor).
      Only the outer ring turns: the stepped underside, the rim's lamps and
      the upper hull spin about the axis; the dome with its portholes, the
      cabin under it, the well and the beam stay still (owner, 2026-12-01:
      "the middle module of the spaceship shouldn't spin, because that would
      be very disorienting").
    - **The light comes from that opening**: a real light shining down
      from the belly (it lights the ground, the camp and the sleeper), the
      beam a cone from the opening's rim to the ground, motes rising in it.
    - **Sucked up**: the player rises up the beam into the opening, turning
      slowly; the view goes into their eyes looking up into the lit well,
      which fills the frame as they pass through it into the cabin.
    - **Lift-off, gradual**: the saucer moves off along the ground and rises
      steadily on a curve, from its hover to orbit height, with no corner;
      the orbit is the end of that curve. The camera starts behind it level
      with the ground (tangent to the surface) and, as it climbs, rises and
      tilts to look down past it at the ground falling away.
    - **The saucer's own up** is the ground's up near a surface and turns to
      the camera's up by orbit height (owner, 2026-12-01: "when flying
      between planets the saucer flips over a lot, please make sure the
      belly points downward instead of up towards the screen"; version 10
      used the system's fixed up, which the camera's turning up disagreed
      with), so between worlds the belly always faces the bottom of the
      screen, and it settles level onto each world. The camera's up is the
      rig's, which turns at a capped rate, so the saucer never flips either. Measured
      at 60 fps over the voyage: frames with the belly turned toward the top
      of the screen went from 4,157 of 13,485 to none, and the saucer's up
      turns at most 3.3 degrees a frame (14.6 before).
    - **In first person the player's body is not drawn**: in the cabin the
      view faces the aliens with nothing of the player in front of it.
    - **Scrubbing never leaves state behind**: each frame resets what any
      shot moves (the saucer's turn, tilt and place), so a scene looks the
      same however it was reached.
    - **No gimbal lock** (owner, 2026-12-01: "gimbal lock issues, please
      fix, the causes the camera to flip wildly", on the beam's look up
      into the well). A camera is never aimed with an up that can lie along
      its line of sight: a shot that turns from looking level to looking
      straight up turns between two orientations, each with a well-defined
      up, by quaternion slerp. Every shot is measured frame by frame at 60
      frames a second, outside the cuts between shots, and no frame may
      turn more than 8 degrees.

14. **Sequoia, visited** (owner, 2026-12-01: "we should also visit
    sequoia"). Tenebris's sister planet (M1: brown air, green seas, giant
    redwoods with a bare bole and a rust-red crown, glowing fungus flats).
    The saucer lands there as on the three worlds: down through its brown
    air, low over a redwood grove on tan sod by a green river, and up. Its
    sphere uses M1's own painted map (`planets/map_sequoia.png`); its kit is
    the game's hex cells in tan sod and silt, giant redwoods two cells
    thick (the game's bark, a rust-red crown in the game's leaves tinted),
    and pale mushrooms. In the mockup it has the home planet's radius, as
    M1 puts them on the same rung; both are at the mockup's 1,200 m, not
    M1's 4,800 m, until the home system is rebuilt from M1.

15. **No moons** (owner, 2026-12-01: "Skip all moons"). The route passes no
    moon: not the home planet's, not the gas giant's two. From home it goes
    to Sequoia, the frozen world and the gas giant, then out to the stars:
    no pass by the sun either (owner, 2026-12-01: "let's also cut out the
    sun"). The moons and the sun stay in the sky as scenery.

16. **The aliens talk** (owner, 2026-12-01: "need some audio blips for the
    aliens talking, see Tom Lander for how we did that with the dialog", "a
    lot of this is two different aliens talking"). As Tom Lander's dialog
    does it (`src/game/dialog_hud.lua`, `audio_manager.lua` at `bb55add`):
    each line types out in a dialog bar with the speaker's name, and while
    it types a looping gibberish warble plays (Tom Lander's `talk.wav`,
    copied with provenance), restarted for each line and stopped when the
    line is done; the line lingers, then the next comes. The two aliens are
    told apart by the warble's pitch (the elder, Zib, higher; the younger,
    Quo, lower) and the bar's name. In the cabin the speaker's mouth moves
    while their line types. The script is the owner's:
    - aboard, Zib: "Welcome, caveman. Our calculations have told us that you
      will be extinct in approximately 2000 years. We would like to help
      you prevent that!"; Quo: "First before we tour the galaxy to see
      other worlds, I need a pee break." The saucer goes to Sequoia;
    - at Sequoia, decision 17; then Quo: "Ahh that was better. Sorry,
      caveman, I figured peeing on your home planet would be
      disrespectful"; Zib: "Now let's go visit some other planets you have
      in your solar system.";
    - the frozen world, Quo: "Ooh it's the ice one!" and the rings, Quo:
      "Ooh that one has a nice ring", each with photographs (decision 18);
    - the dead world, Zib: "Our first extra-solar stop! Necromoria. We
      don't know the actual name, because they all died. Seems they have
      blown themselves up through war.";
    - the city world, Zib: "Next stop: Metropoline! Biggest shopping mall in
      the galaxy! Oooh... Ahh....."; Quo: "One down side is the atmosphere
      is unbreathable, still quite the sight though!";
    - the green world, Zib: "Our last stop: Solaria! Look, caveman, this
      civilization is self sustaining! They don't really need to conquer
      other planets to survive!"; Quo: "Booooooring!!!!!";
    - the question becomes Zib's: "Caveman, we are now going to bestow upon
      you the knowledge of multiple generations of your people from other
      dimensions and timelines. You do what you will with this
      knowledge..... Good luck!", and then the dish fires (decision 11).
    - back on land in the morning (owner, 2026-12-01: "once the player is
      back on land, one of the aliens should quip: We'll be keeping an eye
      on you!"), Quo, from the saucer as it climbs away over the camp:
      "We'll be keeping an eye on you!"; the branch picker comes after it.
    The three worlds are named Necromoria, Metropoline and Solaria
    everywhere (the chapters and the kit tabs). In the game the lines are
    locale keys, as all text is.

17. **The pee break at Sequoia.** The saucer stops over Sequoia's river and
    hangs there. Quo goes down the beam to the bank, stands with his back to
    the camera facing the water, and a thin trickle arcs into the river
    with rings on the water and its sound; then he goes back up the beam,
    quickly. Played for a laugh, kept to that: seen from behind, at a
    distance.

18. **Photographs: withdrawn** (owner, 2026-12-03: "Remove the picture
    snapping stuff from the necronplanet flyover"). The saucer takes no
    pictures anywhere on the route: no flashes from its rim, no cone of
    light thrown at a planet, no shutter click (design 33). The record:
    on 2026-12-01 (the owner: "just some camera flashes coming out of the
    ship aimed at the planet") it took three or four at the frozen world
    and the gas giant's rings, and round 6 (design 29) moved them to
    Necromoria's low run when those fly-bys were cut. M41 keeps them as
    the design record; the game does not.

19. **Portholes outside** (owner: "Change the dome area of the saucer a bit
    because when inside the space ship it has little portholes, so that is
    ideal for the exterior"). The glass dome becomes the cabin's own roof
    seen from outside: the alien panel, a ring of round lit portholes, one
    for each round window in the cabin wall, painted into the dome's
    texture, and a small lit cap at the top.

20. **Sound effects, for the game and the mockup** (owner: "add some sfx
    for the game too"). Made the `sound-effects` skill's way (recorded CC0
    first, synthesised by `tools/audio/gen_sfx.py` where nothing recorded
    fits, every original named in the sources): the saucer's hum, the
    tractor beam's loop, the lift up the beam, the beam-down and beam-up,
    the camera shutter, the dish's charge and its shot, the jump between
    stars, the vortex's rush, the trickle, and the morning wake. They go to
    `assets/audio/sfx/` with their manifest rows, for the game's cutscene
    when it is built, and the mockup plays them.

21. **Music** (owner: "Would be nice of you to compose some music using the
    Tom Lander + crab-breeze music skills"). Made the `music-authoring`
    skill's way: motifs written down first, a Strudel score of General MIDI
    instruments, exported to MIDI and an LMMS project, rendered with real
    instruments, loudness-normalised to OGG and MP3. The direction is the
    skill's recommendation until the owner chooses (quiet and sparse): a
    night motif at the camp, a wonder theme for the voyage that grows at
    each world, and a swell for the vortex. The mockup plays it under the
    cutscene, with a sound switch.

22. **Fixes on version 14** (owner, 2026-12-01):
    - **The photographs' light** ("photography cone appears to be inverted,
      pointy end is the source, wide end is the destination, light cones
      should feather/taper off at the wide end"): the cone's narrow end is
      at the saucer's rim and its wide end toward the planet, and its light
      fades along its length to nothing at the wide end.
    - **The windmill** ("wind mill seems busted"): the baked props' turning
      parts are modelled about their own centre and placed by the game's
      code at a pivot (`power.rs`: the windmill's sails and hub at HUB
      (0, 4.1, 1.05), the water mill's wheel and axle at AXLE (1.8, 0.9,
      0); `automation.rs`: the noria's wheel, buckets and axle at AXLE
      (0, 1.9, 0)). The mockup's loader left them at the foot; it now puts
      each at its pivot, so the windmill, the water mill and the noria are
      whole in the kits and the vortex.
    - **Longer lines stay longer** ("we need to hold the longer dialog on
      screen a little longer"): after a line has typed out it stays for 1.4
      s plus 0.035 s a character (a 140-character line, 6.3 s), not a flat
      1.8 s.
    - **"Oooh... Ahh....." on the approach** ("should be saved for when we
      approach the planet"): Zib's Metropoline line ends at "Biggest
      shopping mall in the galaxy!", and "Oooh... Ahh....." comes as the
      saucer comes down to the city.
    - **Talk when flying low** ("I would like a bit of commentary when we
      are flying down low"): a line or two over each world's ground. These
      are drafted, not the owner's (recommendation taken, ask only with
      screenshots; rewrite freely):
      - Sequoia, coming down to the grove, Quo: "Ooh, nice trees. Very
        private.";
      - Necromoria, Quo: "Still warm down there. Don't touch anything.";
        Zib: "Look, caveman. Their windmills outlived them.";
      - Metropoline, after Quo's line on the air, Quo (the owner's line,
        2026-12-01): "I wanna get some Prodermon cards, maybe we'll come back
        after we drop off caveman.";
      - Solaria (the owner's lines, 2026-12-01), Zib: "People and plants
        living in harmony. It's a utopia!"; Quo: "Not one shopping mall.
        Tragic."
    - **The pee break is asked for on leaving home** ("the pee comment
      should start when we are about to fly away from Tenebris to Sequoia"):
      Quo's line moves from the cabin to the end of the orbit of home, just
      before the saucer turns for Sequoia.
    - **No long pause after Solaria** (owner, 2026-12-01: "there's quite a
      long pause after Solaria, let's trim some time off that so we can get
      to the mind zapping"): the climb away from Solaria is cut from 13 s to
      7 s, and the dish starts down as Zib finishes his line, not after it
      has lingered (the question shot 16 s, not 19). From the last line at
      Solaria to the dish firing is about 22 s, not 31.
    - **The aliens are in the shot when the dish fires** ("ending scene
      doesn't have any aliens in it when you get shot by the ray gun"): the
      dish comes down lower and nearer, between the player and the aliens
      but above their heads, and the view stays on the aliens with the
      dish above them, so all three are in frame as it fires.

23. **In the engine** (owner, 2026-12-01, approving M1 version 4 and M41
    version 24: "lets get this cutscene in the game! and show people how
    awesome our game engine really is!"; and before it: "We may need to warm
    up the LOD stuff before cutscenes start so that it plays seemlessly as we
    cruise from planet to planet ... make sure all the planets are in the game
    too, but most of them will be basic without all the details on tenebris
    for now"). What the engine has today (measured 2026-12-01): one planet,
    Tenebris, 4,800 m at the origin with its full hex terrain; one plain 850 m
    moon on a hard-coded 26 km orbit (`desktop/scene.rs`, `move_moon`); the sun
    a direction (`daylight::Clock::sun_in_system`), its disc a quad in the sky;
    no body catalog; no way to build a planet's detail ahead of the camera.

    a. **The Aubade catalog is data** (`assets/config/aubade.ron`, read by
       `pbd_core::system`): every body of M1's Orbit view with its parent, orbit
       radius and phase in km and radians, radius in metres on the ladder, its
       map, whether it has air (and its colour) and whether it is ringed. One
       source: M1's table, the same numbers. Validated on load (radii on the
       ladder, parents exist, no two orbits round one parent closer than the
       two bodies' radii, as M1's check).
    b. **Where they are.** The star is the sun the game already has: it sits
       300 km from Tenebris along the clock's sun direction in the system
       frame, so the light, the sun disc and the catalog agree. A planet stands
       on its orbit round the star at its phase (the orbits are not yet run
       with the year: the planets hold their places while the moons go round,
       which is what the sky can show in a play session); a moon runs on its
       `CircularOrbit` round its planet from world time. Positions are f64 in
       the system frame, turned into the planet's by the sky rotation (as
       `move_moon` does) and made render-local by the floating origin before
       the cast to f32.
    c. **Basic bodies.** Every body but Tenebris is a sphere with its M1 map
       (nearest sampling, the pixel art kept), lit by the sun, a ring for
       Amber; no terrain, no landing, no collision yet. Lantern replaces the
       untextured moon. Bodies with air get a thin shell in their air colour.
       None is in a save, so no save changes.
    d. **The cutscene runs in the engine's own frames.** One `IntroCutscene`
       resource holds the timeline (M41's shots, in seconds) and is the only
       writer of the camera while it plays; player input is held. The voyage's
       waypoints, speed by a factor, rounded corners and the camera rig with
       capped turn rates are ported from M41 to `pbd_core::intro` as pure
       functions with tests (the mockup's measured "never more than 6 degrees a
       frame" becomes a test). The camera rides the floating origin
       (`SimOrigin` and the render origin rebase as it goes), so it is exact at
       the camp and four light years out. Past 2,000 km a body is drawn at
       2,000 km scaled by the same factor (scaled space), as in M41.
    e. **Warm before it plays** (the owner's ask). The cutscene opens on a
       black hold while it: loads every body's and kit's textures and models;
       draws each new material once in front of the camera so its pipeline is
       compiled (the loading screen's `PrewarmProxy` method), with a
       `LATE_PIPELINE` during the cutscene counted as a bug; builds the far
       worlds' surface kits on the task pool and holds them ready; and waits for
       Tenebris's terrain tiers to be quiet. It starts only when all of that is
       done. Verify: a run logs no `LATE_PIPELINE` and no frame over 33 ms in
       the voyage (`--intro --frame-log`).
    g. **Where it hooks in** (measured 2026-12-01): sleeping is the `Verb::Sleep`
       arm of `survival_places::use_places`, which today jumps the clock to
       06:00; the first sleep of a world starts the cutscene there instead and
       the clock runs to morning under it. A `Screen::Cutscene` holds every
       input through `controls::MenuOpen` (as `Screen::Dead` does) and keeps
       the path picker back until it returns to `Playing`; Esc skips. The camera
       is written after the walker's and the flight camera's, as
       `eye_path::drive` does, from the cutscene's own clock. The music and
       most effects are already committed (`assets/audio/music/intro-*.ogg`,
       `cues.ron`); the talk warble needs its OGG and cue, and the game needs a
       music player on `engine.music`. The aliens are townsfolk figures with
       their skin added to the figure atlas's swatches. In space there is no
       light field to read, so the saucer and cabin carry their own lights.
    f. **Built in steps**, each pushed with its test: (1) the catalog and the
       basic bodies in the sky; (2) the cutscene runner with the voyage through
       Aubade and the warm-up, triggered by sleeping in the bedroll the first
       time and by `--intro`, skippable with Esc; (3) the saucer, the cabin and
       the aliens as baked models (CLAUDE.md, "Models are baked"), the dialogue
       through the locale file, the sound and music; (4) the three far worlds'
       kits, the vortex, and waking to the branch picker and the Missions
       screen.
    h. **Seamless from planet to planet: the climb's cost** (measured
       2026-12-01, step 2b, M4 Max Mac, fast build, a window, real time,
       `--intro --frame-log`). The first run had 140 to 156 frames over 33 ms,
       nearly all in the climb 8 to 22 s in (p50 28 ms, p95 58 ms). Turning
       one part off at a time found it: without sun shadows 34 frames over;
       without clouds, the terrain, the near field, towns or the column tier
       hardly any change. The sun's cascades were drawn every frame for
       nothing: at night the sun is under every horizon they cover, and the
       shaders read them only where it stands over the receiver's
       (`smoothstep(-0.0145, ...)`); and high over the ground a cascade's
       sphere holds no receiver at all. So a cascade is fitted but not
       drawn when its sphere is wholly above the caster shell or the sun is
       more than 0.025 under the horizon everywhere in it, and is drawn the
       first frame it can be again (`planet_shadow::shades_nothing`). Nothing
       a cascade could shade is lost, so the picture is the same everywhere
       (stills at the camp by night and by day differ from the old build no
       more than two runs of the same build do); it is a cut without a look
       change (CLAUDE.md, performance needs no permission). The late
       pipelines met on the climb are warmed by holding the black hold's
       camera 20 frames at each of 0, 4, ... 24 s of the climb before the
       sweep. Before against after, interleaved twice in one sitting: over
       33 ms in the whole voyage 149, 156 to 35, 34; the climb p50 28 to 23
       ms, p95 58 to 33, p99 72 to 50; `LATE_PIPELINE` during play 2, 2 to 0.
       Pinning the level-of-detail anchor at the camp was not needed: the
       terrain and the near field cost nothing measurable there. The star
       field, a sphere of 180 km round the planet, now follows the eye past
       8 km from the planet's centre, so the stars stay out to 20,000 km and
       are where they were from the ground.

    i. **The saucer and the cabin are baked** (step 3; CLAUDE.md, "Models
       are baked"). `tools/art/saucer_model.py` turns M41's own profiles
       into `assets/models/props/saucer.glb` with its table `saucer.ron`:
       the underside in the alien panel stepping up into the belly well,
       the rim's band of lamps, the iron upper hull and collar, the dome
       with six portholes and its lit cap, and the well's lit ceiling.
       Normals are smooth along each profile and round the axis, hard only
       at real creases (over 50 degrees). The table names each part's
       texture and glow map and whether it turns with the outer ring
       (design 13: under, rim and upper turn; dome, collar and well stay
       still). `tools/art/saucer_art.py` draws its tiles into the
       settlement set with their manifest rows (the dome, its glow, the
       lamp band and its glow; the alien panel and glyphs are M41's own
       tiles, drawn by the same functions). It carries its own light: a
       soft lamp over the hull and its glowing parts.

    j. **The aliens' words and the sound in the engine** (step 3). The lines
       are locale keys (`intro.line.*`, the owner's script, and the names
       `intro.name.*`), typed at 30 characters a second in a stone-framed bar
       low in the middle of the screen, in the kit's font, with the speaker's
       name over them; each line starts at its time or 0.4 s after the last
       has gone and stays its typing time plus 1.4 s and 0.035 s a character,
       as M41's. In the engine today only the lines the engine's route has:
       Zib's welcome in the cabin, "Now let's go visit..." after Sequoia, and
       Quo at Chloe and at Frostbite (the pee break and the far worlds come
       with their scenes). While a line types Tom Lander's talk warble
       (`assets/audio/sfx/talk.ogg`, cue `talk`) loops at the speaker's pitch
       (Zib 2.0, Quo 1.45), and the speaker's mouth moves. The music plays on
       the music bus through a small player (`audio::Music`): the night cue
       from the camp to the cabin, the voyage's loop under the voyage, faded
       into each other. The saucer's hum and the tractor beam loop and the
       beam's lift and the photographs fire at M41's times. The world's bus is
       not ducked under the cutscene, as it is under a menu.
    k. **The opening shots in the engine** (step 3; `desktop/intro_shots.rs`,
       pure functions of the cutscene's clock in the camp's frame, f64).
       Asleep: the player's own figure (their look, the townsfolk kit) lying
       on the bedroll they slept in, the saucer coming down out of the night
       over its last quarter and its belly light growing on the camp. The
       beam: the belly light on, the cone of light to the ground, the sleeper
       drawn up out of the roll, stood and lifted turning up the beam, the
       view slerped from a wide shot into their eyes looking up into the lit
       well, a white flash. The wide shot stands 17 m off on the side where
       the ground is lowest, so it is never inside a hill. Aboard: first
       person in the baked cabin facing Zib and Quo (townsfolk figures in
       their own colours, added to the figure atlas's swatches: tall, bald,
       big-eyed, no nose), Zib happy and Quo thinking. Nothing in the world
       is lit by Bevy's sun: the saucer's belly and the cabin's lamps go into
       the light field as a talk's light does (`carried_light::NearLights`),
       so the ground, the sleeper and the aliens are lit as the terrain is.
       The cut from each shot to the next is M41's; within a shot no frame
       turns more than 8 degrees (a test). The black hold holds the camera on
       each shot as on the climb, so their pipelines are compiled behind it.

    l. **The planet's shadow** (owner, 2026-12-01, on the step 2b climb: "if
       I'm on night side, I expect the saucer to be darkened by planet's
       shadow too"). The saucer and the bodies are lit by the scene's sun
       light, which knows nothing of the planet, so on the night side they
       were lit as at noon and a moon behind Tenebris was full. Now
       `system::sunlight_past` gives how much of the star's disc a point sees
       past a body: the share of the star's disc the body's disc does not
       hide (two discs on the sky at their true angular radii; 0 in the
       umbra, soft across the penumbra, and past the umbra's tip, 95 km
       behind Tenebris, never fully dark). The star has no radius in the
       catalog yet; it is taken as M1's 20 km (`STAR_RADIUS_M`), 3.8 degrees
       across from Tenebris. Every frame each body's own material and each of
       the saucer's parts takes that share of its base colour, over a
       starlit floor of 0.04, and the saucer's lamp over its hull dims with
       it; their glow maps (the saucer's lamps, rim and portholes) stay lit.
       Only Tenebris's shadow so far (a moon behind Chloe is later). The
       route leaves the shadow 26 s into the voyage, on its way to Sequoia:
       from there the saucer is in sunlight. A body's material is its own,
       so no other is darkened with it.

    m. **The question in the engine** (step 4). After the voyage, back in
       the cabin in first person facing Zib and Quo: Zib's line; 5 s in the
       dish's 11 s of choreography (M41's): the hatch in the dome lights,
       the dish (baked in `cabin.glb`, M41's profile at 0.6, its arm, bowl
       and emitter one lathed form) drops on its arm between the player and
       the aliens, above their heads, turns its emitter to the eyes, its
       three rings close in as it charges (the aliens surprised), and it
       fires: a shot from the emitter to the eyes and white. Its charge goes
       into the light field. The look follows it down as M41's.
    n. **The vortex in the engine** (step 4). A baked tunnel round the
       camera (`tools/art/vortex_model.py`: a tube seen from inside, its
       streaks painted, drawn additive and tinted era by era, cooling from
       firelight to violet), turning and sliding faster as the eras pass, 3.2
       s each, the machines flying past from far down it (M41's paths). The
       first tools' era flies the game's own baked props (the windmill with
       its sails, the water mill with its wheel, the power pole, the
       electric lamp). The later eras fly lathed stand-ins baked in the
       game's textures: the airship; the coal plant's chimney and the
       refinery; the reactor's cooling tower and the rocket; the station's
       ring and the fusion ship. Not baked yet, so not flown: the car, the
       steam train, the sailing ship, the aeroplane, the jet and the
       antimatter ship. The vortex music swells from 2.2 s before it, the
       rush loops through it. It is lit by its own lamp (no field reaches
       it).
    o. **Morning, the picker and the hint** (step 4). White fades into the
       camp at dawn: the night slept is put on the clock as the morning
       comes (to 06:00 for `--intro`), the player stands by the bedroll, the
       saucer climbs away and Quo calls down ("We'll be keeping an eye on
       you!"), then the cutscene ends after 5 s and the sleep is counted:
       the game's own path picker opens on the Missions screen (A night's
       sleep done), and FOLLOW lights the chosen lane on the tree, as M41
       version 22 does. While that screen is open the hint shows under it:
       "Press O to open missions at any time, and pick any available
       missions you like to unlock new gear!" (`intro.hint`); it goes when
       the screen closes.

    p. **Fixes on step 4** (2026-12-01, the step 4 screenshots looked at
       again against M41's own frames of the same moments):
       - **The morning is lit.** It was flat grey: the night was put on
         the clock to 06:00, and at the camp's latitude (24 S) the sun is
         still under the horizon then, so the shot was dawn haze with
         nothing lit. M41's morning is daylight by the bedroll. Now the
         night ends at the camp's first light: the first time after the
         sleep that the sun stands 8 degrees over the camp's horizon,
         from `daylight::Clock::to_first_light` at the camp's up (a test:
         from evening, night and midday alike it lands on the next
         sunrise, and the daylight there is over 0.85). Recommendation
         taken (ask only with screenshots), not the owner's words. The
         mission count and the once-per-world flag are as built; a skip
         puts the same night on the clock.
       - **The dish's rings** ride up from 0.10 m under the dish's origin
         to its bowl as they close in, as M41's (they had been sliding the
         other way). Captured against M41's frames at the charge and the
         shot: the dish hangs above the aliens' heads, both aliens and the
         dish in frame as it charges and as it fires.
       - **The dialogue bar** spans the screen less 4% each side, 4% off
         the bottom (M41's `.dialog`), and is as tall as its line's rows
         (one to five, set from the whole line when it starts, so it does
         not grow while it types), with a thin padding; the aliens' faces
         and bodies stay clear above it.
       - **The vortex's machines are lit.** Out in the tunnel no light
         field and no sun reach them, and the eye's lamp alone left them
         near black. Each machine now carries a soft fill of its own
         texture (M41's hemisphere light, as emissive at 0.55) and the
         lamp at the eye is brighter and reaches the tunnel's far end;
         their paths are M41's.
       - **Instruments** (measurement only, nothing drawn changes):
         `PBD_INTRO_FROM=<s>` starts the cutscene's clock at `s`, and
         `PBD_INTRO_SHOTS=<dir>,<s>,...` saves a frame as the clock
         passes each time, so a late shot can be captured and compared
         with M41's frame of the same moment.

    q. **Sequoia landed on, and the three far star systems** (step 5,
       design 9, 10, 14, 17; M41 version 24's `WORLDS` and `PLAN`):
       - **The route is M41's whole route.** `pbd_core::intro` now plans
         the orbit of home, Sequoia landed on with the pee break, the
         fly-bys of Chloe and Frostbite, and Necromoria, Metropoline and
         Solaria each landed on (in from 3.5 radii, low along the kit at
         its height, out), and away from Solaria: 197.4 s, its chapters
         at M41's times to the hundredth. The far worlds are data
         (`assets/config/intro_worlds.ron`, validated: radii on the
         ladder, each star clear of its world): the light years and the
         ways in, each world's radius, its star's angle from the landing's
         up (the time of day), distance, size, colour and light, the kit's
         height, length and speed, its air and sky.
       - **Each star system has its own frame.** A place is a system and
         f64 metres in its frame (`Place`); the frames differ by a
         translation, light years long. A leg between two systems is
         worked out in the near end's frame for its first half and in the
         far end's for its second, so the arrival is exact (M41's
         `legAt`), and the camera is kept as an offset from the saucer,
         so neither shakes however far out. Tests: every body passed
         clear (the worlds landed on by 10 m), the camera never inside
         one, under 6 degrees a frame at 60 fps (worst 3.6), the saucer
         at its height low over each kit in that world's own frame, the
         pee stop over the river bank, three jumps between stars.
       - **Parked far out.** Past 20,000 km from Tenebris, or in another
         system, the game's camera is held still where the voyage first
         went past that distance, and everything of the voyage is drawn
         round it from its f64 offset to the camera, in the camera's own
         system's frame, before the cast to f32; past 2,000 km it is
         drawn at 2,000 km scaled by the same factor (scaled space). While
         parked the sky's sun disc and the catalog's bodies are hidden and
         Aubade's star is drawn as the far stars are: a ball in its colour
         and a soft glow at least 0.6% of its distance across (M41's), so
         it stays a point of light. The scene's key light is the near
         star's, in its colour and from where it stands, until the voyage
         ends.
       - **The kits are baked** (`tools/art/intro_kits.py`, CLAUDE.md
         "Models are baked"): M41's `K.sequoia`, `K.dead`, `K.city` (its
         near blocks and its middle tier of districts; its far tier the
         night-light map on a ring out to 900 m) and `K.green` ported to
         Python, hex cells of 2.833 m and the game's tree, in the
         settlement textures tinted where M41 tints them, bent onto each
         world's sphere; M41's hash is emulated bit for bit, so the kits
         are M41's. The city's new tiles (`city_blocks_art.py`) go into
         the settlement set with their manifest rows, pixel-identical to
         the mockup's. The baked props (the rusted windmill, the poles,
         the water mill and saw; the green world's mills, noria and
         flume) are placed from `intro_kit_props.ron`. The far worlds'
         maps (`map_necromoria`, `map_metropoline` and its glow,
         `map_solaria`) are M41's `K.MAPS`, painted from the game's atlas
         by the same script.
       - **Levels of detail by height.** Under a world's kit height
         (500 m; Metropoline's 900 m) the kit fades in over a second from
         the moment the saucer crosses it, and out the same way when it
         climbs back; the sphere stays under it. Blended only while it
         fades. The air is a shell at 1.05 radii seen from inside: as the
         saucer comes down it turns from the air's colour to the world's
         sky (Sequoia's brown, Solaria's blue, Metropoline's night).
       - **The pee break.** The saucer hangs 26 m over Sequoia's river
         bank for 9 s; the beam comes on, Quo (a townsfolk figure stood on
         Sequoia: a visitor may now stand on another body's centre, so
         his up is Sequoia's) goes down it, stands with his back to the
         camera facing the water, a trickle of drops arcs into the river
         with two rings spreading, and he goes back up; the camera comes
         down behind him (M41's framing). `beam_down`, `trickle`,
         `beam_up` and the tractor beam's loop at M41's moments.
       - **Between the stars** the dust streaks past, as long as the
         speed (M41's field of 600 m round the camera), and `star_jump`
         sounds at the start of each crossing. At Chloe and Frostbite the
         photographs flash: a burst at the rim and a cone thrown toward
         the planet, narrow at the rim and fading to nothing at its wide
         end (design 22), with the shutter.
       - **The aliens' lines** are M41's whole script, locale keys
         `intro.line.*`, at M41's moments on the new route.

    r. **The vortex's six machines** (step 5, design 12): the car, the
       steam train, the sailing ship, the aeroplane, the jet and the
       antimatter ship, baked by `tools/art/vortex_machines.py` into
       `vortex.glb` (written by `vortex_model.py`, in M41's era order):
       each a few turned profiles laid, stretched or swept into place (a
       hull, a boiler, a fuselage, a swept wing, a billowed sail, a
       wheel), their normals carried through the stretch so they stay
       smooth, one mesh a texture in the settlement set (plank, linen,
       iron, timber, sailcloth, alien panel), the meshes of one machine
       flown together. They are the vortex's own stand-ins after M41's
       tech kit, not the other mockups' builders ported part for part.

    s. **Played through from a real first sleep** (step 5). A test start,
       `--at-sleep` (measurement instrument), opens a world with Make a
       fire done and nothing after, so the trunk stands at A night's
       sleep; `PBD_LAY_BEDROLL` now counts its bedroll as made and laid,
       as the game's own crafting and laying would, and `PBD_KEY_SCRIPT`
       presses F at it (`--pitch -35`, so the aim is on it). In a
       capture: the sleep plays the cutscene, the night ends at first
       light, `night-sleep` is done and the path picker opens on the
       Missions screen with the hint under it. The picker's line still
       reads "The fire is lit." (its reason is `FireLit`), as before the
       cutscene; the cards and the hint are as M41's.

    t. **The worlds are planets the engine renders, not the mockup's kits**
       (owner, 2026-12-02, on step 5's far worlds: "You ripped the
       implementation off the JavaScript. This is incorrect. Our engine
       supports the planet rendering"). Step 5 (23q) ported `kits.js`: a hex
       disc pasted on a sphere in a 128 x 64 map, which showed a hard rim and
       tens-of-metre map pixels beside 2.8 m cells. The mockup's kits were its
       stand-in for a planet renderer three.js does not have; the engine has
       one, and the visited worlds are drawn by it.

       What the renderer is today (measured 2026-12-02): one detailed planet at
       a time, at the origin, its radius the constant `PLANET_RADIUS` (4,800 m,
       732 uses in 84 files), its generator one global `switch_generator`
       switches in place, its level-7 globe and fine tiers built round one
       anchor. So:

       - **One live planet, switched as the saucer arrives.** The world being
         visited is the engine's planet: its own `TerrainConfig` generator, the
         full hex terrain with its LOD tiers, its water, its sky, at the origin.
         The cutscene's per-system frames (23q's `Place`) already put the
         visited world at their origin; on arrival the live planet is that
         world, and the saucer and camera are placed relative to it. Every other
         body (Tenebris included, while away) is drawn as the sky draws bodies
         (23c). This keeps `per-body-rendering`'s planet-at-the-origin
         assumption true instead of breaking it mid-cutscene.
       - **Warm ahead** (the owner's "warm up the LOD stuff before cutscenes"):
         the next world's generator is switched in as the saucer leaves the
         last, so its globe and first tiers build on the task pool during the
         crossing, and are ready when it comes down; Tenebris's own (with the
         player's edits) are rebuilt during the vortex for the morning. A switch
         that has not finished by arrival holds the crossing, never shows a
         half-built world. Each world's materials are warmed in the black hold.
       - **New generators, new worlds:** Sequoia, Necromoria, Metropoline and
         Solaria each get a generator id of their own at version 1
         (`planet_gen`), with their digest tests. No save names them, so no save
         changes; Tenebris's versions are untouched.
       - **Each world's look is data:** its sky (the scatter colours: Sequoia's
         brown air, Solaria's blue, Necromoria airless, Metropoline's night side),
         its water and its biomes, read on the switch, the first step of
         `per-body-rendering`'s "per-body look is data".
       - **Size (recommendation taken, ask only with screenshots):** the four
         worlds are 4,800 m, the rung the renderer serves, as Sequoia already is
         in the catalog; the mockup had the far worlds at 1,200 and 2,400 m. A
         radius per body is `per-body-rendering`'s work and comes later.
       - **Metropoline's city** is the game's own towns, laid densely by its
         generator, not the mockup's block kit; it may land after the other
         three, with a plain night world in its place until then.
       - The ported kits (`tools/art/intro_kits.py`, `intro_kits.glb`) are
         removed when the planets replace them.

       **Built (2026-12-02).**
       - **Generators** (`planet_gen::worlds`, `TerrainConfig::for_generator`):
         Sequoia 1001, Necromoria 2001, Solaria 3001, Metropoline 4001, each
         the world's number times a thousand plus its version, carried by the
         app's table beside Tenebris's versions and never by `for_version`,
         so no save can name one (a test). Each is Tenebris's newest ground on
         its own seed with its own terms: Sequoia an archipelago (80% sea, a
         lower island gate, more rivers, few deserts, dense groves);
         Necromoria all land lifted clear of its sea, rock waste and bare
         mountain, no water, ice, rivers, swamps, sea life, sand, grass or
         trees; Solaria wet and green; Metropoline broad plains. Pinned by
         their top-block digests and held to their character by a census.
       - **Their look is data** (`assets/config/world_looks.ron`): the sheet
         each biome draws from (Sequoia's redwood and sporewood, Necromoria's
         basalt and regolith), the air (Sequoia's red-heavy dusty scatter;
         Necromoria none, so no shell, no cloud and no clutter), the water's
         absorption and deep colour (Sequoia's green). `sky::SkyLook`,
         `planet::set_biome_sheets` and the water settings carry it in.
       - **One live planet** (`desktop/intro_planet.rs`): the voyage knows
         when the camera is within six radii of each world
         (`Voyage::visits`) and when it leaves Tenebris; from the moment it
         leaves the last world the next world's generator is switched in and
         its globe built on a thread (`PreparedPlanet::build`, 0.8 to 1.5 s
         measured), then put in place (`install_prepared`), its fine tiers
         following as the LOD does. A world not in place when the camera
         comes near holds the cutscene's clock (none did). While it is not
         Tenebris, Tenebris's towns' ground and roads are set aside and its
         things in the world (towns' pieces, animals, the camp) hidden and
         its bodies held still; Tenebris and the catalog's bodies are drawn
         round the camera as spheres, Tenebris's and the visited worlds' in
         maps made from their generators (`tools/art/world_maps.py`,
         `examples/body_map.rs`). At the question the generator goes back to
         the world's own version with its towns' ground, roads and the
         player's edits, built round the camp during the dish and the vortex,
         and the morning is the world they slept in (a test: an old world's
         ground is the same cell for cell after every world is visited).
       - **Where a world is put** (`Landing::planet_frame`): its star onto
         the planet frame's sun, so the terrain's light, the sky and the time
         of day are the landing's, turned about it to the best ground on that
         circle (land the whole run, low under the flight, a river past the
         bank for the pee break), and lifted so the kit's ground is the
         planet's: the flight's heights are over the ground it comes down to.
       - **The kits are gone**: `tools/art/intro_kits.py`, `intro_kits.glb`,
         `intro_kits.ron` and `intro_kit_props.ron` and their loading. The far
         worlds are 4,800 m (`intro_worlds.ron`), Necromoria's flight 24 m
         over its ground.
       - **Where the pee break stops**: a landing may move its time of day
         up to 30 degrees to find land for its run (Sequoia's circle about
         the sun is often all sea), and the stop looks for a dry, open bank
         (no flooded river or swamp pool, few trees, water ahead); Sequoia's
         groves were thinned (fields 70, jungle 120 in 256) so Quo stands in
         the open (`step6-sequoia-pee-break.png`). The visited world's sun is
         the engine's own (its disc and the key light), so the sun seen is
         the one the ground is lit by.
       - **Measured** (2026-12-02, M4 Max, fast build, a window, real time,
         `--intro --frame-log`, the whole cutscene, the old head `d1c68100`
         against this, alternated twice in one sitting): frames over 33 ms
         2 and 1 before, 30 and 28 after; p50 16.6/16.5 against 16.5/16.5
         ms, p95 19.4/20.4 against 20.6/20.6, p99 20.7/21.2 against
         21.6/21.6; no hold; `LATE_PIPELINE` in play 0, 0 against 2, 0. The
         new frames over 33 ms are the five switches, about five each (the
         worst 150 ms): two or three in the first half second of a build and
         one as the planet goes in. Found and cut: the build on every core
         and the LOD's own rebuild of the switched world at the same time
         starved the main and render threads (31 to 57 over 33 ms in a run;
         now a quarter of the cores, the LOD paused while it builds, and the
         set put in place not rebuilt at once); the lamps relit a frame after
         the set went in (now set at the new anchor's hour as it goes in,
         23 ms). Ruled out by probes: the next world's drainage map (now
         worked out on a thread first anyway), the look's change, the towns'
         ground, thread priority. **Open:** the switches still cost about
         five frames over 33 ms each; the cutscene's goal is none.
       - Not yet: Metropoline is a plain night world (its city from the
         towns' generator is the next step); a far star's colour does not
         tint the terrain's sun; the catalog's map of Sequoia is now its
         generator's.

    u. **The saucer lit as the terrain is, and in Tenebris's shadow**
       (owner, 2026-12-02: "Spaceship still has incorrect lighting when it
       comes to abduct the player", and "There's no planet shadow on the
       saucer"). Found: the saucer was a `StandardMaterial` lit by the
       scene's own sun, a `DirectionalLight` of 15,000 lux with no shadows
       that at night shines up from under the horizon. 23l's share of the
       sun did go on every drawn part, but over a starlit floor of 0.04:
       600 lux on the underside at the night's exposure, so the belly read
       mint-white over a dark camp (`step3-the-beam.png`), and the climb
       out of the shadow showed no change. Its specular (a black base
       colour still reflects 4% of an unshadowed sun) went untouched. And
       on the voyage the share was taken where the saucer was drawn, which
       while the camera is parked far out is not where it is.
       Now the saucer is drawn twice and one copy shows:
       - **Near Tenebris** (under 600 m over the sea, in Aubade, the camera
         not parked: the camp's shots, the beam, the lift-off, the morning)
         the copy under `LitByField` and `LitLikeTerrain`, lit as the
         ground is: the terrain's sun with its shadows (none at night), the
         sky's fill, and the light field's lamps, the belly's light among
         them (`carried_light::NearLights`). Only the glow maps glow: the
         rim's lamps, the dome's portholes and cap, and the well's lit
         ceiling. Seen from under the beam at night it is dark green-grey
         panels with the lit well and the lamp ring
         (`step6-saucer-light-beam-before-after.png`).
       - **Out in space** the sun-lit copy, its base colour and its
         specular (`reflectance`) both times the share of the star it sees,
         with no floor: in the umbra only its lamps glow. The share is
         `Voyage::sun_on_saucer` at its own place on the route
         (`saucer_at`), in the system frame; round the camp from where it
         is drawn, planet frame (`translation - PlanetRenderFrame::center`).
         A test flies the route out of a night camp: dark 5 s up, then a
         penumbra (0.6 s at the saucer's speed) brightening without
         flicker, then full sun. In the game the climb from the camp at
         22:00 is dark with its lamps and portholes lit to 59.5 s, through
         the penumbra to 60.0 s, sunlit after
         (`step6-saucer-shadow-climb-sequence.png`, `-penumbra.png`).
         The penumbra reads short on screen: at the night's exposure a
         twentieth of the sun is already bright.
       The cabin is only ever seen from inside, by its own lamps. The
       catalog's bodies keep 23l's shading.


    v. **The beam is light in the air** (owner, 2026-12-02, with a poster
       for reference: a soft, glowing, hazy beam out of the belly, teal-white
       at the top warming to pale yellow where it meets the ground, no hard
       edge, its glow lighting the air round it and the ground warm where it
       lands, the sleeper a dark shape inside it). Today's beam is one
       additive cone at a flat 0.1 of the mint, so its sides are hard lines.
       The beam becomes a small material of its own (`beam.wgsl`,
       `intro_models::BeamMaterial`), additive, drawn on the cone's inside
       faces only, so every pixel the cone covers takes one sample whether
       the camera is outside it or standing in it:
       - **Thickness, not a surface.** Each pixel's ray is measured against
         the beam's axis: its nearest distance to the axis over the cone's
         radius there gives the depth of light the ray crosses, full on the
         axis and nothing at the silhouette, so the edge fades to nothing;
         a ray along the beam (looking up it) crosses more of it and is
         brighter, capped. A soft brighter core sits on the axis.
       - **Its colour along its length**: teal-white at the well, warming to
         a pale yellow at the ground.
       - **Dust in the light**: slow motes drifting up the beam, a noise of
         the point on the ray nearest the axis. It moves because the beam
         lifts, not on its own.
       - **A halo**: a second, wider, fainter cone of the same material, so
         the light spills into the air round the beam.
       - **Where it lands**: a soft pool of the foot's colour on the ground,
         and a warm light in the light field at the foot, so the ground, the
         bedroll and the camp are lit warm; the mint light that lights the
         saucer's underside (23u, "ooh that looks nice") stays as it is.
       - Its pipeline is shown behind the loading screen
         (`loading::PrewarmProxy`), and the cutscene's black hold already
         holds each shot.
       Verify: the wide shot, the view up the beam from the sleeper and the
       sleeper rising in it, before and after
       (`step6-beam-volumetric-*.png`), against the poster.
       **Then (owner, on the first beam: "now bottom of the saucer looks
       weird, there should be a light in the opening too", and "light should
       envelop the player too"):**
       - The well is the light's source: low over the ground its ceiling is
         drawn as a light, bright teal-white, and the beam starts inside the
         well, just under the ceiling, brightest there and fading over its
         first metres, so light pours out of the opening with no dark gap.
         A warm-white light just under the belly lights the hull round the
         opening, brightest at its rim (`step6-beam-well-wide.png`,
         `step6-beam-well-well-closeup.png`).
       - The sleeper is in the light, not cut out of it: from outside, the
         beam is drawn on the cone's near faces, so its haze and its dust lie
         over the figure standing in it; and a warm light in the light field
         over the rising sleeper lights their head and shoulders as the
         ground is lit (`step6-beam-well-sleeper-enveloped.png`). The "dark
         figure" reading above is dropped. A clip of the light behind the
         figure by a capsule round it was tried and dropped: it drew the
         capsule, not the figure (the scene's depth is not available to the
         beam's material without a depth prepass on the camera).

    x. **Each visited world at its own size** (owner, 2026-12-02). The sizes:
       Tenebris 4,800 m at level 11 and Solaria the same (2.833 m cells);
       Metropoline 9,600 m at level 12 (2.83 m); Sequoia 7,200 m at level
       12, 2.12 m cells, the owner's own exception to the gold standard
       ("7,200 m (1.5×) 12 2.12 m no, 25% smaller < this works for sequoia");
       Necromoria 3,600 m at level 11, 2.12 m cells (owner: "Necromoria < too
       small"; 3,600 m at level 11 is a recommendation taken, not the owner's
       number). Cell height stays 1 m everywhere.

       What it takes (measured 2026-12-02): the radius is the constant
       `planet_terrain::PLANET_RADIUS`, read in 741 places in 86 files, and
       the levels are constants too: `planet_lod::BASE_LEVEL` 7,
       `FINEST_LEVEL` 11 and `FINE_LEVELS` [8, 9, 10, 11], and
       `cell_key::FIRST_LEVEL` 8 and `LAST_LEVEL` 11, which the cell key's
       packing, the column tier, the edits' keys and every save's cells are
       laid on. So the plan, in `per-body-rendering` (its "per-body data"):
       - **The world's scale is a value**, set with the generator by the same
         switch (`switch_generator` becomes a switch of generator, radius and
         finest level together), read through one accessor where today the
         constants are read; Tenebris's value is today's, so every save and
         every digest is unchanged by construction, and the version-4 digest
         and `intro_worlds_switch` hold it.
       - **The levels follow the finest level**: the fine levels are the
         four under it and the base three under those, so a level-12 world
         is today's machinery one level down. The cell key's packing is
         already wide enough for level 12 (`region::LAST_LEVEL` is 23); its
         `LAST_LEVEL` becomes the world's, and a key carries the level it was
         made at, so Tenebris's keys are the same bits.
       - **Everything shaped by the radius** (the shaders' sea radius, the
         atmosphere and cloud shells, the far sheet, the shadow cascades,
         the LOD's bands in metres) reads the world's radius from the same
         value, uploaded with the planet's uniforms.
       - `tile_widths` logs each world's mean (2.12 m on Sequoia and
         Necromoria, 2.83 m elsewhere) and a test pins each.
       - The route and the catalog take the radii (`intro_worlds.ron`'s
         `radius_m`, `aubade.ron`'s Sequoia at 7,200 m, its orbit checked
         clear by `validate`).
       Then previews of each world, alone, from orbit, 1 km and the ground,
       for the owner's look before the cutscene goes on.

       Built (2026-12-02; `per-body-rendering` tasks 5): the sizes are new
       generators beside v1 (Sequoia 1002, Necromoria 2002, Metropoline
       4002; Solaria keeps 3001 at 4,800 m), since a world's ground at
       another radius is other ground and a world's next version is a new
       id; the route and `world_looks.ron` name them. `--generator <id>`
       opens one as the live planet with its look, and `--view globe`
       frames any planet from a fixed 32 km, for the previews.

    y. **Each world its own character** (owner, 2026-12-02, on the size
       previews: "necromoria looks too bland, its colors dont match the
       mockup with ruins and stuff, metropoline doesnt have the massive
       cities, it should have minimal cloud coverage due to a thinner
       atmosphere"; "sequioa needs a custom foliage kit, same with solaria";
       "solaira should have its own color pallete too"). Previews only, no
       cutscene work. Each world's ground, flora and look are planet data
       (CLAUDE.md: rosters are explicit, no fallback across planets); a
       change to what a world generates is its next generator id, carried
       beside the last: Necromoria 2003, Sequoia 1003, Solaria 3002,
       Metropoline 4003. None is a save's version.

       - **Necromoria (2003), after M41's dead kit**: grey lunar regolith
         on top, basalt and scree in its sides, craters (a ring of raised
         rim round a shallow bowl, generator terms), rock bands kept on the
         heights; its sheets the regolith and basalt (`world_looks.ron`).
         Airless: a black sky with stars and the red dwarf's hard light,
         no distance haze, no weather, no rain fog (the grey haze in the
         ground preview was the weather and the air's fog still running on
         a world with none: an airless look turns them off). Its dead
         civilisation's ruins, scattered by the generator's own scatter on
         its flats: roofless houses of the building planner's pieces in a
         ruined state (walls broken at uneven heights, no roof, rubble),
         fallen and leaning windmills ("their windmills outlived them") and
         rust-tinted props, dead trunks. The windmills and props are the
         game's baked models with a rust tint, and any new piece is a glTF
         from a committed `tools/art` script, textured, smooth-shaded, lit
         as the terrain (`LitByField`, `LitLikeTerrain`). The mockup's JS
         kit is not ported.
       - **Metropoline (4003)**: massive cities from the game's own towns
         and houses generator, laid densely (large towns over much of its
         land, seen from orbit, lit windows at night), and thin air: a
         thinner shell (`world_looks.ron`'s `shell` share of the radius)
         and minimal cloud (a `cloud_cover` multiplier on the weather's
         cover, as data).
       - **Sequoia (1003), after M41's Sequoia**: a giant-tree world. Tan
         sod, no green grass; giant redwoods, a bole two cells thick bare
         for most of its 16 to 24 m and a rust-red crown in tiers (the
         mockup's bark 0xc07a5a, crown 0xc0603a); pale mushrooms whose
         caps glow pink (0xe89aaa); shrubs, ground cover and tufts in the
         tan and rust palette. Several species, each baked per growth stage.
       - **Solaria (3002), after M41's Solaria**: people and plants in
         harmony. Its own palette across ground, top blocks, water, sky,
         air and flora, set by the owner ("solaria: teal plants, purple
         sea"): teal flora and teal ground cover, a purple sea and purple
         water, and the ground, sky and air chosen to suit those two (the
         mockup's warm sun 0xfff6c8 where it fits), drawn into its own biome sheets by a committed
         `tools/art` script, so it does not read as Tenebris recoloured;
         its own flora set: orchard and garden trees, flowering shrubs,
         ground cover and tufts.
       - **Flora is per world**: the species and their shares per biome are
         the world's (its generator's roster), baked per species and stage
         from committed `tools/art` scripts with 16 or 32 px textures in
         the world's palette and manifest rows, scattered per biome by the
         generator as Tenebris's are. Tenebris's roster is today's, so its
         trees do not move.
       - **The orbit photo** (`--view orbit`, `--view globe`) panicked on a
         missing resource; fixed so the same-distance globe frames work.
       - Previews: Necromoria and Metropoline orbit, 1 km and ground, a
         ruins close-up and a city street; Sequoia and Solaria a ground
         shot among the flora, 1 km, and a sheet of the new species. Every
         sheet keeps each frame's own aspect ratio.

       **Necromoria's ruins, designed (2026-12-02).** Zib's line, "their
       windmills outlived them", is the brief; M41's `K.dead` is the look
       (roofless stone and brick houses broken at uneven heights, a fallen
       roof slab and rubble in each, bare and snapped trunks, the game's
       props fallen and rust-tinted). Nothing of the mockup's JS kit is
       ported: every part is the engine's own.

       - **Where they stand is derived, never saved** (CLAUDE.md, "what the
         seed and the rules decide is derived"). `pbd_core::ruins` reads
         `assets/config/ruins.ron`: the roster (the generator ids that have
         ruins, today Necromoria's 2003 only; no other world falls back
         onto it) and the density and make-up, all data. A site is a point
         of the icosahedral lattice at `site_level` (level 5: about 136 m
         apart on 3,600 m) whose roll on the world's seed and the point's
         key is under `chance`, standing on dry ground (its surface over the
         sea) whose height across a ring of `flat_reach_m` varies by no more
         than `flat_rise_m`. The same seed and data give the same ruins cell
         for cell; a change to either is a change to what 2003 shows, and no
         save names 2003. The generator's ground (`planet_gen`) is not
         touched, so the terrain digests and Tenebris's configs are
         unchanged.
       - **A site's make-up** is laid in its tangent plane from the site's own
         roll: `houses` (a range) ruined houses, `windmills` derelict
         windmills, `poles` power poles in a leaning line, a water mill and a
         saw bench by `props` chance, and `trees` dead trunks further out,
         each at a spot whose ground is flat enough for it, kept apart by
         `spacing_m`.
       - **A ruined house is the building planner's own pieces**: a preset
         (`ruins.ron`'s `houses`: the house, cottage, workshop and
         warehouse at their small sizes) in a kit of stone or brick (stone,
         ashlar, brick, clinker), charted onto the real finest cells by
         `building::plan::chart_plan` exactly as a player's plan is, on the
         highest ground layer under its footprint (lower cells stand on the
         planner's own footings). Then ruined: only its ground storey's walls
         and floors are kept (no roof, no doors, no furniture, no lanterns,
         no upper storeys), and they are cut by `building::cut::cut_ruin`, the
         planner's cutter with one mode more:
         - a **broken wall** is one masonry run whose top is a broken line
           stepped in 0.25 m courses, its height drawn per wall from the
           ruin's seed (from a stub of a third of a storey to near its full
           height), dropping to the floor across its doorway and to the sill
           across a window, its ends and steps faced in the kit's edge
           texture, as the planner's own wall is;
         - a **rubble heap** on some floors: one low mound with an irregular
           rim and smooth normals, in the `rubble` texture;
         - a **fallen roof slab**: a broken-edged slab of the kit's roof
           material (slate, tile, thatch) lying tilted across the floor, one
           edge raised on the rubble.
         It is drawn as a player's building is (`builds::spawn_plot`: the
         town textures, field-lit like the terrain, `LitByField` and
         `LitLikeTerrain`).
       - **Derelict windmills and props are the baked models**
         (`power_props.glb`, `automation_props.glb`), tinted rust
         (`ruins.ron`'s `rust`, M41's 0x9a7a66) by their material's base
         colour, never a new mesh. A windmill stands leaning (a few degrees
         to about fifteen), or lies fallen on its side; its sails are fixed.
         Poles lean in a line; the water mill is tilted and sunk; the saw
         bench lies tipped. Each stands on the ground's real height under it.
       - **Dead trunks are the tree kit's own trees with no leaves**: the
         oak's bark (trunk and limbs, `tree_kit::build`'s bark vertices, the
         settlement `bark` texture) with its leaf cards left out; a snapped
         one keeps only the trunk under a break height and is closed by a
         splintered crown of the same bark. Built once at load, as the kit
         builds every tree.
       - **Only while the world is live**: the app's `ruins` module watches
         the live generator; on any switch every ruin entity goes, and the
         sites are worked out again for the new generator (none for one off
         the roster). A site within `shown_m` of the eye is cut and spawned,
         one a frame, fading in through the terrain's screen-door
         (`Faded`); past `shown_m` plus a margin it fades out and goes.
       - **Not in this step**: the two red beacons (a lamp in the field is
         its own work); the boat; walking into a ruin's walls (its solids
         are cut but not handed to the walker, as the cutscene never lands
         on foot there).
       **The flora kits, designed (2026-12-02; Sequoia 1003, Solaria
       3002).** How a world's roster is carried, what it holds, and how
       its plants are made:

       - **The roster is the generator's.** `TerrainConfig` gains
         `flora: FloraKit` (`pbd_core::flora_kit`: `Tenebris`, `Sequoia`,
         `Solaria`, `Barren`), set on the Tenebris base so every Tenebris
         version inherits `Tenebris`, and `FloraKit::roster()` gives a
         `Roster`: the tree species and their shares per biome, the
         cactus density (Tenebris's 8 in 256; none on Barren, which
         Necromoria 2001 to 2003 name, and none on Sequoia), the
         krummholz species at a tree line (Tenebris's; none elsewhere),
         and the ground cover per biome: `BiomeFlora` (fern, mushroom and
         flower weights), the tuft ramps, the plants' tile means, the
         fruit, and the mushroom cap (brown, red, or Sequoia's glowing
         pink). `Roster::TENEBRIS` is today's tables by name
         (`BIOME_TREES`, `BIOME_FLORA`, `TUFT_RAMPS`, `PLANT_MEANS`,
         `BIOME_FRUIT`, `CACTUS_DENSITY`), so no Tenebris tree, tuft or
         cactus moves. Saved worlds name Tenebris versions only, so none
         changes.
       - **One rule, CPU and GPU.** `tree_kit::pick_in(roster, ..)`,
         `pick_word_in`, `grows_cactus_in` and `flora::stands_plant_in`
         are the rules with a roster; the old names stay as Tenebris's.
         Every app caller (the axe, wildfire, the tree effects, the
         building planner, survival places) reads the live world's
         roster. The shaders' hard-coded species lines become a table in
         the planet uniform (`tree_mix`: per biome up to four species and
         their cumulative shares; `flora_world`: cactus density, the
         krummholz species, the tallest tree's reach for the cull), filled
         from the live generator's roster as the flora tables already are,
         so a generator switch switches the flora with it. A test holds
         `pick_in(TENEBRIS)` to `pick` and the shader's table to the CPU.
       - **Species are added, never moved.** The kit's species index is
         four bits of the near draw's material word: today's nine stay
         0 to 8 and six follow, 15 of 16. Sequoia: `Redwood` (the giant:
         a flared bole about two cells across at its foot, bare 16 to 24 m,
         a rust crown in five tapering tiers over it), `Spire` (the young
         redwood, 7 to 11 m, the same rust tiers from low on the trunk),
         `Glowcap` (a giant pale mushroom, 2.5 to 4 m, whose pink cap
         glows at night). Solaria: `Orchard` (a round teal fruit tree),
         `Blossom` (a spreading garden tree, teal with pale lilac flowers),
         `Parasol` (a tall slender garden tree with a flat teal canopy).
         Each has four variants, as every species has; wild trees have no
         growth stages in the game (a planted sapling keeps its own
         draw), so the variants are the set.
       - **Baked, not built.** The six are glTF files,
         `assets/models/flora/<species>.glb`, written by a committed
         `tools/art/flora_kits.py`: four variants a file, bark and crown
         as separate primitives, smooth normals round every bole, stalk
         and cap (hard only at real creases), the crown's cards carrying
         the kit's own attributes (card id, root-to-tip AO, card facing).
         `pbd_core::tree_kit` reads them (`include_bytes!`) into the same
         `TreeModel` today's builders produce, so the impostor bake, the
         near draw, the shadows, the fruit and the fade all take them
         unchanged; today's nine keep their builders. Bark and crowns are
         the sheets' own 32 px tiles; the giant mushroom's cap is a
         solid crown (a new card mask that keeps every texel), and a
         species flag lets its cap burn pink at night as the glowing
         flower burns, at the same quarter gain. The cull's 15 m reach
         becomes the roster's (34 m on Sequoia), so a giant whose crown
         is in view is drawn.
       - **Two new sheets, the last two slots.** `tools/art/flora_sheets.py`
         draws, in the sheets' own 4 x 4 layout at 32 px a tile:
         `umber_grove` (Sequoia: tan sod, its side and humus, blue-green
         stone, the rust crown, a pale stalk and the pink cap, tan alpine
         turf) and `verdigris_garden` (Solaria: teal meadow, its side and
         loam, lilac-grey stone, a pale silver bark, teal leaves, the
         blossom crown, teal turf), with their rows in `biomes.json`.
         Both names sort after `tundra`, so no slot moves and the atlas
         is full at sixteen; `tools/build_tileset_atlas.py` bakes them in
         and its `--check` holds them. Sequoia 1003 draws its fields,
         swamp and mountains from `umber_grove` and its jungle from
         `sporewood`; Solaria 3002 its fields, jungle, swamp and mountains
         from `verdigris_garden`. Each roster's tuft ramps and plant means
         are read off its own sheets by the atlas test's rule, and that
         test holds them, so the tufts, bushes and ferns are the world's
         colours: tan and rust on Sequoia, teal on Solaria.
       - **Solaria's palette** (`world_looks.ron`): a purple sea (its
         water's absorption and deep colour), a warm pale sky leaning
         lilac at the horizon (its scatter), the mockup's warm sun; teal
         ground cover and trees from its sheet. **Sequoia's**: today's
         dusty air and green water, now with tan sod and rust crowns.
       - **New generators**: Sequoia 1003 is 1002's ground with
         `FloraKit::Sequoia`; Solaria 3002 is 3001's with
         `FloraKit::Solaria`. Same ground, so their top-block digests are
         the old ones' and are pinned beside them; `intro_worlds.ron` and
         `world_looks.ron` name them.

       **Built (2026-12-02).** `pbd_core::ruins` (sites, `lay`,
       `ruined_pieces`, `dead_trunk`), `building::cut::cut_ruin` with
       `broken_top` (`cut_ruin.rs`), `assets/config/ruins.ron` (roster
       `[2003]`), and `pbd_app::ruins::sync` (found and cut on threads, one
       root per site under `TownRoot`, `LitByField`, `LitLikeTerrain`,
       `Faded`). Found as it was looked at: a broken top drawn as
       independent 0.45 m pieces read as battlements, so it is a walk along
       the wall in 0.6 m pieces with now and then a deep break; the bright
       new brick stood off the grey ground, so the houses' masonry wears a
       dust tint (`dust`, lightened for 2003's pale regolith) and the dead
       trees a darker one. Measured on 2003: 274 sites found in 5 ms on a
       thread, a site cut on a thread with no hold on the main one.
       Preview `docs/screenshots/intro-engine/preview-necromoria-ruins.png`
       (2003; the cacti in it are the flora roster's, made Barren in its
       own step).

       **Solaria's greens, the owner's choice (2026-12-02):** "I dont like
       teal plants, maybe a more vibrant yellowish green? or just vibrant
       green plants?" Solaria's flora and green ground cover are now a
       vibrant yellow-green (lime-leaning, brighter and more saturated than
       Tenebris's greens): `tools/art/flora_sheets.py`'s GREENS "lime" in
       `verdigris_garden`, the atlas rebuilt, the roster's tuft ramps and
       means read off it again. The pure vibrant green is drawn beside it
       for the owner to pick (`preview-solaria-greens.png`,
       `tools/art/solaria_greens.py`); "teal" stays in the script as the
       first palette. The purple sea and the lilac sky stay. The sea now
       also names its shallows' colour and the light's absorption on the
       way down (`world_looks.ron`'s optional `shallow_color` and
       `downwell_per_m`): with only the deep colour and absorption set,
       Tenebris's teal shallows showed and the sea read green
       (`preview-solaria-sea.png` is after).

       **The flora kits, built (2026-12-02).** As designed, with these
       findings:
       - Sequoia 1003 also halves v2's tree densities (fields 34, jungle 60
         in 256): at v2's 70 the giants' crowns closed into one rust wall
         (first ground preview). Its ground is v2's, cell for cell.
       - The near-draw species field is four bits and the kit is 15 of
         16; the visibility pass's indirect args grew from 14 to 20.
       - The placed-sheet nibble of a record holds fourteen sheets plus the
         ore mark, so a top placed from either new sheet is drawn from its
         biome (`planet::column::placed_sheet`); the atlas holds sixteen.
       - Sequoia's glowing flower (`lamps-and-lanterns` decision 8) is pink
         there too, by day and at night; its ground cover's mushrooms are
         the pale pink caps, glowing at night at the flower's gain.
       - Each roster's tuft ramps and plant means are read off its own
         sheets by `the_plants_colours_are_the_atlas_s`.
       - The species sheets (`preview-*-species.png`) are drawn by
         `tools/art/flora_preview.py` from the glTF with the game's tiles
         and masks, a software rasteriser; the ground and 1 km shots are
         the engine's.
       - Not yet: saplings of the new species (a felled one regrows as
         Tenebris's nearest, `regrow::Plant::of_species`); a light-field
         lamp under a glowing cap (the cap burns, the ground round it is
         not lit by it); the wild forage plants (fibre, berries) and the
         alpine turf on mountain grass are Tenebris's on both worlds. The
         far ground takes its sheet's own mean (the Necromoria step's
         `tile_mean`), so from 1 km Sequoia is tan and mint, not green
         (`preview-sequoia-flora-1km.png`, retaken after it landed). The
         sod's side on Sequoia's terraces reads olive in shade (the dry
         season's tint on tan under a brown sky); left as it is.

       **Metropoline (4003) in detail** (written before the code,
       2026-12-02). Found: launched alone on 4002 its sites are surveyed and
       every town is refused with "layout cell ... is off the patch": the
       towns' patch is fetched at level 11 (`towns::patch_round`), and on a
       level-12 world a level-11 cell is 5.7 m, so a template's 2.833 m grid
       runs off it. And with Tenebris's rules a 9,600 m world gets the same
       ~55 scattered towns, nothing a city.
       - **The patch is the world's finest level**
         (`planet::finest_level()`), so a template's cells are the world's
         own 2.83 m cells on any rung. Tenebris is level 11, so its patches,
         its towns and every save's records are the same cells as before.
       - **Cities are generator data**: `TerrainConfig::cities`, `None` for
         every Tenebris version and the other worlds (so no ground, digest or
         site list moves), `Some(Cities)` for Metropoline 4003: `count`
         cities, each `radius_m` across from its centre, the towns in it laid
         `footprint_m` (a template's grid is 142 by 96 m, so its half
         diagonal, 88 m, with any turn) apart by `gap_m` between footprints.
         4003 is 4002's ground with its cities: the top-block digest is the
         same ground's, pinned again under the new id, and 4002 is carried
         unchanged beside it.
       - **The survey** (`sites::generate`): the city centres are the best
         walled-town candidates under today's rules, at least
         `spacing_m` apart, by score then id; inside a city every level-7
         cell of the fields is screened again with the town kinds' footprint
         at `footprint_m` and their spacing at `gap_m`, no count; the greedy
         pass takes them by score then id, so a city fills with walled towns
         and villages packed block against block. Outside the cities the
         fields kinds stand nowhere (all of the world's town life is in its
         cities); the other kinds (harbour, desert, tundra, jungle) keep
         their own rules. Deterministic as the survey is: the same list on
         any thread count.
       - **Built by the game's own towns**: each city town is a walled town
         or village laid from its template, stored, its ground installed and
         its pieces cut and stood within `STAND_M` as every town is, lit by
         the field, its windows and lamps lit at night (`LitByField`,
         `LitLikeTerrain`, the room lights). No new kit.
       - **Seen from orbit**: by day the towns' ground (paving, yards) and
         the roads between them in the globe; by night each city is one far
         light (`night_lights`): the sites of a world with cities are joined
         into a light per city (its centre, its reach plus a footprint, its
         brightness the capital's), since the terrain pass draws at most 64
         and a city is hundreds of towns. A world without cities keeps a
         light per site.
       - **Thin air, as data** (`world_looks.ron`): `shell`, the air shell's
         share of the radius over the ground (Tenebris 0.2, so 1.2 R;
         Metropoline 0.1), read by `sky::atmosphere_radius()`, and
         `cloud_cover`, a multiplier on the weather's cover (its rain by the
         square, its optical depth by the same) as the maps are made and as
         the player's cover is read (Tenebris 1; Metropoline 0.08). Both
         default to Tenebris's, so a look that does not name them is
         unchanged, and Tenebris is never listed.
       - **In the cutscene**: while Metropoline is the live planet its sites
         are surveyed and its towns laid in memory, never saved (a visited
         world is not a save, and what follows from its seed is derived),
         their ground installed for its planet's build, and they stand near
         the camera as Tenebris's do; Tenebris's own towns stay set aside as
         today and come back at the vortex. Nothing else in the flow moves.
       - Tests: 4003 carried and pinned; Tenebris's site list unchanged; a
         city world's survey holds cities of many towns, none overlapping;
         a level-12 patch lays a template; the far lights join a city into
         one; the look's defaults are Tenebris's.
       - Previews: `preview-metropoline-{orbit,orbit-night,1km,ground,street,street-night}.png`
         (an M4 Max, fast build, captures at 2880 by 1800 scaled to 1440 by 900).

       **Built (2026-12-02).**
       - `TerrainConfig::cities` and `Cities::METROPOLINE` (8 cities of
         1,100 m, 3,000 m apart, 88 m footprints 4 m apart, up to 20 m of
         rise under a town); generator 4003 is 4002 with them, its top
         blocks pinned (the same as 4002's: the ground did not move).
         `intro_worlds.ron` and `world_looks.ron` name 4003.
       - The survey's city mode (`sites::city_list`, `city_rules`,
         `city_centres`): a city fills from its centre out (the score is
         nearness to it, so the greedy pass packs blocks rather than leaving
         holes by flatness); walled town or village by a seeded draw; its
         towns named from a `city` people in `sites.ron` (hundreds of names;
         the fields people's 300 ran out into "Site N"). Measured: 506
         sites, 480 towns (297 walled) in 6 s, the same on one thread.
       - The towns' patch at the world's own level (`towns::patch_for`): on
         4003 all 500 towns lay and stand (48 to 65 stand round a street),
         where 4002 refused every one. A city world's towns' ground is paved
         in stone over its footprint and margin (`TownGround::paved`,
         derived, the records untouched), which is what shows from orbit by
         day: the globe's cells are 45 m, and the grass-and-dirt yards of a
         town did not read at all.
       - Far lights: one per city (`night_lights::city_lights`), at
         `city_brightness` 0.45 on a 34 m grid (`night_lights.ron`); a city
         at the town's 12 m grid and brightness read as a solid disc.
       - Thin air: `SkyLook::shell` and `cloud_cover`, published for free
         functions and the weather's threads (`SkyLook::publish`), and
         before the weather is first made on a `--generator` launch
         (`intro_planet::publish_air`). From orbit Metropoline has a few
         scattered puffs where 4002 was nearly overcast.
       - The cutscene: Metropoline's towns are laid on a thread from the
         cutscene's start (`towns::VisitedTowns::prepare`, 22 s, done long
         before the visit) and never saved; its ground goes in with its
         build (5.0 s against 1.1 to 1.8 s for the others: the planet builds
         over 500 towns' ground; no hold in the runs measured); the run is
         moved over a city (`Landing::planet_frame_over`: the turn about
         the sun whose run lies nearest a town, land under it, the time of
         day kept), so the towns there stand (10 in the run measured,
         `towns::stand_visit`: pieces only, no doors, people or solids);
         its sites are the far lights while it is live
         (`night_lights::VisitedSites`). All of it is taken down as the
         saucer leaves.
       - Not yet: from the ground the sky over Metropoline at noon reads a
         flat grey-lavender even with no cloud at all (cover 0: tried), on
         the old shell share as on the new; it is the 9,600 m world's sky,
         not the cloud, and is left for the per-body sky work. The cutscene
         pass over the city is at night, so the towns read as lamps and
         paving more than as buildings.

       **Necromoria's ground and air, built (2026-12-02).** Generator 2003:
       v2 with regolith-dust tops (`desert_rock_frac` 0.12) drawn from the
       regolith sheet, basalt bands on its heights, and craters, a new
       generator term (`TerrainConfig::craters`: a jittered scatter in
       planet metres, a bowl under a low rim, one continuous profile
       measured on the chord; `None` on every other world). Airless means
       no air everywhere it was still drawn: no weather (cover, rain, snow
       zero), no distance haze or limb glow (`rain[5].z`, the water's
       `haze_weather.z`), no cloud composite, no rain volume, and the sky's
       light cut to 6% (`AIRLESS_SKY_SHARE`), so the sky is black with
       stars and the shade hard. A visited world's ground fades at range
       to its own sheet's tile means (`rain[5].w`), so from orbit
       Necromoria is grey, not desert orange. The still photo (`--view
       orbit`, `--view globe`) runs again: four systems asked for the
       walker's resources. Previews `preview-necromoria-{orbit,1km,ground,
       ruins}.png`. Not done: the red dwarf's colour on the terrain's sun
       in a `--generator` launch (it is Tenebris's sun), and the two red
       beacons.

       **Solaria's settlements, designed (2026-12-02).** The owner: "lots of
       tall windmills and watermills, aquaducts, solar panels, gardens and
       farmland", and, relayed the same day, "I really liked the orbital
       ringed gardens too" with M41 `K.green`'s other ideas: terraced garden
       towers ringed with leaves, glass domes over orchards, a monorail on
       poles. People and plants in harmony: farms with their hamlets, spread
       over Solaria's green land. Nothing of the mockup's JS kit is ported;
       every part is the engine's own or a new baked model.

       - **The fields are in the ground, so they read from orbit.** A farm's
         fields are tilled soil in the generator's own top blocks, not a
         decal: from 27 km a placed mesh of 30 m is under a pixel, while a
         field of 40 by 30 m in a block of six is a brown patch the globe's
         45 m cells draw (the far ground fades a tilled top to the fields
         sheet's tilled tile mean, a brown against Solaria's yellow-green).
         That is a change to what Solaria generates, so it is its next
         generator, **Solaria v3, 3003**: v2's ground and flora with
         `TerrainConfig::farms: Some(Farms::SOLARIA)`; `None` on every other
         world and every Tenebris version, so no other top block moves.
         3002 is carried unchanged beside it. 3003's top-block digest is
         pinned under its own id, and its heights are 3002's (the farms
         change tops only, never heights), which a test holds.
         `intro_worlds.ron` names 3003; `world_looks.ron`'s Solaria row
         gains `also: [3003]` (a look may serve the next version of its
         world), so `--generator 3002` and `--generator 3003` both wear it.
       - **Where a farm is: a jittered scatter in planet metres**, as the
         craters are (`Farms::spacing_m` 420 m grid, `chance` 0.6 a grid
         cell; per farm a centre, a turn and a seed from the world's seed
         and the grid cell). Derived from the seed, never saved. A farm
         stands only where its centre is dry land of the fields or jungle
         biome. `pbd_core::farms` answers, for any direction, which farm
         and which of its plots it is in (`Farms::plot_at`), one rule for
         the generator's tops and the app's placing.
       - **A farm's plan**, in its tangent plane turned by its own turn: a
         yard (the hamlet) of `yard_m` round its middle, and round it a
         grid of plots `plot_m` (40 by 30 m) with lanes of `lane_m` (4 m)
         between, `cols` by `rows` (4 by 4), the yard's own plots left out.
         Each plot by its roll is a **field** (one crop), an **orchard**, a
         **solar field** or left wild (meadow). A field's cells whose
         natural top is the biome's grass become `Material::Tilled`; sand,
         a river, a pool, rock and the sea are left as they are, so fields
         follow the ground's terraces down a slope (the owner's "terraces"
         are the terrain's own steps, tilled). Wild trees do not stand on
         tilled soil (the flora's rule already), so a field is clear.
       - **What stands on a farm** (the app's `solaria_towns` module, as the
         ruins: worked out on a thread when 3003 is live, a farm within
         `shown_m` (1,400 m, so the 1 km view has them) cut on a thread and
         spawned under one root, `LitByField`, `LitLikeTerrain`, `Faded`
         in and out, all of it gone on a switch of world). Laid in core
         (`pbd_core::farms::lay`) from the farm's seed, data in
         `assets/config/solaria_towns.ron` (the roster `[3003]`, counts,
         crops, presets, kits, tints, range), validated on load:
         - **Crops**: each field's crop (from the data's list of the game's
           crops) on every second row of its tilled cells, drawn as the farm
           draws a sown crop: the crop's own stage sprites on the farm's
           three-clump cards (`farm::clumps_mesh`, `cutout`), ripe or near
           it by the plot's roll; one merged mesh a field.
         - **Orchards**: Solaria's `Orchard` species (the flora kit's baked
           tree, `tree_kit::build`) in rows `row_m` apart, drawn as a
           planted tree is (`regrow_view`: its bark tile, its leaf tile cut
           by the leaf mask, from the live sheets, so the flora agent's
           yellow-green is what shows).
         - **Tall windmills** (several a farm, on the plots' edges): a new
           baked model, not the 5 m mill stretched (its thatched cap and
           stone foot would stretch with it): a whitewashed eight-sided
           tower 14 m tall, tapering, on a fieldstone foot, a timber
           gallery ring, a shingled cap, and sails 7 m long that turn in
           the wind by a transform (a world that moves them; allowed).
         - **Water mills on its rivers**: where a river (`rivers::at`) runs
           within the farm, the game's baked water mill (`power_props.glb`)
           stands on its bank, its wheel in the water, turning.
         - **Aqueducts**: a stone arcade across the farm's lowest ground, a
           new baked bay (6 m: two ashlar piers with an arch between under a
           channel whose water is the still-water texture, the piers running
           on down under the ground in a second and third tier of arches),
           one fitted form whose arch is smooth round its curve and hard at
           its edges. A run is laid along the farm's long axis; its deck is
           the higher end's ground, and it is built only where the ground
           under it falls at least `aqueduct_dip_m` (4 m) below that, so it
           crosses a valley; bays whose ground is near the deck are left out.
         - **Solar fields and roof arrays**: a solar plot is filled with
           rows of a new baked array (a 4 by 2 m panel in the existing
           `solar_panel` texture, tilted toward the equator, on an iron
           frame and two posts). Roof arrays: a smaller flat-mounted array
           on the garden tower's top terrace (the houses' roofs are cut by
           the planner and their pitch differs per preset, so a fitted roof
           array waits for the planner to carry one).
         - **Houses** for the people: two to four of the planner's presets
           (cottage, house, townhouse) whole, in a kit of whitewash, timber
           or half-timber, charted onto the real cells and cut by
           `building::cut::cut_on` exactly as a player's plan is, on the
           yard's highest ground under each (the footings below). Drawn as
           the ruins' houses are. Their windows are not lit at night in this
           step (the towns' room lights need the town's records).
         - **A terraced garden tower** in each yard: a new baked model,
           five storeys of whitewash and timber drums, each ringed by a
           planter terrace whose lip is one rounded form with a new 32 px
           hedge texture in Solaria's yellow-green; an Orchard tree on its
           top. **A glass dome over an orchard** (by roll): a new baked
           dome, its glazing a new 32 px texture with its iron ribs painted
           in, on a fieldstone plinth ring, three or four Orchard trees under
           it, the glass blended so they show.
         - **The monorail on poles**: a ring of new baked pylons round the
           yard (7 m tall, a T-head), and its beam between each two pylon
           heads, a baked straight beam set from one head to the next
           (what spans two points may be placed by code).
         - The new models are one file, `assets/models/props/solaria_props.glb`
           with its table `solaria_props.ron`, written by a committed
           `tools/art/solaria_props.py` (`--check` holds them) on the
           wall_props helpers: smooth round every curve, hard only at real
           creases, every mesh in a settlement texture at its manifest
           `repeat_m`. The two new textures (`solaria_hedge`, `glasshouse`)
           are drawn by a committed `tools/art/solaria_art.py` with their
           manifest rows.
       - **The orbital garden rings: waiting on the M41 mockup** (owner,
         relayed 2026-12-02). M41's green world has twelve leaf-covered
         rings standing round the planet at about 1.7 R (about 8,000 m from
         Solaria's centre). They are mocked up in M41 first, and the owner
         wants their surface a hex lattice wrapped on a torus: an n by m
         axial grid wrapping both ways, m even, cells of 2.83 m or 2.12 m
         with 1 m layers, a tube to ring ratio r/R of about 0.09 or less so
         the cells' spread stays within the sphere's +/-9%; a walkable
         torus world in `pbd-core` is its own later change. Nothing of them
         is built here, and no ring preview is taken.
       - Tests: 3003 carried, its heights 3002's and its tops pinned; no
         farm on any other generator; a farm's fields are tilled, its lanes
         and yard not; the same seed lays the same farm; the data validates.
       - Previews: `preview-solaria-towns-{orbit,1km,ground}.png` (3003).
24. **Metropoline's look: a high-tech city under a hazy brown sky** (owner,
    2026-12-02: "Metropoline should have high tech buildings can you make
    some mockups of that? ITs sky should be a hazy brown, dense volumetric
    fog"). Mocked up in M41 version 25's METROPOLINE tab
    (`intro-cutscene/metropoline.js`, `intro-cutscene/hexbuild.js`), in
    place of version 6's city kit tab. Not in the game yet: today the game's
    Metropoline (generator 4003, 9,600 m) has eight cities of the ordinary
    medieval towns (23y), and its sky at noon is a flat grey-lavender.
    - **On the grid, one form each.** A building stands on a cluster of
      cells (every cell within k steps of one cell), and its walls follow
      the cluster's zigzag outline. It is one loft up that outline: sections
      scaled about the centre at their foot and head, so a taper, a chamfer
      or a setback ledge continues the same faces. Storeys are 3 m (three of
      the game's 1 m layers); the tallest top is about 320 m, under the
      column's +359 m.
    - **Five kinds.** The spire (k 4 to 6, 204 to 282 m): a two-storey shop
      podium, a finned glass shaft, a chamfer in, an upper shaft, a lit crown
      and a needle with an aircraft light. The glass tower (k 2 to 4, 72 to
      186 m): a shop storey, a shaft finned every other edge, a crown. The
      hab block (k 2 or 3, 24 to 60 m): flats over shops, most of the city.
      The arcology (k 30, 170 m across, about 200 m high): ten terraces of
      five storeys, each leaning in and stepping back onto a garden ledge
      with lamps, a glass lantern and crown on top. Skyways: six-sided tubes
      with a lit strip between towers, and an elevated way at 27 m down the
      avenue on single-cell pylons. Street lamps are one tapering shaft
      flaring into a lit hood.
    - **Textures.** `tools/art/metropoline_art.py`: ten 32 px tiles, a 3 m
      storey each, in one palette for a brown sky (smoked bronze glass,
      bronze, umber, warm amber light and a little teal), each lit face with
      a `_glow` twin for night. A share of tiles is lit, picked per tile by
      a hash, so the repeat never shows.
    - **The plan.** A core and five satellite cores sprawl to 6 km, cut into
      districts by avenues along the cells' three directions every 420 m.
      Round the landmarks the fill is ten prototype buildings repeated
      (instanced), thinning past 1.8 km where the fog takes it. In the game
      this is the towns' generator's job, with the planet renderer's tiers
      far off.
    - **The air is volumetric.** After the scene a full-screen pass reads
      the depth and marches each pixel's ray (40 steps, spaced by the square
      so they crowd near the eye) through a haze of two layers: one dense at
      the ground (0.0048 /m, scale height 130 m) broken into banks by drifting
      3D noise, so the towers' feet stand in it and their tops come out, and
      a thin one up to the sky (0.00008 /m, 1,700 m) that turns the horizon
      and the far towers brown. By day the haze is lit by the hidden sun with
      forward scattering; at night it is lit from below by the city (amber,
      falling off with height and with distance from the core). Each of the
      24 nearest lamps adds its halo in closed form (the integral of a point
      light's in-scattering along the ray); the bright windows bloom into
      the fog, more where the fog is thicker. The sky behind is the same
      haze, dark brown at night with no stars through it.
    - **Seen three ways** in the one view: ORBIT (the 9,600 m world, cities
      grey sprawls under a blotched brown haze by day and lights by night),
      1 KM (the core and its sprawl into the haze), STREET (1.7 m on the
      avenue). The ground is bent onto the sphere in the vertex shader.
      Night is the default, as the cutscene comes down on the night side.
    - For the game, when it is asked for: the buildings as baked pieces
      placed by the towns' generator on the cell grid (houses stay code, the
      CLAUDE.md exception, so a tower is the building planner's pieces); the
      haze as Metropoline's sky look and the volumetric pass the rain volume
      already is; the halos from the lamps the cell light field knows.

25. **Solaria's garden rings** (owner, 2026-12-02: "mockup the torus garden
    stations please"). Mocked up in M41 version 25's GARDEN RINGS tab
    (`intro-cutscene/rings.js`), and the same stations replace the
    cutscene's twelve leafy tori round the green world.
    - **The hex torus.** A torus has Euler characteristic 0, so it takes a
      tiling of hexagons alone, with none of the sphere's twelve pentagons:
      the game's offset grid wrapped both ways, N = 532 cells round the ring
      by M = 54 rows round the tube. M is even, so the half-cell shift of the
      odd rows closes round the tube with no twist. Cells are 2.833 m (the
      ring's centre-line radius R = 239.9 m is N cells' width) and rows
      2.454 m (the tube's radius r = 21.1 m is M rows), with 1 m layers.
    - **The spread, measured.** r/R = 0.088. A cell round the ring is
      2.584 m on the tube's inner side and 3.082 m on its outer, ±8.8% about
      2.833 m, a ratio (R+r)/(R-r) of 1.193; the game's sphere spans 2.595 to
      3.101 m (-8.4% to +9.5%), so the ring's cells vary no more than the
      planet's. The info modal reads these off the page's own torus.
    - **Built flat, carried round.** The station is built on the flat grid
      (x round the ring, z round the tube, y up off the floor) with the
      game's columns, tree and lamp post, then every vertex is carried onto
      the torus, so the beds, terraces and trees are the game's own shapes
      bent with the ring.
    - **The station.** Spin is gravity (1 g on the floor at one turn in 32 s),
      so the floor is the tube's outer side and up is toward the hub. The
      floor: a water channel down the middle, paths with lamp posts, raised
      plank beds a layer up with crop beds between and cross paths every 14
      cells, and dressed-stone terraces two and three layers up the walls,
      with lawns and trees, in Solaria's yellow-green (the game's grass,
      leaves, turf and meadow tinted). The walls are the hull, 2.5 m thick,
      with rows of windows lit at night inside and out. The glazing faces the
      hub over the gardens: a triangulated frame under structural hoops every
      36 cells and two rim beams. Six spokes run to the hub and its dock.
      New tiles (hull, its glow, the glazing) by `tools/art/garden_ring_art.py`.
    - **Seen three ways**: ORBIT (twelve stations at 7,600 m round the game's
      4,800 m Solaria, with its purple sea and yellow-green land of 23y),
      STATION (one close, the planet behind), INSIDE (on
      the path, looking along the floor as it curves up ahead, the glazing
      overhead). Day and night (night: the ring in Solaria's shadow, lamps
      and windows lit). The rings turn at their 1 g rate; inside, the camera
      turns with the ring.
    - **Version 26: a flat deck** (owner, 2026-12-02: "Ring worlds, instead
      of being all.curved along the ring. Can we have a flat base?"). The
      design below is a recommendation taken (ask only with screenshots).
      The habitat's cross-section is a D: a flat garden deck across the
      ring's width, the hull's walls rising straight from its edges and
      curving into a half-elliptic vault, glazed over the gardens, arching
      toward the hub. The deck still bends gently along the ring, because
      spin gravity needs that and nothing avoids it; across the width it is
      flat. The deck is therefore a band of a cylinder, which is
      developable: the flat cell grid wraps onto it with no stretch, so its
      cells are exact, with no spread (v25's torus floor spread ±8.8%).
      Measured off the page: N = 532 cells round a deck of radius 239.9 m
      (480 m across), each 2.833 m (the chord 2.8330 m), 19 rows across at
      2.453 m, the deck 46 m wide; the vault 32 m high, the hull opaque to
      13 m with its windows and glazed above; 1 g at one turn in 31 s. On
      the deck: the channel, paths and lamp posts, raised plank beds and
      crop beds as before, then three dressed-stone terraces two, three and
      four layers up to the walls, with lawns, trees and lamps. The hull,
      glazing, rim beams, crown spine and hoops are swept round the ring
      from the cross-section with smooth normals; the hull's underside is
      flat under the deck with rounded corners; the six spokes flare into
      the crown spine. The cutscene's stations (`RINGS.far()`) take the new
      section; its shot sees them only from outside. GPU shots
      `docs/screenshots/m41-v26/` (Chrome, Metal, M4 Max).
       **Round 3 (owner, 2026-12-02, on the round-2 previews):
       "should be a thin red atmosphere over necromoria" (this replaces
       airless) and Metropoline "a hazy brown, dense volumetric fog".**
       Each world's air is more data in `world_looks.ron`, read by
       `sky::SkyLook`, every field defaulting to Tenebris's so Tenebris
       draws as it did:
       - `haze`: a multiplier on the ground's and the sea's own distance
         haze (1; `rain[5].z`, the water's `haze_weather.z`).
       - `sky_light`: an RGB multiplier on the sky's light (its SH) that
         fills the shade: a thin red sky lights little and red.
       - `sun`: an RGB tint on the star's light on the ground and on
         everything lit as the ground is (`PlanetParams::sun_tint`,
         `field_lit`'s `sway.yzw`), so a `--generator` launch is lit by
         the world's own star: Necromoria's red dwarf.
       - `fog`: a volumetric fog through the engine's height fog (the rain
         volume's closed-form fog in `water.wgsl`'s composite, which every
         drawn thing and the sky go under): its extinction at the ground
         per metre, its fall-off height and its colour, used when no rain
         drives the lane. It fogs the buildings and the far ground alike.
       Necromoria: air again, a thin red shell (Rayleigh ratios red-heavy,
       a low scale so the zenith stays dark and the stars show, a red glow
       at the horizon), no cloud or rain (`cloud_cover` 0), no grey haze
       (`haze` 0) but a faint red fog, a dim red sky light, its star's red
       sun. No generator changes: the air is the look's. Metropoline: a
       brown shell with heavy Mie, a dense brown fog among its towns that
       the far ground fades into, minimal cloud kept, its buildings
       untouched (a high-tech city is being mocked up separately).
    - **Version 26, later the same day:** the stations stand on edge, each one's axis pointed at
      Solaria, so from the station view the whole wheel is seen with the planet through its spokes
      (owner: "it was more striking when the its flipped 90 degrees, with the rings oriented
      vertical"). Each spoke's flared end is closed by a hex plate, with a skirt down onto the vault
      under it, and the inner end is capped too (owner: "ring struts missing geometry on bottom":
      seen from the gardens, the tube's open mouth showed its far walls).

       **Round 3, built (2026-12-02).** As written above, with these
       findings. The grey-lavender noon sky on Metropoline was the rain
       volume (a little rain under its few clouds draws the grey rain fog);
       a world's own fog now stands in the volume's place, so it is not
       drawn where a world names one. The grey on Necromoria's thin air was
       the shell's own Mie and too much Rayleigh: at a twentieth of
       Tenebris's Rayleigh and no Mie its sky is a dark red-orange that
       glows red at the horizon from height. The shell is kept at
       Tenebris's depth (a 0.06 share drew no colour from the ground). The
       splash and visibility passes declare the planet uniform's new
       trailing `sun_tint`, and the splash's sun takes it too. Previews:
       `preview-necromoria-{orbit,1km,ground,ruins}.png` (the ruins from
       3 m, a ruined house on the skyline) and
       `preview-metropoline-{orbit,1km,ground}.png`. Open: stars are not
       seen through Necromoria's day sky (the day veil), and the ruins'
       framing is a still from beside a site, not among it.

       **Solaria's settlements, built (2026-12-02).** As designed, with
       these findings:
       - `pbd_core::farms` (`Farms`, `plot_at`, `within`, `lay`, `FarmsData`),
         generator 3003 (`TerrainConfig::SOLARIA_V3`, its tops pinned,
         `top_material` tilling a field's grass and nothing else), the
         app's `desktop/solaria_towns.rs` (found on a thread, a farm cut
         on a thread and stood within 1,400 m, faded, gone on a switch),
         `assets/config/solaria_towns.ron` (roster `[3003]`), the baked
         `solaria_props.glb` (`tools/art/solaria_props.py`) and the two
         textures (`tools/art/solaria_art.py`, manifest rows).
       - The first scatter (420 m, any grass) put farms in the jungle,
         where the jungle's crowns closed over them. A farm is now cleared
         of wild trees out to 8 m round its plots (the record's cleared
         bit, as a town's footprint is; `Farms::within`), its middle on
         ground that rises no more than 16 m across 40 m, and the grid is
         400 m with each farm's middle in the cell's middle two fifths so
         no two farms overlap: 445 farms on Solaria, about 0.6% of its
         surface tilled.
       - The aqueduct as first laid (deck at the higher end, 3 m off the
         plots) stood 20 m and more over falling ground and was hidden by
         the jungle beside it. It now crosses a valley: of the four inner
         lanes round the yard and the four edges, the line whose ground
         falls deepest under the lower of its two ends (2.5 m at least)
         is taken, and bays stand only where the ground is under the
         deck; about one farm in eleven has one. The yard, the windmills
         and the monorail's pylons keep clear of its piers.
       - A water mill stands on the first dry cell across the flow from
         the water (`rivers::water` empty), its wheel toward the river;
         the first rule (the river's half width) put mills in wide water.
       - The garden tower's alternate storeys are `boards` (plain
         `timber` read as a brown cylinder), each storey flaring out of
         the planter under it.
       - Seen from orbit (`--view globe`, 32 km) a farm is two or three
         pixels across at 2880 by 1800: the clearings and fields show as
         faint specks, not as settlements. From 1 km the farms read: the
         purple-brown fields, the clearings, the monorail rings and the
         solar fields.
       - Not yet: rooftop arrays (the planner's roofs carry none; the
         garden tower's top is a garden); lit windows at night in the
         farm houses (the towns' room lights need a town's records);
         walking into a farm house (its solids are cut but not handed to
         the walker, as with the ruins); the monorail has no car; the
         farms are not in the cutscene's landing choice (the run passes
         whatever farms lie under it; Metropoline's `planet_frame_over`
         was not reused, as it lives with `intro.rs`). The orbital garden
         rings wait on the M41 mockup.
       - Previews (an M4 Max, fast build, 2880 by 1800 scaled to 1440 by
         900, `--weather-at 7200` for a clear sky):
         `preview-solaria-towns-{orbit,1km,ground,aqueduct}.png`.

       **Solaria, round 4 (owner, 2026-12-02):** "Yea solar world looks
       great", "Why the dirt purple? I think brown is fine", "Change water
       to teal color". The soil, tilled soil, grass side and roots of
       `verdigris_garden` are warm brown and Solaria's water teal (pushed
       beside this as its own commit). Relayed with it: the garden tower
       read as rings stacked on a cylinder. It is now one shaped form:
       - its body is one smooth surface from a fieldstone foot to its
         roof garden, each storey's wall a little irregular round and
         swelling under its top into a corbelled shelf before drawing in
         to the next (no drums, no separate planters);
       - out of each shelf the greenery grows from the wall behind it:
         tucked into the wall and climbing it in broad lobes, heaped
         unevenly over the shelf, and spilling over the lip in rounded
         tongues that taper back under the corbel, never the same height
         or width twice round; its texels keep their size down each lobe;
       - `tools/art/solaria_props.py` bakes it (`garden_tower_white`,
         `garden_tower_foot`, `garden_tower_hedge`).
       The Solaria previews are retaken on 3003 by day under a clear sky
       (`preview-solaria-flora-{ground,1km}.png`, `preview-solaria-sea.png`,
       `preview-solaria-towns-{ground,1km}.png`), and the aqueduct's is
       reframed on the arcade (`preview-solaria-towns-aqueduct.png`).

       **Metropoline the ecumenopolis (4004), designed (2026-12-02).** The
       owner: "Every inch of metropoline should be some kind of building",
       "Metropolinesl is an ecumonopolis"; and on the round-3 preview (green
       grassland with trees under a brown sky) against M41 version 25's
       METROPOLINE tab: "I looked at the history you had it right", then
       "But you changed it for some reason". The target is that tab
       (decision 24): from 1 km at night towers packed edge to edge to the
       horizon, small amber windows, near-black ground, no gaps and no
       green; by day thin towers rising out of a thick tan-brown fog; on
       the street a paved plaza, tall glass towers with amber window grids,
       skyways between them and lamps lit at the head; from orbit a dark
       globe with amber patches and a thin brown limb. Found on 4003: eight
       cities of about 480 medieval towns, green fields and trees between
       them. Nothing of the mockup's JS is ported; its look is the brief.

       - **A new generator, Metropoline v4, 4004**: 4002's ground (heights
         unchanged, a test) with `TerrainConfig::ecumenopolis:
         Some(Ecumenopolis::METROPOLINE)` and no `cities`. 4003 is carried
         untouched beside it and stays pinned. `None` on every Tenebris
         version and every other world, so no other top block moves.
       - **Every land top is paved**: `top_material` makes every dry top
         (over the sea, off the rivers) `Stone`, so no grass, sand or snow
         is left; 4004's biome sheets are all `basalt_wastes`, whose stone
         is dark hex-set paving, and the far ground fades to that sheet's
         mean, so from orbit the land is dark grey city, never green. Its
         flora roster is `Barren` with no tree density (no tree, cactus,
         tuft or flower on its land).
       - **Seas (recommendation taken, ask only with screenshots)**: the
         seas and the rivers are kept, as the city's reservoirs and
         canals: the ground under them is 4002's, so the sea and its
         shores need no new term, and a dark sea between lit coasts reads
         as a coastline from orbit. Every dry cell is built on or paved.
       - **No towns**: the site survey lists no site on an ecumenopolis
         (the medieval towns, roads and their far lights are gone); all
         of its building is the city below.
       - **Lots on the grid**: a building stands on a lot, a lattice point
         three levels over the finest (level 9 on 4004: points 8 cells,
         about 22.7 m, apart), and covers the cluster of fine cells within
         `k` steps of it (k 2 or 3), so a block's walls follow the
         cluster's zigzag outline on the real cells. The nested lattice
         puts the fine grid's axes along the lot's lines to its
         neighbours: the model is turned so its axis is the direction to
         the lot's first neighbour, and scaled across by the local cell
         width (the sphere's spread). Between lots is one to three cells
         of street, and the triangle between three lots a small plaza.
         Which building, its turn and its lamps follow from the world's
         seed and the lot's canonical address, so the same seed lays the
         same city; derived, never saved.
       - **What stands** (`pbd_core::ecumenopolis`, the shares generator
         data): hab blocks are the bulk (24 to 60 m, k 2 or 3); glass
         towers (72 to 186 m, k 3) by a district field, denser in its
         cores; spires (204 and 282 m, k 4 and 5) on lots that are also
         level-6 points, by chance, whose six neighbouring lots are left
         as their plaza; skyways (a six-sided tube) between two
         neighbouring towers both over 60 m, at a height from the pair's
         seed; a street lamp on a share of the plazas. Not on a lot any
         of whose cluster's corners is water.
       - **Baked**: `tools/art/metropoline_props.py` writes
         `assets/models/props/metropoline_props.glb` and its table: ten
         prototypes (four hab blocks, four towers, two spires), each one
         loft up the k-cluster's zigzag outline (sections scaled about the
         centre, so a taper, a chamfer or a setback continues the same
         faces), split by texture (podium, glass or hab panels, the fin
         texture on every other edge of a tower's shaft, crown, roof);
         normals hard only at the outline's real corners, a needle lathed
         smooth; plus the lamp (one tapering shaft flaring into its hood)
         and the skyway's tube, a metre long, set from wall to wall (what
         spans two points may be placed by code). Each building's foot
         carries a plinth twelve metres down in its podium texture, so a
         lot on a slope stands on its highest corner with no gap under it.
         Fins and window grids are the textures', never boxes.
       - **Textures**: `tools/art/metropoline_city_art.py` draws the game's
         copies of decision 24's tiles from `metropoline_art.py`'s own
         tile rules into `assets/textures/settlement` with manifest rows:
         each wall texture four storeys across and eight high (128 by 256
         px, 12 by 24 m), its lit windows picked per storey by a hash so
         the storeys do not repeat, and a `_glow` twin that is black where
         unlit.
       - **Drawn in chunks, merged** (the cost): a chunk is the lots whose
         nearest level-5 point (about 362 m apart) is its centre; within
         `shown_m` (1,400 m) of the eye a chunk's buildings, lamps and
         skyways are laid and merged on a thread into one mesh per
         texture, so a chunk is about ten draws and the city in view a few
         hundred, with no entity per building. A chunk fades in and out
         through the terrain's screen-door (`Faded`), never pops; all of
         it goes on a switch of world. Lit as the terrain is (`LitByField`,
         `LitLikeTerrain`).
       - **Windows lit at night**: a field-lit mesh under a `GlowsAtNight`
         root carries a flag in its row (`look.w`), and `field_lit.wgsl`
         adds its material's emissive (the `_glow` twin) by the night's
         share (`1 - daylight`), so the windows burn at night and not by
         day; no other mesh's look changes (the saucer's emissive stays
         dropped as before).
       - **The far city at night**: the far-lights uniform's spare lanes
         carry a city field (`night.y` its brightness, `z` its points'
         spacing, `w` the distance it is gone within): on an ecumenopolis
         the terrain pass lights every dry pixel at night with points on a
         3D hash grid, thinned and blotched by a district noise and
         averaged where a pixel holds several, amber, gone near the eye
         where the buildings' own windows are. From orbit the night side
         is amber patches over a dark globe.
       - **The air is 4003's**: the brown fog, the minimal cloud and the
         thin shell move to 4004 in `world_looks.ron`, with the sheets;
         `intro_worlds.ron` names 4004.
       - Tests: 4004 carried, its heights 4002's, its tops pinned, every
         dry top paved; 4003 unchanged; no site on 4004; the same seed lays
         the same lots; no two lots' clusters overlap; a lot is never on
         water; the baked models are in the file with manifest rows.
       - Previews (an M4 Max, fast build): `preview-metropoline-{orbit,1km,
         ground}.png` and the three with `-night`, 1440 wide; draw calls
         and frame times at 1 km and on the ground.
       - Not in this step: the arcology, the elevated way, aircraft
         lights on the spires, light-field lamps (the lamps' heads glow,
         the street round them is not lit by them), walking into a
         building (its solids are not the walker's).

       **Metropoline the ecumenopolis, built (2026-12-02).** As designed,
       with these findings:
       - `pbd_core::ecumenopolis` (`Ecumenopolis::METROPOLINE`, `lay`,
         `PROTOTYPES`), generator 4004 (`TerrainConfig::METROPOLINE_V4`,
         its tops pinned, its heights 4002's), no sites on it
         (`sites::generate`), `pbd_app::ecumenopolis` (the chunks, on
         threads, merged, faded), `field_light::GlowsAtNight` with
         `field_lit.wgsl`'s night glow, the far city field
         (`planet_surface.wgsl`'s `city_night_field`, the far-lights
         uniform's spare lanes), the baked `metropoline_props.glb`
         (`tools/art/metropoline_props.py`, 7,524 vertices in 54 meshes) and
         sixteen textures (`tools/art/metropoline_city_art.py`).
       - The rivers first: `planet_gen::in_river` (the noise channel's
         test) is true over about half of Metropoline's dry ground, far
         wider than any water the column floods, so with it a chunk laid
         about 55 of its 256 lots and paved half its tops. A lot and a
         paved top now ask the river's own water (`rivers::floods`): a
         river runs over its paved bed as a canal, and a chunk lays 230 to
         256 buildings.
       - Seen as first drawn: the far field as first set (gain 0.6, a lit
         share from a low district threshold) washed the night side tan
         from orbit and from 1 km; it is now 0.035 with districts lit from
         a higher threshold, amber patches on a dark globe. The windows'
         emissive at 1.6 burned pale peach; 0.7 keeps them amber.
       - **The cutscene**: the run over Metropoline is an avenue
         (`ecumenopolis::Avenue`, set by `intro_planet::begin` from the
         landing's frame: the run's line 400 m past each end, 40 m either
         side): no building's cluster or skyway stands in it, so the saucer
         flies down a street of towers at its 78 m, never through one.
         Checked in one windowed `--intro` run on a throwaway world
         (`PBD_INTRO_SHOTS`): the city stands as the saucer comes down
         (108 chunks laid over the visit, no hold) and the run is a lit
         avenue under the brown haze
         (`preview-metropoline-intro-{descent,run,run-2}.png`). No street
         view is in the cutscene's shots, so none was taken of it.
       - **Measured** (an M4 Max, the fast build, a 1440 by 900 window
         at 2x, real time, no vsync asked but the window paced at 60 Hz,
         `--time 0`, two alternated runs of each, frames after 35 s):
         4002 (the same ground, no city) against 4004, at 1 km
         (`--fly --height 1000 --pitch -25`) and on the street
         (`--fly --height 3`). Wall p50 16.7 ms in every run; p99 20.9
         and 21.1 ms against 20.8 and 21.4 at 1 km, 21.2 and 20.2 against
         20.7 and 18.8 on the street: inside the spread between repeats.
         CPU main p50 3.8 against 3.7 ms, render 3.4 against 2.9 at 1 km
         (the terrain draws fewer far pieces where the city stands). The
         city in reach: 48 chunks, 10,643 buildings in 428 merged meshes
         at 1 km; 82 chunks, 18,109 buildings in 733 meshes on the street:
         one draw a mesh in view in the main pass and again in each
         shadow cascade it reaches. A chunk lays in 3 to 6 ms on a
         thread. The GPU pass timings are not recorded on this Mac
         (`gpu_*` empty in the frame log), so the GPU cost is not split
         out; the frame holds 60 Hz with it.
       - Previews `docs/screenshots/intro-engine/preview-metropoline-{orbit,
         1km,ground}{,-night}.png` (2880 by 1800 captures scaled to 1440
         by 900, `--weather-at 7200`; the ground shots from a street at
         `--at 28.92 2.0243 --fly --height 3 --pitch 18 --yaw 180`).
       - Not yet: beyond the chunks' 1.8 km the city is the far field's
         points on flat paving, so from 1 km the towers end at a line in
         the fog rather than running to the horizon as M41's do; the
         textures have no mip chain, so far windows shimmer; the paving's
         lights set in the street (M41's) are not drawn; the sky over
         Metropoline at night keeps a glow from the brown shell's Mie at
         the horizon; and what is listed above as not in this step.

26. **Solaria's garden rings in the engine** (owner, 2026-12-02: "STOP MESSING
    WITH CUTSCENE MOCKUP, JUST BUILD IT"; approved = build). Design 25's
    version 26 stations, built from the engine's own parts, not ported from
    `rings.js` (which is read for its numbers only). Written before the code.
    - **Where they are.** Twelve stations on a circle of 7,600 m round
      Solaria's centre, 30 degrees apart, each standing on edge with its axis
      along the radial, so from outside the wheel frames the planet through
      its spokes (v26). Only while Solaria is the live planet (design 23t),
      in its planet frame (body-relative `f64` worked out by
      `pbd_core::garden_ring`, cast to render-local `f32` through the planet
      render frame, never a planet-centred `f32` that is stored). In the
      cutscene the circle is laid through the point where the inbound
      camera crosses 7,600 m, in the plane of its path, and turned so the
      nearest station's rim passes about 600 m beside it: a station is seen
      close on the way down and the rest of the ring of them across the
      planet. Outside the cutscene (`--generator 3003`) the circle is the
      equator's, for the stills.
    - **Spin and gravity are two settings, stylised on purpose** (owner,
      2026-12-02: "rings should turn a lot slower, 1 revolution per 30
      minutes", then "or 30 mins reeal life = half day in game", then "24
      mins then, it shoudld still be 1 g, we dont need super accurate
      physics on these"). A station turns `spin_per_day: 2.0` times a game
      day, one turn in `DAY_S / 2` (1,440 s, 24 real minutes at today's
      2,880 s day), its angle read off the world clock so the stations keep
      step with the day and follow `DAY_S` if it moves. The deck's gravity
      is its own setting, `deck_gravity_g: 1.0`, not derived from the spin:
      anything on the deck is pulled at 1 g toward the floor, outward from
      the ring's axis (`garden_ring::deck_gravity`). Real spin gravity at
      that turn would be a thousandth of that; the physics is stylised, as
      the owner asked. Nothing walks the deck yet (it is a cutscene), so
      the walker does not read it; the rule is there and tested for when
      something does. While the cutscene holds the clock (design 23g) the
      stations stand still, as the clock does.
    - **The deck is real cells.** The deck is a band of a cylinder, which is
      developable, so the game's flat offset hex grid wraps onto it with no
      stretch: N = 532 cells round (N x 2.833 m is the circumference, so the
      deck's radius is 239.87 m and the station 480 m across) by 19 rows
      across at 2.4534 m (the deck 45.8 m wide). Each cell is a column on
      1 m layers, in the game's materials, laid by the mockup's rules: a
      channel of still water down the middle, paths either side with lamps
      every 8 cells and cross paths every 14, raised plank beds a layer up
      with crop beds between, and three dressed-stone terraces two, three
      and four layers up to the walls, with turf and grass. **Chosen: the
      cells are meshed by a cell mesher of their own on the cylinder band**
      (`pbd_core::garden_ring::Deck`, columns of hex prisms, each top a
      hex and each side faced only where its neighbour is lower, carried
      onto the cylinder vertex by vertex), not by the planet's terrain
      mesher and not by the planner's pieces. Why: the planet's mesher and
      its tiers are built on the geodesic sphere (`dual_sphere`, its
      levels, its fine sets round one anchor on one live planet); a second
      body's cells inside the live planet's set is the per-body work of
      `per-body-rendering` and would not land before the cutscene does.
      The planner's pieces are walls, floors and roofs of buildings, not
      ground. The deck's cells are the same cells (2.833 m across flats,
      1 m layers, the same offset rows, neighbours, materials and textures),
      kept in the same packed-array way as terrain (one record per cell,
      no entity per cell), and they are "built from cells", the CLAUDE.md
      exception. Its textures are the settlement set's (`grass`, `turf`,
      `meadow`, `dirt`, `flag`, `plank`, `stone`, `still_water`), nearest,
      laid at the manifest's scale; the greens tinted Solaria's
      yellow-green. A cell's arc round the ring is exactly 2.833 m and its
      chord 2.83298 m (a test, with the row spacing and the wrap closing
      with no seam).
    - **The hull, glazing, spokes and hub are generated geometry**,
      swept round the ring from the D-section (design 25 v26): the walls
      straight up from the deck's edges with their lit windows to 13 m, the
      half-elliptic vault to 32 m glazed above the walls, the 2.5 m thick
      outer skin with a flat underside and rounded corners, the rim beams,
      the crown spine and a hoop every 36 cells; the hub with its dock and
      six spokes that flare into the spine, both ends closed (v26's caps).
      They span the whole structure and are built from its cross-section,
      the craft exception (as player-built craft are), with smooth normals
      across their curves and hard ones only at real creases. Their tiles
      are `ring_hull`, `ring_hull_glow` and `ring_glass` from
      `tools/art/garden_ring_art.py`, now also written to the settlement
      set with manifest rows (the mockup's copies are left as they are),
      and `iron`.
    - **Trees and lamps are the game's**: Solaria's orchard tree
      (`tree_kit`, as its farms draw it) scattered on the beds and
      terraces by the mockup's hash, and the baked `electric_lamp`
      (`power_props.glb`) on the paths and the top terraces.
    - **Lit as the terrain is**: every mesh is under `LitByField` and
      `LitLikeTerrain`. Out at 2.8 km over the ground the field reads open
      sky and the terrain's sun, so by day it is lit as the ground is; by
      night the lamps are room lights (`RoomLights`, night only, at most 24
      a mesh) on the deck's sections, which are cut into 19 arcs of 28
      cells so each carries the lamps over it, and the windows glow from
      `ring_hull_glow`. The terrain's sun cascades do not reach 2.8 km up,
      so the hull casts no shadow on the deck (a stated limitation).
    - **Levels of detail**: within 3 km of the camera a station is drawn in
      full (the deck's cells, trees, lamps, the hull swept in 532 steps);
      past it one cheap mesh per station (the hull at 128 steps, the deck as
      a flat textured band, the spokes and hub), one shared mesh for all
      twelve, so the ring of stations across the planet costs twelve draws.
      The full one is built once, on the first sight of Solaria, and shared.
    - Tests: the deck's cells are 2.833 m round and 2.4534 m across, the
      wrap closes, a column's neighbours are the offset grid's; the spin's
      period is `DAY_S / 2` from `spin_per_day`, and the deck's gravity reads
      1 g toward the floor; the stations stand on edge on their circle,
      clear of each other and of the planet's air.

       **Built (2026-12-02).** As designed, with these findings:
       - The deck: 532 x 19 columns, 962 orchard trees and 132 lamps
         (`Deck::lay`), meshed with the hull, hub and far mesh in about
         60 ms on a thread; the stations spawn in 3 ms. The cell tests pin
         the arc round the ring at exactly 2.833 m, the chord at 2.83298 m,
         a neighbour across at 2.833 m and the rows at 2.4534 m, the wrap
         closing with no seam; the spin test pins one turn at `DAY_S / 2`
         and the deck's pull at 1 g toward the floor.
       - The field-lit material draws no emissive map, so the windows' glow
         is a layer of its own: the hull's mesh again, 4 cm proud along its
         normals, unlit and additive in `ring_hull_glow`, shown while the
         station is in Solaria's shadow.
       - The full station cross-fades with its far mesh over 0.6 s through
         the terrain's screen-door mask (`Faded`) as the camera crosses
         3 km: the first pass cut from one to the other in a frame.
       - In the cutscene the camera comes down past 7,600 m 177.0 s into
         the voyage at about 3.5 km/s, so the nearest station passes in
         under a second (`intro-209.3` to `intro-209.8`), the wheel with
         the planet behind it; the other eleven stand round the planet as
         small rings.
       - Stills (`PBD_RINGS_VIEW`, a `--generator 3003` launch, M4 Max, fast
         build, 2880 by 1800 scaled to 1440 by 900):
         `docs/screenshots/intro-engine/rings-{orbit,close,side,inside}-{day,night}.png`
         (by day on a station with the sun 50 degrees off its axis: on the
         axis it grazes every wall and the deck); the cutscene's own frames,
         every world, `e2e-*.png` beside them, on the branch with
         Metropoline's ecumenopolis (4004).
       - Not right yet: by day the station seen from outside reads dark
         and teal against the mockup's pale ceramic (by night, and inside
         by day, it reads as the mockup does); the hull casts no shadow on
         the deck (the terrain's cascades do not reach 2.8 km up); the far
         stations' windows do not glow at night; the cutscene holds the
         clock, so the stations stand still while it plays.

27. **Every world on the route built before the voyage plays** (the owner's
    "warm up the LOD stuff before cutscenes start so that it plays
    seemlessly"; the cutscene's goal, design 23e: no frame over 33 ms).
    Measured 2026-12-02 (design 23t): each switch of world still costs about
    five frames over 33 ms, the worst 150 ms: two or three while its planet
    builds on a quarter of the cores during the crossing, one as it goes in.
    - **Built in the black hold, all of them.** While the cutscene warms
      (design 23e), every world the route visits is built on threads, on
      every core, round its landing: Sequoia, Necromoria, Metropoline (once
      its city is laid), Solaria and its rings, and Tenebris again round the
      camp for the morning. Each is kept as a `PreparedPlanet`; a switch on
      the voyage only puts the kept one in place (`install_prepared`),
      switches the generator and wears the look. No build runs during the
      voyage. The hold plays when all are kept.
    - **A build for a world other than the live one.** The terrain reads its
      generator, radius, finest level, biome sheets, towns' ground and road
      cells from process-wide state that the live planet's switch sets. A
      build for another world pins its own on the threads that build it
      (`planet_terrain::Pin`: a thread-local override read before the
      globals, carried into the build's worker threads), so the live
      Tenebris, its walker and its LOD read their own throughout. A test
      holds a pinned build's digest equal to a build made after switching
      the globals.
    - **What it costs**, measured before and after on the Mac in one
      sitting: frames over 33 ms per switch, the warm-up's length, and the
      memory the kept worlds hold (resident set, and the GPU's where it can
      be read). The kept planets are dropped as each goes in, Tenebris's last.
    - Verify: `--intro --frame-log`, the whole cutscene, old head against
      new, alternated; no frame over 33 ms at any switch.

       **Built (2026-12-02).**
       - `planet_terrain::Pin` (`Pin::new`, `enter`, `carry`) and the core's
         `settlement::ground::pin` and `roads::pin_cleared`: a thread-local
         world read before the process-wide one, counted so a read with no
         pin entered anywhere costs one relaxed load. The fine set's three
         worker spawns carry it. `tests/pinned_build.rs`: Sequoia (7,200 m,
         level 12) built pinned while Tenebris is live has the same digest
         as Sequoia built after switching, and the live radius and
         generator never move.
       - The black hold builds all five on every core; Metropoline waits on
         its city (laid on a thread from the start, 19 s), and its towns are
         stood there too, hidden, and shown as its planet goes in. A world
         built ahead has its lamps lit for the held hour on its own thread
         (`PreparedPlanet::light_for`: the tier's relight was 20 ms of the
         switch frame on Metropoline), and its tile widths measured with it
         (`log_world_scale` walked every base cell as it went in). A switch
         is then one frame: the generator, the look, `install_prepared`
         (`PLANET_INSTALL`: 1 to 4 ms).
       - **Measured** (M4 Max Mac, fast build, a window, real time,
         `--intro --frame-log`, the whole cutscene; the old head `8d8c6841`
         against this, each in a folder of its own with its own assets,
         alternated: before, after, before, after, after, before; other
         sessions' builds and games were running on the machine, and the
         first before run, at a load of 35, is left out). Frames over 33 ms
         in each switch's window (from its build to 1.5 s after it is in
         place), Sequoia, Necromoria, Metropoline, Solaria, home:

         | run | Seq | Nec | Met | Sol | home | worst | over 33 ms in play | p99 | warm-up | RSS at play | RSS peak |
         | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
         | before 2 | 37 | 8 | 19 | 3 | 4 | 147 ms | 96 | 26.7 ms | 8.2 s | 2.15 GB | 5.04 GB |
         | before 3 | 37 | 6 | 14 | 4 | 3 | 210 ms | 85 | 25.1 ms | 8.1 s | 2.10 GB | 4.97 GB |
         | after 1 | 1 | 1 | 1 | 1 | 0 | 63 ms | 20 | 23.0 ms | 26.2 s | 6.12 GB | 6.26 GB |
         | after 2 | 1 | 1 | 1 | 0 | 0 | 59 ms | 23 | 23.0 ms | 24.9 s | 6.08 GB | 6.24 GB |
         | after 3 (lamps lit ahead) | 1 | 1 | 1 | 1 | 0 | 45 ms | 53 | 23.7 ms | 25.8 s | 6.46 GB | 6.52 GB |

         The p50 is 16.7 ms in every run. `LATE_PIPELINE` in play: 3 in
         every run, before and after, all of them older (two vertex-coloured
         pipelines on the climb at home, a glass dome's at Solaria); none
         is the rings'. The GPU's own memory was not read (the M4's memory
         is unified, and the resident set holds what the process maps of
         it).
       - **Open.** The goal of none over 33 ms is not met: each switch still
         has one frame of 33 to 45 ms, the frame its planet goes in, where
         the main thread takes 20 to 32 ms of which putting the planet in
         place is 1 to 4. The rest is what follows a new planet in the
         same frame (the light field's rows read again, the far lights, the
         towns' ground), not yet attributed. The kept worlds hold about
         4 GB more resident memory through the voyage (6.1 to 6.5 GB
         against 2.1), freed as each goes in; the warm-up is 25 s against
         8, most of it Metropoline's city.
       - On the branch with Metropoline's ecumenopolis (4004, no towns to
         lay), one run with the stills taken: the warm-up is 11.4 s (all
         five built in 8.8 s), frames over 33 ms at the switches 1, 1, 0, 1,
         0 (worst 41 ms), RSS 6.8 GB at play and 7.6 GB at its peak.

28. **Round 5: the rings turn and are passed slowly, their colour by day,
    the far stations' windows, Metropoline's far city, the pre-warm's
    memory** (the owner's round-5 list, 2026-12-02; "24 mins then, it
    shoudld still be 1 g"). Written before the code; the findings under
    each are what was measured.
    - **The rings turn in the cutscene.** The cutscene holds the world
      clock (design 23g), and the spin read it, so the wheels stood still.
      The spin now reads a clock of its own while the cutscene plays: the
      held hour plus the seconds into the voyage, at the same one turn in
      `DAY_S / 2` (`spin_per_day: 2.0`); off the cutscene it reads the
      world clock as before. Nothing about the turn rate changes. A turning
      wheel's lamps (night-only room lights, 132 of them over 19 arcs) were
      packed again on every frame it turned; they now follow it a metre
      round the deck at a time, and only where the sun is low or set over
      the station (they burn only by night).
    - **The pass over the rings is slowed.** Measured off the route
      (`garden_ring` tests, a 60 degree by 16:10 view): the camera crossed
      the stations' 7,600 m circle at 3.2 km/s, and the nearest station was
      over a sixth of the frame's height for 0.6 s. Slowing at the circle
      alone did not help: as the camera came level with the station it
      looked down at the saucer and the station stood 40 to 85 degrees over
      the frame. So the way down gains one waypoint, 500 m over the circle
      (where the station is below and ahead, in the frame), at 40 m/s, 6.5 s
      after the run in and 6.5 s before the camera is low over the kit (the
      leg was 8 s, so the voyage is 5.0 s longer: 197.4 to 202.4 s), and the
      nearest station stands 650 m round the circle from the crossing (was
      860). It is data: `intro_worlds.ron`'s `rings_pass` on Solaria (speed,
      seconds in and out, height over the circle), the circle's radius the
      rings' own `orbit_m`. The cutscene's circle is worked out in one place,
      `garden_ring::Spec::cutscene_stations`, which the game and the tests
      both call. Measured after: a station over a sixth of the frame for
      5.2 s (over a third for 3.5 s); the camera never within 150 m of a
      hull (a test, every 60th of a second through the pass).
    - **The rings' colour by day: the cause is the sky light.** The hull's
      texture is pale ceramic (mean sRGB 159, 159, 144), and a face in the
      sun reads pale (the close still). The faces out of the sun read dark
      teal-green, and inside there is a green cast on one wall and a blue
      one on the other, because a terrain-lit mesh's shade is lit by the
      sky's light as a ground under it takes it (`sky_irradiance`, the L2
      coefficients): the sky's blue on what faces up, the ground's green
      (`GROUND_ALBEDO` 0.18, 0.26, 0.11) on what faces down, taken about the
      planet's radial. A station stands on edge with its axis along that
      radial, so its walls face straight up and straight down: one wall
      took the blue sky, the other the green ground, and the outer skin a
      mix of both. Not the material and not the field (the field reads open
      sky out there, as it should). Fixed: `field_light::InOrbit`, on the
      stations' roots, sets a field row's flag (`lights.z`) and by day the
      shade of such a mesh is lit by the sky's light from all round (its
      first band), grey, in the star's colour, the same on every side; by
      night it is lit as before (blended by the shader's own `daylight`), so
      the night look does not move. The glazing is still the teal of its
      own texture.
    - **The far stations' windows at night.** The far mesh drew no glow
      (the full station's windows are a layer of their own over its hull).
      The far mesh gains the same: its hull again (`FAR_STEPS` round,
      shared by all twelve), 0.3 m proud, unlit and additive in
      `ring_hull_glow`, shown per station while that station is in
      Solaria's shadow, and handed to the full station's at the middle of
      their cross-fade.
    - **Metropoline's far city.** The towers stop at `SHOWN_M` (1.8 km), so
      from 1 km they end in a line with paving beyond. Past it a far tier:
      each chunk (the same chunks, the same lay, so the same buildings in
      the same places) stands as one mesh per texture of its buildings'
      silhouettes, each a six-sided loft of its footprint (as wide as its
      walls stand) from under its foot to its roof, drawing in at the top
      as it does (a tower's crown, a spire's setback and needle), in its own
      wall texture (`metro_hab` for flats, `metro_glass` for towers) at the
      walls' 12 by 24 m repeat, roofs in `metro_roof`, lit as the terrain
      is and its windows burning at night. Out to `FAR_M` (6 km); past 3.5
      km only what stands 60 m or more (the flats are under the haze
      there). A far chunk gives way to its near chunk as that fades in
      over it, and stands again before the near one goes: the screen-door
      cross-fade every chunk already makes (no pop-in). Laid on threads,
      twelve at once, from a queue refilled every quarter second. Nothing
      about the ground changes: no new generator.
    - **Metropoline's day orbit, pale beige**: its look (rendering only, no
      ground changes): the shade's sky light from warm (1.0, 0.82, 0.62) to
      grey (0.80, 0.80, 0.82), the shell's scatter from (0.95, 0.66, 0.40)
      to a greyer brown (0.80, 0.70, 0.58) and its haze from 1.6 to 1.2; the
      dense brown fog over the ground is as it was, so the street is still
      in a brown haze. Recommendation taken (ask only with screenshots).
    - **The teal windows** were one lit window in twelve (the mockup's
      `lit_colour`); the game's tiles now take one in fifty
      (`metropoline_city_art.py` draws them with its own `lit_colour`; the
      mockup's script and tiles are untouched).
    - **Mip chains on the city's and the rings' textures** (`pbd_app::mips`):
      a PNG loads with one level, so a 32 px tile minified across the city
      sparkles. The chain is made on the CPU when the image is in (a box in
      linear light, alpha-weighted), the sampler magnifies nearest (pixels
      crisp up close) and minifies trilinear. A test holds a checker's
      chain to mid grey in linear light.
    - **The pre-warm's memory, measured.** What the 6.1 to 7.6 GB
      "resident" is: `vmmap` mid-voyage on the round-4 head showed 3.4 GB
      of it `MALLOC_LARGE_REUSABLE`, large blocks the builds freed whose
      pages macOS's allocator keeps mapped (counted in the resident set,
      not in the physical footprint the system charges the game); the
      footprint was 3.5 GB. The kept worlds themselves hold about 690 MB
      (logged with each as it is built: Sequoia 209, Metropoline 202,
      Necromoria 103, Solaria 94, Tenebris 80 MB; their base records most
      of it). Cut, as performance work:
      - the freed pages are handed back (`planet::release_freed_memory`,
        `malloc_zone_pressure_relief` on a thread of its own, 9 to 40 ms
        off the main thread) when the hold has built every world and as
        each world goes in;
      - the hold builds two worlds at once, not all five (each build runs
        on every core, so the cores stay as busy), so five builds' transient
        memory is not in flight together; Metropoline's city-laid build
        takes its turn ahead of Tenebris's, which is wanted last.
    - **The switch frame's main-thread work, attributed** (the
      `system-times` build, `PBD_SLOW_US=6000`, one run): on each switch's
      frame `pack_fine_gpu` packed the new fine set's GPU image whole,
      9 to 19 ms (its `SPENT ... tier image` lines: 17.9, 18.3, 10.9, 9.9,
      7.6 ms at Sequoia, Necromoria, Metropoline, Solaria, home), and the
      render world's `upload_planet` wrote it, about 15 ms on its own
      thread. The image is now packed ahead on the thread that built the
      world (`PreparedPlanet::pack_gpu`, after its lamps are lit for the
      held hour), and goes in through the landing's own path
      (`PreparedGpu`) when the set going in is that same set (lit for the
      hour, the reflections' reach it was packed for); else it is packed
      as before. After it no switch packs on the main thread (the two
      packs left are Tenebris's own at the start). The upload stays.
    - **Measured** (M4 Max, fast build, a window, real time, `--intro
      --frame-log`, the whole cutscene; the round-4 head `ca89468b` against
      this, alternated: before, after, before, after, before, after, after;
      other sessions' games and builds ran on the machine, load 3 to 15; the
      resident set and `footprint`'s physical footprint sampled every
      quarter second). Frames over 33 ms in each switch's window (Sequoia,
      Necromoria, Metropoline, Solaria, home):

      | run | switches | worst at a switch | over 33 ms in play | p99 | warm-up | RSS at play | RSS peak | footprint at play | footprint peak |
      | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
      | before 2 | 1 1 1 1 0 | 39 ms | 5 | 22.6 ms | 10.9 s | 6.67 GB | 7.38 GB | 3.80 GB | 7.40 GB |
      | before 3 | 1 1 0 0 0 | 38 ms | 12 | 22.4 ms | 10.6 s | 7.11 GB | 7.53 GB | 3.75 GB | 5.93 GB |
      | before 4 | 1 1 0 0 0 | 39 ms | 19 | 22.4 ms | 10.6 s | 7.09 GB | 7.42 GB | 3.90 GB | 5.92 GB |
      | before 5 | 0 0 0 0 0 | 27 ms | 13 | 22.5 ms | 10.8 s | 6.92 GB | 7.46 GB | 3.82 GB | 6.07 GB |
      | after 3 (no pack ahead) | 1 1 0 1 0 | 37 ms | 18 | 22.0 ms | 11.0 s | 3.75 GB | 5.65 GB | 3.51 GB | 4.74 GB |
      | after 4 (no pack ahead) | 1 1 0 0 0 | 37 ms | 17 | 22.2 ms | 11.0 s | 3.86 GB | 5.80 GB | 3.54 GB | 4.87 GB |
      | after 5 | 0 0 0 0 0 | 25 ms | 13 | 22.5 ms | 13.1 s | 3.73 GB | 5.76 GB | 3.46 GB | 4.63 GB |
      | after 6 | 0 0 0 1 0 | 34 ms | 11 | 22.1 ms | 11.2 s | 3.81 GB | 5.80 GB | 3.61 GB | 4.83 GB |

      The resident set through the voyage is 3.7 to 3.9 GB against 6.7 to
      7.1, its peak 5.7 to 5.8 against 7.4 to 7.5, and the footprint's peak
      4.6 to 4.9 GB against 5.9 to 7.4. The warm-up is 11 s against 10.6 to
      10.9 (13.1 in the run started at a load of 15). Frames over 33 ms in
      play are inside the spread between repeats (most are the climb out of
      Tenebris at 70 to 73 s, in every run before and after). The switches'
      frames over 33 ms were never more than one each, and vary run to run;
      what the attribution shows gone is the main thread's 8 to 18 ms pack.
    - **The pass, in the engine** (`PBD_INTRO_SHOTS`, a windowed run,
      `docs/screenshots/intro-engine/e2e-solaria-rings-slow-*.png`): the
      wheel is in frame and growing from 208 s, close and pale from 210 to
      213.5 s with the planet behind it, and leaves over the top of the
      frame by 214.5 s as the camera comes down past it; the next station
      round the circle stays small in frame after. The route's own measure
      (a sixth of the frame or more) is 5.2 s; in the shots, a third of
      the frame or more is about 3.5 s.
    - Stills (`--generator 3003` and `4004`, M4 Max, fast build, 2880 by
      1800 scaled to 1440 by 900): `rings-{orbit,close,side,inside}-{day,night}.png`
      retaken, `round5-metropoline-{1km-day,1km-night,orbit-day}.png`.
    - **Not right yet**: the glazing is the teal of its texture, so the
      vault over the deck reads teal by day; the hull still casts no shadow
      on the deck; Metropoline's towers near the eye read tan under the
      brown fog by day; a station past the terminator but out of the
      planet's shadow takes no sun (the shader's sun is cut at the local
      horizon, a ground's rule); the switches' render-world upload (about
      15 ms on its own thread) stays.

29. **Round 6: the route and the worlds** (the owner, 2026-12-03, on the
    first video of the cutscene recorded in the game). Written before the
    code; what was found and measured is added under each as it lands.
    - **The two ice planets are cut** (owner: "Let's also cut out the visit
      to the two ice planets. They don't look good right now, you didn't do
      any details for them. I don't need them anyways"). The fly-bys of
      Chloe (the pale blue giant with its moons) and Frostbite (the frozen
      world) are the voyage's two ice-blue worlds and its only fly-bys;
      both go, with Quo's lines at them ("Ooh, Chloe! ...", "Ooh,
      Frostbite! ...") and Zib's line that announced them ("Now let's go
      visit some other planets you have in your solar system"), which
      leads nowhere once they are gone, and their locale keys. From
      Sequoia's pee break the saucer climbs out (6 s) and crosses straight
      to Necromoria (the 12 s way in every far world has), so Quo's "Ahh
      that was better" runs into Zib's "Our first extra-solar stop!". The
      photographs (decision 18) were taken only at those fly-bys; they
      move to Necromoria's low run, aimed down at the wreckage. The fly-by
      machinery (`Plan::Fly`, its framing and windows) has no other user
      and is removed. Sequoia's landing frame keeps leaning the way Chloe lies, as
      it did, so nothing on Sequoia moves but the pee spot (below). The
      voyage is about 20 s shorter.
    - **Sequoia: the pee break on a stream bank** (owner: "Find a better
      location on Sequoia for peeing. We had the alien pee next a stream").
      The frame search scored a bank by the noise channel (`in_river`'s
      carve) 16 to 40 m behind Quo and "water ahead" by any fresh water or
      sea, so it settled on open grass with a pond some way off. The spot
      is now found from the real rivers (`pbd_core::rivers`, the
      version 8 drainage Sequoia's ground carries): every river reach of
      the map is a candidate, its line found where `rivers::at`'s distance
      from the line is least; Quo's spot is put on the bank a metre or two
      past the water's edge, with the kit's ahead (its -z, the way the
      camera looks past him) square across the stream, so the stream runs
      across the frame in front of him. The turn that does that is fixed
      by the spot and its heading; of the candidates whose star lands
      within 30 degrees of the planet frame's sun (the time of day moved
      as little as it can be, as before), the best has: the bank dry and
      on land, the stream 2 to 10 m wide, the water's edge 1 to 4 m in
      front of him, few trees on the bank, and land (or the stream) under
      the saucer's run. A test holds it: at the spot no fresh water, and
      `rivers::at` inside the stream's half width within 6 m ahead.
    - **Necromoria: the run over the wreckage** (owner: "I can't see any
      wreckage"). The run was placed by the ground alone (low, on land),
      and ruin sites are one lattice point in seven, about 136 m apart, so
      the run passed none. It is now steered over the densest ruins: each
      site's neighbours within 300 m are counted (`pbd_core::ruins::sites`,
      the same list the game draws), and the run's middle goes over the
      site with most (as Metropoline's goes over a city,
      `Landing::planet_frame_over`). The wreckage is made to read as
      wreckage, from 24 m up: more ruined houses a site and broken
      towers among them (a tower's stump standing, its shaft lying
      across the ground broken in pieces; baked by a committed script in
      `tools/art/`, in the settlement set's masonry, smooth normals, no
      primitive left as one). Ruins are derived and never saved, so the
      data change moves no save. If the star's low orange light and the
      dusk still hide them in the shot, the camera comes lower over the
      run (`over_m`) before any haze is touched.
    - **Metropoline: towers fade, never pop** (owner: "Buildings popping
      in and out. Something is messed up with your lod stuff. I'd like
      them to fade in"). Found in the code and the run, under "Built"
      below; the rule is CLAUDE.md's: every appearance and disappearance
      is a screen-door fade that starts when it is decided and runs over
      its fade time, near chunk, far chunk and their hand-over alike, and
      nothing is taken down in one frame while it is in view.
    - **Metropoline: traffic** (owner: "I want other random low poly
      spaceships (not flying saucers) to be transiting around the planet
      like a proper city planet"). Five low-poly ships, baked once by
      `tools/art/metropoline_ships.py` into
      `assets/models/props/metropoline_ships.glb` and its table: a shuttle,
      a hauler, a courier, a lifter and a long liner, each one lofted hull
      (smooth across its curves, hard only at real creases), in two new
      textures in Metropoline's palette (`metro_ship`, its plating
      and lit windows, and its `_glow` twin with the windows and the
      running lights), drawn by the same script with their manifest rows. In the game they fly as traffic
      (`pbd_app::traffic`): lanes between neighbouring chunk points of the
      city lattice at three heights (between the towers, over them, and
      orbit-to-ground lanes climbing to 6 km), ships spaced along each lane
      at their own speeds, every position a pure function of the seed and
      the clock, so a frame never has to remember one. Only while the live
      world is an ecumenopolis; lit as the terrain is and burning their
      windows at night; past a kilometre each ship is also a running light,
      a small unlit spot held at a pixel or two, so from orbit the
      traffic reads as moving lights. They fade in and out with the
      screen-door as their lanes come into and leave reach. Their frame
      cost is measured on and off at the same shots.
    - **Solaria: the saucer over the town** (owner: "We're a little bit off
      target here. The saucer is meant to hover over a city. But it's
      clearly in the distance"). The run was placed by the ground alone,
      so it came down over forest with a farm's hamlet in the distance.
      The run's middle now goes over a farm's yard (its hamlet of houses),
      choosing farms with an aqueduct and a windmill among their pieces
      (`pbd_core::farms::lay`, the list the game draws), by
      `Landing::planet_frame_over`, so the town is under the saucer and in
      frame while Quo says "Not one shopping mall. Tragic."
    - Nothing here changes a generator: the frames, the ruins' data and the
      traffic are derived, the ruins never saved.
    - **Built** (2026-12-03; stills `docs/screenshots/intro-engine/round6-*.png`,
      an M4 Max, the fast build, a 1440 by 900 window at 2x, other
      sessions' games and builds running beside it):
      - *The route*: the fly-bys, `Plan::Fly` and its framing are gone; the
        voyage is 182.4 s (was 197.4 + the rings' 5 s); the photographs
        moved to Necromoria's low run (`photos: true` in
        `intro_worlds.ron`), aimed down at the wreckage, so design 18 keeps
        its flashes and shutter clicks. Locale keys `intro.line.planets`,
        `.chloe`, `.frostbite` removed.
      - *Sequoia*: `Landing::pee_frame` walks the river map's reaches every
        10 m, finds each reach's line, stands Quo 0.8 m back from the
        water's edge (found by `rivers::floods`) and turns the kit so his
        ahead is square across the stream or up to 40 degrees off it. Rivers
        are few on Sequoia (364 river cells), so a 30 degree band round the
        sun found none at some times of day: the pee break may move the
        time of day up to 45 degrees (`PEE_TILT_DEG`), the other worlds keep
        30. 10 to 240 ms. A test holds the bank dry, the trickle's landing
        in the water and inside a river, for three suns. The stream in the
        still is about 5 to 7 m wide, its water in front of Quo.
      - *Necromoria*: `run_targets` ranks ruin sites by the sites round them
        within 250 m, then by their ruined houses; `Landing::planet_frame_at`
        puts the run's sight point exactly on the best one a turn reaches
        within 30 degrees of the sun (a sweep of the twist about it). The
        camera frames a world's sight while it is low over it (eased in
        and out): above and behind the saucer, looking down between the
        saucer and the sight, nearer for a lower run. `ruins.ron` has 3 to
        6 houses a site (was 2 to 4) and 1 to 2 broken towers, baked by
        `tools/art/ruin_towers.py` (`ruin_towers.glb`: a hollow sixteen-sided
        stump with a jagged, notched rim, and two lengths of its shaft
        lying, broken at both ends, in the settlement `stone` under the
        ruins' dust). A ruin's props are two levels under its faded root,
        and the field's light read `Faded` on the parent only, so they
        popped in and out with no fade; it now reads the grandparent too.
        The haze was not touched.
      - *Metropoline, the fades*: found in `ecumenopolis::sync`: (1) a near
        chunk leaving reach inside the far reach was taken down at once
        (its "far first" test could never be true, the far tier skipping any
        key a near chunk stood on), so the towers at 1.8 to 2 km faded out
        and came back as silhouettes a moment later; (2) a far chunk whose
        key came inside 1.55 km before its near chunk was laid faded out,
        leaving a hole; (3) a near chunk and the far silhouettes it replaced
        faded through the same mask at once, half the pixels drawn twice
        and half by neither, which reads as flicker. Now a chunk's near and
        far meshes hand over through `CrossFaded` (complementary masks,
        every pixel drawn once) over `FADE_S` from the moment the coming one
        is laid; a near chunk out of reach stands until its silhouettes are
        laid to take over; far silhouettes stand until their near chunk
        takes over. Every fade starts when its threshold is crossed and
        runs over its fixed time; nothing blends by distance (the owner,
        2026-12-03: "fade ins have a fixed time, not distance based for
        gradient"). Frame sequence `round6-metropoline-fade-sequence.png`
        (the descent, every 0.2 s: chunks mid screen-door at 157.4 s, whole
        by 158 s).
      - *Metropoline, the traffic*: `pbd_app::traffic`, lanes from points
        of the lattice four levels over the lots (about 725 m apart),
        nearest 160 kept, laid on a thread 48 at a time: low lanes 0.5 to
        0.9 km long kept over `ecumenopolis::tallest_m` along them (a new
        core bound, tested against `pick`) and 45 m clear of every spire's
        lot; high lanes over the spires' needles; climbing lanes to 6 km.
        The cutscene's avenue (design 23y) carries three lanes of its own,
        under the saucer (40 m) and over the camera (150 and 180 m), five
        ships each, either way, so the run shows traffic. Ships fade in
        and out over 1 s at their lane's ends and 0.8 s as lanes come into
        and leave reach; at night each is a running light of 2.2 px.
        `PBD_NO_TRAFFIC=1` turns it off (a measurement instrument).
      - *Solaria*: `run_targets` lists farms with an aqueduct and a windmill
        among their pieces, most houses first; the run's sight point
        (`sight_x_m: Some(16.0)`) is put on the hamlet's middle, so the
        saucer is over it as Quo says the line.
      - *Measured* (the traffic's frame cost; `--generator 4004 --fly
        --time 0`, at night, 1 km up and 120 m up, `--pitch -20`, 45 s a
        run, frames after 20 s, on and off alternated twice, another
        session's game running beside them, the window paced at 60 Hz):

        | run | wall p50 | wall p99 | main thread p50 | main thread p99 |
        | --- | ---: | ---: | ---: | ---: |
        | 1 km, off | 16.7, 16.7 ms | 21.4, 20.5 ms | 4.06, 5.01 ms | 8.49, 8.41 ms |
        | 1 km, on | 16.7, 16.7 ms | 20.5, 27.4 ms | 5.46, 5.60 ms | 8.69, 7.98 ms |
        | 120 m, off | 16.7, 16.6 ms | 19.7, 20.7 ms | 5.06, 5.65 ms | 7.70, 7.30 ms |
        | 120 m, on | 16.7, 16.6 ms | 19.7, 19.6 ms | 5.44, 5.18 ms | 8.09, 7.68 ms |

        The frame stays at its 16.7 ms; on the main thread the traffic
        costs up to about 0.5 ms at 1 km (some 300 ships placed a frame)
        and nothing beyond the spread on the street. The 27.4 ms p99 is
        one run; its repeat is 20.5. Not on the desktop, not `--release`.
      - *Not right yet*: the ships read as dark silhouettes with lit
        windows under Metropoline's brown night (they are lit by the
        field, as everything is), and the liner's nose is a flat pale
        patch up close; most lanes away from the avenue are over the towers
        and so over the camera in the cutscene; the running lights from
        orbit are faint dots; the pee break may move Sequoia's time of day
        up to 45 degrees; the broken tower's stump is a plain round shaft;
        the ruined houses are still small from the run's height.

    - **Round 6, second notes** (the owner on the round-6 stills,
      2026-12-03). Written before the code; what was found is under each.
      - *Far buildings darker* ("distant buildings should be darker not
        brighter lol", on the descent still at 157.4 s). Found: the far
        silhouettes shared the near towers' materials, with the windows'
        glow map at the near gain (0.7); a far chunk's glow map, averaged
        down its mip chain over a wall, is a wash of the lit share, so by
        night the whole far tier burned as a pale cream sheet, brighter
        than the near towers beside it, whose windows still resolve. The
        far tier now has its own materials: its albedo at 0.32 of the
        near's and its windows at 0.07, so by day it recedes into the haze
        and by night it stands as dark masses with a few lights. Nothing
        else about the far tier moved. Stills: the descent at 157.4 s and
        Metropoline at 1 km by day and night (`--generator 4004 --fly
        --height 1000 --pitch -25`), before and after.
      - *More ruins* ("more ruins please"): `ruins.ron` has a site at 0.4 of
        the lattice's points (was 0.15), 36 m across (was 26), 4 to 8
        ruined houses (was 3 to 6) from a wider set of the planner's presets
        (barn, inn, church and tower beside the house, cottage, workshop
        and warehouse, so some are large), 1 to 3 windmills, 2 to 4 broken
        towers and up to one great hall a site. `ruin_towers.py` bakes
        three stumps (5, 11 and 21 m, each with a battered plinth, string
        courses every 6 m and weathered sides, so none reads as a plain
        round shaft), the two fallen lengths, an L of broken wall and a
        great hall's shell (24 by 16 m, open on one side), each wall one
        piece with a jagged, breached top. A broken tower is one of three
        arrangements of them by its seed. A ruined house's room grows to
        8.5 m for the larger presets. The ruins are derived from the seed
        and data and never saved, and they are not ground: no world's cells
        move, so no new generator version. Necromoria is the cutscene's
        only, never a save's.
        Measured (M4 Max, fast build, `--generator 2003 --fly --height 40
        --time 17`, 45 s a run, frames after 20 s, the round-6 head's build
        against this one, alternated twice): main thread p50 3.81 and 4.78
        ms before against 4.39 and 4.21 after, wall p50 16.7 / 16.6 ms in
        all four, p99 20.5 and 40.6 (one run with 13 frames over 30 ms)
        against 20.7 and 21.0. A weak test: at the fly start one site stood
        in range after (775 sites on the world, was 274) and none before.
        A first pair of after runs, beside another session's game, had 29
        and 34 main-thread frames over 30 ms that the repeat did not show.
        The cutscene's run, over the densest ruins, was not measured apart.
      - *Necromoria by day*: the sight search could take the run's middle
        to a site whose sun had set once the time of day moved its 30
        degrees (its dusk is 12 degrees up), which the retaken stills
        showed as near black. A sight is now taken only where the sun
        stands at least 8 degrees over it; the test checks it.
      - *Traffic on a grid* ("traffic pattern on metropoline should be grid
        like btw"): the seeded free lanes are replaced by routes on the
        lattice the lanes start from (four levels over the lots, about
        725 m node to node), along its three axes, so the avenues of
        traffic run in the hex lots' own three directions. Each of the six
        ways (an axis, one way along it) flies its own layer, 24 m apart,
        the lowest 20 m over the tallest building any lot along the route
        may carry (`ecumenopolis::tallest_m`): a 3D street grid. A route
        runs up to seven legs node to node, straight on mostly and turning
        60 or 120 degrees at a crossing, where the ship climbs or drops to
        its new way's layer; no leg passes a spire's lot (every point of the
        spires' grid along it is asked); a route stays on its node's face of
        the icosahedron. At 6% of the nodes a vertical shaft runs from over
        the city to 6 km, ships going up and down it: the orbit-to-ground
        lanes. The avenue's lanes stay. Every ship's place is still a pure
        function of the seed and the clock, and the fades are as before.
      - *Quo's empty dialogue box* in the 161 s still: on the branch head
        with the cabin agent's dialogue fix, the box at 161 s carries its
        line ("One down side is the atmosphere is unbreathable ...").
    - **Round 6, third notes** (the owner on the 1 km night still and the
      orbit, 2026-12-03). Written before the code; found and measured under
      each.
      - *Near bright, dimming outwards, no line* ("buildings closer should be
        bright, and fade out in brightness, here tghere is a hardline
        seperating the two, make that line softer"). The far tier was dark
        and the near tier whole, so where they met at 1.8 km a ring showed.
        Now the near towers dim with their distance from the eye, a
        lighting falloff drawn only (`field_light::DimsWithDistance`, the
        row's `look.w` 2, in `field_lit.wgsl`): whole within 250 m, down by a
        smoothstep to the far tier's own level at 1.8 km (their lit albedo
        to 0.084 of itself, the far material's sRGB 0.32 in linear; their
        windows to 0.1, the far tier's 0.07 against the near's 0.7), so the
        near tier reaches the hand-over already at the far tier's
        brightness and no line shows; it also takes down the near tier's
        1 to 2 km mip wash. It is a falloff in space, steady on a still
        camera; the LOD hand-overs' screen-door fades keep their fixed time.
        The shader's constants and the Rust ones agree by hand (noted at
        both).
      - *Brown haze* ("atmosphere haze is too bright, it should be a
        brownish color"). Metropoline's air scattered nearly grey (Rayleigh
        ratios 0.80, 0.70, 0.58 at 1.6), so its limb and haze glowed near
        white. Now a smoggy brown, rendering only (`world_looks.ron`, no
        generator change): ratios 0.92, 0.56, 0.26 (red most, blue least)
        at 1.1, Mie 1.3 (was 0.8), the shade's sky light warm (0.86, 0.74,
        0.60) and the ground fog's colour browner (0.40, 0.28, 0.16).
      - *Traffic from orbit as sprites* ("traffic viewed from orbit are just
        billboard particles"). Every ship was its mesh at every distance,
        its running light beside it. Now within 1.5 km of the eye a ship is
        its mesh and past it its sprite: one quad facing the eye, shared by
        every ship (one mesh, two materials, so they draw instanced), held
        at 2.2 px as a warm running light by night and 1.4 px as a pale
        glint by day. Crossing 1.5 km (a band of 10% either side, so a ship
        on the line never flickers) starts a 0.6 s hand-over, the mesh's
        screen-door fade one way and the sprite's size the other. From orbit
        no ship is a mesh. `PBD_TRAFFIC_ALL_MESHES=1` draws every ship as
        its mesh again (a measurement instrument).
      - *Measured* (M4 Max, fast build, `--generator 4004 --fly --pitch -25
        --time 0`, at night, 38 s a run, frames after 15 s, every ship a mesh
        (`PBD_TRAFFIC_ALL_MESHES`), sprites, and no traffic, alternated
        twice; the window paced at 60 Hz):

        | view | ships as meshes | sprites past 1.5 km | no traffic |
        | --- | ---: | ---: | ---: |
        | 1 km, main thread p50 | 5.75, 5.87 ms | 5.88, 5.61 ms | 5.68, 5.61 ms |
        | 1 km, main thread p99 | 7.7, 7.3 ms | 7.0, 7.5 ms | 7.2, 8.8 ms |
        | 30 km (orbit), main thread p50 | 6.61, 6.52 ms | 3.92, 3.94 ms | 3.67, 3.67 ms |
        | 30 km (orbit), main thread p99 | 8.7, 8.7 ms | 8.2, 8.1 ms | 8.4, 8.2 ms |

        From orbit the sprites take 2.6 ms off the main thread (the field's
        light no longer read for some 300 moving ship meshes), leaving the
        traffic 0.25 ms; at 1 km nothing beyond the spread. Wall p50 is
        16.6 to 16.8 ms in every run.

30. **Round 6 (the camp and the cabin): the camp at night, the beam over the sky, the sealed cabin,
    the dialog** (the owner on the first video recorded in the game,
    2026-12-03). Written before the code; the cause under each is what was
    found in it.
    - **The camp is asleep at night** ("I asked for this guy to be asleep
      at night when he gets abducted. Missing bedroll and fire pit. New
      bedroll in main. We should redo the fire pit to the more high quality
      version found in mockup"). Found: `--intro` on a fresh world takes
      the clock as it is (09:00, `START_HOUR`), so Asleep and the beam were
      at midday; only a sleep (19:00 to 05:30) put them at night. No
      bedroll is drawn unless one is laid, and the cutscene drew no fire.
      - When it starts and the camp has any daylight
        (`Clock::daylight(up) > 0`), the clock is moved on to the camp's
        darkest hour (`Clock::to_darkest`, its local midnight) before the
        voyage is planned, so the route and the held clock are the night's.
        A sleep after dark keeps its hour. The morning is as before: the
        clock on to the camp's first light, 8 degrees up (design 23p).
      - The camp's things are the cutscene's own, on a root placed in the
        camp's frame each frame, as the cabin is: the baked bedroll
        (`bedroll.glb`, already on this branch from main's 61bfb1a0, its
        `bedroll` texture) under the sleeper when none is laid (a laid one
        is the world's, drawn by `survival_places`), and a fire pit beside
        it, lit as the terrain is (`LitByField`, `LitLikeTerrain`).
      - The fire pit is M41's (`intro-cutscene.html`, "the camp"): seven
        stones round a 0.6 m ring and two logs crossed in it, with a flame.
        Baked by `tools/art/fire_pit_model.py` into
        `assets/models/props/fire_pit.glb` and its table: each stone one
        lump, out of round and sunk a little, smooth across its body, in
        the set's `scree`; the logs round and tapered at their charred
        ends in `bark`; the coal bed between them a low mound in `embers`;
        the flame three ribbons crossed at 60 degrees in `forgefire`, cut by
        its alpha and unlit, as the smithy's forge's flame is
        (`townsfolk` design 26b). Code only places it and moves the flame
        (a flicker of its height and turn). Its light is a carried light
        at the flame (`NearLights`, warm, flickering, 8 m), which lights the
        ground, the bedroll and the sleeper as a lamp does. In the morning
        the flame is out and the light with it.
      - The game's own campfire cell keeps its look: the owner's words are
        about the camp in the cutscene, and the placed campfire is a
        terrain lamp cell. Replacing it with the baked pit is a separate
        change (task 30.10), not taken here.
    - **The beam over the sky** ("Light cone not appearing over sky
      background"). Found: the beam is additive in the transparent pass,
      and the sky is the atmosphere shell, also transparent (premultiplied,
      depth `GreaterEqual`, so it draws only where nothing opaque is). Bevy
      sorts the transparent pass by the view depth of each mesh's centre,
      and the shell's centre is the planet's: under the camera, so while
      the camera looks up at the saucer it is behind the eye and sorts
      last. The shell is drawn over the beam wherever there is sky; over
      the ground it fails its depth test and the beam stays. The beam's
      material takes a sort bias (`Material::depth_bias`, 1e8 m) so it is
      always drawn after the shell, adding to the sky as it does to the
      ground. Nothing else's order changes.
    - **The cabin is lit by its own lights only** ("Interior of ship has
      light bleeding from outside. All lighting should be for this scene
      only."). Found: aboard, the saucer's hull is hidden (only the cabin
      is drawn), so nothing shades the cabin from the terrain's sun, and
      the field at 13 m over the camp reads the open sky: the walls and
      the aliens took the day's sun and sky fill; the cabin's own walls
      are Bevy's PBR, lit by the scene's key light (15,000 lux from the
      sun's way, under the horizon at night too) and Bevy's ambient.
      While the camera is in the cabin (Aboard and the question) the view
      is sealed (`field_light::SealedView`, set by `intro_camp::seal`):
      every field-lit mesh (the aliens) reads no sky and no lamp from the
      field and takes no day (its row's `look.z` is -1, which
      `field_lit.wgsl` reads as no daylight), so the terrain's sun (gated
      by the field's sky), the sky's fill and the field's lamps are gone,
      and they are lit only by the carried lights, which are the cabin's
      own (mint overhead, mint over the console, warm at the side); Bevy's
      ambient is none and the key light is off, so the cabin's walls take
      only its four point lights and their glow maps. The key light is
      given back as the game has it when the camera leaves.
    - **Only the ship's hum aboard** ("There's water sounds in here for
      some reason. Silence only ship humm."). Found: the ambience beds are
      read at the listener, which aboard is 13 m over the camp by the
      river, and the falls' and fires' placed loops are heard from there.
      `audio::Environment` gains `sealed`: the cutscene sets it in every
      shot inside the cabin (Aboard and the question at the end) and the
      vortex. Sealed, the ambience bus is silent and the world's placed
      loops (falls, fires, the scatters, thunder) are not asked for, so
      they fade out; the cutscene's own cues (the hum, the warble, the
      music) play as before. The hum plays aboard and in the question
      (`talk::loops_at`): today it stops at `ABOARD_AT`.
    - **Zib and Quo are there before the cut** ("Characters pop in, they
      should be in there before the we transition."). Found: they are
      visited only from the first frame of Aboard, and a visited figure
      fades in over `townsfolk::FADE_S` (0.8 s), so they dithered in after
      the cut. They are now visited from 1 s before the cut (and 1 s before
      the cut into the question), under the
      beam's flash, inside the hidden cabin, and shown whole at once
      (`Townsfolk::show_now`: no fade in), so they are built and drawn
      before the first frame aboard. Their pipelines are compiled in the
      black hold already (the hold at 24 s is aboard).
    - **The dialog** ("Dialog text is blinking in and out as it
      teletypes."). Found: each new character rebuilt the row's words, and
      the kit text despawns every glyph node and spawns them again when its
      words change, so each row was torn down and built 30 times a second.
      The rows also wrapped the typed part on its own, so a word could
      start on one row and jump to the next as it finished. Now the line's
      rows are laid out once, from the whole line, when it starts, and the
      typing only shows glyphs: `KitText::typed(n)` draws the first `n`
      characters and leaves the rest clear (a colour change, no rebuild).
      - **The empty box** ("the box showed QUO with no text for a while",
        the Metropoline run). Found: the cutscene's clock holds while the
        next world is not in place (design 23t, `INTRO_PLANET hold`), and a
        line whose start the clock had just reached stayed at no character
        typed for the hold. The bar is now shown from its first typed
        character, and the warble does not play while the clock holds.
      - **Readable at 1080p.** The bar's name and rows are drawn at twice
        the kit's size (`KitText::size(2)`): at 1080p (UI scale 2) a
        letter is 4 screen pixels to a texel, where it was 2; the rows wrap
        at half the width in texels, so the bar keeps its margins and grows
        a row where it must (at most five).

    - **Built and checked** (M4 Max, fast build, a 2880 by 1800 window,
      `--intro` on fresh worlds, `PBD_INTRO_SHOTS`, `PBD_INTRO_FROM=233`
      for the end; `docs/screenshots/intro-engine/r6-*.png`): the clock is
      moved on to 02:05 at the camp; Asleep shows the bedroll, the pit and
      the fire's light on the ground; the cone stands over the stars; Zib
      and Quo are in the cabin on the first frames after the cut and after
      the cut into the question; the line types without a blink and wraps
      as it will end; the morning is 07:59 with the fire out. With
      `--audio-log`, the falls' loops stop at the cut aboard.
    - **Not right yet**: the pit's stones are dark on their outer faces
      (the fire is their only light at night; true, but they read as
      dark lumps from the Asleep shot); in one run of five the sleeper
      was not drawn at 6 s of Asleep (not seen again in 13 stills over
      2 to 7.5 s); the bus meter is read before a bus's volume, so the
      ambience bus's silence aboard is not shown by `--audio-log` (it is
      set to -100 dB); the game's own campfire cell keeps its look (30.10).

    - **The cabin lit warm orange** (the owner, 2026-12-03, after the
      round-6 stills: "change lighting inside the ship to be warm orange").
      The cabin's four lamps are a lamp's or fire's orange
      (`intro_models::CABIN_WARM`, linear 1.0, 0.52, 0.2) where two were
      the beam's mint; the glow of the well, the halo and the glyph and
      panel maps is that orange too; and the cabin's grey-green panel
      textures are drawn under a warm tint (`CABIN_TINT`), so walls and
      floor read warm rather than green. The cabin is still sealed (its
      own lights only, design above). Zib and Quo are lit by the cabin's
      carried lights (they are field-lit, the walls are Bevy's PBR) in
      the same orange (`CABIN_WARM`), so they take the room's light and
      read yellow-olive in it: the owner, on a still with a warm white on
      them instead, "I would rather aliens match the lighting". Their
      own colour is not changed. The dish's charge and shot stay the
      beam's mint: they are the aliens' machine, not the room's light.
    - **The salmon panel behind the bedroll** (the Asleep stills): a
      cell's side, a metre-high step of the ground a metre from the pit,
      burnt near white by the fire's light at that range. The pit's place
      is now one with no wall standing over it within 2.2 m (it may stand
      by a drop); where no such place is near, the first flat one.
31. **Round 6 (light): the planet's shadow, the far worlds' colour, the city's
    light on the saucer** (the owner on the first video recorded in the
    game, 2026-12-03). Written before the code; what was found is under
    each, and what was measured is added as it lands.
    - **The planet's shadow** (owner: "Ship abruptly transitioning to
      sunlight. Need to factor in umbra and penumbra of the planet and
      gradually transition ship out of the shadow of the planet. This
      special sun light case will need to be factored in for orbital
      rockets in the future. It is important we get this right").
      - Found, in the recording's log and its frames (a 22:00 camp, the
        climb out of Tenebris's night side). At 51.4 s the saucer passes
        600 m over the sea and its near copy (lit as the terrain is) gives
        way to its far copy (lit by the scene's sun times
        `system::sunlight_past`): the near copy's sun is cut at its own
        local horizon, the ground's rule, so it was dark; the far copy's
        share of the star was already 1.00, since from 600 m over a 4.8 km
        world the true horizon is 27 degrees under the local one. The
        saucer went from dark to full sun in one frame. The far copy then
        crosses Tenebris's shadow and back (57.9 to 58.5 s and 61.4 to
        61.9 s): a true penumbra, but 0.5 s at about a kilometre a second
        and with no air at the planet's edge. The garden rings have the
        same local-horizon cut: a station past the terminator but out of
        the shadow takes no sun (`InOrbit`, design 28).
      - **One rule for anything over a world** (`pbd_core::eclipse`): the
        light of the star a point sees past a world, per colour channel,
        1 for the whole disc above the air. The star is a disc of its
        angular radius; the world a disc of its own (`asin(R / d)`), so
        the share of the star's disc it hides gives the umbra and the
        penumbra (two discs on the sky, the overlap exact, as
        `sunlight_past` does). Round that disc, the world's air: the sky
        between the world's limb and its shell's (or the whole sky round
        a point inside the shell) is cut into bands by angle from the
        world's centre, each band's overlap with the star's disc taken
        exactly, and each band's light is the transmittance of a ray at
        its middle through the air (`exp(-tau * column)`; the column
        integrated along the ray through the shell, the density the sky's
        own, `exp(-h / (0.22 shell))` tapered over its last band; `tau`
        the sky's zenith depths `SKY_TAU + SKY_TAU_M`, so a grazing ray
        is reddened as the sunset is). So the star comes out from behind
        the world red and dim and whitens as it clears the air, and the
        penumbra is as wide as the star's disc and the air together. A
        world with no air has the bare discs. The ground does not use it:
        the terrain and everything lit like it keep the local-horizon cut
        and `sun_air` exactly.
      - **Who takes it**: a field-lit root marked `field_light::Aloft`
        (the saucer's near copy), or `InOrbit` (the stations). Its rows
        carry the rule's colour (two new vec4s in the row, `aloft`; zero
        on every other row, which takes the shader's path as it was), and
        for them the shader takes the row's light in place of the local
        horizon's cut and of `sun_air` (the star above the air,
        `SUN_NOW / SUN_NORM`, times the rule); the cascades are read only
        while the sun is over the local horizon. The far copy's base colour
        takes the same rule's colour, so the two copies agree at 600 m;
        `Voyage::sun_on_saucer` takes it too, against the nearest world
        of whichever system the saucer is in (it was Tenebris's only).
        A rocket or a craft out of the air takes it by carrying `Aloft`.
      - **The lighting spec.** This is a lighting rule, not a cutscene's:
        it goes into `openspec/specs/planet/light` ("The sun over a world
        is the share of its disc the world and its air leave") in the
        commit that builds it and its tests, and its delta stands in this
        change's spec until then. It is not `lighting-model`'s, which is
        the ground's sun and sky and keeps them.
      - Tests (`pbd-core`): full sun, the umbra, the penumbra's share
        moving smoothly and never backwards across the shadow's edge, the
        air reddening it (red before blue), the airless world with the bare
        discs, and the same shadow round a world off the origin.
      - The saucer's speed is the route's: at about a kilometre a second
        the air and the star's disc together still give the climb only a
        second or two of change. Written down, not changed here.
    - **The far worlds in their own colours** (owner: "Planet using fake
      stand in texture from far away that doesn't match actual planet color
      shading at all. We need to bake the planet atlas as a texture and use
      that as albedo of planet material from a distance. Not make up pixel
      art textures. Pixel art is placeholders only.").
      - Found: far off, Tenebris, Sequoia, Necromoria, Solaria and
        Metropoline are spheres in `map_<world>.png`, 128 by 64 texels
        drawn nearest (`tools/art/world_maps.py`): every land texel its
        biome's tile (0, 0) whatever its top block is, the sea one colour
        picked by hand per world, Sequoia's made from generator 1001
        where the cutscene visits 1003, lit by the scene's 15,000 lux sun.
        Sequoia's sea, picked as (42, 102, 85), reads mint; the engine's
        own sea there is near black-green (`deep_color` (0.006, 0.034,
        0.024)).
      - **Baked from the world itself** (`pbd_app::body_albedo`): for each
        texel of a 1024 by 512 map laid as Bevy's sphere lays it, the
        ground the world map reads (`pbd_core::map::base_texel`: altitude,
        biome, top block), coloured by the world map's own rule
        (`world_map::Palette`, each top block in its tile's mean from the
        sheets the world draws with, read from `world_looks.ron`; Tenebris
        its own) and the sea by its depth in the world's own water
        (`shallow_color` to `deep_color`, as the water draws it). Linear
        filtering with a mip chain, not nearest. Baked on threads when the
        cutscene starts (every world it visits, while the black hold
        builds them) and, for the catalog's bodies that have a generator
        (Tenebris, Sequoia), when the sky first draws them. The hand-made
        maps of those worlds (`map_home`, `map_*_v1`, `map_sequoia`,
        `map_necromoria`, `map_solaria`, `map_metropoline`), the
        `world_maps.py` that made them and its `body_map` example go. The
        catalog's other bodies, which have no generator, keep their M1
        maps as placeholders.
      - Measured when built: the bake's time per world and the textures'
        memory.
    - **The far world gives way to the near one in a fixed time** (owner:
      "make sure the fade in happens when you cross a threshold, fade ins
      have a fixed time, not distance based for graident"). Today the far
      sphere is hidden and the engine's planet drawn in the same frame the
      camera comes within `VISIT_RADII` (6 radii). Now, as the detail fade
      does (`detail-fade`, "a fade is a moment in time, never a place"):
      - when a visit begins (the camera crosses into it and the world is
        in place) the far sphere, drawn a little over the world's highest
        ground so it covers the planet behind it, leaves through the
        terrain's screen-door mask over `lod_fade_s` (1 s) of the
        cutscene's clock, and is gone;
      - when the camera crosses the moment `lod_fade_s` before the visit
        ends, the far sphere comes back over the planet the same way, and
        is whole when the engine's planet is switched away;
      - nothing is ever drawn half-faded by where the camera is, and the
        clock's hold (a world not yet in place) holds the fade with it.
      Shown by a frame sequence of each.
    - **Metropoline's lit city lights the saucer** (owner: "Also fix
      lighting on saucer so it's getting lights from these well lit
      buildings").
      - Found: in the run the saucer's near copy is lit by the field, and
        the city's windows are emissive only (`GlowsAtNight`): they light
        nothing, so a dark saucer flies among bright towers.
      - **The city's glow from below**: a city at night is a surface
        glowing with a mean radiance `L` (its windows' glow over its
        ground). Over a world covered by it, the light a point at `d` from
        the centre takes from it is `pi L (R / d)^2` (a glowing sphere):
        all of it among the towers, a quarter at two radii, falling as the
        square of the distance in open space. It is taken times the
        night's share at the point under it (the windows burn by it) and
        the share of dry lots round that point (no city over the sea, so
        none over the sea). `L` is measured, not tuned by eye: the `_glow`
        maps' mean in linear light times the windows' gain (`GLOW`), times
        the walls' area over the ground's from the city's own lay, times
        the share of a wall's light that leaves its street.
      - Aloft rows carry it (`aloft[1]`), and a surface takes `base L
        (R/d)^2` weighted from below (one facing down, a half facing
        across, none facing up). Nothing on the ground changes; the
        towers do not light themselves twice.
    - Stills: the climb at the shadow's edge (a sequence), each far world
      beside its close look, the far-to-near cross-fade (a sequence), and
      the saucer in Metropoline's run, before and after
      (`docs/screenshots/intro-engine/r6-light-*`).

    - **As built and measured** (M4 Max, fast build, a window at 2880 by
      1800, `PBD_INTRO_SHOTS`; stills `docs/screenshots/intro-engine/r6-light-*`
      and the contact sheet):
      - `pbd_core::eclipse::sun_seen` (24 bands, 64 steps a ray) costs 3.4
        microseconds a call; `field_light::see_the_sun` calls it once per
        `Aloft` or `InOrbit` root a frame (the saucer and the thirteen
        garden-ring roots: about 50 microseconds). Climbing straight up
        with the star 15 degrees under the local horizon of a 4.8 km world,
        the light goes from 0 at 100 m through red (0.28, 0.17, 0.05) at
        200 m and (0.75, 0.65, 0.46) at 500 m to whole at 1,200 m.
      - **A second finding, the far copy's brightness.** With both copies
        on one rule the near-to-far switch at 600 m still jumped: the far
        copy is lit by Bevy's 15,000 lux key light, which gives a face
        `albedo / pi` times the lux times the camera's exposure, about 4.6
        times the terrain's `albedo * SUN_NOW`. The far copy's colour (and
        its hull lamp) now takes that ratio, read from the key light and
        the camera each frame, so it is lit in the terrain's units.
        The same ratio is why the far worlds read several times brighter
        than their own ground up close (Sequoia's sea 0.26 against 0.027
        in linear green, the same frame pair): they are drawn by
        `far_body.wgsl` in the terrain's units, the key light's way and
        colour at `SUN_NOW`, over the ambient floor, times the share of
        the star they see.
      - The saucer in the recording's run: at 600 m the near copy now
        takes 0.95 of the star where the far copy takes 0.97 (it was dark
        against 1.00), and both are lit in the terrain's units, so the
        switch no longer jumps to a bright hull. What is left at the switch
        is the sky's fill: the near copy, inside the air, takes the sky's
        light on its iron upper hull (dark navy), the far copy none (black);
        the dome and the rim read the same either side
        (`r6-light-climb-51_2-*`, `-51_4-*`). Entering Tenebris's shadow, the light fell from 0.93
        to 0 over 1.5 s (57.0 to 58.5 s; it was 0.6 s), red last; leaving
        it the rise is still about 0.5 s (61.5 to 62.0 s): the saucer
        crosses the shadow's edge at about a kilometre a second there, and
        the air and the star's disc together are some 1.3 km wide. Slower
        is the route's to give, and is not changed here.
      - The garden rings: the stations past the terminator take the star
        through the penumbra (0.09 to 0.98 between two of them on one
        frame), where the local horizon's cut gave them none.
      - Under a sealed view (`SealedView`, design 30) a row carries no
        star and no city either.
      - **The bake**: 1024 by 512 a world, on threads, 265 ms (Sequoia,
        1003) to 735 ms (Solaria, 3003), all five while the black hold
        builds the worlds; 2.67 MB each with its mip chain, 13.3 MB for the
        cutscene's five on the GPU (the CPU copy is dropped after upload).
        Outside the cutscene only Sequoia's is baked, once, when the sky
        spawns it. Frame cost: `far_body.wgsl` does less than Bevy's PBR
        it replaces on the same spheres, and the fade sphere is drawn only
        for the second of a fade; not measured with `--frame-log` (no
        sitting was free of the other agents' builds).
      - **The far world matches the near one**: its continents where the
        engine's are (turned by the visit's frame), its sea black-green,
        its land the sheets' tan. What still differs as the cross-fade
        runs: the far sphere has no clouds and no lit air over it, and the
        star stands up to 30 degrees from where it lights the visit (the
        route's frame search moves the time of day that much at most).
      - **Metropoline's city on the saucer**: at the run's height (95 m
        over the ground) the saucer takes (0.12, 0.075, 0.033) from the
        city, (0.025, 0.016, 0.007) at 400 m, 0.01 at 7 km, none by day or
        over the sea. Its dome, rim and underside read warm in the run;
        its upper hull is the `iron` texture, 5% albedo in linear light, so
        it stays nearly black under any light this soft: a lighter hull, or
        a specular hull mirroring the towers, is the next step and is
        written here, not taken.

32. **Metropoline's traffic, mocked up for the owner (M42)** (the owner,
    2026-12-03: "if you can make a document mocking up various shuttles and
    flying cars and frieghters in metropoline I would appreciate it, so I can
    look them over and adjust", and "traffic pattern on metropoline should be
    grid like btw"). A mockup only; no game code changes with it.
    - **Where it lives.** A new page, M42 Metropoline Traffic
      (`docs/mockups/metropoline-traffic.html`,
      https://claude.ai/artifact/3gQqRtGcRxw1tuJch5qCKU). No existing
      mockup covers a city's flying traffic: M21 is rockets, M24 is chibi
      aircraft over hex hills, M38 is ground transport, and M41 shows
      Metropoline but the owner asked for it to stop changing.
    - **What it shows.** Four lineups on a tower-top deck (Shuttles, Flying
      cars, Couriers and haulers, Freighters) and a Traffic scene. The five
      ships the game flies today (design 29's shuttle, courier, hauler,
      lifter and liner) are loaded from `metropoline_ships.glb` with their
      own texture, marked "In the game now", each with a Redraw look (the
      same hull, a rounded nose, a canopy for the liner's flat pale patch,
      lighter plating: the owner found them crude up close, dark
      silhouettes). Beside them, 18 new designs: three shuttles, six flying
      cars, four couriers and haulers, three freighters, each one lofted
      hull (wings, fins, canopies, fan pods and pontoons as the hull's own
      section) with a pixel texture in Metropoline's palette and a glow
      twin for windows, canopies, fan rings, running lights and engines.
      Lit at night by the pad lamps and the craft's own lights.
    - **The grid, on the game's lattice** (version 2; the owner, on the
      engine's hex layout: "the hex layout is fine"). The Traffic tab flies
      what `pbd_app::traffic` flies since design 29's grid: avenues along
      the lattice's three axes, 60 degrees apart, from node to node (about
      725 m in the game, 200 m in the mockup so the scene fits); each of
      the six ways (0, 60, 120, 180, 240 and 300 degrees) on its own layer,
      24 m apart, over the tallest building along the route (150 to 270 m
      in the mockup); a turn at a crossing is a climb or drop there to the
      new way's layer; and at a few nodes a vertical shaft out of the city
      (6 km in the game), where craft leave the grid upward and come down
      into it. Every family shares the six layers at its own speed; spires
      stand in the blocks, off the avenues. Version 1's square grid (three
      bands of four layers, a shaft at every node) is gone.
    - **What it asks the owner.** For each craft: keep, change or drop; its
      look (variant), hull, accent and light colours and size; a note. The
      picks are saved in the page's database (collection `craft`, one
      document per craft id) and read back with `ArtifactData`. Whether the
      game's five are kept, redrawn or replaced, and whether the six
      layers and the shafts read right over the city by day and at night.
    - **After the answers.** The kept designs are baked as model files by a
      committed script in `tools/art/` (CLAUDE.md, "Models are baked, not
      built in code"), never ported from the mockup's JS; the game's ship
      table grows to carry them.
    - Screenshots taken on the Mac's GPU (Chrome, ANGLE Metal, Apple M4
      Max), each tab by day and night and at phone width.

33. **Round 7: the vortex's machines are the game's own, the tunnel
    made beautiful, and no photographs** (the owner, 2026-12-03, on the
    v2 video). Written before the code; what was found is under each.
    - **No photographs** (owner: "Remove the picture snapping stuff from
      the necronplanet flyover"). Decision 18 is withdrawn: the flashes at
      the saucer's rim, their cone and burst, the shutter cue and its three
      takes (`camera_shutter`, its `cc0_cues.json` entry and sources rows),
      the route's photo windows (`Voyage::photo_windows`, `PHOTO_AT`) and
      `photos` in `intro_worlds.ron` go. The low run over Necromoria is
      otherwise as it was. No locale key belonged to the photographs (their
      lines went with the ice worlds in design 29). M41 keeps them as the
      design record.
    - **The vortex flies the game's own models** (owner: "You generated
      fake models for this section. You should be using models I have
      approved in mockup for cars, planes, boats, rockets and buildings we
      have in game right now. And tools too"). Design 12's kit and design
      23r's machines (a lathed car, steam train, sailing ship, airship,
      aeroplane, jet, coal plant, refinery, reactor, rocket, station,
      fusion and antimatter ships, the "plank", "stick" and "capsule" the
      owner saw) were made up for the vortex; they are withdrawn with
      `tools/art/vortex_machines.py`, and `vortex.glb` keeps only its
      tunnel. Each era now flies what the game already has, or what an
      approved mockup draws, in the order the player will meet it:
      | Era | What flies | From |
      | --- | --- | --- |
      | 1, tools | the pickaxe, the axe, the shovel, the rod, the bow, the iron sword | the held tools (`held_tools.ron`, M17 Hex Tool Bench, approved for the game) and the weapons (`weapon_models.rs`, the survival weapons mockup, survey G10) |
      | 2, carts | the hand cart, the horse cart | the game's carts (`vehicles/carts/model.rs`, M38 version 2, approved) |
      | 3, boats | the canoe, the rowboat | the game's small boats (`settlement::pieces::dressing::small_boat`, the Loon of M19 and the towns mockup's harbour boats) |
      | 4, buildings and power | the windmill, the water mill, the noria, the power pole with its lamp | `power_props.glb`, `automation_props.glb` (M20 Early grid and Automation tabs, approved for build) |
      | 5, cars and trains | the early car, the small truck, the tank engine | M38 Land Transport version 2 (approved, 2026-11-22), baked by `tools/art/land_transport_models.py` into `assets/models/props/land_transport.glb` |
      - **Cars and trains are baked from M38, not drawn anew.** The game
        has no car or engine yet; M38 is the owner's approved design.
        The script follows M38's `carVehicle`, `truckVehicle` and
        `locoCar` piece by piece, at its sizes and in its paints, with
        two changes the game's rules require of a baked model: each of
        M38's boxes is a chamfered block (its edges bevelled, so nothing
        reads as a primitive stuck on; the carts did the same with M38's
        carts in `land-transport` design 12), and each round part (a
        boiler, a smokebox, a lamp, a wheel) is turned smooth. Its
        textures are M38's own paints (green, oxide, brass, black,
        rubber, canvas, leather, roof, coal, glass, red, cream) redrawn at
        32 px by `tools/art/land_transport_art.py` into the settlement set
        with their manifest rows, sampled nearest. The driver figures M38
        seats in them are left out: the vortex flies machines.
      - **Left out, said plainly.** Planes (M24 Hangar and Chibi Aircraft)
        and rockets (M21 Rockets and Landers) are drafted, not approved,
        on the tracker, and the game has no aircraft or rocket model: they
        do not fly until one is approved. The building planner's houses
        are cut onto the planet's cells (`cut_building` needs a patch and
        a chart) and cannot stand alone in the tunnel; the water mill's
        house and the windmill are the era's buildings. The raft is drawn
        from flat-coloured boxes (`vehicles/draw.rs`) and is left out; so
        is the horse in the shafts, whose baked body is drawn by the
        herd's field-lit path, which the tunnel does not have. M42's
        traffic craft are not approved and do not fly.
      - **Pacing and size.** The shot keeps its timing (five eras of
        3.2 s and a second). Each model is fitted to a size by its bounds
        so they read in proportion and in order: a tool 1.3 m, a cart
        2.8 m, a boat 3.4 m, a building 5 m, a car or an engine 3.8 m
        (the vortex's own scale, compressed so a tool is not lost and a
        mill does not fill the screen). Each flies broadside to the eye,
        turning slowly (a quarter turn over its flight, down from up to
        2.4 rad), on a ring wide enough for its size, so it can be named
        as it passes.
      - **Light.** Out in the tunnel no field reaches (design 23p), so each
        model keeps its own soft fill of its texture, and two lights stand
        in for the warp: a cool one at the eye and a warm one down the
        tunnel at its core, coloured with the tunnel as it shifts, so a
        model is lit from the front and rimmed from behind by the core.
        The held tools are vertex-coloured hexels with their shade baked
        in (as the hand draws them) and are drawn unlit.
      - **Warm-up.** While the cutscene warms (design 23), every flyer is
        shown in front of the eye once, so each of their pipelines is
        compiled before play.
    - **The tunnel made beautiful** (owner: "Make the vortex itself
      prettier"; today it is grey and white rectangular streaks on black).
      The painted `vortex_streaks` texture goes; the tunnel is drawn by its
      own shader (`assets/shaders/vortex.wgsl`, `VortexMaterial`), on the
      same baked tube, additive and unlit, with nothing rebuilt per frame:
      - three nested copies of the tube (0.55, 0.78 and 1.0 of its
        radius), each a layer of streaks, so the near and far layers slide
        past at different speeds: parallax;
      - each streak is a tapered dash, bright at its head and fading to
        its tail, with a soft glow across it; its length, width, speed and
        colour vary streak by streak from a hash;
      - the colour runs from deep blue and violet near the eye to gold and
        white down at the core, and shifts with the eras (warm at the
        start, cooling through cyan to violet at the end, M41's order);
      - the tunnel twists as it pulls in (the angle turned by distance and
        time), and its core pulses;
      - faint nebula wisps (slow noise) and sparks between the streaks.
      The uniform is updated once a frame from the shot's clock; the tube
      does not move.
    - **Checked by** stills every second through the shot, before and
      after, on one contact sheet; the intro tests; `openspec validate
      --all`; fmt.
    - **Built** (2026-12-03; an M4 Max, the fast build, a 2880 by 1800
      window, `PBD_INTRO_FROM=226` and `PBD_INTRO_SHOTS` every second from
      230.5 s to 249.5 s, the build before this round beside it; contact
      sheet `r7-vortex.png` in the session's scratchpad). The vortex's
      contents are filled by `intro_vortex::build_vortex` and staged by
      `stage_vortex`, apart from `intro::stage_after`. What was found: the
      tube's far end was an open black hole, so the core is a disc of
      light across it (layer 3 of the same shader); the first lights
      (90 and 30 million) washed the car's green to mint, so they are 40
      and 16 million and the fill 0.3; the first sizes (a tool 1.3 m) were
      lost by the core, so a tool is 2 m and the path lingers 10 to 25 m
      off before passing the eye. Every new pipeline compiles in the
      warm-up, before `INTRO_PLAY`. The rowboat seen from below reads as
      a pale hull; the tools are small beside the core.
    - **Round 7b: islands of land, and Tenebris's rockets** (the owner,
      2026-12-03, on the stills: "yea honestly I dont know how readable
      detached floating buildings are, it would be cool to have like a
      chunk of land on the buildings", and "definitely need to show the
      tenebris classic rockets and shuttles"). Written before the code.
      - **Floating islands.** Whatever stands on the ground flies on a
        chunk of land torn out of the world: real hex cells at the gold
        standard's width (2.833 m, 1 m layers; `building::plan::flat_patch`,
        the planner's own flat disc of cells on a 300 m body), cut the way
        the terrain is, in code (CLAUDE.md allows terrain and houses):
        each cell a column with the terrain atlas's own tiles
        (`tilesets/atlas.png`, a biome sheet's (0,0) ground on top, (1,0)
        the ground fading into earth for the first layer of its side,
        (2,0) earth, (3,0) stone below), sampled nearest. The underside is
        jagged: each column runs deeper toward the middle, by whole layers
        with a hash's jitter, so it tapers to a point, and two rim columns
        hang a stone or two lower. No box: it is the world's own cells.
        - the windmill, the water mill and the noria each on a ring of
          seven grass cells;
        - the carts on seven cells with a dirt road across them (the
          towns' `roaddirt`);
        - the boats on nineteen cells of sand round a pond: its seven
          middle cells sunk half a layer, with still water over them
          (`still_water`), the boat on the water;
        - two of the building planner's presets, a cottage and a house
          (`blueprints.ron`, small size), charted onto the same cells by
          `building::plan::chart_plan` and cut by `building::cut::cut`,
          the game's own planner cut, with their doors' leaves, each on
          nineteen grass cells. This is how the houses fly, which design
          33 left out.
        - The tools and the small things fly free. The power pole is
          dropped from the era to make room for the houses.
        - An island is tilted about 25 degrees toward the eye, so its top
          and what stands on it read, not only its edge; each is fitted
          to its era's size with its land (carts 4.5 m, boats 5.5 m,
          buildings 7 m).
        - *Found on the stills*: a seven-cell island's middle column ran
          two or three layers under its ring and read as a pillar, so a
          small island's middle is only the step and a half deeper; the
          atlas's pale stone read white under the models' fill, so the
          ground takes a third of it (0.12); the eye's lamp at 16 million
          washed a passing island to peach and is 6 million. A tool and
          the near islands still pass close and large.
        - *Found by the islands' test*: the disc's cells cut at layer 10
          stood 135 m under the body's radius and came out 1.56 m wide;
          the islands and their houses are cut at the layer at the radius
          (145, `column::BASE_M` being -145), where a cell is 2.833 m, and
          the test holds it.
      - **Tenebris's rockets, the last era** (owner: "definitely need to
        show the tenebris classic rockets and shuttles"; the owner calls
        them classic and wants them shown, so they are taken as approved
        for this use). They come from M21's Tenebris tab, which uses
        Tenebris JS's own parts (RubenTipparach/tenebris, MIT, pinned at
        `cc4dac54`, copied by `tools/art/tenebris_ship_art.py` into
        `docs/mockups/ship-tiers/tenebris/`): the command module, the
        medium fuel tank, the medium engine, the stage separator, the
        vacuum engine and the nose module, each a 2 m hex prism with its
        64 px sheet. `tools/art/tenebris_rockets.py` bakes three of the
        tab's stacks as M21 stacks them (each part scaled evenly to one
        game cell, its window face turned a hex step toward the viewer):
        Tenebris classic (engine, three tanks, command module), the
        two-stage orbiter (engine, tank, tank, separator, vacuum engine,
        tank, command module) and the tri-core heavy (a crewed core of
        four tanks between two nose-capped side cores of three), into
        `assets/models/props/tenebris_rockets.glb`, its sheets copied to
        the settlement set as `ten_*` with the provenance carried over.
        They fly free, last, heading into the core. Tenebris's parts are
        hex prisms with flat faces, and stay so: that is Tenebris's look.
      - **The owner's shuttle** (owner: "the tenbris classic rockets are
        in, use those and my spacehshuttle"): M21's Shuttle tab, the
        orbiter on its cradle on the stack, baked by
        `tools/art/shuttle_model.py` into `shuttle.glb` piece by piece from
        `shuStack`, `shuMountPlane` and `planeMesh("orbiter")`: the tank
        of twenty cells and its nose, the two boosters of sixteen with
        their red cones and bells, the cradle's two arms meeting the
        orbiter at a fifth and four fifths of its length (the owner's "the
        upper connector isnt connected to the shuttle" fix), and the
        orbiter's lathed hull, bevelled double-delta wing and fin, canopy
        and three bells, nose up, belly to the tank. M21's own `tex-tank`,
        `tex-booster`, `tex-fin`, `tex-engine` and its `shuTiles` sheet
        (`shu_*`). One change the game's file asks for: M21 darkens the
        belly by vertex colour where the hull faces down; here the faces
        that face down wear the same sheet darkened to M21's 0.16
        (`shu_belly`), so the line between white and black is a face's
        edge, not a blend. Era 5 flies the classic, the two-stage orbiter,
        the shuttle stack and the tri-core heavy.
      - **Timing.** The shot stays 17 s: six eras of 2.67 s and a second
        (was five of 3.2 s). The tunnel's palette gains a sixth step, a
        white-gold for the rockets.

34. **Round 7: the saucer's own lights, a brighter night, no snapping,
    a ring's fly-by and the low path over the ground** (the owner, on the
    second in-game video, 2026-12-03).
    - **The saucer's lights.** "The saucer is completely dark here. It
      should have lights." Over the camp after the abduction (about 40 to
      45 s) the saucer was a black disc on near-black ground.
      - *Finding.* The near copy (`SaucerNear`, lit as the terrain is) has
        glow maps (the rim's lamps, the dome's ports and cap), but
        `field_lit.wgsl` drops a terrain-lit mesh's emissive unless its
        root is `GlowsAtNight`, and then burns it by night only. So near
        the ground none of its lights showed. Its upper hull and collar are
        the settlement's `iron`, 5% albedo in linear light, which reads
        black under any soft light (design 31's note). The underside had
        no glow at all.
      - *The change.* A new marker, `field_light::OwnLights`, on the near
        saucer: its emissive is its own lights and burns by day and by
        night (row `lights.w` 1). `RunningLights` on the rim (row
        `lights.w` 2): its 72 lamps (four to a u) run round as a chase in
        the shader, every sixth lit full, the one behind it at 0.6, the
        rest at 0.35, three lamps a second (`RUN_*` in `field_lit.wgsl`),
        whole lamps at a time, on top of the ring's own turn.
      - Painted, not modelled (`tools/art/saucer_art.py`): a lamp's spill
        on the rim's trim round each lamp in `saucer_lamps` and its glow
        map (the hull beside a lamp lit by it); a new `saucer_hull`, light
        plating at about 30% albedo (linear 0.28, 0.30, 0.33) with dark
        seams, a rivet row and wear, for the upper hull and the collar in
        place of `iron`; a new `saucer_belly` and `saucer_belly_glow` for
        the underside, laid along its whole profile (no repeat along v),
        the alien panel with a dark seam at each step and a soft mint glow
        round the beam well, brightest at the lip and gone by the second
        step, dimmer up the well's wall. `tools/art/saucer_model.py` bakes
        the new texture names into `saucer.glb` and `saucer.ron`.
      - Kept: the lit cabin (the well's ceiling is still unlit and the
        beam's source), the beam, and round 6's climb rule (the near copy
        stays `Aloft`; its own lights are not sunlight and are not cut by
        the planet's shadow).
    - **Night ambient.** "Bump ambient light up at night time as well."
      Game-wide, not the cutscene's. It touches the `lighting-model`
      change (L2, the sky's light as SH: its night sky's moon and star
      term, `pbd_core::sky_light::sky_radiance`'s `moon_sky`) and the
      ambient that `openspec/specs/planet/light/spec.md` describes for
      field-lit things; nothing in the old model (`NIGHT_FILL`) moves.
      - *The change.* `lighting.ron` gains `night_sky_fill`, a gain on the
        sky's SH by the night's share (`sky_light::night`): one at day and
        dusk, the gain at full night. It is applied where the SH is read
        (`planet::sky_sh_pair`), so the terrain, the town and every
        field-lit prop and craft take it alike; the sky drawn, the clouds
        and the lamps are not changed. The code's default is 1 (the
        mockup's); `lighting.ron` sets it.
      - **Before**: not set (1.0). **After**: 2.5. At full night the eye's
        exposure stays at its clamped top (`exposure_max_ev` less
        `night_ev_cut`, 1.4 EV) either way, so the ground reads 2.5 times
        brighter, about 1.3 stops; the lamps, fires and windows are added
        on top as before and still read clearly over it (stills).
    - **No snapping leaving Solaria.** "When the ship leaves solaria
      there's some rotational snapping going on. Clean this up."
      - *Finding* (measured on the route at 60 Hz): leaving Solaria (about
        3:31 in the video, 181.3 s into the voyage) the camera's target up
        swings 65 degrees in 1.5 s as it climbs out of the air (the ground's
        up handed to the leg's), and the rig's roll went from 0.06 to its
        cap of 0.75 degrees a frame in one frame and ran at the cap into
        the cut. The saucer's own attitude turned from 0.2 to 2.07 degrees
        a frame and back in 0.6 s, stopping dead (its up handed from the
        ground's to the camera's by height while it climbs at 3 km/s).
        Coming down to Solaria the roll started the same way.
      - *The change* (`pbd_core::intro`): every turn of the rig eases in
        and out. The swing and the roll each keep a rate that is eased up
        to its cap and back over `RIG_EASE_S` (0.6 s) and that closes on
        its target by `RIG_CLOSE_PER_S` (2.5 a second) of what is left,
        never running at the cap until it lands. The saucer's attitude is
        now a track of its own at the rig's 30 Hz, slerped toward where it
        wants to point by the same easing (cap `SAUCER_TURN_DEG_S`, 60
        degrees a second).
      - *Test*: `every_turn_eases_in_and_out`: frame to frame at 60 Hz the
        camera's and the saucer's turn never changes by more than 0.12 of
        a degree a frame along the whole route but the jumps between
        systems (the flash). It changed by 0.69 (camera) and 0.5 (saucer)
        leaving Solaria before; now 0.098 and 0.056 at most.
    - **A fly-by of a garden ring.** "Can we have a flyby of one of the
      garden rings?" Design 28's pass (about 3.5 s, a ring at a third of
      the frame) becomes a fly-by of one station.
      - The route lays one station where the way down crosses the rings'
        circle (`RingFlyby`), and `garden_ring::Spec::cutscene_stations`
        lays the circle through it. The saucer comes down 180 m over the
        station's plane and 340 m from its axis, sweeps through the plane
        310 m from the axis beside the hub (about 60 m outside the hull),
        and out the same way below, at 52 m/s: two legs of 4.2 s.
      - The camera, eased in over 2 s before and out over 2 s after,
        stands 220 m over the plane and 400 m from the axis on the
        saucer's side (outside the ring, so its way in and out never
        crosses the hull), looking 40% of the way from the saucer to the
        hub: the wheel large, its turning deck and vault seen from above
        and across, the planet behind and below.
      - Numbers in `intro_worlds.ron`'s `rings_pass` (validated: positive,
        the path outside the hull). The far and near station cross-fade
        stays time-based (`FADE_S`). The wheel turns at the world clock's
        rate (24 minutes a turn), so it is seen turning only slowly.
      - *Test*: `the_cutscene_flies_by_a_ring`: the wheel is over two
        thirds of the frame's height for 11.2 s (8 to 12), the saucer
        passes 70 m from a hull, the camera never within 144 m, and the
        voyage is 189.3 s, 6.9 s longer than its 182.4 s.
    - **The low path over the ground.** "around 35-41 seconds the saucer
      flies under ground, needs to maintain altitiude from ground", and
      "slerp around planet center not lerp two points".
      - *Finding.* Every leg was a straight line between its waypoints in
        the system frame: low over a world that is a chord, which cuts
        under the curve between two points, and nothing knew the ground
        between waypoints. At 35 to 41 s (2 to 8 s into the voyage) the
        saucer climbs from its 13 m hover over the camp along home's orbit
        points, 5 degrees apart, and the ground round a hillside camp
        stands over that line.
      - *The change.* A leg with both ends within a radius of the same
        world is flown round that world's centre (`Around`): the direction
        from the centre slerped and the radius taken separately, at the
        share of the way the leg's own pacing has come, body-relative f64.
        Over home the route knows the ground (`Start::home_generator`, the
        world's generator; its turn is the held clock's
        `sky_from_system`): each low waypoint is lifted first, then each
        low leg carries a floor sampled every 8 m along its way, the
        highest ground within 48 m either way plus `CLEARANCE_M` (35 m,
        over trees and props), averaged over 24 m, and the path is lifted
        over it with a smooth maximum (rounded over 12 m), so it follows
        the ground gently. At the camp the floor is sunk 60 m and rises to
        whole by 80 m out, so the hover and the beam are as laid.
      - The far worlds are turned under the route by the game when it
        plans their visits (their frame depends on the held clock's sun),
        so their low legs are slerped but not floored; their runs are laid
        24 to 78 m over ground the frame search checks.
      - *Test*: `the_low_path_keeps_over_the_ground` samples the path every
        0.05 s over the real ground: home from eight hilly camps on land
        (at least 32 m over the ground past 80 m from the camp, at least
        10 m by it; least margin 2.9 m), and each far world turned as the
        game turns it under three suns (at least 15 m: Sequoia 26.0,
        Necromoria 20.0, Metropoline 62.3, Solaria 49.5). Metropoline's
        towers are not in it: its run is brought along an avenue by the
        game from the towns it lays, and the run and its climb stay in the
        avenue's vertical plane.
    - **As built and seen** (M4 Max, fast build, a 1600 by 900 point
      window, `PBD_INTRO_SHOTS`; before is the base 83ab51c1, the night's
      fill before and after on the same build with `night_sky_fill` 1.0
      and 2.5; `docs/screenshots/intro-engine/r7-lights.png`):
      - The saucer over the camp, leaving it and over Metropoline reads by
        its lit rim, ports and belly, its hull grey against the ground,
        where it was a black disc; the beam and the cabin are unchanged.
      - The night walk's trees and ground read where they were near black;
        the lamp-lit town's lamps and the torch still read well over it.
      - The fly-by: the station fills the frame from 192 to 202 s with the
        planet below it; the saucer is small beside it and, as it crosses
        the plane under the camera, often out of the frame's edge. The
        wheel turns too slowly to see turn in 10 s (24 minutes a turn).
      - Still off: the camera's last roll leaving Solaria is eased in now
        but still running at its cap when the cut comes; the far worlds'
        low legs are slerped but not floored over their real ground (task
        34.8).

35. **The walker's saved place after the cutscene** (found recording v3,
    2026-12-03; the coordinator, for the owner: "a world saved just after
    INTRO_DONE reloads with the walker about 4.8 km up").
    - *Finding.* A take loaded the world the take before had saved a second
      after `INTRO_DONE` (`tools/record_game_mac.py` deleted the save under
      the binary's folder, but the game keeps it under its working
      directory), and its walker spawned 4,847.6 m over the ground, the
      camp floating in black. While the cutscene plays, the live planet is
      each far world in turn; the walker's body stays in the physics world
      and is pushed out onto that world's ground. Metropoline's radius is
      9,600 m, 4,800 m over home's, which is the height it was saved at. The
      autosave kept writing the walker's place all the while, and nothing
      put the body back.
    - *The change.*
      - The autosave writes no pose while the cutscene drives
        (`IntroCutscene::driving`).
      - `save_roots` notes the walker's place (planet frame, as a save
        writes it) with the roots; `finish` puts the body back there with
        `walking::restore` and writes that pose to the save at once
        (`INTRO_WALKER back at the camp`).
      - A save that already holds the bad place opens with the walker stood
        on the ground under it: a restored walker more than
        `walking::RESTORED_ALOFT_M` (1,500 m) over its ground is placed on
        it (`WALKER_RESTORED`). The world itself is untouched; nothing is
        reset.
      - The record script deletes the save where the game keeps it.
    - *Test*: `a_walker_saved_far_over_its_ground_opens_on_it` (a pose
      31 m up opens where it was, one 4,847.6 m up opens on the ground).
      The cutscene's own put-back is checked in the game (quit three
      seconds after `INTRO_DONE`, reopen: the walker on the camp's ground);
      an app test of the whole cutscene is not written, as it needs the
      voyage's worlds built.

36. **A brighter night over home in the cutscene** (the owner, 2026-12-03:
    "is there some sort of brightness balance? can we fix the brightness at
    night time on planet tenebris?", then "just do it for this cutscene for
    now", and on the measurements below: "bump the ambient night light
    up?").
    - *Measured first* (M4 Max, fast build, a 1600 by 900 point window, the
      first 50 s of the cutscene filmed with `tools/record_game_mac.py`;
      base 2d7ac1a4 with the instrument below):
      - The eye does not move. Every frame of the 50 s (Asleep, the beam,
        Aboard and the climb over home) metered 1.400 EV, the night's
        ceiling (`exposure_max_ev` 2.0 less `night_ev_cut` 0.6): at night
        the meter's target is always over it, so it is clamped there; the
        field reads sky 1.0 and lamp 0.0 at the camera, by the fire (not a
        field lamp) and in the cabin alike. A fixed night exposure would
        change nothing seen, so it was dropped.
      - What differs is the light. The picture's mean (0 to 255, the
        video's luma): the camp by the fire 75 to 80, the beam 51, its
        white-out 207 to 230 (meant), the cabin 85 to 96, the climb over
        home at night 25 to 45.
      - *The instrument*: `PBD_EV_LOG=1` logs the eye each frame
        (`EYE ev target e night sky block`, `tone::meter_and_grade`). It is
        a measurement instrument and changes nothing drawn.
    - *The change* (the owner again: "still too dark at night, see what
      you can do and take screenshots"). A night fill of the cutscene's own
      on top of `lighting.ron`'s `night_sky_fill`: `intro_night_fill` (a
      gain, 1 is none) in `lighting.ron`, multiplying the night sky's fill
      by the night's share (`planet::night_fill_gain` in
      `planet::sky_sh_pair`), so the ground, the cacti, the props and the
      saucer over home are lit more by the moon and the stars.
      - It is the cutscene's only: whole while it drives the camera over
        home (the black hold too, so it is whole when the picture fades
        in), none at a far world, eased in and out over
        `INTRO_FILL_EASE_S` (1.5 s), so it goes when the cutscene ends or is
        skipped. Normal play is unchanged. The cabin is sealed (design 30)
        and takes no sky, so it keeps its look; the morning is by day, where
        the night's share is none.
      - Chosen: 3.0 (the night's fill 7.5 against today's 2.5), the
        owner's pick from the ladder below (2026-12-03: "x3 seems good"):
        the climb over home reads (ground, river, trees and the saucer),
        and the fire is still the warmest and brightest thing at the camp.
    - *The ladder* (the same build, a 1600 by 900 point window, the night's
      fill x1 today's 2.5, x2, x3, x4; the cutscene at 3, 10 and 40 s by
      `PBD_INTRO_SHOTS`; play at `--time 2` on fresh worlds; the picture's
      mean luma, 0 to 255):

      | Still | x1 | x2 | x3 | x4 |
      | --- | ---: | ---: | ---: | ---: |
      | Cutscene: the camp, 3 s | 72 | 83 | 93 | 101 |
      | Cutscene: the beam, 10 s | 40 | 44 | 49 | 52 |
      | Cutscene: the climb, 40 s | 24 | 39 | 51 | 62 |
      | Play: open ground | 52 | 67 | 72 | 76 |
      | Play: by a campfire (`--campfire 4`) | 93 | 97 | 101 | 104 |
      | Play: Holbrook's lit lane | 42 | 48 | 49 | 50 |

      - In the cutscene the eye stays at its ceiling (1.4 EV) at every
        strength, so the fill is seen whole. In play the meter answers it:
        on open ground the eye comes down from 1.4 EV at x1 to 0.5 at x4,
        and by the campfire to 0.07, so play gains far less. A brighter
        night in play would want the meter's night key raised with it (or
        `exposure_key`), not only the fill; play's default is not changed
        (the owner's to pick from the ladder).
      - *Test*: `the_intro_fill_eases_and_play_has_none` (`intro_camp`):
        the whole fill over home while it drives, none at a far world and
        in play, eased a step a frame at most, whole after 1.5 s;
        `the_night_fill_gain_multiplies_only_the_night` (`planet`): a gain
        of one changes nothing, by day nothing, at night the whole gain.

37. **Dust in the beam, not swirls** (the owner, 2026-12-03, on the Beam
    shot, 7 to 19 s: "the ufo light has some wierd swirls in it, I was
    expecting tthis to be more like dust specles, can you add that?").
    - *The finding.* `beam.wgsl` (23v) puts two value-noise terms on the
      cone: `haze` (`noise3` at 0.6 per m, scrolled up the axis, scaling the
      whole glow from 0.75 to 1.25) and `motes` (`noise3` at 5 per m raised
      to the 16th). Both are smooth noise, so each shows as soft blobs a
      few tens of pixels across that slide up the cone: the swirls. Neither
      is a speck.
    - *The change, all in `beam.wgsl`* (the beam's own material; nothing
      else moves):
      - Both noise terms go. The cone keeps its glow as it was without
        them: the depth of light across the axis, the soft core, the slant
        looking up it and the well's source, brighter at the top, fading
        down, soft at its edges, and still drawn after the sky (30).
      - Dust motes in their place, done in the shader, not as sprites: the
        pixel's ray walks a grid of 0.3 m cells through the cone (a 3D DDA
        over the stretch of ray inside the cone's bounding cylinder, capped
        at 128 cells). The grid scrolls up the axis with time (0.35 m/s);
        each cell holds at most one mote at a hashed place, more likely
        near the axis and in the last metre over the ground (the dust
        kicked up from the sand). A mote also wanders a little sideways and
        rises at its own pace inside its cell, fading in and out over its
        cell so it never pops.
      - Each mote is projected to the screen and drawn as a square of
        whole pixels, 1, 2 or 3 across (most are 1), hard-edged: crisp
        pixel specks, never a blur. Its brightness is hashed (0.35 to 1)
        and twinkles slowly (a sine at its own rate, 0.7 to 1). It takes
        the beam's light where it is, mixed half to white, so it reads as
        mint-white dust catching the light, warming near the ground as the
        beam does.
      - Only the core cone carries motes (`look.w`, its dust, is one; the
        halo's and the pool's are none), so the cost is the core's pixels
        only; a cell with no mote costs a hash.
    - *Why the shader, not sprites.* Instanced sprites would need a mesh of
      quads moved every frame and their own pass; the shader needs nothing
      new on the CPU, draws in the cone's own additive pass (so the motes
      sit in the light, after the sky), and is free where the beam is off.
    - *Checks.* Stills at 8, 10, 12 and 14 s before and after, and a 0.5 s
      sequence of the motes rising; a BEFORE | AFTER video of the Beam shot
      on Drive. The shader is checked by `beam_shader_parses`
      (`intro_models`), which runs naga's WGSL front end on it with Bevy's
      imports stubbed.

38. **The full take's notes: the white holds, lower case, the morning
    climb (owner, 2026-12-03).** On the moonlit full take:
    - "I shouldnt see the interior of the saucer like this the white should
      hold until you transition to the next scene" (at 0:18). The white
      came up only over the beam's last 14% and stopped at 95%, so the eye
      looked up into the lit well for about 3 s. Now it rises as the eye
      turns up (the beam's 50% to 60%), is whole (1.0) from then to the cut
      and the cabin starts from whole white. Pinned by
      `the_white_holds_through_the_well`.
    - "I wish you used a font THAT HAS LOWER CASE", "upper case is hard to
      read". The kit's pixel font has capitals only. The bar's name and
      line are now VT323 (the game's body face, already in
      `assets/fonts/`), in the locale's own case. The typing keeps
      design 30's rule: the whole line is laid out from its first letter,
      the untyped rest a clear span, so the words never move between rows
      and the bar never grows.
    - "it ends withthe spceship flyig into a hill lol". The morning
      saucer left along the camera's line at 60 m up over 170 m, level
      with the hills behind the camp. It now climbs 140 m as it travels
      120 m, so from the camera it only ever rises. Pinned by
      `the_morning_saucer_only_climbs`.

39. **The jerk leaving Solaria, and Metropoline's tiers (owner,
    2026-12-03).** Two notes on the moonlit full take:
    - *The jerk.* "notice this sudden teleport or jerky motion, we should
      eliminate that", "the flight is relatively smooth" (3:38 to 3:40, the
      saucer climbing away from Solaria against the stars).
      - *The finding, measured off the raw take.* Frame by frame (60 fps,
        phase correlation of the star field with the saucer masked out),
        the stars drift 0 to 4 px a frame through the climb, and at
        3:40.60 the whole field changes in one frame (correlation peak
        0.05 against 0.8 on either side) while the saucer stays where it
        was. The log puts that frame on the end of Solaria's visit (its far
        sphere back, `INTRO_FAR_FADE` 5% at 220.63). Nothing moved: the
        star field turned.
      - *The cause.* While a world is visited the camera is placed in that
        world's frame (`VisitFrame::turn`, chosen so its star stands on the
        held clock's sun), and everything the cutscene draws round it is
        turned by `Now::turn`, which is that frame's. The engine's star
        field is not: `scene::turn_stars` turns it by the sky clock's
        `sky_from_system`, Tenebris's turn. So during every visit the stars
        stood at the wrong angle to the rest of the system, and as the
        visit began or ended and the camera went from one frame to the
        other, the field snapped by the difference of the two turns: a jump
        of tens of degrees in one frame, at each world's arrival and
        departure. This is the "rotational snapping when the ship leaves
        Solaria" the project saw before.
      - *The change.* While the cutscene places the camera, the star field
        is turned by `Now::turn`, the same turn the camera and the far
        bodies are, after `intro::settle` in the same frame
        (`intro::turn_stars`). Seen from the camera a star then stands at
        the system direction the route looks along, whichever frame the
        camera is placed in, so a visit's edge changes nothing on screen.
        Play, and the cutscene's camp, keep the sky clock's turn (there
        `Now::turn` is it).
      - *Test.* `the_stars_hold_still_across_a_visit_edge` (`intro`):
        with a visit's frame and home's turned far apart, a star's
        direction in the camera is the same on both sides of the edge, and
        the old turn is shown to jump.
    - *Metropoline's banding.* "theres like this banding LOD crap that
      sould be fixed" (from a few km up at night near the limb: long
      smeared streaks and a dithered, blotchy boundary), and then (the
      owner, the same day, on a crop of a warm near tier beside a
      near-black far one with a hard seam): "I dont really like your
      artifical diming of distant towers because they dont really look
      good. I would rather all LODs just use the same damn texture so they
      always have the same brightness or somethign? idk why you are doing.
      these buildings next to each other is inconsitent".
      - *The finding* (`PBD_INTRO_FROM=150`, stills at 155.5 to 160 s).
        Three things draw a tower, and they disagree: the near chunks
        (within `SHOWN_M`, 1,800 m: the baked buildings, `GLOW` 0.7), the
        far silhouettes (to `FAR_M`: the loft, its albedo at `FAR_SHADE`
        0.32 and its windows at `FAR_GLOW` 0.07, a tenth of the near), and
        between them the near towers' own dimming with distance
        (`DimsWithDistance`, `field_lit.wgsl`'s `CITY_DIM_*`, round 6's
        "distant buildings should be darker" and "buildings closer should
        be bright, and fade out in brightness"). So the same tower is three
        brightnesses by which tier draws it. As the saucer comes down, the
        hand-over runs across most of the screen at once, and its
        screen-door cross-fade is between two pictures that do not match:
        that is the blotchy band. The far tier's windows, at a tenth
        and averaged down their mips, read as flat smears.
      - *The change, render side only* (no generator change; saves are
        untouched): every tier wears the same material. A texture has one
        material, white albedo and the windows at `GLOW`, shared by the
        near chunks and the far silhouettes; `FAR_SHADE` and `FAR_GLOW` go;
        `DimsWithDistance`, its row's `look.w` 2 and the shader's
        `CITY_DIM_*` falloff go. The far loft already lays the wall
        textures at the art's own repeat (`WALL_REPEAT_M`, the baked
        towers'), so a tower is the same texture and the same brightness
        whichever tier draws it, and the cross-fade is between two pictures
        that match. Only real light differs with distance: the sun, the
        field light, the haze. This replaces round 6's distance dimming of
        the towers (design 29's "far buildings darker" and its near
        falloff).
      - *Test.* `every_tier_wears_the_same_material` (`ecumenopolis`):
        every texture the near buildings and the far silhouettes draw with
        is lit as white with its windows at `GLOW` (the two tiers share one
        material a texture by construction: `material` no longer takes the
        tier), and `field_lit.wgsl` has no `CITY_DIM` falloff left.
    - *Checks* (the Mac, `PBD_INTRO_FROM=152`, the same runs with the binary
      before and after). Stills: `docs/screenshots/intro-engine/jerk-banding-stills.jpg`.
      Video: `pale-blue-dot-intro-jerk-banding-before-after-1080p60.mp4` on
      Drive. Measured on the takes (star-field phase correlation, one frame
      to the next, saucer masked): before, at Solaria's visit end the match
      falls to 0.05 in one frame with a random shift; after, nothing below
      0.15 between the climb and the jump (the median is 0.68 in both). The
      Metropoline shots show the far tier at the same brightness as the near
      one; at the limb the sunlit far tier is now pale, which is the real
      sun on it, no longer darkened. The full cutscene is the main session's
      take (38.4).

41. **The Sequoia pass: tree sizes, the late fine set, trees that vanish
    (owner, 2026-12-03).** On the full take, 1:16-1:20, the saucer coming
    down over the sequoia forest ("Ooh, nice trees. Very private."): "tree
    sizes inconsitent, tree LOD is broken, when camera zooms in tree
    disapears".
    - *What the take shows* (frames at 74-82 s, and the same moments shot
      again with `PBD_INTRO_FROM=68 PBD_INTRO_SHOTS`): bare hex ground to
      76 s; then flat orange crosses and crown caps many times a tree's
      size, with giant hex cells under them; then, as the camera comes in,
      whole patches round the saucer bare; then, at about 78.3 s, the real
      trees at their own size.
    - *Cause one: the fine set is a second late and laid for the wrong
      height.* The camera falls from 6,200 m (74 s) to 580 m (76 s) and
      97 m (78 s), and crosses 700 m of ground a second. A fine set is laid
      for the camera's height when it is asked for (`live_bands_m`: from
      height h a band reaches `sqrt(B^2 - h^2)`, none once h >= B), takes
      0.1-1.3 s to build, and then waits for the last landing's 1 s
      dissolve, so one lands a second. The log of the take: set 49 asked
      for at 1,362 m lands at 75.7 s with bands [1080, 0, 0, 0] m (only the
      coarsest fine level); set 50, asked for at 406 m, lands at 76.7 s with
      [1710, 782, 188, 0] while the camera is 130 m up and 700 m from its
      anchor; set 51, the first with all four, lands at 77.7 s. So for two
      seconds the ground under the camera is one to three levels coarser
      than the camera's height wants. The set's horizontal lead
      (`led_anchor`) does not help: it drops any speed over 400 m/s as a
      jump, and it never looks down.
    - *Cause two: a tree's size is its record's level.* Trees stand on the
      four fine levels; a coarse record stands the tree of the finest cell
      at its centre (the same roll, the same place), and the card draw
      widened it twice per level coarser and made it `sqrt` of that taller
      (`grown`, `distance-lod-fade`), so the far forest kept its cover: 8x
      as wide and 2.8x as tall on the coarsest fine level. Seen from 300 m
      over a coarse set that is the "flat orange blobs": crowns and caps
      40-80 m across, beside near-model trees at their own size. When the
      finer set lands, each giant is replaced by the different, smaller
      trees of the finer records, so where the giant stood and the finer
      cells roll fewer trees there is ground: the vanishing patches, the
      dissolve running from one tree pattern to an unrelated one.
    - *Not the cause:* the ring tiers (near model, mid and far cards) are
      decided by the time fade at the camera itself, not the walker
      (`TreeFade`, design 13.3 of `flora-v2`), and their sizes agree.
    - *The fix, render side* (no generator change, so every save keeps its
      trees cell for cell):
      1. **One size in every tier.** The card draw stands every tree at its
         own size (`grown` gone). A coarse record still stands the tree at
         its centre, which is the same tree, at the same place and size, as
         the finest record there; coming in, a finer set only adds the
         trees between, through the landing's dissolve (a moment in time).
         So a tree never shrinks, grows or is swapped for another as the
         camera comes in. The cost: from high up, far from the camera, the
         forest is the real trees thinned (a quarter of them per level
         out), not giants; from the ground the coarse levels are past
         450 m, where the trees overlap along the line of sight anyway.
      2. **The fine set laid for where the camera will be.** A set is asked
         for with a look-ahead: the camera's place when it will land
         (the hold left for the last dissolve, plus the last build time)
         and over the second it then stands (one dissolve more). The bands
         are laid for the lowest of those heights, and the anchor at the
         camera's place halfway through, kept within half the second
         band of where it is now. Where the look-ahead comes from:
         - the cutscene, which knows its route, publishes the camera's
           planet-frame place at 0.25 s steps two seconds ahead while it
           visits a world (`LodLookahead`);
         - in play, the camera's own velocity, now in three dimensions
           (falling counts) and up to the speed of a ship, with a jump
           (over 2 km in a frame) still not a velocity.
         The trigger asks for a set whenever the set standing was laid for
         less than the look-ahead wants. Capacity is unchanged: a band laid
         for a lower height is at most the band on the ground, which the
         records were always sized for.
    - *Checks.* Stills at 74-80 s every 0.25 s before and after; one
      BEFORE | AFTER video of the pass on Drive. Tests: the look-ahead's
      height and anchor (`lookahead_*` in `planet_lod`), and that the card
      draw no longer reads the band for its size (`shader_tests`).
    - *What it showed* (stills `docs/screenshots/intro-engine/tree-lod-before-after.jpg`,
      the same moments of the pass shot with `PBD_INTRO_FROM=68
      PBD_INTRO_SHOTS`; play from 120 m and on foot in a jungle,
      `tree-lod-play-before-after.jpg`): the first set laid for the ground
      lands at 75.1 s instead of 77.7 s, every tree is at its own size from
      the first, the forest fills in round the saucer as finer sets land, and
      no patch goes bare. In play from 120 m up and on foot the far forest
      looks the same: it is closed along the line of sight either way.
    - *Frame cost* (the M4 Max Mac, `fast` profile, 1600x900, the pass t
      72-86 s with `--frame-log`, old and new interleaved, each run started
      only with no other game, OBS or rustc running for 20 s): wall time mean
      17.4 / 16.9 ms before, 16.9 / 16.9 after; p95 22.0 / 20.3 before, 20.2 /
      20.1 after; p99 23.2 / 23.1 before, 24.0 / 25.5 after. No difference past
      the spread between repeats. (Runs taken while another session recorded
      with OBS were thrown out: every one of them, old or new, had 100 ms
      frames.) A release perf suite was not run.
    - *The owner on the thinned forest (2026-12-03), on the after stills at
      76.8 and 77.2 s:* "this doesnt make sense either, you should have
      dense billboard trees like the other planets, then trees get replaced
      with detailed ones close up". Thinning is rejected. What replaces it:
      1. **Every tree a coarse record covers stands as a billboard.** A
         record at a coarse fine level stands, besides the tree at its
         centre, a billboard for every other finest cell it covers: the
         finest lattice points nearer its centre than any neighbour's (its
         hexagon on the lattice of its icosahedron face, half-open so two
         records never both take one), up to 63 on the coarsest fine level.
         Each is rolled exactly as the finest record there will roll it:
         the same id (`old_hash` of the finest address, which the shader
         builds from the record's exact key, `spare.y`), the same density,
         ground and felled list, read from the coarse record's own biome
         word. It stands at that cell's direction (the same midpoint
         descent `cell_key::direction` makes), on the coarse cap, at the
         tree's own size. So the far forest is as dense as the near one,
         and each billboard is a tree that will be there.
      2. **The billboard is the far cards.** It is the same baked impostor
         the far ring already draws (cards 0 and 2, the X, and the crown cap
         seen from above: `crossed-tree-cards`, never turned to the eye),
         lit and textured as the trees are, from the species' kit.
      3. **The hand-over is the landing.** When the finer set lands, that
         point is a record's centre tree, drawn by the card path (far
         cards, mid cards, then the near model inside its ring), and the
         set's 1 s dissolve swaps the one for the other at the same place
         and size; the near model takes over from the cards by the ring
         tiers' fixed-time fade, as before. Nothing thins, nothing goes
         bare, nothing is a giant.
      4. **Where it cannot.** A coarse record astride an icosahedron edge
         stands only the billboards on its own face (the far side's ids
         are its neighbour face's): a strip one coarse cell wide along the
         30 edges is half as dense far off. A billboard rolls on the coarse
         record's ground and biome, so at a biome's edge a few stand where
         the finer ground then grows none, and leave through the dissolve.
      - *How.* The cull lists the billboards into a list of their own
        (`far`, binding 9; an entry is the record's index, the tree's
        lattice step from the record's centre and the partition mark),
        drawn by one more indirect draw (`args[20]`, 18 vertices from
        `FAR_TREE_FIRST_VERTEX`), which runs the card draw's own code with
        the finest cell's id and direction. The lattice arithmetic (the
        key's unpacking, `old_hash`, `cell_key::direction`'s descent, the
        ownership rule) is one block of text in both passes, held together
        and to `pbd_core`'s icosahedron by tests. The billboards take the
        sun's shadows but are not listed into its cascades, so they cast
        none; the trees of the records themselves still do.
      - *Cost.* A forest 1,800 m round holds of the order of a million
        trees, a third of them in view. On the pass (the M4 Max Mac, `fast`,
        1600x900, vsync on, t 72-86 s, old and new interleaved on a quiet
        machine) the frame holds 60 Hz either way: wall time mean 16.8 /
        16.8 ms before, 16.9 / 16.9 after; p95 20.4 / 20.0 against 20.5 /
        19.9; p99 22.0 / 21.5 against 23.3 / 23.0, a millisecond worse at
        the tail. An unpaced (`--no-vsync`) sitting, which would show the
        GPU's headroom, was not run: the main session's recording had the
        machine.
      - *What it shows* (`docs/screenshots/intro-engine/tree-lod-v2-before-after.jpg`,
        t 75.5-79.5 s, the old build from its own shaders against the new):
        the forest stands dense from 75.5 s, from 1 km up, at its trees'
        own size, where the old build showed bare giant hexes until 77 s
        and then giant crowns; it never thins or goes bare as the camera
        comes in. The owner waived the BEFORE | AFTER video ("the shots you
        showed are good enough").

42. **The pee break at the water's edge, on the water the game draws**
    (the owner, 2026-12-03, on the full take at 1:29: "also beach or river
    bank, common man!"; in round 6: "Find a better location on Sequoia for
    peeing. We had the alien pee next a stream"; and on the trickle's
    sound: "yea the sound fx is water pouring on water").
    - *What the take showed.* Quo on a dry grass slope of hex terraces,
      the nearest water (the sea) 30 m and more away behind trees. The log:
      `INTRO_PLANET sequoia: ground 12.4 m at the bank, wet false`.
    - *The cause, measured.* `Landing::pee_frame` (design 29) returned
      `None` for the sun the game holds at the start of a fresh world
      (`[-0.764, 0.347, 0.544]` in the planet frame), so the plan fell back
      to `planet_frame`'s ground search, which only scores the spot dry
      and puts no water near it. An instrument line
      (`INTRO_PLANET sequoia: pee break by ...`) showed `the fallback` for
      that sun, and a sweep of 72 suns found 3 with no stream bank at all
      (rivers are few on Sequoia, 364 river cells, and design 29 ranks
      only reaches in a 45 degree band). Every stream bank the search did
      find stood 50 to 85 m up; 12.4 m was never one. A second gap made
      it fragile even where it found one: it tested the water with
      `rivers::floods` at the exact points 1.55 m ahead and under Quo,
      where the game draws each finest cell (2.8 m across) whole, from the
      water at its centre, so a point could read wet while its cell is
      drawn dry, or the reverse. The kit's spot, turn and the trickle's
      placement were applied as planned (the trickle and Quo stand where
      the frame puts them); the frame was simply chosen without water.
    - *The fix.*
      - `cell_key::nearest(direction, level)`: the finest cell a direction
        falls in, by walking down the same subdivision `cell_key::direction`
        climbs (the child triangle holding it at each level, then the
        nearest of the last triangle's corners). Its test: a lattice point
        is found back from a little off it, and no neighbour is nearer.
      - `intro::drawn_at(cfg, d)`: what the game draws there, from that
        cell's centre: the ground's top (`column::surface_m`) and the
        water over it, the river's (`rivers::flood_top`, the sources the
        column tier is filled with) or the sea's (every layer from the
        ground's top to sea level, `column::generate_solid`).
      - `pee_frame` takes candidates from two sources: the river reaches
        as before, and the sea's shore, found round circles about the sun
        where the star keeps its angle to the spot (nearest first, every
        25 m, out to 20 degrees off), wherever the ground crosses sea
        level, with the way inland from the ground's slope. Along each,
        Quo moves out from the water until his cell is dry land, and the
        candidate is kept only on drawn cells: his cell dry and not under
        the sea, the six cells behind him dry, his trickle's cell (1.55 m
        ahead, `PEE_SPLASH_M`) water at his feet or up to 2 m under them
        (`PEE_DROP_M`), and at least two of five points 3 to 6 m in front
        of him water, so the water fills the frame past him. The best: the
        time of day moved least, the most water in front, few trees, the
        drop nearest a metre, a stream near 5 m wide, low ground under the
        saucer. The saucer's run may now pass over the sea (the beach's).
      - The lift stands his feet on his cell's drawn top, not the smooth
        altitude (they differ by up to a metre).
      - `intro::pee_drop` gives the water's depth under his feet for the
        frame chosen; the plan keeps it in the visit's frame, and the
        trickle falls to it and its rings float on it (they floated at a
        fixed 1.97 m under his feet, under the water when it was nearer).
    - *Recommendation taken (ask only with screenshots).* A river bank and
      a beach are scored alike; on Sequoia the beach wins at most times of
      day (3 of 73 suns pick a river bank) because the sea fills more of
      the frame in front of him. Stated here so a preference for streams
      can be put back as a weight.
    - *Checks.* `the_pee_break_is_at_the_waters_edge` (replacing
      `the_pee_break_is_on_a_stream_bank`) runs the take's sun and 72
      others and asserts on `drawn_at` for each: a frame found, his cell
      dry and his feet on its top, dry behind him, the trickle's cell
      water within 2 m under him and `pee_drop` agreeing, water in front.
      `nearest_finds_the_cell_a_direction_falls_in` pins the cell lookup.
      The search takes 45 to 480 ms in the test build, once, at the plan.
      Before and after stills of the pee break and one BEFORE | AFTER
      video on Drive.
40. **The far worlds wear their clouds and their air (owner, 2026-12-03).**
    On the moonlit full take: "and boom clouds, also atmosphere looks
    different when we get close. we need to fade those clouds in and better
    transition the planet. maybe use a texture for clouds placeholders? ...
    you do have tht simulation overlay that we can just turn into a texture
    for cloud cover". The owner's two crops: from afar a small green world
    with a thin orange rim and no cloud; a moment later the same world under
    cloud, with a much wider, softer peach glow.

    **Which worlds, and why** (the raw take and its log, video time = the
    cutscene's clock; the hand-overs at t = 66.6, 116.8, 151.6 and 185.8):
    - Every world on the route changes at its hand-over. Sequoia (1003) and
      Solaria (3003) gain a whole cloud deck in a frame, Metropoline (4004)
      its few (`cloud_cover` 0.08); Necromoria (2003) has no cloud
      (`haze` 0, so the clouds pass draws none) but gains its air.
    - **The clouds.** The far sphere (design 31) is the world's ground map
      and nothing else. At the visit's start the engine's planet comes in
      under the far sphere's screen-door (`intro_fade`), but the clouds pass
      draws over everything against the scene's depth: the live deck sits
      300 to 750 m over the sea, over the fade sphere's 120 m, so it is
      drawn whole over the far sphere in the visit's first frame. That is
      the "boom".
    - **The air.** From afar the world's air is `AirShell`: an unlit sphere
      at 1.05 R in the landing's `air_rgb` at 30%, back faces only, so a
      thin flat ring round the limb (Necromoria has none). The live air is
      the dome (`sky_atmosphere.wgsl`): 1.2 R (Metropoline 1.1 R), sixteen
      steps of Rayleigh and Mie scattering lit by the sun, in the world's
      `world_looks.ron` colours. The two share neither width, colour nor
      falloff, and one replaces the other in a frame.
    - Home is not affected: Tenebris is the live planet until the camera
      is 20,000 km out, where it is under a pixel.

    **The change:**
    - **A cloud map from the simulation.** The weather overlay's Cloud
      reading (`Overlay::Cloud`, the cover of `Atmosphere::sample`) is what
      the live clouds read too: the cloud map's lanes are that cover, the
      cloud's top and the optical depth, smoothed over a small disc
      (`atmosphere::weather_maps`), the cover and depth multiplied by the
      world's `cloud_cover` (`atmosphere::cloud_seen` reads them). The live
      clouds are puffs (`cloud_renderer: Puffs`): a fixed lattice of sites,
      each carrying a puff by that cover (`pbd_core::cloud_puffs`). The far
      map is the same puffs on the same sites (the lattice the drawn puffs
      were laid on, `planet::cloud_puff_sites_radius`), each seen from above
      as its billboard's disc, laid "over" one another, baked on a thread
      into a 1024 x 512 map laid as the far maps are (`texel_direction`): r
      how much they cover, g how storm-grey. One map a world, rebaked as the
      atmosphere publishes a new state (at most every 2 s in the cutscene,
      30 s in play). So the far clouds stand where the live ones will, lump
      for lump.
    - **Drawn on the far sphere** (`far_body.wgsl`): over the ground's
      albedo, lit as a puff's top is lit (`cloud_puff_fragment`'s sun on a
      cloud, `cloud_sunlight`, wrapped by `cloud_puff_wrap`, at `cloud_sun`,
      and the sky's light on it, `cloud_sky_light`, at
      `cloud_ambient_sky`), by the key light's way and the share of the star
      the world sees, times a puff's mean shade seen from above (its grey
      base and the shade under its billows, 0.5, set against stills of the
      live puffs at the hand-over). None on a world with no air or no haze.
      The far spheres, the fade sphere and Tenebris's far sphere all wear
      it.
    - **The cross-fade is a moment in time.** The live clouds get a
      presence (0..1, the water pass's spare `haze_weather.w`, as one minus
      it so that zero is today's "all of it"): while the far sphere gives
      way (`intro_fade::cross_fade`, the detail fade's time,
      `lod_fade_s`), the live clouds' presence is the far sphere's share
      gone, and back again the same time before the visit ends. Over the
      fade the painted clouds leave through the screen-door with the
      ground they lie on and the live clouds come in over it. Outside the
      cutscene the presence is one, so play is unchanged.
    - **The far air is the live air.** `AirShell`'s flat ring is replaced
      by the dome itself: one more `SkyMaterial` round each far world whose
      look has air, with the parameters the live dome would have for it
      (`sky::dome_air`, now the one function `follow_weather` uses too): its
      look's scatter, Rayleigh and Mie, its shell (1.2 R, Metropoline's 1.1 R),
      the overcast of the cover overhead, and the sun the key light comes
      from. "Overhead" is the cover the live dome will grey by once the
      world is the engine's planet: the shown weather's cloud cell under the
      camera on that world (its way from the world's centre in the world's
      planet frame), not the weather's `here`, which while the camera is
      parked reads a place on the planet that is not under it (measured on
      Sequoia's approach: `here` 1.00, under the camera 0.08 at the
      hand-over; drawn with 1.00, the far dome was a dull brown ring). Same shader, same numbers: at the hand-over one is hidden and
      the other shown, and the picture does not change. Necromoria, whose
      look has air, gets it too.

    **What it costs** is measured on the Mac (M4 Max) with the far world
    near the hand-over, the feature on and off (`PBD_FAR_CLOUDS=0`, a
    measurement switch that only hides it): the result is in tasks 40.6.
    The stills of the hand-overs behind the dialog bar are shot with
    `PBD_SHOTS_NO_UI=1`, a measurement switch that hides the UI's roots.

    **Not done:** the painted clouds lie on the ground's sphere, not at the
    deck's height, so a far world's limb has no cloud parallax; a painted
    puff is its billboard's disc without the billows that eat its edge; and
    the far map's sea is the water's albedo, darker and greener than the
    live sea seen from orbit (Sequoia's reads teal once live), which is
    left for its own change.

43. **The white frame at Metropoline's arrival (owner, 2026-12-04: "what
    the hell is this?", "fix that glitch").** One frame, the first of the
    visit (t about 151.55, the first `INTRO_FAR_FADE world 2`): the planet
    gone and a flat white shape with a straight slanted edge over the left
    half of the screen, the saucer in front of it; the next frame is right.
    - *Measured* (the Mac, `PBD_INTRO_FROM=146`, 8 to 12 s takes with the
      game's own window, every frame's mean): the white frame is in 7 of 8
      takes, at video 5.47 to 5.52 s (mean about 160 against 5 either
      side); one take had none, so it is intermittent. It is there with the
      build before design 39 (`280b692b`) and after it, so the star change
      did not bring it.
    - *Ruled out, one switch at a time*: the fade sphere hidden, the sun
      disc hidden, the sky dome unspawned (`PBD_NO_SKY`), the clouds pass
      off (`PBD_NO_CLOUDS`) and the terrain flat grey
      (`PBD_TERRAIN_OFF=flat`): the white shape is in every one, still
      white.
    - *Found* with a measurement probe (temporary, removed): every mesh drawn
      in the frame before the visit and the two from it, with its size.
      Hundreds of meshes stand 28 km across in the frame before (19,990 km
      from the camera) and in the visit's first frame (now 45 km away), and
      64 m in the frame after: Metropoline's traffic sprites
      (`traffic::sync`, the glints and running lights held at a pixel or
      two: their size is `pixel * distance`). The sizing runs in `Update`
      and reads the camera's `GlobalTransform`, which is last frame's. At
      the hand-over the camera jumps 20,000 km in one frame (parked far
      out, then placed in the visited world's frame), so for that one frame
      each sprite is sized for a camera 20,000 km away and turned to its
      old facing: a field of white quads kilometres across, seen edge-on
      from 45 km. Intermittent because whether a lane's sprites are
      already laid and shown that frame depends on the lanes' laying task.
    - *The change.* The traffic is placed after the camera is: `traffic::sync`
      runs in `PostUpdate` after the cutscene places the camera and after
      the render origin's rebase (`intro::settle`), before propagation, and
      its viewer reads the camera's `Transform` (a root, so its place this
      frame) rather than last frame's `GlobalTransform`. In play nothing
      changes but the frame the sizes are from: the walker's and the
      flight camera are placed before the rebase too.
    - *Test.* `the_traffic_sees_the_camera_where_it_is_this_frame`
      (`traffic`): a camera moved this frame with its `GlobalTransform`
      still last frame's; the viewer reads the new place.
    - *After the change*: no white frame in 4 of 4 takes of the arrival
      (`PBD_INTRO_FROM=146`), against 7 of 8 before. Stills:
      `docs/screenshots/intro-engine/metropoline-arrival-white-frame.jpg`
      (the frame before the visit, its first and the next, before and
      after). No video (the owner, 2026-12-04, via the main session).
    - *The other hand-overs.* A take from t 58 s to 228 s (every world's
      arrival and departure: Sequoia, Necromoria, Metropoline, Solaria),
      every frame's mean scanned, and every frame that stands out from both
      its neighbours (a one-frame spike) listed. No hand-over has one; the
      largest frame-to-frame changes there are the dialog bar coming and
      going, the jump's start and the planned cut to the cabin.
    - *A second one-frame glitch found by the scan*, not at a hand-over: in
      the jump between worlds a dust streak (`intro_worlds`, up to 220 m
      long in a 600 m field that wraps round the camera) now and then
      passes through the eye and is drawn for one frame as a pale wedge
      across a third of the screen (in the owner's full take at 147.1 and
      181.0 s, and in the first scan's take). A streak whose nearest point
      comes within 30 m of the eye is not drawn that frame
      (`dust_clear_of_eye`; about one streak in a hundred of a fast leg's).
      *Test*: `no_dust_streak_passes_through_the_eye`.
    - *Seen once and not reproduced*: in the first scan's take, one frame
      of a cream quad while the camera climbs out of Metropoline past a
      cruise ship (t about 170 s); two more takes of that climb show none.
      Left open.
    - *The scan again, with both changes*: the same 170 s take has no
      one-frame spike anywhere (10,207 frames).

44. **The sleeper blinks, snaps upright, and the dialog bar is too big
    (owner, 2026-12-04: "player blinks out of existence, also they snap
    into upright position when getting sucked up", "you need to go frame
    by frame", "there are multiple spots where they are missing", "player
    blinking happens at 4:18-4:19 as well"; on the dialog bar: "why the
    fuck does this get bigger every time", "this is un acceptable").**
    - *Measured, frame by frame*: in the final take (1bab30fb) the
      sleeper is missing in the first 15 frames and for single frames at
      2.53, 3.20, 3.27, 3.33 and 4.95 s of the camp shot, and again in the
      morning. A per-frame trace of the figure (`PBD_TRACE_FOLK`, a
      measurement instrument, removed with the fix) shows the person is
      never dropped: their `shown` (the figure's fade) swings 1.00, 0.98,
      1.00, 0.97 every other frame.
    - *Cause*: `townsfolk::step` moves `shown` toward its target with
      `if to > shown { up } else { down }`, so at `shown == to == 1` it
      takes the down branch. Every whole figure (every townsperson in the
      game, not only the cutscene's) is faded by 2-4% on alternate frames,
      put on the faded (dithered) draw and back, and on some of those
      switches the figure is not drawn that frame.
    - *Fix*: `shown` stays put at its target; a figure that is whole is
      never faded. Test: `a_whole_figure_stays_whole`.
    - *Snap upright*: the beam shot drew the sleeper lying until s 0.2 and
      then standing at once. Now a posture `Tip { lie, top_m }`
      (townsfolk) draws the figure between lying (1, exactly as `Lie`) and
      standing (0) about the body's middle; the beam floats the sleeper
      up off the roll still lying (s 0.08-0.30), swings them upright over
      s 0.22-0.44 while turning them from the roll's line to face the
      camera's side, then lifts them. Test:
      `the_sleeper_tips_upright_without_a_jump` and
      `the_beam_tips_the_sleeper_up_smoothly` (no step in the drawn
      middle or the lie between frames).
    - *The dialog bar*: section 38 raised the letters to 40 UI units
      (80 px at 1080p), and the bar is as tall as its line's rows, so it
      grew to over half the screen. The letters go to 15 units and the bar
      keeps one height for every line (the name and two rows, the longest
      line's 185 letters taking two), so it neither covers the scene nor
      changes size between lines. (A first cut at 22 units and three rows,
      a quarter of the screen, was still too big: "dialog bar should be
      50% of that size", "its too big still covers too much of the game",
      "smaller text", "more padding on left and right too".) The bar
      stands 14% in from each side, with more room inside its frame.
      The text keeps 13 units clear of the frame above the name and below
      the last row ("better top and bottom padding needed for text").
      The fixed height then spilt the longest line (the question, 207
      letters, takes three rows): "text spill", "need to measure text width
      and height and adjust box", "cant just custom hard coding this". The
      bar has no set height now: its size is the UI layout's measure of the
      whole line, laid out from the first letter (the untyped rest clear),
      so each line gets the rows it needs and the bar does not move while
      it types.
      A clear span alone did not hold the rows (Bevy's text measure left
      the untyped rest out, and the bar grew a row at a time as it typed),
      so a hidden copy of the whole line (`DialogFull`) is laid out in the
      flow and sizes the box, and the typed text lies over it at the same
      width. Stills: `docs/screenshots/intro-cutscene-44/dialog-bar-measured-*.png`.
    - *The teletype silent in space* (owner: "some of the teletype text in
      space is silent"): the `talk` cue was a placed effect at the eye, and
      the effects bus is scaled by the air density at the eye
      (`audio::mix_frame`), so in space it was muted. It is an interface
      sound and is now on the menus bus, unplaced, heard the same anywhere.

45. **Metropoline's traffic flies level (owner, 2026-12-04, on the final
    take, among the towers while Quo says "One down side is the atmosphere
    is unbreathable": "I think these floating spaceships should be aligned
    with the planet surface?").** The city's traffic craft hang nose-down
    or nose-up between the towers, or roll on their sides, instead of
    flying level along their lanes.
    - *Seen* (the owner's take, `pale-blue-dot-intro-cutscene-final-1080p60.mp4`,
      frame by frame from 158 to 166 s): the craft over the avenue (above
      the saucer, to its right) stand with their
      long axis within about 15 degrees of the towers', that is 75 to 90
      degrees off level, while the towers beside them stand plumb; the
      saucer itself is level. They move along their lane while pointing
      along the planet's up.
    - *Measured* (a measurement test, removed once read: the turn exactly
      as `traffic::sync` builds it, 480 ships at 40 ups round the sphere
      and 12 headings each): the angle between the ship's up (+y turned)
      and the planet's up at its place is 3 to 177 degrees, median 64,
      and 54 % of ships are more than 60 degrees off; the nose (+x turned)
      is 1 to 175 degrees off its lane, median 91. The turn's length is
      0.71 to 0.97, not 1, so the mesh was also shrunk unevenly.
    - *The cause*: not a frame mix-up, a sprite facing the camera or a
      lane with a vertical part. `sync` turns a ship by
      `Quat::from_mat3(Mat3::from_cols(forward, up, -side))` with
      `side = forward x up`. The model's axes are forward +x, up +y, so its
      +z is +x cross +y = forward x up = `side`, not `-side`: the matrix is
      a mirror (determinant -1), which no rotation can be, and
      `from_mat3` of a mirror returns an unnormalised quaternion that
      points the ship anywhere. The lanes' headings are level at each
      leg's points (design 29) and the up is the planet's, so the inputs
      were right and only the last line was wrong.
    - *The change* (`traffic.rs`, render side only, nothing saved or
      generated moves): one function, `ship_turn(place, heading)`, gives
      every ship's turn: its up the planet's up at its place (the lane's
      planet-local point, taken to f64 before it is normalised), its nose
      the lane's heading with any part along that up taken out (so a
      heading taken at a leg's end and flown at its middle, or a chord
      down the avenue, is level where the ship is), and its +z
      nose x up, a proper rotation. A climbing shaft's ships keep their
      level heading and rise level. No bank is added: the lanes turn
      only at crossings, where the ship's heading steps to the next leg's.
    - *Test*: `traffic_flies_level` turns ships at many places and
      headings (some with a vertical part, as a chord has) and asserts
      the ship's up is the planet's up within 0.05 degree (f32's acos), its nose is
      the heading's level part within 0.05 degree, and the turn is a unit
      quaternion.
    - *Check*: stills at the same cutscene times before and after
      (`PBD_INTRO_FROM`, `PBD_INTRO_SHOTS`), a contact sheet; no video
      (the main session's request).
    - *Checked* (the Mac, M4 Max, the `fast` build, 1600 x 900 points,
      `PBD_INTRO_FROM=148`, a still every second from 151 to 165 s with
      `PBD_SHOTS_NO_UI=1`; the binary before the change and after, the
      same seed): before, the ships near the avenue at 160, 162 and 165 s
      stand on end, their long axis along the towers' (a liner nose-down
      beside the saucer); after, the same moments show them flying level,
      their long axis across the towers and their wings flat (at 165 s a
      courier seen from a little below, red and green lights level).
      Stills: `docs/screenshots/intro-engine/metropoline-traffic-level.jpg`.

46. **Metropoline's far towers are a solid gold mass (owner, 2026-12-04,
    on the final take's descent: "I think these really bright buildings
    are actually missing textures and you are just shading them as solid
    gold?").** Looking down on the city from a few kilometres, a field of
    long bars (the towers' tops and sides) is flat bright gold with no
    window, while the towers beside and below show their windows.
    - *Seen, frame by frame* (the owner's take at 156.5 to 158 s, and the
      game's own stills at 3200 x 1800 at 157 and 158 s, `PBD_INTRO_FROM=148`):
      it is night at the run (the near towers' windows burn, the sky is
      dark), so the gold is the windows' glow, not the sun. At full size
      the bright bars do carry the window pattern (cream and teal cells),
      but so densely lit that they read as one gold slab, and in the
      1080p video, which averages two screen pixels into one, they are
      flat. Beside them the same kind of tower drawn by the near tier is
      dark walls with a sprinkle of lit windows. So the texture is there
      and nothing is blown out; the two tiers disagree.
    - *The cause, measured*: the far tier (design 28, past `SHOWN_M`, the
      chunks a few km off that fill the descent) lofts every tower and
      spire in **one** texture, `metro_glass`, and every hab in
      `metro_hab` (`cut_chunk`'s far branch). The baked buildings the near
      tier draws are not one texture: a tower is a podium at its foot,
      glass with every other face of its outline a fin, and a crown band
      at the top (`tools/art/metropoline_props.py`, `tower`); a spire the
      same with a fin every third face and a fin needle. The glass glow
      map is the city's brightest wall: 56 % of its face burns at night,
      against the fin's 12 %, the crown's 19 % and the hab's 11 %. Read
      off the committed art and the baked meshes (a test, the walls'
      lit share by area over the ground): a baked tower's walls burn
      0.33 of their face, its far silhouette 0.56; a spire 0.39 against
      0.56; a hab 0.115 against 0.113. So a far tower is 1.7 times as
      bright at night as the same tower near, and a field of them is a
      gold slab with dark habs between: the bright and dark bars of the
      owner's frame.
    - *The change, how the tier is made* (the rule: every tier the same
      texture and lighting, never a brightness ramp; `ecumenopolis.rs`,
      render side, nothing saved or generated moves): the far silhouette
      wears its building's textures as the bake lays them. Its loft gets a
      podium band at the foot (to 3 m; 6 m on a spire), its six faces take
      the bake's fin pattern (a tower's every other face fin, a spire's
      every third, a hab's one in six), its top band is the crown (a
      tower's last ring, a spire's crown), and its shape is unchanged
      (design 28's loft). The far walls then burn the share of their face
      the near ones do, and a tower is one look whichever tier draws it.
      No gain, no distance term, no material change.
    - *Test*: `a_far_silhouette_burns_as_its_building_does`: for every
      prototype, the far silhouette's walls burn within 15 % of the
      share the baked building's walls do (before: towers 70 % over,
      spires 41 %).
    - *Check*: stills of the descent at the same cutscene times before and
      after, as a contact sheet; no video.
    - *Checked* (the Mac, M4 Max, the `fast` build, 1600 x 900 points,
      `PBD_INTRO_FROM=148`, stills from 156.4 to 159 s with
      `PBD_SHOTS_NO_UI=1`; the same tree built with the old far branch and
      with the change). The test's walls now burn within 4 % of the near
      ones (towers 0.32 against 0.33, spires 0.41 against 0.39, habs equal,
      the podium left out of the count as both tiers lay it alike). In the
      stills the far ring at the limb, a near-white slab at 157.0 s before,
      is towers with their fin faces and crowns read one by one after; the
      ring's luminance falls from a mean of 71 to 49 (90th percentile 188
      to 145) at 157.0 s and from 71 to 60 at 157.4 s. From 158 s the view
      is the near tier's, the same in both builds. Stills:
      `docs/screenshots/intro-engine/metropoline-far-towers.jpg`.
    - *Left as it is, for the owner's eye*: the near tier itself is bright
      where its walls are seen edge-on from above at night (158 s), because
      the glass texture lights 56 % of its face; at the game's 3200 x 1800
      the windows read, and a 1080p video averages them into a gold field.
      That is the art's lit share (`metropoline_city_art.py`), a change in
      how the city looks near and far, so it waits for the owner with these
      stills rather than being made here.

47. **Solaria's ragged LOD line and its dark blotches (owner, 2026-12-04,
    on the final take over Solaria's farms: "again, we can see this rough
    LOD line, the loading speed is awesome, but we need to get rid of these
    border areas", "blend them better").** From 60 to 100 m up over a farm,
    a ragged band runs across the forested hillside a few hundred metres
    off, with dark, dotted patches along it.
    - *Seen, frame by frame* (the take at 3:27 to 3:36, ten frames a second;
      the game's own stills at 3200 x 1800 every 0.5 s from 202 to 212 s,
      `PBD_INTRO_FROM=199 PBD_INTRO_SHOTS PBD_SHOTS_NO_UI=1`): the patches
      are pure black pixels in a regular dither pattern, standing still on
      the ground and moving with the camera, never fading in time. They lie
      on a ring round the camera: where the forest goes over from the fine
      records' own trees to the far forest's billboards (design 41).
    - *Pinned by taking it apart* (the same still, one draw or pass off at a
      time): with the terrain's trees, near trees and billboards all off
      (`PBD_TERRAIN_SKIP`), the ground is one surface from the farm to the
      ridge with no seam, so the ground tiers match. With only the
      billboards off, the patches are gone and nothing is missing behind
      them. With the clutter off they stay. With the terrain's depth pass
      off (`PBD_TERRAIN_DEPTH_OFF`, one pass as before `memory-leak` cut 6)
      they are gone. A debug colour on every dark or NaN pixel the colour
      pass writes never lands on them. So they are pixels the colour pass
      writes nothing to: the depth pass left a billboard's depth there and
      the colour pass, which only shades what the depth pass left nearest
      (`TerrainPass::AfterDepth`, depth writes off), dropped that
      billboard's pixel. What shows is the target as it was, black.
    - *Which test disagrees* (bisected in the shader, a billboard's pixel
      dropped by one term at a time): the impostor's cut-out alone, or a
      fixed half of the screen-door mask, leave no black; the band's
      cross-fade does, and of its terms the finer band's at the record's
      centre (`fade_t.z`, a coarse record giving way to the next level),
      even quantised to 1/64. Running the colour pass's whole shading in
      the depth pass's fragment makes the two agree; running only its
      prologue (the derivatives) before the same test does not. So the
      two pipelines, built from the same source, do not reach the same
      keep-or-drop for a billboard in the band's ring, which the depth
      pre-pass assumes they always do. Positions agree (`@invariant`, and
      with the dithering off there is no black). Why the Metal compile of
      the depth-only fragment and the colour fragment reach different
      values for the billboards' finer-band term is not found; the fix does
      not depend on it.
    - *The ragged edge itself* is not a tier: it is the farm's own edge
      (`farms::Farms::within`: no wild tree stands inside a farm's plan
      and its 8 m margin), the same with every LOD draw off. What
      made it read as a seam is the black band along it.
    - *The change* (render side; nothing saved or generated moves; play and
      the cutscene alike): the far forest's billboards leave the depth
      pre-pass and are drawn last, after the colour pass, by a pipeline of
      their own that tests and writes depth in one pass
      (`TerrainPass::Single`, the pass the terrain drew in before the
      pre-pass). One pipeline then decides both a billboard pixel's depth
      and its colour, so a pixel it drops leaves the depth the ground and
      the record trees wrote, whose colour the colour pass already drew,
      and a pixel it keeps is shaded. The ground, the record trees, the
      near trees, the clutter and the columns keep the pre-pass. How the
      billboards hand over is not changed here: since design 49 a band's
      ring hands trees and billboards over on a line at the ring's middle,
      not the screen-door, and a landing still dissolves in time
      (`detail-fade`). No brightness term.
    - *With design 49* (landed while this was in hand: the bands' trees on
      a line at the ring's middle, the same value compared in both
      passes): re-measured on the same stills, design 49 alone already
      takes the black band away, on the pass and in play (black pixels
      inside the forest per frame, 206.5 to 212 s: 280 to 920 before,
      0 to 66 with design 49, 6 to 47 with both, the rest the dark walls
      of the far farm's terraces, there before and after). The two passes
      still reach the finer band's term by different values; a line
      makes that show only on a billboard whose share sits at the line,
      which the stills do not catch. This change is kept so that a
      billboard's depth and colour come from one pipeline whatever its
      test, and is cheap (below).
    - *What it costs*: the billboards lose the pre-pass's early depth test
      among themselves, so a billboard hidden behind a nearer billboard
      drawn after it is still shaded. Measured on the pass (the Mac M4 Max,
      `fast`, 1600 x 900, `--frame-log`, the last 13 s of the pass from
      `PBD_INTRO_FROM=200`, old and new interleaved, before design 49):
      wall time mean 17.6 / 17.6 ms before, 17.4 after (p95 25.6 / 26.2
      against 24.7; p99 31.0 / 33.6 against 29.5); a second after run was
      thrown out (other sessions' builds ran beside it, 108 ms frames).
      No difference past the spread. The machine was not quiet (other
      sessions building), so this is a check, not a benchmark.
    - *Stills*: `docs/screenshots/intro-engine/solaria-lod-line-before-after.jpg`
      (the pass, 206.5 to 212 s every 0.5 s, the take's build against
      this one with design 49) and `solaria-lod-line-play-before-after.jpg`
      (play, flying 90 m over Solaria's forest: the black ring of the
      band's hand-over across the hillside before, none after).
    - *Play*: the same pass draws the terrain in play, where the billboards
      stand past the fine records' trees (design 41): flying 90 m over
      Solaria's forest the take's build drew the same black ring across
      the hillside, a ragged line of black crowns; it is gone.
    - *Test*: `the_far_forest_is_drawn_in_one_pass_after_the_depth_pass`
      (`planet`): the depth pass's and the colour pass's draw lists leave
      the billboards' indirect draw out and the billboards' own list holds
      only it.
    - *Check*: stills of the pass at the same cutscene times before and
      after, as one contact sheet, frame by frame through the stretch; no
      video.

48. **The beam over the water at the pee break (owner, 2026-12-04, on the
    final take: "light cone not rendering over water").** At Sequoia's pee
    break Quo stands on the beach at the water's edge in the saucer's beam;
    seen from above, the cone and its lit pool show over the sand and stop
    at the waterline, as if the sea were drawn over them.
    - *Measured* (the Mac, the `fast` build, `PBD_INTRO_FROM=76`, stills
      every 0.5 s from 84 to 94 s, 1600 x 900 points). The take's frame:
      the beach, the sun the game starts a fresh world with, "the water
      0.0 m under his feet". A measurement line (`PBD_TRACE_BEAM=1`,
      `BEAM_TRACE`, four times a second while the beam is on) gives the
      geometry while Quo is down (85.5 to 92 s): the beam 26.45 m long,
      the eye 18.45 m down it and 6.6 to 6.8 m off its axis (its radius
      there 2.43 m), so outside the cone, looking 0.66 along it (down and
      across), core brightness 0.128, pool 0.176. From outside the cone the
      beam is drawn on its near faces, which lie over the sea for most of
      their length. In every still from 86 to 92 s nothing of the cone
      shows over the water, and the warm pool round his feet stops at the
      waterline. In numbers (luma of 255, the column over the sea above
      Quo against the water either side, at 88, 89, 90 and 91 s): +6, +9,
      +9 and +5 before, the sea's own pattern; +14, +16, +19 and +17 with
      the fix below, the beam's light.
    - *The cause.* The beam (`beam.wgsl`, design 23v) is drawn additive in
      the main pass and writes no depth. The water is not in the main
      pass: the water's node (`planet_water`, after `EndMainPass`) draws the
      sea's sheet over the finished scene, depth-tested against it, and the
      sheet's colour REPLACES the scene's (`water_cover` is one wherever the
      scene's depth is behind the surface). What it keeps of the scene is
      only what it sees through itself: refracted (an offset sample),
      absorbed over the path to the sea floor, and mixed under the
      reflection by the Fresnel term. The beam's faces stand in the air
      over the water, but the scene behind them is the sea floor, so the
      sheet drew over the beam's light as if it lay on the sea floor; over
      the sand the ground is nearer than any water and the beam stays.
      The pool is the same: a disc 0.15 m over the sand's top, over the
      water it is in the air in front of the sea floor and is covered the
      same way. Nothing in the land's lighting is the beam's at the pee
      break (the light field's lights for the beam, design 23v, are only
      the camp's, `intro::lights`), so the land's pool is that disc alone.
      The same would happen to any light drawn without depth over water;
      the held glow met it before and is laid back over the water by the
      sheet (`carried_light::HeldGlow`, "The held glow over water").
    - *The fix, the held glow's way.*
      - The beam's maths moves into one module, `shaders/beam_light.wgsl`
        (`#import pbd::beam`): the cone's haze (`beam_haze`), its motes
        (`beam_dust`, design 37, with the screen and the clock it is drawn
        on passed in, and a distance to stop at), where a ray first meets
        the cone (`beam_entry`, the faces' sides and their ends) and the
        pool's glow at a point (`beam_pool_at`). `beam.wgsl` calls it and
        draws as before (its own look unchanged: the camp's beam before and
        after differs by 0.6 of 255 on average, the motes' timing).
      - The beam's pieces as drawn this frame (render space, after the
        transforms are propagated, its brightness from the material the
        cutscene sets) go into a resource, `light_shaft::LightShaft`,
        extracted to the render world; the water takes them into its view
        uniform in the body frame (ten lanes, `beam`), all zero when no
        beam is drawn, so the sheet costs one uniform branch then.
      - Seen from above the water, the sheet takes the beam's light out of
        the scene it sees through itself (the main pass's light along the
        refracted pixel's ray, where its faces or the pool's disc are
        nearer than what is drawn there), and lays the beam over itself
        whole: the cone's light where the ray meets the cone before the
        surface, its motes up to the surface, and the pool's glow at the
        surface point, so the lit pool lies on the water as on the sand.
        Unfogged, as the main pass draws it. Seen from under the water,
        nothing changes.
    - *Recommendation taken (ask only with screenshots).* The light stops
      at the surface: the beam is not carried into the water (no lit cone
      under the surface, no light on the sea floor). The sea there is a
      metre or two deep and seen from above; a shaft under the water is a
      new look, for the owner to ask for.
    - *Checks.* `the_lanes_are_in_the_body_frame` and
      `no_shaft_hands_the_water_nothing` (`light_shaft`); the module
      validates on its own (`the_beam_light_module_compiles`), and
      `beam.wgsl` and `water.wgsl` with it spliced in
      (`beam_shader_parses`, the water shader's entry points); the water's
      uniform size test counts the ten lanes.
    - *Round 2 (owner, 2026-12-04, on the first 89 s still: "not seeing
      any light cone").* That still was at the old beach, where the
      camera looks down the shaft from 6.6 m off its axis and the part of
      the cone over the sea is a narrow band through the brightest
      shallows: +10 of 255 over the sea there is not a cone. Re-shot at
      design 49's beach, clear of trees, same world (`--world
      beamwater-x`), every 0.5 s from 84.5 to 93 s, BEFORE with the
      water's half switched off (`PBD_BEAM_WATER=0`, a measurement
      switch: the beam's lanes zero, so the sheet draws as it did before
      this change, and the beam's own pass is the same, the camp's frames
      matching to 0.6 of 255) and AFTER with it on; the two runs frame
      for frame (0.25 of 255 apart on the sand away from the beam).
      Measured along the shaft's middle, in the same AFTER frame, from
      the sand across the waterline and up the cone over the sea (luma of
      255, smoothed over 11 px at 960 x 540): at 85.0 s 216 and 227 on the
      sand below the waterline, 230, 228, 227, 227, 224, 222 over the sea
      above it, the sea beside the shaft 149 to 163; at 85.5 s 210, 225,
      225 on the sand, 229, 226, 222, 223, 220 over the sea, the sea
      beside it 161 to 168. So the shaft reads as bright over the sea as
      over the sand, with no step at the waterline; BEFORE, it stops
      there (the sea under it 200 to 217, its own glints and shallows).
      The light is laid over the water's final colour as the main pass
      lays it over the ground (the same additive term, after the water's
      fog and reflection, never through its refraction or its dimming),
      so the two cannot differ but by the motes under the surface,
      which are not drawn. The lit pool lies on the surface where the
      disc reaches the water. Stills, frame by frame through the pee
      break, in `docs/screenshots/intro-cutscene-48/`
      (`pee-break-frames-84.5-88.5-before-after.jpg`,
      `pee-break-frames-89-93-before-after.jpg`, 85 s and 89 s large),
      and the camp's beam unchanged (`camp-beam-unchanged-before-after.jpg`).

49. **Sequoia's near trees vanish, and its far trees flicker (owner,
    2026-12-04, on the final take: "trees are disappearing, close up lod
    missing?" and "trees flickering in the distance, perhaps overlapping
    lod?").** At the pee break the camera comes down over the bank beside
    the saucer; a dense stand of orange redwoods right of it dissolves to
    bare hex ground in about 0.2 s (the take at 84.05 to 84.25 s, frame by
    frame), leaving one tree at the top edge. Leaving, flying broadside
    past the hillside, the far forest shimmers.
    - *Measured, the vanishing.* The same moment in the engine
      (`PBD_INTRO_FROM=77 PBD_INTRO_SHOTS`, every 0.1 s, 80 to 86 s, the
      take's own build): the stand is whole to 84.0 s and gone by 84.4 s,
      as in the take, with no set landing then (the log's last landing
      before the pee break is set 59, two seconds earlier). It is the
      trees' own time fade (`TreeFade`, `flora-v2` 13.3), shortened by
      the lag to about 0.2 s at the dive's speed: as the camera comes
      within the near ring (`tree_near_m` 44 m, switched at 0.85 of it),
      each tree fades from its mid cards to its near model, and the near
      model is never drawn.
    - *Why the near model is not drawn.* A near tree's draw reads its
      species' region of the near list, and the surface shader picks the
      region as `min(species, 8u)`: the krummholz's, the ninth species,
      the last when the near draws were written (`mountain-ground`). The
      six species the visited worlds brought (`intro-cutscene` 23y:
      Sequoia's redwood, spire and glowcap, Solaria's orchard, blossom and
      parasol, indices 9 to 14) were added after it; the cull lists them
      in their own regions (`near[species*NEAR_CAP + k]`) and counts their
      instances into their own draws, but each of those draws reads the
      krummholz region, which on Sequoia holds nothing of this frame. So
      no tree of Sequoia or Solaria is ever drawn as a near model, and
      every one vanishes inside 37 m of the camera. Home's nine species
      are untouched, which is why it never showed in play.
    - *Measured, the flicker.* The broadside pass recorded from the game's
      own window (`PBD_INTRO_FROM=90`, OBS, 60 fps), the far hillside
      zoomed frame by frame: crowns along the skyline stand checkered,
      half drawn, frame after frame, and their checker crawls as the
      camera moves. No set lands between 86.7 and 99.6 s, so it is not a
      landing's dissolve and not the trees' time fade. It is the fine
      levels' distance cross-fade (`distance-lod-fade`, `lod_fade_width`
      0.3): across the inner 0.3 of each band the pixels divide by a
      screen-space Bayer mask between the coarser record's tree (or, since
      design 41, its billboards) and the finer records' trees. The trees
      are in the same `dropped` rule as the ground: `next_t > mask` and
      `min(fade_t) <= mask`. So in each ring every tree is drawn twice,
      each half, steadily: a place, not a moment. The two copies do not
      even coincide: a billboard stands on its coarse record's cap and the
      finer record's tree on its own cell's top, metres apart on a slope,
      so the half-drawn crowns double up; and the mask is fixed to the
      screen, so as the camera moves the visible half of each tree changes
      every frame. That is the shimmer.
    - *The change.*
      1. **The near draw reads its own species' region**:
         `min(species, KIT_LAST_SPECIES)` in place of `min(species, 8u)`
         (the visibility pass's guard on the list's length likewise counts
         every species). A test holds the near list's index to the kit's
         last species, so a sixteenth species cannot fall behind again.
      2. **A tree is drawn by one level at a time.** In a band's ring the
         trees take the partition's hard line, the ring's middle (half its
         width), not the dither: the coarser record's tree and billboards
         where the finer level's share there is under half, the finer
         records' trees where it is over. The two tests are complementary
         (a finer cell's owner is the coarser cell, so both read the same
         share), so every tree is drawn by exactly one level. While a set
         stands the line does not move, so a still or moving camera sees
         every tree whole; when the next set lands, the trees that change
         level change through its one-second dissolve, a moment in time.
         The ground keeps its distance cross-fade: it is one surface, and
         its two levels coincide.
      Nothing in the generator moves, so every save keeps its trees.
    - *Found with the near trees drawn: the pee break stood in a redwood.*
      With (1) in, the take's own pee break (the beach design 42 chose,
      the same frame) shows the camera inside a redwood's tiers from
      86 to 92 s: the tree was always there, its near model never drawn.
      Design 42 scored "few trees" by the biome's density at three points,
      which says nothing of whether a tree stands where the camera is.
      3. **The pee break is chosen clear of trees.** `tree_may_stand`
         (`pbd_core::intro`): the foliage pass's roll on a finest cell (its
         id, `old_hash` of the finest address, against its biome's density,
         a beach's back the beach's), on drawn dry ground outside a town;
         it does not read the ground's material, so it is cautious (it says
         yes on some bare cells). `pee_view_trees` counts those cells within
         `PEE_CLEAR_M` (9 m) of the camera's ground point (the kit's
         `(1.5, 6.5)` from Quo, where the shot's camera stands) or of the
         line from it to Quo, and `pee_frame` takes 60 off a candidate's
         score for each (more than any other term gives), counted only for
         a frame that could still win. For the take's sun the chosen beach
         has none; of 73 suns, 2 keep one (the test allows 3). Every
         candidate stands on a beach now (none of 73 on a river bank,
         against 3 of 73 before): Sequoia's few stream banks are forested.
         The search's slowest sun takes 672 ms in the test build (480
         before); the plan in the game, 757 ms against 414 at `INTRO_START`.
    - *Beside design 47 and 48.* Design 47 moves the billboards out of the
      depth pre-pass because the depth and colour pipelines disagree on a
      billboard's keep-or-drop by the band's screen-door; with (2) a tree's
      band term is a fixed line, not the screen mask, so both passes compare
      the same share with the same constant. That may be enough on its own
      for 47's black dots; it is not measured here and 47 stands. 47's line
      "the band's ring still hands the billboards over by the screen-door"
      no longer holds for trees: the ground keeps the screen-door, the
      trees take the line. Design 48's beam over the water is untouched;
      its stills were of the old beach, and (3) moves the pee break to
      another one, still on the sea's edge with water at his feet.
    - *What is left.* A billboard still stands on its coarse record's cap,
      so at a landing a tree that changes level on a slope can rise or
      sink a few metres through the dissolve. The finest cell's own height
      is not in a coarse record; standing it there is a change of its own.
    - *Checks.* `the_near_draw_reads_every_species_region` and
      `trees_take_the_bands_hard_line` (`planet::trees`);
      `the_pee_break_is_at_the_waters_edge` now also asserts no tree by the
      camera for the take's sun and at most 3 of 73 suns with one. Stills
      before and after at the same cutscene times, frame by frame through
      the dive and the broadside pass; no video (the owner: stills for
      fixes, one final video).
    - *What it showed* (the M4 Max Mac, `fast`, 1600 x 900 points):
      - `docs/screenshots/intro-engine/sequoia-near-trees-before-after.jpg`,
        83.6 to 85.5 s every 0.1 s: before, the stand right of the saucer
        dissolves to bare ground at 84.0 to 84.4 s; after, the same trees
        stand through the dive and the near redwoods and glowcaps are
        drawn whole as the camera reaches them; the final row is the
        moved pee break's dive, no tree leaving but by the frame's edge.
      - `docs/screenshots/intro-engine/sequoia-far-trees-flicker-before-after.jpg`,
        8 consecutive 60 fps frames of the broadside pass (t 96.5 s), the
        far skyline at 2x: before, checkered half-drawn crowns along it in
        every frame; after, none. Frame-to-frame reversals (a pixel that
        changes and changes back) in that crop over 2.5 s: mean 8.7 a
        frame before, 2.1 after.
      - `docs/screenshots/intro-engine/sequoia-pee-break-clear-of-trees.jpg`:
        the old beach with the near trees drawn (the redwood over the
        camera) against the new one, Quo at the water's edge, no tree in
        the shot.

50. **Metropoline's two tiers still look like two textures (owner,
    2026-12-04, on design 46's after stills at 157.0 and 157.4 s: "again,
    this city appears to have two different textures for LOD", then "need
    to use the same textures").** Near the limb on the descent the far band
    is coarse bright gold bars, and the near city just inside it is dark
    with fine dotted windows: two looks side by side.
    - *Which tier draws what* (a measurement switch,
      `PBD_CITY_TIER_ONLY=near|far`, hides the other tier; the Mac, the
      `fast` build, `PBD_INTRO_FROM=148`, stills from 156.4 to 159 s): the
      gold band at the limb is the far tier alone; everything inside it is
      the near tier. Nothing else draws the city there.
    - *What is the same*: the texture and the material. Both tiers take
      each texture's one `StandardMaterial` handle (`material`, cached by
      name: the same PNG, the same mip chain, the same sampler, the same
      field-lit pass, the same `GLOW`), and the walls' texel scale is the
      bake's, 12 by 24 m a repeat (`WALL_REPEAT_M`, `metropoline_props.py`'s
      `WALL_U`, `WALL_V`). The mip a pixel takes follows its distance in
      both tiers alike.
    - *What differs, measured at the seam*:
      1. **What the far tier lays.** Past 3.5 km (`FAR_ALL_M`) it keeps
         only buildings 60 m or more (`FAR_TALL_M`, design 28: "the flats
         are under the haze there"). From above they are not: the flats
         (the dark `metro_hab`, 11 % lit) are most of the near city, so the
         band past 3.5 km is towers and spires alone, bright glass with
         the ground between, beside a near city that is mostly dark flats.
      2. **The near chunks are half drawn as they come in.** On the descent
         every near chunk arrives in the second before 157.8 s and fades in
         through the screen-door over 0.8 s (a hand-over from its far
         silhouettes, or a plain fade-in): in the near-only stills at 157.0
         and 157.4 s the near city is a checker of every other pixel, dark
         between; at 157.8 s it is whole. The far silhouettes it takes over
         from should fill the other half, but they are a different shape
         (8 to 16 % fatter, see 3) and, past 3.5 km, not there for the
         flats at all, so the other half shows ground. That is the "fine
         dotted" near city. It is a moment, not a place (the fade
         finishes), but it is the moment the owner looked at.
      3. **The loft is not the bake's shape or UV layout.** Its walls stand
         at the footprint's full width (scale 1.0) where the bake's glass
         stands at 0.92 tapering to 0.86 and its crown at 0.84; its u
         starts again at every face where the bake's runs on round the
         outline; its v is measured from the roof (`(h - y) / 24`) where
         the bake's is from the foot (`-y / 24`), so on a tower whose
         height is not a whole number of repeats the storeys and lit bays
         sit at different heights in the two tiers.
      4. **The glass is the brightest wall** (56 % of its face lit at
         night against the fin's 12 %, the crown's 19 %, the hab's 11 %),
         so wherever towers are seen edge-on the city reads as gold.
    - *The change* (render side, nothing saved or generated moves):
      1. The far tier lays every building, as the near tier does
         (`FAR_ALL_M`, `FAR_TALL_M` go): the same buildings in the same
         places, out to `FAR_M`. Its cost is measured on the Mac
         (`--frame-log` through the descent, before and after) and
         reported.
      2. The far silhouette is the bake's sections on a six-sided
         footprint: the same bands (podium, glass or hab panels, crown,
         a spire's setbacks and fin needle), at the same heights and the
         same scales, with the bake's deck ledges where a band steps in,
         and the bake's UVs (u in metres run round the outline at the
         band's mean scale, v `-y / 24` from the foot), so a tower's
         storeys, bays and lit windows land where the near tower's do and
         a hand-over cross-fades between two pictures that match.
      3. The glass lights fewer bays (recommendation taken, ask only with
         screenshots: the main session's): a bay burns when its hash is
         over 0.75, not 0.3, so a glass face is lit about as much as a
         crown's (about 19 %), and towers read as windows on dark walls
         near and far alike. Drawn by `metropoline_city_art.py` (the
         game's copy; the mockup's script is untouched), the glow map only;
         the glass by day is as it was.
    - *Tests*: `a_far_silhouette_burns_as_its_building_does` (design 46)
      stands, now at the new glass (towers 0.15 of their walls lit near and
      far, spires 0.15, habs 0.115); `a_far_silhouette_is_its_bake`: for
      every prototype the far loft wears the same wall textures as the
      baked part, each over the same heights (within 0.5 m) at the same v
      (within 0.05 of a repeat), and its roof at the bake's top scale;
      `a_far_silhouette_stands_to_its_roof` now reaches a spire's needle.
      The far branch lays every building of the lay (no cull is left to
      test; a chunk test would need the live generator switched, which the
      lib's parallel tests share).
    - *Check*: stills at the owner's frame (157.0 and 157.4 s) before and
      after, with a 1:1 crop of the seam where a near and a far tower stand
      side by side; no video.
    - *Checked* (the Mac, M4 Max, the `fast` build, 1600 x 900 points,
      `PBD_INTRO_FROM=148`, `PBD_SHOTS_NO_UI=1`, before and after one after
      the other in one sitting, `--frame-log` on both). Stills:
      `docs/screenshots/intro-engine/metropoline-tiers-same.jpg`. Before,
      the band at the limb is bright towers and spires alone, flat-sided,
      with the ground between; after, it is the whole city (flats, towers,
      spires) in the bake's sections, its spires stepped with crowns and
      needles, at the near city's tone. At the seam (157.8 s, 1:1) the far
      towers carry the same bands, fins and windows as the near ones and
      the line between the tiers is hard to find. What is left at 157.0 to
      157.4 s is the near chunks coming in: about 30 arrive in the 0.2 s
      before 157.0 s and fade in over 0.8 s, and where they have not yet
      the ground shows the terrain's painted night field (its dots,
      `city_night_field`), dark between. That is the fade's moment, not a
      tier's look, and it is the same before and after (33 against 34 near
      chunks laid by 157.0 s, 4 ms a chunk).
    - *The frame* (the same takes, the 11 s of the descent through the
      city): before p50 16.73 ms, p95 20.84, p99 48.3; after p50 16.70,
      p95 20.63, p99 47.5. No measurable cost from the flats in the far
      tier (one take each on the `fast` build; the p99 is the chunk
      arrivals', in both).
    - *The glass lit share*: needed, and done. With the tiers matched a
      glass tower still burns 33 % of its walls against a hab's 11 %, so
      the towers still read as gold where seen edge-on; at about a fifth of
      its bays (17 % of the face) a tower is windows on dark walls near and
      far.
    - *Found on the way*: `metropoline_city_art.py` rewrites
      `manifest.ron` without the `metro_ship` rows
      (`metropoline_ships.py` writes them), so a plain run of the city
      script drops them; the commit keeps the manifest as it was and only
      the glass glow map changes. Left for the scripts' owner.

51. **Metropoline's city lands as Sequoia's trees do (owner, 2026-12-04, on
    design 50's after stills: a far band, a dark empty gap, then the near
    city at 157.0 s, "the same issue, just less obvious" at 157.4 s; "as
    we zoom in there's a stripe pattern of buildings popping in and out,
    why?"; and "why aren't buildings on this planet working the same way
    TREES worked on Sequoia").** The city's own hand-over scheme is the
    cause of the gap, the stripes and the two looks. It is replaced by the
    trees' scheme (design 41 and 49).
    - *Measured* (the Mac, the `fast` build of design 50 with two
      measurement switches, the descent filmed from the game's own window
      at 60 fps with `tools/record_game_mac.py`, `PBD_INTRO_FROM=148`,
      `PBD_SHOTS_NO_UI=1`):
      - `PBD_CITY_HOLES=1` logs, every look (0.25 s), the chunks in reach
        that no tier draws or draws under half. Counted first over the
        near reach (1.8 km) only: 0 in all 66 looks, so the near city has
        no holes. Counted over the whole reach (6 km, the switch as it now
        stands): 184 of 184 chunks bare at 155.7 s, 265 bare and 157 under
        half of 422 at 155.9 s, 42 and 229 of 905 at 157.2 s; none only
        from 160 s. The gap is the far tier, not yet laid.
      - The gap at 1:1 (157.0 s): a regular grid of single lit pixels,
        eight screen pixels apart, square to the screen and not to the
        ground. That is the screen-door at a share of a few per cent: a
        chunk that has just been laid, fading in from nothing (`Faded` 1
        to 0 over 0.8 s), not the terrain's painted night lights, which
        lie in perspective on the ground.
      - The city's scheme lays chunks one at a time, nearest first, up to
        12 far and 6 near at once, and each fades in from nothing the
        moment it is laid unless a far one stands under it. At the
        arrival the far reach (6 km) holds about a thousand chunks; laid
        at about 4 ms each, the far tier takes over a second to fill, and
        the camera dives through it meanwhile. So the city comes in as a
        succession of patches, nearest first, each mid-fade: strips of
        buildings half drawn beside strips whole, changing every frame
        (the stripes), and at 157.0 s a ring of chunks just laid, a few
        per cent drawn, between the far band and the near city (the gap).
        Per frame, the screen's bare dark area with that grid in it
        (8 px blocks, mean luminance under 20, two or more lit pixels;
        960 by 540): a mean of 50,300 pixels in the second about 157 s
        (peak 77,900), 6,400 in the next, under 1,300 once the city has
        stood a second.
      - A second fault, from the code: a chunk that takes over from
        another (`over`) is spawned with its meshes bare, and its
        `CrossFaded::Coming` is first set by the next frame's hand-over
        pass, so for one frame it is drawn whole on top of the one it
        replaces, then drops to nothing and dissolves in: a building that
        pops in for a frame and out again.
    - *Why the trees do not do this.* Sequoia's trees are drawn by the
      terrain's sets (`planet::trees`): a set is planned for the eye,
      laid whole, and lands at once with its one timed dissolve; while it
      is being laid the set before stands, untouched, and the coarsest
      level (the billboards of every coarse record, design 41) is always
      there under the finer ones. A tree is drawn by exactly one level at
      a time on the band's hard line, which does not move while a set
      stands (design 49); a tree changes level only at a landing, through
      its dissolve: a moment, never a place. The city had none of it: no
      set, a per-chunk fade on the chunk's own clock, and a tier that
      comes in patch by patch.
    - *Why the trees' code cannot carry the buildings.* The trees are
      instances placed per record on the GPU by the terrain's cull from a
      species kit, one mesh per species; a city chunk is hundreds of baked
      buildings merged on a thread into one mesh per texture, from the
      lots of `pbd_core::ecumenopolis`, with no record or species behind
      it. So the city mirrors the trees' scheme on its own chunks, rule for
      rule, and says where it had to go further:
      1. **Sets.** Every look (0.25 s) the city plans a set for the eye:
         each chunk in reach and the one tier that draws it, near within
         `SHOWN_M` of the eye, far out to `FAR_M`. The set lands whole when
         every chunk it needs is laid; meanwhile the set before stands
         untouched, and no chunk changes tier on a line round the eye
         while it is laid (`Plan`, `City::ready`, `land`).
      2. **The coarsest level is there before the eye is.** The trees'
         billboards stand on every coarse record; the city's far tier was
         laid only once a chunk came within 6 km of the eye, so on the
         descent the city had to be laid as the eye fell through it. Now
         the far tier's reach is measured over the ground from the point
         under the eye, not from the eye, and the chunks round that point
         (the far reach, and the near reach for the near tier) are laid
         ahead, from the moment the world is in place, before they are
         wanted. On the descent the far set is laid long before the eye
         comes down (about 1,060 chunks held by 156 s), so the near sets
         land as soon as they are planned. This is the one change to what
         is drawn where: from high over Metropoline the far city now
         stands round the point under the eye, 6 km over the ground, where
         before it waited for the eye to come within 6 km. Seen from
         orbit, the planet's face round the saucer is city, not paving.
      3. **Laid chunks are spawned hidden, a few a frame** (8,
         `STAGE_PER_FRAME`), so their meshes go up to the GPU as they are
         laid and the landing frame only turns them on: a first build that
         spawned a thousand at the landing took a 211 ms frame.
      4. **A hand-over is never a hole.** The near and far shapes are not
         the same pixels (a hexagon against the bake's stepped outline),
         so dissolving one into the other through complementary halves of
         one mask showed the ground through both where they differ: at
         157.0 s a whole region of the near city mid-hand-over was half
         ground, darker than the city round it. Now the coming chunk fades
         in over the first half of the 0.8 s while the one it replaces
         stands whole, and that one fades out behind it over the second
         half (`hand_over`): one of the two is always drawn whole. A chunk
         is never handed over from one still fading in; its turn waits for
         the next set.
      5. **No frame drawn whole by mistake.** The coming chunk is spawned
         with its fade at nothing; the old one set its cross-fade a frame
         late, so for one frame the coming chunk was drawn whole over the
         one it replaced.
      6. **The far loft covers its building's ground.** Measured on the
         baked parts: a hab's roof is 132 m2 against the far loft's 96, a
         tower's 181 against 133, so from above the far city showed a
         quarter more street. The loft's hexagon now reaches the cluster's
         own reach (`(k + 0.5)` cells, not 0.86 of it): roofs within a
         tenth of the bake's (`a_far_roof_is_its_bakes_size`). With it the
         two tiers drawn alone at the same moment (157.8 s, a switch,
         `PBD_CITY_ONE_TIER`) are 53.2 and 54.4 mean luminance, where they
         were 41 and 55.
    - *What stays as it was*: the near and far reaches (1.8 and 6 km), the
      far tier's sections (design 50), the 0.8 s fade, the threads. Past
      the far reach the city is the terrain's painted night lights.
    - *Tests*: `a_set_lands_whole` (nothing lands while a cut of the set is
      unlaid; then every chunk lands in one call, the near one hidden over
      the far one, which stands whole; a chunk with nothing under it fades
      in; one the set no longer holds fades out; a hand-over from a chunk
      still fading in waits), `a_hand_over_is_never_a_hole` (spawned hidden;
      at every share one of the two drawn whole, and the fades only go one
      way), `a_far_roof_is_its_bakes_size`.
    - *Measured after* (the Mac, the `fast` build, `PBD_INTRO_FROM=148`,
      the same seed, the build before (design 50) and this one, one after
      the other):
      - Chunks within 6 km of the eye that no tier draws, or draw under
        half (`PBD_CITY_HOLES`, every 0.25 s): before, 184 of 184 at 155.7
        s, 265 + 157 of 422 at 155.9 s, still 42 + 229 of 905 at 157.2 s,
        none only from 160 s; after, at most 3 % of the reach in any look
        (0 bare until 157.3 s; a few at the edge of the reach as the eye
        moves along the avenue, each fading in).
      - The bare ground on screen, every 0.1 s from 155 to 160 s and every
        0.5 s round it, on the game's own 3200 x 1800 stills (8 px blocks
        nearly black with a few lone lit pixels: ground with no building,
        the screen-door's few drawn pixels or the painted night lights;
        the city seen from above, its black roofs edged with lit walls,
        scores about 3 % whatever draws it): before, 13.7 % of the screen
        at 156.7 s and 10.0 % at 157.0 s (the gap), over 4 % from 156.7
        to 157.2 s; after, at most 4.1 %, the city's own 3 to 4 %, from
        156.3 to 158.2 s, as before's from 157.4 s.
      - Buildings appearing or vanishing: by construction now none. Every
        chunk is spawned hidden and shown by a timed fade, and leaves by
        one; a hand-over keeps one whole. The 60 fps takes were scored too
        (8 px blocks that change by more than 40 and change back the next
        frame), but on the take's 1080p video the windows' shimmer and the
        capture's uneven frames swamp it (the count is as high on the
        spires at the limb as anywhere), so it says nothing either way and
        is not used.
      - The frame (the same stills' runs, 150 to 162 s, screenshots in
        both): before p50 16.68 ms, p95 21.0, p99 25.3, max 49.8; after
        p50 16.84, p95 21.9, p99 44.8, max 52.0. The screenshot frames are
        about 48 ms in both; the after has two or three more frames of 35
        to 45 ms, at the arrival and as the near sets land. Stated, not
        hidden: a little more is drawn while the saucer is still high (the
        far city round the point under it).
    - *Stills*: `docs/screenshots/intro-engine/metropoline-city-lands-in-sets.jpg`:
      156.7, 157.0 and 157.4 s before and after; the near tier alone and
      the far tier alone at 157.8 s; and a 1:1 crop at 157.0 s where the
      before shows the gap of night dots and the after shows the city
      whole from the band to the saucer.

52. **Metropoline: more sea, colour across the city, the sea lit at night,
    and smog in the upper air (owner, 2026-12-04, on the latest take:
    "that looking nicer, more oceans, variations in colors, maybe some
    buoys boats on the ocean so its not completely dark", and "theres not
    a lot of cloud or haze in upper atmos").**
    - *Seen* (the Mac, M4 Max, the `fast` build at `3f4e0376`, a 1600 x
      900 point window, `PBD_INTRO_FROM=148`, `PBD_SHOTS_NO_UI=1`, stills
      every second from 148.5 to 166 s; Sequoia at 63 to 68 s and Solaria
      at 186.5 to 190 s for the same approach): from orbit Metropoline is a
      tan-gold disc (the far tier's 6 km of towers round the point under
      the saucer, design 51) inside a ring of the painted night field,
      itself tan blotches and dark gaps, with a few dark teal seas; down
      among the towers everything is the one amber. Its limb is a thin
      peach crescent where the star is behind it, and there is almost no
      cloud.
    - *Measured* (a script over the stills: the disc fitted from its edge,
      its pixels classed; the generator sampled on 40,000 points):
      - **Sea**: 29.9 % of 4004's sphere is sea (rivers 0.5 %); the run's
        face shows less: 13 to 19 % of the disc's pixels at 152 to 154 s
        are dark sea or dark district, and none of the descent's frames
        from 156 s shows a coast. The land bias sets it: 0.12 today; 0.06
        gives 42 %, 0.04 about 46 %, 0.0 56 %.
      - **Colour**: the lit pixels (saturation over 0.25, brightest
        channel over 60) have one hue, 37 degrees (amber), with a circular
        spread of 4 to 6 degrees, all in one 30-degree bin; Sequoia's lit
        disc spreads 32 to 62 degrees over 4 to 5 bins, Solaria's 52 to 58
        over 5. The far tier's disc and the painted field's lit districts
        are about as bright (mean luminance 54 and 47 of 255 at 154 s), but
        the painted field's districts are on or off (its far average,
        `min(share x ..., 1) x 0.3`, is saturated wherever a district is
        lit at all), so it reads as blotches; and the far sphere before the
        hand-over wears `map_metropoline_glow.png`, a hand-drawn speckle
        that knows nothing of the world's seas.
      - **Cloud**: 0.5 to 1.6 % of Metropoline's disc is cloud (its
        `cloud_cover` 0.08), against Sequoia's 17 to 24 % and Solaria's 39
        to 40 %. Its air shell is 0.1 R (Tenebris's 0.2). Seen from the
        night side nothing lights its air or its clouds: the dome scatters
        only the star, the puffs take only the sun, the sky and a daytime
        bounce, so at night they are dark over a lit city.
    - *(a) More sea, and the city meeting it.* A new generator,
      **Metropoline v5, 4005**: 4004 with its land bias 0.12 to 0.04, about
      46 % sea, otherwise 4004 (the ecumenopolis, no flora, no towns).
      *Saves*: no save names a world that is not Tenebris
      (`planet_gen::worlds`: a save's generator is a Tenebris version, and
      none of these is one), so no save moves; still, a changed world is a
      new id carried beside the old (CLAUDE.md, "Saved games survive every
      change"): 4004 is carried and stays pinned by its digest, 4005 gets
      its own digest test, `intro_worlds.ron` names 4005 and
      `world_looks.ron` gives 4005 its own look (4004's unchanged). The city
      already stops at the water (a lot is never on it); the coast is lit
      by (c)'s buoys and the boats off it. The run keeps its own search
      (`planet_frame`, land under the whole run); the stills check that
      sea is in view on the descent, and if it is not the run's search
      prefers a coast for an ecumenopolis.
    - *(b) Colour across the city.* One function decides a district's
      light everywhere it is drawn: `pbd_core::ecumenopolis::district_light`
      (planet-frame metres): districts are the cells of a 3D grid
      (`DISTRICT_LIGHT_M`, 900 m) warped by the value noise the painted
      field already uses, so their borders wander; each takes one of five
      window palettes by its hash (amber, sodium orange, warm white, teal,
      rose, as multipliers on the windows' own amber), and a level from the
      painted field's own district share (0.35 to 1), so some districts
      burn and some are dim. The noise and its hash are ported to Rust
      integer for integer from `planet_surface.wgsl` (a test holds the
      shader's constants and palette to the Rust ones).
      - The near and far tiers: each building's vertices carry its
        district's light as a vertex colour, in both tiers alike, and
        `field_lit.wgsl` multiplies a `GlowsAtNight` mesh's night glow by
        it (its base colour stays white, so the walls by day are
        unchanged).
      - The painted field (`city_night_field`): its far average is the
        district's level times its palette, not saturated, the same mean
        the buildings average to.
      - The far sphere before the hand-over: its night map is baked from
        the generator at run time (`body_albedo`, beside its albedo) by the
        same function and the same mean, the sea dark but for (c)'s lights,
        and `far_body.wgsl` burns it by the night's share as the terrain
        does. `map_metropoline_glow.png` goes.
      - The same picture in every tier: no tier has a gain or a distance
        term of its own (memory `lods-share-one-look`).
    - *(c) The sea lit at night: buoys and boats.* Baked, not built in
      code: `tools/art/metropoline_boats.py` writes
      `assets/models/props/metropoline_boats.glb` with its table and
      `metro_boat.png` and its `_glow` twin (16 or 32 px, the city's
      palette, manifest rows): a ferry, a work boat and a cruiser, each one
      lofted hull whose deckhouse is the section rising (no box on a deck),
      and a channel buoy, one lathed float narrowing to a mast and a lamp;
      the running lights (red to port, green to starboard, a white
      masthead, a buoy's red, green or yellow lamp) and the cabins'
      windows are in the glow map; smooth normals but at the sheer.
      - Placed by code on the water (`pbd_core::ecumenopolis::lay`): a lot
        on the sea (not a river or a canal) at least 4 m deep carries a boat
        by its roll (one in 90), its heading by its roll; a wet lot with a
        dry neighbour (the shore) a buoy (one in 6), so the coasts are lined
        with lamps. They float at the sea's level and stand still (the
        sea's swell is not under them; noted). Derived, never saved.
      - LOD (memory `one-lod-handover`): a chunk's craft are merged into
        its meshes in both tiers, the same baked meshes, so a chunk's
        hand-over (design 51's sets, one tier whole while the other
        dissolves over 0.8 s) carries them with it and nothing changes
        look at the swap. Lit as the terrain is (the chunk root's
        `LitByField`, `LitLikeTerrain`), lights burning at night
        (`GlowsAtNight`).
      - From afar, past the chunks: the water pass draws the sea's lights
        as the terrain pass draws the city's, a hash grid of points (red,
        green, white) on open water, averaged where a pixel holds many,
        gone within the near reach where the boats are drawn
        (`sea_night_lights`, a new lane of the water's view); the far
        sphere's night map holds the same mean over its seas. So from orbit
        the seas are a faint scatter of lights, not black.
    - *(d) Cloud and haze in the upper air*, with the game's own systems
      and the same numbers far and near:
      - 4005's look: `cloud_cover` 0.08 to 0.45 and `shell` 0.1 to 0.2
        (Tenebris's), the smog's brown scatter (design 29) kept. The far
        painted clouds (design 40) read the same cover through the far
        cloud map, and the far dome is the live dome (`sky::dome_air`), so
        the hand-over does not change either.
      - The city lights its air and its clouds at night: a world look's
        `city_air` (an RGB glow, Metropoline's amber; zero on every other
        world): the dome adds the city's light scattered by its air, low
        air most, on the night side (`sky_atmosphere.wgsl`, the same
        sixteen steps), so the night limb and the disc wear a warm smog;
        the puffs take it on their undersides at night
        (`cloud_puff_fragment`'s ground term), and the far painted clouds
        the same (`far_body.wgsl`). Both domes take it through `dome_air`.
    - *Tests*: 4005 carried with its own top digest, its sea share
      between 0.4 and 0.55, 4004 unchanged; `district_light` the same for
      the same place and spread over the palettes; the WGSL port holds the
      Rust constants; a boat only on deep sea, a buoy only on the shore,
      none on a lot that carries a building; the boats' glb in its table
      with manifest rows; the far night map dark on the sea but for its
      lights, its land's mean the painted field's.
    - *Check* (stills, no video): before and after at the same times: from
      orbit (153 s), mid-descent (157 s), among the towers (160 s), and a
      sea close-up with boats and buoys; the same measures again (sea
      share, hue spread, cloud share, limb). The frame through the descent
      (148 to 170 s, `--frame-log`, p50, p95 and p99), before and after in
      one sitting.
    - **Built and checked** (the Mac, M4 Max, `fast` builds, 1600 x 900
      points, `PBD_INTRO_FROM=148`, `PBD_SHOTS_NO_UI=1`; the "before" build
      is the branch's head under this change, `3a09d30e`, with its own
      assets). As designed, with these findings and changes:
      - *The descent sees the sea*: with no change to the run's search,
        4005's run lands by a coast; the sea is in frame from 152 to 158 s
        and the avenue runs beside it, so the run's coast preference was
        not needed and was not built.
      - *The district light rides in u, not a vertex colour*: as first
        built each building carried its district's light as a vertex
        colour, and that cost 0.6 ms at the 95th percentile on the descent
        (measured: the same world, 4004, with and without the colour
        attribute, 20.7 against 21.3 ms; 16 bytes a vertex over every
        chunk). It is now a code in the whole 64s of the vertex's u
        (`ecumenopolis::district_code`, `field_lit.wgsl`'s
        `district_glow`): every part's own u lies within 0.4 of a step (a test), the
        textures repeat, so no texel moves, and the level is kept to 16
        steps. The picture is the same.
      - *The sea's far mean*: at first as bright as the city's (the
        painted sea outshone the land from orbit); now a fifth of it
        (`SEA_LIGHT_FAR_MEAN` 0.07, the far map's test asserts the sea
        darker than the land).
      - *The clouds* take the city's light through them (`mix(1.0, 0.6,
        h)` up a puff), not only on their undersides: seen from orbit, a
        deck lit only underneath was dark tops over the lights. 4005's
        cover is 1, Sequoia's; its air's `city_air` (0.05, 0.03, 0.013).
    - *Measured after* (the same scripts as before):
      - Sea: 46 % of 4005's sphere (30 % of 4004's); of the disc at 153 s,
        30 % against 19 %.
      - Colour: the lit pixels' hue spread 19 to 47 degrees over 2 to 4
        30-degree bins at 153 to 160 s, against 4 to 15 degrees in one bin.
      - Cloud and air: the grey-cloud measure no longer finds the night
        clouds (they are amber now, lit by the city), so it is not quoted;
        in the stills the deck reads as amber patches over the night side.
        The limb's band past the disc is 0.18 R at 154 s (0.15 before),
        with the shell at 0.2 R.
      - The hand-over (151.4 s far sphere, 151.8 s live planet): the same
        districts, seas and ring; the far sphere a little warmer.
    - *The frame* (150 to 170 s of the cutscene's clock, two runs each,
      alternated, nothing else running): before p50 16.78 / 16.78, p95
      20.36 / 20.47, p99 25.98 / 24.07 ms; after p50 16.80 / 16.81, p95
      22.24 / 21.86, p99 26.17 / 24.47 ms. So p95 is up about 1.6 ms and
      p50 and p99 are unchanged. By A/B: the shader additions (district
      palette, sea lights, the dome's city air) about 0.3 ms
      (the three turned off in the shaders, 22.07 with all of them off), 4005's
      world itself (more sea on screen) about 0.8 ms (the same code on 4004,
      21.3), the clouds nothing measurable (cover 0.08 against 1 gave the
      same numbers). Stated, not hidden: the sea the owner asked for costs
      most of it.
    - *Stills*: `docs/screenshots/intro-engine/metropoline-seas-colour-smog.jpg`:
      before and after at 153 (orbit), 157 (mid-descent) and 160 s (among
      the towers); the same place on 4004 and 4005 at 45 m (`--at -14.2
      162 --fly --height 45 --pitch -18 --yaw -40 --time 12`): a city
      before, a coast, the sea and a ferry after; 1:1 crops of the ferry
      (lit windows, its port light and their glints) and the shore (buoys'
      red and yellow lamps, the city in the water); and the far sphere and
      the live planet either side of the hand-over.
    - *Left for the owner's eye*: the ring of lit air round the limb is
      wider with the 0.2 R shell (Sequoia's width); the boats and buoys
      stand still on the swell; from the cutscene's heights the buoys are
      a few pixels; Metropoline's brown fog hides the sea past a few
      hundred metres at street height. `tools/art/metropoline_ships.py
      --check` already failed on the branch before this change (rows added
      after its own in `manifest.ron`); the boats' script keeps its rows
      before the ships' so it does not add to that.

53. **The stars snap between worlds, and the saucer's light jumps (owner,
    2026-12-04, on take 3).** Two notes on the space legs (62 to 65, 102
    to 106, 137 to 142, 147 to 151, 173 to 176 and 217 to 222 s):
    "background stars are snapping, this means that the star skybox is
    changing position or orientation, that should never happen. background
    stars should render as a projection behind every other render
    objects", and "spaceship needs better transition lighting, lighting
    likes to change abruptly".
    - *How it was measured.* The take frame by frame (60 fps, 1080p):
      consecutive frames' star points (small bright maxima, the saucer,
      the worlds and the bar masked) phase-correlated, a one-frame change
      of the whole field flagged where the correlation falls below 0.3
      between frames whose neighbours correlate above 0.5. And a
      measurement instrument, `PBD_INTRO_TRACE=1` (`intro_trace`, one
      `INTRO_TRACE` line a frame after the transforms are propagated,
      changing nothing drawn), on the same build and the same route: the
      stars' error on screen (each of four probe stars' direction from the
      eye as drawn, against its direction at infinity in the field's own
      turn, the camera's position playing no part), and everything that
      lights the saucer (which copy shows, the key light's direction in the
      system frame, colour and lux, the exposure, the far copy's colour,
      the hull lamp, the near copy's sun share) with the saucer's box on
      the screen, so its brightness is read off the take's pixels in that
      box.
    - *The stars: the finding.* The field's turn is right: it is
      `Now::turn` in every frame of the voyage (design 39), and the trace
      reads under 0.04 degrees (f32 rounding) between the field's turn and
      the camera's frame turn through every space leg, hand-over and visit
      edge. What moves is
      its centre. The field is a shell of quads 180 km out, and
      `scene::center_stars` puts its centre on the engine's planet while
      the eye is within 8 km of it and, past that, 8 km from the eye toward
      that planet (`STARS_HELD_M`). So in the voyage every star stands up
      to 2.5 degrees off its true direction (the trace: 2.19 mean, 2.55
      max after 53 s), the offset set by which way the engine's planet lies
      from the eye. When the engine's planet changes (a world put in
      place) or the camera is placed in another frame (a visit's edge) that
      way changes in one frame and the whole field jumps by up to twice
      that, while the saucer and the worlds, placed from the camera, stay:
      the frames the take flags, at 62.38 s (Sequoia put in place,
      correlation 0.12 between frames that correlate 0.99 either side),
      66.52 (Sequoia's visit begins), 116.73 (Necromoria's), 175.50 (Solaria
      put in place), and smaller at the others. The 8 km hold was added
      so the voyage's eye never leaves the 180 km shell.
    - *The stars: the change.* The star field is drawn at infinity, a
      projection behind everything: `stars.wgsl` turns each star's
      direction by the field's rotation alone and projects it with w = 0,
      so no translation (the eye's, a rebase's, the shell's centre) enters,
      and puts it on the far plane (depth 0 in Bevy's reverse-z, which the
      opaque pass's greater-or-equal test keeps behind every drawn thing).
      `center_stars` and `STARS_HELD_M` go; the field's transform carries
      only its turn. The turn is unchanged: the sky clock's in play (the
      planet's spin, which is the camera's own rotation in the system
      frame) and, while the cutscene places the camera, `Now::turn`
      (design 39), so seen from the camera a star stands at its fixed
      system direction whichever frame the camera is in, and the jerk 39
      removed cannot return: what moves a star on screen is the camera's
      rotation alone. Nothing else reads the field's depth (it has no
      prepass, so `ssr_capture` and the rain splash never saw it).
    - *The stars: test.* A GPU test runs `stars.wgsl`'s own placement
      (`star_clip`, sliced from the file) for one view rotation from eyes
      at the origin, 20,000 km off and inside a visited world's frame, and
      holds every star's screen place identical and its depth 0; the
      existing `the_stars_hold_still_across_a_visit_edge` keeps the turn.
    - *The saucer: the findings* (the trace's steps frame to frame, the
      box's brightness off the take):
      1. **Its two copies swap in one frame.** Under 600 m over a world it
         is the near copy, lit as the terrain is (the field's sun, the
         sky's fill, the city's glow under it); above, the far copy, lit by
         the scene's key light alone. The swap is instant, at every visit's
         climb-out and descent (75.35, 102.14, 122.14, 137.01, 157.40,
         170.98, 204.39, 217.07 s) and the camp's lift-off (51.39). Leaving
         a world the near copy's shade side is filled by the sky and the
         city, the far copy's is black: at 170.9 s the box goes from 44 to
         7 (of 255) in one frame, the pale teal hull to a silhouette with
         its rim lamps. That is the owner's "lit to dark".
      2. **The sun's share steps.** Out of and into a world's shadow the
         share of the star the far copy takes (`sun_on_saucer_rgb`, right
         for where it is) runs 0 to 1 in 0.12 to 0.6 s as the route crosses
         the terminator fast: 58.8 s (0 to 0.95 in 0.6 s), 155.26 (0.17 to 0
         in 0.13 s), 172.37 (0 to 0.19 in 0.1 s).
      3. **The key light jumps.** Its direction is the star from the
         parked camera in a space leg, the sky clock's sun in a visit and
         near home, and between systems the next system's star: steps of
         3 to 8 degrees at each visit's edge (66.57, 106.67, 116.82,
         141.23, 185.85, 220.69 s) and a whole flip, 180 degrees with the
         colour and lux of the other star, at each change of system (111.56,
         146.45, 180.65 s: the facing side goes from lit, +1, to unlit, -1,
         in a frame).
      4. **The far copy's colour lags its light by a frame.** It is set
         from the key light's lux so the two cancel (design 31), but
         `shade_saucer` is not ordered after `intro_worlds::place`, which
         sets the lux: at 111.56, 146.45 and 180.65 s the lux steps and the
         colour follows a frame later (one frame of 0.73 or 1.36 times the
         brightness).
      The exposure never moves (0.0010 throughout), and nothing else
      steps.
    - *The saucer: the change* (render side only; nothing saved changes):
      - The copies cross-fade over `SAUCER_SWAP_S`, 1.5 s, through the
        screen-door mask the engine's cross-fades use (`CrossFaded`,
        `townsfolk` 15.3): the share of the far copy runs linearly in
        time toward 1 above 600 m and toward 0 under it, both drawn while
        it runs. For that the far copy is field-lit too, in a new plain
        mode (`field_light::SceneLit`, its row's `look.x` -1): Bevy's own
        picture of it (the key light, the hull lamp) exactly as today,
        only taking the field's fades. Its colour is now set on its
        field-lit material's base. *As built:* the near copy is drawn
        whole under the far one, and only the far one goes through the
        mask (`CrossFaded::Coming`), a constant depth bias
        (`SAUCER_FAR_DEPTH_BIAS`, so its pipeline is warmed with it)
        making it the one seen where it draws. The complementary mask on
        the near copy (`Leaving`) was tried first and its hull drew
        nothing at all through it in the game, for a reason not found;
        the bias needs no mask on the near copy.
      - The far copy's sun share eases toward the share where it is, with
        a time constant of `SAUCER_EASE_S`, 0.4 s: a step in it becomes a
        ramp of about a second and a half, and an eclipse's own ramp is
        kept, a little later.
      - While the voyage places the camera, the key light's direction and
        colour ease toward what the cutscene sets them to with the same
        time constant (`intro::ease_key_light`, after every writer and
        before the transforms propagate): a visit's edge is a turn of a
        few degrees over a second, a change of system the light swinging
        round to the next star over about a second and a half. Its lux is
        not eased: the far copy's colour cancels it, and the cabin's seal
        must stay a cut. Outside the voyage (the camp, the cabin, play) it
        is set as it was. *Found building it:* the ease has to run in the
        system frame (the render frame turns under the light at a visit's
        edge, and an ease in render space read as a 20 to 115 degree jump
        there), and while parked its target is the star from the camera
        worked out in the ease itself (`intro_worlds::key_star`, which
        `place` now uses too), not the light as the sky left it: the sky
        clock is set for a visited world a frame after its visit begins,
        and that one stale frame of the sky's sun was a target 100 degrees
        off.
      - *Found in the first take after it:* from Sequoia on, the near
        saucer's hull drew half dithered or not at all (only its unlit
        well showed). The field's rows buffer doubles when it outgrows
        itself, and `FieldRows::rebind` gave the new buffer only to the
        materials still in its shared map, which forgets a material once
        its base `StandardMaterial` is gone, while its meshes still draw
        with it. The saucer's parts (whose bases go when the field takes
        them) kept reading the old buffer, no longer written, and drew
        whatever fades a dead row held. The far copy's twenty-odd rows made
        the buffer cross a doubling during the voyage. `rebind` now gives
        the buffers to every field-lit material alive; a test
        (`a_grown_buffer_reaches_every_material`) pins it. This was latent
        for any field-lit mesh whose base is dropped.
      - `shade_saucer` runs after the key light is eased, so its colour
        and the lux it cancels are the same frame's.
      - The saucer stays lit by the system's real sun: the share past the
        world and its air and the star's colour and direction are the
        ones it had, only reached over time.
    - *Tests.* The swap share moves linearly and takes `SAUCER_SWAP_S`
      either way; an eased value never steps by more than its time
      constant allows in a frame however far its target jumps, and
      arrives; a 180-degree flip of the key light's target turns it no
      more than the ease allows per frame and arrives; a `SceneLit` root's
      meshes get rows whose `look.x` is -1 and `field_lit.wgsl` draws them
      as Bevy's picture.
    - *Proof.* A new take (renamed binary, `--window-match`, OBS quit
      after) scanned as above: the field's one-frame changes in the space
      legs and at every hand-over gone, the trace's star error 0 to
      rounding; the saucer's box brightness with no frame-to-frame step
      at the swaps, the eclipses and the system changes; before and after
      stills at the swaps and a hand-over.
    - *Measured on take 4* (the Mac, M4 Max, `fast` build, 1600 x 900
      point window filmed at 1080p60, `PBD_INTRO_TRACE=1`;
      `output/videos/pale-blue-dot-intro-cutscene-take4-1080p60.mp4`, kept
      local):
      - *Stars.* The trace's error through the voyage (9,662 frames, 53.5
        to 222 s): 2.19 degrees mean, 2.55 max before; 0.0000 after. The
        take's correlation between consecutive frames at the hand-overs
        and visit edges: 62.38 s 0.12 before, 0.90 after; 66.52 s 0.13,
        0.74; 220.58 s 0.40, 0.66. The other edges (106.7, 116.7, 141.1,
        175.5 s) fall in the dust legs, where the moving streaks keep the
        correlation low in both takes; there the stars themselves stand
        still frame to frame after (the overlay stills). No one-frame
        change of the field is left at any edge.
      - *Saucer.* The trace's frame-to-frame steps through the voyage:
        before, 9 instant copy swaps, 3 key-light flips of 180 degrees
        with their colour, 6 visit-edge turns of 3 to 8 degrees, 3 colour
        lags of a frame and 3 sun-share steps of 0.1 to 0.6 s; after,
        none: the swaps run 1.5 s, the light turns at most 7.6 degrees a
        frame (the ease's first frame of a whole flip), the colour and
        share move a few hundredths a frame and the colour cancels the
        lux in the same frame. The box's brightness off the take has one
        step left past 25%, at 66.5 s, which is the planet behind the
        saucer (Sequoia's far sphere handing over to the live world,
        design 31), not the saucer; at 171.0 s, the owner's lit-to-dark,
        the box falls 44 to 7 in one frame before and over 1.5 s after.
      - *Seen, not measured.* Under Metropoline at night the near copy is
        now dark like the far one (before it was a pale teal there): it is
        the same field light it always had, but it now reads the rows
        buffer that is written (the rebind fix), so what it showed before
        may have been a dead row's. Left for the owner's eye.
      - *Stills*: `docs/screenshots/intro-engine/stars-at-infinity-before-after.jpg`
        (consecutive frames overlaid, red then green, yellow where a star
        stands still), `saucer-light-eased-before-after.jpg` (Sequoia's
        descent, the climb out of Metropoline's shadow, a change of
        system) and `saucer-light-before-after-plot.png` (the box's
        brightness through the take).
      - The frame cost was not measured (no `perf_suite` sitting): the
        stars are the same quads, the far saucer gains a field row per
        part and is drawn with the near one only during a 1.5 s swap.

54. **Solaria's green is one green (owner, 2026-12-04, looking down from
    the saucer at 205 s: "the green is also kinda too uniform", and on the
    trees: "different shades of green on plants usually in real life break
    this up, maybe normal maps on those billboard[s] would give trees some
    contrast?").** From 40 to 300 m up over Solaria's farms the meadow, the
    forest's crowns and the far hillside are one flat saturated lime,
    broken only by the brown tilled plots and the dark streams.
    - *Measured* (the Mac, M4 Max, `fast` at `af445d42`, 1600 x 900 point
      window, `PBD_INTRO_FROM=198 PBD_SHOTS_NO_UI=1 PBD_INTRO_SHOTS` at
      200, 202, 205, 208, 211, 212 s; Sequoia at 77 to 80 s for the same
      descent; a script over the stills: the green pixels, hue 55 to 160,
      saturation over 0.25, and the spread of 40 px block means, the
      patch-scale variation the eye reads as uniform or not):
      - Solaria at 205 s (straight down on the farm and its forest): 87 %
        of the frame green, hue 89 +- 9.6 degrees, saturation 0.88; the
        block means' hue spread **3.4 degrees** and value spread 0.060. At
        208 to 212 s (the farm and the hillside): block hue spread 6 to 7
        degrees, all of it in two or three 10-degree bins.
      - Sequoia at 77 to 80 s: block hue spread **25 to 34 degrees** over
        five or six bins (its sod, its sea-green shallows, its rust crowns).
      - The home planet's grassland is not on the cutscene's route by day;
        its ground is compared by its tiles (the atlas, each sheet's
        ground tile's mean): Tenebris draws its three green biomes from
        three sheets: fields hue 79 degrees value 0.54, jungle 132 degrees
        value 0.37, swamp 81 degrees value 0.32, a 53-degree spread and a
        value ratio of 1.7. Solaria draws fields, jungle and swamp all from
        `verdigris_garden`, whose ground is hue 86, value 0.67, saturation
        0.79, and its leaves hue 88, saturation 0.79: the ground and the
        crowns are the same green.
    - *What makes it uniform* (each part checked in the code):
      1. **One sheet for three biomes** (`world_looks.ron`: fields, jungle
         and swamp all `verdigris_garden`), so every green top is the same
         tile; a top's tile is chosen by its biome's sheet only.
      2. **One tuft ramp and one plant mean** for the three (`flora_kit`'s
         `Roster::SOLARIA`: `0x4e8a14, 0x68a81c, 0x88c626` for all three).
      3. **No per-tree colour**: `tree_tint` (`conifer-shading` D) gives a
         tree its own value and hue only on a conifer; Solaria's orchard,
         blossom and parasol crowns are each one green, tree after tree,
         and their leaf tile is the meadow's hue.
      4. **No moisture or height in the colour**: nothing in the draw reads
         where a meadow is drier or wetter; the per-cell jitter is +-6 % of
         value.
      5. **The far sphere** is baked from the same sheet's tile mean
         (`body_albedo`), so from orbit too the land is one lime.
      - *Not the cause: the billboards' lighting.* The far forest's
        billboards already take the near model's own normals and
        root-to-tip shade, baked beside each view (`tree-impostor-depth`,
        `scatter.ron`'s `tree_impostor_relief` 1.0). Checked on the
        stills: with the relief set to 0 (the flat card) the far hillside
        at 211 s is a different picture (a mean change of 27 of 255 a
        pixel, value 0.59 to 0.47), so the relief is on and lighting the
        crowns; what it lights is one green crown beside the next. With
        the sun 35 degrees off the landing's up and the camera looking down
        with it behind, little of any crown's shade side is in view, near
        or far. No new normal map is made; the per-tree shade (below)
        is what breaks the far crowns up, in both tiers alike.
    - *The plan: Solaria v4, generator 3004.* The variation is the world's
      own data, decided in one place, `pbd_core::meadows`, and drawn the
      same in every tier (`lods-share-one-look`):
      - **Moisture from the biome and the ground.** A meadow's wetness is
        its biome (fields dry, swamp wetter, jungle wettest), its height
        over the sea (low ground by the water wetter, the ridges drier) and
        a broad value noise (520 m and 140 m), ported line for line between
        Rust and the shader as design 52's `city_noise` is. Its shade is a
        multiplier on the green, in linear light, between three stops in
        Solaria's own palette: **dry** yellow-green (the straw end of the
        lime ramp), the **meadow** itself (one, the tile as drawn), and the
        **woods'** deeper green; a fine noise (40 m) moves the value +-7 %
        so neighbouring patches differ.
      - **Wildflower patches.** In a dry-to-meadow field, where a 90 m
        noise is high, a whole cell (its own roll, so never a cut cell)
        draws the sheet's flowered meadow tile (`verdigris_garden` (3,2),
        lilac and cream flowers), and at range that tile's mean, already
        in the sheet.
      - **Every green takes it**: the ground's top and its sod lip, the
        tufts and blades, the plants' leaves and the trees' crowns (near
        leaves, mid cards and far billboards, the same function at the
        same place), and the far sphere's bake (its texel's biome and
        height). Earth, stone, flowers, fruit and bark keep their colours.
      - **Each plant its own green.** A tree's crown takes its own value
        (+-10 %) and hue nudge (+-6 %, toward yellow or toward blue-green)
        from its seed, `tree_tint`'s own term, on Solaria v4's species;
        the near model and the far billboard share the seed, so a tree is
        the same shade in every tier. A tuft or a plant takes its own
        +-8 % from its seed, as the creatures' coat tints theirs.
      - **Crops** stay as the farms draw them: six crops and two stages
        already (`solaria_towns.ron`), which read on the stills; v4 is
        added to the farms' generators.
      - *Saves*: no save names a world that is not Tenebris
        (`planet_gen::worlds`), so no save moves; still, the changed world
        is a new id beside the old (CLAUDE.md, "Saved games survive every
        change"): 3003 is carried unchanged and keeps its look (the
        shade is off for it); 3004 is 3003's ground, cell for cell (its top
        digest equals 3003's), with `meadows: Some(Meadows::SOLARIA)`, and
        its own digest test pins the shade over the sphere.
        `intro_worlds.ron`, `world_looks.ron`, `solaria_towns.ron` and the
        rings name 3004. Tenebris, Sequoia, Necromoria and Metropoline do
        not change: the shade and the per-plant tint are off for every
        generator without `meadows`.
    - *Where the shader learns it*: `flora_world.w` (spare until now) is
      one while the live world has meadows. The shader's constants (the
      stops, the scales, the salts) are held to `pbd_core::meadows`'s by a
      test, and a test samples the Rust function against values computed
      from the shader's formula transcribed.
    - *Check*: stills of the pass at 200, 205, 208 and 211 s and a close
      crop of a tree stand near and far, before and after, as one contact
      sheet in `docs/screenshots/intro-engine/`; the green spread
      re-measured by the same script; the frame cost on the Solaria pass
      (`--frame-log`, old and new in one sitting).
    - *Built* (tuned on the stills; the plan's numbers moved, these are
      what shipped, `pbd_core::meadows` and its port):
      - Solaria's green land, sampled on 6,000 points: jungle 52 %, fields
        33 %, swamp 10 %; their wetness medians 0.74, 0.41 and 0.68 (the
        biome terms +0.45, +0.12 and +0.30; height dries by 0.30 at 70 m,
        the ground under 8 m up to 0.12 wetter).
      - The noises at 300 m and 90 m (weights 0.55 and 0.45): at 520 m and
        140 m a 300 m view held one patch. The patch value +-12 % at 30 m.
      - The stops: dry (2.10, 0.92, 1.40), about sRGB (159, 165, 44) on the
        lime; woods (0.42, 0.62, 1.10), about (75, 139, 38). A crown takes
        0.6 of its place's shade, so a dry ridge's trees go olive rather
        than gold.
      - Each tree its own value +-18 % and hue nudge +-14 % (by its seed,
        the same seed near and far); tufts, blades and bushes the same.
      - Wildflower cells in any drier green meadow, thinning as the meadow
        wets from 0.50 to 0.62 so a patch fades rather than stops; the
        patch noise 90 m, filling over 0.55 to 0.75, at most 85 % of its
        cells.
      - Not on the far sphere: the flowered cells (the flowered tile's mean
        is within 5 % of the meadow's).
    - *Measured after* (the same script, the same moments, 3003 against
      3004): block hue spread 3.4 to **7.3 degrees** at 205 s, 6.7 to 10.0
      at 208, 6.2 to 9.1 at 211, 8 to 16.5 at 200 (from orbit); block value
      spread 0.060 to 0.070, 0.086 to 0.099, 0.073 to 0.093. The far
      hillside alone (211 s, its top quarter): hue spread 6.0 to 8.5.
      Still under Sequoia's 25 to 34: Solaria stays a vibrant yellow-green
      world by the owner's word, so its greens spread within that hue, not
      across to Sequoia's rust and teal.
    - *Frame cost* (the Mac M4 Max, `fast`, 1600 x 900 points, the pass
      from 198 s, the frames between the stills at 200 and 214 s, old and
      new interleaved four times): median wall 17.0 / 17.2 ms before
      against 17.7 / 17.6 after on the last pairs (two earlier pairs 19.1 /
      17.0 against 18.6 / 17.3); p95 and p99 swing 26 to 76 ms between runs
      of the same binary. Other sessions' games and builds ran throughout,
      so this is a check, not a benchmark: the shade is a few value-noise
      lookups on the green fragments, under a millisecond if anything.
      No GPU pass times (the frame log has none on this Mac).
    - *Stills*: `docs/screenshots/intro-engine/solaria-greens-before-after.jpg`
      (200, 205, 208, 211 s) and `solaria-greens-trees-before-after.jpg`
      (near trees at 205 s, the far forest's billboards at 211 s). The
      garden ring's hull at 200 s is lit in some runs and dark in others,
      before and after alike (its brightness over 12 runs: 66 or 172); not
      this change.
    - *For the owner*: whether the dry ridges' olive crowns read as dry
      summer or as autumn; whether the greens should spread further (the
      stops and the per-tree range are the knobs).

55. **The vortex's islands lit by the vortex (owner, 2026-12-04, on take
    4 at 3:50 to 4:15: "lighting for the vortex stuff is kinda weird").**
    In the owner's frame an island of the next era (a grass block with
    dirt sides and a cart) flies past in the tunnel of streaks round a
    blazing white-gold core, lit flat and pale as if by a soft light from
    the camera's side, with no relation to the core (the scene's obvious
    light) or the tunnel's colour; its colours are washed out, and the
    small islands near the core read as cut-outs.
    - *How it was measured.* Take 4 frame by frame (2 fps contact sheet
      over 225 to 260 s, full frames at 245.5, 248.5, 253 s). Then the
      same vortex in the game (the Mac, M4 Max, `fast` build at
      `af445d42`, a 1600 x 900 point window, `PBD_INTRO_FROM=225`,
      `PBD_SHOTS_NO_UI=1`; the vortex plays from 238.3 s, an era every
      2.67 s) with a measurement instrument, `intro_trace::trace_vortex`:
      with `PBD_INTRO_TRACE=1` an `INTRO_VORTEX` line every 0.2 s of every
      light that can reach a flyer (the key light's lux and direction in
      the tunnel's frame, Bevy's ambient, each warp lamp's lux at each
      flyer and whether it faces the eye) and the exposure; and
      `PBD_VORTEX_OFF=sun|ambient|eye|core|fill`, which takes one term
      away so a still is shot one term off. Stills at matched times, one
      per era with its flyer close (240.4, 243.0, 245.4, 247.9, 250.4,
      252.9 s) and one with it mid-tunnel (240.0 to 252.5 s), with every
      term and with each term off; the faces' linear luminance (Y) and
      saturation read off 40 px patches.
    - *What lights an island today* (design 33's "Light"): its meshes are
      plain `StandardMaterial`s, so Bevy's own lights reach them, and the
      field does not:
      1. **The terrain's key light, 15,000 lux, unshadowed, from under the
         camp.** The vortex hangs 30 km over the camp (`shots::VORTEX`) at
         02:05, so the sun is under the horizon: in the tunnel's frame it
         shines from (-0.79, -0.58, 0.21), from below and to the left,
         slightly toward the eye. Every dirt side, every island's pale
         underside and the windmill's sails face it. Sun off, the cart
         island's camera-side dirt goes from Y 0.559 (sRGB 250, 183, 130,
         saturation 0.48) to Y 0.047 (82, 53, 26, saturation 0.68): 92% of
         that face's light is a sun under the planet. The sails, 0.744 to
         0.322.
      2. **The eye lamp, a 6,000,000 lm point light 4 m in front of the
         eye.** It faces the eye from every flyer (0.89 to 1.0 of its
         direction toward the camera), at 300 to 19,000 lux by distance:
         the flat light from the camera's side the owner saw. Eye lamp
         off, the cart island's grass top falls from Y 0.850 (207, 251,
         167, saturation 0.33) to Y 0.053 (53, 70, 8, saturation 0.89):
         94% of the top's light. The car's wheels, grey rims in the eye
         lamp, are dark iron without it.
      3. **The core lamp, 40,000,000 lm at z -38**, the one light where
         the eye sees the light: it reaches 1,000 to 170,000 lux, but
         every flyer between the core and the eye is lit by it only on the
         faces turned away from the eye (-0.87 to -0.99 of its direction
         toward the camera). On the faces seen it adds nothing.
      4. **Bevy's ambient** (119.8, the sky's blue) and the **emissive
         fill** (the texture at 0.3, the islands' atlas at 0.12, not
         scaled by the exposure): flat, on every face alike; under 5% of
         a face's light where measured (fill off moves the patches within
         run-to-run noise).
      5. **The held tools** (era 0) are vertex-coloured and unlit: no light
         reaches them at all, so they read as flat cut-outs against the
         core.
      So what the owner sees is two lights the scene does not show (a sun
      under the planet, a lamp in the eye), each strong enough to push the
      faces it reaches to the tonemapper's shoulder (the wash: saturation
      0.33 where the texture's own is 0.89), and the one light the scene
      does show lighting only the backs. The tunnel's colour reaches
      nothing.
    - *The plan* (as CLAUDE.md's "Everything in the world is lit as the
      terrain is"): the islands, their props and every era's machines are
      lit through the world's own path, `field_light::LitByField` with
      `LitLikeTerrain`, so `field_lit.wgsl`'s terrain terms light them,
      and the vortex gives that path its own light:
      1. **Sealed from the world**, as the cabin is (design 30): while the
         vortex plays, `SealedView` is set, so the field gives no sky, no
         terrain sun, no lamp and no moon, and Bevy's ambient is none. The
         world's light is outside the tunnel.
      2. **The warp's two Bevy point lights go**, and the emissive fill
         with them (the terrain path draws no emissive unless asked);
         a model keeps its texture's own colours.
      3. **The core is the key light**: warm (the era's core colour, as
         the tunnel draws it), coming from the core at the tunnel's far
         end, falling off with the flyer's distance from it, so a flyer
         is brightest as it leaves the core and dims as it flies past the
         eye.
      4. **The streaks are the fill**: the tunnel's cool colour (the
         era's edge colour, deep blue to violet) from the tube's wall
         outside the flyer, so the faces turned out to the streaks take a
         cool fill and rim. Nothing lights from the eye: the camera's side
         is the darker one.
      5. **Both are room lights** (`field_lit.wgsl`'s `room_lights`, the
         term a town's hearths and lamp posts light it with: within its
         reach, its facing with the 0.3 share a face turned away still
         takes), given to each flyer's meshes as rows: a key light set
         6 m from the flyer toward the core and a fill 6 m out toward the
         wall, moved with it each frame, each in the planet's frame worked
         out in f64 from the camp (`Camp::at`) before the cast. Its key's
         strength is the carried lamps' falloff, `1 / (1 + (d / L)^2)` of
         its distance d to the core, scaled so a flyer mid-tunnel takes
         about the light a lamp-lit wall does. A field-light component,
         `field_light::LightRows`, carries rows given directly (a
         building's `RoomLights` are made from its fires and candles,
         whose colours are fixed); `take_the_field` and
         `repack_room_lights` read either.
      6. **The held tools** become lit vertex-coloured materials, so they
         take the same light as the rest.
      7. The trace (`trace_vortex`) stays as the instrument and reports the
         seal and each flyer's key and fill.
    - *Check* (stills, no video): before and after at the same times for
      every era, the flyer close and mid-tunnel, on one contact sheet in
      `docs/screenshots/intro-engine/`; the same patches (the cart
      island's top and camera-side dirt, the sails): the wash gone (the
      texture's saturation back), the faces toward the core warm and
      lighter than the camera's side, the outward faces cool.
    - *For the owner's eye*: how dark the camera's side reads with the key
      behind the islands (the room light's 0.3 share and the fill keep it
      legible, but it is a backlit look by design), and the strength of
      the key's fall-off along the tunnel.
    - **Built and checked** (the Mac, M4 Max, `fast` builds, 1600 x 900
      points, `PBD_INTRO_FROM=225`, `PBD_SHOTS_NO_UI=1`, the same twelve
      times; "before" is `af445d42` with the instrument). As planned, with
      these values and findings:
      - *The values* (`intro_vortex.rs`): each warp light 6 m from the
        flyer, reaching 12 m; the key `2.0 / (1 + (d / 25)^2)` normalised
        to 2.0 at 35 m from the core (about 2.5 times that leaving the
        core, half of it past the eye); the fill 0.8, set out from the
        axis and half as far toward the eye, so the camera's side is the
        cool one. A first pass at 1.3 and 0.35 left a near car at Y
        0.011, legible only as a silhouette; raised once.
      - *The trace after*: `sealed=true`, Bevy's ambient 0, and each
        flyer's two rows 6.0 m from it in the planet's frame (the f64 camp
        frame and the render frame agree), the key facing away from the
        eye (-0.88 to -0.98), the fill partly toward it.
      - *The patches, before / after*: the cart island's grass top Y 0.850
        saturation 0.33 / Y 0.057 saturation 0.67 (its texture's own green,
        the eye lamp's wash gone; with the eye lamp alone off it was 0.053,
        0.89); its camera-side dirt 0.559, 0.48 / 0.025, 0.69, darker than
        the top, as a face turned from both lights; the windmill's sail,
        facing the eye, 0.719 cream / 0.148 in the streaks' blue (sRGB
        67, 99, 131); the near car's body 0.685 pale mint / 0.019 its own
        deep green. Mid-tunnel the islands nearest the core are the
        brightest, warm on the faces toward it.
      - *The held tools* (era 0) now take the fill and the key: the sword
        that passed the eye white is violet on its camera side.
      - *Stills*: `docs/screenshots/intro-engine/vortex-light-before-after.jpg`
        (every era, its flyer close and mid-tunnel, before and after) and
        `vortex-light-terms.jpg` (the before's one-term-off breakdown: every
        term, the terrain's sun off, the eye lamp off, and the after).
      - The frame cost was not measured (no `perf_suite` sitting): the
        flyers trade Bevy's two point lights for two room-light rows a
        mesh in the field pass, at most some 60 meshes for 17 s.

56. **Metropoline's haze over the sea and from orbit, and a liner through
    the saucer (owner, 2026-12-04, on take 4: at about 157 s "I dont really
    see haze over water?"; at 2:38, about 158 s, "clipping through space
    ship", and "haze not visible from orbit, looks like it pops in close
    to the ground").** Written up with the change (the owner's notes came
    in as design 52 landed; recommendation taken, ask only with
    screenshots).
    - *Seen and measured* (the Mac, the `fast` build of design 52 rebased
      on design 53, `PBD_INTRO_FROM=143`, a still every 0.5 s from 145 to
      165 s, each run twice, with the world's fog and with it hidden,
      `PBD_HEIGHT_FOG=0`; the fog's part is the median difference of the
      two over the planet's pixels, split into sea and city by the
      fog-off frame):
      - From orbit to 157 s the fog adds nothing: 0.7 to 6 of 255 over the
        sea and the city alike (152 to 157 s, outside the moments chunks
        land, which are run-to-run noise of 10 to 20). From 158.5 s it adds
        20 to 25: the step the owner saw.
      - *Why*: Metropoline's air at night is its own fog (`world_looks`'
        `fog`, the height fog of the clouds composite); everything else that
        hazes the ground or the sea (`finish`'s distance haze,
        `distance_fog` over the water) goes with the daylight. The world fog
        was drawn only while the eye was under the cloud base (300 m over
        the sea) and only out to the rain's range, so from orbit and on the
        descent there was none, then all of it at 300 m. Over the sea
        nothing else stood in for it: the city's lit points sit on the land
        only, so the land read as a glow and the sea as a clear dark
        surface. The far sphere before the hand-over had no fog at all.
      - *The liner*: the cutscene's avenue carries its own lanes at 40,
        150 and 180 m over the ground, and the saucer comes down through
        them; the grid's lanes cross it too, and the ships' places are a
        function of the clock alone. Traced every frame
        (`PBD_TRAFFIC_CLEAR=1`: the least room between a ship's hull, its
        centre less half its length, and the saucer's hull or the camera),
        314 of 1,380 frames of the visit had a ship within 30 m, at least
        1.2 m: through.
    - *The change*:
      - **The world's fog drawn at every height** (`water.wgsl`'s
        `world_fog`; `planet_water`'s lane no longer needs the eye under
        the cloud base): a ray is integrated through the exponential layer
        (to 12 fall-offs over the ground) from where it enters to where it
        stops (the scene, the sea, or out of the layer), in two pieces
        either side of its closest approach to the centre. So it reads from
        orbit and thickens as the eye comes down, with nothing switching.
      - **Lit by the city at night**: the fog's colour is its star-lit
        colour by day and, by night, the city's glow (`city_air`, at 0.35),
        by where each ray ends, so over the sea and the land alike.
      - **4005's fog falls off over 100 m**, not 300 (`world_looks.ron`,
        4005 only): drawn from above, the 300 m layer was an optical depth
        of 1.5 straight down and hid the city from orbit (stills taken);
        at 100 m it is 0.5, the districts read through it, and at the
        saucer's 78 m the fog is about half as dense as before.
      - **The far sphere wears the same fog** (`far_body.wgsl`, the
        material's `fog` and `fog_colour` from the world's look): the
        layer's depth over the view's slant, the same colours, so the
        hand-over keeps it (`the_far_sphere_wears_the_live_fog` holds the
        two shaders' numbers together).
      - **The traffic makes way** (`traffic::make_way`, `KeepClear`, the
        intro's `keep_clear` publishing the saucer each frame): a ship near
        the saucer or the camera is moved aside, square to its heading, so
        it passes at least 30 m (`CLEAR_M`) from either hull. It eases out
        over twice that radius and back, keeps the side it was on, and goes
        up if dead on the line: never a jump.
    - *Tests*: `no_ship_passes_through_the_saucer_or_the_camera` (a descent
      like the cutscene's, 2 km to 78 m and along the avenue, through the
      avenue's lanes and a crossing one, frame by frame: as laid ships pass
      through, made way none comes within 30 m), `making_way_never_jumps`,
      `the_far_sphere_wears_the_live_fog`.
    - *Measured after* (the same runs):
      - The fog's part over the sea, 152 to 158.5 s: 23 to 39 of 255 in
        every frame (before 1 to 16); over the city 3 to 29 (the city's
        lights are near the fog's colour, so its part there is smaller);
        from 158.5 s 21 to 28 as before (the street's fog is the same
        kind). No step at the hand-over (151.5 s on the far sphere 11,
        152 s live 17 to 23) or at 300 m.
      - The traffic: the least room any frame, 40.9 m (as laid in the same
        frames, 1.2 m); no frame under 30 m.
    - *Stills*: `docs/screenshots/intro-engine/metropoline-haze-and-traffic.jpg`:
      before and after at 153, 157, 158, 158.5 (the liner through the
      saucer, before) and 160 s; the sea at 157 s; the far sphere fogged
      at 151.5 s; and the fog's part per frame.
    - *Left for the owner's eye*: near the limb at 157 s the slant through
      the layer is long and the coast's sea is under the haze, not seen
      through it (the fall-off and the city's share are the two knobs);
      ships near the saucer swerve aside rather than being planned clear
      of it from the start.

57. **The cabin's console: a solid station, not a strip (owner,
    2026-12-04, on the aboard shot at 0:19 to 0:33 and the question at
    3:40 to 3:55: "this console needs work. its missing sides lol", "I
    cant upload this to social media until it is fixed", "maybe add some
    more scifi tech details, fleet-command had some good pointers on
    that").** Written before the code.
    - *Seen* (the Mac, the `fast` build of `claude/phase-2-1` at `9fa1da9a`,
      `PBD_INTRO_FROM=19` with stills at 20, 23, 27 and 31 s, and
      `PBD_INTRO_FROM=219` with stills at 221 to 233 s, `PBD_SHOTS_NO_UI=1`,
      2880 by 1800), and read off `tools/art/cabin_model.py`:
      - **The ends are open.** `cabin_console` is one closed profile
        (`DESK`, 0.8 m deep, 1.05 m high) turned through 126 degrees and
        never capped, so where the arc stops it is a hollow tube: at the
        left of the aboard frame its end shows as a dark open mouth, and
        everywhere it reads as one thin shell. Its material is two-sided
        with culling off, so nothing is culled, but there is nothing at
        the ends to cull.
      - **No top to see.** The deck slopes *away* from the room (1.05 m at
        its front, 0.9 m at the back), and from the player's eye (1.5 m,
        5 m off) it is a grazing sliver; over it lies `cabin_glyphs`, a
        separate film 15 mm above the deck, mostly black, so the top edge
        reads as a black line with green dots (the glyphs' mint): the
        owner's "gap with a green sliver".
      - **It is the wall again.** Its front takes `alien_panel` (ribs every
        8 texels, six repeats round the arc), the wall's own pattern, under
        the same warm tint: a cardboard band with no thickness, no lip, no
        screens and nothing to operate.
      - **The rest of the cabin**, checked the same way: the wall, dome,
        floor and well are surfaces of revolution seen from inside, closed
        where they meet (the wall's top at r 6, 3.4 m is the dome's
        spring; the floor meets the wall and the well's lip), so nothing
        else is open. The halo and the dish are closed lathes. The glyph
        film is the console's and goes with it.
    - *The change* (Fleet Command's instrument-panel method, from the
      `blender-ui-panels` and `panel-textures` skills: modelled slabs with
      rolled edges, recessed wells, raised frames, proud fittings, lit
      screens and buttons, every fit measured, never eyeballed; built as
      a 3D model, not a UI panel):
      - **One solid console**, baked by a new `tools/art/cabin_console.py`
        into `cabin.glb` (`cabin_model.py` calls it; the game only places
        it). A bridge station's profile turned through the same arc: a
        recessed toe with a lit kick strip, a fascia leaning in, a rolled
        lip, a deck sloping *up* toward the operator, a riser of screens
        tilted back, a rolled hood over them (1.48 m), the plain back and
        the base. Nine bays; the middle one behind the aliens.
      - **The relief is the surface**: each screen a well sunk 35 mm into
        the riser behind a raised bezel; the deck a sunk key tray and two
        proud knobs (bays A), or a sunk gauge and a slider slot (bays B);
        the fascia a sunk vent; a V seam between bays. Every one is a
        displacement of the turned surface along its normal on a grid
        whose lines fall on the feature's edges, with 45-degree chamfered
        walls one texel wide, so a well, its chamfer and the panel round it
        are one mesh (CLAUDE.md, "No obvious primitives").
      - **The ends are closed**: the profile chamfers 25 mm in a little past
        the arc's end and is capped (ear-clipped), so it is a solid with
        two finished ends seen from any side.
      - **Normals** smooth across the turn and the rolled lips, hard only at
        real creases (35 degrees: a chamfer's foot, the deck into the
        riser), computed from the faces, not set by hand.
      - **Its own pixel textures**, drawn from the same feature table so
        each painted detail sits on its shape: `cabin_console` (64 by 168,
        two bays, about 36 texels a metre, as near the wall's and floor's
        texel as screens can be legible) in the saucer's palette (the alien
        panel's grey-green, its dark frame and trim), with keys, the gauge's
        ring and needle, the vent's slats, studs, plate glyphs and seams;
        `cabin_console_glow`, its emissive map: a mint trace and amber
        bars, a radar sweep, rows of glyphs on a faint backlight, the lit
        keys, an indicator row, the lip's line and the kick strip. Both
        with manifest rows written by the script (`--check` holds them).
      - **Lit as the rest of the cabin is**: the cabin is sealed (design
        30), so the console is drawn like its walls, by the cabin's own
        lamps, under `CABIN_TINT`; its glow map shows in its own colours
        (not the lamps' orange). **The screens' glow lights the aliens a
        little**: one cool screen light at the console, both a cabin point
        light (for the walls and floor) and a carried light in the field
        (for Zib and Quo, who are field-lit), in the aboard shot and the
        question, faint beside the warm lamps.
      - `cabin_glyphs` is gone (its film was the sliver).
    - *Tests*: `the_cabin_is_baked_whole` (now six hull parts) and a new
      `the_console_is_a_closed_solid`: every edge of the console's mesh is
      shared by two triangles (welded by position), so it has no open
      side; it sits at -z inside the wall, its top under the eye.
    - *Proof*: before and after stills from the cutscene's own camera at
      the aboard shot and the question, and a close orbit of the console
      (a measurement instrument, `PBD_CABIN_ORBIT`: the aboard shot's
      camera moved round the console; nothing else drawn changes), on one
      contact sheet in `docs/screenshots/intro-engine/`.
    - *Built* (the Mac, the `fast` build, 2880 by 1800, the same runs as
      *Seen*; `docs/screenshots/intro-engine/cabin-console-before-after.jpg`:
      before and after at 20 and 27 s aboard and 230 s in the question,
      and six orbit views, the front, both sides, both closed ends and
      behind one end). The console is 11,628 vertices and 15,758
      triangles; `the_console_is_a_closed_solid` finds no open edge in
      23,637. Found on the way: the old warm lamp "over the console" at
      (0, 1.4, -3.6) sat 0.3 m in front of the new riser and burnt the
      middle bay white; it and its carried twin move to (0, 2.4, -2.3),
      over the aliens toward the console. The screen light is at
      (0, 1.45, -2.6), a step into the room for the same reason. The
      console's glow is drawn at 1.3.
    - *Left for the owner's eye*: the console's back, which faces the wall
      and no lamp, is near black in the orbit from behind (no shot of the
      cutscene sees it); the end caps are plain plating; the screens' light
      on Zib and Quo is faint by design.

58. **The tree line: forests that thin into the open (owner, 2026-12-04,
    on take 5, Sequoia from a few km up at 1:20 to 1:24: "can we blend
    the tree line better for planets?").** The rust canopy ends on hard,
    ragged hex-cell edges against the tan beach and the teal shallows:
    a cell is fully dense or it has none, and the edge reads as a
    stair-stepped blob outline. Written before the code.
    - *Seen* (the Mac, M4 Max, the `fast` build of `claude/phase-2-1` at
      `cfc146ad`, 1600 by 900 points, `PBD_INTRO_FROM=68 PBD_SHOTS_NO_UI=1
      PBD_INTRO_SHOTS` at 70 to 80 s): the owner's frame is the cutscene's
      75 s. At 74 s the far sphere and the terrain tier past the trees'
      reach show the ground only (tan and olive); at 75 s the fine tiers'
      trees (near models and the far billboards) cover the land in rust
      crowns, and every forest's rim follows the coast's hex cells.
    - *Measured* (`crates/pbd-core/examples/forest_edges.rs`, a measurement
      instrument: 1,500 transects of 80 cells at the finest cell's width
      over each world, the tree table's density per cell, every step of 20
      or more in 256 across one cell, and which biomes and tops it falls
      between):
      - **Sequoia (1003, 2.12 m cells; density per 256: beach 6, fields
        34, jungle 60, swamp 34)**: land 43 % fields, 34 % jungle, 9 %
        beach, 9 % swamp. Of the steps, 27 % are beach sand to fields
        grass (6 to 34), 14 % swamp to jungle, 8 % fields to jungle, 4 %
        beach to jungle (6 to 60); a third are a swamp's own mud and pools
        against its moss. With the giant crowns (9 m across, about 16
        cells) fields and jungle are both a closed canopy, so the edge the
        eye sees is the **coast**: the beach's top, sea level + 2 m, a 1 m
        contour on hex cells.
      - **Solaria (3004, 2.83 m; beach 20, fields 110, jungle 170, swamp
        80)**: 87 % of its land at 40 in 256 or more; steps swamp to
        jungle (13 %, a jump of 90), beach to fields (6 %, 91), fields to
        jungle (5 %, 60).
      - **The home planet (Tenebris 17; beach 15, fields 82, jungle 141,
        swamp 67)**: beach to fields 14 % (68), swamp to jungle 12 % (74),
        fields to jungle 6 % (59), desert to fields 5 %.
      - Necromoria and Metropoline have no trees (density nought), so they
        have no tree line.
      - How wide a band is in cells: inland of a beach the ground rises a
        median 2, 4, 6, 7 m at 1, 2, 3, 4 cells (Sequoia; Solaria and
        Tenebris alike), the flattest quarter 1 to 3 m; across a fields and
        jungle edge the moisture moves 0.0013 to 0.0018 a cell (median), so
        0.006 of moisture is about four cells.
    - *What makes it a hard edge* (each in the code):
      1. **Density is a per-biome constant** (`TreeTable::density`, the
         foliage pass's `plant_means[biome].w`): a cell rolls its tree
         against its own biome's number, so the density steps where the
         biome does, in one cell.
      2. **The biome boundary is a threshold** of a smooth field: the beach
         is `surface < sea + beach_band_m` on the floored 1 m height, the
         jungle `moisture > wet_above`, the coastal swamp a height under
         `coast_m` of its wetness (`planet_gen::biome_at`). The line is a
         contour, and on hex cells a contour is a stair.
      3. **No ecotone**: nothing thins a forest toward its rim or puts a
         tree past it; the beach's own few (6 in 256 on Sequoia) are its
         only outliers.
      4. **The ground steps with it**: the top's tile is the biome's, so
         under the canopy's rim the forest floor meets the sand in one cell
         too.
      5. **The far tiers inherit it**: a coarse record's billboards roll
         the finest cells it covers against the coarse record's word, one
         biome for up to 64 cells (17 m on Sequoia), so the far forest's rim
         is a coarser stair of the same edge. The far sphere bakes the
         ground per texel (44 m) with no trees at all.
    - *The plan: Sequoia v4 (1004) and Solaria v5 (3005).* One function in
      `pbd_core::forest_edge` decides, per cell, the tree density the cell
      stands at and the band it is in, from the world's own fields (the
      same height, moisture and swamp terms the biome is a threshold of)
      and a noise, written into the record, so the near and far tiers read
      one answer (`lods-share-one-look`):
      - **The coast band**: the cell's height over the beach's top plus a
        wander noise (two octaves, 26 m and 9 m, +-1.4 m) sets where it
        lies across a band from 2.5 m below the beach's top to 4 m over it;
        its density eases (smoothstep) from the beach's to the inland's. On
        the beach the inland is the biome the place would be just over the
        beach (`biome_at` at the beach's top). The forest thins over its
        first two to four cells and the beach's top cells stand outliers.
      - **The wet band**: between fields and jungle, the moisture over
        `wet_above` plus the wander noise (+-0.004), over +-0.006, eases the
        fields' density into the jungle's.
      - **The swamp band**: a coastal swamp's own coordinate (its height
        over the sea less `coast_m` times its wetness) over +-3 m eases the
        swamp's density into the land beside it. A river's swamp keeps its
        own.
      - **Outliers are saplings**: a tree a cell stands only because of the
        band (its roll is over its own biome's density) is drawn at 0.6 of
        its size, near and far (the size is decided from the record's word
        and the tree's roll, in `tree_frame` and `tree_kit::pick_word_in`),
        so past the rim young trees stand. Species stay the cell's own mix:
        on Sequoia's beach that is the spire, the young redwood.
      - **The ground across the band**: a cell in the band takes up to half
        of the other side's ground colour, by how far into the band it is
        (none at the band's ends, the most at the line): its own texels,
        its colour moved toward the other biome's ground tile mean, in
        linear light. Under the forest's rim the floor shades toward the
        sand, and the sand by the trees toward the floor.
      - **The far sphere** bakes the same: each texel's ground colour moved
        toward the other side's by the same weight, from the same function,
        so the band reads from orbit as it does from the air.
      - **The record** carries it in bits it has free off the mountains:
        bits 17 to 20 are the tree line's thinning on a Mountains cell
        (`mountain-ground` design 12) and nought on every other cell of
        every world. On a cell whose biome is not Mountains they become the
        band's density level (nought: the table's density; 1 to 15: one of
        fifteen densities, 0 to 175 in 256, finer at the low end), and bits
        21 to 23 (krummholz, scree and flat, read only on a Mountains cell)
        the band's other biome. The krummholz test reads the biome first. A
        world without the band writes nought there, as today.
      - **Saves**: no save names a world that is not Tenebris; still, the
        changed worlds are new ids beside the old (CLAUDE.md, "Saved games
        survive every change"). 1003 and 3004 are carried unchanged: their
        words have nought in the band's bits. 1004 is 1003's ground and 3005
        is 3004's, cell for cell (their top digests are the old ones'),
        each with `forest_edge: Some(..)`, and a digest of the band's levels
        over the sphere pins each. `intro_worlds.ron`, `world_looks.ron`,
        `solaria_towns.ron` and `aubade.ron` (Sequoia) name the new ids.
      - **The home planet** does not change now. Its edges are measured
        above and the same band suits it; it would come as generator
        version 18 for new worlds only (17 carried and pinned), with its
        climate files and the version's tests, once the owner has seen the
        band on the two cutscene worlds (recommendation taken, ask only
        with screenshots).
      - *Not in this*: the far sphere and the terrain tier past the trees'
        reach show no canopy at all, so the forest's rust appears only when
        the fine tiers' trees come in (74 to 75 s). A canopy colour on the
        far sphere and the far ground by the band's cover would make them
        meet; it changes how every forested world looks from orbit, so it
        is put to the owner with stills, not built here.
    - *Check*: unit tests of the band (the density eases across each band;
      interior cells keep the table's; the level encoding round-trips; the
      krummholz is never read off a band's bits; a sapling only past the
      edge); the shaders' copies held to the Rust by tests; the old ids'
      words unchanged; digests. Stills at the owner's 75 s and through the
      Sequoia descent (70 to 80 s), Solaria from high up and low (200 to
      212 s), before and after, on one contact sheet in
      `docs/screenshots/intro-engine/`; the frame cost of the Sequoia pass
      (`--frame-log`, old and new in one sitting).
    - *Built* (tuned on the stills; the plan's numbers moved, these are
      what shipped, `pbd_core::forest_edge`):
      - **Eased in cover, not density.** The first build eased the density
        and on Sequoia nothing changed to the eye: under crowns about ten
        cells across a forest is closed down to some 15 trees in 256, so a
        density halfway between the beach's 6 and the jungle's 60 is still
        a closed canopy and the band only thinned in its last cell. The
        band now eases the canopy's cover (`1 - exp(-density / 256 *
        crown_cells)`, `crown_cells` 10 on Sequoia, 3 on Solaria) and turns
        it back into a density, so the forest opens across the band.
      - **Wider, so it reads from the air.** From 1 to 2 km a finest cell
        is about a pixel, and a band of three cells was not there to see:
        the coast band runs from 3 m under the beach's top to 7 m over it
        (wander +-2.5 m), the wet band +-0.010 of moisture (wander 0.006),
        the swamp band +-4 m (wander 2.5 m), and the wander's octaves are
        60 m and 18 m, so the line moves across the far tiers' coarse
        cells (17 m on Sequoia) and not only within one.
      - Measured over 1,200 transects (`the_forest_thins_into_the_beach_over_cells`):
        the mean density step across the beach's edge in one cell falls
        from 30 to 10 in 256 on Sequoia and from 77 to 31 on Solaria; the
        beach's canopy cover rises 16 % and 13 % (its outliers). 2 to 35 %
        of the land is in a band (`the_interior_keeps_the_table`).
      - Saplings past the edge at 0.6 of their size; the ground across the
        band up to half the other side's colour; the far sphere the same.
      - 1003 and 3004 write nought in the band's bits on every sample
        (`a_world_without_the_band_writes_none`); 1004 and 3005 are their
        ground cell for cell; their bands are pinned
        (`the_bands_are_pinned`).
    - *Seen after* (`docs/screenshots/intro-engine/forest-edge-before-after.jpg`,
      the same runs as *Seen*: Sequoia 75 s whole and cropped on the
      coast by the saucer, 76 and 78 s; Solaria 200 and 208 s): at 75 and
      76 s the forests' rims break up into young trees and open ground
      over several cells and the line wanders; at 78 s, near the ground,
      the rim's trees thin and shrink toward the beach and the floor under
      them shades toward the sand. Solaria changes little to the eye: its
      forests run into farms (cleared, not a band) and its coast is short.
    - *Left as it was*: the far terrain tier's coarse cells still carry
      one word for up to 64 finest cells, so a coarse beach cell in the
      forest is still a tan hexagon (now a partly filled one where it is
      in a band); the far sphere and the far ground show no canopy (the
      plan's *Not in this*).
    - *Frame cost* (the Mac M4 Max, `fast`, 1600 by 900 points, the
      Sequoia descent from 66 s, the last 700 frames to 82 s, old and new
      interleaved twice; other sessions' builds and tests ran on the
      machine, so a check, not a benchmark): median wall 17.7 / 16.9 ms
      before against 16.9 / 17.0 after, p95 26.5 / 24.5 against 24.4 /
      24.4. Nothing measurable: the band is decided once per record on
      the CPU, the trees' rule reads a table, and the ground's two tile
      means are taken only on a band's cells. No GPU pass times (the
      frame log has none on this Mac).

    - **The far canopy: no trees to trees, seamless (owner, 2026-12-04,
      on the stills above: "Just make sure the transition from no trees to
      trees is seamless").** This was the plan's *Not in this*; the owner's
      word approves the change to how forests look from orbit.
      - *Seen* (the same runs, the cutscene's clock every 0.25 s from 70 to
        78 s; `PBD_CANOPY_OFF=1` is the build without it, a measurement
        switch): above the trees' cutoff altitude (`foliage_draw_cutoff_altitude`,
        the fine band's reach plus 600 m) no tree is drawn at all, and the
        far sphere's map and every terrain cell past the trees' reach wear
        their ground. So on Sequoia the forests are tan and olive ground
        until 74.5 s, and at 74.8 s every tree within the reach appears in
        one frame: the share of the land the forest-colour classifier finds
        goes 0.24 to 0.59 between two stills (0.23 to 0.37 from 73.8 to 74.5
        s, while the forests are bare ground).
      - *The canopy*, decided from the trees' own data:
        - `tree_bake::crown_fill`: each baked tree's share of its top view
          and its side views that is drawn; with the model's width and
          height, the ground a tree covers from above and from the side
          (kit words 13 and 14 of each variant).
        - `tree_kit::canopy`: per biome, its species' crowns' colour as the
          far billboards draw them (each variant's baked crown mean, met to
          the near leaves' brightness as the shader meets it), layered
          tallest first at the table's density, so what is seen from above
          is the tall trees' crowns over the short ones' (Sequoia's giant
          redwoods over its glowcaps: rust, not the glowcaps' pink); and
          the cells a tree covers from above and from the side.
        - `tree_kit::canopy_cover`: of the ground, `1 - exp(-n (top + side
          tan(view)))` for `n` trees a square metre standing at random, the
          record's density (its band's level, as the trees roll).
        - The crowns are shaded as the billboards are (`CANOPY_SHADE` 0.3:
          their relief's dark side and each other's shadows, which a flat
          ground's light has not) and the gaps between them lie in their
          shade as often as they cover (`CANOPY_GAP_SHADE` 0.7). Both are
          measured on the approach's stills (below), held between Rust and
          the shader by a test.
      - *Where it is drawn*: `planet_surface.wgsl`'s `canopy_ground`, on
        every cap whose cell stands trees by the world's rule (its tops,
        its density, not cleared or flooded), over the part of it the trees
        are not drawing: past their reach, above the cutoff, on a level
        that stands none, and the part of their timed fade not yet in
        (`1 - show_amount(far_show(..))`, the trees' own dither gate). The
        far sphere's map (`body_albedo::canopy`) the same, from above. The
        trees then take over from it where they are drawn.
      - *The trees' reach dissolves by time* (`planet::TreeReach`,
        `reach_gate`): crossing the cutoff the trees come in, or go out,
        over the trees' fade time (0.5 s), through the dither every ring
        already uses, instead of in one frame; the canopy under them is the
        complement of the same gate. A fade is a moment in time, never a
        place (CLAUDE.md, priority 1).
      - *Measured after* (the same 0.25 s stills, the forest classifier's
        share of the land and the forests' mean luminance, sRGB):
        - **Sequoia**: the share stays 0.66 to 0.71 from 73.5 to 75.2 s
          (0.23 to 0.41 before; no frame shows the forests as bare ground),
          and across the trees' arrival at 74.5 to 74.8 s the forests' mean
          luminance moves 62.4 to 60.3 (3 %).
        - **Solaria**: over its descent (203 to 206 s) the land's green mean
          luminance runs 111.5, 103.5, 102.8, 99.5, 82.1, 80.7 against
          124.1, 113.9, 104.1, 98.1, 81.9, 80.0 before; its trees come in
          over 204.0 to 204.8 s with no step beyond the descent's own.
        - Earlier, at 73.2 to 73.5 s, the whole picture darkens by about a
          fifth, sea and sand as well as the forests (the sea's green 98 to
          81, the sand's red 213 to 132 with the canopy; 102 to 88 and 201
          to 144 without): the
          far sphere's light against the terrain tiers' at their hand-over.
          It is not the trees' and is not changed here; the forests now go
          through it as the rest of the land does.
      - *The home planet*: its generator is not changed. The canopy is
        drawn, not generated, so it is on every world, the home planet
        too: from orbit its forests take their crowns' green over their
        ground's (measured at 46, 50 and 55 s of the cutscene, before and
        after: the forests a shade deeper and more even, the deserts,
        fields and sea as they were). Its trees come in by the timed fade
        too.
      - *Frame cost* (the Mac, `fast`, the Sequoia descent from 66 to 82 s,
        the last 700 frames, `PBD_CANOPY_OFF=1` and on interleaved twice,
        one build; a busy machine, a check): median wall 17.4 / 17.2 ms
        without against 17.4 / 17.3 with, p95 25.2 / 24.0 against 24.8 /
        24.7. Nothing measurable: one exponential and a few lookups on a
        forested cap's fragments.
      - *Stills*: `docs/screenshots/intro-engine/forest-canopy-arrival-before-after.jpg`:
        Sequoia 73.0 to 75.8 s and Solaria 203.0 to 205.8 s, every 0.25 s,
        before and after.
      - *Left*: the canopy is the crowns' mean, so from orbit a forest is
        an even colour where the drawn trees are a texture; the far
        billboards' season (bare deciduous crowns in winter) is not in it
        yet (the cutscene's worlds are evergreen); the 73.5 s hand-over
        step above.

    - **The whole planet darkening on the way down (coordinator, on the
      far-canopy numbers: the planet darkens by about a fifth at 73.2 to
      73.5 s; "lods-share-one-look").** Measured term by term before the
      fix; three causes, none of them the far sphere's own hand-over:
      - *Found*: the far sphere gives way to the terrain at **66.6 to 67.6 s**
        on Sequoia (`INTRO_FAR_FADE`; Necromoria 116.8 to 117.8, Metropoline
        151.6 to 152.6, Solaria 185.9 to 186.9; the departures 105.7, 140.3,
        174.6, 219.8 s), so at 73.5 s there is no sphere left. At 73.3 to
        73.5 s the log has `Weather here: cover 0.31` then `cover 1.00`: the
        camera, 3.2 km up, crossed a cloud cell's edge in the weather field
        and the **cover under the camera** (`Weather::cover`), which the
        sea's sun (`planet_water`: `1 - cover x 0.85`), the sky's dome and
        its scatter (`dome_air`) and the terrain's haze read for the whole
        frame, jumped from a third to a full deck. The sea's green 98 to 81,
        the sand's red 213 to 132, the clouds and the limb greyed.
      - *Fix 1, the cover over the eye*: the cover the whole frame is lit
        under is the cover **over** the camera: all of it under the clouds'
        base, none over their tops (300 m and 750 m), eased through the
        layer (`weather::above_deck_share`). Over the deck the planet is lit
        as the far sphere is, with no deck over it; under the clouds nothing
        changes. Measured after (0.1 s stills, 73.0 to 74.0 s): the sand's
        luminance 187 to 195, rising with the view, no drop; the sea 89, 88,
        89, 88, 85, 82, 86, 90 (a dip of 4 % a still).
      - *Then a second step at 74.6 s* (once the first was gone): frame
        109 to 77, the sea 105 to 86. The atmosphere's veil over the ground
        (`sky_atmosphere.wgsl`, the column drawn on the shell's front face
        from outside, `high-haze`) comes in over the first **200 m** over the
        shell's top (the owner's "transition to it over 200 m", set for a
        climb), and from inside it is not drawn at all. The saucer falls
        through the shell's top at 400 to 800 m/s, so the 200 m went by
        between two frames and the veil went off in one.
      - *Fix 2, the veil by time*: the climb the hand-over takes is at least
        what the eye covers in a second (`sky::HandoverBand`, `HANDOVER_S`
        1 s, held while falling and let down over 3 s at rest, a world's
        swap not counted as a rate; `sky.city.w` to the shader's
        `handover_m()`): the owner's 200 m at a walker's or a flier's pace,
        a second of the saucer's fall. Measured (0.1 s stills, 74.3 to 74.8
        s): the frame 99, 105, 109, 77, 77, 83 with fix 1 alone; 61, 63, 65,
        68, 76, 83 with both, the veil thinning over the second before the
        shell instead of in the frame at it.
      - *Fix 3, the far sphere lit as the ground is*: `far_body.wgsl` lit its
        map by the star alone (`SUN_NOW`) over an ambient floor, where the
        terrain takes the sun after its air (`sun_air` at the place's sun
        height), cut by the cloud over the place (`cloud_shadow` 0.8 of the
        cloud map's cover), and the sky's light (`sh_irradiance` of the sky's
        SH, clear to the deck by the cover). The sphere now takes the same
        three: the sun's air line for line, the cloud from its own cloud
        map, and the sky's light on level ground from the planet's table at
        nine sun heights (`planet::far_sky_fill`, clear and under the deck).
        Measured at one moment with both drawn (`PBD_FAR_HOLD`, a
        measurement switch holding the fade sphere over the planet at a
        share, 0 whole, 1 gone): the land, terrain over sphere in linear
        light, 0.93 / 0.91 / 0.89 before and **1.00 / 0.99 / 0.99** after at
        73.5 s; 0.78 / 0.80 / 0.90 before and 0.90 / 0.94 / 1.04 after at
        74.4 s.
      - *The canopy's shade re-measured* (fix 1 lit the ground over the deck
        by the clear sky, where `CANOPY_SHADE` 0.3 had been set under the
        deck the wrong cover gave): 0.55, so the canopy region's luminance
        runs 50, 49, 50 into the trees' 54, 56, 58, 62 over 74.3 to 74.9 s
        (0.1 s stills), no step.
      - *The +15 % at 75.0 s near the saucer*: in the 0.25 s stills the
        camera pitches toward the horizon there (the limb's bright air fills
        more of the frame), and at 74.75 s a few sea cells by the saucer are
        drawn near black (dark hexagons in the shallows) until the fine set
        landing at 75.1 s replaces them. Neither is the trees or the canopy.
        The dark cells are left for their own look (a far tier's sea cells
        before their set lands).
      - *Per world* (`docs/screenshots/intro-engine/world-handovers-before-after.jpg`:
        every hand-over every 0.25 s, before (`PBD_HANDOVER_OLD=1`, a
        measurement switch: the three fixes off) and after, each still with
        the mean luminance of its surface, the frame without space and
        cloud): the largest frame-to-frame step in the Sequoia descent goes
        from **28 % at 73.2 to 73.5 s** to 18 % at 75.8 to 76.0 s (the sun's
        glint on the sea as the view turns, in both); Metropoline's and
        Solaria's departures and Necromoria's arrival keep steps of 40 to
        66 % that are their cuts (the warp's lines ending, the camera cut
        to the aboard shot), the same before and after; the home planet at
        its departure (28 to 31 s) and its morning (224 to 232 s) moves 1 %
        at most. Necromoria has no air: none of the three fixes touches it.
      - *Left*: during the fade (66.6 to 67.6 s on Sequoia, the world a
        disc a few hundred pixels across) the fade sphere's sea is under the
        atmosphere's veil and the live sea is not (the water pass draws over
        the veil), so the sea goes olive to teal across the dissolve. The
        fix is the sea and the veil drawn alike, sphere and terrain: the
        live sea taking the veil, or the fade sphere's sea left to the live
        water; both change the sea's look from orbit on every world with
        air, so it is put to the owner with stills, not built here.
      - *Saves and worlds*: nothing generated moves; the cover change is how
        the weather lights the frame over the clouds (every world, the home
        planet too: from above the deck it is lit as under no deck), the
        veil's band is the hand-over's pace, and the far sphere's lighting
        is drawn.

59. **In the game: the opening of a new world, hold Space to skip, Esc
    pauses (owner, 2026-12-04: "Integrate with the game. Hold space to
    skip, esc brings up menu. If people press a button show hold space to
    skip").** Written before the code.
    - *Today* (`desktop/intro.rs`, item 23g): the cutscene starts on the
      first sleep in a bedroll of a world (`survival_places::run_sleep`),
      which marks the world's `intro_played` as it starts; `--intro` plays
      it at once. `Screen::Cutscene` holds every input through `MenuOpen`,
      and `intro::skip` (`PreUpdate`) ends it on Escape, so a player who
      reaches for the menu loses the cutscene. Nothing tells a player it
      can be skipped.
    - *When it plays* (recommendation taken, ask only with screenshots):
      it is the game's opening. A **new world** (one opened with no saved
      pose and the intro not played: `WorldSave::pose` is `None`) plays it
      the moment the loading screen lifts, the camp laid where the player
      stands as `--intro` does today, once per world. The arming system
      runs in the same `Update` chain as `intro::start`, ordered after
      `loading::warm`, so the frame the loading screen's root is despawned
      is the frame the cutscene's black hold is spawned: no frame of the
      world between them. It arms only while the player is in the world
      (`Screen::Playing`, not the title's front door, no load pending), so
      a fresh world behind the title waits for Continue. An **existing
      world** that has not played it keeps the first-sleep trigger; saves
      are unchanged (`intro_played` is the same small file). Scripted
      launches never get the opening: `--capture`, `--showcase`, `--join`,
      the flight and walk scripts (`--route`, `--tour`, `--stroll`,
      `--walk-distance`, `--coast-walk`, `--stand`), `--frame-log`,
      `--intro` (which plays it itself), `--intro-done` and
      `--cutscene-done` keep the world as they find it.
    - *Played means finished*: the world is marked played when the
      cutscene ends or is skipped, not when it starts (the sleep path
      today marks it at the start). A cutscene left part way (quit to the
      title, a load, the app closed) leaves the world un-played, so it plays
      again next time. While a new world's opening is owed, the pose is not
      written (the autosave and a load's leaving snapshot stand down, as the
      autosave already does while the cutscene drives), so the world is
      still new when it is opened again.
    - *The opening's end*: as the sleep's, at the camp's first light (the
      morning shot moves the clock; a skip moves it to first light too),
      the world as after the cutscene. It is not a sleep: no sleep is
      counted for the missions and the path picker shows when the missions
      offer it, as in any new world. The sleep path's end is unchanged
      (the night counted, the hint and the picker).
    - *Hold Space to skip*: Space held for 1.0 s skips (`INTRO_SKIPPED`,
      the same end as today's skip); a release before then starts the hold
      again from nothing. Escape no longer skips.
    - *The hint*: hidden at first. Any key (but Escape), mouse button or
      gamepad button pressed while the cutscene has the screen shows it,
      Space too; it stays 3 s after the last press and fades over 0.5 s
      (the owner: "it should disappear after 3 seconds of no key press").
      It sits in the screen's bottom-right corner, 8 units from the edges
      (the owner: "Space to skip should be on the corner"), at 12 pt,
      drawn over the dialog bar where they meet; the bar keeps its place
      (the owner: "Draw it on top of dialog, don't move dialog position").
      Over the dialog bar's right end, clear of it: a stone frame of the UI kit
      (`Set::Stone` "frame", no outline), the words "Hold Space to skip" in
      the dialog bar's VT323 at its size and colours, and under them the
      kit's stone bar with its progress fill, which grows with the hold and
      empties on release. It goes under the pause menu and comes back on
      the next press. Its words are `intro.skip_hint` in the locale file.
    - *Esc pauses*: Escape while the cutscene plays opens the game's pause
      menu over it (`Screen::back(Cutscene)` is `Pause`). While a menu is
      up the cutscene is paused: its clock stands, so the camera, the
      saucer, the worlds, the dialog's typing and the one-shot effects
      hold; the talk warble is not asked for; the world's bus is paused as
      every pause does (`sounds::screens`), and the music bus now pauses
      with it (`audio::play_music` pauses the stream and resumes it where
      it was). The pause menu's layers are raised over the cutscene's own
      (its black, its flash, its bar), and the in-play HUD stays hidden.
      Resume, Escape and Back from the pause menu return to
      `Screen::Cutscene`, not `Playing`. Settings and the worlds page step
      back to the pause menu as usual. Main menu (the title), a load from
      the worlds page, or Quit leave it: the cutscene ends as a skip does
      but **abandoned**: the roots, the render origin, the walker and the
      planet put back, the clock as it was before the cutscene moved it,
      no morning, no sleep counted, the world not marked played (a load
      waits the frame this takes). Every other input stays held under
      `Screen::Cutscene`.
    - *Tests*: an App test drives the input system: Space held for the
      hold time skips, a tap does not, a key shows the hint; Escape opens
      the pause menu, the clock stands while it is up, Resume returns to
      the cutscene at the same time; a new world arms the opening and a
      world that has played it (or has a pose) does not.
    - *Seen* (the Mac, the `fast` build, `--world <new name>`, keys sent to
      the window): `READY` and `INTRO_OPENING plays` are logged on the same
      frame, and the black hold follows the loading screen; a key shows the
      hint, Space held half a second fills half its bar, a full second
      skips to the morning (`INTRO_SKIPPED`, the clock at first light, the
      first missions); Escape opens the pause menu over the cutscene with
      the hint gone, Escape again plays on from the same shot
      (`docs/screenshots/intro-engine/opening-skip-pause.jpg`,
      `opening-after-skip.jpg`). The hint sits over the dialog bar's right
      end whether a line is up or not, so it never covers the words.

    - *Reverted: it plays after the first night's sleep, not on loading*
      (owner, 2026-12-05: "it should play AFTER first night sleep, but it
      is triggered immediately"). Playing it as a new world's opening was a
      recommendation taken, not the owner's ask, and it was wrong. No world
      owes it on opening any more (`owes_opening` is false), so every world,
      new or old, plays it on its first sleep in a bedroll as before
      (`survival_places`), once (`WorldSave::intro_played`); a new world's
      pose is saved as any other's. Hold Space to skip, the hint and Esc's
      pause stay. Test: `no_world_plays_it_on_opening`.

60. **A colourful warp between the worlds (owner, 2026-12-05, after take
    6: "If you can touch up the warp segments for the ship to something
    more colorful and pretty that would be nice").** Written before the
    code.
    - *Today, looked at frame by frame* (take 6, and the voyage's own
      speeds printed off `Voyage::ship_at` at 0.5 s steps; times are the
      cutscene's clock, the voyage's plus 33 s):
      - Two kinds of space leg. **The jumps between systems** (105.6 to
        117.5 to Necromoria, 140.3 to 152 to Metropoline, 174.7 to 186.5
        to Solaria): the speed climbs from 10^3 to 10^16.7 m/s and back,
        and the dust (`intro_worlds`, 160 white boxes 0.25 m thick, up to
        220 m long, one shared additive material) is drawn while the speed
        is past 10^4.7. **The cruises inside a system** (59 to 66 out to
        Sequoia, 102 to 105.5 out of it, 137 to 140.5, 171 to 175, 217 to
        222 out of the others): 10^3 to 10^4.1 m/s, between three and
        twelve radii off the nearest body; nothing is drawn there but the
        stars, the saucer and a distant world: the near-black stretches.
      - *Entry*: the dust's opacity is the speed's log from 4.7 to 5.9,
        crossed in about half a second, so the lines are simply there at
        full length (106.3 s: nothing; 106.8 s: 220 m lines).
      - *Cruise*: past 10^5 m/s the camera moves more than the field's
        600 m in a frame, so each frame's streaks are a fresh random set:
        the lines flicker in place frame to frame rather than stream past
        (four consecutive frames at 110 s share no line). White on black,
        one width, one brightness, no colour.
      - *Exit*: the same half second the other way.
      - The saucer in a leg is the far copy, lit by the system's star
        (design 53) and its hull lamp; nothing of the warp touches it.
    - *The plan* (`desktop/intro_warp.rs`; the dust moves there from
      `intro_worlds`). Render side only, nothing saved, nothing of the
      route or its timing changes:
      1. **One warp strength from the route, smoothed in time.** A table
         built once per voyage at 1/30 s steps: the *jump* tier (the
         speed's log from 4.6 to 7.0, so it only rises on the jumps) and a
         faint *cruise* tier (log 3.3 to 4.0, at most 0.35, and only past
         2.5 radii off the nearest body, none under 1.0, so it never shows
         in a world's air or over its ground). Both are blurred in time
         (two passes of a 0.8 s box), so entry and exit are fades of about
         1.5 s and never a step (design 10: a fade is a moment in time),
         read by linear interpolation. The strength is the larger of the
         two.
      2. **Streaks that stream, not flicker.** The field is laid in the
         travel direction's own frame and moves along it at a *shown*
         speed (40 m/s in a cruise up to 1,400 m/s at full jump), its
         phase the time integral of that speed in the same table, so it
         is a continuous function of the clock: each streak flows past the
         saucer and out of the screen. On entry the streaks grow from
         short dashes (4 m) to long lines (150 m) as the jump tier rises
         and shrink back on exit: the classic stretch into the jump.
         `dust_clear_of_eye` (design 43) still hides one through the eye.
      3. **Colour from the leg's destination.** Each world has a
         three-colour warp palette, in its own colours: Sequoia rust,
         teal and pale gold; Necromoria crimson, violet and ember;
         Metropoline amber, electric blue and warm white; Solaria green,
         mint and gold; home (Tenebris, after the last world) blue, cyan
         and white. A leg takes its next landing's palette, eased in over
         2 s after the last world's run ends (when the strength is 0
         anyway). Each streak takes one of the three by a hash, and a
         brightness by another (0.5 to 1), so the field has depth: dim
         streaks read as far. Six shared materials (three colours, two
         brightnesses), not one per streak.
      4. **Soft glow.** A streak (240 of them, 1.3 m wide) is two crossed
         quads with a painted falloff (a texture built at spawn): a bright
         core a fifth of its width, a soft glow to its edges, brightest at the
         head and fading along the tail. Drawn additive and unlit, in HDR
         past 1, so the core reads near white and the glow in the
         palette's colour, as the vortex's streaks do (design 33); no new
         post pass.
      5. **A tunnel wash.** Two shells round the camera (300 and 450 m,
         inside the field and the saucer far behind none of it, so
         additive over the stars at infinity, design 53, which stay put):
         a lat-long tube along the travel direction with a tileable
         nebula texture (fBm value noise, built at spawn, five times
         round and drawn out along the way so it reads as wisps streaming
         past) scrolling along it with the field's phase
         (`uv_transform`), each shell in one of the palette's colours,
         its vertex alpha nothing within 11 degrees of straight ahead,
         full past 58 degrees and nothing behind: a tunnel round the
         edges of the screen with the middle left clear. Faint: 0.07 at
         full jump, 0.025 in a cruise. And a glow ahead, a soft round
         halo 55 m across 500 m down the travel direction in the
         palette's pale colour, where the streaks come from (a quarter
         as bright in a cruise, where the world ahead often stands).
         *Tuned in the game:* the first cut (0.22 and 0.08, the wash full
         from 40 degrees, rounder noise, a 140 m glow) filled the whole
         screen with blotches and hid the saucer in its glow; the numbers
         here are the second.
      6. **A colour bloom on entry, a fade on exit.** While the jump tier
         rises the wash and the glow ahead brighten and whiten by
         `4 f (1 - f)` (f the jump tier): a bloom that peaks halfway in
         and is gone when the jump is at full. The flag "rising" changes
         only where f is 0 or 1 (a cruise never reaches the jump tier;
         a jump's plateau lasts seconds), so the bloom is continuous too.
         The exit is the strength's own fade, no flash.
      7. **The warp's light on the hull.** A soft point light, a child of
         the far saucer beside its hull lamp (design 34), in the palette's
         middle colour, its intensity the strength (and the bloom), so the
         hull takes the tunnel's colour through Bevy's own picture of the
         far copy (`SceneLit`, design 53), the existing path. The near
         copy is never shown in a leg (the far copy is, past 600 m over a
         world). Out of a leg the light is 0.
      - Pixel-art fit: the palettes are a few flat colours per leg, the
        wash is faint and slow, the streaks are clean lines; no rainbow.
      - Recommendation taken (ask only with screenshots): the palettes,
        the cruise tier's strength and the shown speeds are mine; the
        owner judges them on the stills and the clip.
    - *Tests*: the table's strength, bloom, phase, length and palette
      never step between frames at 60 fps over the whole voyage (each
      bounded per frame), are 0 at the camp and in the visits' low runs,
      reach full in each jump; the palette for a leg is its destination's
      and its blend runs only after a world's run; a streak's colour
      always comes from its leg's palette.
    - *Proof*: before and after stills of each leg's entry, cruise and
      exit (`docs/screenshots/intro-engine/warp-before-after.jpg`), one
      clip of a leg after (`pale-blue-dot-warp-leg-1080p60.mp4`), and the
      frame cost on a jump before and after in one sitting.
    - *As built* (`desktop/intro_warp.rs`; the dust and its boxes gone from
      `intro_worlds`, the warp's light a child of the far saucer in
      `intro_models`). Tests: `the_warp_never_steps_between_frames` (over
      the whole voyage at 60 fps the strength moves under 0.02 a frame, the
      bloom under 0.04, a palette channel under 0.03, the field never
      flows backward or faster than its 1,400 m/s),
      `the_jumps_are_full_and_the_worlds_quiet` (each jump full four
      seconds in with its destination's palette, its rise blooming past
      0.5, every world's low run at 0), `streaks_take_their_colours_from_the_palette`,
      `a_streak_glows_from_its_core_and_fades_along_its_tail`, and
      `no_streak_passes_through_the_eye` (design 43's test, moved here
      and walked through the new travel-frame field).
    - *Seen in the game* (the Mac, M4 Max, the `fast` build, 1600 x 900
      point window; `PBD_INTRO_SHOTS`, `PBD_SHOTS_NO_UI=1`; stills
      `docs/screenshots/intro-engine/warp-before-after.jpg`): each jump is
      a tunnel in its destination's colours, the streaks stretching out of
      the glow ahead, the glow blooming pale on entry and the tunnel
      fading as the world comes up on exit; the cruise out to Sequoia is a
      faint rust and teal tunnel round the world ahead; the climbs out of
      each world stay black until the jump (the cruise tier is gated off
      within 2.5 radii); the last leg out of Solaria is home's blue. The
      clip (12 s, the jump to Metropoline from 139.5 s, renamed binary,
      `--window-match`, OBS quit after) shows the streaks streaming
      outward frame to frame, where before each frame was a new set.
      No new `LATE_PIPELINE` (the same pre-existing ones before and after).
    - *Frame cost* (the jump to Necromoria at full, 107.5 to 115.5 s,
      `--frame-log`, before and after interleaved three times each in one
      sitting): the frame is at the 60 Hz cap in every run (wall median
      16.6 to 16.7 ms); the CPU's main schedule median 4.7 to 5.2 ms
      before against 4.0 and 4.4 ms after (the third after run, 6.8 ms,
      was taken as the machine's load rose to 22), render 3.0 to 3.3 ms
      before against 3.1 to 3.4 ms. No cost shows. *Not a clean sitting*:
      other sessions were building on the Mac (load average 12 to 22), and
      the GPU pass times do not record on this Mac (`NaN`), so the GPU
      side (two full-screen additive shells, 240 crossed quads) is not
      measured; a `perf_suite` sitting on a quiet machine is owed.

## Open questions (recommendations taken, ask only with screenshots)

- Bedroll recipe: 6 fibre (recommended) or fibre and a hide.
- The cutscene plays once per world (recommended), or again from the
  bedroll on request.
