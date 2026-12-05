# Design: a video at every gate

## Context

See `proposal.md` for why. What the design has to work with (2026-09-27):

- **In the game:**
  - `--capture <png>` saves one frame through Bevy's `Screenshot` of the
    primary window after `--frames` steps. With `--fixed-dt` the steps are
    fixed.
  - `--route far-side|scenic|clouds` and `--tour` fly scripted paths.
  - `--walk`, `--dig`, `--place`, `--torch`, `--time`, `--day`, `--spawn`,
    `--yaw` and `--pitch` set up the scenes the captures use.
- **On the owner's machine:** the `obs-record` skill launches the game, starts
  on an output line, stops on another or after a duration, and writes an MP4
  and a contact sheet at the window's full size. It recorded the far-side
  flight, 98 s at 60 fps (`docs/handoff-flight-recording.md`).
- **In a cloud session:**
  - there is no GPU, so the game renders on lavapipe and frame times mean
    nothing (CLAUDE.md);
  - there is no OBS and no system ffmpeg;
  - Playwright's ffmpeg (`/opt/pw-browsers/ffmpeg-1011/ffmpeg-linux`) is
    built to read JPEG frames from a pipe and write VP8 WebM or PNG, and
    nothing else;
  - Python has PIL, and Node has Playwright, which can record a page as
    video.
- **The mockups** (`docs/mockups/*.html`) already have scripted walks run in
  headless Chromium by the tests that measured the towns' stairs.

## Goals / Non-Goals

**Goals:**
- One shot list per gate, played unattended, recorded in the cloud and on the
  owner's machine alike.
- A video that tells the owner what each moment is showing and which
  requirement it proves.
- Honest labelling: a fixed-step recording shows looks, not smoothness.

**Non-Goals:**
- **A replay system, or recording a player's own play.** A showcase is
  scripted.
- **Audio.** The game has none worth recording yet.
- **Committing videos to git.**
- **Replacing `obs-record`.** It stays the real-time recorder, and this change
  only gives it a showcase to record.

## Decisions

**1. A shot list is data, and reuses the rigs the game has.**
- `assets/showcase/<name>.ron` is a list of shots. Each has:
  - `at`: a spawn, a walk from a point along a heading, or a named route;
  - `time`: a clock time plus a rate, so dusk can pass in ten seconds;
  - `camera`: held, panned or orbited, in degrees a second;
  - `actions`: at given seconds, one of place, dig, open, age the world, or
    board;
  - `seconds`: the shot's length;
  - `caption`.
- The player walks through the same systems the `--walk`, `--route` and
  `--tour` flags drive, and an action goes through the same input path a
  player's would. So a showcase shows the real game, not a staged one.
- A shot list names the requirement each shot demonstrates, which the gate
  page prints.

**2. `--record` takes every frame at a fixed step, through the capture path.**
- `--record <dir>` implies `--fixed-dt` at the recording's frame rate
  (default 30). It takes a `Screenshot` of every frame and writes
  `<dir>/000001.png` and on.
- The next frame waits for the previous screenshot's readback, so no frame is
  dropped, however slow lavapipe is.
- The showcase prints `SHOWCASE_START <name>` and `SHOWCASE_END <name>`, which
  are also what `obs-record` starts and stops on.
- The default size is 1280 × 720, and it can be changed. The cost per frame on
  lavapipe is measured by task 1.2. If a three-minute showcase takes over an
  hour, the cloud default drops to 960 × 540 at 24 fps, and the owner's
  recording keeps full size.

**3. `tools/make_video.py` encodes with whatever ffmpeg is present.**
- In the cloud, it reads the PNGs with PIL, writes JPEG to Playwright's
  ffmpeg through a pipe, and gets VP8 WebM.
- Elsewhere it uses imageio-ffmpeg or a system ffmpeg for H.264 MP4, as
  `obs-record` does.
- It writes a contact sheet of one frame per shot, captioned with the shot's
  number and start time.
- It refuses a directory whose frame count does not match the showcase's
  length, so a recording that stopped early is not published as whole.

**4. Mockups are recorded by Playwright.**
- `tools/mockup_video.js <page> <walk.json> <out.webm>` opens the mockup in
  headless Chromium with video recording on, and plays a walk: key presses,
  mouse drags and waits, the same form the stair tests use. It then saves the
  WebM.
- The towns mockup's walks are the first walk files, so the pipeline is
  proven on work that is already done.

**5. A gate page per step.**
- `tools/gate_page.py` builds one HTML page from the shot list, the video,
  the contact sheet and the render label.
- It is published as an artifact, with the video as a file published beside
  it (under the 15 MB a published file may be). A longer showcase is split at
  shot boundaries.
- The PR and the roadmap page link it.
- The contact sheet and the shot list are committed under
  `docs/screenshots/<change>/`. The video is not.

