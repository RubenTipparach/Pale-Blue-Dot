# Pale Blue Dot contributor instructions

These instructions adapt the useful engineering rules from Tenebris and
swarm-demo. The current user's Bevy, Avian, GPU geometry, and assisted-flight
requirements take precedence over either upstream's historical rules.
See [source-migration.md](docs/source-migration.md) for pinned provenance and
[the voxel-engine-foundation change](openspec/changes/voxel-engine-foundation/design.md)
for the target design.

**This file is the only copy of these rules.** `AGENTS.md` is a pointer to it
and must stay one: an agent that looks for `AGENTS.md` finds its way here, and
there is nothing in it to fall out of step. Write a rule here, never there, and
never restore a second copy "for the other tool" - two files that have to agree
are two files that will not, and the one that is wrong is always the one nobody
is reading. If some tool insists on generating `AGENTS.md`, let it own that file
outright and leave the pointer to this one at the top of what it writes.

## Spec-driven work: OpenSpec

Requirements and in-flight design live in `openspec/`, driven by the OpenSpec
CLI (`npm install -g @fission-ai/openspec`, Node 20.19+). The split is the point
and it is the same distinction this file already demands between implemented,
validated and proposed work, made structural:

- **`openspec/specs/<capability>/spec.md` is what the engine DOES.** Every
  requirement in it is satisfied today and pinned by a passing test. A
  requirement describing behaviour the engine does not have does not belong
  here, however certain the plan is.
- **`openspec/changes/<name>/` is what is designed but not built**: a proposal,
  a design, spec deltas under `## ADDED/MODIFIED/REMOVED Requirements`, and
  tasks. The volumetric voxel engine lives here, because it is not built.
- **`openspec/changes/archive/`** takes a change once its deltas have been
  merged into the main specs and its work is real.

The workflow is `/opsx:explore` to think, `/opsx:propose` to write the planning
artifacts, `/opsx:apply` to implement, `/opsx:archive` when it lands. Proposing
creates planning artifacts only and stops; implementing is a separate request.

`openspec validate --all` must pass before a push, alongside the Rust checks.
Move a requirement from a change into `openspec/specs/` in the same commit that
makes it true and adds the test that proves it - never ahead of one.

`openspec/config.yaml` points at this file rather than restating it, for the
same reason `AGENTS.md` does.

## Write it up before touching code

**Standing instruction from the user.** The write-up comes first. Investigate,
measure, and put the finding and the plan in `openspec/` - a proposal, a design,
the spec deltas - and stop there. Editing source is a separate step taken after
the write-up exists, and on a request to take it.

This is the OpenSpec workflow above applied to everything, not only to a tracked
feature: `/opsx:propose` deliberately creates planning artifacts and stops, and
that is the shape of all work here. A change argued in a document can be read,
disagreed with and redirected for the cost of reading it. The same change argued
in a diff has already been made.

The one honest exception is a **measurement instrument** - code whose only
purpose is to produce a number the write-up needs, like a function that measures
tile width off the real topology. It is still a code change: say in the write-up
what is being measured and why before reaching for it, keep it to the
instrument, and never let "I needed to measure" carry a behaviour change in with
it.

Specifically, do not: rename or rescale a tuning constant, change a shader term,
alter a default, or refactor toward a plan, before the plan is written down.

## Mockups are lit at night (owner, 2026-09-26)

**Standing instruction from the user:** "All your mockups should have lighting
at night." A mockup of a place has a time of day, and at night it is lit by its
own lamps, fires and windows. Every light lights what is near it wherever the
camera is, not only the few nearest the camera, and the moon stays dim enough
that the lamps read. `docs/mockups/towns.html` does this (the `tenebris-towns`
design, section 7). `fishing.html` and `vehicles.html` predate this rule and
have a fixed daylight.

## No outlines in the world; one art style (owner, 2026-11-15)

**Standing instruction from the user:** "we need unified art style. outlines
are for sprites in the ui inventory system, there is no need for that in the
world, this game looks much better without harsh outlines". In the 3D world,
in the game and in every mockup:
- no black or dark outline round plants, crops, creatures or props, and no
  harsh contrasting detail on them;
- they are lit and coloured like the ground they stand on, in its palette,
  so they sit in the scene rather than on top of it;
- ground cover defaults to the pixel tufts (M13), coloured from the biome's
  own ground.

The 1 px outline belongs to inventory and UI icons only: a pack slot, the
hotbar, a recipe tree. A dropped item lying in the world is an icon, and keeps
its own.

## No obvious primitives (owner, 2026-11-22)

**Standing instruction from the user:** "I can see obvious primitives, this
is signof bad work ... avoid obvioud primitives" (on the townsfolk's full
front beard: a box across the jaw and two boxes on the cheeks, stuck on the
face). A shape in the game or a mockup is one form fitted to what it sits
on, never boxes, cylinders or spheres placed on a surface and left to read
as separate parts:
- a part that grows from a body (a beard, hair, a mane, a root, a branch, a
  cloak) is one piece shaped to the body: it follows its curves and
  bevels, tapers into it, and has an irregular edge, never a hard rectangle
  floating proud of it;
- where pieces must meet, they blend: a shared edge, a bevel, a taper, or
  the detail painted into the surface's texture instead of modelled;
- the blocky, low-poly style is a choice of silhouette, not an excuse for
  primitives: a block head is still one shaped head;
- every new model is looked at close up before it is shown, and a part
  that reads as a primitive stuck on is redone, not shipped.

## Everything in the world is lit as the terrain is (owner, 2026-11-18)

**Standing instruction from the user:** "moving forward we need to apply
proper lighting to stuff" (after the raft, and before it the dropped items,
glowed in the shade: "they shouldnt be glowing like that").

Anything placed in the 3D world is lit the way the ground under it is:
- the terrain's own sun, with its shadows;
- the cell light field (sky and lamps);
- never Bevy's own unshadowed sun.

A new mesh in the world gets `field_light::LitByField` and
`field_light::LitLikeTerrain` on its root when it is spawned. That covers
craft, drops, props, creatures and anything held up in the world, so in a
canyon's shade, a cave or the night it is as dark as the ground there. UI
and inventory icons are not in the world and keep their own look.

## Every model is textured (owner, 2026-11-23)

**Standing instruction from the user:** "Make sure things have textures"
(after the carts and the horse went in as flat colour). Nothing in the world
is a flat-coloured mesh:
- a model uses the game's own pixel textures where one fits (the settlement
  set's planks, boards, timber, stone, iron), sampled nearest and laid at
  the manifest's scale so its texels match the walls beside it;
- where none fits, a new 16 or 32 px pixel texture is drawn in the same
  palette by a committed script in `tools/art/`, with its manifest row;
