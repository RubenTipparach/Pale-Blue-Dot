## Context

The townsfolk's figure (`pbd_core::townsfolk::figure`, drawn by
`pbd-app/src/townsfolk.rs`) is approved for the game (M5's Faces tab, owner
2026-11-21). Since design 24 of `multiplayer`, another player is drawn with
it too. M40 version 2 shows the other player as that figure (owner,
2026-11-27: "humans should be consistent with the NPCs in the game").

## Decisions

1. **One figure, one art.** The player's character is a `look::Look`, the
   same struct a townsperson is drawn from. No second model is made. A
   choice the townsfolk's parts cannot draw is not offered.
2. **The look is the install's, not the world's.** It lives in
   `saves/character.ron` beside `install.key`, so a player is the same person
   in every world and on every host. A world needs nothing new, and old saves
   are untouched. The rolled fallback uses the install's key as its seed, so
   it is stable until the player chooses.
3. **Chosen from M5's palettes.** Skin, hair and cloth colours come from
   the peoples' palettes (`look::People`), across every people. The screen
   shows swatches, not a colour picker, so a character always sits in the
   game's palette.
4. **Seen only from outside.** First person stays hands only. The body is
   drawn in a chase or third-person view and in other players' games. A
   part is in exactly one view, as the rower's arms are today.
5. **Seated poses per craft and mount.** Each craft names a seat (its
   position, facing and posture) and the figure's limb poses. The figure
   reads them; nothing reads the figure.
   - Rowing: the rower's arms follow the oar handles.
   - Cart: the hands are on the shafts or the reins.
   - Horse or plodder: astride, the hands on the reins.
   - Car: seated, the hands on the wheel.
   - Plane: seated in the cockpit, the hands on the stick.
6. **On the wire.** `Hello` carries the look: its parts as small codes and
   its colours as `u32`. It is checked against the parts on arrival, and a
   look the host cannot draw falls back to the rolled one. This is a
   protocol version.

7. **The page in the game (task 3.1).** CHARACTER is the last tab of the
   settings screen, which the title and the pause menu both open (the
   Options menu). It follows M40's Character tab, in the game's UI kit:
   - two columns of rows. Each row is its label, its value and the kit's
     `<` and `>` buttons. A colour's value is its swatch, not a name;
   - the rows are Build, Height, Skin, Hair, Hair colour, Beard, Face,
     then Nose, Ears, Shirt, Trousers, Shoes and Hat colour;
   - a row steps through what `pbd_core::townsfolk::character::step` allows:
     the M5 parts, and the colours of every people's palette. A value the
     figure cannot draw (long hair with a beard) is stepped past, and a
     build clamps the height into its own range. So every look the page
     makes is `valid`, and a test steps every row all the way round;
   - RANDOM rolls a fresh look;
   - each change is written to `character.ron` and sent to the host at once
     (design 6). There is no Apply.
   - **The preview is the figure itself, in the world.** While the page is
     open, the player's own figure stands about 3 m in front of the camera
     and to the right of the panel, facing the camera. It is drawn by the
     townsfolk's code, as another player is, so it is lit as the ground there
     is: by the sun, the cell light field and the lamps at night. A second
     camera, render target and light just for the preview would be lit
     differently from the world, and that is the look the owner turned down.
     With no world behind the menu (the title before a world is loaded),
     the page shows the rows alone.
   - Offered once on a new world: the first time a world is entered with no
     `character.ron`, the page opens before play. Closing it keeps the
     rolled look, and writes it, so it is not offered again.
   - The mockup's hat kinds (hood, headset and the others) are not offered:
     the townsfolk's parts have one hat (decision 1). Hair has HAT as one of
     its styles, and the hat's colour is its own row.

8. **Seats in the game (tasks 4.1 and 4.2).** M40's Character tab poses
   the figure by aiming each arm, from its shoulder, straight at where its
   hand goes, and by turning the legs and leaning the body. The game does the
   same with the townsfolk's own figure:
   - the townsfolk get a posture `Ride`: the figure's hips on a seat, its
     legs turned forward by the seat's angles and spread apart (astride), its
     body leaned forward, and each hand aimed at a point in the figure's own
     space. The pose gains a lean, a leg spread and two optional aimed hands.
     A figure with none of them is posed exactly as today;
   - the player's own figure is a visitor of [`PLAYERS_SITE`], as the
     preview is. It stands while the player is in a craft's seat and the view
     is from outside, and goes when the view is first person, so first person
     stays hands only (decision 4);
   - each craft names its seat in its own space: the hip point, the facing,
     the legs' angles and spread, the lean, and where the hands go. The
     rower's hands go to the oar grips, which move with the stroke. The cart
     and the horse's hands go to the shafts or the reins, the car's to the
     wheel's rim, the plane's to the stick;
   - the rower's boxes in `vehicles/draw.rs` are no longer drawn. The
     first-person hands on the oars stay as they are.
   The seat values are the mockup's (`character.js`, `POSE`).
   - **Seen by the others (protocol 3).** A pose names its seat: standing,
     at a raft's oars, on a cart's bench or astride a mount. Seated, its
     place is the hips: the raft's seat facing the bow, or under the rider's
     eye on a bench or a mount. The other games draw the player sitting
     there in that seat's pose, the hands held at rest on the controls, since
     the live oar strokes are not sent. The craft or animal is drawn by its
     own record, as today.
   - **What waits.** Carts and mounts have no view from outside in the
     player's own game yet, so there the seat is seen only by the others.
     The car and the plane are not in the game (phase 5); their seats come
     with them, from the same mockup values.

