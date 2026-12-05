# Campfire as the camp's fire pit: stills

For `openspec/changes/cooking` design S9, tasks 10. Captured 2026-12-05 on the
M4 Max Mac (its GPU, Metal), fixed-step `--capture` runs of the fast build,
each on a new memory-only world, 2880x1800, JPEG quality 88. They show the
look, not how smoothly it runs; frame cost was not measured.

Flags: `target/fast/pbd-app --world <new> --walk --spawn fields --weather-at
1800 --yaw 270 --pitch -28 --campfire 4`, then:

| file | flags | what it shows |
| --- | --- | --- |
| `pit-day.jpg` | `--time 10` | The placed campfire drawn as M41's baked fire pit: seven stones, crossed logs, the coal bed and the flame. |
| `pit-night.jpg` | `--time 22` | The same at night: its light (the field's, emission 13, unchanged) still lights the ground round it; the stones and logs lit by it. |
| `pit-panel.jpg` | `--time 10 --campfire-panel` | The campfire's panel opens on it as before, a fish grilling. |
| `contact-sheet.jpg` | | BEFORE (the 2026-11-14 `cooking` captures, the same instrument and flags; the spawn has since moved from meadow to desert) and AFTER by day and at night, the panel, and the cutscene camp's pit (`intro-engine/r6-asleep-night.png`) beside them. |

The before is the older captures rather than a fresh old build: there was
not the disk for a second build that day. Every campfire is lit (`cooking`
S2); there is no unlit or rained-out campfire to show. Breaking it (the
eye ray meeting a light, S9) is proved by tests, not stills.
