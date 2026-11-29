## 1. Rule

- [x] 1.1 `pbd_core::inventory::Hands` (`of`, `right_tool`, `tool_for`, `shown`) with unit tests
- [x] 1.2 `held.rs` draws `Hands::shown()`
- [x] 1.3 `pbd-server` reads no tool today; nothing to move (design 3a)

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
