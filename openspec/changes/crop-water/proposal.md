# Proposal: crop-water, crops need water

Status: **approved for build** (owner, 2026-11-29: "Approved everything for
build. Only thing that I wanted extra was aquaducts (made of stone or
wood)"). Phase 4a. The game code starts after this write-up.

## Why

The owner answered the phase 4a survey on 2026-11-29. Question G16 asked
what watering does, with the noria and flume screenshots (M20's Automation
tab); the recommendation was "Crops grow 1.5 times as fast". The owner chose
**"Crops need water to grow"**, with the note, verbatim:

> Crops without water will have : need water 24 hours left.
>
> More water speeds up growth, too much water slows growth. The player will
> need to figure out by trial and error, or look at the wiki will say exactly

That changes farming, which is built (`farming-and-smelting`, with
`crop-watering`'s F watering from the bucket, built 2026-11-28). Today a
crop grows on world time whether or not it is watered, and a watering only
makes it grow faster for a day (`crop-watering` decision 3: "Watering is not
required: a dry crop grows as it always did"). The owner's answer replaces
that rule, so it gets a change of its own rather than a line in
`early-automation`.

## What Changes

- **Every crop cell has a moisture level**, 0 (dry) to 1 (waterlogged),
  stored with the plot when it changes and dried on world time between
  (derived, so a growing field writes nothing).
- **Growth follows moisture**: a curve in `farming.ron` (moisture to a
  growth rate), rising to an optimum band and falling past it. Dry soil
  stops growth. Too wet slows it. The curve's numbers are not shown in
  play: the field guide's Plants tab and the wiki page give them, as the
  owner asked.
- **"Needs water"**: when a crop's moisture reaches 0, the look-at line says
  "Needs water" and "{hours}h left", counting down from 24 game hours (one
  game day, 48 minutes of play). At 0 hours left the crop withers; a
  withered crop is cleared with the use key and gives one seed back.
- **How a cell is watered**: F with a water bucket (`crop-watering`, kept:
  one tenth of the bucket), rain on the cell, a noria's flume or an
  aqueduct's outlet (`early-automation`). Salt water waters nothing.
- **Old saves**: a crop planted before this change does not dry out or die
  on load. The first time a world opens under this rule, one world-wide line
  records that moment; a plot with no moisture of its own reads as at the
  optimum from then, and its growth before then is read under the old rule.
- **One rule on the server**, `pbd_core::farming::water`, pure, run by the
  host in single player; a joined game's F watering becomes
  `Request::Water` (`crop-watering` task 3.3).
- **A bucket in hand and a watering can** (owner, 2026-12-05; design 12):
  the bucket is drawn in hand as a baked model by its fill, and a watering
  can, made at the workbench once "Water the field" is done, waters crops
  as the bucket does but never pours, never places water and refuses salt
  water.

## Capabilities

### Modified Capabilities

- `player/farming` (the delta of `farming-and-smelting` and
  `crop-watering`, both built and not yet archived): crops grow by their
  moisture; a dry crop counts down and withers. The delta here is ADDED
  requirements, because the capability has no main spec yet; at archive the
  older "A crop grows on world time" requirement and `crop-watering`'s
  "grows `water_speed` times as fast" line are replaced by these.

## Impact

- `pbd-core`: `farming::water` (the moisture clock, the curve, the closed
  form growth, wither), `Plot` fields with serde defaults, the world's
  `crop_water_since` record, `FarmSettings` tunables, validated.
- `pbd-app`: the look-at line, the tilled soil's wet look, the withered
  stage's card, rain sampled over loaded fields, F watering through the
  server.
- `assets/config/farming.ron`, `assets/locale/locale_en.yaml`, the field
  guide's Plants tab (`plant-guide`), `docs/wiki/farming/water.md`
  (generated from `farming.ron` by a script, so its numbers never drift).
- `early-automation`: the noria, flume and aqueduct water cells by this rule
  (its old "a watered crop grows 1.5 times as fast" is replaced).
- No save is reset and no planted crop dies on load (design 7).
- Design 12: two goods appended (`watering-can`, `full-watering-can`), a
  `watering-can` record, a recipe and a mission appended;
  `held_vessels.glb` from `tools/art/vessel_models.py`, the can's icons
  from `tools/gen_item_icons.py`, a `sea_water` texture from
  `tools/art/vessel_art.py`; `held::vessel`.
