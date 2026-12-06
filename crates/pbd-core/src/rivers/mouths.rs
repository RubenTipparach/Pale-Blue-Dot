//! Where rivers end: the measurement instrument of `rivers-reach-the-sea`
//! (design 2), and the tests it became.
//!
//! **What it measures.** For every river mouth of a world (a river cell of
//! the drainage map whose downstream cell is a sea cell) it floods the
//! columns the generator makes, from the river's water in the upstream
//! quarter of its last reach, through wet columns whose water stands no
//! higher than the one before, and reports whether that water reaches the
//! open sea, and if not, what stops it. It reads the generator's own ground
//! and water (`carve_near`, `top_near`, the column's sea rule), on a grid
//! half a cell apart, moving between the four neighbours, so a way through
//! is at least half a cell wide.

use super::*;
use std::collections::{HashMap, VecDeque};

/// The grid's spacing, metres: half a cell.
const STEP_M: f32 = FLOOD_STEP_M;
/// Water this deep under the sea's level is the open sea: a noise channel's
/// bed is 3 m under, a river's 2 m.
const DEEP_M: i32 = FLOOD_DEEP_M;
/// A flood this many columns wide without meeting deep water is a body of
/// water of its own, called the sea (about 40 hectares).
const CAP: usize = FLOOD_CAP;

/// One column as the generator makes it, whole metres over the sea's level.
#[derive(Clone, Copy, Debug)]
pub(super) struct Col {
    /// Its ground's top layer's floor.
    pub floor: i32,
    /// Its water's surface: a river's top, or the sea's level where the
    /// ground is under it. `None` dry.
    pub surface: Option<i32>,
    /// A river's own water stands here (sources over the sea's level).
    pub river: bool,
    /// The ground without rivers is under the sea's level here.
    pub natural: bool,
}

pub(super) fn column(
    cfg: &TerrainConfig,
    settings: &RiverSettings,
    map: &RiverMap,
    d: Vec3,
) -> Col {
    let sea = cfg.sea_level_m;
    let base = planet_gen::surface_altitude_unrivered(cfg, d);
    let near = map.may_reach(d);
    let ground = if base < sea - 1.0 || !near {
        base
    } else {
        carve_near(cfg, settings, d, base)
    };
    let floor = (ground.floor() - sea.round()) as i32;
    let top = if near {
        top_near(cfg, settings, map, d).filter(|&t| floor < t)
    } else {
        None
    };
    Col {
        floor,
        surface: top.or((floor < 0).then_some(0)),
        river: top.is_some(),
        natural: base < sea,
    }
}

/// What a river's water does at its mouth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum End {
    /// It reaches deep water: the open sea.
    Sea,
    /// It reaches a body of water wider than [`CAP`] columns.
    Wide,
    /// Its own banks or levee stand over the sea's level where the ground
    /// without the river is under it: with them out of the way it reaches
    /// the sea.
    Bar,
    /// It reaches sea-level water that is shut in by land: a pool in a noise
    /// channel.
    ChannelPool,
    /// The same, in a hollow that is no noise channel.
    HollowPool,
    /// It stops against dry land without reaching any water of the sea's.
    Short,
    /// No water stands in the upstream quarter of its last reach.
    Dry,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Mouth {
    pub end: End,
    /// The lowest surface its water reaches.
    pub lowest: i32,
    /// The tallest step its water takes down onto sea-level water.
    pub step: i32,
}

struct Grid<'a> {
    cfg: &'a TerrainConfig,
    settings: &'a RiverSettings,
    map: &'a RiverMap,
    origin: Vec3,
    east: Vec3,
    north: Vec3,
    cols: HashMap<(i32, i32), Col>,
    /// Read the ground with the rivers' raised banks taken off.
    lowered: bool,
}

impl Grid<'_> {
    fn dir(&self, (i, j): (i32, i32)) -> Vec3 {
        let s = STEP_M / self.cfg.radius_m;
        (self.origin + self.east * (i as f32 * s) + self.north * (j as f32 * s)).normalize()
    }

    fn col(&mut self, at: (i32, i32)) -> Col {
        if let Some(c) = self.cols.get(&at) {
            return *c;
        }
        let d = self.dir(at);
        let mut c = column(self.cfg, self.settings, self.map, d);
        if self.lowered && c.natural && c.surface.is_none() {
            c.surface = Some(0);
            c.floor = -1;
        }
        self.cols.insert(at, c);
        c
    }
}

