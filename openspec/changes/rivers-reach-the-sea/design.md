# Rivers reach the sea

## 1. The owner's words

2026-12-04: "there are rivers in the game that dont pour out to sea, we
wneed to make it touch the sea".

The goal: every river's water reaches and joins the sea, or a lake that
itself drains to the sea, with no dry gap, no step up and no water wall at
the mouth.

## 2. The instrument

`crates/pbd-core/src/rivers/mouths.rs`, test `where_rivers_end` (ignored;
`cargo test -p pbd-core --profile fast --lib -- --ignored --nocapture
where_rivers_end`, about 12 s; `PBD_MOUTH_VERSION` picks the version).

**What it measures.** A mouth is a river cell of the drainage map whose
downstream cell is a sea cell. For every mouth of a world it floods the
columns the generator makes:

- from the wet columns of the channel's core in the upstream quarter of the
  river's last reach;
- through columns that hold water (a river's sources, or ground under the
  sea's level, as `column::generate_solid` fills it) whose surface is no
  higher than the column before, so the water never steps up;
- on a grid 1.4 m apart (half a cell), moving between the four neighbours,
  so a way through is at least half a cell wide;
- until it meets water 6 m deep (the open sea: a channel's bed is 3 m under,
  a river's 2 m) or has covered 200,000 columns (a body of water of its own).

A flood that runs out is a river that ends short, and it is sorted by what
stopped it: its own raised banks over ground that is under the sea without
the river (flooded again with those taken off); landlocked sea-level water
(in a noise channel or not); dry land; or no water in the reach at all. It
also records the lowest surface the water reached and the tallest step from
a river's water down onto natural sea-level water.

It reads the generator's own functions (`carve_near`, `top_near`, the
column's sea rule), not a copy of them. It samples points, not the hex
cells themselves, which is why the grid is finer than a cell.

## 3. What it found (version 16)

| World | River cells | Mouths | Reach the sea | End short |
| --- | ---: | ---: | ---: | ---: |
| Default (seed 0x5eed2026) | 5,025 | 280 | 146 | 134 |
| Seed 0x11112222 | 1,597 | 197 | 105 | 92 |
| Seed 0x0badcafe | 2,717 | 207 | 78 | 129 |
| Seed 0x7e575eed | 2,358 | 217 | 110 | 107 |

| Cause | Default | 0x1111 | 0x0bad | 0x7e57 |
| --- | ---: | ---: | ---: | ---: |
| Ends in a landlocked pool of a noise channel | 131 | 89 | 125 | 101 |
| Ends in a landlocked hollow that is no channel | 0 | 1 | 0 | 0 |
| Its own bank or levee stands over the sea's shallows | 3 | 2 | 4 | 6 |
| Stops against dry land short of any sea-level water | 0 | 0 | 0 | 0 |
| No water in its last reach (a dry bed) | 0 | 0 | 0 | 0 |
| Its water never comes down to the sea's level | 0 | 0 | 0 | 0 |
| Stopped by a length cap | 0 | 0 | 0 | 0 |

The causes the brief asked about, one by one:

- **A pit or basin with no outlet.** Not for the river's own line: the
  priority flood crosses a hollow at its spill. But the flood starts from
  every lattice cell under the sea's level, and a basin under the sea's
  level is such a cell, so the river ends in it. That is the landlocked
  pool rows: 131 and 0.
- **A length cap.** There is none.
- **The last cells not carved down to sea level, or the water ending inland
  while the bed continues.** Not as a dry gap: where the water's top comes
  to 0 the bed is 2 m under the sea and the sea's rule fills it. Every short
  river's water did come down to the sea's level, and none of the 146 that
  reach the sea steps down onto the sea's own water: no water wall was
  found at a mouth. (A river does fall into its own sea-level stretch
  inland, by as much as 39 m in one reach where its line crosses a noise
  channel's canyon. That is a waterfall, version 11's, and is not changed.)
- **A beach or sand band between the mouth and the sea.** Yes, 3: the
  valley's banks rise to the levee (a layer over the river's level) all
  round the end of the last reach, and the levee is raised wherever the
  ground is over 1 m under the sea. In the shallows it stands as a bar
  between the channel and the sea. The line also wanders up to 7 m off the
  sea cell's centre.
- **A lake with no outflow.** The same as the first: 131.

On the lattice the default world has 1,701 bodies of sea-level water with
no deep cell (4,565 cells). 200 of them have a river ending in them. Many
of the 1,701 do join the sea through a strait the 42 m lattice cannot see,
which is why the instrument floods columns instead of counting lattice
bodies.

## 4. Which parts are generation and which are drawing

All of it is generation: where the drainage map ends a river, and the
ground `carve` makes at the mouth. No measured cause is in the water's
mesh. Reading `far_surface`, `flood_top` and the column's water found no
place where the cells join and the drawn sheet stops: sea-level water in a
channel is the column's sea water, drawn as the sea is. So:

- **New worlds (version 17):** everything below.
- **Every world, old saves included:** nothing. There is no drawing fix to
  make.
- **Old worlds (versions 8 to 16):** keep their rivers cell for cell. A
  river of theirs that ends in a landlocked pool cannot reach the sea
  without cutting new ground, and their ground is not edited. This is the
  known limit.

## 5. Version 17

`RiverSettings::V17 = { to_sea: true, ..V11 }`; `TENEBRIS_V17 = { rivers:
Some(V17), ..TENEBRIS_V16 }`; `GENERATOR_VERSION` 17. Version 16 and every
version before it reads `to_sea: false` and takes the code path it had.

**5.1 A river ends only at the open sea.** `RiverMap::build`, under
`to_sea`:

1. Flood as before, from every lattice cell under the sea's level that is
   not a lake (none are, the first time).
2. For the sea cell each mouth ends at, not yet proven: flood the ground
   without rivers from its centre, by the instrument's own rule (1.4 m
   grid, four neighbours, to water 6 m deep or 200,000 columns). If it
   reaches the open sea the cell is proven sea. If it runs out, the cell is
   a **lake**, and so is every lattice sea cell whose centre's column the
   flood covered.
