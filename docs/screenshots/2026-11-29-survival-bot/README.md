# Survival mode bot playtest (2026-11-29)

Desktop (RTX 3070), `target/fast/pbd-app.exe` on `claude/phase-2-1`, 1440x900
windowed, shots downscaled to 1280 wide. Run with `--no-audio --frame-graph --frame-log`.
Both runs were memory-only showcase worlds in Survival mode (nothing was saved to `saves/`).

- **Run 1:** `--showcase phase-4-survival` (start 11.5085, -25.0992, 10:00).
- **Run 2:** a temporary showcase file (deleted after) plus `--survival-kit`: pack stats, jump,
  dive, revive and a desert seek.

The positions are from the bot status and the game's `PATH` log. Elevation is metres above sea
level.

| Shot | What it shows | Lat, long | Elev / above ground | Verdict |
| --- | --- | --- | --- | --- |
| 01 | Gathering at the start: fed and unhurt, so no survival bars (design 9 hides full bars) | 11.53, -25.13 | 2.9 m / 0 | OK (by design) |
| 02 | Path picker after "The fire is lit." | 11.92, -25.11 | 3.9 m / 0 | OK |
| 03 | Eat-and-drink path. Health and stamina bars show on the left stack once below full. | 11.92, -25.11 | 3.9 m / 0 | OK |
| 04 | Pack STATS panel: 100 / 99 / food 81 / water 100, 37.0 C. The bot is crafting the straw while submerged. | 11.43, -24.19 | 2.9 m / under water | Stats OK; see bug 4 |
| 05 | Food 66 and water 80 at about 17:00, so hunger and thirst drain. The spear recipe is short of stone (1/2). | 11.52, -24.26 | 5.9 m / -1.4 m (in a trench) | Drain OK; bug 1 |
| 06 | The bot dug itself into a trench for 7 min looking for stone. A bare left fist is drawn with the shovel. The selected hotbar slot is the straw while the shovel is in the tool slot. | 11.52, -24.26 | 5.9 m / -1.4 m | Bugs 1, 2, 3 |
| 07 | The first night: dark, no player light | 11.52, -24.26 | 6.6 m / -1.4 m | OK, mission done |
| 08 | Picker after the Shelter path (Shelter 1/6) | 11.52, -24.26 | 6.6 m / -1.4 m | OK |
| 09 | Long swim at 07:00: the sky is still night with stars | 10.91, -24.26 | -1.1 m / swimming | Bug 5 (check) |
| 10 | Swim: stamina bar draining, breath bubbles above the hotbar | 10.02, -24.20 | -2.1 m / swimming | OK |
| 11 | Run 2 pack with the survival kit, all stats 100 | 11.51, -25.10 | 2.9 m / 0 | OK |
| 12 | Jumping: the stamina bar appears after jumps | 11.60, -25.18 | 2.6 m / 1.6 m | OK |
| 13 | Dive attempt: the bot swam across, beached and stood against the bank. No drowning. | 12.04, -25.39 | 3.6 m / 0.6 m | Death not reached |
| 14 | Desert (biome Desert, climate Hot) under overcast skies: no thermometer after 30 s | desert 160 m off the bank | ~7 m / 0 | Heat not observed |

## Bugs, by severity

1. **(High, bot/progression) The spear stalls for want of stone.** `Dig(Have("stone",2))` in
   showcase shot 13 dug soil for 7 min with the shovel and never yielded stone (shots 05 and 06).
   An injected `PickUp(Have("stone",3))` never started either: the bot was boxed in its own
   trench. Hunting, Cook meat and the rest of the Hunting path were skipped as a result.
2. **(Medium, look) Two hands are drawn.** A bare left fist sits at the bottom left while the
   shovel is held in the right (shot 06).
3. **(Low, UX) The selected hotbar slot and the tool in hand differ.** The selected slot shows
   the straw while the shovel is held (it sits in the tool slot at the left). This may be by
   design (tools by G), but it reads as a mismatch.
4. **(Low) The bot crafts while submerged.** The straw and spear shots open the pack under water
   at the drinking spot (shot 04).
5. **(Check) The sky is still night at 07:00 on the swim** (shot 09), although the first-night
   mission read dawn at 06:02.
6. **(Perf) Full-screen panels cost about 5 ms.** The path picker and missions screen run at
   p50 21-22 ms (shots 9, 12, 16 and 18 of run 1) against 16.7 ms in play.

## Perf (vsync, frame log)

- **Run 1 overall:** p50 16.7 ms, p99 22.5 ms, 59.4 fps.
  - Play shots: p99 20-21 ms.
  - Gathering at the start (shot 1): p99 35 ms. Making the fire (shot 8): p99 31 ms.
- **Run 2:** p50 16.7 ms, p99 21.9 ms, 59.4 fps.
- **Missing the target:** p99 is over 16.7 ms throughout. The worst single frames were 440 ms
  and 499 ms at the end of each showcase.

## Not reached

- **Hunting, predators, cooking meat:** blocked by bug 1.
- **Fall damage:** no bot key for it and no cliff on the route.
- **Sprint:** the bot has no Shift key.
- **Drowning, death and the dropped pack:** the bot never stayed under. `Revive` reported "bag
  back in the pack" without a death.
- **Tool wear and repair:** in a fresh world the axe recipe is gated behind the gather mission.
- **Cold:** not reached. **Heat:** the desert was overcast and the body stayed 36-38 C.
- **The still:** not reached.