/// Flood from `seeds`; `(reached, lowest, step, flooded, raised, natural)`.
fn flood(grid: &mut Grid, seeds: &[(i32, i32)]) -> (Option<End>, i32, i32, usize, usize, usize) {
    let mut seen: std::collections::HashSet<(i32, i32)> = seeds.iter().copied().collect();
    let mut queue: VecDeque<(i32, i32)> = seeds.iter().copied().collect();
    let (mut lowest, mut step, mut raised, mut natural) = (i32::MAX, 0, 0usize, 0usize);
    while let Some(at) = queue.pop_front() {
        let here = grid.col(at);
        let Some(surface) = here.surface else {
            continue;
        };
        lowest = lowest.min(surface);
        if here.floor <= DEEP_M {
            return (Some(End::Sea), lowest, step, seen.len(), raised, natural);
        }
        if seen.len() > CAP {
            return (Some(End::Wide), lowest, step, seen.len(), raised, natural);
        }
        if here.natural && !here.river {
            natural += 1;
        }
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = (at.0 + di, at.1 + dj);
            if seen.contains(&next) {
                continue;
            }
            let there = grid.col(next);
            match there.surface {
                Some(s) if s <= surface => {
                    if s == 0 && !there.river && there.natural {
                        step = step.max(surface);
                    }
                    seen.insert(next);
                    queue.push_back(next);
                }
                Some(_) => {}
                None => {
                    if there.natural {
                        raised += 1;
                    }
                }
            }
        }
    }
    (None, lowest, step, seen.len(), raised, natural)
}

/// What the river through river cell `k` (whose downstream is a sea cell)
/// does at its mouth.
pub(super) fn mouth(
    cfg: &TerrainConfig,
    settings: &RiverSettings,
    map: &RiverMap,
    k: usize,
) -> Mouth {
    let down = map.down(k).expect("a mouth drains into a sea cell");
    let (a, b) = (map.centre(k), map.centre(down));
    let east = Vec3::Y.cross(b).normalize_or(Vec3::X);
    let north = b.cross(east);
    let mut grid = Grid {
        cfg,
        settings,
        map,
        origin: b,
        east,
        north,
        cols: HashMap::new(),
        lowered: false,
    };
    // The seeds: the wet columns of the channel's core in the upstream
    // quarter of the reach.
    let to = |d: Vec3| -> (i32, i32) {
        let v = (d - b * d.dot(b)) * (cfg.radius_m / STEP_M);
        (v.dot(east).round() as i32, v.dot(north).round() as i32)
    };
    let (ia, ib) = (to(a), (0, 0));
    let pad = 14;
    let mut seeds = Vec::new();
    for j in ia.1.min(ib.1) - pad..=ia.1.max(ib.1) + pad {
        for i in ia.0.min(ib.0) - pad..=ia.0.max(ib.0) + pad {
            let d = grid.dir((i, j));
            let Some(here) = map.at(cfg, settings, d) else {
                continue;
            };
            if here.node as usize != k
                || here.t > 0.25
                || here.across_m > (here.half_width_m - 1.5).max(1.5)
            {
                continue;
            }
            if grid.col((i, j)).surface.is_some() {
                seeds.push((i, j));
            }
        }
    }
    if seeds.is_empty() {
        return Mouth {
            end: End::Dry,
            lowest: 0,
            step: 0,
        };
    }
    let (reached, lowest, step, _, raised, natural) = flood(&mut grid, &seeds);
    let end = match reached {
        Some(end) => end,
        None => {
            // Again with the rivers' raised banks off the sea's shallows.
            let mut lowered = Grid {
                cols: HashMap::new(),
                lowered: true,
                ..grid
            };
            let again = if raised > 0 {
                flood(&mut lowered, &seeds).0
            } else {
                None
            };
            if again.is_some() {
                End::Bar
            } else if natural > 0 || raised > 0 {
                if planet_gen::river_channel(cfg, b) > cfg.river_threshold {
                    End::ChannelPool
                } else {
                    End::HollowPool
                }
            } else {
                End::Short
            }
        }
    };
    Mouth { end, lowest, step }
}

/// Every mouth of a world: the river cells whose downstream is a sea cell.
pub(super) fn mouths(map: &RiverMap) -> Vec<usize> {
    map.rivers()
        .filter(|&k| map.down(k).is_some_and(|d| !map.nodes[d].river))
        .collect()
}

/// [`mouth`] for every mouth, on every core, in the mouths' order.
pub(super) fn survey(cfg: &TerrainConfig, settings: &RiverSettings, map: &RiverMap) -> Vec<Mouth> {
    let ks = mouths(map);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let chunk = ks.len().div_ceil(threads).max(1);
    let mut out = vec![None; ks.len()];
    std::thread::scope(|scope| {
        for (ks, out) in ks.chunks(chunk).zip(out.chunks_mut(chunk)) {
            scope.spawn(move || {
                for (k, o) in ks.iter().zip(out) {
                    *o = Some(mouth(cfg, settings, map, *k));
                }
            });
        }
    });
    out.into_iter().flatten().collect()
}

