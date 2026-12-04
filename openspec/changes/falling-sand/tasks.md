# Tasks

## 1. Rule
- [x] 1.1 `pbd_core::falling_sand::settle`, with unit tests (dig, place, water, no trigger, light, bound).

## 2. Server
- [x] 2.1 `Store::commit_world` on every store (memory, save, headless disk).
- [x] 2.2 `Server::edit` settles the column after the edit, commits and broadcasts each fall, returns them in `Decided::falls`.
- [x] 2.3 Tests: a dig under sand drops it, journaled under the sand author; sand placed over air lands; hanging sand in an old save stays until disturbed.

## 3. App
- [x] 3.1 The save journals a fall as an authored world edit line.
- [x] 3.2 The dig path applies the falls to the tier.

## 4. Playtest (for the desktop session's playtest)
- [ ] 4.1 Dig under a beach's sand: the column above drops and draws right.
- [ ] 4.2 Place sand over a shaft and into a pond.
- [ ] 4.3 A guest sees a host's falls and the host a guest's.
- [ ] 4.4 Animated fall (design 5), after the owner sees 4.1.
