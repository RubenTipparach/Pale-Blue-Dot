# Tasks

Planning only. Nothing below starts until the owner asks for it (CLAUDE.md,
"Write it up before touching code"); G4 decides section 3.

## 0. The write-up and the mockup
- [x] 0.1 Read Tenebris's orbital mechanics (`tenebris-rs/crates/tenebris-core`:
      `orbit.rs`, `nav.rs`, `nav_ui.rs`, `planet.rs`) and summarise it (design 1).
- [x] 0.2 Mockup `docs/mockups/ship-tiers.html`: the hex VAB, tier 1 in orbit
      in both fields, tier 2 courses, freighters and a lander, tier 3 landers.
      (Its starship, warp and star map were taken out on 2026-11-12: "Let's
      not do warp".) Art per `docs/mockups/ART-DIRECTION.md`
      (`tools/art/ship_tiers_art.py`).
- [x] 0.2a The owner's review (2026-11-12): no warp; the assembly grid four
      rings out with crew decks, ladders and hatches inside; more presets.
      The mockup's VAB and tier 3 tab redone to match, and republished.
- [x] 0.3 GPU screenshots of every tab, day and night where there is ground,
      in `docs/screenshots/mockup-ship-tiers/`.
- [x] 0.4 Published, on the tracker, G4 in the survey with tab 2 and tab 3's
      screenshots.
- [x] 0.4a The owner's ask of 2026-11-14 (design 11): the launch field with a
      far LOD ring, Pad B and a walk view; Taper, the 600 m test moon; the
      planner tab with the Aubade system, the integrated line and maneuver
      nodes; Halcyon renamed Aubade. Verified in headless Chromium
      (SwiftShader), screenshots in `docs/screenshots/mockup-ship-tiers/`,
      republished.
- [ ] 0.4b G4a in the survey with the planner's screenshots: may maneuver
      nodes on the integrated line join the invariant? Folded in when answered.
- [ ] 0.5 The owner's answer to G4 folded in; the provisional flight delta
      kept, changed or dropped to match.
- [ ] 0.6 The owner approves the mockup for build on the tracker.
- [ ] 0.7 The step's video, for the owner's batch (CLAUDE.md, "Every major
      step ends in a video").
- [x] 0.8 The Tenebris look (design, "The Tenebris look"): M21's tab of six
      designs from Tenebris JS's own command module, tank and engine.
- [x] 0.8a The owner's review (2026-12-01): the command module's window turned
      to face the viewer; a glass cupola and a Soyuz-style module baked as
      models with their own sheets, in a Command modules row.
- [x] 0.8b Tenebris as of `cc4dac5` (its 21 newer part sheets) and two-to-one
      modules: tanks and command modules 6 m tall, panel rows repeated, command
      modules on a collar; the nuclear, fusion and ion engines in an orbital
      yard row.
- [x] 0.8c The command module on the same rule (owner, 2026-12-02): one 6 m
      piece, 3 m of Tenebris's band under a 3 m cone drawn in Tenebris's way;
      the nose, cupola and Soyuz-style modules the same.
- [x] 0.8d Tenebris's own command module back (owner, 2026-12-02): on the
      classic at 6 m, and a Command modules row of all five side by side.
- [x] 0.8f Tenebris's proportions (owner's screenshot, 2026-12-02): every part
      Tenebris's own model scaled evenly to the cell, as tenebris-rs does; the
      stretched and padded pieces withdrawn.
- [ ] 0.8e The owner picks the command module the other designs carry, from
      the Command modules row.
- [x] 0.9 One ring wide (design, "One ring wide"): the VAB's grid one ring, the
      ring-2 to ring-4 presets gone, nuclear and antimatter parts off the pad's
      palette, the presets' upper stages chemical.
- [ ] 0.9a The fusion and antimatter tabs redrawn round an orbital yard with
      radiators and shielded fuel storage; tier 3's surface-to-surface lander
      gone.
- [x] 0.9b Sea launch: an underwater launch tower that launches by buoyancy,
      and a Sea Dragon free float, from the record (design, "An underwater
      launch tower, not a rig").
- [x] 0.9d Launched in parts, assembled in orbit: M21's Orbital yard tab (six
      launches building a nuclear ship at the yard).
- [x] 0.9e Modules docked in LEO, in High Frontier's style (mockup): M21's
      Module yard, docking at glowing ports, presets, and the readout of power,
      heat, fuel and delta-v with its checks (design, "Modules docked in LEO").
- [ ] 0.9c The orbital yard takes High Frontier's part mechanics (drives need
      power, power makes heat, radiators shed it, prospectors and refineries),
      drawn with this game's own names and art (design, "The orbital yard's
      parts").

## 1. Parts and stages (pbd-core)
- [ ] 1.1 A versioned part catalogue in data with units (mass t, propellant t,
      thrust kN, exhaust m/s, where it may go, tier); a saved rocket names its
      catalogue version.
- [ ] 1.2 The stack rules and validation (core, ring, support, nozzles,
      symmetry), a test for each rule.
- [ ] 1.3 Stage maths: membership by decoupler, booster and core phases, TWR,
      burn time, delta-v; a test that the assembly building's delta-v equals
      what a flight spends.

## 2. The assembly building (pbd-app)
- [ ] 2.1 The VAB view: ghost cells, place and remove with symmetry, the stage
      table and checks; the hotbar holds parts.
- [ ] 2.2 Rollout to a pad and a launch: a rocket entity with its stack; spent
      stages break up and are not saved.
- [ ] 2.3 Rockets as stored records (ID, stack, pose in a named frame,
      propellant per stage), migrated forward like every save format.

## 3. Rocket flight (provisional on G4 = B)
- [ ] 3.1 The orbital field in `pbd-core`: inverse-square from every on-rails
      body and the star, one surface constant, beside the anchor field.
- [ ] 3.2 The rocket flight mode: thrust on the nose, no dampeners, SAS hold
      modes; the anchor field stays for assisted ships, hover and walkers.
- [ ] 3.3 The predicted path: the same integration run forward, Ap/Pe/T read
      off it, the HUD line in Tenebris's format and colours. A test that a
      coasting rocket stays on its predicted path.
- [ ] 3.4 Moon rails that agree with the field (Lantern's circular speed at
      26 km), as a versioned body layout.
- [ ] 3.5 The invariant's wording in CLAUDE.md and the flight spec changed in
      the commit that makes 3.1 to 3.3 true, with their tests.
- [ ] 3.6 The prediction's frame cost measured with `tools/perf_suite.py` on
      the desktop.

## 4. Tier 2: fusion
- [ ] 4.1 The hex-cell ship builder (ship-crafting's modules on hex cells) at a
      station yard.
- [ ] 4.2 The nav computer: rail-exact intercept, burn-flip-brake plot, engage.
- [ ] 4.3 Freighter routes as stored records; flown near a player, on rails
      away from one; cargo through the durable save path, authored by the
      freighter.
- [ ] 4.4 Landers: lift to low orbit, dock, refuel in orbit.

## 5. Tier 3: antimatter
- [ ] 5.2 ~~Antimatter landers surface to surface.~~ Dropped (owner, 2026-12-01: nothing nuclear or
      antimatter is launched from or lands on the ground); antimatter ships are built and fitted in an
      orbital yard.