fn report(name: &str, cfg: &TerrainConfig) {
    let settings = cfg.rivers.expect("rivers");
    let map = RiverMap::build(cfg, &settings);
    let all = survey(cfg, &settings, &map);
    let mut by: std::collections::BTreeMap<End, usize> = Default::default();
    let mut steps: std::collections::BTreeMap<i32, usize> = Default::default();
    let mut stuck_high = 0;
    for m in &all {
        *by.entry(m.end).or_default() += 1;
        if matches!(m.end, End::Sea | End::Wide) {
            *steps.entry(m.step).or_default() += 1;
        } else if m.lowest > 0 {
            stuck_high += 1;
        }
    }
    let reach = by.get(&End::Sea).copied().unwrap_or(0) + by.get(&End::Wide).copied().unwrap_or(0);
    let (bodies, cells, fed) = shallow_bodies(cfg, &map);
    eprintln!(
        "MOUTHS {name}: on the lattice {bodies} bodies of sea-level water with no deep cell \
         ({cells} cells), {fed} of them with a river ending in them"
    );
    eprintln!(
        "MOUTHS {name}: {} river cells, {} mouths, {reach} reach the sea, {} end short; by end \
         {by:?}; of the short, {stuck_high} never come down to the sea's level; the step down \
         onto sea-level water of those that reach it {steps:?}",
        map.rivers().count(),
        all.len(),
        all.len() - reach,
    );
}

/// The lattice's sea cells in bodies with no deep cell: how many bodies, how
/// many cells, and how many of the bodies a river ends in.
fn shallow_bodies(cfg: &TerrainConfig, map: &RiverMap) -> (usize, usize, usize) {
    let ground = TerrainConfig {
        rivers: None,
        ..*cfg
    };
    let n = map.nodes.len();
    let alt: Vec<f32> = (0..n)
        .map(|k| planet_gen::surface_altitude(&ground, map.centre(k)))
        .collect();
    let sea = cfg.sea_level_m;
    let mut body = vec![usize::MAX; n];
    let mut bodies: Vec<(usize, bool)> = Vec::new();
    for k in 0..n {
        if alt[k] >= sea || body[k] != usize::MAX {
            continue;
        }
        let id = bodies.len();
        let (mut cells, mut deep) = (0, false);
        let mut stack = vec![k];
        body[k] = id;
        while let Some(c) = stack.pop() {
            cells += 1;
            deep |= alt[c] <= sea + DEEP_M as f32;
            let (i, j) = ((c % map.width) as i64, (c / map.width) as i64);
            for dj in -1..=1 {
                for di in -1..=1 {
                    if let Some(m) = map.index(i + di, j + dj)
                        && alt[m] < sea
                        && body[m] == usize::MAX
                    {
                        body[m] = id;
                        stack.push(m);
                    }
                }
            }
        }
        bodies.push((cells, deep));
    }
    let shallow = bodies.iter().filter(|b| !b.1).count();
    let cells = bodies.iter().filter(|b| !b.1).map(|b| b.0).sum();
    let fed: std::collections::HashSet<usize> = mouths(map)
        .into_iter()
        .filter_map(|k| map.down(k))
        .map(|d| body[d])
        .filter(|&b| !bodies[b].1)
        .collect();
    (shallow, cells, fed.len())
}

/// The seeds the instrument and the tests read beside the default world.
const SEEDS: [u64; 3] = [0x1111_2222, 0x0bad_cafe, 0x7e57_5eed];

/// The instrument: where every river of a Tenebris version (16 unless
/// `PBD_MOUTH_VERSION` names another) and of three other seeds ends. `cargo
/// test -p pbd-core --profile fast --lib -- --ignored --nocapture
/// where_rivers_end`.
#[test]
#[ignore = "a measurement: half a minute"]
fn where_rivers_end() {
    let version = std::env::var("PBD_MOUTH_VERSION")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(16);
    let cfg = TerrainConfig::for_version(version).expect("the version");
    report(&format!("tenebris v{version}"), &cfg);
    for seed in SEEDS {
        report(
            &format!("tenebris v{version} seed {seed:#x}"),
            &TerrainConfig { seed, ..cfg },
        );
    }
}

/// Version 17's worlds: the default and the three seeds, each with its map.
fn worlds(version: u32) -> Vec<(TerrainConfig, RiverSettings, RiverMap)> {
    let cfg = TerrainConfig::for_version(version).expect("the version");
    std::iter::once(cfg.seed)
        .chain(SEEDS)
        .map(|seed| {
            let cfg = TerrainConfig { seed, ..cfg };
            let settings = cfg.rivers.expect("rivers");
            assert!(settings.to_sea);
            (cfg, settings, RiverMap::build(&cfg, &settings))
        })
        .collect()
}

/// Every river of a version 17 world reaches the open sea
/// (`rivers-reach-the-sea`, the owner 2026-12-04: "there are rivers in the
/// game that dont pour out to sea, we wneed to make it touch the sea"): the
/// columns flooded from the water in every river's last reach, through water
/// that never stands higher than the column before, meet deep water; none
/// ends short, and none steps down onto the sea's own water. On the default
/// world and three other seeds.
#[test]
fn version_17_s_rivers_all_reach_the_sea() {
    all_reach_the_sea(17);
}