9. **Women (owner, 2026-12-02: "make some mockups for women, too").** A
   `Body` part, `Man` or `Woman`, on the same figure. No second model
   (decision 1):
   - **The torso.** A woman's torso is the build's own six-sided lathe with
     its profile reshaped by one factor table along the torso (t 0 the
     crotch, 1 the neck): wider at the hips (about 1.09 at t 0.14), a waist
     (0.86 at t 0.5), narrower shoulders (0.85 at t 0.86). The arms are set
     in at the narrower shoulder, as they already follow the profile. Every
     build has its woman's profile, so Build and Body are independent.
   - **Legs.** A new `Wear` part: Trousers (today), Skirt or Dress. A skirt
     is one smooth lathe flaring from the hips (t 0.3) to about half way
     down the leg, in the trousers' colour; a dress runs to 0.62 of the leg
     in the shirt's colour, and the torso's trouser band takes the shirt's
     colour too. The legs below are in stockings. The cloth is the game's
     linen tinted, as the shirt and trousers will be (`clothing`).
   - **Face.** The lash line is drawn about twice as heavy and the brow
     finer (0.86 wide, 0.62 high); the face atlas is unchanged.
   - **Beards are offered to everyone** on the Character page. The
     townsfolk's roll gives women none.
   - **Seated:** the skirt is drawn as standing; in the seats of design 8 it
     passes through the thighs. A seated drape (the skirt split over the
     knees) is left for the seat work (task 5.6), not built here.

