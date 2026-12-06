# Tasks

- [ ] 1.1 The `toss` line, its replay and `record_toss`, with a round-trip test (design 1).
- [ ] 1.2 Q drops the held stack (design 2).
- [ ] 1.3 The pack: background click drops, the trash cell destroys (design 3).
- [ ] 1.4 The bot clears junk into the trash (design 4).
- [ ] 1.5 Seen in the game: the bot's iron-age run gains coal again.

## 5. Sprites for every non-block drop (owner's playtest, 2026-11-22; `docs/plans/2026-11-22-playtest-todo.md`)

- [ ] 5.1 `slots::own_icon` shared by the pack and the drops; cards for fish, tools, lights, goods and station blocks: coded; built, tested.
- [ ] 5.2 Screenshots of an axe, a fish, a seed, a workbench and a dirt block dropped.

## 6. A full pack drops instead of refusing (owner, 2026-12-03)

- [ ] 6.1 `give_or_drop` and the saved line of record, slots and drops, with a load round-trip test.
- [ ] 6.2 Trees: logs, fibre and saplings drop when the pack is full (wild and planted).
- [ ] 6.3 Harvest, fruit, glow plants, sea gather, fish, husbandry, carts and boats the same.
- [ ] 6.4 Seen in the game: a tree felled with a full pack, the logs on the ground.

## 7. Drops fall to the surface under them (owner, 2026-12-05)

- [ ] 7.1 `drops::fall` and the magnet that pulls only what fits, with unit tests (design 7).
- [ ] 7.2 `WalkQuery::floor_under` and the `settle` system: settled marks cleared on an edit or a build; app tests: a drop over air falls, a dig under a resting drop drops it, a drop rests on a built floor.
- [ ] 7.3 Seen in the game: dirt dug from under a drop, and a drop tossed off a ledge, rest on the ground (for the desktop session's playtest).
