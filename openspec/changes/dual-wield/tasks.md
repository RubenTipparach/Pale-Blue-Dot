## 1. Rule

- [x] 1.1 `pbd_core::inventory::Hands` (`of`, `right_tool`, `tool_for`, `shown`) with unit tests
- [x] 1.2 `held.rs` draws `Hands::shown()`
- [x] 1.3 `pbd-server` reads no tool today; nothing to move (design 3a)

## 1a. Owner, 2026-11-29 (design 0)

- [x] 1a.1 Tool slot box at the right end of the hotbar, HUD and pack; coins right of it
- [x] 1a.2 `Hands` puts the buttons on the hands only when dual wielding (`held::left_handed`), with tests
- [x] 1a.3 Input page texts for the left and right buttons
- [ ] 1a.4 The bot follows the mapping (`showcase.rs`, another commit)
- [ ] 1a.5 Play it (for the desktop session's playtest)

## 1b. A light beside a tool (design 3c, owner 2026-12-05)

- [x] 1b.1 `held::works_left` (weapons) puts the buttons; `left_handed` still draws
- [x] 1b.2 Tests: torch + pickaxe mines on the left button, places on the right
- [x] 1b.3 Stills: torch in the left, pickaxe in the right digging a pit at night with the left button held (`docs/screenshots/bucket-and-torch/torch-mining.jpg`, `PBD_WATER_SHOT=torch:100 --tool pickaxe --break 30`). Tests: `a_torch_beside_a_tool_leaves_the_left_button_digging`, `a_torch_is_drawn_left_and_the_tool_keeps_the_left_button`
- [ ] 1b.4 Play it underground (for the desktop session's playtest)

## 2. Readers

- [x] 2.1 Route the rule readers through `Hands` (design 3a lists what is moved and what is not yet)
- [x] 2.2 The right button with a hotbar tool swings it; one break at a time
- [ ] 2.3 Lights and weapons per design 4

## 3. Drawing

- [ ] 3.1 Mockup of the two-hand view beside today's, to the owner with screenshots
- [ ] 3.2 Left hand drawn as the mirrored rig, baked models, lit like the terrain

## 4. Input

- [x] 4.1 Left and right hand rows on the input page; no migration, mouse buttons are not rebindable (design 3a)

## 5. Checks

- [ ] 5.1 `cargo test -p pbd-core inventory`, app tests, fmt, clippy, `openspec validate --all`
- [ ] 5.2 Play both hands (for the desktop session's playtest)