- detail (grain, bands, hinges, a coat's shading, a mane) is painted into
  the texture, never modelled as a stuck-on box;
- a creature's colour variation tints its texture, it does not replace it.
- and it is not flat-shaded (owner, the same day: "I didn't like flat
  shaded crap"): normals are smooth across a body's curves and hard only at
  real creases (a board's edge, a hoof), and a curved silhouette has the
  segments to read as curved.

## Models are baked, not built in code (owner, 2026-11-28)

**Standing instruction from the user:** "Bake all models as models. No
need to generate them with code. ... The only thing generated via code are
terrain meshes and houses". Every model in the world is a model file:
- creatures, fish, birds, props, tools, crops, plants, furniture, carts,
  boats and craft are glTF files in `assets/models/`, made once (in
  Blender, or by a committed bake script in `tools/art/` that writes the
  file) and loaded by the game;
- the game never assembles a model's mesh from boxes or vertices at run
  time, and never rewrites a model's mesh to animate it: motion is joints
  (a skinned mesh) or transforms;
- a variation (a coat, a size, a growth stage) is a tint, a scale or a
  separate baked file, not a mesh built for it;
- the exceptions are the terrain's meshes and houses (the building
  planner's pieces), which stay generated in code, and water (owner, the
  same day: "Water would be an exception to add too"): the sea, rivers,
  lakes, falls and poured water.

Also generated in code, shaped by the world or the player at run time
(recommendation taken, ask only with screenshots; not the owner's words):
- the sky, clouds, atmosphere, rain and snow (rendering, not models);
- roads and paths, the world's and the player's paving, which follow the
  ground;
- whatever spans two points: the fishing line, ropes, power lines, rails
  and cart track;
- whatever the player builds from cells: placed and dug cells (terrain),
  bridges and civil works, player-built ships and craft, cell-built wrecks;
- build previews: the planner's ghosts, survey stakes' marked lines, the
  crack overlay on a cell being broken.

Baked pieces placed by code: trees, grass tufts, crops and plants are
baked per species and stage, and code only scatters them; particles
(sparks, splashes, smoke, flames) are a baked sprite or mesh that code
moves. A baked model that flexes (the fishing rod's bend) bends on the GPU,
in its vertex shader from one value or by a chain of joints, never by
rewriting its vertices (owner: "Rods bend is a vertex shader? Isn't it").

The textures, lighting and look rules above apply to the baked files as
they did to the built ones.

## Notes stay out of the game (owner, 2026-11-15)

**Standing instruction from the user:** "notes belong in mockups and chats,
not the real game". The game's own screens carry labels and controls, never
design or developer notes:
- no frame costs ("costs ~2.4 ms on a Mac");
- no explanations of what a setting leaves alone;
- no "off by default";
- no owner quotes, change names or other reasoning.

That text belongs in a mockup's modal, an OpenSpec change, a doc or the reply
in chat. A one-line instruction for using a control may stay, such as how to
rebind a key. A debug overlay is a developer tool and stays behind its key.

## Pixelify Sans is banned (owner, 2026-12-01)

**Standing instruction from the user:** "this font should be banned in
claude md, it is a horrible font" (on M41's "WHAT PATH WILL YOU TAKE?"
plaque, set in Pixelify Sans). No mockup, page or game screen uses
Pixelify Sans:
- mockups set their text in the game's own fonts: VT323
  (`assets/fonts/VT323-Regular.ttf`, or Google Fonts' VT323) and the
  pixel kit font (`assets/fonts/kit-font.png`);
- a page that still loads Pixelify Sans switches to VT323 the next time it
  is republished, as an older mockup moves its text into modals.

## Nothing in a mockup spins on its own (owner, 2026-11-12)

**Standing instruction from the user:** "dont auto spin anything lol". A
mockup's view stays where the viewer left it:
- no camera drifts in an orbit when idle;
- no preview turns on a turntable;
- a parked craft's rotors, props and gyros stand still.
The viewer turns things by dragging, and a "Turn" or "Play" button may start
motion, off by default.

Things that move because the world moves them keep moving: a station ring
spinning for gravity, a wind turbine in the wind, a craft being flown, a ship
under sail, workers at work.

## Controls never cover the view (owner, 2026-12-02)

**Standing instruction from the user:** "too many buttons I cant see shit", "this happens all the time
add to claude md that buttons shouldnt cover the entire rendering screen", and "there should be a menu or
drop down or something to hide these damn buttons". A mockup's 3D view is never hidden behind its own
controls:
- the controls panel folds away behind one small button in a corner of the view (a "Controls" toggle),
  folded by default on a phone and open on a wide screen; the info card folds with it;
- a choice with more than a handful of options is a drop-down, never a row of buttons;
- labels in the scene show only for what is being looked at when they would crowd each other;
- every mockup is checked at phone width (about 430 px) before it is published, and a view the controls
  cover is fixed before it ships.
An older mockup takes this the next time it is republished.

## Descriptive text goes in modals (owner, 2026-11-14)

**Standing instruction from the user:** "Too much text on screen. Descriptive
Text on all mockups belong in modals". A mockup's screen shows the thing
itself: the scene, the UI, the controls and their short labels. Everything
that explains it goes in a modal opened from a small info button:
- the intro and "which art is whose" notes, captions, design notes, decision
  rows, odds and maths tables, "in the engine" sections and long how-to text;
- the modal closes with its ✕, Esc or a tap outside, and is readable on a
  phone;
- a short title per tab and one-line labels on controls may stay on screen;
- the tracker link stays visible near the top.
New mockups are built this way; an older mockup moves its text into modals
the next time it is republished.

## No notes in the game (owner, 2026-11-15)

**Standing instruction from the user:** "notes belong in mockups and chats,
not the real game" (after "remove that 2ms for mac thing, thats not gonna be
useful for a ton of people", on the settings page's "costs ~2.4 ms on a
Mac"). The game's screens show names, controls and the player's own state:
no bracketed explanations, design notes, costs measured on one machine or
"off by default" remarks. Those go in the OpenSpec change, the mockup's info
modal and the reply.

## Game text is plain (owner, 2026-11-17)

**Standing instruction from the user:** on a pick-up note, "'Its branch is
taken, an axe takes more' sounds like AI writing please remove this", "its
very AI sounding", and "never ... add AI sounding text to the game to over
describe things". Never add AI-sounding or over-descriptive text to the game.
Text the player reads in the game is short and plain, the way a game says it:
- "No more wood", "Needs a stone pickaxe", "No ripe fruit";
- not riddles, inverted or literary phrasing, or colons that explain;
- when a note adds nothing, show none.

## No text in code: every word from the locale file (owner, 2026-11-20)

**Standing instruction from the user:** "make it a hard lint rule or
something to strictly prevent hard coded text in game. dictionary look ups
and configs are fine, but I want all strings to be put in a locale_en.yaml
file, so if we want to port the entire game to to other languages its easy
to do". Every word the player reads comes from `assets/locale/locale_en.yaml`
by key (`openspec/changes/localization`):
- code shows text only through `tr("key")` or `tr_with("key", args)`; the UI
  kit takes a `Localized`, so a string literal handed to it does not compile;
- data files (missions, recipes, items, species) hold ids, and their names
  and descriptions are keys in the locale file; numbers, tunables and paths
  stay in their configs;
- placeholders are named (`{count}`), plurals are `one`/`other` forms, and
  case lives in the text (no `to_uppercase()` on shown text);
- the lint is in the build ("it belongs in the build step"): `build.rs` runs
  `crates/pbd-app/locale_lint.rs`, so every `cargo build` fails on a literal
  with words outside logs, panics, tests, paths, ids and keys, on a key
  missing from or unused in the file, and on mismatched placeholders
  (`cargo test -p pbd-app --test locale` runs the same rules). Its baseline
  of text from before the rule is gone: there are no exceptions. A false
  positive is fixed in the lint's rules, never excepted;
- `tools/locale/` has the same check without a build (`locale_lint.py`),
  key extraction (`locale_extract.py`) and a translator's coverage report
  (`locale_coverage.py`).

Developer overlays behind a key (the F3 graph, the debug readout) are marked
`//! locale: dev` and are exempt; they are tools, not the game's text.

## Waterfalls are designed in a mockup first (owner, 2026-11-15)

**Standing instruction from the user:** "make mockups from now on for how
we're gonna do the waterfall part so you dont mess it up in game, we've done
this twice now", and "lets make sure third time is the right one" (after two
in-game fall looks were rejected: "all the afters are bad", "too smeared").
Any change to how falling water looks (its froth, its shape at the lip, its
foot, its splash and mist) is built and shown in a mockup first, running
the game's own shader terms, beside the game's current look. The game's
code changes only after the owner approves the mockup. Until then the game
keeps the fall look the owner pointed to on 2026-11-15 ("go back to these
shaders"): the blotched froth of `water.wgsl` at `dc0c5cb`.

## Update the existing artifact (owner, 2026-11-19)

**Standing instruction from the user:** "update existing artifacts where
applicable". New work on something an artifact already covers goes into that
artifact as a new tab, section or version, republished to its same link.
- A new mockup page is only for a subject no existing page covers.
- Find the page on the tracker first; its link and version go in
  `docs/mockups/mockup-work.md` and the tracker's row.
- The same goes for guides, gate pages, benchmark pages and the survey.

## One 3D view at a time, in tabs (owner, 2026-11-13)

**Standing instruction from the user:** "make sure to apply the "tabs"
idea, so we always only ever see 1 3d renderer on page at a time" (after
"you just made me scrol down super far, put these things into tabs"). A
mockup with more than one 3D view puts each in its own tab:
- only the open tab's view is on the page and drawing; the others are
  hidden and their render loops stopped;
- a tab's renderer is made when the tab first opens, not on load;
- the open tab is a bare `#anchor` in the link, so a tab can be linked to;
- 2D panels (a builder grid, a chart, stats) may sit beside the one 3D
  view in its tab.

## Before and after is one video (owner, 2026-11-17)

**Standing instruction from the user:** "I dont need before and after
video by themselves, before after and comparison should all be one video,
not 3 separate videos". A fix proved on video gets one file, not three:
- the before, the after and their side-by-side comparison are cut into a
  single video, each part labelled BEFORE, AFTER or BEFORE | AFTER in the
  frame (a labelled side-by-side alone is enough when it shows it all);
- separate before and after clips may exist locally for measuring, but only
  the one combined video goes to Drive;
- it is named `<what>-before-after-<height>p60.mp4`.

This applies to every before-and-after video, including the Drive
validation videos for complex water bugs.

## Every video goes in one Drive folder (owner, 2026-12-03)

**Standing instruction from the user:** "video files are going to random
places, make sure it goes to dungeon crawler/pale blue dot folder on google
drive", then "claude md that". Every Pale Blue Dot video, its contact sheet
and any other file for the owner on Drive goes in
`G:/My Drive/dungeon-crawler-2026/pale-blue-dot/` (Drive for Desktop),
never the Drive root, `dungeon-crawler-2026/` itself or a new folder:
- `obs-record` runs pass `--copy-to "G:/My Drive/dungeon-crawler-2026/pale-blue-dot"`;
- a subfolder inside it is fine for a batch (`pale-blue-dot-validation`,
  `pale-blue-dot-phase-1-2-demos` live there now);
- the reply names the file's path in that folder.

## Every major step ends in a video (owner, 2026-09-27)

**Standing instruction from the user:** "each major step needs a video
recording showcasing this stuff so I can verify they are done correctly,
before moving on to the next step." A step's gate is passed on a video the
owner has watched, not on stills or a written claim. The next step does not
start until then. The video's shots name what each one shows and which
requirement it demonstrates. "When you do the videos, post the prototype too
so I can compare/contrast stuff": every shot of something a mockup shows plays
beside the same shot in the prototype, and the gate page links the live
prototype. A cloud recording is rendered at a fixed step
without a GPU and says so: it shows what things look like, never how smoothly
they run. Where smoothness is the point, the owner records the same showcase
in real time with `obs-record`. The tooling is planned in
`openspec/changes/step-videos`; until it is built, a gate's video is made by
hand from a mockup or a capture sequence.

**For now, screenshots stand in (owner, 2026-09-27):** "go ahead and skip
videos for now, we'll verify them all together all in a batch and iterate
later. screenshots are good for now, continue with implementation". Until the
owner says otherwise:
- a step is checked by before-and-after screenshots in `docs/screenshots/`;
- the next step starts without waiting for a video;
- each step's video task stays open for the batch;
- `step-videos` waits with them.

`exact-cell-keys` is the one step whose video was already made.

## Proven in the game: record it and put it on Drive (owner, 2026-12-03)

**Standing instruction from the user:** "Why you proved it works well
record a video and upload", and "Document this in Claude md. I've
received Google drive videos from you before but you forgot" (after the
M41 intro cutscene was shown working in the engine with stills only).
When a feature is shown working in the game, its video goes to Google
Drive in the same round, unasked:
- **Record the game itself with OBS**, one OBS only, the game's window
  and its sound. A mockup page is not the game, and stills are not a
  video. Screenshots still check a step as it is built ("For now,
  screenshots stand in", above); once it works, it gets its video too.
- **How:**
  - on the Mac, the game with `tools/record_game_mac.py`, and a mockup
    page with `tools/record_mockup.py`;
  - on Windows, `.claude/skills/obs-record/scripts/obs_record.py`;
  - test with a short take and look at its frames before the full take
    (the `obs-record` skill).
- **Where:**
  - Mac: the top of My Drive in the Google Drive for Desktop folder,
    `~/Library/CloudStorage/GoogleDrive-*/My Drive/`;
  - Windows: `G:/My Drive/dungeon-crawler-2026/`.
  - Name it `pale-blue-dot-<what>-<height>p60.mp4`. Re-encode a file
    over 100 MB to about 2.35 Mbit/s for 1080p60.
- **Confirm and link it:** search Drive for the title with the Drive
  connector to see that it uploaded, and give the owner the Drive link in
  the reply, with the contact sheet of its frames.
- The other video rules still hold: a before and after is one video, a
  gameplay demo is a bot playing to a goal, and nothing heavy runs during
  a take.

## Demos: tech montages and a bot playing to a goal (owner, 2026-11-15)

**Standing instruction from the user:** "these few seconds demos are cool,
but you should really consolidate things: tech demos show technical things,
in montages, gameplay should be a bot playing the game and showing the
interactions, have goal and bot should be accomplishing a goal" (after "demos
for gameplay needs to be incontext of gameplay, not just stills of UI").
A pile of short clips, one per feature, is not a demo. And a posed scene
filmed with a slow pan is a screenshot, not a video (owner: "the scripted
demos ... are too artificial, a screenshot for these wouldve suffice, the
point of a demo is to showcase gameplay, and how the player would see
something"). If nothing is being played, take a still. A video is for play,
seen the way the player sees it:

- **Technical demos are montages.** Rendering, water, weather, flora by
  biome and season, sea life: shot after shot cut into one video per phase
  or topic, each shot captioned with what it shows.
- **Gameplay demos are a bot playing the game toward a goal.**
  - The bot has a goal it states at the start and accomplishes on screen,
    for example "finish the starter missions" or "cook a meal from a crop
    you grew".
  - It reaches the goal through the player's own inputs: walking, looking,
    chopping, crafting, casting and reeling, tilling, taming, cooking. It
    plays each interaction out.
  - A panel is on screen only while the bot uses it. No scene is posed by a
    capture instrument, and no state is set behind the player's back.
  - Waiting (crops, animals) may be sped up, with a caption saying so.
- **Built with the showcases** of `openspec/changes/step-videos` (design 7):
  - no debug readout;
  - captions in the frame;
  - recorded with `obs-record`, one OBS only.
- **Water demos wait** until the water's smoothing between ticks is in the
  game (owner: "I'd hold off on the water stuff until the lerp work is
  done").

## A bot is never stuck (owner, 2026-12-01)

**Standing instruction from the user:** "No such thing as stuck in this
game. Place down blocks to rescue self", and "This is the reason why we
have that place block under feet feature" (after repeated bot runs lost
minutes in holes, pits, trenches and under overhangs, and the owner had
to point it out more than once). The player can always get out, so the
bot can too:
- **Placing a block under the feet lifts the walker** (`digging.rs`,
  "under the feet: lifted"). Jump, place a block under the feet at the
  top of the jump, repeat: that is a pillar out of any hole, pit, trench
  or water. It is the first answer to "stuck", not a last resort.
- **Under an overhang or roof**, dig up through it first, then pillar.
  Across a gap or water, place a bridge. Over a ledge too tall to jump,
  place a step.
- **Keep blocks in the pack.** A bot run carries a stack of a placeable
  block (dirt, sand, stone) and tops it up when it runs low, so the way
  out is always in hand.
- **Detect stuck by progress, not by time alone.** Every act that moves
  the bot checks progress toward its target. Stuck means:
  - no real gain over a few seconds, measured as distance closed or
    height gained;
  - the feet more than a cell below the ground around;
  - eyes under water too long;
  - the same jump or route tried twice.

  When it is stuck, run the one shared get-out routine in `showcase.rs`
  (pillar, dig up, step, bridge), then replan from where it ends up.
  Never retry the plan that just failed, and never wait out the act's
  timeout.
- **The bot does not dig itself in.** It does not dig more than a cell
  below its feet unless the step asks for it, and never round a placed
  station.
- **Getting back to a place uses waypoints** (owner: "Use waypoints to get
  back to campfire, that's what they're for"). Set a waypoint at a camp
  or station when it is placed, and follow it back.
- **A `SHOWCASE_STALL` is a bot bug to fix**, never a step to skip.
  - First press the repro key (Shift+Alt+F) and record the bot's status.
  - Fix the routine that let it happen.
  - Resume from the last checkpoint.

## Ask the owner with a survey (owner, 2026-09-27)

**Standing instruction from the user:** "you need some sort of survey form
for me to fill out ... that claude doc thing was good for that, maybe that
should be a skill." Open questions for the owner go into the survey, never a
list in chat. Each question gets its options, a recommendation and a place to
answer, and answers are folded back into the OpenSpec changes they shape.

**The survey is an HTML page (owner, 2026-11-12):** "can you create a mockup
tracking dock, and a survey html tracker? both of these skills are found in
fleet command repo". Questions go into
https://claude.ai/artifact/HvNgkEFwnJkadM3Y3ELqi9 (`docs/design/survey.html`),
whose database holds the answers; the `html-survey` skill
(`.claude/skills/html-survey`) says how to ask, read the answers back with
`ArtifactData`, and move them to "Already decided". Keep republishing that
page rather than starting another. The Claude Doc survey before it,
https://claude.ai/artifact/Wu1hTkYLApRguXZCfCtvgn, is kept as the earlier
record and is no longer edited; its answers are copied into the HTML survey's
"Already decided".

**Ask only with screenshots (owner, 2026-09-29):** "approve, dont ask me
questions unless you have screenshots for me to review lol". A question goes
to the owner only when it comes with something to look at: screenshots of the
choice, or a mockup, beside it in the survey. Everything else, take the
recommendation and carry on. Record it in the change as "recommendation
taken (ask only with screenshots)", so it is never mistaken for the owner's
own words, and say so in the reply. A gate is still the owner's, and it goes
with its screenshots.

## The mockup tracker (owner, 2026-11-12)

**Standing instruction from the user** (the same message): every Pale Blue
Dot artifact is listed on one master page, the mockup tracker,
https://claude.ai/artifact/VyvoqUcJ869F7Hi6C5dxuA (`docs/mockups/tracker.html`).
The playtest bug list is https://claude.ai/artifact/7WA7dq9PM5bC2CtxpwGBtB
(`docs/design/bug-list.html`). These links are the owner's account since
2026-11-16 ("When the owner changes accounts" in the `mockup-tracker` skill).
Its sections are Game mockups (each approved by the owner for build, then for
the game), Guides and Misc (surveys, benchmark reports, gate pages). Every new
mockup, and every other page published for this repository, goes on it in
the same step that first publishes it, and the page carries an "All Pale Blue
Dot mockups (the tracker)" link near its top. Approvals are the owner's, read
back with `ArtifactData` (collection `reviews`) and recorded in
`docs/mockups/mockup-work.md` and the mockup's OpenSpec change; an approval
is the request to build (see "Approved means build"). The
`mockup-tracker` skill (`.claude/skills/mockup-tracker`) says how.

## Approved means build (owner, 2026-11-28)

**Standing instruction from the user:** "approved = build" (after
"character creator approved" was answered with a question about whether to
build it). When the owner approves a mockup or a plan, in chat or on the
tracker, that is the request to build it: start the game code in the same
turn, after its write-up, without asking again. Record the approval as
always (the tracker, `docs/mockups/mockup-work.md`, the change).

## Saved games survive every change (owner, 2026-09-28)

**Standing instruction from the user:** "leave saved games alone. Should not
restart. I don't want games to be reset if players make progress on future
games and we decide to change biome stuff ... Making [it] backwards
compatible with saves is ideal". A player's world, and everything they did
in it, outlives every change to how worlds are made:
- **A change to generation is a new generator version, for new worlds.** An
  existing world keeps the version it names, cell for cell. Terrain, biomes,
  top blocks, rock, trees: if a world could already have been made with it,
  changing it is a new version (`openspec/specs/planet/terrain`, "The
  generator is versioned").
- **Every version a save can name is carried forever**, pinned by a digest
  test of its ground taken before the next version lands. Never edit an old
  version's config or its code path; add the new one beside it.
- **Nothing a player made is dropped.** Save formats migrate forward on open
  (as `exact-cell-keys` did), and the old format stays readable. A change
  that cannot keep an old save playable is not made; it is written up and
  asked about.
- **Opening a world never resets or restarts it.** The game switches to the
  world's generator in place; it does not relaunch, and it never rebuilds a
  world onto newer terrain.
- Engine limits that grow (the column tier's layers, say) grow so old saves
  stay valid: a saved edit is indexed from `column::BASE_M`, which does not
  move.

## Cloud sessions implement and unit test; the desktop playtests (owner, 2026-11-27)

**Standing instruction from the user:** "The desktop session is
playtesting stuff. You are headless just implement and unit test". In a
Claude Code cloud session (no GPU, lavapipe):
- implement the change and prove it with unit and app tests (`cargo test`),
  `openspec validate --all`, fmt and clippy;
- **no end-to-end playtests**: no bot runs, showcase plays, scripted
  plays through the game, two-client runs or `--capture` sessions to check
  how a change plays or looks. That is the desktop session's;
- a test that drives the game's systems inside `cargo test` (an app test
  on a Bevy `App`) is a unit test and stays;
- a task whose proof is a playtest, a bot run or screenshots is left open
  and marked "for the desktop session's playtest", never ticked off from
  the cloud.
This overrides the older guidance to render changes with headless
`--capture` shots from a cloud session, and the screenshot gates elsewhere
in this file: in a cloud session those shots are owed by the desktop.

### Running the game in a cloud container, when the owner asks for proof (owner, 2026-12-04)

**Standing instruction from the user:** "you dont have to fully playtest bot
it, I just want to see proof of these feautres", and "Make sure to document
the limitation for cloud in Claude DB for running future games". When the
owner asks for screenshots from a cloud session, a `--capture` still of the
feature is the proof: no bot run and no playtest. What it takes there:
- **Set `PBD_OWN_BASE_ONLY=1`.** The planet's cell buffer is sized for the
  largest world the intro cutscene carries (base level 9, 226 MB in one
  buffer), and lavapipe refuses a buffer binding over 128 MB, so without the
  switch the game stops just after `READY` with "Buffer binding 1 range ...
  exceeds max_*_buffer_binding_size". The switch sizes the buffer for the
  launched world alone, so a capture cannot travel to another world. A real
  GPU needs none of this.
- **Launch into the world**, with `--fly` or `--walk`. A launch that opens
  on the title screen under `--capture` stops on a missing resource (cause
  not found yet, 2026-12-04).
- **Build from committed code when agents share the checkout.** The game
  reads `assets/config/` from the source folder it was built in, so a
  binary built beside another agent's half-written recipes will not start.
  Make a sparse worktree of `HEAD` (`Cargo.toml`, `Cargo.lock`, `crates/`,
  `assets/`, about 160 MB) and build it with `CARGO_TARGET_DIR` pointing at
  the main `target/`, then copy the binary out before the next build.
- **Give it time.** Loading takes 30 to 70 s and a 200 frame capture can
  take 10 minutes or more while builds run beside it. Use a small window
  (1152x720), `--frames 200`, a timeout of 25 minutes, and run it in the
  background. Run it under `xvfb-run -a -s "-screen 0 1152x720x24"`.
- **Place things with the capture flags**: `--place-row "<block>,<block>"
  <metres>` sets blocks in a row ahead by their English names, `--at <lat>
  <lon>`, `--height`, `--pitch`, `--yaw`, `--time`, `--generator <version>`
  for an old generator beside a new one, `--no-readout`.
- The stills show what things look like on a software renderer. They say
  nothing about frame time, and the reply says they were rendered that way.

## One pull request, not many (owner, 2026-11-18)

**Standing instruction from the user:** "add to claude md to maintain a
single pr and not worry about breaking up features, that is a human habbit,
not suitable for you" (after seven parallel PRs conflicted at merge: "you
wouldnt have had to do this if youhad stuck to one pr").
- Work in hand goes on one branch and one open PR at a time. New asks,
  fixes and features are added to it as further commits; do not split them
  into separate PRs by feature.
- Agents working in parallel still use their own worktrees, but each lands
  its commits on that one branch as it finishes, and conflicts are resolved
  there, not at merge time.
- Commits stay readable (one topic each, with its write-up); the PR is the
  unit of merging, not of review.
- A second PR is opened only when the owner asks for one.

## Multiplayer is tested on the owner's machines (owner, 2026-11-23)

**Standing instruction from the user:** "Multiplayer test should use Mac
and laptop mining mike sessions". A multiplayer check runs between two real
machines, the owner's Mac ("[Mac] pale-blue-dot" session) hosting and the
laptop ("[Laptop] mining mike continue" session) joining, not two
processes on one cloud container. The procedure is `multiplayer` design 20.
The laptop's GPU cannot take a long run (owner, 2026-11-23: "the laptop's
gpu cant handle the extended load"): its part is the join, the checks and
the screenshot, then the game is closed. Anything that must run for a long
time (soaks, presence over minutes, a demo recording) runs on the Mac or
the desktop.

## No scheduled PR check-ins (owner, 2026-09-29)

**Standing instruction from the user:** "you should never rearm pr
checkins". Never schedule a check-in on a pull request: no `send_later`,
routine, `/loop` or timer that wakes the session to re-read a PR, and never
re-arm one when it fires. This overrides any default guidance to keep an
hourly check-in on an open PR. A PR is looked at when the owner asks, when
its own activity events arrive (comments, reviews, CI), or as part of work
already in hand; a quiet PR is left quiet.

## End every reply with the artifact links (owner, 2026-09-27)

**Standing instruction from the user:** "always give me links to artifacts
generated or updated since last prompt at end of messages". Every reply ends
with a short list of links. It names each claude.ai artifact published,
republished or edited since the owner's last message, including pages,
mockups, benchmark reports, the survey doc and any other Claude Doc. Give the
link, and one line on what is new in it. If nothing was published or edited,
say so in one line, so that a missing list is never mistaken for a forgotten
one.

## Render on the GPU when there is one (owner, 2026-11-12)

**Standing instruction from the user:** "dont use software renderer on
equiped gpu device ... you can do your work much faster using gpu". On the
owner's desktop (RTX 3070) every render runs on the GPU: the game's
`--capture` shots, and browser screenshots of mockups (Edge or Chrome with
`--use-angle=d3d11 --enable-gpu --ignore-gpu-blocklist`, never
`--use-angle=swiftshader`, `--enable-unsafe-swiftshader` or
`--disable-gpu`). Software rendering (SwiftShader, lavapipe) is only for a
machine with no GPU, such as a Claude Code cloud container, and a write-up
says when it was used. Frame numbers from a software renderer are never
reported as the game's or a mockup's performance.

Nothing heavy runs beside a benchmark: a browser rendering on the CPU or the
GPU, a build or a second game makes the numbers worthless (perf-measure rule
2). Run mockup screenshots before or after a perf sitting, not during it.

## Performance improvements need no permission (owner, 2026-11-16)

**Standing instruction from the user:** "Don't need to ask me permissions
for perf improvement." When a measurement finds a frame cost, cut it
without asking first:
1. measure;
2. write the finding and the fix in `openspec/` (the write-up still comes
   first, but it is not a stop to wait for the owner);
3. make the change;
4. measure again in the same sitting;
5. push it.

What stays the owner's is anything a player would see or hear differently:
- a lower draw distance;
- a dropped effect;
- a changed default.

That goes to the survey with screenshots, as any look change does. A cut
that keeps the picture and the sound the same is just done. Report it
afterwards, with the before-and-after numbers.

## No builds while the game is running (owner, 2026-11-22)

**Standing instruction from the user:** "If game is running on PC DO NOT
BUILD unless it's a bot run" (after "remeber not to build while the player
is playtesting" and "Kill build", on a build started beside their release
playtest). While a `pbd-app` is open that the owner started, or the owner
says they are playtesting:
- no `cargo build`, `cargo test`, `cargo clippy` or `build-play`, at any
  priority, and no bot run;
- edits and write-ups go on, and the build waits. Say in the reply that it
  is waiting and what it holds;
- build when the owner says they are done or asks for one.

**No exceptions, enforced (owner, 2026-12-03):** "CARGO BUILD SHOULD BE
IMPOSSIBLE IF GAME IS RUNNING" (after a build beside a bot's game dropped it
to 14 fps). The bot's own game is no exception any more: close it, then build.
A `PreToolUse` hook (`.claude/hooks/no_build_while_game.py`, wired in
`.claude/settings.json`) refuses any `cargo build`, `test`, `clippy`, `check`,
`run` or `build-play` while `pbd-app.exe` is running.

## Build with `fast`, always; `--release` only for performance (owner, 2026-11-13)

**Standing instruction from the user:** "build with fast ALWAYS unless doing
performance runs", and "only use release for performance". Every build for
playing, play-testing, fixing, verifying or capturing a look is
`cargo build --profile fast -p pbd-app` (`target/fast/pbd-app.exe`, the
same profile `build-play.bat` uses). It is incremental and skips link-time
optimisation, so a small change rebuilds in seconds (about 10 s for a
comment edit, 20 s for a changed constant in `walking.rs`), where
`--release` takes 9-15 minutes.

**Tests and clippy too (owner, 2026-12-05):** "Always run with fast. Release
is only for perf". Every `cargo test`, `cargo clippy` and `cargo check` passes
`--profile fast`, so it reuses `target/fast`. Never the default `dev`
profile: it builds a second full copy into `target/debug` (52 GB on
2026-12-05, which filled the disk). No agent makes its own target directory
or worktree build.

`--release` (`build-play.bat --full`) is for performance work only:
`tools/perf_suite.py`, `--frame-log` numbers, benchmark reports and their
captures. When the owner wants to play, build `fast`, skip tests, clippy and
captures, and say when it is ready.

## A loading screen on boot (owner, 2026-11-12)

**Standing instruction from the user:** "You should have a loading screen to
prewarm/cache shaders", and on 2026-11-13, after a launch that opened on a
black window with a white bar: "startup screen is blank, there should be
loading screen". From the first frame the window shows, the game shows its
loading screen: never a black or blank window, and no unpainted strip. It
stays up while the world is prepared and every render pipeline the game will
use is compiled, and play starts only after that. A pipeline compiled after
`READY` (logged as `LATE_PIPELINE <label>`) is a bug to fix by adding it to the
prewarm. Every launch path keeps this: a normal start, `--load`, any render
scale or other player setting.

## What the owner means by "rain shadow" (owner, 2026-11-13)

**Standing definition from the user:** "rain shadow" is "everything
pertaining to the heavy volumetric rain fx": "the animated fx that runs in
the background of rain, it is the rain fog itself included". In the code
that is the rain volume, the full-screen rain pass and everything that feeds
it: the rain fog (haze), the animated streaks on its shells, its lighting
(sky, sun with the cascades' shafts, lamps, lightning) and its half-size
target and compose (`rain`, `rain_half`, `rain_compose` in `water.wgsl`;
`rain_needed` in `planet_water.rs`). It is not the near shower (the CPU
streak mesh in `weather.rs`), the wet ground, or the drops on the lens, which
the owner calls the rain drops.

The player's RAIN SHADOW setting (`player-settings` 8) turns all of it off,
and is off by default.

## The first game loop (owner, 2026-11-14)

**Standing direction from the user:** "so initial game loop will be:
crafting tools, fishing, farming, herding, cooking". That loop is what the
game is built toward first. The parts and where each stands:

1. **Crafting tools**: built (`tool-crafting`). The tools are made, not
   handed out, on the station and recipe mechanism of `farming-and-smelting`.
2. **Fishing**: built (`fishing-and-equipment`).
3. **Farming**: built (`farming-and-smelting`, with basic smelting).
   Seeds drop from grass and from wild plants ("we might need to combine env
   v2 in this first step"): the wild plants farming needs are pulled forward
   from environment v2's flora; the rest of environment v2 stays after the
   loop (recommendation taken, ask only with screenshots).
4. **Herding**: built (`animal-husbandry`).
5. **Cooking**: built (`cooking`): the campfire and its dishes.
6. **Starter missions**: built (`starter-missions`): a
   chain that walks a new player through the loop ("start a fcrafting
   table", make mining tools, make fishing rood, make axe, make fire... etc";
   "go fishing, catch x fish, cook x fish"; "farm x plants").

The owner, 2026-11-14: "try to do all of step 1 over the next 24 hours".
All of it is on `claude/phase-1` (2026-11-15), waiting to merge; none of
the phase-1 changes is archived until the owner has played it.

Each part feeds the next: crafted tools dig, fish and till; crops feed the
herd and the pot; the herd's eggs, milk and meat go in the pot too. Work on
the loop comes before the other drafted mockups (ships, stations, markets),
which wait for a request.

**After the loop (owner, 2026-11-14; "dont start this stuff yet"):**
- **Environment v2, an environmental overhaul**: advanced foliage and flora (M13), and an
  underwater overhaul (M25, `ocean-environments`).
- **Then the townsfolk** ("townsfolk comes after env v2"): NPCs (M5, `townsfolk`), missions, carpentry and
  house building (M6, M22, `player-building`), and logging ("add logging system
  to the game (in phase 3)": logs on a raft, or dropped in a river to float
  down it and stop where the water stops flowing; M34, `log-drives`).
  With them (owner, 2026-11-21: "Townsfolk: add reqs for trading, picking up
  custom missions, building roads ... and generate road segments between
  some towns", "doing missions and rtrading should get you money, so we need
  currency"): coins, a trader in every town, town missions from a board and
  its people, and sloped dirt and gravel roads, laid by the world between
  neighbouring towns (`townsfolk`, design 5 to 12). Started on the owner's
  word (2026-11-21): "People approved. Build.phase 3. Do it in parallel if
  you can".
  And (owner, 2026-11-22: "can you add a new mission tree for phase 3? this
  would be an entirely separate tree since phase 3 is mostly interacting
  with the town", "building roads shjould be like a way point system, where
  you have to mark road for pavving and then you walk up to blocks with
  gravel and pave it. to make gravel you need a grinder and mixer", "we also
  need to add basic carts to phase 3 as well, and horse carts too"): a town
  mission tree of its own (`town-missions-tree`), roads marked with survey
  stakes and paved with gravel from a grinder and a mixer (`townsfolk`
  design 39 to 41), and hand carts and horse carts, a quarter of their speed
  off the road (`land-transport` design 9 and 10), all built on
  `claude/phase-2-1`. With them (owner, 2026-11-23: "update horses -
  plodders like your carriage", "You should also be able to ride plodders
  as well"): a tamed plodder pulls the cart as the horse does, and a
  plodder or a horse can be ridden, pulled forward from phase 5's ridden
  horses (`land-transport` design).
  And (owner, 2026-11-23: "Make presets for houses and buildings too. I
  want the player to be able to design structures and build according to
  blue prints. That way we avoid the jankiness of free building. Buildings
  can be modified mid builds in the building planner too. Please mock this
  up so I can fine tune it. Add this requirement to.phase 3"): a building
  planner at a drafting table, house and building presets the player can
  edit and save as their own blueprints, set out in the world as a
  construction site built piece by piece from the pack, and changed in the
  planner mid-build (`building-planner`, mocked up in M6's Planner and Site
  tabs). Written up, not built.
- **Then multiplayer, phase 3b** (owner, 2026-11-18: "I think multiplayer
  should be 3b"): server authority over everything stored, the server
  mediating every interaction near or far, each client building its own LOD,
  and per-region checksums that make a client re-fetch a region that does not
  match (`multiplayer`). With it, a self-contained launcher per OS that keeps
  the game up to date from itch.io (owner: "as part of 3b is a self contained
  launcher that pulls the latest from itch io based on your OS", "this
  launcher should be responsible for keeping the game up to date always";
  `game-launcher`). No mockup yet.
- **Then town building, civil engineering and survival, phase 4** ("the after env v2, we'll
  down town building, civil engineerring"): towns built and grown on the grid (M15,
  M22), and the works between buildings (bridges and the like; roads come
  with the townsfolk); no mockup yet for the second. With them, power
  generation's first rungs, water and wind (M20; owner, 2026-11-21: "bump
  power gen to phase 4").
  **Phase 4 is two parts, worked on in parallel** (owner, 2026-11-26:
  "phase 4 is two parts that can be worked on in parallel: infrastructure
  and survival"):
  - **Infrastructure**: town building (`town-growth`, M15), town walls
    and wells in the building planner, and early power, mechanical only
    (owner, 2026-12-04: "Phase 4 only mechanical energy"):
    - windmills that grind food and face the wind;
    - water wheels;
    - wooden shafts and gearboxes that carry their turning to pumps,
      saws, grinders and belts;
    - no electricity (`early-power`, `early-automation`, M20 and M33).

    Before that day phase 4 also had water mills making hydro power for
    appliances on power lines; what a save already has of it keeps
    working. Civil works are dropped (owner, 2026-11-29: "I would get rid of
    civil works, just the ability to build those town walls would be
    nice, you can roll that into the ouse building/architecture system",
    and "make the wells part of the building planner too";
    `building-planner`, M6's Town walls tab). From the survey (owner,
    2026-11-29): aqueducts that carry water and items in little boats
    come in phase 4's automation ("Aquaducts too"); crops need water
    (`crop-water`); towns grow by missions to build houses for their
    people, never on their own ("my idea was to take on missions to build
    out hoses for people"); electric windmills come later with batteries
    ("wind isn't as reliable as water it will need battery to store
    power"); cooking, hot water and belts on electric power ("Power
    allows people to be able to cook food, run hot water, power conveyor
    belts") moved to phase 5 with electricity (2026-12-04);
  - **Survival**: below (`survival-mode`, `wildfire`, M39).
  Survival comes in phase 4 too (owner, 2026-11-22: "bump surivival to
  phase 4 s well"; first planned as 3c, 2026-11-18: "3c will add survival
  mode, falling from high places, dangeroous animals (we'll introduce
  predators), fighting with villagers, hunger, and oxygen - underwater can t
  breath, or in space"): a Survival mode per world beside today's calm
  Explorer, with health, fall damage, hunger, breath and suit air, hunting
  predators, townsfolk who fight back, tool wear, and a dropped pack on
  death (`survival-mode`).
  Started on the owner's word, 2026-11-26 ("start working on phase 4,
  we're gonna work on survival mode which will add new branch to starter
  missions to handle survival"), survival first. With it:
  - forest fires that can start in the dry season, and torches that light
    things and are put out by rain;
  - hunger and hunting, with spears, arrows, a hunting axe and swords;
  - stamina whose regen draws on food: regen below half costs less food,
    and pushing past the bar drains it slowly, eats food as it goes and
    costs more food to refill;
  - swimming costs stamina, and jumping and climbing cost a little;
  - breath under water, falls that hurt;
  - heat and cold as stress: heat needs more water, and heat stroke hurts
    and makes the player pass out; a straw drinks juice from a cactus;
  - a Survival branch of the starter missions.
  Being written up with a mockup (`survival-mode`); the game code waits
  on the write-up.
- **Then mass transportation** ("then after civil engineering, we'll get
  into mass transportation"): airships (M24), sea ships, sailing and
  navigation (M23, `steer-and-sail`), ridden horses and wagons, cars, and
  trains on their tracks (owner, 2026-11-21: "add cars and cars and carts,
  and horses and trains (and tracks) mockups to phase 5"; mocked up in M38,
  `land-transport`; the hand cart and the horse cart moved to phase 3 on
  2026-11-22, above), hiring
  workers to transport goods, and
  minecart track (M20, M28); basic conveyors and aqueducts come earlier, in
  phase 4's automation (owner, 2026-11-29). With it, coal and oil power,
  vehicles, appliances and basic computing (owner, 2026-11-29: "Mass
  transportation will introduce coal and oil power and we'll have all our
  vehicle, appliances, basic computing etc"). And electricity (owner,
  2026-12-04: "Move electromagnetic energy to phase 5. And the wires and
  pylons with it. Phase 5 will also deal with coal energy as well"):
  - dynamos on water mills;
  - wires, poles and pylons;
  - electric lamps, stoves, boilers, motors and fences;
  - coal power beside them.

  Steam and coal power came first, and are mechanical (owner, 2026-12-04:
  "next up train stations, train tracks, advancved smelting, steam power,
  and coal power", "implemenrt it", then "no electrical stuff yet, still
  mechanical, but steam adds a layer of efficiency to that which is
  dependent of water or wind"). Built on `claude/phase-2-1`
  (`steam-and-coal-power`), unit tested, waiting on the desktop playtest:
  - a steam boiler fired with wood, charcoal, coal or coke and water;
  - a steam engine beside it turning a shaft, with no river or wind;
  - the rolling mill and the advanced blast furnace run off a shaft;
  - electricity stays locked behind `phases.ron`, which still plays 4.

  Track, stations and steam trains came with them (the same words of the
  owner's, 2026-12-04: "next up train stations, train tracks"). Built on
  `claude/phase-2-1` (`land-transport` design 15 to 25), unit tested,
  waiting on the desktop playtest:
  - rail track laid cell by cell, with 60 degree bends and banked grades;
  - a tank engine, a coach and a wagon, driven on the boiler's fire and
    water, coupled and uncoupled;
  - a `station` preset in the building planner, lit by lantern blocks;
  - no switches, signals or anything electric. Cars and trucks still wait.

  The rest of the railway (owner, 2026-12-05: "Build the rest of train
  stuff"), on the same branch (`land-transport` design 26 to 37), unit
  tested, waiting on the desktop playtest:
  - three cars and no fourth (owner, 2026-12-05: "3 types of train cars:
    freight, passenger, locomotive", then "Tank engine is a better name
    sorry"): they read "Tank engine", "Freight car" and "Passenger car";
    their ids and saved records are unchanged;
  - the coal cart (owner, 2026-12-05: "Locomotives require a coal cart to
    shovel fuel into the loco"): a freight car coupled next to the engine,
    its hold the fuel, shovelled into the firebox from the footplate; with
    none the game says "Needs a coal cart" (the reading is a
    recommendation taken, ask only with screenshots);
  - two tracks whose ends meet join into one;
  - smoke from the chimney, a lamp that lights the ground at night, and
    the chuff, whistle, wheels and shovel sounds;
  - a Railway branch of the infrastructure missions;
  - the host's tracks and moving trains shown to a joined player, who may
    ride and no more (protocol 13; an older build cannot join);
  - the bed's banks reach the ground beside the track, and track is not
    laid through a tree or a cactus;
  - `--lay-rail <cells> <metres>` lays a track and the three cars for a
    capture still.
- **Then the age of flight and industry** ("after mass transit we'll get
  into age of flight and mass mining, oil, industrialization, advanced power
  generation"): aircraft (M24), mass mining, oil, industry and the power
  ladder past water and wind to coal and oil (M20, `industry-tiers`).
- **Then nuclear and rocketry** ("then after that we'll get into nuclear,
  and rocketry"): the fission plant (M20) and rockets to orbit (M21,
  `ship-tiers`).
- **Then finance and space stations** ("after 7 lets also add in finance and
  space stations exploration: stock market, space trading posts, and space
  casinos"): the stock market and trading posts (M12, M10) and the casinos
  (M11).
- **Then space exploration and colonization** ("after rocketry, we'll get
  into space exploration and colonization"): the system's other worlds (M1,
  M2, `interplanetary-travel`), space tourism ("in 9 , add in \"space
  tourism\""), and settling them (M10 stations and outposts).
- **Then exo-industry and advanced propulsion** ("after colonization, we'll
  do exo-industrialiozation + advanced rocket engines + particle colliders"):
  industry off the home planet (M20, M10), engines past chemical rockets
  (M21's fusion drives), space freighters ("9 should also include space
  freighers": M21's freighters, M12's markets), and particle colliders
  (M20's collider, the antimatter source).
- **Then antimatter and interstellar travel** ("then we'll do antimatterm
  interstellar travel"): antimatter as power and fuel (M20, M21's landers)
  and travel to other stars (M1, M2, `star-systems`).

None of these starts until the owner asks. The tracker's Roadmap section
lists every phase with its mockups; keep it in step with this list
("I'm just building a road map for the mockup tracker doc").

## Current priorities (owner, 2026-09-25)

In this order. Each is written up in `openspec/` before code, like everything
else here, and taken off this list when it lands.

1. **No pop-in (made a priority 2026-09-25).** Trees and terrain blocks
   dither-fade in and out; they never appear or vanish in one frame. The owner,
   on the merged build's recordings: "tree and terrain fade in / fade out
   dithering is not done, there's a hard cut transition". `detail-fade` is
   built, but in flight a third to a half of the detail landings skip their
   fade and pop.
   **A fade is a moment in time, never a place (owner, 2026-11-16):**
   "dithering should either stay or go, dont have it linger if the player
   isnt moving". A dither cross-fade starts when something crosses its
   distance, runs to the end over its fade time, and finishes. Nothing is
   drawn half-dithered for as long as it sits inside a distance band, and a
   still camera sees no dithered object once the fade time has passed.
2. **Cloud ghosting.** Clouds smear and ghost around objects in front of
   them. The history blend must never carry cloud across a silhouette.
3. **Clouds up close and flying through them.** They must look right near the
   camera and from inside a cloud, not only from a distance. Entering a cloud
   must not look glitchy: on the merged build the frame fills with white
   speckle and streaks at the moment of entry.
4. **Clouds blending with the atmosphere**, both at ground level and seen from
   space. Distant cloud must fade into the sky's haze at the horizon, taking
   the colour of the air between (the owner's reference photos: an ocean
   horizon, cumulus from an airliner, a sunset over a deck), not stand as a
   flat grey shell with a hard edge. Seen from high up, a cloud near the limb
   must not show a hard outline: on the merged build it is ringed with bright
   speckle. The hard edge seen from inside the layer (the owner's "ring",
   2026-09-26) was the march running out of steps, and is gone
   (`cloud-reach`). The grey far deck left in that frame is measured in
   `horizon-haze`: the horizon is as bright from the layer as from the
   ground, a flat haze colour greys everything, and the owner judges the
   deck on the cloud-hop flight next.
5. **The ground-to-space transition.** The planet fog and atmosphere change
   between the surface and space must not be jarring.
6. **Water:**
   - it looks foggy when it is dark out;
   - it should be a darker blue where it is deep.

Queued after those (owner, 2026-09-25):

7. **A live tuning page.** A local HTML page with sliders (the wet look first)
   that changes the running game. The config is a startup read today
   (`config.rs`), so this needs the game to reload `assets/config/*.ron` while
   running, plus a small local server that writes the file.

Standing measurement practice: frame time is judged with `--frame-log` and
`tools/frame_graph.py` (plus the `F3` in-game graph), in real-time windowed
runs, not in `--capture`, which steps the simulation in fixed steps.

**A change that can move frame time runs `tools/perf_suite.py` before it is
pushed**, on the `--release` build, with nothing else running (the suite
refuses while `cargo` or `rustc` runs). It flies and walks fixed scenarios
(`clouds`, `storm`, `far-side`, `walk`), and a comparison runs the old exe and
the new one interleaved in the same sitting (`--variant "before|<old exe>"
--variant after`), never against a number from another day. The report goes in
`docs/benchmarks/<date>-<name>/` in the same push; a regression past the
spread between repeat runs is fixed or argued in the write-up, not shipped
silently. The current baseline is `docs/benchmarks/2026-09-25-baseline/`.

**In a Claude Code cloud session, skip the full performance regression
(owner, 2026-09-26).** The cloud container has no GPU and renders on lavapipe,
so its frame times say nothing about the game's. Don't run `perf_suite.py`
there; say in the write-up and the PR that the frame cost was not measured.
The owner runs it on real hardware. Rendering and playtesting the change
in the game is no longer a cloud session's either (owner, 2026-11-27): see
"Cloud sessions implement and unit test; the desktop playtests".

**Keep the HTML report current (owner, 2026-09-25).** Every so often when a
benchmark is run - and always when a result changes the picture (a new
baseline, a regression, a cost that moved) - regenerate the page with
`tools/perf_report_html.py <run dir> --notes <report.md> --out
docs/benchmarks/<date>-<name>/report.html`, check it in, and republish the
artifact so the owner's link shows the latest: the baseline page is
https://claude.ai/artifact/EpH7ncfGEZwmVqZAj8AcJF (update it with that URL;
a new baseline may get its own page, linked from here). The `cloud-close-up`
before-and-after page is https://claude.ai/artifact/4wtXNsTG4Nn68HFD2zdprA.
The `detail-fade` one is https://claude.ai/artifact/CUbEJx9FTCEioPQeH7NzgJ.
The `town-frame-time` A/B (a town walk, main against the branch) is
https://claude.ai/artifact/6Fpf2J6CBj3frPuamobp7Z.
The `cloud-puffs` march-against-puffs page (an M4 Max Mac, not the desktop) is
https://claude.ai/artifact/TbBiyMCUrTo5WvFgxczBf7.
The `rain-shells` volume-against-shells page (the same Mac) is
https://claude.ai/artifact/HZCWkFZhP7wxVioP1F9iLf.
The `lighting-model` today-against-new page (the same Mac; the full
sitting of 2026-10-29, `docs/benchmarks/2026-10-29-lighting-full/`) is
https://claude.ai/artifact/1dJus67qTpusARH9NnwpDr.
The `puff-frustum-cull` + `wet-near-detail` before-and-after page (the same
Mac) is https://claude.ai/artifact/6NXGt8Hmkvh9ATpgCW1ACe.
The `lighting-model` cost on the desktop (RTX 3070; main before the merge,
the new model and `PBD_LIGHTING=today`, then by part and at night;
`docs/benchmarks/2026-11-12-lighting-model-clean/`, a quiet machine; the
2026-11-11 sitting it replaces was contaminated; plan in `lighting-perf`)
is https://claude.ai/artifact/15fKGPpXQhM5eUhvRCJg42.
The `lighting-perf` close (main's lighting, `f15a647`, against the branch
after 2.8's half-size reflections: every scenario inside 16.7 ms at p99;
`docs/benchmarks/2026-11-12-worst-case-60/`) is
https://claude.ai/artifact/X2DcwHBfAw6nzB9mQJp2sk.
The `lighting-perf` checkpoint (the desktop, main's `f15a647` against the
branch before it and the branch with frame latency 2 and the L8 fixes, every
scenario, at night, with vsync, and the slow frames classified;
`docs/benchmarks/2026-11-12-lighting-perf/`) is
https://claude.ai/artifact/V3wNXcyxuhppzGckaRWkAw.
The one-part-off breakdown (where the frame goes, the same Mac) is
https://claude.ai/artifact/X7epG3KF28YGpHq8KVcB3L.
The `cascade-perf` page (the owner's desert river cascade on the Mac: where
the frame goes, the same-picture cuts, and the A/B still owed on an unlocked
machine; `docs/benchmarks/2026-11-17-cascade-perf/`) is
https://claude.ai/artifact/7tt2bWmjsMv6dUNrXKxUHH.

## Hex size is fixed across every planet: the Tenebris gold standard

**Standing instruction from the user.** A cell is the same size on every body.
Digging a hex of dirt on one planet, flying to another and finding the hexes a
different size is the bug this rule exists to prevent - a cell is a unit of
material, and a unit that changes size between worlds is not a unit.

The definitive spec is `tenebris-rs`, and the gold standard is its **main
Tenebris planet** (radius 300 m at Goldberg level 7). Its other bodies are
prototype stage and are NOT the reference; Sequoia is still under development
and is not either. Measured off that body:

| Quantity | Value |
| --- | ---: |
| Tile width, mean (flat-to-flat, = centre-to-centre spacing) | **2.833 m** |
| Tile width across the sphere | 2.595 - 3.101 m |
| Cell height (one vertical layer) | **1.000 m** |

The range is geodesic distortion and is not a tolerance to spend: the dual of a
subdivided icosahedron varies about +/-9% around its mean at every level, so
that spread is the same shape on every body and cancels out of any comparison.

**Tile width follows from the radius and the level**, measured on the unit
sphere as `1.2087 * R / 2^L`. Holding it at the gold standard therefore locks
the two together:

```text
R = 300 m * 2^(L - 7)     ->   300, 600, 1200, 2400, 4800, 9600 m
```

So an authored body radius SHALL sit on that ladder, or the level that serves
it SHALL be chosen to land within the measured spread of 2.833 m. Do not author
a radius first and accept whatever tile size falls out - that is how a planet
ends up with cells six times the size of another's.

Do NOT port Tenebris's `subdivisions_for_radius` as the rule. It writes the
constant as 1.05 where the measured value is 1.2087, and it clamps the level at
7, so it silently stops holding the standard on any body large enough to need
more - which is exactly the case this repository cares about.

`planet::tile_widths` measures the shipped value and the startup log reports it;
a test pins it. When the scale moves, both move in the same commit.

## Architecture and authority

- Work in this repository's Rust workspace. `.reference/` contains read-only
  source snapshots, not runtime dependencies. Copy any required source or
  asset into this repository with provenance; never include files from the
  reference checkout in a build.
- `pbd-core` owns engine-independent rules, stable IDs, generation inputs,
  coordinate conversion, and flight policy. `pbd-app` adapts these rules to
  Bevy ECS and Avian. Rendering and platform APIs never become core dependencies.
- ECS entities represent bodies, ships, actors, and active chunks. Individual
  terrain voxels, face records, and cosmetic particles live in packed arrays
  or GPU buffers. Query only the components a system needs.
- Authoritative terrain and edits remain on the CPU. GPU geometry, visual
  light propagation, and particles are derived state. Do not require GPU
  readback for collision, mining, persistence, or multiplayer decisions.
- Use one authoritative implementation of a gameplay rule across single
  player and future multiplayer. Search before adding parallel functionality.
  If Rust/WGSL layouts or algorithms must agree, validate actual artifacts and
  their interface rather than two hand-written copies of an expected value.

## Non-negotiable world and flight invariants

- Planets, moons, and stations can use analytic on-rails orbits. Ships use
  local gravity falloff, Newtonian motion, configurable linear/angular limits,
  and inertial/rotational dampeners. Do not restore rocket patched conics,
  maneuver nodes, transfer-window requirements, or n-body ship simulation.
  **Lifted for rockets by the owner (survey G4 and G4a, 2026-11-22: "All of
  Tenebris: patched conics, sphere-of-influence hops and maneuver nodes").**
  `ship-tiers` (design, "Owner answers") is the plan; this clause is rewritten
  in the commit that builds it. Until then nothing in the game changes.
- Store system coordinates and orbital time as `f64`; render and simulate
  collision in bounded local `f32` frames. Subtract the origin before casting.
  Keep frame identity explicit in poses, velocities, persistence, and uploads.
- Free rotation is quaternion-backed. Rebase poses, interpolation history,
  physics state, and frame-relative velocities together at a tick boundary.
  Station passengers simulate in the station's local frame.
- **All position math stays in the floating origin (owner, 2026-11-17):** "it
  is extremely important to build this for a solar system scaled world".
  - Everything simulated (bodies, the walker, animals, fish, decks) is a
    local `f32` relative to the one `SimOrigin`, moved by its rebase (a
    `RebaseHook` for anything kept outside Avian).
  - Up, a radius and a planet point come only from the origin's methods,
    in `f64` before the cast; never `position.normalize()` or
    `position.length()` on a local or planet-centred `f32`.
  - A planet-centred `f32` is a query (a terrain column, a town wall),
    never a state that is stored or integrated.
  - A stored position (a save, a drop) is body-relative `f64`, a
    `WorldPos` with its frame named, converted at the boundary; save
    formats do not change for it.
  - `tests/origin_guard.rs` lists the converted files; a new simulation
    file goes on it.
- Start the desktop explorer in first-person walking mode on dry land. Player
  mouse look uses the current frame's raw displacement, with no camera easing,
  smoothing, interpolation delay, or dependence on ship angular response.
  Physical ship limits still apply independently. Terrain textures use nearest
  point sampling; do not replace it with linear filtering.
- Exiting a ship changes its occupancy, never its existence. Persist its ID,
  pose/frame, inventory, damage, and ownership so it remains boardable.
- A spherical hex world includes twelve pentagons. Use explicit 5/6 degree
  neighbor tables and shared edge ownership; do not fake a sphere by wrapping
  one flat axial grid. Topology/generator versions are part of saved world IDs.
- Airless bodies have no atmospheric sky, weather, or clouds. Life and biome
  rosters are explicit planet data; avoid accidental species/texture fallback
  across planets. Airless barren, frozen, and asteroid catalog worlds are lifeless.
- Water, atmosphere, terrain lighting, and their cameras use the same declared
  body-local frame. Test an offset planet as well as the origin planet.
- Every accepted world mutation enters the durable transaction path immediately.
  A queued write alone is not a durable save; acknowledge commitment only after
  the storage backend succeeds. Do not rely on save-on-exit or an autosave timer.
- The player is not the only author of change (owner, 2026-09-27): towns will
  grow and buildings will be abandoned on their own. Whoever makes a change, it
  takes the same durable path and names its author, and a change the world
  makes never overwrites the player's. What the seed and the rules decide
  (terrain, habitat) is derived and never saved. What is generated once and
  must then persist or change (sites, towns, landmarks, named zones) is a
  stored record. World time passes only while the world is played, not while
  the game is closed (owner, 2026-09-27). The design is
  `openspec/changes/world-persistence`, which is not built yet.

## Implementation and verification

- Keep modules focused, public contracts documented, tunable values in validated
  data with units, and one source for defaults. Missing values use explicit
  optional overrides; zero is a valid value, not an implicit fallback sentinel.
- Use readable WGSL files, explicit Rust/WGSL alignment, bounds checks, versioned
  chunk jobs, and finite-value guards. Publish complete geometry generations;
  handle capacity overflow without drawing partial data or writing out of bounds.
- Authoritative iteration/order must be stable. A hash map used only for keyed
  lookup is acceptable; never let randomized iteration order choose saved IDs,
  simulation outcomes, or replay hashes. GPU atomic ordering is not deterministic.
- Keep pixel-art sources as committed PNG assets with tile manifests. Follow
  the atlas dimensions and filtering rules in the art specification; generated
  imagery still needs seam, palette, transparency, and in-engine checks.
- Run `cargo fmt --all -- --check`, relevant tests, and appropriate Clippy checks.
  Validate WGSL and its actual pipelines when shader interfaces change. A parser
  check does not establish render-graph correctness or visual parity.
- Measure performance in reproducible release scenes, reporting hardware,
  resolution, scene seed, warm-up, percentiles, upload bytes, and memory. Do not
  describe an unmeasured design as a speedup. Keep a baseline binary for comparisons.
- Clearly distinguish implemented behavior, validated behavior, and proposed
  work in documentation. Visual tests supplement unit tests; unfinished visual
  verification is a stated limitation, not an inherited approval workflow.