/// Version 18's too (`rivers-reach-the-sea` design 10.6).
#[test]
fn version_18_s_rivers_all_reach_the_sea() {
    all_reach_the_sea(18);
}

fn all_reach_the_sea(version: u32) {
    for (cfg, settings, map) in worlds(version) {
        let ks = mouths(&map);
        assert!(ks.len() > 50, "{} mouths", ks.len());
        let all = survey(&cfg, &settings, &map);
        let short: Vec<_> = ks
            .iter()
            .zip(&all)
            .filter(|(_, m)| !matches!(m.end, End::Sea | End::Wide) || m.step > 0)
            .map(|(&k, m)| (map.describe(k).0, *m))
            .collect();
        assert!(
            short.is_empty(),
            "seed {:#x}: {} of {} mouths end short, the first {:?}",
            cfg.seed,
            short.len(),
            ks.len(),
            short.first()
        );
        // And every river cell's way down ends at such a mouth.
        for k in map.rivers() {
            assert!(
                map.path_to_sea(k).1,
                "river cell {k} does not reach the sea"
            );
        }
    }
}

/// The mouth itself (`rivers-reach-the-sea` design 5.2 to 5.4): where a
/// version 17 river's line ends, the column holds water at the sea's level,
/// with no river water standing over it; the channel's last stretch stands
/// at the sea's level too; and within a cell of the end is the sea's own
/// water, ground that is under the sea without the river, not raised.
#[test]
fn version_17_s_mouths_meet_the_sea_at_its_level() {
    mouths_meet_the_sea(17);
}

/// Version 18's too, its mouths widened (`rivers-reach-the-sea` design 10.6).
#[test]
fn version_18_s_mouths_meet_the_sea_at_its_level() {
    mouths_meet_the_sea(18);
}

fn mouths_meet_the_sea(version: u32) {
    for (cfg, settings, map) in worlds(version) {
        let sea = cfg.sea_level_m;
        let (mut columns, mut feet) = (0_usize, 0_usize);
        for k in mouths(&map) {
            let down = map.down(k).unwrap();
            let (a, b) = (map.centre(k), map.centre(down));
            let end = column(&cfg, &settings, &map, b);
            assert_eq!(
                end.surface,
                Some(0),
                "the mouth at {b} stands at the sea's level"
            );
            assert!(end.natural, "the line ends in the sea's own water at {b}");
            // The last eighth of the reach, on the line (it does not wander
            // at its end): water at the sea's level, never a river's above.
            for i in 0..=8 {
                let t = 1.0 - 0.1 * i as f32 / 8.0;
                let p = a.lerp(b, t).normalize();
                let col = column(&cfg, &settings, &map, p);
                assert_eq!(col.surface, Some(0), "{t} down the last reach to {b}");
            }
            // No bank or levee over the sea's shallows within three cells.
            let east = Vec3::Y.cross(b).normalize_or(Vec3::X);
            let north = b.cross(east);
            for j in -6..=6 {
                for i in -6..=6 {
                    let s = STEP_M / cfg.radius_m;
                    let d = (b + east * (i as f32 * s) + north * (j as f32 * s)).normalize();
                    let base = planet_gen::surface_altitude_unrivered(&cfg, d);
                    if base >= sea {
                        continue;
                    }
                    columns += 1;
                    if planet_gen::surface_altitude(&cfg, d) <= base {
                        continue;
                    }
                    // Raised only at a fall's foot, where the river is
                    // still over the sea two cells up: a layer over that
                    // water, to hold it.
                    let here = map
                        .at_widened(&cfg, &settings, d, LEVEE_M + LEVEE_FOOT_M)
                        .expect("raised by a river");
                    let top = map.water_near(&cfg, &settings, &here, d).unwrap();
                    assert!(top > 0, "ground raised over the sea at {d}");
                    assert!(
                        planet_gen::surface_altitude(&cfg, d) <= sea + (top + 1) as f32 + 0.02,
                        "a levee higher than its fall's foot at {d}"
                    );
                    feet += 1;
                }
            }
        }
        eprintln!(
            "seed {:#x}: {feet} of {columns} under-sea columns by a mouth are a fall's foot levee",
            cfg.seed
        );
        // A fall this near a mouth is rare.
        assert!(feet * 50 < columns, "{feet} of {columns}");
    }
}

/// Version 16 keeps its rivers, the short ones too (CLAUDE.md, "Saved games
/// survive every change"): on the default world 134 of its 280 mouths end
/// short of the sea, as measured before version 17 landed.
#[test]
fn version_16_still_has_its_short_rivers() {
    let cfg = TerrainConfig::for_version(16).expect("version 16");
    let settings = cfg.rivers.expect("rivers");
    assert!(!settings.to_sea);
    let map = RiverMap::build(&cfg, &settings);
    let all = survey(&cfg, &settings, &map);
    let reach = all
        .iter()
        .filter(|m| matches!(m.end, End::Sea | End::Wide))
        .count();
    assert_eq!((all.len(), reach), (280, 146));
}

