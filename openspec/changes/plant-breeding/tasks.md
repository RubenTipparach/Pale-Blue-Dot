## 0. Mockups, before build

- [ ] 0.1 Botany missions tree mockup, its own page (as `town-missions-tree`'s); on the tracker when published
- [ ] 0.2 Breeding bench and trait card mockup (bench panel, hand lens card, guide Strains page, struck crop); on the tracker when published
- [ ] 0.3 Survey questions (design, open questions) with the mockups' screenshots; fold answers back
- [ ] 0.4 Owner approves both mockups

## 1. Core (`pbd-core`)

- [ ] 1.1 `botany` module: `Traits`, `Strain`, `StrainId`, strain book with ordered ids
- [ ] 1.2 `assets/config/botany.ron`, validated, with units; defaults test
- [ ] 1.3 `Stack::strain`, `Plot::strain`, `Plot::pest` (serde default); stacks merge by strain
- [ ] 1.4 Trait effects in growth, the sowing climate check and harvest produce
- [ ] 1.5 Seeded cross draw, trait budget, selfing and stability, naming
- [ ] 1.6 Wild variants from world seed and cell
- [ ] 1.7 Pest roll, spread, spray guard, Explorer scale
- [ ] 1.8 Botany mission tree and unlocks
- [ ] 1.9 `Request::{TakeCutting, Cross, NameStrain, Treat}` and server handlers
- [ ] 1.10 Unit tests: old save reads wild; replayed crosses equal; budget; stability; pest scale; refusals

## 2. App (`pbd-app`)

- [ ] 2.1 `SaveSession::decide_cross` and the others through the server
- [ ] 2.2 Bench panel, hand lens card, plant guide Strains page
- [ ] 2.3 Pest tint and baked spotted stage sprites, lit like the terrain
- [ ] 2.4 Locale keys (design 14); the lint passes
- [ ] 2.5 Strain book saved as a stored record; app tests

## 3. Desktop playtest (for the desktop session's playtest)

- [ ] 3.1 Cross, grow, stabilise and name a strain; screenshots
- [ ] 3.2 A pest strike and spray; screenshots
- [ ] 3.3 Joined game: cross and name through Requests