**6. The prototype beside the game.** The owner: "when you do the videos,
post the prototype too so I can compare/contrast stuff".
- A shot list names each shot's place by the names the mockup uses (the inn
  stair, the keep's newel, the harbour gangplank), with a heading and a time
  of day. The mockup's walk file for the same shot uses the same name, which
  is the mockup's `GOTO` list, so the two start in the same spot.
- The mockup is on a flat grid and the game is on the sphere, so the shots
  match by place and heading, not by coordinates.
- `tools/make_video.py --beside <prototype frames>` composes the two
  sequences into one frame, prototype left and game right, each labelled
  across the top. Where one is shorter, its last frame holds.
- A shot with no counterpart in a mockup (the map's live layer, a flight
  from orbit) plays alone and is marked "no prototype".

**7. Which recording is the gate's.**
- In a cloud session, the fixed-step recording is made and published, and
  labelled "rendered at a fixed step without a GPU".
- Where smoothness is the point (the no-pop-in fade, a flight into a town),
  the gate also asks the owner to run `obs-record` on the same showcase. The
  gate is not passed on the cloud video alone.

**7. Gameplay demos are played, and technical demos are one video (owner, 2026-11-15).**
The owner, on the first batch of phase 1 and 2 clips, which were scripted
scene setups filmed with a slow pan: *"demos for gameplay needs to be
incontext of gameplay, not just stills of UI"*, and *"demos of technical
stuff, should be consoliotdated"*.

- **A gameplay showcase plays the game.** The walker moves, looks and acts
  through the player's own input path: the same key and button handling,
  the aim ray, the hotbar, the panels opened by their keys, and the clicks on
  a panel's recipe. Every step of the loop is something done, not a state
  set:
  - walking up to a tree and chopping it;
  - gathering, crafting at the bench, placing the bench;
  - casting, waiting for the bite, reeling and landing;
  - tilling, sowing, waiting for the crop on a sped-up clock, harvesting;
  - feeding to tame, building a pen, collecting;
  - lighting the campfire, cooking and eating;
  - the mission line ticking off as it goes.

  A panel shows only while the player uses it. No panel is opened onto a
  posed scene, and nothing is placed by a capture instrument. Clock speed-ups
  are allowed and captioned ("3 days later").
- **The bot plays toward a goal** (owner: "gameplay should be a bot playing
  the game and showing the interactions, have goal and bot should be
  accomplishing a goal"). A gameplay showcase opens by stating its goal,
  such as "finish the starter missions", and ends when the goal is met, with
  the missions' own completion lines as the proof. The technical video is a
  montage (owner: "tech demos show technical things, in montages").
- **Phase 1 is one continuous run:** a new world, through the loop, in
  sections with captions. Its sections can also be cut as clips.
- **Technical features go in one consolidated video per phase,** shot after
  shot with a caption each, for example "Water flows by Luanti's rule;
  sources renew", "High and low tide on one beach" or "Trees by biome",
  instead of one file per feature.
- **Water waits.** The owner: *"I'd hold off on the water stuff until the
  lerp work is done"*. The water shots (flow, falls, river, flooding, tides)
  are filmed after `water-flow` design "Smooth water between ticks" is in the
  game.
- **Recording.** The capture rig's debug readout is off in a showcase. Audio
  is recorded where the platform allows, and a silent video says so.

## Risks / Trade-offs

- [lavapipe is slow enough that a three-minute recording takes hours] →
  Measured first (task 1.2). The fallback is a smaller frame, a lower rate,
  and shorter showcases split per shot group.
- [A fixed-step recording hides a hitch that real time would show] → That is
  why it is labelled, and why the pacing gates ask for the owner's OBS
  recording too.
- [Playwright's ffmpeg changes with a Playwright update] → `make_video.py`
  asks the binary what it can encode, and says clearly when it cannot, rather
  than writing a broken file.
- [Videos published only as artifacts could be lost] → The shot list and the
  scripts are committed, so any gate's video can be remade from its commit.

## Migration Plan

- There is no save or format change. The flags are new, and `--capture` and
  its callers are unchanged.
- Rollback is the previous build. The shot lists stay as data that nothing
  reads.

## The bot's thinking, live (owner, 2026-12-04: "would be nice to see what the bot is thinking")

A developer readout of the showcase bot, never the game's text (`//! locale: dev`):
- **In the console** of a showcase run (the window the fast build opens, blank until now): a
  readout redrawn about three times a second, written to the console itself (`CONOUT$`), so
  the log the run redirects to a file is untouched. It shows:
  - the shot, the act, its phase and how long each has run;
  - the queued acts;
  - the aim and its distance;
  - the F prompt and the tool in hand;
  - the stuck watch (metres moved in the last five seconds, and any get-out step running);
  - the last ten decisions (acts begun, done or failed, replans, dumps).
- **In the game**, a small corner panel with the same lines, toggled with F7. It is planned,
  not built.
- **Site acts.** A Site or Basin act is outside the stuck watch, because digging the pit is on
  purpose. It gets its own watch instead: 90 s on one piece and it replans from where it
  stands. Standing in a piece's own cell (F offers nothing from inside) steps off it first.
