# crop-climate: captures

For `openspec/changes/crop-climate` (task 3.1). Captured 2026-12-05 on the
M4 Max Mac (Metal), fixed-step `--capture` runs of the fast build, each on a
new memory-only world (generator 17), 2880x1800, JPEG quality 88. They show
what things look like, not how smoothly they run.

The capture's `--farm` sows a `--hold` seed on the grass cell it tills,
through the game's own planting rule (`farm::plant`, the server's
`accept::plant`), and holds the note for the still.

| file | flags | what it shows |
| --- | --- | --- |
| `owner-spot.jpg` | `--at 13.910 7.611 --pitch -45 --time 10 --hold-pointer --hold chili-seed --farm 5` | The owner's spot by Huatzico, raining. The tilled cell (key 1327804882) is a swamp cell in the jungle's band (biome temperate, band hot): `PLANTED CHILI`. Before the change this cell said `NEEDS A HOT CLIMATE`. |
| `fields.jpg` | `--at 23.7034 -0.7026 --pitch -45 --time 10 --hold-pointer --hold chili-seed --farm 5` | Temperate fields (cell 1328059144, biome and band temperate): `NEEDS A HOT CLIMATE`. The tilled cell turned up seed potato; the wild plants logged within 25 m are onion, potato, tomato, turnip and strawberry, no chili. |
| `owner-wild-chili.jpg` | `--at 13.910 7.611 --yaw -76 --pitch -12 --time 12 --hold-pointer --farm 5` | The same jungle: the log puts a wild chili 14.2 m straight ahead, beyond the scripted field. It is small at that distance; a close look is owed by the desktop playtest. |

Generator 17's wild plants are unchanged by `crop-climate`: the same wild
chili stands there in the owner's world.
