# Design: crop-water

Approved for build (owner, 2026-11-29: "Approved everything for build. Only
thing that I wanted extra was aquaducts (made of stone or wood)"). The rule
is the owner's (survey G16, quoted in the proposal); every number below is a
first guess, a recommendation taken (ask only with screenshots), tuned in
`farming.ron`.

## Context

- A crop's stage is derived from `Plot::planted_s` and the world time
  (`pbd_core::farming`, `FarmSettings::stage`); growing writes nothing.
- `crop-watering` (built 2026-11-28): F with a water bucket waters a crop,
  using a tenth of the bucket; a watered crop grows `water_speed` (2.0)
  times as fast for `water_days` (1.0); `Plot::watered_s` (serde default)
  records it, and `grown_from_s` folds the bonus. Watering is optional.
- Fertiliser (`sea-gathering` 6) moves `planted_s` back a third of the time
  left and adds one produce.
- A game day is `DAY_S` = 2,880 s of world time (48 minutes of play); a game
  hour is 120 s. World time passes only while the world is played.
- Rain at a place is `pbd_core::weather::rain_at(atmosphere, direction)`,
  0 to 1, from the live atmosphere (no history is kept).
- The noria and flume, and now the aqueduct, are `early-automation`'s.

## Goals / Non-Goals

**Goals**: crops need water; more water helps up to a point and too much
slows them; a dry crop says so with the hours it has left; every way of
watering is one rule; no crop in an existing save dies or slows on load.

**Non-Goals**: soil types holding water differently (a later idea); a
moisture number on screen (the owner: "trial and error, or look at the
wiki"); sprinklers and pipes (M20, later); weeds, pests.

## Decisions

### 1. Moisture: a level per crop cell, dried on world time

- Each plot has a moisture level `m`, 0 (dry) to 1 (waterlogged). It is
  stored only when something adds water or changes the cell's irrigation,
  as `(m, at_s)`: the level at a world time. Between those writes it is
  derived: `m(t) = max(floor, m - dry_per_day * scale * (t - at_s) / DAY_S)`,
  where `floor` is the irrigated level while the cell is irrigated (decision
  4) and 0 otherwise, and `scale` is the climate's (`dry_scale`: cold 0.7,
  temperate 1.0, hot 1.5). So a hot field dries in a little over a day and a
  cold one in nearly three.
- Water added above 1 is lost: the cell is waterlogged at 1.
- A new sowing starts at `sown_moisture` (0.4): enough for most of a game
  day before it needs water.

### 2. Growth follows a curve, rising to an optimum and falling past it

- The growth rate is a piecewise linear curve of moisture, in `farming.ron`
  as points `(moisture, rate)`; rate 1.0 is today's speed:

| Moisture | Rate | Reads as |
| ---: | ---: | --- |
| 0.00 | 0.0 | dry: no growth |
| 0.15 | 0.6 | barely damp |
| 0.35 | 1.0 | damp: today's speed |
| 0.55 | 1.5 | the optimum band starts |
| 0.75 | 1.5 | the optimum band ends |
| 0.90 | 0.7 | soaked |
| 1.00 | 0.4 | waterlogged |

- Growth is stored as `grown_s` (growth seconds at rate 1) as of `at_s`, and
  read in closed form: between writes `m` falls linearly in time, the curve
  is linear between its points, so the rate is piecewise linear in time and
  its integral is a sum of trapezoids. The stage is `grown_s + integral`
  over the crop's `days * DAY_S`, as `progress` is today. Growing still
  writes nothing.
- Validated at load: points ascending in moisture from 0 to 1, rates finite
  and at least 0, the rate at 0 moisture exactly 0 (dry stops growth); every
  other number positive and finite. Zero is a value, never a fallback.
- Fertiliser keeps its effect: feeding adds a third of the growth left to
  `grown_s` and one produce, as now.

### 3. "Needs water", 24 hours, then withered

- When `m` reaches 0 (and the cell is not irrigated) the crop stops growing
  and a countdown starts: `dry_hours` (24) game hours. The look-at line on
  the crop is "Needs water" over "{hours}h left" (whole hours, rounded up).
  Water before it runs out and the countdown is gone; the growth so far is
  kept.
- At 0 hours left the crop **withers**: a fifth stage, `Withered`, drawn as
  its own dry card (a baked sprite set per crop, as every stage is, in the
  ground's palette, no outline). The use key clears it and gives
  `withered_seeds` (1) seed back, so a lost field is not a lost line of
  seed. A withered crop never grows again, however it is watered after.
- Wither is derived from the stored state (the time `m` reached 0, plus 24
  hours), so a far field withers without anything being written; anything
  that adds water first folds the plot's state to that moment, so water
  arriving after the wither finds it withered and records `withered: true`.

### 4. How a cell is watered

| Source | What it does | Where it comes from |
| --- | --- | --- |
| Water bucket, F | adds `bucket_adds` (0.3); a tenth of the bucket, as now | `crop-watering` decisions 1 and 2, kept |
| Rain | adds `rain_per_hour` (0.08) times `rain_at` each game hour, on a cell open to the sky | the weather |
| Noria flume | holds the cells it waters at `irrigated` (0.65) while the noria turns | `early-automation` A4 |
| Aqueduct outlet | the same, on the cells round its outlet, while water runs in it | `early-automation` A10 |

- **Irrigation is a floor, not an addition**: an irrigated cell never dries
  below 0.65 (the optimum band) but rain or a bucket can still soak it past
  the band, so too much water is still possible by hand or in a storm.
- **Rain** counts only where the hourly step runs (decision 6): the loaded
  area round a player. A field nobody is near dries on its clock and gets no
  rain credit, because the atmosphere keeps no history to read back. This
  is a trade-off, stated: an irrigated field is the way to leave one.
- **The once-a-day limit on the bucket goes**: F waters any growing crop
  below 1, so over-watering by hand is the player's to learn.
- **Salt water waters nothing**: a sea bucket already does not water
  (`crop-watering` 1); a flume or aqueduct fed from salt water irrigates no
  cell, and F with one says "Salt water".

### 5. What the player sees

- **The soil**: a tilled cell under a crop is drawn in one of four bands
  from its derived moisture: dry (pale, cracked), damp, ideal (dark) and
  soaked (dark with a wet sheen). Two new 32 px tilled-soil textures (damp,
  soaked) in the ground's palette, drawn by a committed script in
  `tools/art/` with their manifest rows; dry and ideal are the two ends of
  them. This is how trial and error reads in the world.
- **The look-at line**: the crop's name and stage as now; "Needs water" and
  "{hours}h left" when dry; "Withered {crop}" when withered. No moisture
  number, no curve, no explanations on screen.
- **The field guide** (J, `plant-guide`'s Plants tab): one line per crop,
  "Water: best at {low} to {high}%", and one under it, "Dry for a day, it
  withers". Plain game text from the locale file.
- **The wiki**: `docs/wiki/farming/water.md` gives the exact curve, the
  drying rates per climate, what each source adds and the countdown,
  written by `tools/wiki/farm_water.py` from `farming.ron`, so the page and
  the game never disagree. This is the "wiki will say exactly" of the
  owner's note.

### 6. The hourly step, and one rule on the server

- `pbd_core::farming::water` holds the rule as pure functions: `moisture_at`,
  `rate`, `grown_at` (the closed form), `withers_at`, `add_water`,
  `set_irrigated`. No Bevy.
- **The `crop-water` world process** runs once a game hour (120 world s)
  over the plots in the loaded area: it samples rain at each open cell and
  each irrigation source's state, and writes one journal line per step
  holding every plot whose stored state changed (water added, irrigation
  started or stopped, a wither found), authored as the world (`@wcropwater`).
  Drying and growth are derived, never written.
- **The server** (the host in single player) is the only caller that
  writes. A joined player's F is `Request::Water { cell }`, accepted by the
  same `add_water` (`crop-watering` task 3.3, now part of this change).
  Clients draw stages, the soil band and the countdown from the records.
- **A test** holds the closed form to an hour-by-hour step over a season of
  mixed rain, buckets and irrigation, within one second of growth.

### 7. Old saves: nothing planted dies or slows on load

- **The first time a world opens under this rule**, one record is written,
  `crop_water { since_s }`, the world time at that moment, authored as the
  world's creation of a new version's state (the persistence rule for what
  is generated once when a world is first opened under a new version).
- **A plot with no moisture of its own** (every plot from before) reads its
  growth up to `since_s` by the old rule (`planted_s`, with `crop-watering`'s
  `watered_s` bonus and fertiliser, exactly as today), and from `since_s` as
  if watered to `migrated_moisture` (0.65, in the optimum band) at
  `since_s`. So on load every old crop is where it was, then grows a little
  faster while it dries, and needs water only about a game day and a third
  of play later, with its 24 hours on top.
- Nothing is written per plot on load: the plot's first write (a watering,
  rain, a harvest) folds it into the new fields.
- The new `Plot` fields (`moisture`, `moisture_s`, `grown_s`, `withered`)
  are serde defaults, absent in every old line. `watered_s` stays readable
  and is no longer written. A build from before this change reading a newer
  plot line ignores the new fields and grows it by `planted_s`, which the
  new build keeps writing as the sowing time, so a rollback loses nothing.

### 8. `assets/config/farming.ron`, the added shape

```ron
    // crop-water (survey G16): moisture 0 dry to 1 waterlogged.
    water: (
        curve: [(0.0, 0.0), (0.15, 0.6), (0.35, 1.0), (0.55, 1.5),
                (0.75, 1.5), (0.9, 0.7), (1.0, 0.4)], // (moisture, growth rate)
        dry_per_day: 0.5,        // moisture lost a game day, temperate
        dry_scale: (cold: 0.7, temperate: 1.0, hot: 1.5),
        sown_moisture: 0.4,
        migrated_moisture: 0.65, // an old save's crops, from `since_s`
        dry_hours: 24.0,         // game hours from dry to withered
        withered_seeds: 1,
        bucket_adds: 0.3,
        rain_per_hour: 0.08,     // at full rain, a cell open to the sky
        irrigated: 0.65,         // the floor under a flume or aqueduct
        step_hours: 1.0,         // the world process's period
    ),
```

`water_speed` and `water_days` stay in the file, read only for plots from
before `since_s`; `bucket_waterings` (10) is kept.

### 9. Game text

Locale keys, plain: `farm.needs_water` "Needs water", `farm.hours_left`
"{hours}h left", `farm.withered` "Withered {crop}", `farm.salt_water` "Salt
water", `guide.plant.water_best` "Water: best at {low} to {high}%",
`guide.plant.water_dry` "Dry for a day, it withers". `farm.watered`
"Watered {crop}" stays.

### 10. The time left, always (owner, 2026-12-05)

The owner: "before it said exactly what time it takes" (on a turnip whose
hint read only "Turnip is growing"). `Plot::ripe_in_s` answers from the
plot's water as it is, so a crop that will dry before it ripens has no
answer, and the hint fell back to the bare "is growing". Now that case says
the time it takes kept watered, `(1 - progress) x span`, in the same "ripe in
N game hours" line; a crop already dry still shows the needs-water line.
Still: `docs/screenshots/fixes-2026-12-06/05-crop-hint-ripe-in-hours.jpg`,
taken with `PBD_WATER_SHOT=hand:...` (measurement only: the hand left empty).

### 11. The bucket in hand on F (owner, 2026-12-05)

The owner, from play: "when I have bucket selected, F should be for
watering it (without dumping whole bucket)". The frame: a sown wheat plot
at night, the bucket the selected hotbar slot, the prompt "F Check wheat
Needs water 23h left", and the shovel drawn in the hand.

**Finding.** F's watering (`crop-watering` 1, `Act::Water`) is offered only
when the selected slot is a *bucket of water*. A full bucket aimed at a dry
crop offers "Water wheat" and takes a tenth of the bucket (pinned by the
test below, through the real offer and F path). An *empty* bucket, or a
bucket of sea water, fell through every watering arm to the crop's own
`Check` line, so the prompt never said why F would not water: the owner's
frame is the empty bucket (a right-click pour empties the whole bucket and
swaps it for an empty one, which is "dumping the whole bucket"). The drawn
shovel is a second finding: a bucket has no held model, and by
`dual-wield` design 0 the tool slot's tool is the one in hand when the
selected hotbar item is not a tool, a weapon or a light; the shovel is in
the tool slot, so it is drawn and the left button still digs with it.

**Fix.**
- With any bucket selected and the eye on a crop that can take water
  (growing, not ripe, moisture under full), F's prompt is "Water {crop}":
  - a bucket of water: the detail is the waterings left in it, "{n} left"
    (`farm.waterings_left`); F waters, a tenth of the bucket, as now;
  - an empty bucket: the detail is "The bucket is empty"; F says it and
    changes nothing;
  - a bucket of sea water: the detail is "Salt water"; F says it, as now.
- A full bucket waters `bucket_waterings` (10, in `farming.ron`, already
  defined by `crop-watering` 3) crops; sips drunk share it. The right
  button's pour keeps its own input and still pours the whole bucket.
- Bare tilled ground takes no water: moisture lives on a crop's plot, and a
  sowing starts at `sown_moisture`. Recommendation taken (ask only with
  screenshots).
- The hand: a bucket in hand is a baked model the owner has not seen, so it
  is not invented here ("Use approved models"; "Models are baked"). The
  held bucket (wood staves and iron bands in the settlement set, water
  showing while full, a glTF from a bake script in `tools/art/`) is drawn
  in a mockup beside today's hand first; until it is approved the hand
  keeps drawing the tool slot's tool, which is the tool the left button
  works. Task 5.4.

### 12. A bucket in hand, and a watering can (owner, 2026-12-05)

The owner, from play: "bucket needs held model, we should make a watering
bucket thing too, so the player can't spill it all over. this would need to
be added in addition to bucket mission". The ask is the request to build
both; it replaces design 11's "mockup first" for the held bucket, and the
stills below are the look check (recommendation taken, ask only with
screenshots).

**The held bucket.**
- A baked glTF, `assets/models/props/held_vessels.glb`, written by
  `tools/art/vessel_models.py` (CLAUDE.md "Models are baked"). The bucket
  is its icon's: a coopered wooden body, wider at the mouth, its staves and
  two iron bands painted in the settlement set's `barrel` texture (mapped
  once round and once up, so the bands sit where the icon has them), a rope
  bail (`rope`) arched over the mouth from two lugs that grow out of the
  rim's lip. One lathed body, smooth round its curve and hard only at the
  rim and the base.
- Three variants by fill, separate baked meshes: empty (the inside and the
  floor in the staves), water (a surface a little below the rim in the
  settlement `still_water`), and sea water (the same surface in a new
  `sea_water` 16 px texture, greyer and greener, drawn by
  `tools/art/vessel_art.py` with its manifest row). The variant shown is
  the selected good: `bucket`, `water-bucket`, `sea-bucket`.
- **Hung from the fist as the lantern is** (`held::light`'s hold and
  hanging frame): the pickaxe's fist closed on the bail, the bucket under
  it with the eye's up. Unlike the lantern's, the bail runs away from the
  eye (`held.ron`'s `vessel`: grip (0.4, -0.1, -0.64), bail (-0.7,
  -0.05, 1.0)): carried alone it is in the right hand at the right of the
  view, the right arm up from the bottom-right corner as the tools' is,
  gripped from its right side, the water showing over the rim (owner,
  2026-12-06, on the first stills: "right hand should be holding the pot
  from the right side, if only one hand carrying", "the right hand is
  coming from left side in this picture which is wrong"; the lantern's
  own hold put the sleeve across the whole view). A bucket is **held, not worked**, as a
  light is (`dual-wield` 3c): with a tool in the tool slot it is drawn in
  the left hand and the left button keeps the tool; with none it is in the
  right hand and the fist is put away. It sways with the held lights'
  breath. Drawn only: no rule reads it.
