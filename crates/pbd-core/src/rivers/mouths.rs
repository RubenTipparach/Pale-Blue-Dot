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
const STEP_M: f32 = 1.4;
/// Water this deep under the sea's level is the open sea: a noise channel's
/// bed is 3 m under, a river's 2 m.
const DEEP_M: i32 = -6;
/// A flood this many columns wide without meeting deep water is a body of
/// water of its own, called the sea (about 40 hectares).
const CAP: usize = 200_000;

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
    /// Columns flooded.
    pub flooded: usize,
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
                    if s == 0 && !there.river {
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
            flooded: 0,
        };
    }
    let (reached, lowest, step, flooded, raised, natural) = flood(&mut grid, &seeds);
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
    Mouth {
        end,
        lowest,
        step,
        flooded,
    }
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

/// The instrument: where every river of the newest Tenebris and of three
/// other seeds ends. `cargo test -p pbd-core --profile fast -- --ignored
/// --nocapture where_rivers_end`.
#[test]
#[ignore = "a measurement: minutes"]
fn where_rivers_end() {
    let version = std::env::var("PBD_MOUTH_VERSION")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(16);
    let cfg = TerrainConfig::for_version(version).expect("the version");
    report(&format!("tenebris v{version}"), &cfg);
    for seed in [0x1111_2222u64, 0x0bad_cafe, 0x7e57_5eed] {
        report(
            &format!("tenebris v{version} seed {seed:#x}"),
            &TerrainConfig { seed, ..cfg },
        );
    }
}