3. If any lake was found, flood again with the lakes as land, and repeat
   until no mouth ends in an unproven cell. The order is fixed (mouths by
   index), so the map is the same however many threads build it.

A lake cell is land to the flood: it drains down the lowest way out, as any
hollow does, and a lake cell a river runs through is a river cell. Lakes no
river reaches are not looked for and stay as they are.

The ground the proof floods is the ground without rivers, a pure function
of the direction. A river's levee can still stand over the sea's shallows
beside a reach that is over the sea (5.4), so the proof is not the last
word: the test floods the ground with every river cut (design 8), on four
worlds.

**5.2 At the sea's level from a lake on, and at the mouth.** A lake cell a
river runs through, and every river cell downstream of it, has level 0 in
the map, so the ceilings (`fill_ceilings`), which never stand over a cell's
level, are 0 from the lake to the sea: the channel there is the sea's own
water, 2 m deep, with no step up. A mouth reach's last two ceilings (a
quarter of the reach, 10 m of a 42 m one) are 0 too. A river that enters a
lake, or comes to a mouth still over the sea, falls before that, as any
reach meets a lower one.

**5.3 The mouth runs straight in.** On a mouth reach the line's wander
eases to nothing at its end (times `1 - t`), so the channel ends on the sea
cell's centre, which is under the sea.

**5.4 No bar.** Under `to_sea`, where the ground without the river is under
the sea's level, `carve` reads the highest river water there and for two
cells up the river (`water_near`: the reach's ceiling at the point, the
ceilings one and two cells upstream, and by a reach's start whatever falls
into it). Where that is at the sea's level it never returns ground higher
than the ground without the river: no bank, no levee, no bar across a mouth.
Where it is over the sea, a fall's foot, the levee stays but only a layer
over that water, or the river would run out over the shallows (a levee
dropped under a fall leaves its foot open on the low side). Measured on the
four worlds: 32 of 84,035 under-sea columns within three cells of a mouth
keep such a levee (11, 1, 4 and 16).

Everywhere else the levee stands a layer over the reach's own water (its
ceiling at the reach's start, and its feeders') instead of over the lattice
level, which in a hollow is the spill and can be many metres over the
water: without that a lake's way out would run between dykes as high as its
lip.

**What a new world gets.** A river that met a landlocked pool now leaves it
by a channel at the sea's level, cut through whatever stands between the
pool and the sea. Through a ridge that is a gorge, as a noise channel is
one already. The other shape, a lake filled to its lip with a river running
out over it, needs lake water above the sea's level, which the column's
sea rule does not make; it is not this change. Recommendation taken (ask
only with screenshots); the desktop's screenshots of a few new mouths and
lake outlets go to the survey if the gorges read badly.

**The other planets.** Sequoia, Solaria and Metropoline name
`TENEBRIS_V16`'s rivers and keep them. Version 17's rivers for them are new
generator ids, a task left open.

## 6. Saves, climate, sites, cache

