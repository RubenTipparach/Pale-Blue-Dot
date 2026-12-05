# Design: ship tiers

Everything here is proposed. Numbers are the mockup's and are recommendations
to tune, not measurements of the game, except where a line says it was
measured (the ascent figures were measured by flying the mockup's integrator,
which uses the game's 25 m/s^2, Tenebris's 4,800 m radius and a semi-implicit
Euler step like the game's).

## 1. What Tenebris does

Read from `C:\Users\santi\repos\tenebris\tenebris-rs\crates\tenebris-core`
(2026-11-12); the TypeScript original has no orbital mechanics, only a gravity
well round the nearest planet (`src/config/RocketConfig.ts`).

| Part | What it does | Where |
| --- | --- | --- |
| Bodies | Circular rails (radius, period, phase, inclination), moons relative to their parent; a closed-form function of the clock, no n-body. For physics the bodies are **parked** at t = 0; the rails only move the sky. | `orbit.rs` 1-7, 52-70, 229-253; `planet.rs` 689-693; `nav.rs` 8-9 |
| Ship motion | Newtonian, semi-implicit Euler: thrust along the nose, then gravity, then position. Gravity is `orbital_gravity_at`: true inverse-square from every body (scaled so each matches its surface gravity at 25 m/s^2 a g) plus the star, uncapped. | `planet.rs` 886-936; `player_ctrl.rs` 1895-1918 |
| Prediction | **Patched conics.** `Conic::from_state` from the eccentricity vector, Kepler's equation by Newton's method; the sphere of influence is whichever body pulls hardest; 256 coarse steps find SOI crossings, up to 5 hops over 7,200 s; drawn as 768-segment polylines with Ap/Pe ticks. | `nav.rs` 32-59, 101-164, 226-310, 418-503; `nav_ui.rs` 876-945 |
| Maneuver nodes | **Yes.** Click the path to place one; prograde, normal and radial handles; post-burn orbit drawn in purple; need/have delta-v from the rocket equation. | `nav.rs` 509-568; `nav_ui.rs` 519-520, 702-782 |
| Autopilot | Attitude hold only (KSP's SAS): prograde/retrograde, normal, radial, target, node, kill rotation. Nothing flies a burn for you. | `nav.rs` 575-660; `nav_ui.rs` 259-312 |
| HUD | `orbit [Body]  Ap N m  Pe N m  T N s` in cyan when bound, `ESCAPE` in orange; navball; 12 px monospace. Colours: bound cyan (0.35, 0.9, 0.95), escape orange (0.95, 0.6, 0.25), post-burn purple (0.72, 0.38, 0.95), target pink (0.98, 0.35, 0.75), station track green (0.4, 0.8, 0.6). | `nav_ui.rs` 58-104, 1940-1997 |

So Tenebris is not on-rails for ships: it integrates them in an n-body *field*
(bodies fixed, pull summed) and then draws a second, analytic model (conics) of
where they will go. The mockup's tab 2 borrows its readout format and colours.

## 2. The decision: how chemical rockets meet orbits (survey G4)

| | A. Keep the invariant | **B. Orbital field, no nodes (recommended)** | C. All of Tenebris |
| --- | --- | --- | --- |
| Rocket's field | Today's anchor band | Inverse-square from every body + star | Same as B |
| Orbits | Inside 1.8 R only; they rosette | Any height; ellipses close | Same as B |
| Prediction line | Integrated forward | Integrated forward | Kepler conics, SOI hops |
| Maneuver nodes | No | No (the nav computer plans, tier 2) | Yes |
| Moon at 26 km | Straight coast | Hohmann arc, 4 min 22 s | Same as B |
| CLAUDE.md | Unchanged | One clause changes | Most of the clause goes |

Why B: the owner wants Tenebris's orbital play. What the invariant was written
against is a second model of motion that has to agree with the integrator (the
conic solver) and a planning UI that turns flying into bookkeeping (nodes,
windows). B keeps the physics and leaves both out: the drawn path *is* the
integrator run ahead, so it cannot disagree with what the ship does, and the
plan is to fly by the line. The nav computer at tier 2 is the planner, which
fits the owner's own "navigation computers plot courses".

What B changes in the invariant, as proposed wording (applied only if chosen,
in the commit that builds it):

> Assisted ships, hover and walkers use the bounded anchor field. Rockets use
> the orbital field: inverse-square pull from every on-rails body and the star,
> integrated Newtonian, with the predicted path drawn by integrating the same
> field forward. Do not restore patched conics, maneuver nodes, transfer-window
> requirements, or ship-to-ship gravity.

Consequences of B that are part of the plan:

- **Rails must agree with the field.** A moon's rail speed must equal circular
  speed in its parent's inverse-square field, or a ship parked in the moon's
  orbit drifts off it. Lantern at 26 km round Tenebris (mu = 25 x 4800^2 =
  5.76e8 m^3/s^2) circles in 18.2 minutes at 149 m/s. The planets mockup's
  Lantern period has to follow, as a new generator-independent body version
  (bodies' rails are not terrain, but a save names its system's layout, so the
  rail change is versioned like everything a save depends on).
- **The star barely matters at this scale.** With planets on 3 to 7 m/s rails
  (travel.html), the star's pull at 300 km is about 3e-5 m/s^2: over an
  11-minute coast it bends a path by tens of metres. Arcs happen round a body
  and its moons; between planets a chemical trip is a climb out on a curl and a
  near-straight coast. The mockup shows this honestly (tab 3, "To Verdance").
  Making interplanetary chemical trips into big arcs would need the planets on
  fast rails, which travel.html and planets.html deliberately avoided.
- **Prediction is cheap.** 0.5 s steps for 6,000 steps covers one low orbit
  (114 s) many times over; the mockup recomputes it every 3 s of sim time.
  Determinism: the same Euler step and the same rail functions; the line is a
  preview, never saved.

Until G4 is answered, the plan and the spec deltas are written for B and
marked provisional. Picking A drops the orbital-field tasks and the flight
delta; picking C adds a conic solver and nodes and removes most of the clause.

## 3. The hex VAB

- **The grid.** Axial hex cells (the ground lattice: pointy along z,
  2.833 m flat to flat) and integer layers 1 m tall. The rocket's core column
  is cell (0, 0), and the grid reaches **four rings** out from it (the owner,
  2026-11-12: "Allow larger rockets with more leg room to walk around in.
  (3-4 radius? Blocks)"). Ring 1 makes a cluster 3 cells (8.5 m) across,
  ring 3 one 7 cells (19.8 m) across, ring 4 one 9 cells (25.5 m) across:
  61 cells a layer. A layer is edited as a hex disc in plan, as the drydock's
  builder does, with the stack drawn beside it in profile.
- **Room inside.** Rockets past ring 1 have room to walk. Interior parts,
  one cell each: **crew deck** (a floor on the cell's top, walkable),
  **cabin** (berths and a window), **ladder** (between decks, through the
  floor), **hatch** (an outer door and its gangway), **airlock**, and
  **hull** (an outer wall cell, sealed). A walkable floor has two clear
  layers above it, as in the drydock and the town's houses; a storey is three
  layers. The checks add: the command pod can be walked to from the hatch,
  and every crew deck is reached by a ladder. A walker stands on the decks in
  the rocket's frame, as on the cog's deck, on the pad and in flight.
- **As the mockup builds it** (recommendations taken, ask only with
  screenshots): interior masses deck 0.15 t, cabin 0.4, ladder 0.05, hatch
  0.3, airlock 0.5, hull 0.15; a hatch or airlock is two layers tall,
  standing on a deck, and a cabin counts as headroom where a hull wall does
  not; the core's decoupler splits its whole layer, and decouplers elsewhere
  on that layer only draw the separation ring. A stack holds together when
  every cell touches the core column through other cells. Presets: Small
  hop, First orbit, Too heavy, Lantern lander, Crew rocket (ring 2, two
  decks), Heavy lifter (ring 3, cargo deck, airlock), Colony lander (ring 4,
  752 cells, three decks, fifteen cabins; its upper stage lands on a light
  world like Lantern, not Tenebris) and Antimatter lander.
- **Parts, one cell each** (mockup numbers; tonnes, kN, m/s):

  | Part | Where | Mass | Propellant | Thrust | Exhaust |
  | --- | --- | ---: | ---: | ---: | ---: |
  | Command pod | core, top | 1.3 | | | |
  | Fuel tank | any | 0.4 | 4.2 | | |
  | Chemical engine | any | 1.0 | | 520 | 600 |
  | Nuclear thermal engine | any | 2.6 | | 220 | 1,500 |
  | Decoupler | core | 0.25 | | | |
  | Solid booster (a cell) | ring | 0.35 | 2.4 | 200 | 480 |
  | Fin | ring | 0.08 | | | |
  | Landing legs | ring, bottom | 0.15 | | | |

  Exhaust speeds are the world's scale, not Earth's: low orbit here is
  316 m/s, so a 3 km/s engine would make staging pointless. Measured on the
  mockup's flights, low orbit costs **535 m/s** in the orbital field and
  **574 m/s** in the anchor band with this gravity turn (straight up to 40 m,
  nose over with the square root of altitude, cut when the predicted Ap
  reaches 960 m, circularise at Ap).
- **Rules.** The core stacks straight up, pod on top, no gaps. A ring cell sits
  beside a core cell of its layer or on a ring cell below. An engine's nozzle
  needs the cell under it empty, or a decoupler (core), or the pad. Symmetry
  copies a ring placement round the stack 1, 2, 3 or 6 times.
- **Staging.** Decouplers in the core column split the stack; a decoupler goes
  with the stage below it. A stage's tanks feed its liquid engines; its solid
  boosters burn alongside them and drop when spent; then the stage drops at
  its decoupler. Per stage: mass at ignition (everything above included),
  thrust, TWR against a chosen body, burn time and delta-v
  (`ve ln(m0/m1)`, with a thrust-weighted exhaust speed while boosters burn).
- **TWR is the gate.** A first stage under 1.0 against the launch body cannot
  leave the pad; the launch preview shakes on the pad and says so. The mockup's
  "Too heavy" preset is 0.55.
- **One grid for all ships.** `ship-crafting.html`'s module grid moves onto the
  same hex cells and becomes the tier-2 ship builder (recommendation taken).
  The VAB builds only hex stacks, as the owner said.

## 4. Tier 1 in flight

A launched stack is a rocket: thrust along its nose, no dampeners (it has no
RCS authority to null drift at orbital speed), attitude hold with Tenebris's
SAS modes, and the HUD line `orbit [Tenebris]  Ap  Pe  T`. Burns are flown
by hand against the predicted line (cyan bound, orange escape or impact).
Re-entry is the pod's heat shield; spent stages break up and are not saved
(recommendation taken).

Tier 1 reaches: low orbit (535 m/s), Lantern's orbit on a Hohmann arc
(+88 m/s out, +52 m/s capture), Lantern's surface (+110 m/s), and home.

## 5. Tier 2: fusion

- **Drive:** 400 kN at 8 km/s exhaust; 20 m/s^2 on a 20 t ship. It cannot lift
  its own weight at 1 g and its exhaust would cook a pad, so fusion ships live
  in orbit and at stations; they are built at a station yard on the hex grid.
- **Nav computer.** Given a destination (a body's orbit, a station, a ship) it
  solves for the departure direction that meets the target's rail position at
  arrival (rails are closed-form, so the meeting point is exact), then plots
  burn, flip and brake with times and delta-v, and flies it on a key. To
  Lantern: 1 min 4 s and 1.27 km/s against the chemical arc's 4 min 22 s and
  140 m/s. To Verdance (200 km on the day shown): 3 min 20 s and 4.0 km/s
  against about 11 minutes and 434 m/s. travel.html's transit drive is this.
- **Freighters.** A route is a stored record: a freighter's ID, its stops, what
  it loads and unloads, a schedule. Near a player the freighter flies its
  course in the world; away from every player it moves along the same course
  on rails (closed-form in time), so it is where the course says when someone
  arrives. Loading and unloading are world mutations through the durable save
  path, authored by the freighter, and never take from a player's own store
  (CLAUDE.md, "The player is not the only author of change"). World time runs
  only while the world is played.
- **Landers.** Hex-stack rockets with legs that lift to low orbit and come
  down again. The mockup's: chemical engine, three tanks, pod, three legs;
  16.6 t, TWR 1.26, 860 m/s: up on one tankful, refuelled in orbit for the
  powered landing. travel.html's free hover compensation is a lander feature
  from this tier on, never a tier-1 rocket's.

## 6. Tier 3: antimatter

- **Landers anywhere.** An antimatter core (1,000 kN, 60 km/s exhaust, 1.0 t;
  the mockup's four-core lander makes 55 km/s at a TWR of 3.3) gives about
  60 km/s of delta-v at a TWR of
  3 at 1 g: a lander flies surface to surface (Tenebris to Cinder, 5 min 10 s,
  9.8 km/s) with no orbit stop.
- **No warp.** The owner, 2026-11-12: "Let's not do warp." There are no
  starships, no warp ring and no other star systems; antimatter is the top
  tier, and its landers reach anywhere in the one system.

## 7. The power ladder (industry.html)

| Tier | Power that unlocks it | Fuel it burns |
| --- | --- | --- |
| Before (Kestrel, Tern, Loon) | none | none in the air |
| 1. Chemical, nuclear thermal | coal to fission (the late reactor) | propellant from the refinery; fuel rods for the NTR |
| 2. Fusion | a fusion plant | fusion pellets |
| 3. Antimatter | the collider | antimatter cells |

The industry mockup is being drawn in parallel; its fusion and antimatter
rungs are named here from its icon set and are its to define. This change
only says which tier each rung unlocks.

## 8. Where the existing craft sit

- **Kestrel** (tilt-rotor), **Tern** (sail), **Loon** (canoe): the craft before
  the tiers. Assisted flight and the sea, built now (`openspec/specs/player/vehicles`).
  None reaches space; all stay useful. The Kestrel parks by the pad in tab 1.
- **ship-crafting.html** modules (cockpit, thrusters, lift jets, gyros,
  reactor): the tier-2 builder's parts, moved onto hex cells; their
  `FlightLimits` formulas carry over for assisted ships.

## 9. Decisions

- **G4 (asked, with tab 2 and tab 3 screenshots):** A, B or C above.
  Recommended B; built as B until answered.
- One build grid, hex cells for every ship: recommendation taken (ask only
  with screenshots).
- World-scale exhaust speeds (600 / 480 / 1,500 / 8,000 / 60,000 m/s):
  recommendation taken (ask only with screenshots).
- Spent stages break up and are not saved: recommendation taken (ask only with
  screenshots).
- Freighters on rails away from players, flown near them: recommendation taken
  (ask only with screenshots).
- Starships and warp: dropped by the owner ("Let's not do warp").
- The assembly grid four rings out, with crew decks inside: the owner's ask
  ("3-4 radius? Blocks"); four rings taken, the larger of the two.

## 10. Measured for this write-up

The mockup's ascent integrator (25 m/s^2 at 1 g, R 4,800 m, 0.05 s Euler
steps), flown with each example stack:

| Stack | Field | Result | Time | Delta-v to orbit |
| --- | --- | --- | ---: | ---: |
| First orbit (3 boosters, chemical core, NTR upper) | orbital (B) | orbit | 23 s | 535 m/s |
| First orbit | anchor (A) | orbit | 22 s | 574 m/s |
| Lantern lander | orbital (B) | orbit | 26 s | 539 m/s |
| Single stage (532 m/s) | orbital (B) | orbit, 0 left | 15 s | 532 m/s |
| Single stage | anchor (A) | out of fuel | | |
| Too heavy (TWR 0.55) | either | does not leave the pad | | |

This is a mockup's integrator, not the game's; the game's own numbers are a
task.

## 11. 2026-11-14: a bigger launch field, a test moon, and a node planner

The owner, 2026-11-14, verbatim:

> update the rocket sim to have a larger ground area, and maybe a small planet
> to test orbit transitions around, and a solar system with navigation nodes to
> plot flight paths and rocket burns

The same day the home star was renamed from Halcyon to **Aubade** across the
mockups; this page follows (the other planet names stay).

Three additions to the mockup, all mockup-only. No game code changes with them
(CLAUDE.md, "Write it up before touching code").

### 11.1 The launch field

Today the assembly building's pad sits on 44 rings of hex columns (about
125 m out) and the rest is fog. A hop has nowhere to go, and a landing off the
pad lands on nothing in particular.

- **Near ground, the game's cells:** 80 rings of 2.833 m columns with 1 m
  layers round the pad (about 227 m out, 19,441 cells), the terrain atlas's
  fields sheet, rolling a few layers from 60 m out, the mountains sheet where
  a column stands 12 layers or more.
- **Far ground, a cheap LOD ring:** the same height function sampled on hex
  cells twelve times wider (34 m), from 200 m out to 2.4 km, in 1 m layers,
  drawn as one mesh with the same atlas tiles and sunk 1.3 m where it
  overlaps the near ring so the near cells always win. This is what the game
  would do with a far-terrain tier; the near ring is the real thing.
- **Somewhere to go:** a second pad, **Pad B**, a stone disc 190 m from the
  launch pad with its own rim lamps and a beacon, for a hop and a landing on
  the gimballed launch preview. The flight preview now lands on the ground
  under it (the column it comes down on), not on a flat plane at the pad's
  height, and calls it landed under 8 m/s, as before.
- **Walk the field:** a fourth view, *Walk*, puts a walker on the ground by
  the gantry: WASD (or the on-screen keys) at 4.5 m/s, Shift to run at 9,
  stepping up one 1 m layer and down any, mouse look from the raw drag. A
  *Go to Pad B* button moves the walker there. Driving is not drawn: there is
  no ground vehicle in this mockup yet, and the Kestrel stays parked.
- Night is lit as before: the pads' rim lamps, the masts, the hall door, the
  gantry, Pad B's ring and beacon; the moon dim. Fog is pushed out to 2.2 km by
  day so the far ring reads; at night the dark does the hiding.

Recommendations taken (ask only with screenshots): the near ring's size, the
far ring's 12x cell, Pad B's distance.

### 11.2 Taper, a test moon

Named Taper, a thin candle, beside Lantern. It was first drafted as Wick; the
star-systems change gave that name to a Tallow-system world the same day, so
this moon took another (recommendation taken, ask only with screenshots).

A small body close to home, to practise every orbit transition in one sitting:
launch, low orbit, transfer, capture, land, lift off, return.

| | Taper |
| --- | --- |
| Radius | **600 m**, Goldberg level 8 (on the ladder: 300 m x 2^(8-7); tile 1.2087 x 600 / 256 = 2.833 m) |
| Surface gravity | 0.4 g = 10 m/s^2 (mu = 10 x 600^2 = 3.6e6 m^3/s^2) |
| Orbit | circular, 16 km from Tenebris's centre, in Lantern's plane; rail speed = circular speed in Tenebris's field, 189.7 m/s, period 8 min 50 s |
| Hill sphere | 16 km x (3.6e6 / (3 x 5.76e8))^(1/3) = 2.04 km |
| Low orbit | 150 m up (r 750 m, 0.37 of the Hill radius), 69 m/s, period 68 s |
| Air, life | none: airless, no sky, weather or clouds, lifeless (CLAUDE.md), the asteroid rubble sheet |

First drawn at 14 km and 0.3 g with a 240 m low orbit; measured, every orbit
there was pumped into the ground by Tenebris's tide within a few turns (it
sat at half Taper's Hill radius), so Taper moved out to 16 km and up to 0.4 g,
and its low orbit down to 150 m, where a round orbit lasts. Hohmann by hand,
low orbit (5,760 m) to 16 km: +66 m/s out, then about 40 m/s to capture. The
flown numbers are in 11.5. Taper is mockup data, not a body in the planets mockup:
whether the game gets a Taper is the planets change's to decide
(recommendation taken: shown here as a practice moon; ask only with
screenshots).

### 11.3 The planner: a solar system with navigation nodes

A fifth tab, **Planner**, one 3D view (CLAUDE.md, "One 3D view at a time").

- **One field, every body.** The ship is integrated in the inverse-square
  pull of every body on its rails: Aubade, Ochre, Tenebris
  (with Lantern and Taper), Verdance, Pebble, Amber (with Cinder and Rime),
  from the planets mockup's distances and surface gravities (`planets.html`).
  Rails are circular and agree with the field: each body's angular speed is
  circular speed round its parent, so a ship parked in a moon's orbit stays
  in it (design 2). Aubade's mu is the one that gives Tenebris's 100-day
  year at 300 km: 1.28e7 m^3/s^2.
- **The ship's frame (found while building, recommendation taken).** The
  rails know only their parents: Taper's rail follows Tenebris, never Amber.
  A ship that felt every body's full pull in a fixed frame was dragged off a
  Taper orbit by Amber's 0.03 m/s^2 at Tenebris (measured: a circular orbit
  round Taper hit the ground inside two turns, prograde or retrograde). So the
  ship is integrated in the frame of the body it is round (the planet that
  pulls hardest, or one of its moons whose Hill sphere it is in), and that
  frame rides the body's rail: the body's own pull, plus every other body's
  tide (its pull on the ship less its pull on the frame body), plus the
  rail's acceleration. This is the bounded local frame CLAUDE.md already asks
  for, applied to gravity. It is still one integrator and one summed field;
  no conic is solved and no trajectory is patched; at the edge between frames
  the force changes by the difference in tides (a few hundredths of a
  m/s^2), the path does not jump. Under B the game's orbital field has the
  same problem and wants the same answer (task 3.1).
- **Two scopes, one simulation.** *Tenebris and Taper* frames home, its
  moons and the ship at 1 km a unit; *Aubade system* frames the whole system
  to scale, the bodies marked with dots and names. Both are the same world
  and the same integration; the scope only moves the camera. The scene is
  rebased on the focused body every frame (f64 positions in the page, the
  origin subtracted before they go to the GPU).
- **The predicted line is the flight run forward.** The same semi-implicit
  Euler step the ship flies, with the same step rule (a fiftieth of the local
  orbital timescale, sqrt(r^3/mu), of the nearest body, 0.05 to 30 s), so
  a coasting ship flies exactly along its line. No conic solver and no
  spheres of influence. The line is drawn in the frame of the focused body:
  each point minus where that body is at that point's time. Focus Taper and an
  orbit round Taper draws as a closed loop; focus Tenebris and the same orbit
  is a curl along Taper's rail. Cyan bound, orange escape or impact, purple
  after a node (Tenebris's colours). Ap, Pe and T in the HUD are read off the
  line, round whichever body's Hill sphere the ship is in.
- **Encounters.** For each body the line passes within three Hill radii of,
  the closest point is marked on the line and the body's ghost is drawn where
  it will be then, with the closest distance and the time to it.
- **Maneuver nodes.** Click the line to place a node at that point. Its gizmo
  has six handles: prograde and retrograde (yellow), normal and anti-normal
  (purple), radial out and in (cyan), in the frame of the body the ship is
  round at the node. Drag a handle to add delta-v along it; the line updates
  as you drag. The panel under the view lists each node: its time, its three
  components with nudge buttons, its total, its burn time from the ship's
  thrust and mass, and the delta-v the ship has left after all of them (need
  and have, from the rocket equation, as in Tenebris). Several nodes chain:
  each is planned on the line the one before it leaves.
- **A node is a finite burn,** centred on its time, along a direction fixed
  at the burn's start, with mass falling as it burns: the prediction flies it
  with the same step, so the line after a node is what that burn does, not an
  impulse.
- **Flying the burns.** Warp (x1 to x1000) drops to x1 ten seconds before a
  node. Hold **B** (or the on-screen Burn) and the ship points along the
  node and burns; the node's remaining delta-v counts down and the node is
  done when it reaches zero. Held early, B waits for the burn's start, so the
  flight burns on the same steps the line did. SAS holds also point the ship prograde,
  retrograde, radial out or normal for burns flown by hand (a landing is a
  retrograde burn held to the ground; a lift-off is radial out). Nothing
  flies a burn for you.
- **The ship** is the *First orbit* stack from the assembly building, flown
  from Tenebris's pad by tab 2's gravity turn (Launch), or put straight into
  the orbit that flight reaches (Reset in orbit). After the climb it is the
  nuclear thermal upper stage: 13.1 t, 220 kN, 1,500 m/s exhaust, TWR 2.2 on
  Taper.
- **The nav computer's suggestion** (labelled as the tier-2 part it is): a
  *Plan transfer* button searches node times over one orbit and prograde
  delta-v for the line that passes the target at its low-orbit height, and
  adds the capture node at the closest point and a small round-off burn at the
  next periapsis (a round orbit is the one the planet's tide leaves alone); *Plan return* does the same for
  Tenebris with a periapsis in the air. The nodes it places are ordinary
  nodes, edited and flown the same way.
- **Landing and home.** Touching a body under 6 m/s is landed (the ship rides
  the body's rail until it lifts off), faster is a crash. Tenebris has air
  and the planner has no air model, so a line that comes down into Pale
  Blue's air is the pod's heat shield and chutes: home. Said on the page.

What the system scope shows, honestly: at this scale the star is light.
Aubade's pull at Tenebris is 1.4e-4 m/s^2 and Tenebris's own pull 150 km out
is 0.026 m/s^2, so between planets a chemical path is shaped by the planets'
wells, not the star: a climb out on a curl, a nearly straight coast, a fall
into the next well. (Section 2 gave the star's pull as 3e-5 m/s^2; with the
100-day year it is 1.4e-4. Either way it is small.)

### 11.3a The owner's two rules of 2026-11-14, later the same day

Relayed from the owner's thread, verbatim: "pale blue = tenebris, so call it
that, sequoia is the sister planet", and "also there is no landing on gas
giants, some kind of air ship could deploy in the atmosphere though, but at a
certain point in the atmosphere should just be an ocean of hydrogen".

- The home world is **Tenebris** throughout this change and the mockup (the
  game keeps its name, Pale Blue Dot). Where this change says "Tenebris" about
  the owner's earlier game (`tenebris-rs`, its orbital field, its nodes), it
  means that game, as before.
- **Sequoia**, Tenebris's wooded sister (4,800 m, level 11, 1.1 g, thick
  dusty air, as the planets mockup draws it), rides the next orbit out at
  380 km and is a planner destination ("Out to Sequoia"). The orbit is this
  mockup's until the planets mockup settles it.
- **No landing on a gas giant.** Amber can be targeted, captured round and
  orbited, and its moons landed on; a line into Amber ends in its hydrogen
  ocean, reported as such, never as a landing. An airship deployed from
  orbit is the planets mockup's giant descent, not drawn here.

### 11.4 The conflict with CLAUDE.md, said plainly

CLAUDE.md, "Non-negotiable world and flight invariants": "Do not restore rocket
patched conics, **maneuver nodes**, transfer-window requirements, or n-body ship
simulation." The planner has maneuver nodes, because the owner asked for
navigation nodes to plot flight paths and burns. That contradicts the
invariant, and it also goes past G4's recommendation B ("no maneuver nodes").

- It is built in the mockup only. CLAUDE.md, the flight spec and this
  change's spec deltas are not edited: the invariant changes only on the
  owner's word, in the commit that builds what it allows, with its test.
- The planner keeps the rest of the invariant's ship model: Newtonian motion
  integrated in a gravity field, the prediction that same integration run
  forward. It adds no patched conics, no Kepler solver and no spheres of
  influence: a node is a burn the integrator flies, not an edit to a conic.
  It has no transfer-window requirement: a window is where the line meets the
  target, not a gate. The ship's field is n-body in the sense Tenebris's is
  (every body pulls the ship; bodies stay on rails; ships never pull on
  anything), which is what B already proposes.
- **Why integrate rather than solve conics:** the line cannot disagree with
  the flight, since it is the flight; the moons' pull and every body at once
  come free; and the cost is small (measured in 11.5). A conic solver would be
  a second model of motion, the thing the invariant was written against.
- The question goes to the survey as **G4a**, with screenshots of the planner
  beside it: change the invariant to allow maneuver nodes on the integrated
  line (the wording below), keep nodes out (the planner's nodes go, the line
  and SAS stay: G4's B), or take all of Tenebris (G4's C).

Proposed wording if the owner allows nodes (applied only on their word):

> Assisted ships, hover and walkers use the bounded anchor field. Rockets use
> the orbital field: inverse-square pull from every on-rails body and the star,
> integrated Newtonian. A rocket's predicted path is that same integration run
> forward, and maneuver nodes are finite burns planned on that path and flown
> by the player. Do not restore patched conics, sphere-of-influence solvers,
> transfer-window requirements, or ship-to-ship gravity.

Until G4a is answered the spec deltas stay as written for B (no nodes), marked
provisional, and this section is the record that the mockup goes further.

### 11.5 Measured on the mockup

By a script driving the page's own flight code (the same `planUpdate` the
page runs each frame, faster than real time) in headless Chromium on this
container's CPU, SwiftShader for the pictures (no GPU). The game's numbers are
a task (3.3). Retaken after Sequoia joined the field (11.3a); a
Verdance run from low orbit: 128 + 83 + 13 m/s into orbit round it.

| What | Result |
| --- | --- |
| Pad to low orbit (First orbit, tab 2's gravity turn, circularised on the velocity still to gain) | 23 s, 548 m/s; Ap 989 m, Pe 886 m, T 1:54 |
| A coasting ship against its predicted line, 60 s on | 0 m apart: the flight takes the line's own steps |
| A 25 m/s prograde node | moves the line 10.1 km two minutes on; Ap 3,138 m |
| Low orbit to Taper (the nav computer's three nodes, flown by holding B) | 60.8 + 14.8 + 0.7 = 76 m/s; orbit round Taper Ap 111 m, Pe 72 m, T 1:01 |
| That orbit, left alone at warp | still round Taper 2 h 40 min later (Ap 121 m, Pe 82 m) |
| Down onto Taper (a scripted retrograde burn held to the ground) | 151 m/s, touched under 6 m/s (a crude script, not a good landing) |
| Taper orbit to home (the nav computer's node) | 43.3 m/s; into Tenebris's air 2 min 3 s later at 413 m/s |
| One prediction | 6 to 12 ms for a 15-minute line near home (about 2,500 steps); 75 to 110 ms for a 4-hour line across the system |
| WebGL contexts with every tab opened in turn | 1 |
| Console errors | none |

The prediction cost is JavaScript on a shared cloud CPU while it also renders
on SwiftShader; it says the integration is cheap enough to redraw while a
handle is dragged, nothing about the game's frame time (CLAUDE.md, "Render on
the GPU").

## Owner answers (survey, 2026-11-22): all of Tenebris

The owner chose **C** on both G4 and G4a: "All of Tenebris: patched conics, sphere-of-influence hops
and maneuver nodes". That replaces the recommendation (B, then G4a's nodes on the integrated line)
that sections 2 and 11.4 describe. What it means for this change, to be written into those sections
before any code:

- rockets fly in Tenebris's summed inverse-square field;
- the map draws patched conics, with sphere-of-influence hops between bodies, as Tenebris does;
- maneuver nodes are placed on the conic and flown as finite burns;
- the flight itself stays one Newtonian integrator: the conics are the drawing and the planner,
  never a second model that moves the ship;
- CLAUDE.md's flight invariant names this decision and changes its clause in the commit that builds it.

Code waits for a request (phase 7, nuclear and rocketry).

## The Tenebris look (2026-12-01, mockup only)

The owner: "sketch up some different designs for spaceships, I'd like our spaceship designs to look
CLOSER to TENBRIS JS spaceships designs please!"

**What Tenebris JS does** (RubenTipparach/tenebris at `ef98651`, `public/models`,
`public/textures/rocket_parts`, `src/planet/LaunchPad.ts`): a rocket is three parts stacked in 2 m
segments on a launch pad: a medium engine (a stepped grey bell), medium fuel tanks and a command
module (a hex frustum with one blue window). Each is a six-sided prism of radius 1, textured with a
64 px pixel sheet: white and pale grey hull panels, ribbed grey bands, hex end caps with blue framed
panels. The launch tower beside it is an open crimson lattice with white X bracing.

**Today's M21 parts** are the page's own: orange tanks, chequered boosters, red cones and fins. They
read as toys beside Tenebris's clean panelled hulls.

**Mockup (M21's Tenebris look tab).** Six designs built only from Tenebris's three parts, their models
and textures copied by `tools/art/tenebris_ship_art.py` (provenance in
`docs/mockups/ship-tiers/tenebris/README.md`), one part one game cell across (2.833 m) and 2 m tall:
Tenebris classic (its own stack and tower), a two-stage orbiter, a squat Lantern lander, a tri-core
heavy, a ring crew ship (core and six) and a heavy lifter, with today's First orbit stack at the end of
the line. One new texture: a nose module, the command module with its window painted out, to cap
uncrewed columns. By day and at night; at night each stand has a work lamp and the command modules'
windows glow.

**The owner on it (2026-12-01):** "Tenebris rockets look great. But you are missing the command
module with glass. And maybe a couple varieties of command modules like soyuz". The window was there
but turned away: every part was turned half round, which put the command module's two window faces
(its +x and -x sides) to the sides. Parts now turn -60 degrees, a whole step of the hex grid, so a
window faces the viewer and the cells still meet. Two more command modules are drawn, both baked by
`tools/art/tenebris_ship_art.py` into `models.js` as six-sided lofts with their own 64 px sheets in
the command module's palette (normals smooth down each face's profile, hard at the six edges):

- **Glass cupola:** a ribbed hull band, then six big framed panes of blue glass leaning in to a small
  hatch: the crew sees out on every side.
- **Soyuz-style:** a descent module (a wide bell with one round window) under an orbital module (a
  rounded bulb with a porthole and a docking ring on top).

The tab gains a Command modules row: the three side by side on short stacks, by day and at night,
windows lit.

**Open, for the owner:** whether the game's rockets take Tenebris's parts and look (the VAB's tanks,
engines and pods redrawn as these), and which designs become the VAB's presets. Nothing in the game
changes until then.

**Today's Tenebris and 2:1 modules (owner, 2026-12-01):** "does current version of tenebris not have
new modules? can we change module to be 2:1, 2 hexes stacked is 1 rocket module? they look kidna too
short right now".

- **Tenebris has more parts now.** The tab was built from `ef98651` (2026-08-15). Tenebris at
  `cc4dac5` (2026-11-26) keeps the same three models but gives them 21 more sheets: fuel tanks mk2, mk3,
  large and cryo; cargo bays (four sizes); reactor cores; a stage separator; and engines (vacuum,
  nuclear thermal, nuclear pulse, gas core, ion drive, ion thruster, fusion drive, fusion torch,
  fission fragment). Every tank, bay and core sheet shares the medium tank's layout, and every engine
  sheet the medium engine's, so each fits its model as Tenebris draws it. The tab copies them from
  `cc4dac5`.
- **A module is two to one.** A tank or a command module is as tall as two cells are wide: 6 m (six
  layers, the whole number nearest 2 x 2.833 m). A tall tank keeps its texels square-ish by repeating
  its panel rows rather than stretching them: the full tile at the bottom (panels over the ribbed
  band), then the panel rows twice more. A command module stands on a 4 m collar of the command
  module's own panel band, its capsule (or cupola, Soyuz-style pair, or nose) on top, so it reads as a
  capsule on its service module. Both are baked by `tools/art/tenebris_ship_art.py`.
- Recommendations taken (ask only with screenshots): an engine stays Tenebris's 2 m bell (a nozzle
  under the stack, not a hull module), as do the stage separator and a short 2 m tank for landers;
  the nuclear, fusion and ion engines and the reactor cores stand apart in an "orbital yard parts"
  group, never on a pad rocket (design, "One ring wide").

**The command module on the same rule (owner, 2026-12-02):** "Does the command module use the same
rules? also where's the command module from tenebris?". It did not: the 6 m was a 4 m collar of the
capsule's band with Tenebris's 2 m capsule on top, so the capsule read as a small cap on a tank. Now each
command module is one 6 m piece in Tenebris's own proportions (half body, half cone, as its 1 m band
under its 1 m cone):

- **Command module (Tenebris's):** a 3 m hex body of Tenebris's panel band, its rows repeated at their
  own 1 m, under a 3 m cone from the full cell to 0.36 of it, as Tenebris's cone narrows. The cone's
  tiles are drawn by `tools/art/tenebris_ship_art.py` as Tenebris draws them: trapezoids matching the
  faces (wide at the foot, 0.36 at the top), white edges, inset panels, and on the two window faces a
  framed blue window, at Tenebris's texel size (about 19 px a metre up the face) rather than its 1 m
  tile stretched three times. The top cap is Tenebris's own.
- **Nose module:** the same, its window faces panelled.
- **Glass cupola:** the same 3 m body under 3 m of glass in two rows of panes.
- **Soyuz-style:** 3 m of descent module (heat-shield rim, panels, the round window) under 3 m of
  orbital module (panels, the porthole, the docking ring); a panel row is one tile row at its size,
  never squashed.

**Tenebris's own command module back (owner, 2026-12-02):** "I don't see the tenebris command module".
The redrawn 6 m module above had replaced Tenebris's model everywhere, so Tenebris's own was gone. Now:

- **Tenebris classic** wears Tenebris's own command module (its model and its sheet, unchanged) scaled
  to 6 m, two to one; its art stretches three times up the module, which is the price of keeping it
  exactly Tenebris's.
- **A Command modules row** stands them side by side, each on a short tank: Tenebris's own as
  Tenebris has it (2 m), Tenebris's own at 6 m, the redrawn 6 m module, the glass cupola and the
  Soyuz-style. Which one the other designs carry is the owner's pick from that row; until then they
  keep the redrawn one (recommendation taken, ask only with screenshots).

**Tenebris's proportions, not two to one (owner, 2026-12-02):** the owner's screenshot of Tenebris
(the Rust game, `tenebris-rs/assets/models/rocket_command_module.obj`, the same geometry as the JS
model) beside "Are you dumb?". In Tenebris the command module is its 2 m capsule, the windowed cone
over the "0:0" panel band, sitting on a tank, every part as tall as 1.15 times its hex's width. The
mistake was the scale: the parts were widened to the game's 2.833 m cell but left 2 m tall, so they
read squat, and the "two to one" pieces above (the 6 m tanks repeating panel rows, the collar, the
redrawn cone) then padded and stretched Tenebris's parts instead of keeping them. Replaced:

- **Every part is Tenebris's own model scaled evenly** to the game's cell (x, y and z by 1.636), so it
  keeps Tenebris's shape and its texels exactly: a module is 3.27 m tall on a 2.833 m cell.
- **The command module is Tenebris's own**, unchanged but for that scale; the nose, glass cupola and
  Soyuz-style modules are drawn to the same 2 m module and scaled the same.
- Tenebris's newer tanks, bays and engines wear their sheets on the same models, as in Tenebris.
- The 6 m tall tank, the collar, the redrawn cone and its sheet are withdrawn from the tab.

**The window's blue (owner, 2026-12-02: "wrong shade of blue").** The windows' night glow was left at
12 % by day, and its warm colour washed Tenebris's window blue (28, 94, 172) to lavender (105, 114, 161
rendered). The glow is now night only; by day the window renders (41, 90, 157), Tenebris's blue under
the scene's light.

**Tenebris's shuttles and spaceplanes (owner, 2026-12-02: "get me screenshots of shuttles and
spaceplanes").** Tenebris builds them from modules in `tenebris-rs` (`assets/models/ship_*`, the
presets in `tools/gen-ship-presets.py`, the drydock `tools/ship-playground.html`, the plan in
`MODULAR_SHIP_PLAN.md`). Its shuttle is the Ferry; its winged craft (wings, tail fin, landing skids)
are the Wasp, Harrier, Bastion, Rampart, Kite, Wayfarer, Odyssey, Lantern, Ferret and Ladle.
Screenshots of each in its drydock are in `docs/screenshots/tenebris-ships/`. They are reference for
the owner; nothing here adopts them yet.

## One ring wide; big, nuclear and antimatter ships are built off the ground (owner, 2026-12-01)

The owner, on M21's existing rockets (not the Tenebris tab): "I don't really like the super wide ships
at all. I would say that the limit for width is one ring. At least with this current chemical rockets
set up. Larger spaceships will need to be manufactured in space or in low gravity environments.
Antimatter and nuclear stuff will need more elaborate setups with radiators and specialized fuel
storage systems. Not something you can launch from tenebris itself. You wouldn't want to launch
nuclear or antimatter stuff on land area because it would irradiate the surrounding areas, and due to
immense weight it would be difficult to get off the ground".

This replaces the owner's earlier "Allow larger rockets with more leg room ... (3-4 radius?)"
(2026-11-12) for anything launched from the ground:

- **A rocket built on a launch pad is at most one ring wide**: the core and the six cells round it,
  8.5 m across. The assembly building's grid is one ring; the ring-2 to ring-4 presets (the two-deck
  crew rocket, the heavy lifter with its cargo deck, the ring-4 colony lander) go.
- **Nothing nuclear or antimatter is launched from the ground.** The nuclear thermal engine, the fusion
  drive and the antimatter core are not parts of the pad's palette: they are fitted in an orbital
  yard (a station, or a low-gravity moon's yard) with their radiators and their shielded fuel stores.
  A pad rocket's upper stage is chemical; the presets that used a nuclear upper stage (First orbit,
  Too heavy, Lantern lander) take a chemical one.
- **Big ships are built in space or on a low-gravity body** from parts lifted by one-ring rockets.
  Landers that touch the ground stay chemical; the antimatter "lander that flies surface to surface"
  of tier 3 goes, and the fusion and antimatter tabs are redrawn round an orbital yard with radiators
  and fuel storage. That redraw is owed (tasks); it is the next M21 version.

Recommendations taken (ask only with screenshots): the one-ring limit is per pad rocket, whatever the
body (the owner named Tenebris; a low-gravity yard builds the big ships instead of pads there); the
ring-1 walk (a deck in a one-ring rocket is the core and its ring) keeps the crewed decks possible.

## Planes on rockets, spaceplanes and sea launch: the Shuttle tab (2026-12-02)

Another session built M21's Shuttle tab on the owner's "Make a space shuttle style rocket too. Assume
you can always attach any plane to a rocket", "I also have ideas for ssto. Or space planes" and
"Sealaunch rockets would be cool too. But it'd have to be a certain type of engine". Its notes are in the
page's About modal (a plane cradle that holds any plane on a tank's side; a heat-tile belly to come home;
a single-stage spaceplane with air-breathing rocket engines; a sea launch with a pressure-fed sea engine
that lights with its bell under water). The page was only published, not committed; it is brought into
the repository here, with this session's changes on top.

**Fixes (owner, 2026-12-02):** "why does shuttle have a flame", "canopy is still wrong", "its sticking
out of the shuttle". The orbiter's canopy used the rockets' cabin-window material, which glows at full
strength at night, and it was a 2.4 m teardrop whose origin sat 1.2 m behind the nose, so its back half
stuck out past the nose: on the upright orbiter it read as a flame. It is now its own dark glass with a
faint cabin light, lying on the hull's top from 1.6 m to 4 m behind the nose, sunk into the hull.

**A semi-submersible launch complex that launches by buoyancy (owner, 2026-12-02):** "sea launch needs
an semi submersed launch complex", "it will utilize buoyancy to launch the rocket".

- **The complex** is a semi-submersible: two pontoons ballasted under the water, six columns through the
  waterline, and a U-shaped deck well above it bridging the pontoons, its launch bay open to the sea at
  the front so the rocket stands in plain view between the hulls; Tenebris's crimson lattice as the
  service tower behind the bay, and lamps round the deck. Riding on pontoons under the waves, it stands steady where a ship would
  roll.
- **The rocket stands in the bay, its lower half under water,** held by the complex's clamps.
- **The launch is by buoyancy:** the clamps let go and the ballasted rocket rises on its own buoyancy, up
  through the well, until its engines clear the water; only then do the sea engines light. A chemical
  engine still refuses: it would have to sit flooded in the well.
- Recommendations taken (ask only with screenshots): the complex is fixed scenery in the mockup, not a
  craft the player builds; its size (a 44 m deck, a 12 m well) takes the one-ring rocket with room round
  it; the water is drawn slightly see-through so the pontoons and the rocket's lower half read under it.

**An underwater launch tower, not a rig (owner, 2026-12-02):** "not like a drilling rig, but actual
underwater launch tower, i think the seadragon was completely submersed?", "do your research!". What the
record says:

- **Sea Dragon** (Truax for Aerojet, 1962, never built): no platform at all. The rocket was towed out
  and fuelled at sea; a ballast tank capping its first-stage bell was flooded, so it hung upright in the
  water, nearly all of it submerged with only the second stage above the surface, and it lit its first
  stage under water. Truax's Sea Bee tests had already fired an Aerobee submerged.
  ([Wikipedia](https://en.wikipedia.org/wiki/Sea_Dragon_(rocket)),
  [NASA report](https://ntrs.nasa.gov/api/citations/19630034440/downloads/SeaDragon%20Redacted.pdf))
- **Project Hydra** (US Navy, 1960s): rockets fired from under the water, the first test lighting a
  small rocket submerged at Point Mugu and flying it out
  ([Navy chronology](https://historycentral.com/navy/chron/PART09/ipage_2.htm),
  [USNI Proceedings](https://www.usni.org/magazines/proceedings/2021/january/hail-hydra-return-sea-launched-missile)).
- **Submarine launches** push the missile up through the water and light it only once it is clear,
  a cold launch ([TIME, 1960](https://time.com/archive/6888693/armed-forces-pop-up-polaris)).

So the semi-submersible deck above (a drilling-rig shape) is replaced by two launches the owner can
compare, both in the Sea launch view:

- **Underwater tower (buoyancy):** a lattice launch tower stands on the sea bed, its top a few metres
  under the surface, marked by lit buoys. The rocket waits inside it fully submerged, held by clamps at
  the tower's top ring. Let go, it rises on its own buoyancy up the tower's guide rails, breaks the
  surface and lights its engines once they clear the water: a cold launch, as a submarine's missile.
- **Free float (Sea Dragon):** no structure. The rocket hangs upright on its flooded ballast cap, its
  upper stage above the water, and lights its sea engines under water, as Sea Dragon would have.

Either way only the sea engine is fitted: in the tower it sits flooded until it clears the water, and
afloat it lights submerged.

## The orbital yard's parts: ideas from High Frontier (owner, 2026-12-02)

"have you checked out the highfrontier repo for ideas? Its got things like solar generators, reactors,
different thruster types for vacuum, radiators, robonauts, prospectors, refineries". Read from
`RubenTipparach/high-frontier-fan-game` (`data/card-data.json`, a fan implementation of High Frontier 4
All; `30c4810`). A ship there is a set of parts that depend on each other:

- **Thrusters** need a power source of a named kind (a reactor of one of three kinds, an electric
  generator, or the sun), and each has a thrust, a fuel use and a fuel type.
- **Reactors** (fission, fusion, antimatter traps) feed thrusters and generators and make waste heat.
- **Radiators** shed that heat; every heat-making part is paid for in radiator capacity.
- **Generators** turn reactor heat or sunlight into electricity for electric thrusters and tools.
- **Robonauts** prospect and mine a body's sites, by its spectral type (C, S, V, M and so on).
- **Refineries** turn what a site gives into factory goods.
- Every part has a mass and a radiation hardness.

This is the system the owner asked for (design, "One ring wide": nuclear and antimatter ships need
radiators and specialised fuel storage and are built off the ground). Recommendation taken (ask only
with screenshots): the orbital yard redraw (task 0.9a) takes these mechanics, a drive needing its power
source, power making heat, heat sized by radiators, and prospectors and refineries for the industry
behind it, drawn with the real technology each card is named for. It does not take the board game's
card names, numbers or art: those are Sierra Madre Games' (the fan repo is educational and
non-commercial), and this game draws its own.

### The orbital yard and the industry behind it, taking inspiration from High Frontier (owner, 2026-12-03)

The owner: "my highfrontier repo has lots of data", "can you take inspiration from that?", "it has cards
and stuff". The whole fan repo was read (`data/support-chain.js`, `fuel-graph.js`, `lander-burn.js`,
`sites.js`, `industrialize.md`, `solar.md`, `bernals.js`, `contracts.js`, `hermes.js` and the card data).
**Inspiration only:** the repo is AGPL-3.0 (it bundles hf-mission-planner's map data) and its cards are
Sierra Madre Games' High Frontier 4 content, so nothing is copied: no files, card names, card text or
numbers. What is taken is the shape of the rules, built with this game's own parts, names and art. Each
idea below is a recommendation taken (ask only with screenshots) for the orbital yard (task 0.9c) and the
phases after rocketry; none is built.

**Building a ship in the orbital yard**
- **Every drive names the power it needs**: a chemical engine needs nothing; a nuclear thermal engine
  needs a fission reactor; an ion or plasma drive needs electricity from a generator (fed by a reactor or
  by solar panels); a fusion drive needs a fusion core; an antimatter drive needs a trap. The yard's
  builder shows the chain and refuses a drive with no source.
- **The power source changes the drive**: a better reactor raises thrust or lowers fuel use, at its own
  mass.
- **Heat is a budget paid in radiators**: every reactor needs radiators of its own, and the rest of the
  heat (generators, drives, tools) shares what is left. A radiator trades mass for cooling (a light panel
  or a heavy one). An over-budget ship cannot run that part at full power. This is the owner's "more
  elaborate setups with radiators" made a rule.
- **Solar power falls with distance from the sun**: solar panels and sails give more near the star and
  nothing at the outer worlds, so far ships need reactors.
- **Radiation hardness**: crossing a belt or riding out a flare tests the softest part aboard; shielded
  and hardened parts, or a station's shadow, keep a ship whole.
- **Fuel storage is a part**: water tanks, cryogenic tanks, isotope stores and antimatter traps, each
  only for the drives that burn it (the owner's "specialized fuel storage").

**Parts made in space are better**
- A part built in an orbital or off-world factory is lighter, harder and thriftier than the same part
  lifted from the ground. It is the reason to build industry off the planet, and it fits the one-ring
  rule: the ground lifts the kit, space builds the good ships.

**Prospecting and industry off the planet**
- **Bodies have an ore type and a water content**: rocky, metal, carbon-rich, icy and so on, with how much
  water each holds; the same idea as the game's own biomes, for asteroids and moons.
- **Prospecting takes a rig matched to the body**: a prospector (drone, rover or drill) must be good
  enough for how dry the body is; wetter bodies are easier and give more fuel.
- **Fuel from the body**: a rig on a body makes fuel from its water, more the wetter it is.
- **Founding an outpost spends the kit**: landing a refinery and a prospector together and setting them
  up turns them into a factory, consumed in the building: a ship becomes the seed of a base (it joins the
  `world-persistence` record of what the world holds).
- **A factory makes what its ore allows**, and its goods are the space-made parts above.
- **Prices fall as one ore floods the market** (M12's exchange), so players spread out.
- **Stations anchor over a factory** and work with it, and a **space elevator**, once built, links a
  surface factory with orbit for cargo.

**Places and missions**
- **Seasonal and doomed bodies**: comets that come and go with the seasons, and a sungrazer that is mined
  quickly before its pass wipes it clean.
- **One-way descents**: a heat shield and an atmosphere let a ship come down without the fuel to climb
  back out (the Shuttle tab's heat tiles already do this).
- **A deflection mission**: an asteroid on a collision course, turned aside by building on it and using
  its own rock as reaction mass (a mission for the exo-industry phase).
- **Contracts** name a destination, a cargo and a reward, the town missions' board taken to space.

### Launched in parts, assembled in orbit (owner, 2026-12-03)

The owner: "we should be able to launch multiple parts to be assembled in space". This is how the
one-ring rule and the orbital yard meet: a big ship is never lifted whole; its parts go up one rocket at
a time and are put together at the yard in low orbit.

- **Each launch is a one-ring rocket from the pad** carrying one part as its payload: a drive, a reactor,
  a radiator section, a tank, a command module. Nuclear and antimatter parts go up cold and unfuelled
  (their fuel follows separately, or is made in space), which is how they may leave the ground at all:
  nothing runs until it is in orbit.
- **At the yard** the payload's upper stage lets it go short of the yard and falls away; the part is
  drawn in (by the yard's tug or its own thrusters) and joined to the ship growing on the yard's spine,
  in the order the plan gives.
- **The manifest** lists the launches, each part's mass and where it joins; a part arriving before the
  part it joins to waits at the yard.
- **Mockup:** M21's Orbital yard tab, to scale over Tenebris at the low orbit of the Chemical tab
  (960 m up): a spine truss of Tenebris's lattice, lamps for the night side, and a nuclear ship assembled
  from six launches (a nuclear thermal engine, a reactor, a radiator section with two radiator wings, two
  cryogenic tanks and a command module), each arriving on its upper stage at the press of Launch next part.
- Recommendations taken (ask only with screenshots): parts join end to end along the ship's axis, each
  one Tenebris module; the radiator section is a module with two radiator wings, drawn as a new 32 x 64
  pixel panel (heat pipes on a dark ground) by `tools/art/tenebris_ship_art.py`; the yard's tug is left
  out of the mockup (parts glide in on their own thrusters).

### Modules docked in LEO, in High Frontier's style (owner, 2026-12-05; mockup)

The owner: "Implement high frontier style modules that you can dock in space/leo", "No I mean mockup".
M21's Orbital yard tab becomes a module yard: every part of a ship is a module launched on its own one-ring
rocket and docked at a port of the ship in low orbit. Our own parts and numbers throughout (design, "The
orbital yard and the industry behind it"); the rules take High Frontier's shape.

**Docking**
- A core module (drive, reactor, generator, tank, command module, bay, hub) has two axial ports, fore and
  aft. A **hub** adds four radial ports. **Wings** (radiators, solar panels) dock only at radial ports.
- Free ports glow; pick a module from the drop-down and click a glowing port, and it is launched and
  docked there. Right-click an end module (one nothing else docks to) to undock it.
- Presets dock a whole ship one module at a time: a nuclear tug, an ion prospector, a fusion torch.

**The modules** (mass in tonnes; heat in heat units a radiator sheds; power in megawatts)
- Command module: 4.5 t, crew, heat 0.5. Hub: 1.0 t, four radial ports.
- Chemical engine: 1.0 t, needs nothing, chemical fuel. Vacuum engine: 0.8 t, the same, better in vacuum.
- Nuclear thermal engine: 2.6 t, needs a fission reactor, heat 3, hydrogen.
- Ion drive: 1.2 t, needs 3 MW, heat 1, xenon; tiny thrust, huge exhaust speed.
- Fusion torch: 3.0 t, needs a fusion core, heat 6, deuterium.
- Fission reactor: 6 t, heat 5. Fusion core: 8 t, heat 8.
- Generator (a turbine): 2 t, needs a reactor, gives 4 MW, heat 2. Solar wing: 0.4 t, gives 1.5 MW at
  Tenebris's distance from the sun (less further out).
- Radiator wing: 0.6 t, sheds 4. Heavy radiator wing: 1.5 t, sheds 9.
- Tanks: chemical (1.5 t dry, 20 t fuel), cryogenic hydrogen (2.0 t, 12 t), xenon (1.0 t, 8 t),
  deuterium (1.2 t, 6 t).
- Prospector bay: 3 t, needs 1 MW, heat 0.5, a drone that prospects a body by its ore and water.
  Refinery: 6 t, needs 3 MW, heat 2.

**The readout** checks the ship as it is docked:
- each drive's power source (present or missing), its fuel and its delta-v (exhaust speed times the log
  of wet over dry mass, on its own fuel), and its acceleration;
- power supplied against power used; heat made against heat shed (with 1 shed by the hull itself): over
  budget, everything hot runs at the fraction the radiators can carry;
- a drive must sit at an aft end, with nothing docked behind its bell.

Recommendations taken (ask only with screenshots): the numbers above are first guesses for the mockup,
the VAB's for the chemical, nuclear and fusion drives; a solar wing's panel is a new 32 x 64 pixel
texture drawn by `tools/art/tenebris_ship_art.py`; docking is instant once the module arrives (no
docking flight to fly).

