## 1. Rule

- [ ] 1.1 `pbd_core::inventory::Hands` (`of`, `right_tool`, `tool_for`, `shown`) with unit tests (written; build and test held while the owner plays)
- [ ] 1.2 `held.rs` draws `Hands::shown()` (the bug fix; written, held for the build)
- [ ] 1.3 `pbd-server` actions read `Hands`

## 2. Readers

- [ ] 2.1 Route the rule readers of design 6 through `Hands`
- [ ] 2.2 The right button with a hotbar tool swings it; one break at a time
- [ ] 2.3 Lights and weapons per design 4

## 3. Drawing

- [ ] 3.1 Mockup of the two-hand view beside today's, to the owner with screenshots
- [ ] 3.2 Left hand drawn as the mirrored rig, baked models, lit like the terrain

## 4. Input

- [ ] 4.1 `hand_left` / `hand_right` actions, the rebind page, settings migration, locale keys

## 5. Checks

- [ ] 5.1 `cargo test -p pbd-core inventory`, app tests, fmt, clippy, `openspec validate --all`
- [ ] 5.2 Play both hands (for the desktop session's playtest)