/// Version 17's rivers never rise downstream, as version 11's do not
/// (`river-downhill`): down the lines of springs spread over the body, every
/// 2 m, the water's top is never higher than the reading before.
#[test]
fn version_17_s_rivers_never_rise_downstream() {
    never_rise_downstream(17);
}

/// Version 18's rapids never rise downstream either (design 10.1).
#[test]
fn version_18_s_rivers_never_rise_downstream() {
    never_rise_downstream(18);
}

fn never_rise_downstream(version: u32) {
    let cfg = TerrainConfig::for_version(version).expect("the version");
    let settings = cfg.rivers.expect("rivers");
    let map = RiverMap::build(&cfg, &settings);
    let fed: std::collections::HashSet<usize> = map.rivers().filter_map(|k| map.down(k)).collect();
    let springs: Vec<usize> = map
        .rivers()
        .filter(|k| !fed.contains(k))
        .step_by(11)
        .take(60)
        .collect();
    assert!(springs.len() >= 30, "{} springs", springs.len());
    let (mut readings, mut ends) = (0, 0);
    for &k in &springs {
        let course = map.course(map.describe(k).0, 0);
        assert!(!course.last().unwrap().river, "the course ends in the sea");
        let mut last: Option<i32> = None;
        for w in course.windows(2) {
            let metres = w[0].centre.angle_between(w[1].centre) * cfg.radius_m;
            let steps = (metres / 0.5).ceil().max(1.0) as usize;
            for i in 0..steps {
                let d = w[0]
                    .centre
                    .lerp(w[1].centre, i as f32 / steps as f32)
                    .normalize();
                let Some(top) = column(&cfg, &settings, &map, d).surface else {
                    continue;
                };
                readings += 1;
                assert!(
                    last.is_none_or(|before| top <= before),
                    "the water rises from {last:?} to {top} at {d}"
                );
                last = Some(top);
            }
        }
        ends += usize::from(last == Some(0));
    }
    assert!(readings > 2_000, "{readings} readings");
    assert_eq!(ends, springs.len(), "every river ends at the sea's level");
}

/// Version 17's map does not depend on how many threads make it, the proofs
/// at its mouths included (`river-cache` design 2).
#[test]
fn version_17_s_map_is_the_same_on_one_thread() {
    let cfg = TerrainConfig::for_version(17).expect("version 17");
    let settings = cfg.rivers.expect("rivers");
    assert!(RiverMap::build_on(&cfg, &settings, 1) == RiverMap::build_on(&cfg, &settings, 4));
}

/// And version 18's, its eased ceilings included.
#[test]
fn version_18_s_map_is_the_same_on_one_thread() {
    let cfg = TerrainConfig::for_version(18).expect("version 18");
    let settings = cfg.rivers.expect("rivers");
    assert!(RiverMap::build_on(&cfg, &settings, 1) == RiverMap::build_on(&cfg, &settings, 4));
}