10. **Many more hairstyles (owner, 2026-12-02: "need more hair styles too").**
    Today's Crop, Bun, Braid, Bald and Hat stay as they are, so no existing
    townsperson changes. Twelve are added, for everyone: Long, Ponytail, Bob,
    Pigtails, Side part, Curls, Afro, Mohawk, Buzz, Top knot, Swept back and
    Long braid. Each is built the same way, never from boxes:
    - **One shell fitted to the block head.** A rounded box (a superquadric,
      exponent 10) laid 7 mm off the head's block, so it follows the block's
      faces and rounds its edges. A style gives its hairline at the front, the
      sides and the back, a thickness over the head (fuller on top, a parting
      groove, a swept front), and how far it hangs below the head. Below the
      hairline the shell's vertices sink into the head, so the hem tapers in
      rather than standing proud, and the hem has a smooth noise so its edge
      is irregular. Hanging hair continues the shell straight down from the
      head, flaring a little and thinning at its tips.
    - **Tails grow from it.** A ponytail, pigtails, a top knot's bun and a
      long braid are one smooth swept form each (a Catmull-Rom spine with a
      radius per point, closed to a point at both ends), its root buried in
      the shell. The braid's plaits are lobes of the same form and painted
      into its texture.
    - **Detail is painted.** Strands, curls and plaits are 16 px textures in
      grey, sampled nearest and tinted by the hair colour (`tools/art/`, with
      a manifest row, when built). Normals are smooth across the shell.
    - **The face stays clear.** No fringe comes below 0.46 of the head
      (above the highest brow); `HAIR_Y` stays the rule for the hat styles.
      Long, Bob, Curls and Afro cover the ears, which are then not drawn, as
      a hood hides them.
    - **Buzz and Mohawk** are a thin shell in a colour between the hair and
      the skin (as the beard's stubble is), the mohawk's crest a ridge of the
      shell 6 cm wide down the middle.
    - **In the game:** `figure::hair_shell(style)` builds the shell and the
      swept forms from the style's data, as `beard_shell` does, and they are
      baked parts of the figure, not rebuilt per frame (CLAUDE.md "Models are
      baked": the townsfolk's figure is code-built like the houses today; if
      it moves to baked glTF, each style is one baked mesh per head size).
    - **The roll (townsfolk).** `look::generate` rolls everything as today,
      then one more roll is appended after all the others: about half are
      women (beard rolled off; a style from the women's weights; a skirt or a
      dress about six in ten), and about four men in ten take a new style
      from the men's weights. Because it comes after every other roll, no
      other feature of anyone moves. Because it still changes who is drawn,
      it is gated by the world's generator version (CLAUDE.md "Saved games
      survive every change"): a world made before it keeps today's people
      exactly, pinned by a digest test of a town's looks; only new worlds
      roll it.
    - **On the wire and in `character.ron`:** `Body`, `Wear` and the new
      `Hair` codes are added at the end of their enums; a look without them
      reads as Man and Trousers. This is a protocol version.

11. **Built (2026-12-02), after the owner's approval of M40 version 5**
    ("EPIC characters build this into the game please"). Where the build
    departs from design 9 and 10:
    - **Models are baked (CLAUDE.md).** The townsfolk's figure is still
      assembled in code (`Figure::of`), as before this change; the new
      body, skirt and hair shells follow that path rather than rewrite it.
      This conflicts with "Models are baked, not built in code"; moving the
      figure to baked glTF (one mesh per style and head size) is its own
      change.
    - **Textures.** The figure is coloured by swatches of one atlas, with
      no UVs, so the strand, curl and plait tiles (`tools/art/hair_textures.py`,
      `hair.png`) are laid as swatch shades per cell, the hair's colour
      and its 0.84 or 0.78 shade; sampling the PNG waits on the figure
      having UVs.
    - **The gate.** The roll is gated at generator 17
      (`look::WOMEN_FROM_GENERATOR`), the next version, rather than
      bumping the generator here: a bump carries a new terrain config, its
      climate files and digests. Until then towns keep today's people and
      women are seen on the player's own character and other players
      (recommendation taken, ask only with screenshots).
    - **The wire.** Body and wear are packed in the look's ears byte, so its
      length is unchanged and a man in trousers is the same bytes; protocol
      9, and 9 the oldest spoken, since an 8 cannot read a woman's look.
    - **Existing worlds (owner, 2026-12-02: "make sure cities have male
      and female too").** With the gate, a world made on generator 16 or
      older shows no women in its towns; only new worlds, from the version
      that takes 17, do. A save-safe way for existing towns to get women,
      not built, for the owner to choose: a townsperson's look is derived
      from the seed and never saved, so nothing on disk changes if it
      does; what a player would notice is a person they already know
      changing. Two options:
      1. **A separate stream for people never seen.** Roll body, style and
         wear from the person's own seed through a new hash (not the look's
         xorshift), and apply it only to a `PersonId` the world has no record
         of meeting. That needs a durable "met" set per world: a person
         talked to, traded with or given a mission is recorded, with the
         same durable path as every mutation. The people of towns never
         visited, and the unmet in visited ones, then come out half women;
         the met keep their looks.
      2. **Apply to every town not yet stood.** Coarser: the towns a save
         has never laid out (no town record yet) roll the new way; towns
         already visited keep today's people exactly.
      Recommendation: option 2 now, option 1 when a met set exists for
      missions anyway. **Option 2 taken (owner, 2026-12-02: "make sure
      cities have male and female too"; the mechanism is a recommendation
      taken, ask only with screenshots).** As built:
      - A save lays every town of a world when the world is first opened,
        so the settlement record cannot tell a visited town from one never
        seen. Each town therefore gets a small `people` record (keyed by its
        site, `{ generator }`): the generator its people are rolled with,
        fixed the first time it is decided and never changed after.
      - A town laid now is written with its `people` record in the same
        store, at `max(world generator, WOMEN_FROM_GENERATOR)`: women.
      - A town an older save already holds has no `people` record. The
        first time it stands, it is decided and stored: the old roll (the
        world's generator, people exactly as before) if the player has
        evidently been there - the home village, a town whose ground holds
        a player's edit or a house the player built in it (a household in a player's house), or a town the
        player is standing in (within 300 m of its anchor) when it stands,
        as a save reopened in a town does; otherwise the new roll. A town
        approached from outside stands at 1200 m, so a town met on the road
        for the first time rolls women.
      - Looks stay derived from the seed; only the one number is saved. An
        old save opens, its known towns keep their people, and the
        migration test `an_old_saves_known_town_keeps_its_people` proves it.
      - The limit: a town the player walked through once, left no mark in,
        and is not standing in on reopening rolls the new way. Option 1's
        met set would close that gap.
    - **Playtest, 2026-12-03 (recommendation taken, ask only with
      screenshots).** Long hair hung to the hips as wide as the head and
      read from behind as a slab over the back; it now hangs to the
      shoulder blades, narrowing as it falls, with an uneven hem
      (`docs/screenshots/player-character/game/long-hair-back-and-front.png`).
      The Character page's panel stands to the left while the page is
      open, and the preview stands right of it by the view's angle; before,
      the figure stood behind the centred panel.
    - **The shell's grid** is 40 by 22 by 14 rather than the mockup's 56 by
      30 by 18.

## Open questions (recommendations taken, ask only with screenshots)

- Where the screen opens on a new world: before the world loads
  (recommended), or on first spawn.
- Whether a hat is worn in a vehicle: yes, unless it is a helmet that a
  cockpit would clip (recommended).

These go to the survey with the mockup's screenshots.