- **Lit as the terrain is:** its materials join `HeldMaterials`, which
  `light_held` lays the field's light at the eye over, as the tools, the
  torch and the weapons are; in shade or at night it is as dark as the
  ground. It casts no shadow (first person).

**The watering can.** A new item, two goods as the bucket is (the fill is
the good, so the slot's icon shows it): `watering-can` (empty) and
`full-watering-can` (fresh water), each stacking to 1, appended to the
goods table so no saved code moves.
- **Made at the workbench** from `planks` 4 and `rope` 1, the bucket's
  station and stuff: a coopered wooden can, which the farming branch can
  make before any smelting (recommendation taken, ask only with
  screenshots; the carpenter is phase 3's).
- **Filled from water as the bucket is**: the right button on fresh water
  takes the source the eye meets (`liquid::bucket`, the bucket's own rule)
  and swaps the empty can for a full one; at a finished well F fills it
  (`well::draw`) and the well is not used up. **The sea refuses it
  plainly**: on salt water the right button says "Salt water" and takes
  nothing; there is no can of sea water.
- **F waters a crop** as the bucket does: the prompt is "Water {crop}" with
  "{left} of {all} left", F adds `bucket_adds` to that plot, and the last
  watering swaps the can for an empty one. An empty can says "The can is
  empty". The can holds `can_waterings` (10, `farming.ron`), and its fill
  is its own record, `watering-can` (by player, `BucketSips`' `watered`), so
  a bucket's sips and a can's waterings never share a count.
- **It never spills**: the right button with a full can pours nothing and
  places no water; it is never drunk from; nothing but F on a crop empties
  it.
- **One rule:** `pbd_core::farming::water::Vessel` names the bucket and the
  can, their empty and full goods, their record and their waterings, and
  what filling gives (a can at the sea: refused). `accept::water`, the
  server's `water` and `draw_water`, and the client read it; single player
  goes through the server's rule as now.
- **Its look:** its own baked model in the same file, a coopered body in
  `barrel` narrowing a little to a closed top, a carry handle arched over
  the top in `timber`, a spout from low on the body up past the rim in
  `plank`, and a rose at its end, every part one fitted form (the spout
  tapers out of the body, the handle's feet blend into the top). Full, a
  disc of `still_water` shows in the filling hole. Held by its handle as
  the bucket by its bail. The spout runs across the handle (+z in the
  baked file), so in the right hand it points ahead and to the left, in
  view and clear of the forearm; mirrored into the left beside a tool it
  points ahead and to the right.
- **Its icon:** 16 px pixel art in the bucket icons' palette with the 1 px
  outline of the UI rule, empty and full (the full one with water at its
  mouth and a drop at the rose), by `tools/gen_item_icons.py` beside the
  bucket's own.

**The missions** (`starter-missions` design "The watering can after the
bucket"): finishing "Water the field" unlocks the can's recipe, and a new
Farming step after it, "Water with a can", asks for a can made and three
crops watered with it.

**Saves.** Two goods appended, one record kind new (`watering-can`, schema
1; none reads as a can with nothing used), the recipe and the
mission appended by id. Nothing an older save holds is read differently;
an older build reading a newer save meets two unknown goods, as with every
appended good.

## Risks / Trade-offs

- **Crops can now be lost.** A field left alone withers in a little over two
  game days (under two hours of play). That is the owner's rule; the
  noria and the aqueduct are the answer, and the starter missions' farming
  step teaches the bucket.
- **Rain is local.** It waters only where the step runs. A player who
  expects a storm to water a far field will find it dry; the wiki says so.
- **The closed form is more arithmetic than today's.** A trapezoid per
  curve segment per read; a few hundred plots in view is still small, but
  the stage of a crop in view is cached per frame as it is now.
- **The starter mission "farm x plants"** gets harder; its counts stay,
  and its help line gains "Water it" (a locale key).

## Migration Plan

- First open under this build: one `crop_water` line; nothing per plot.
- Rollback: an older build ignores the new fields and the new record and
  grows every crop by `planted_s`.