/// No terraces on version 18 (`rivers-reach-the-sea` design 10; the owner,
/// 2026-12-05: "where river meets ocean can be done better", "it's a bug
/// not a new feature"). On the four worlds, along every river's last
/// `rapids_cells` cells to the sea, its water's ceilings come down a layer
/// or less a sample, or fall more than `rapids_gorge_m + 1` (a cliff): no
/// step of 2 to 9 m, so no flat pool then a drop. And along each mouth's
/// own line, read on the columns the generator makes every metre, the water
/// comes down to the sea's level with no such step either, and at most one
/// fall. Version 17's last cells have hundreds (design 10).
#[test]
fn version_18_has_no_terraces() {
    let v17 = {
        let cfg = TerrainConfig::for_version(17).unwrap();
        let settings = cfg.rivers.unwrap();
        super::map(&cfg, &settings).rivers().count()
    };
    assert!(v17 > 0);
    for (cfg, settings, map) in worlds(18) {
        let n = settings.rapids_cells as usize;
        let fall = settings.rapids_gorge_m;
        let dist = cells_to_sea(&map);
        let (mut samples, mut riffles, mut falls) = (0, 0, 0);
        for k in map.rivers().filter(|k| dist[k] <= n) {
            let c = map.ceilings[&(k as u32)];
            let next = map
                .down(k)
                .filter(|&d| map.nodes[d].river)
                .map_or(0, |d| map.ceilings[&(d as u32)][0]);
            let mut seq: Vec<i32> = c.iter().map(|v| (*v).max(0)).collect();
            seq.push(next.max(0));
            for w in seq.windows(2) {
                let step = w[0] - w[1];
                samples += 1;
                assert!(step >= 0, "the water rises at cell {k}: {seq:?}");
                assert!(
                    step <= 1 || step > fall,
                    "seed {:#x}: a terrace of {step} m at cell {k}, {} cells from the sea: {seq:?}",
                    cfg.seed,
                    dist[&k]
                );
                riffles += usize::from(step == 1);
                falls += usize::from(step > fall);
            }
        }
        // Down each mouth's own course, the columns as made.
        let mut fell_twice = 0;
        let ks = mouths(&map);
        for &k in &ks {
            let course = map.course(map.centre(k), 0);
            let from = course.len().saturating_sub(n + 1);
            let mut last: Option<i32> = None;
            let mut big = 0;
            for w in course[from..].windows(2) {
                let metres = w[0].centre.angle_between(w[1].centre) * cfg.radius_m;
                let steps = (metres / 0.5).ceil().max(1.0) as usize;
                let along = (w[1].centre - w[0].centre).normalize_or_zero();
                let (ci, cj) = map.cell_of(w[0].centre);
                let cell = map.index(ci, cj).expect("a lattice cell");
                for i in 0..steps {
                    let p = w[0]
                        .centre
                        .lerp(w[1].centre, i as f32 / steps as f32)
                        .normalize();
                    // On the river's own line, which wanders off the
                    // straight one: the point across it nearest the line,
                    // of this cell's own reach (not a stream that joins it).
                    let side = p.cross(along).normalize_or_zero();
                    let Some(d) = (-10..=10)
                        .map(|a| (p + side * (a as f32 / cfg.radius_m)).normalize())
                        .filter_map(|q| {
                            map.at(&cfg, &settings, q)
                                .filter(|h| h.node as usize == cell)
                                .map(|h| (h.across_m, q))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, q)| q)
                    else {
                        continue;
                    };
                    let Some(top) = column(&cfg, &settings, &map, d).surface else {
                        continue;
                    };
                    if let Some(before) = last {
                        let step = before - top;
                        let h = map.at(&cfg, &settings, d).unwrap();
                        assert!(
                            step <= 1 || step > fall,
                            "seed {:#x}: the water steps {step} m at {d} down the mouth at {} {:?} {:?} {:?} {:?}",
                            cfg.seed,
                            map.centre(k),
                            h,
                            map.ceilings.get(&h.node),
                            column(&cfg, &settings, &map, d),
                            course[from..]
                                .iter()
                                .map(|c| {
                                    let (i, j) = map.cell_of(c.centre);
                                    let x = map.index(i, j).unwrap();
                                    (x, map.ceilings.get(&(x as u32)).copied())
                                })
                                .collect::<Vec<_>>()
                        );
                        big += usize::from(step > 1);
                    }
                    last = Some(top);
                }
            }
            assert_eq!(
                last,
                Some(0),
                "the mouth at {} reaches the sea",
                map.centre(k)
            );
            fell_twice += usize::from(big > 1);
        }
        eprintln!(
            "seed {:#x}: {samples} steps in the last {n} cells, {riffles} riffles, {falls} falls; \
             {fell_twice} of {} mouths fall more than once down their own line",
            cfg.seed,
            ks.len()
        );
        assert!(riffles > falls * 4, "{riffles} riffles, {falls} falls");
        // One fall a mouth: two only where two cliffs stand in reaches a
        // river joins between (design 10.1), under one mouth in twenty.
        assert!(
            fell_twice * 20 < ks.len(),
            "{fell_twice} of {} fall twice",
            ks.len()
        );
    }
}

/// How long the map takes to make, version 16 against 17 (design 6).
#[test]
#[ignore = "a measurement"]
fn how_long_the_map_takes() {
    for version in [16, 17] {
        let cfg = TerrainConfig::for_version(version).unwrap();
        let settings = cfg.rivers.unwrap();
        let start = std::time::Instant::now();
        let mut map = RiverMap::build(&cfg, &settings);
        let built = start.elapsed();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let start = std::time::Instant::now();
        map.fill_ceilings(&cfg, &settings, threads);
        eprintln!(
            "MAP v{version}: built in {built:.2?}, its ceilings alone (every launch) {:.2?}, on {threads} threads",
            start.elapsed()
        );
    }
}

