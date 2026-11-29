## Why

Owner, 2026-11-29: "Would like a whole botany mission/research tree to breed
plants and make a plant that can grow in more climates, requires less water,
faster growing, and resistant to pests etc".

Today a crop is fixed by its species (`farming.ron`: days, produce, seeds,
climates). Every wheat seed is the same wheat. There are no pests, so there
is nothing for resistance to answer to, and nothing in the game rewards
working on a crop over many harvests.

## What Changes

- **Strains.** A sown crop and the seed it gives carry a strain: a record of
  five heritable traits (climate reach, water need, growth speed, pest
  resistance, yield). Every seed that exists today, and every wild seed, is
  the species' wild type.
- **Crossing.** Two ripe plants of one species, in plots side by side, can be
  crossed at a botany bench: the player brings a cutting of each, the server
  draws the offspring's traits, seeded, and hands back seeds of a new strain.
  Grown and re-crossed with itself over generations, a strain becomes stable
  and breeds true.
- **Naming.** A stable strain gets a name the player types ("Ruben's Wheat"),
  kept in the world's strain book and shown on its seed.
- **Pests, minimal.** Blight (wet seasons, warm and temperate climates) and
  aphids (dry, warm seasons) may strike a growing crop. A struck crop stops
  growing and loses yield until treated or harvested. Pest resistance cuts
  the chance. Pests are off for nothing: Explorer worlds get them too, mild.
- **Research tools.** A hand lens shows a plant's trait card; the botany bench
  crosses and stabilises; the plant guide lists the strains the player has
  bred.
- **A Botany mission branch**, separate from the starter tree as the town
  tree is: from first cutting to a named, stable, all-climate strain, with
  unlocks along it (the hand lens, the bench, the greenhouse frame, pest
  spray).
- Tunables in a new `assets/config/botany.ron`, with units; every word from
  the locale file.

Not in this change: trees and saplings are not breedable yet (see design 9);
no gene-level genetics; no pests on wild plants or trees.

## Capabilities

### Modified

- `player/farming`: strains, traits, crossing, pests.
- `player/missions`: the Botany mission tree.

## Impact

- `pbd-core`: `farming` (strain on `Plot`, trait maths, pest roll),
  `inventory` (`Stack::strain`, serde default), new `botany` module (strain
  book, cross, stabilise), `missions` (botany tree), `net::protocol`
  (`Request::TakeCutting`, `Request::Cross`, `Request::NameStrain`,
  `Request::Treat`).
- `pbd-app`: bench panel, hand lens card, plant guide strains, saves (strain
  book stored record).
- Saves migrate forward: absent strain reads as wild type; no generator
  version changes (strains are player-made records, not seed-derived).
- Two mockups before build (owner, 2026-11-29: "Botany missions tree would
  be a whole nother mockup"): the Botany missions tree on its own page, and
  the breeding bench and trait card UI; each on the tracker when published.
