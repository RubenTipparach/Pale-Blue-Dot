## 1. Mockup

- [x] 1.1 (Approved by the owner, 2026-11-28, in chat: "character creator approved".) (Made 2026-11-27: M40 version 3, https://claude.ai/artifact/M4Mh9gpMWZYjnsVfnJYrh4#character, with the title menu; U1 and U2 in the survey with its screenshots; waits for the owner's approval.) M40's Character tab: the screen, with every choice from M5's parts and palettes and a Random button; the figure seated in a rowing boat, a hand cart, on a horse, in a car and in a plane, by day and lit at night. Shown as a page of the Options menu. Published, on the tracker, the open questions in the survey with its screenshots (owner, 2026-11-27: "Questions go in the survey for later"). Verify: the owner approves it for build.
  - Made 2026-11-27 (M40 version 3, `docs/mockups/multiplayer.html#character`, as a tab of the Options menu at the owner's word), with screenshots in `docs/screenshots/player-character/`; not yet published, on the tracker or in the survey. Waits for the owner's approval.

## 2. The look

- [x] 2.1 (Built 2026-11-28: `pbd_core::townsfolk::character`, `Character` for the file, `valid`, `rolled`, `encode`/`decode`; every skin with every hair's stubble in the atlas. Tests `a_rolled_look_is_valid_and_round_trips`, `a_look_the_townsfolk_cannot_draw_is_refused`.) `Look`'s RON and wire encodings, validated against the parts and palettes. Verify: a round trip of every part, and a look with an unknown part is refused.
- [x] 2.2 (Built 2026-11-28: `pbd-app/src/character.rs`, `PlayerLook::load` and `save`. Test `a_saved_look_reads_back`.) `saves/character.ron`, and the rolled fallback from the install's key. Verify: the same install rolls the same look twice, and a saved look is read back.

## 3. The screen

- [x] 3.1 (Built 2026-11-28: `desktop/character_ui.rs`, the CHARACTER tab of the settings screen, two columns of `<` value `>` rows and RANDOM; `character::step` in core, test `every_row_steps_through_looks_the_townsfolk_can_draw`; the preview is the player's own figure in the world, design 7; offered once on the first world entered with no look kept. Shots by day and at night in `docs/screenshots/player-character/`.) The Character page of the Options menu in the UI kit (title and pause menu), offered once on a new world, every word from the locale file. Verify: `--capture` shots by day and at night.

## 4. Seen

- [x] 4.1 (Built 2026-11-28: `vehicles/rider.rs`, the townsfolk's `Posture::Ride` with a lean, a leg spread and aimed hands; the player's own figure at the raft's oars from the chase view, its hands on the grips through the stroke; the box rower no longer drawn. Tests `the_bow_is_the_rowers_forward`. Shot `docs/screenshots/player-character/rower-chase.jpg`.) The rower drawn as the player's figure in the chase view. Verify: `--capture` shots beside the mockup's.
- [ ] 4.2 (Built 2026-11-28 for the others' view: protocol 3's `Seat` on a pose, sent at the oars, on a bench or astride, and drawn sitting by the other games; tests `a_seated_pose_names_its_seat_and_its_hips`, `every_seat_but_standing_has_a_pose`, the protocol round trip. Left: a view from outside on carts and mounts in the player's own game; the car and the plane, which are not built.) The seats of the carts, the horse and the plodder, the car and the plane, each with its pose. Verify: a shot of each.
- [ ] 4.3 (Built 2026-11-28 but for the two-machine shot: `ToServer::Look` sent after the hello and on every change, kept by the server and passed on as `ToClient::Look`, a late joiner sent everyone's; other players drawn with their own look. Tests `a_players_look_reaches_everyone_and_a_late_joiner`, `another_player_wears_the_look_they_chose`, the protocol round trip. A separate message rather than a field of `Hello`, so no join path changes.) `Hello` carries the look; other players are drawn with it. Verify: a protocol round trip and a two-machine screenshot on the owner's machines.

## 5. Women and hairstyles (owner, 2026-12-02)

- [x] 5.1 (Made 2026-12-02: M40 version 5, `docs/mockups/multiplayer.html#character`, `multiplayer/hair-kit.js`; shots `docs/screenshots/player-character/women-*.png` and `hair-*.png`.) The mockup: Body and Hair drop-downs, Legs (trousers, skirt, dress), twelve new hairstyles, and lineups of rolled women and men and of every hairstyle, lit at night. Verify: the owner approves it for build.
- [ ] 5.2 `look::Body` and `look::Wear`; the woman's profile factor on the torso lathe, the skirt and dress forms, the lash and brow. Verify: a test that every build has a woman's profile inside the man's at the shoulders and outside it at the hips; `--capture` shots (for the desktop session's playtest).
- [ ] 5.3 `figure::hair_shell` and the swept tails for the twelve styles, with the strand, curl and plait textures drawn by a script in `tools/art/` with manifest rows. Verify: a test that no style's shell comes below 0.46 at the front, and shots of each style front and back (for the desktop session's playtest).
- [ ] 5.4 The appended roll in `look::generate`, gated by the generator version, with a digest test of an old world's town looks taken before it lands. Verify: the digest of a pre-change world is unchanged; about half of a new world's people are women.
- [ ] 5.5 The Character page's Body and Legs rows and the longer Hair list; `character.ron` and the wire read a look without them as Man and Trousers. Verify: an old `character.ron` and an old protocol look read back; `step` walks every new value.
- [ ] 5.6 The skirt seated: drawn over the thighs in the seats of design 8. Verify: shots in each seat (for the desktop session's playtest).