- **Saves.** A world names its version; 16 and before are untouched. Pinned
  before 17 lands: `version_16_keeps_its_ground` (heights and biomes, top
  blocks, sea places, and the land digest on 200,000 directions).
- **Climate.** `climate_ground` reads version 17 with version 11's rivers,
  so its settled climate is version 16's, and `settled-g17-l3` and `-l5`
  are copies. A test holds the two climate grounds equal.
- **Sites.** `site_ground` has no rivers, so version 17's towns are version
  16's.
- **The river cache.** A lake is found again from the filed nodes (a river
  cell whose own ground is under the sea), so the file's format does not
  change. The settings' new field moves every version's cache name once.
- **Cost.** Measured on the cloud container (4 threads, `fast` profile,
  `rivers::mouths::how_long_the_map_takes`): making the map the first time
  takes 3.1 s on version 17 against 0.7 s on 16 (the proofs at the mouths,
  and the floods run again as lakes are found); it is then read from its
  cache file. The ceilings, made on every launch, take 0.25 s against
  0.19 s. Frame cost is not touched and was not measured.

## 7. What version 17 measures

The same instrument, `PBD_MOUTH_VERSION=17`:

| World | River cells | Mouths | Reach the sea | End short |
| --- | ---: | ---: | ---: | ---: |
| Default | 6,276 | 212 | 212 | 0 |
| Seed 0x11112222 | 2,270 | 169 | 169 | 0 |
| Seed 0x0badcafe | 3,662 | 146 | 146 | 0 |
| Seed 0x7e575eed | 3,050 | 183 | 183 | 0 |

There are fewer mouths and more river cells because rivers that ended in
pools now run on, and join each other on the way.

## 8. Tests

- `rivers::mouths::version_17_s_rivers_all_reach_the_sea`: on the default
  world and the three seeds, every mouth's water reaches the open sea, none
  ends short, and none steps down onto natural sea-level water.
- `rivers::mouths::version_17_s_mouths_meet_the_sea_at_its_level`: at every
  mouth the channel's last column holds water at the sea's level and
  touches natural sea water; ground under the sea within three cells of
  the end is raised only at a fall's foot, a layer over that water.
- `rivers::mouths::version_16_still_has_its_short_rivers`: the old path is
  the old path (134 of 280 on the default world).
- `rivers::mouths::version_17_s_rivers_never_rise_downstream`, and
  `version_17_s_map_is_the_same_on_one_thread`.
- `rivers::tests::a_course_runs_from_its_source_to_the_sea`: the owner's
  river of `river-cache` (20.885 -6.393) is one of the short ones. On
  version 16 it is 1.6 km and ends in a landlocked pool; on 17 it is 2.2 km
  and ends in the sea.
- `planet_gen::tests::version_17_is_version_16_off_its_rivers`: only the
  rivers differ; the climate's and the sites' ground are version 16's; off
  the rivers every altitude, biome and top block is version 16's.
- `planet_gen::tests::version_16_keeps_its_ground`, and the digests of
  versions 4 to 15.
- Two of the app's tests pick their places by stepping through the default
  world's rivers and dry columns, and version 17 moved the picks:
  - `river_tier_tests::falls` landed on a reach in a sea-level canyon
    beside a swamp on the plateau over it, whose pools spill flowing water
    outside any river's banks. The same tier fails the same way on version
    16's rivers (61 flowing cells), so it is the swamp's, not this
    change's; it is listed in tasks 6. The anchors now skip a fall with a
    swamp within 120 m, or whose water is not over the sea in the ground
    as made.
  - `landing_replay::a_sequence_of_edits_applied_in_order_is_the_tier_built_with_them`
    picked a dry column on a river's levee and dug it: a tier built from
    cold settles the water that lets out, an applied edit leaves it to the
    liquid rule's ticks. Its dry columns are now ones with no river's bank
    within 12 m.
  - `river_walk::tests::the_owner_s_river_is_walkable_on_its_bank` reads
    the owner's river's new length, 2.2 km.

## 9. Where a river meets the sea (the owner, 2026-12-05)

The owner, playing a version 17 world at `--at 13.620 8.303` (the map's
13.620S 8.303E, 0.6 m up, in rain): "where river meets ocean can be done
better". In that frame a river comes down a small fall into a pool, then its
water sits as flat sheets at different levels stepping toward the sea, with
hard straight-cut edges, translucent planes stacked over one another, blocky
sand between them, a flat cut where the river's top meets the sea's, and no
flow or foam where they join.

### 9.1 The instruments