/// The instrument of `rivers-reach-the-sea` design 9: a river's last cells
/// and its mouth at a place, along its line, as the generator makes them.
/// `PBD_MOUTH_AT="lat lon"` (degrees), `PBD_MOUTH_VERSION` (17). Prints the
/// course's last cells (level, half width, ceilings) and every half cell
/// along the line from six cells up to 40 m past the mouth: the ground
/// without the river, the ground with it, the river's water top, and
/// whether the ground without the river is under the sea.
#[test]
#[ignore = "a measurement"]
fn a_mouth_s_profile() {
    let version = std::env::var("PBD_MOUTH_VERSION")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(17);
    let at: Vec<f32> = std::env::var("PBD_MOUTH_AT")
        .unwrap_or_else(|_| "-13.620 8.303".into())
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect();
    let cfg = TerrainConfig::for_version(version).expect("the version");
    let settings = cfg.rivers.expect("rivers");
    let map = super::map(&cfg, &settings);
    let d = crate::geo::direction(crate::geo::LatLon {
        lat: at[0].to_radians(),
        lon: at[1].to_radians(),
    });
    let course = map.course(d, 4);
    assert!(!course.is_empty(), "no river near");
    let n = course.len();
    eprintln!("COURSE {} cells", n);
    let from = n.saturating_sub(8);
    for (i, s) in course.iter().enumerate().skip(from) {
        let ll = crate::geo::lat_lon(s.centre);
        let (k, _) = (0..map.nodes.len())
            .map(|k| (k, map.centre(k).angle_between(s.centre)))
            .fold((0, f32::MAX), |b, x| if x.1 < b.1 { x } else { b });
        let ceil = map.ceilings.get(&(k as u32)).copied();
        eprintln!(
            "CELL {i} {:.4} {:.4} level {} hw {:.1} river {} ceilings {:?}",
            ll.lat.to_degrees(),
            ll.lon.to_degrees(),
            s.level,
            s.half_width_m,
            s.river,
            ceil
        );
    }
    // Along the line, half a cell at a time.
    let sea = cfg.sea_level_m;
    let pts: Vec<Vec3> = course[from..].iter().map(|s| s.centre).collect();
    let last = *pts.last().unwrap();
    let dir = (last - pts[pts.len() - 2]).normalize();
    let mut line = Vec::new();
    for w in pts.windows(2) {
        let len = w[0].angle_between(w[1]) * cfg.radius_m;
        let steps = (len / STEP_M).ceil() as usize;
        for s in 0..steps {
            line.push(w[0].lerp(w[1], s as f32 / steps as f32).normalize());
        }
    }
    for s in 0..30 {
        line.push((last + dir * (s as f32 * STEP_M / cfg.radius_m)).normalize());
    }
    let mut metres = 0.0;
    let mut prev = line[0];
    for p in line {
        metres += (p - prev).length() * cfg.radius_m;
        prev = p;
        // The line's wander: the deepest column within 8 m across.
        let east = Vec3::Y.cross(p).normalize_or(Vec3::X);
        let north = p.cross(east);
        let mut best: Option<(Col, f32, f32)> = None;
        for a in -6..=6 {
            for b in -6..=6 {
                let q = (p + (east * a as f32 + north * b as f32) * (STEP_M / cfg.radius_m))
                    .normalize();
                let c = column(&cfg, &settings, map, q);
                let base = planet_gen::surface_altitude_unrivered(&cfg, q) - sea;
                if best.is_none_or(|(o, _, _)| c.floor < o.floor) {
                    best = Some((c, base, (a * a + b * b) as f32));
                }
            }
        }
        let (c, base, _) = best.unwrap();
        let ll = crate::geo::lat_lon(p);
        eprintln!(
            "AT {metres:6.1} m {:.5} {:.5} base {base:6.2} floor {:3} surface {:?} river {} natural {}",
            ll.lat.to_degrees(),
            ll.lon.to_degrees(),
            c.floor,
            c.surface,
            c.river,
            c.natural
        );
    }
}

/// Mouths of a world for design 9's screenshots: every 15th mouth, at its
/// last river cell's centre (as `--at` takes it), with that cell's and the
/// cell above's ceilings: how its water comes down to the sea.
#[test]
#[ignore = "a measurement"]
fn some_mouths() {
    let version = std::env::var("PBD_MOUTH_VERSION")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(17);
    let cfg = TerrainConfig::for_version(version).expect("the version");
    let settings = cfg.rivers.expect("rivers");
    let map = super::map(&cfg, &settings);
    for k in mouths(map).into_iter().step_by(15) {
        let ll = crate::geo::lat_lon(map.centre(k));
        let up = (0..map.nodes.len()).find(|&u| map.nodes[u].river && map.down(u) == Some(k));
        eprintln!(
            "MOUTH {k} --at {:.4} {:.4} hw {:.1} up {:?} last {:?}",
            ll.lat.to_degrees(),
            ll.lon.to_degrees(),
            map.half_width(k),
            up.and_then(|u| map.ceilings.get(&(u as u32))),
            map.ceilings.get(&(k as u32)),
        );
    }
}

/// How far each river cell is from the sea, in cells: one for a mouth's
/// reach (`rivers-reach-the-sea` design 10).
fn cells_to_sea(map: &RiverMap) -> HashMap<usize, usize> {
    let mut out = HashMap::new();
    for k in map.rivers() {
        let mut path = vec![k];
        let mut d = k;
        while let Some(n) = map.down(d).filter(|&n| map.nodes[n].river) {
            path.push(n);
            d = n;
        }
        let len = path.len();
        for (i, c) in path.into_iter().enumerate() {
            out.insert(c, len - i);
        }
    }
    out
}

