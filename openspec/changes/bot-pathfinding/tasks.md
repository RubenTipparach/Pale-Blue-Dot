# Tasks

## 1. Phase 1: route search, reading the game, a task planner (the owner's minimum)

- [ ] 1.00 Deterministic planner and stuck detectors with diagnoses (design 4.0b); tests: same input same plan, a seeded gate-first mismatch gives the right diagnosis.
- [ ] 1.0 Headline (design 4.0): `Build(goal)` plans the whole task before any input; numbered plan in the readout and `target/bot/plan-<goal>.txt`; `--bot-plan-only`; replan only on a surprise with the diff shown; a unit test that plans the shipyard on a fixture world and replays it through the site rules with no refusal.
- [ ] 1.0a Resources (design 4.0a): every need listed with its source; test allowances; `Request` steps logged, shown and captioned; `--yard-kit` fixed fills replaced; tests that a run with no allowance has no `Request`.
- [ ] 1.0b Tests of design 4.0a's examples: the shipyard plan with iron and cement on its allowance (no smelting steps), and a separate smelting plan that smelts iron and makes cement itself with no `Request` of a smelted good.
- [ ] 1.1 `path.rs`: step up, pillar, bridge, jump gap and swim moves with the costs of design 2.2; dig cost from the game's hardness and the best tool held.
- [ ] 1.2 Forbidden cells (design 2.3): site plan cells, site scaffolding, stations, deep water; scaffolding marked when the bot places in a site.
- [ ] 1.3 `At` and `Reach` goals (design 2.4).
- [ ] 1.4 Per-frame node budget and partial paths walked while the search continues (design 2.6); favouring of the last path (2.7).
- [ ] 1.5 Unit tests of design 7: pentagon, pit, gap, cliff, scaffolding, budget, favouring.
- [ ] 1.6 `BotSense` event sent next to each prompt and refusal `tr` (design 3.1); the shown text unchanged.
- [ ] 1.7 `bot_sense.ron` prediction of prompt keys per step; mismatch is a detector (design 3, 4.0b).
- [ ] 1.8 The Site refusal reading and `NO_ROOM_ABOVE` moved onto `BotSense`.
- [ ] 1.9 Site prerequisite checks exposed as data, one function for the refusal and the planner (design 4.2).
- [ ] 1.10 `plan.rs`: facts, actions, shipyard and fell-and-stock methods, bounded backward search (design 4.1); tests of design 7.
- [ ] 1.11 Checklist in the bot readout; replans on failure, no step retried twice in a row (design 4.3).
- [ ] 1.12 For the desktop session's playtest: the shipyard showcase gate (design 7).

## 2. Phase 2: goals for every act, incremental replans, off the main thread

- [ ] 2.1 `Near` and `Any` goals; Site, Fell, Mine, Deposit, Fish, Till as planner actions (design 5).
- [ ] 2.2 Replan when an edit lands on a planned cell (design 2.8).
- [ ] 2.3 The search on a worker thread over `GroundSnapshot` (`bot-path-planner` 14.2, 14.3).
- [ ] 2.4 Timed stuck escalations, `dig_through`, `Through`, `blocked_here`, separate Pillar and Leap acts removed; get-out kept as the last fallback (design 6).
- [ ] 2.5 For the desktop session's playtest: a whole mission branch with no `SHOWCASE_STALL`.
