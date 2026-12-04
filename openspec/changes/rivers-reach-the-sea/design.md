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
  river's water did come down to the sea's level. But of the 146 that reach
  the sea, 34 step down onto natural sea-level water from 1 to 40 m up.
  Most of those steps are inland, where a river standing in the hills runs
  beside or into a noise channel's canyon.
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
of the direction. And version 17's rivers never raise ground that is under
the sea (5.4), so what the proof found wet stays wet when the rivers are
cut.

**5.2 At the sea's level from a lake on, and at the mouth.** In the
ceilings (`fill_ceilings`): a river cell whose own ground is under the
sea's level (a lake cell) has ceiling 0 along its whole reach, and a mouth
reach's last sample is 0. The running minimum carries 0 down every reach
after a lake, so from the lake to the sea the channel is the sea's own
water, 2 m deep, with no step up. A river that enters a lake falls into it
in its last eighth, as any reach meets a lower one.

**5.3 The mouth runs straight in.** On a mouth reach the line's wander
eases to nothing at its end (times `1 - t`), so the channel ends on the sea
cell's centre, which is under the sea.

**5.4 No bar.** Under `to_sea`, where the ground without the river is under
the sea's level, `carve` never returns ground higher than it. And the levee
stands a layer over the reach's own water (its ceiling at the reach's start,
and its feeders') instead of over the lattice level, which in a hollow is
the spill and can be many metres over the water: without that a lake's way
out would run between dykes as high as its lip.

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
- **Cost.** Making the map, measured after the build: see tasks 3.

## 7. Tests

- `rivers::mouths::version_17_s_rivers_all_reach_the_sea`: on the default
  world and the three seeds, every mouth's water reaches the open sea, none
  ends short, and none steps down onto natural sea-level water.
- `rivers::mouths::version_17_s_mouths_meet_the_sea_at_its_level`: at every
  mouth the channel's last column holds water at the sea's level and
  touches natural sea water.
- `rivers::mouths::version_16_still_has_its_short_rivers`: the old path is
  the old path (134 of 280 on the default world).
- `version_11_rivers_never_rise_downstream`'s walk, on version 17.
- The digests of versions 4 to 16.