/// A candidate of design 10, for the measurement only: each river cell's
/// ceilings within `n` cells of the sea eased from the sea up, a layer a
/// sample, cutting at most `g` m under its own; past `n` the cut may only
/// shrink. Where the cut would be deeper, a fall: the river's own level.
fn eased_candidate(map: &RiverMap, n: usize, g: i32) -> HashMap<u32, ([i32; 8], [i32; 8])> {
    let dist = cells_to_sea(map);
    let mut order: Vec<usize> = map.rivers().collect();
    order.sort_by_key(|k| (dist[k], *k));
    let mut out: HashMap<u32, ([i32; 8], [i32; 8])> = HashMap::new();
    for k in order {
        let Some(&c) = map.ceilings.get(&(k as u32)) else {
            continue;
        };
        let c = c.map(|v| v.max(0));
        let (mut next, mut cut_next) = match map.down(k).filter(|&d| map.nodes[d].river) {
            Some(d) => {
                let (e, cut) = out[&(d as u32)];
                (e[0], cut[0])
            }
            None => (0, 0),
        };
        let (mut e, mut cut) = (c, [0; 8]);
        for i in (0..8).rev() {
            let want = c[i] - (next + 1);
            let limit = if dist[&k] <= n { g } else { cut_next };
            if want <= 0 {
                e[i] = c[i];
                cut[i] = 0;
            } else if want <= limit {
                e[i] = next + 1;
                cut[i] = want;
            } else {
                e[i] = c[i];
                cut[i] = 0;
            }
            next = e[i];
            cut_next = cut[i];
        }
        out.insert(k as u32, (e, cut));
    }
    out
}

/// The measurement of design 10: on every world, the steps of the water's
/// ceilings in every river's last `PBD_MOUTH_N` cells (4), today and under
/// the candidate for each gorge depth.
#[test]
#[ignore = "a measurement"]
fn the_last_cells_steps() {
    let n: usize = std::env::var("PBD_MOUTH_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let cfg17 = TerrainConfig::for_version(17).expect("version 17");
    for seed in std::iter::once(cfg17.seed).chain(SEEDS) {
        let cfg = TerrainConfig { seed, ..cfg17 };
        let settings = cfg.rivers.unwrap();
        let map = super::map(&cfg, &settings);
        let dist = cells_to_sea(map);
        let mouths_n = mouths(map).len();
        let stats = |get: &dyn Fn(u32) -> [i32; 8]| {
            // [flat, riffle, 2..=4, 5..=8, 9..=16, 17+], terraces: a step
            // over a layer after a flat sample.
            let mut by = [0usize; 6];
            let mut terraces = 0;
            let mut falls_by_mouth: HashMap<usize, usize> = HashMap::new();
            for k in map.rivers().filter(|k| dist[k] <= n) {
                let c = get(k as u32);
                let next = map
                    .down(k)
                    .filter(|&d| map.nodes[d].river)
                    .map_or(0, |d| get(d as u32)[0]);
                let mut seq = c.to_vec();
                seq.push(next.max(0));
                let seq: Vec<i32> = seq.into_iter().map(|v| v.max(0)).collect();
                for i in 0..8 {
                    let s = seq[i] - seq[i + 1];
                    let b = match s {
                        0 => 0,
                        1 => 1,
                        2..=4 => 2,
                        5..=8 => 3,
                        9..=16 => 4,
                        _ => 5,
                    };
                    by[b] += 1;
                    let flat_before = i > 0 && seq[i - 1] == seq[i];
                    if s > 1 && flat_before {
                        terraces += 1;
                    }
                    if s > 1 {
                        let mut m = k;
                        while let Some(d) = map.down(m).filter(|&d| map.nodes[d].river) {
                            m = d;
                        }
                        *falls_by_mouth.entry(m).or_default() += 1;
                    }
                }
            }
            let mut per: [usize; 4] = [0; 4];
            for v in falls_by_mouth.values() {
                per[(*v).min(3)] += 1;
            }
            per[0] = mouths_n - falls_by_mouth.len();
            (by, terraces, per)
        };
        let today = stats(&|k| map.ceilings[&k]);
        eprintln!(
            "STEPS seed {seed:#x} today: by size [0,1,2-4,5-8,9-16,17+] {:?}, terraces {}, mouths by steps over a layer [0,1,2,3+] {:?}",
            today.0, today.1, today.2
        );
        for g in [6, 8, 12] {
            let e = eased_candidate(map, n, g);
            let s = stats(&|k| e[&k].0);
            let max_cut = e
                .values()
                .flat_map(|(_, c)| c.iter())
                .max()
                .copied()
                .unwrap_or(0);
            let cut_cols = e
                .values()
                .flat_map(|(_, c)| c.iter())
                .filter(|&&c| c > 0)
                .count();
            eprintln!(
                "STEPS seed {seed:#x} gorge {g}: by size {:?}, terraces {}, mouths by steps over a layer {:?}, samples cut {cut_cols}, deepest {max_cut}",
                s.0, s.1, s.2
            );
        }
    }
}
