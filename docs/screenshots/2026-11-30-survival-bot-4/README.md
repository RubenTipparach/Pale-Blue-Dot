# Survival mode bot playtest, run 4 (2026-11-30)

Desktop (RTX 3070), `target/fast/pbd-app.exe` on `claude/phase-2-1`, 1440x900 windowed, shots
downscaled to 1280 wide. `--no-audio --frame-graph --frame-log`. The trunk run plays a saved
world (`--world bot4`) with a checkpoint after every passed shot (`<world>-ckpt-<n>`), each
rerun after a fix resumed from the checkpoint before the failing shot (`--world <ckpt>
--showcase-from <n>`, copied to a play world first). The kit run (`phase-4-survival-kit
--survival-kit`) is memory-only, in Tahal (1.700S 1.300W). Positions are from the bot status
and the game's `PATH` log; elevation is metres above sea level.

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | Gathering by hand at the start | 11.51, -25.10 | 2.9 m / 0 | OK |
| 02 | Stone tools at the bench | 11.77, -24.66 | 11.9 m / 0 | OK |
| 03 | Path picker: Eat and drink | 11.94, -24.67 | 13.9 m / 0 | OK |
| 04 | Path picker: Hunting | 10.93, -23.74 | 6.9 m / 0 | OK |
| 05 | Hunting: spear in the left hand, shovel slot, a hen at the foot of the bank. Hunt done in 130 s | 12.80, -24.75 | 4.9 m / 0 | OK (bugs 2, 3 fixed) |
| 06 | Campfire: roast meat cooking (2 raw meat from a second kill in 37 s). Cook meat done | 12.83, -24.77 | 5.9 m / 0 | OK |
| 07 | The first night: dawn | 12.83, -24.77 | 5.9 m / 0 | OK |
| 08 | 07:00, looking up: day sky, no stars left | 12.83, -24.77 | 5.9 m / 0 | OK (run 3 bug 5 checked) |
| 09 | The old long swim (`Hold("W")`) sank and drowned at 23/100 m: the bag dropped | 12.46, -24.61 | -2.1 m / under | Fixed (swim to a reef) |
| 10 | `Swim("reef")`: 110 m out on the surface; long swim done | 8.14, -21.97 | -10 m / under | OK |
| 11 | Hold your breath: under at the reef until the breath ran out; died | 8.14, -21.97 | -10 m / under | OK |
| 12 | Woke at the spawn, walked and swam back, sank onto the bag: the pack is back (roast meat x2 in the hotbar), the breath bubbles up | 8.01, -22.10 | -1.8 m / under | OK |
| 13 | Tahal, noon, 150 s in the sun: body 37.0 C, water 94 | -1.70, -1.30 | 15.9 m / 0 | Heat not reached (finding 1) |
| 14 | Tahal's desert at noon | -1.70, -1.30 | 15.9 m / 0 | OK |
| 15 | Sprint (`Shift+W`) | -2.07, -1.34 | 15.9 m / 0 | OK |
| 16 | The still set down (the shot passed on the placed count); framed on a door | -2.07, -1.35 | 16.9 m / 0 | Placed; drinking from it not run |
| 17 | Before the fix: the pack left open five minutes mid-hunt, no move running | 12.79, -24.98 | 3.6 m / 2.6 m | Fixed |
| 18 | Before the fix: spear beside the shovel, no block can be dug ("aim None") | 12.91, -25.22 | 12.9 m / 0 | Fixed (game bug) |

Fall damage was seen in the trunk run's log, not posed: `SURVIVAL hit Fall for 15.2`, `38.5`
(walked off a 9 m drop after waking) and `8.0`.

## Fixed this run

Bot (`desktop/showcase.rs`, unit tests for each pure part):

1. Pit escape never retries the same plan: jump a clear one-block rim; each 90 s give-up takes
   the next exit cell and walks away 90/180/270 degrees round. Seen working in the hunt.
2. The hunt re-selects its weapon before each approach and stroke. Not a game bug: `Slots::give`
   fills the first empty slot, never the selected one; the bot's own climb-out block select took
   the slot.
3. The hunt strikes only near the animal, so a planned dig on the way is the tool's; runs
   straight at a live animal within 16 m when not held, sprinting past 6 m; a panel left up 8 s
   in an act out in the world is shut and its move forgotten.
4. `Dive(s)` (no dive key exists: a swimmer sinks unless the jump is held), `Revive` sinks onto a
   bag on the sea floor and swims ashore after, `SwimOut(m)`; the long swim is `Swim("reef")`.
5. A far campfire or bench short of what a new one takes: stone dug and logs chopped, then a new
   one made here. A junk chest gets planks enough for the bench and the chest. `Empty` waits for a
   queued chest instead of failing. `Hand` shuts a station panel before the tool wheel.
6. Checkpoints after every passed shot and resume (`Launch::resume_checkpoint`).

Game (`combat.rs`, `dual-wield` design 3b): a weapon beside a tool claimed every click, so the
tool could neither aim nor dig. It now claims only its own (left) button and swing;
`a_weapon_beside_a_tool_leaves_the_tools_button_to_dig`.

## Findings left

1. **Heat cannot be reached in Tahal** (shot 13): `SURVIVAL_FEEL` (a measurement line added
   this run) reads air 22.1-22.2 C at noon, sun 703-730 W/m2, not shaded, feel 26.4-26.6 C,
   body 37.00-37.03 C. The hot target is only above a feel of 26 C, so the desert at noon is
   comfortable. Raising desert air is a climate change the player feels: for the owner.
2. **Path picker frame time** (not fixed): p50 21.9-24.4 ms on the picker shots against 16.7
   in play; the frame log shows the main thread's CPU at 20.8-21.1 ms against 11.7 ms
   (render 4.3, GPU 4.4-6.5, unchanged). The cost is on the main thread on the Missions screen;
   the picker's per-frame tint writes are now guarded, which did not move it. Needs a per-system
   profile.
3. **Shovel icon in the tool slot**: the asset is right (`items/tools/stone-shovel.png`, a grey
   blade on a long thin handle); at 16 px it reads like the spear (`goods/stone-spear.png`). A
   look question for the owner.
4. Not run: tool wear to breaking and the workbench REPAIR (no bot act presses REPAIR yet);
   drinking from the still; soft landing (a fall into deep water); cold; the missions branch's
   end. The kit run's `Dive` near Tahal stayed in shallow water (under 3 m).
5. A respawn after drowning walked off a 9 m drop near the spawn (38.5 damage): the respawn spot
   itself was fine (0.6-2.6 m above ground).

## Perf (vsync, frame log, the fast profile)

- Trunk, first sitting: p50 16.7 ms, p95 20.5, p99 28.3, 58.4 fps, 265 frames over 33 ms.
- Cook to the long swim: p50 16.7, p95 20.6, p99 26.4, 58.9 fps.
- Swim, dive, revive: p50 16.6, p95 20.2, p99 46.4 (the swim shot p99 58 ms), 56.0 fps.
- Kit run (Tahal): p50 16.7, p95 20.1, p99 22.4, 59.5 fps.
- p99 still misses 16.7 ms in play, as in runs 1 to 3.