- `rivers::mouths::a_mouth_s_profile` (pbd-core, ignored;
  `PBD_MOUTH_AT="lat lon"`, `PBD_MOUTH_VERSION`): the river's last cells
  (level, half width, the eight ceilings of each reach) and the generator's
  columns every half cell along its line: ground with and without the river,
  the water's top, whether the ground without the river is under the sea.
- `rivers::mouths::some_mouths` (ignored): every 15th mouth of a world at
  its last cell's centre, as `--at` takes it, with its last two reaches'
  ceilings.
- `planet::column::river_tier_tests::a_mouth_s_water` (pbd-app, ignored;
  `PBD_MOUTH_AT`, `PBD_MOUTH_R`): a fresh fine set built round the place, as
  the game builds it, and every wet cell within the radius: its top water
  layer over the sea's, what it is (a source, a flowing level, falling), the
  top as the mesher DRAWS it (`water_flow::drawn_top_m`; the sea's own top is
  the sheet's, 0), its ground, and whether the sea's sheet is listed over it.
  Then every pair of wet neighbours whose drawn tops differ by more than
  0.3 m.

Measurement instruments only: they change nothing the game does.

### 9.2 What they found

**The owner's mouth** (version 17, default world). The river's last reaches
have the ceilings `[23, 22, 20, 18, 10, 3, 0, -2]` and then all under 0: it
runs off a plateau into a sea-level canyon of version 7's noise channels,
falling 18 m in its last 15 m (falls of 8, 7 and 3 m), then runs 42 m at
the sea's level to the sea cell. In the fine set round the spot (40 m):

| Water | Cells | Drawn top over the sea |
| --- | ---: | --- |
| The sea's own top | 349 | 0 |
| The fall's runs and pools (layers 3 to 18) | 16 | 3.6 to 18.5 m |
| **Flowing water on the sea's layer, levels 6 down to 0** | **13** | **0.91 down to 0.07 m** |

So, walking up the river from the sea, the owner's "sheets at different
levels stepping down" are:

1. **The fall's pools**, the river's own levels at the coast: +18, +10, +5
   and +3 m in 15 m, flat pools with white falling faces between. The
   river's ceilings step that fast because the canyon's rim falls away
   under them as the river nears the sea (each sample is the lowest bank
   less a layer). This is the waterfall's look and the generator's levels,
   not the seam.
2. **The spill, a tongue** (the 13 cells). Where the fall lands on the sea's
   water the liquid rule spreads it as flowing water over the sea's top
   layer, a level less a cell (Luanti's rule, kept): a ramp of river water
   one or two cells wide and seven long, from 0.91 m over the sea at the
   fall's foot down to 0.07 m at its tip. Its sides are the canyon's ground
   (one layer or more over the sea; what each cell has round it, read by the
   instrument), so it meets the sea's open top only at its tip.
3. **The sea** at 0, listed over the bay the canyon opens into.

The mesher draws the tongue as Luanti draws flowing water: a corner's level
is the mean of the flowing cells round it, coming down to the floor (2 cm)
only where two of its three cells are open. So wherever a tongue cell and
two of its own sit round a corner on the sea's open top, the corner stands
as high as the tongue and its edge drops straight to the sea: a translucent
skirt. At the owner's mouth that is the tip only (0.07 m); at a wider spill
it is the whole of its open side (below).

Pairs of wet neighbours whose drawn tops differ by over 0.3 m: 18 at the
owner's mouth, all of them the fall's (1.9 to 7.6 m) bar two of 0.9 and
1.0 m at the fall's foot.

**Two other mouths** of the default world, the same instrument at 60 m:

| Mouth (`--at`) | Its last ceilings | Tongue cells | Steps over 0.3 m (onto the sea's top) |
| --- | --- | ---: | ---: |
| -50.25 -22.25 | `[-1, -1, -1, -2, -4, ...]`, a fall beside it | 21 | 36 (9) |
| 17.25 41.75 | `[19, 16, 7, 1, 0, -2, -4, -4]` | 17 | 147 (33) |

Every tongue has the same shape: levels 6 to 0, drawn 0.9 to 0.07 m, and at
both it runs in a slot of the coast's ground and meets the open sea at its
tip. The steps counted are, again, the falls' and the slot's ground.

**Where the rivers' water comes down to the sea.** Of every 15th mouth of
the default world (15 mouths), 10 are wholly at the sea's level for their
last two reaches (rivers out of a lake, which run at the sea's level from
the lake on, design 5.2: their water is the sea's own, one surface
already), and 5 come down to it by a fall of 7 to 33 m in their last reach:
a coast of cliffs, or a noise channel's canyon. None steps down a coastal
plain metre by metre. So the steps the owner saw are not the river's levels
easing down a plain too fast: its levels already meet the sea's (design 7).
Where they fall at the coast they fall as a staircase of pools, and that
staircase is what reads as stacked sheets.

**The sand.** The blocky sand between the sheets is the channel's bed and
banks at whole-metre layers: a cell of ground at 0 to 1 m standing in the
sea-level channel by the fall's foot. Generation, not drawing.

**Not the cause.** No cell measured has two surfaces drawn over it: the
sea's sheet is not listed over the tongue (on every tongue cell at the three
mouths), so the sea's top under it is not drawn too. The "stacked" look is
the staircase of pools, the tongue's ramp, and the bed's whole-metre blocks
seen through the clear water.

### 9.3 The plan, part (a): built after this write-up

**(a1) The tongue comes down to the sea's top (drawing, every world).** On
the sea's layer (the first over the sea's level), a corner of a water top
that touches an open sea top (a cell with neither ground nor water on the
sea's layer, and water under it) is drawn at the sea's level, the sheet's
height, instead of the mean of the flowing cells round it. A side face of
such a top over open sea then has no height and is not drawn. So the tongue
is one surface sloping from its root down to the sea at every edge it shares
with it, with no skirt and no step at the seam.
- Corners a fall touches (`near_fall`: falling in, on or under a cell round
  it) are left as they are: the fall's lip, sheet and foot are the waterfall
  rule's, and their look is the owner's (CLAUDE.md, "Waterfalls are designed
  in a mockup first").
- Drawing only. The rule's water, the save, the liquid tick are untouched;
  `drawn_top_m` reads the same corners, so the eye goes under where the
  drawn top is.
- It holds for every generator version, old saves included, since nothing
  generated moves.

**(a2) The seam's colour and flow.** The tongue's top streams along its
slope (`flow_lane`) and the sea beside it does not; with the corners at the
sheet's height both are the same shader's water, so their colour meets at
the seam (the depth tint reads the bed under each). A band of foam where
fresh water runs into the sea is a new term in the water's fragment, and
reusing the fall lip's froth (`flow_uv.z`) would put the fall's look at a
mouth, which is the waterfall rule's. **Not built:** it goes with the
mockup of 9.4 if the owner wants it.

**(a3) An estuary bed, version 18 (planned, not built).** The mouths
measured come down to the sea by a fall or are already at its level, so a
bed that widens and shallows would change how the sea-level stretch and the
beach beside it look (sand at one level, banks blending into the beach), not
the seam. It is a generation change, a new generator version beside 17
(CLAUDE.md, "Saved games survive every change"): on a mouth reach whose
water is at the sea's level, the valley widens to twice the river toward the
sea cell, its bed rises from 2 m under the sea to 1 m, and the banks run
down to the beach's own height instead of the valley's rim. It waits:
recommendation taken (ask only with screenshots), since version 17's mouths
are a day old and the seam is what the owner pointed at; the desktop's
screenshots after (a1) say whether the sand still reads badly.

### 9.4 Part (b): how falling water looks (mockup first)

The fall upstream of the owner's mouth, and the falls at the five mouths of
fifteen that drop off a cliff, are the waterfall rule's: their froth, lip,
foot, splash and mist. Nothing in (a) changes them.

Measured, the staircase of pools (9.2, item 1) is most of what the owner
saw, so (b) is needed for the mouth to read well, and it is two things:
- **Where the river's levels step** (generation, a version beside 17): a
  river that meets a sea-level canyon could cut its last reach down to the
  canyon's floor and fall once, or run its drop as rapids over more cells,
  instead of four pools in 15 m. Either changes which falls a mouth has.
- **How such a fall meets the sea** (the look): the foot's churn and foam
  carried out across the spill into the sea, the spill's top streaked with
  foam (a2).

Both are built in a mockup first, running `water.wgsl`'s terms beside
today's look (the fall look of `dc0c5cb`), and the game waits for the
owner's approval.

**The mockup:** M31 (Waterfall Look) version 3, its Mouth tab,
https://claude.ai/artifact/JprGVi6zooFPxYUL1pfUSk#mouth
(`docs/mockups/waterfall.html`, `docs/mockups/waterfall/mouth.js`). The
owner's mouth cell for cell (the four pools, the spill at its measured
heights, the canyon's sand banks, the bay), drawn by the page's port of
`water.wgsl` at `dc0c5cb` with the corner rule and (a1):
- **River**: Today (four pools), One fall (the river at +18 m to the
  canyon's lip, one 18 m fall into a plunge pool at the sea's level),
  Rapids (a layer a cell over 18 cells, in a gorge);
- **Foam and fresh water** (a2): the foot's churn carried in streaks down
  the spill and out across the seam, read with the fall froth's own noise
  in a frame moving with the water; the river's silted water blending into
  the sea's over a fan about 25 m out, the sea there streaming outward;
- **White water** on Rapids: fast sloped tops streaked white;
- **Estuary bed** (a3): the canyon's last cells five wide on a 1 m bed,
  banks stepped down a layer a cell to the beach;
- day and night (two lamps on the canyon's lip at the mouth, one on the
  plateau), rain, splash, four views (from the sea as the owner stood, the
  seam, the falls, above).

The page gives the depth under each top from its cells, where the game reads
its depth buffer; the Look tab's port used a fixed 0.35 m. The proposed
terms run in their own block of the fragment, only when toggled. Drafted,
waiting on the owner (recommendation, if asked: One fall with foam and
fresh water; the estuary bed where a mouth is not a canyon).

### 9.5 What (a1) changed, measured

The same instrument after (a1), at the three mouths: every tongue's tip,
where it meets the sea's open top, is drawn 0.04 to 0.06 m (was 0.07 to
0.09), its edge there at the sea's level and with no side face; the cells
inside the slot are unchanged (their corners are round the tongue's own
cells and the canyon's ground, which (a1) leaves). The counts of steps over
0.3 m are unchanged at all three (18, 36 and 147): those are the falls and
the slot's ground. So (a1) removes the skirt where a spill meets open sea,
which the stills show at a spill wider than its slot (the owner's mouth,
looking west), and does not touch the staircase, which is (b).

## 10. The fix: rivers come down to the sea as rapids (version 18)

The owner, 2026-12-05, on the Mouth tab of 9.4: "didn't need a mockup, it
needed a fix. because it's a bug not a new feature". So the staircase of
pools is a bug and is fixed in the game now. The waterfall rule (CLAUDE.md,
"Waterfalls are designed in a mockup first") does not hold it up: nothing
here changes how falling water looks (its lip, froth, foot, splash or
mist). The Mouth tab stays as the record of the options; the game no longer
waits on it.

**The cause** (9.2, measured): a river's water stands at its ceilings, eight
samples a reach (5.25 m apart), each the lowest bank less a layer, carried
down as a running minimum. Where a coast or a canyon's rim falls away under
the river as it nears the sea, the ceilings fall with it, a sample at a
time: at the owner's mouth `[23, 22, 20, 18, 10, 3, 0, -2]`. Every sample
is a flat pool and every step between two is a fall, so the river reaches
the sea as a staircase of flat pools with falls between. Measured over every
river's last four cells (168 m) of the four worlds of design 7:

| World | Samples | Steps of 2 to 9 m | Flat, then a step over a layer | Mouths with 3+ steps over a layer |
| --- | ---: | ---: | ---: | ---: |
| Default | 6,408 | 403 + 82 of 9 to 16 | 96 | 88 of 212 |
| 0x11112222 | 4,896 | 288 | 68 | 56 of 169 |
| 0x0badcafe | 4,448 | 255 | 71 | 58 of 146 |
| 0x7e575eed | 5,376 | 314 | 59 | 61 of 183 |

(`rivers::mouths::the_last_cells_steps`, a measurement instrument.)

### 10.1 Version 18: the river's levels eased to the sea

`RiverSettings::V18 = { rapids_cells: 4, rapids_gorge_m: 8, rapids_run_m:
5.25, estuary: true, ..V17 }`, `TENEBRIS_V18`, `GENERATOR_VERSION` 18. Version 17 and before read
`rapids_cells: 0` and take their code path unchanged.

After the ceilings are made (design 5, `fill_ceilings`), each river cell
within `rapids_cells` of the sea has its ceilings eased from the sea up,
downstream cells first (so a confluence reads the eased river it joins, and
the map is the same on any thread count):

- below the mouth reach's end is the sea, at 0;
- walking up the samples, a sample may stand **at most a layer a
  `rapids_run_m` (5.25 m) over the sample below it, and at most a layer**:
  the water is carried unrounded and floored to its layer, so on a short
  reach (a lattice cell is shorter east to west toward the poles) its
  samples share a riffle, and on a long one (a diagonal) the slope is
  gentler. Where its own ceiling is higher, the river is cut into its
  ground to that height (a gorge, the bed two layers under it as
  everywhere), so the water runs down as riffles: rapids, a layer per
  5.25 m at most;
- a reach's last sample stands no higher than the reach it runs into
  starts, as in version 17: no riffle across a junction;
- unless that cut would be deeper than `rapids_gorge_m` (8 m): then the
  coast is a real cliff, and the sample keeps its own ceiling. The river
  falls once, from there to the rapids below, a fall of over 8 m;
- **one fall**: where a cliff steps twice in a reach (two falls in its
  eight samples), the samples between the falls are eased on down from the
  lower one, cut deeper, so the river falls once, from the upper; and the
  same across two reaches, where the reach below is fed by this river
  alone (where another river joins between, its two falls stay);
- past `rapids_cells` a cut may only shrink going up, so the rapids work
  back into the pool above them a layer a sample until they meet its level,
  and never end in a new step; a fall up there stays a fall.

The water never rises downstream (every sample is at most its own ceiling
and at most a layer over the one below, which is itself at most its own),
and never stands higher than version 17's, so it is held by the same banks.
The levees are made from the eased ceilings.

At the owner's mouth: `[23, 22, 20, 18, 10, 3, 0, 0]` becomes
`[21, 20, 19, 18, 2, 1, 0, 0]`: the river runs down from upstream as rapids
to the canyon's rim, falls once, 16 m, into a gorge, and runs out as rapids
to the sea. Measured on the same four worlds (the candidate run by the
instrument), every step in the last four cells is a layer or less, or a
fall of over 8 m: no step of 2 to 8 m is left. A cut of 6 m leaves 30
steps of 5 to 8 m on the default world; 12 m cuts gorges half as deep again
for a third fewer falls. Recommendation taken (ask only with screenshots):
8 m.

### 10.2 Version 18: an estuary

On a mouth's reach (the cell whose downstream is the sea) the river's half
width grows along the reach to twice itself at its end, and the valley, its
banks and its levee with it (the ceilings' bank clamp reads the wider rim,
so the wider water is still held). The banks' slope from the bed to the
ground is then twice as long: the river's last 42 m open out into a wide
mouth with shallow margins sloping into the beach, rather than a slot at
its own width. The bed's depth is kept: a layer shallower is dry ground at
the sea's level on whole-metre layers, a bar across the mouth.

### 10.3 Drawing: white water on fast water (every world)

A flowing top streams along its slope at a speed the mesher writes in its
flow lane (`water_flow`, `PAN_K` at a slope of 0.12, 0.56 to 2.4 m/s). The
water's fragment whitens a fast top with streaks of the fall froth's own
noise (`gnoise3`), stretched along the flow and carried with it, as much as
its speed is over `rapids.from_mps` up to `rapids.full_mps`, at most
`rapids.weight` (`water.ron`, validated). Rapids, the riffles of any river
and the spill's last cell, which (a1) slopes down to the sea's level, read
as white water where they run fast. Fall faces and a top within a lip's
reach keep the waterfall rule's look: the term reads only tops with no lip
(`flow_uv.z` zero).

### 10.4 What existing worlds get

- **Version 17 and before keep their ground, rivers and water cell for
  cell** (CLAUDE.md, "Saved games survive every change"): their staircases
  of pools and their mouths' slots are generated cells, and are not changed.
  A version 17 world opened on this build is the world it was.
- **They get the drawing:** the spill's seam (a1, built), and the white
  water on fast tops (10.3), on their riffles and spill tongues as on
  version 18's.
- **What cannot change for them:** the pools' levels, which surfaces meet
  where, the falls between pools, and the bed's whole-metre blocks; only a
  new world has its river eased.

### 10.5 Saves, climate, sites, cache

- Version 17 is pinned before 18 lands (`version_17_keeps_its_ground`: top
  blocks, sea places and the land digest).
- Climate: `climate_ground` reads version 18 with version 11's rivers, as
  it does 17, so `settled-g18-*` are copies of 17's.
- Sites read no rivers: version 18's towns are 17's.
- The river cache's name reads the settings, so every version's cache is
  made again once (derived state, about 3 s).

### 10.6 Tests

- `rivers::mouths::version_18_has_no_terraces`: on the four worlds, along
  every river's last four cells, every step between samples is a layer or
  less or a fall over `rapids_gorge_m`, and no flat sample is followed
  by a step of 2 to 8 m; read again on the columns the generator makes, the
  water down each mouth's line reaches the sea's level with no step of 2 to
  8 m.
- `version_18_s_rivers_all_reach_the_sea`, `..._never_rise_downstream`,
  `..._mouths_meet_the_sea_at_its_level`, `..._map_is_the_same_on_one_thread`:
  version 17's, on 18.
- `planet_gen::tests::version_18_is_version_17_off_its_rivers` and
  `version_17_keeps_its_ground`; versions 4 to 17's digests unchanged.
- The app: `river_tier_tests::the_owner_s_mouth_comes_down_without_pools`,
  the owner's mouth on 18 as the game builds and settles it: no column holds
  two water surfaces (water, air, water; or the sea's sheet over a river's
  top), no two wet neighbours that are not falling step by more than a
  layer, and the layers standing water stands at run a layer apart with at
  most one gap (the fall). Run on 17 (by hand) it fails: standing water at
  the sea's layer, +3 and +10, two gaps.
- The shader's white water: its uniform's layout and the config's
  validation.

### 10.7 What version 18 changed, measured

**The map** (`version_18_has_no_terraces`, the four worlds, every river's
last four cells): no step of 2 to 8 m is left (version 17: 255 to 403 a
world). Of 6,408 sample steps on the default world 1,161 are riffles and
107 falls of over 8 m (a river coming off a cliff, on every branch that
feeds a mouth). Down each mouth's own line, 4 of 212 mouths fall twice in
their last four cells (a river joins between the two cliffs), 7 of 169, 2
of 146 and 2 of 183 on the other worlds; every other mouth falls once or
not at all.

**The owner's mouth** (`a_mouth_s_profile`): the last four reaches'
ceilings

| Reach | Version 17 | Version 18 |
| --- | --- | --- |
| 4th from the sea | `[46, 44, 43, 41, 41, 41, 41, 32]` | `[44, 43, 42, 41, 41, 41, 41, 28]` |
| 3rd | `[32, 31, 30, 30, 28, 25, 24, 23]` | `[28, 27, 26, 25, 24, 23, 22, 21]` |
| 2nd (the canyon's rim) | `[23, 22, 20, 18, 10, 3, 0, -2]` | `[21, 20, 19, 18, 2, 1, 0, 0]` |
| The mouth (the canyon) | under the sea | 0 |

In the fine set the game builds and settles there (40 m, `a_mouth_s_water`
with `PBD_MOUTH_VERSION`), standing water over the sea stood at +3, +10 and
+11 with falls of 1.9 to 7.6 m between (18 steps over 0.3 m); on 18 it
stands at +1 and +2 under one fall of 14 to 15 m from +18, with riffles of
0.6 to 1.0 m below it and the fall's own foot (15 steps over 0.3 m: 8
riffles, 4 at the fall's foot, 3 the fall).

The two other mouths of 9.2 (`a_mouth_s_profile`, the last reaches):

| Mouth | Version 17 | Version 18 |
| --- | --- | --- |
| 17.25 41.75 | `[35, 34, 34, 33, 29, 28, 22, 19]`, `[19, 16, 7, 1, 0, -2, -4, -4]` | `[33, 32, 31, 30, 29, 28, 5, 4]`, `[4, 3, 2, 1, 0, 0, 0, 0]` |
| -50.25 -22.25 | its last two reaches at the sea's level, a fall beside them | `[26, ..., 20, 4]`, `[4, 3, 3, 2, 1, 1, 0, 0]`, then the sea's level |

At 17.25 41.75 the fine set's standing water stood at 12 levels from the
sea to +36 (falls of 2 to 9 m between); on 18 it stands in runs a layer
apart from the sea up, under one fall of 23 m.

**Stills** (the Mac, M4 Max, GPU; `tools/capture_river_mouths.sh`, a new
world of each generator at the same place, 11:00):
`docs/screenshots/rivers-reach-the-sea/mouth-{owner,a,b}-{shore,above}-g17-g18.jpg`.
The owner's mouth: the staircase of three falls and their pools down the
canyon is one fall into a channel running down to the bay. Mouth b (17.25
41.75): five pools stepping down the gorge are one 23 m fall into a pool
at the sea's level, the rapids above it. The gorge the easing cuts under a
fall reads as a slot with stone walls; whether it reads well is the
desktop's to judge in play.

**Frame cost** (the owner's mouth from the shore, the `fast` build on the
Mac, 20 s held views, 17 and 18 interleaved twice, `--frame-log`): wall
time p50 33.0 / 32.9 ms on 17 against 33.0 / 33.1 ms on 18, p99 64 to 65
ms on both: no difference at a mouth (the Mac's window paces this view at
30 Hz; no GPU pass timings there). Not a release measurement: the perf
suite on the desktop is owed.
