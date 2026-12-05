## 1. Rule

- [x] 1.1 `pbd_core::aim::beyond`: continue the ray through the hit block to its exit cell
- [x] 1.2 Tests: near an edge places beside; the middle places on top (and has no far cell); a pentagon cell's side works

## 2. Game

- [x] 2.1 `digging::dig_and_place`: Shift + right click with a block places at `beyond`'s cell
- [x] 2.2 `Aim::far` kept for the ghost; the far-cell ghost prism (`cracks.rs`)
- [x] 2.3 The `SHIFT + RIGHT CLICK` chord row on the Input page, with its locale line

## 3. Proof

- [ ] 3.1 For the desktop session's playtest: bridge out from a pillar top over a shipyard, with screenshots of the ghost
