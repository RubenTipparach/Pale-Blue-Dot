//! Rivers that run down to the sea, reach by reach (generator version 8,
//! `ocean-environments` design 13).
//!
//! **The stage is a field.** A column is a pure function of its direction, so
//! a river's water level cannot come from a walk done when a tier is built:
//! two tiers would disagree at their seam. It comes instead from one
//! drainage map of the whole body, built once per world from the generator's
//! own ground and nothing else, so every tier, every thread and every run
//! reads the same river.
//!
//! **The map** is a latitude-longitude lattice (`cell_deg`, 0.5 degrees: 42 m
//! at the equator). Its drainage is the priority flood: from every sea cell
//! outward in rising order of the level water would spill at, each land cell
//! drains into the neighbour it was reached from. So every land cell drains
//! to the sea by construction, down a path whose spill level never rises,
//! and a hollow is crossed at its spill rather than trapping the water. A
//! cell is river where enough cells drain through it (`min_catchment`).
//!
//! **A reach** is the stretch of river from one lattice cell to the next
//! downstream. Its water stands at that cell's spill less a metre, so it
//! never rises downstream; where it falls between reaches the drop is a
//! riffle (one layer) or a fall (more), at the lattice cell where the reach
//! begins.

use crate::planet_gen::{self, TerrainConfig};
use crate::river_cache::{self, RiverField};
use crate::terrain::Material;
use glam::Vec3;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::{Mutex, OnceLock};

/// How rivers are laid out (generator version 8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverSettings {
    /// The drainage lattice's spacing, degrees.
    pub cell_deg: f32,
    /// How many lattice cells must drain through a cell for it to be river.
    pub min_catchment: u32,
    /// Rivers rise no higher than this, metres over the sea: springs are in
    /// the hills, not on the peaks.
    pub max_spring_m: f32,
    /// Half the river's width at its smallest, a stream at its spring,
    /// metres; it widens with its catchment up to `max_half_width_m`. And
    /// the banks beside it.
    pub half_width_m: f32,
    pub max_half_width_m: f32,
    pub bank_m: f32,
    /// How far the river wanders either side of the lattice's straight line,
    /// metres, along a smooth field.
    pub meander_m: f32,
    /// Marsh pools stand only where the ground round them stands as high
    /// (the rim), sampled this far out, metres.
    pub rim_m: f32,
    /// A river's water never rises downstream (generator version 11,
    /// `river-downhill`): its top is the lowest bank clamp met along its line
    /// from its spring, carried down every reach and across every
    /// confluence, in place of each point's own clamp.
    pub downhill: bool,
    /// A river ends only at the open sea (generator version 17,
    /// `rivers-reach-the-sea`): sea-level water that land shuts in is a lake
    /// the river runs through and out of, at the sea's level from there on;
    /// and its mouth comes down to the sea's level, runs straight into the
    /// sea cell it ends at, and raises no bank over ground under the sea.
    pub to_sea: bool,
    /// A river comes down to the sea as rapids (generator version 18,
    /// `rivers-reach-the-sea` design 10): within this many cells of the sea
    /// its ceilings are eased from the sea up, a layer a sample, so its last
    /// stretch is no staircase of flat pools. Zero: not eased.
    pub rapids_cells: u32,
    /// The deepest the easing cuts a river under its own level, metres;
    /// where it would cut deeper the coast is a cliff and the river falls
    /// once instead.
    pub rapids_gorge_m: i32,
    /// How far down a river its rapids fall a layer, metres, at most a
    /// layer a ceiling sample.
    pub rapids_run_m: f32,
    /// A mouth's reach widens to twice the river at the sea (version 18,
    /// design 10.2): an estuary.
    pub estuary: bool,
}

impl RiverSettings {
    pub const V8: Self = Self {
        cell_deg: 0.5,
        min_catchment: 40,
        max_spring_m: 90.0,
        half_width_m: 2.2,
        max_half_width_m: 9.0,
        bank_m: 7.0,
        meander_m: 7.0,
        rim_m: 2.9,
        downhill: false,
        to_sea: false,
        rapids_cells: 0,
        rapids_gorge_m: 0,
        rapids_run_m: 0.0,
        estuary: false,
    };

    /// Version 11 (`river-downhill`): version 8's rivers, never running
    /// uphill.
    pub const V11: Self = Self {
        downhill: true,
        ..Self::V8
    };

    /// Version 17 (`rivers-reach-the-sea`): version 11's rivers, every one
    /// of them reaching the open sea.
    pub const V17: Self = Self {
        to_sea: true,
        ..Self::V11
    };

    /// Version 18 (`rivers-reach-the-sea` design 10, the owner 2026-12-05:
    /// "it's a bug not a new feature"): version 17's rivers, coming down to
    /// the sea as rapids over their last four cells, with one fall only off
    /// a cliff, into a mouth that widens.
    pub const V18: Self = Self {
        rapids_cells: 4,
        rapids_gorge_m: 8,
        rapids_run_m: 5.25,
        estuary: true,
        ..Self::V17
    };
}

/// The spacing of the grid a mouth's water is flooded on, metres: half a
/// cell (`rivers-reach-the-sea` design 2).
pub(crate) const FLOOD_STEP_M: f32 = 1.4;
/// Ground this far under the sea's level, whole metres, is the open sea: a
/// noise channel's bed is 3 m under, a river's 2 m.
pub(crate) const FLOOD_DEEP_M: i32 = -6;
/// A flood this many columns wide without meeting deep water is a body of
/// water of its own, called the sea (about 40 hectares).
pub(crate) const FLOOD_CAP: usize = 200_000;

/// The spacing a sheet's levels fall by, metres: one cell.
const CELL_M: f32 = 2.833;
const MEANDER_SALT: u64 = 0x3EA_DE55;
/// How wide the levee round a river's valley is, metres.
const LEVEE_M: f32 = 3.0;
/// How far the levee's outer slope runs down to the ground, at most, metres.
const LEVEE_FOOT_M: f32 = 12.0;
/// How far past a river's banks its ground is sealed from caves, metres.
const SEAL_M: f32 = LEVEE_M + LEVEE_FOOT_M;
const NONE: u32 = u32::MAX;

/// One lattice cell of the drainage map.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Node {
    /// The cell it drains into, or `NONE` for the sea.
    down: u32,
    /// Whether it is river.
    river: bool,
    /// Its water's top, whole metres over sea level (river cells).
    level: i32,
    /// The most any river reach feeding it stands above it, metres.
    drop: i32,
    /// Half its width, metres: wider the more drains through it.
    half_width: f32,
}

/// One cell of a river's [`RiverMap::course`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CourseStep {
    /// The lattice cell's centre, a unit direction.
    pub centre: Vec3,
    /// The river's half width there, metres.
    pub half_width_m: f32,
    /// Its water's top, whole metres over sea level.
    pub level: i32,
    /// False for the last step: the sea cell the river runs into.
    pub river: bool,
}

/// The body's drainage, built once per world.
#[derive(Debug, PartialEq)]
pub struct RiverMap {
    width: usize,
    height: usize,
    cell_deg: f32,
    nodes: Vec<Node>,
    /// Per lattice cell, whether any river cell is in its 5 x 5 window: the
    /// window [`Self::at_widened`] scans, so a point whose cell says no has
    /// no river within any reach it asks for (`river-cache` design 11).
    near: Vec<bool>,
    /// Under `downhill` (`river-downhill`): each river cell's water ceiling
    /// along its reach, at [`CEILING_SAMPLES`] points from its centre toward
    /// its downstream cell's, whole metres over sea level; non-increasing
    /// along the reach and from reach to reach. Empty otherwise.
    ceilings: std::collections::HashMap<u32, [i32; CEILING_SAMPLES]>,
    /// Under `to_sea` (`rivers-reach-the-sea` design 5.4): the highest water
    /// in or falling into each river cell's reach, whole metres over sea
    /// level, which its levee stands a layer over. Empty otherwise.
    levees: std::collections::HashMap<u32, i32>,
}

/// How many points along a reach its water's ceiling is sampled at.
pub const CEILING_SAMPLES: usize = 8;

/// A river at a point: how far from its line, how far down its reach, its
/// water's top and the drop into the reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverHere {
    /// Metres from the river's line.
    pub across_m: f32,
    /// Metres down the reach from where it begins.
    pub along_m: f32,
    /// The reach's water top, whole metres over sea level.
    pub level: i32,
    /// How far the water falls into this reach where it begins, metres.
    pub drop: i32,
    /// Up the river from here: a unit tangent at the point.
    pub upstream: Vec3,
    /// Half the river's width here, metres.
    pub half_width_m: f32,
    /// The river cell whose reach this is, and how far down the reach,
    /// 0..1: where its water's ceiling is read (`river-downhill`).
    pub node: u32,
    pub t: f32,
}

impl RiverMap {
    fn centre(&self, index: usize) -> Vec3 {
        let (i, j) = (index % self.width, index / self.width);
        let lat = (-90.0 + (j as f32 + 0.5) * self.cell_deg).to_radians();
        let lon = (-180.0 + (i as f32 + 0.5) * self.cell_deg).to_radians();
        Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin())
    }

    fn cell_of(&self, d: Vec3) -> (i64, i64) {
        let lat = d.y.clamp(-1.0, 1.0).asin().to_degrees();
        let lon = d.z.atan2(d.x).to_degrees();
        (
            ((lon + 180.0) / self.cell_deg).floor() as i64,
            ((lat + 90.0) / self.cell_deg).floor() as i64,
        )
    }

    fn index(&self, i: i64, j: i64) -> Option<usize> {
        if j < 0 || j >= self.height as i64 {
            return None;
        }
        let i = i.rem_euclid(self.width as i64);
        Some(j as usize * self.width + i as usize)
    }

    /// Build the drainage of `cfg`'s ground (with no rivers in it), its
    /// ground sampled on every core.
    pub fn build(cfg: &TerrainConfig, settings: &RiverSettings) -> Self {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        Self::build_on(cfg, settings, threads)
    }

    /// [`Self::build`] on `threads` threads (`river-cache` design 2). The
    /// lattice's altitudes are pure and independent, so they are sampled in
    /// chunks on scoped threads and joined in order; the flood after them is
    /// one thread. The map does not depend on the count.
    pub fn build_on(cfg: &TerrainConfig, settings: &RiverSettings, threads: usize) -> Self {
        let width = (360.0 / settings.cell_deg).round() as usize;
        let height = (180.0 / settings.cell_deg).round() as usize;
        let mut map = Self {
            width,
            height,
            cell_deg: settings.cell_deg,
            nodes: vec![
                Node {
                    down: NONE,
                    river: false,
                    level: 0,
                    drop: 0,
                    half_width: 0.0,
                };
                width * height
            ],
            near: Vec::new(),
            ceilings: Default::default(),
            levees: Default::default(),
        };
        let ground = TerrainConfig {
            rivers: None,
            ..*cfg
        };
        let sea = cfg.sea_level_m;
        let mut alt = vec![0.0f32; width * height];
        let chunk = (width * height).div_ceil(threads.max(1)).max(1);
        std::thread::scope(|scope| {
            for (n, out) in alt.chunks_mut(chunk).enumerate() {
                let (map, ground) = (&map, &ground);
                scope.spawn(move || {
                    for (i, a) in out.iter_mut().enumerate() {
                        *a = planet_gen::surface_altitude(ground, map.centre(n * chunk + i));
                    }
                });
            }
        });
        let mut lake = vec![false; width * height];
        map.drain(&alt, &lake, sea, settings);
        if settings.to_sea {
            // A river ends only at the open sea (`rivers-reach-the-sea`
            // design 5.1): the sea cell each mouth ends at is proven by a
            // flood of the ground without rivers, and one that land shuts in
            // is a lake, land to the next flood. Until every mouth's is
            // proven.
            let mut proven = vec![false; width * height];
            for _ in 0..64 {
                let mut ends: Vec<usize> = map
                    .rivers()
                    .filter_map(|k| map.down(k))
                    .filter(|&d| !map.nodes[d].river && !proven[d])
                    .collect();
                ends.sort_unstable();
                ends.dedup();
                if ends.is_empty() {
                    break;
                }
                let mut found: Vec<Option<Vec<usize>>> = vec![None; ends.len()];
                let chunk = ends.len().div_ceil(threads.max(1)).max(1);
                std::thread::scope(|scope| {
                    for (ends, found) in ends.chunks(chunk).zip(found.chunks_mut(chunk)) {
                        let (map, ground, alt) = (&map, &ground, &alt);
                        scope.spawn(move || {
                            for (&d, f) in ends.iter().zip(found) {
                                *f = map.shut_in(ground, alt, d);
                            }
                        });
                    }
                });
                let mut any = false;
                for (&d, f) in ends.iter().zip(found) {
                    match f {
                        None => proven[d] = true,
                        Some(cells) => {
                            for k in cells {
                                any |= !lake[k];
                                lake[k] = true;
                            }
                        }
                    }
                }
                if !any {
                    break;
                }
                map.drain(&alt, &lake, sea, settings);
            }
        }
        map.fill_near();
        if settings.downhill {
            map.fill_ceilings(cfg, settings, threads);
        }
        map
    }

    /// The drainage of the lattice's ground `alt`: the priority flood from
    /// every sea cell (a cell under the sea's level that is no `lake`), each
    /// land cell's way down, and which cells are river.
    fn drain(&mut self, alt: &[f32], lake: &[bool], sea: f32, settings: &RiverSettings) {
        let (width, height) = (self.width, self.height);
        for node in &mut self.nodes {
            *node = Node {
                down: NONE,
                river: false,
                level: 0,
                drop: 0,
                half_width: 0.0,
            };
        }
        let map = self;
        let is_sea = |k: usize| alt[k] < sea && !lake[k];
        // The priority flood, in a fixed order: the spill in millimetres,
        // then the index.
        let key = |m: f32| (m * 1000.0).round() as i64;
        let mut spill = vec![f32::NAN; width * height];
        let mut heap = BinaryHeap::new();
        for k in (0..alt.len()).filter(|&k| is_sea(k)) {
            spill[k] = sea;
            heap.push(Reverse((key(sea), k as u32)));
        }
        let mut order = Vec::with_capacity(width * height);
        let mut done = vec![false; width * height];
        while let Some(Reverse((_, k))) = heap.pop() {
            let k = k as usize;
            if done[k] {
                continue;
            }
            done[k] = true;
            order.push(k);
            let (i, j) = ((k % width) as i64, (k / width) as i64);
            for (di, dj) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (-1, 1),
                (1, -1),
                (-1, -1),
            ] {
                let Some(n) = map.index(i + di, j + dj) else {
                    continue;
                };
                if done[n] || !spill[n].is_nan() && spill[n] <= alt[n].max(spill[k]) {
                    continue;
                }
                let s = alt[n].max(spill[k]);
                spill[n] = s;
                map.nodes[n].down = k as u32;
                heap.push(Reverse((key(s), n as u32)));
            }
        }
        // Sea cells drain nowhere.
        for k in (0..alt.len()).filter(|&k| is_sea(k)) {
            map.nodes[k].down = NONE;
        }
        // What drains through each cell: upstream first.
        let mut catchment = vec![1u32; width * height];
        for &k in order.iter().rev() {
            let down = map.nodes[k].down;
            if down != NONE {
                catchment[down as usize] += catchment[k];
            }
        }
        for &k in &order {
            let node = &mut map.nodes[k];
            node.level = ((spill[k] - sea).floor() as i32 - 1).max(0);
            node.river = !is_sea(k)
                && catchment[k] >= settings.min_catchment
                && spill[k] < sea + settings.max_spring_m;
            // A stream at its spring, a metre and a half wider each time
            // its catchment doubles.
            let grown = (catchment[k] as f32 / settings.min_catchment as f32)
                .max(1.0)
                .log2();
            node.half_width = (settings.half_width_m + 1.5 * grown).min(settings.max_half_width_m);
        }
        if settings.to_sea {
            // From a lake on a river stands at the sea's level
            // (`rivers-reach-the-sea` design 5.2): upstream first.
            let mut low = vec![false; width * height];
            for &k in order.iter().rev() {
                if (lake[k] && map.nodes[k].river) || low[k] {
                    map.nodes[k].level = 0;
                    let down = map.nodes[k].down;
                    if down != NONE {
                        low[down as usize] = true;
                    }
                }
            }
        }
        // The sea cell a river runs into is part of its mouth.
        for k in 0..width * height {
            if map.nodes[k].river {
                let down = map.nodes[k].down;
                if down != NONE {
                    let (level, drop) = (map.nodes[k].level, map.nodes[down as usize].level);
                    let d = &mut map.nodes[down as usize];
                    d.drop = d.drop.max(level - drop);
                }
            }
        }
    }

    /// Whether the sea-level water at sea cell `d` is shut in by land
    /// (`rivers-reach-the-sea` design 5.1): the ground without rivers
    /// flooded from its centre on a [`FLOOD_STEP_M`] grid, through its four
    /// neighbours, until it meets ground [`FLOOD_DEEP_M`] under the sea or
    /// has covered [`FLOOD_CAP`] columns. `None` when it joins the open sea;
    /// otherwise the lattice's cells under the sea whose centres the flood
    /// covered, `d` among them, in rising order.
    fn shut_in(&self, ground: &TerrainConfig, alt: &[f32], d: usize) -> Option<Vec<usize>> {
        let sea = ground.sea_level_m;
        let origin = self.centre(d);
        let east = Vec3::Y.cross(origin).normalize_or(Vec3::X);
        let north = origin.cross(east);
        let s = FLOOD_STEP_M / ground.radius_m;
        let dir = |(i, j): (i32, i32)| {
            (origin + east * (i as f32 * s) + north * (j as f32 * s)).normalize()
        };
        let floor = |at: (i32, i32)| {
            (planet_gen::surface_altitude(ground, dir(at)).floor() - sea.round()) as i32
        };
        let mut seen = std::collections::HashSet::from([(0, 0)]);
        let mut queue = std::collections::VecDeque::from([(0, 0)]);
        let mut cells = std::collections::BTreeSet::from([d]);
        while let Some(at) = queue.pop_front() {
            let f = floor(at);
            if f >= 0 {
                continue;
            }
            if f <= FLOOD_DEEP_M || seen.len() > FLOOD_CAP {
                return None;
            }
            let (ci, cj) = self.cell_of(dir(at));
            if let Some(k) = self.index(ci, cj)
                && alt[k] < sea
                && !cells.contains(&k)
            {
                let v = (self.centre(k) - origin * self.centre(k).dot(origin)) / s;
                let c = (v.dot(east).round() as i32, v.dot(north).round() as i32);
                if c == at {
                    cells.insert(k);
                }
            }
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (at.0 + di, at.1 + dj);
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        Some(cells.into_iter().collect())
    }

    /// The water's ceiling along every river's reach (`river-downhill`
    /// design): each reach sampled at [`CEILING_SAMPLES`] points of its line
    /// (on every core), each sample's bank clamp as `top_here` makes it, then
    /// a running minimum carried down every reach from the springs, a
    /// confluence taking the lower of its feeders. So the water never rises
    /// downstream.
    fn fill_ceilings(&mut self, cfg: &TerrainConfig, settings: &RiverSettings, threads: usize) {
        let rivers: Vec<usize> = self.rivers().collect();
        let sea = cfg.sea_level_m;
        let clamp_of = |k: usize| -> [i32; CEILING_SAMPLES] {
            let node = self.nodes[k];
            let a = self.centre(k);
            let b = if node.down == NONE {
                a
            } else {
                self.centre(node.down as usize)
            };
            let dir = (b - a).normalize_or_zero();
            std::array::from_fn(|i| {
                let t = (i as f32 + 0.5) / CEILING_SAMPLES as f32;
                let rim = (self.half_width_at(settings, k, t) + settings.bank_m) / cfg.radius_m;
                let on = a.lerp(b, t).normalize_or(a);
                // The line wanders as `at_widened` reads it.
                let wander =
                    (planet_gen::noise01(cfg.seed ^ MEANDER_SALT, on, cfg.scale_of(60.0), 2) - 0.5)
                        * 2.0
                        * settings.meander_m
                        * self.wander_share(settings, k, t);
                let side = on.cross(dir).normalize_or_zero();
                let centre = (on + side * (wander / cfg.radius_m)).normalize_or(on);
                let east = Vec3::Y.cross(centre).normalize_or(Vec3::X);
                let north = centre.cross(east);
                let low = (0..6)
                    .map(|j| {
                        let ang = j as f32 * std::f32::consts::TAU / 6.0;
                        let n = (centre + (east * ang.cos() + north * ang.sin()) * rim).normalize();
                        planet_gen::surface_altitude_unrivered(cfg, n)
                    })
                    .fold(
                        planet_gen::surface_altitude_unrivered(cfg, centre),
                        f32::min,
                    );
                (low - sea).floor() as i32 - 1
            })
        };
        let mut clamps = vec![[0i32; CEILING_SAMPLES]; rivers.len()];
        let chunk = rivers.len().div_ceil(threads.max(1)).max(1);
        std::thread::scope(|scope| {
            for (n, out) in clamps.chunks_mut(chunk).enumerate() {
                let (rivers, clamp_of) = (&rivers, &clamp_of);
                scope.spawn(move || {
                    for (i, c) in out.iter_mut().enumerate() {
                        *c = clamp_of(rivers[n * chunk + i]);
                    }
                });
            }
        });
        // Feeders first: each cell after every river cell draining into it.
        let at: std::collections::HashMap<usize, usize> =
            rivers.iter().enumerate().map(|(i, &k)| (k, i)).collect();
        let down_of = |i: usize| -> Option<usize> {
            let d = self.nodes[rivers[i]].down;
            (d != NONE)
                .then(|| at.get(&(d as usize)).copied())
                .flatten()
        };
        let mut feeders = vec![0u32; rivers.len()];
        for i in 0..rivers.len() {
            if let Some(d) = down_of(i) {
                feeders[d] += 1;
            }
        }
        let mut ready: Vec<usize> = (0..rivers.len()).filter(|&i| feeders[i] == 0).collect();
        // In a fixed order, so the table is the same however it is reached.
        ready.sort_unstable_by_key(|&i| rivers[i]);
        if settings.to_sea {
            // A mouth comes down to the sea's level in its last stretch
            // (`rivers-reach-the-sea` design 5.2).
            for (i, c) in clamps.iter_mut().enumerate() {
                if down_of(i).is_none() {
                    // Two samples, 10 m of a 42 m reach: the levee's rule
                    // reads two cells up the river ([`Self::at_sea_level`]).
                    for s in &mut c[CEILING_SAMPLES - 2..] {
                        *s = (*s).min(0);
                    }
                }
            }
        }
        let mut incoming = vec![i32::MAX; rivers.len()];
        let mut ceilings = std::collections::HashMap::with_capacity(rivers.len());
        while let Some(i) = ready.pop() {
            let k = rivers[i];
            let mut ceiling = incoming[i].min(self.nodes[k].level);
            let mut out = [0i32; CEILING_SAMPLES];
            for (o, &c) in out.iter_mut().zip(&clamps[i]) {
                ceiling = ceiling.min(c);
                *o = ceiling;
            }
            ceilings.insert(k as u32, out);
            if let Some(d) = down_of(i) {
                incoming[d] = incoming[d].min(ceiling);
                feeders[d] -= 1;
                if feeders[d] == 0 {
                    ready.push(d);
                }
            }
        }
        // Each reach ends at the level the reach it runs into starts at: a
        // stream higher than the river it joins falls into it in its last
        // stretch, so near a junction no point reads the higher stream's
        // water above the river's.
        // (Its first point, which is the lowest of the junction's start and
        // its own first bank.)
        for i in 0..rivers.len() {
            let Some(d) = down_of(i) else {
                continue;
            };
            let Some(first) = ceilings.get(&(rivers[d] as u32)).map(|c| c[0]) else {
                continue;
            };
            if let Some(c) = ceilings.get_mut(&(rivers[i] as u32)) {
                c[CEILING_SAMPLES - 1] = c[CEILING_SAMPLES - 1].min(first);
            }
        }
        if settings.rapids_cells > 0 {
            self.ease_to_sea(settings, &rivers, cfg.radius_m, &mut ceilings);
        }
        if settings.to_sea {
            // Each reach's levee: over its own water at its highest (its
            // start) and its feeders'.
            let mut levees: std::collections::HashMap<u32, i32> =
                ceilings.iter().map(|(&k, c)| (k, c[0].max(0))).collect();
            for i in 0..rivers.len() {
                let (Some(d), Some(c)) = (down_of(i), ceilings.get(&(rivers[i] as u32))) else {
                    continue;
                };
                if let Some(l) = levees.get_mut(&(rivers[d] as u32)) {
                    *l = (*l).max(c[0]);
                }
            }
            self.levees = levees;
        }
        self.ceilings = ceilings;
    }

    /// The rapids to the sea (`rivers-reach-the-sea` design 10.1): every
    /// river cell within `rapids_cells` of the sea has its ceilings eased
    /// from the sea up, downstream cells first, so a confluence reads the
    /// eased river it joins. Walking up, a sample stands at most a layer
    /// a `rapids_run_m` over the one below it, and at most a layer (the
    /// sea, 0, below a mouth's reach): where its
    /// own ceiling is higher the river is cut into its ground, a riffle a
    /// sample, unless the cut would be deeper than `rapids_gorge_m`, a cliff,
    /// where it keeps its own and falls once. Past `rapids_cells` a cut may
    /// only shrink going up, so the rapids work back into the pool above
    /// until they meet its level and end in no new step. Never higher than
    /// the ceiling it eases, and never rising downstream.
    fn ease_to_sea(
        &self,
        settings: &RiverSettings,
        rivers: &[usize],
        radius: f32,
        ceilings: &mut std::collections::HashMap<u32, [i32; CEILING_SAMPLES]>,
    ) {
        let down_river = |k: usize| -> Option<usize> {
            let d = self.nodes[k].down;
            (d != NONE && self.nodes[d as usize].river).then_some(d as usize)
        };
        // Cells to the sea: one for a mouth's reach.
        let mut dist: std::collections::HashMap<usize, u32> =
            std::collections::HashMap::with_capacity(rivers.len());
        for &k in rivers {
            if dist.contains_key(&k) {
                continue;
            }
            let mut path = vec![k];
            let mut base = 0;
            let mut at = k;
            while let Some(d) = down_river(at) {
                if let Some(&n) = dist.get(&d) {
                    base = n;
                    break;
                }
                path.push(d);
                at = d;
            }
            for (i, &c) in path.iter().rev().enumerate() {
                dist.insert(c, base + 1 + i as u32);
            }
        }
        let mut order: Vec<usize> = rivers.to_vec();
        order.sort_unstable_by_key(|k| (dist[k], *k));
        // How many river cells feed each: a fall is carried down into a
        // cell only one river feeds.
        let mut feeders: std::collections::HashMap<usize, u32> = Default::default();
        for &k in rivers {
            if let Some(d) = down_river(k) {
                *feeders.entry(d).or_default() += 1;
            }
        }
        // Each cell's first sample and its cut, for the cells above it,
        // metres over the sea (the eased water is carried unrounded, so a
        // short reach's samples share a riffle).
        let mut first: std::collections::HashMap<usize, (f32, f32)> =
            std::collections::HashMap::with_capacity(rivers.len());
        // Each eased cell: its tops, its rises, what is below its last
        // sample, and its one fall's top sample.
        struct Eased {
            tops: [f32; CEILING_SAMPLES],
            rises: [f32; CEILING_SAMPLES],
            below: f32,
            fall: Option<usize>,
        }
        let mut eased: std::collections::HashMap<usize, Eased> =
            std::collections::HashMap::with_capacity(rivers.len());
        for k in order {
            let Some(c) = ceilings.get(&(k as u32)).copied() else {
                continue;
            };
            let (mut below, mut cut_below) = match down_river(k) {
                Some(d) => first
                    .get(&d)
                    .copied()
                    .unwrap_or((c[CEILING_SAMPLES - 1].max(0) as f32, 0.0)),
                None => (0.0, 0.0),
            };
            let near = dist[&k] <= settings.rapids_cells;
            let joins = down_river(k).is_some();
            // A layer a `rapids_run_m` down the reach, and never more than a
            // layer a sample: a lattice cell is shorter east to west toward
            // the poles, and longer on a diagonal.
            let down = self.nodes[k].down;
            let spacing = if down == NONE {
                0.0
            } else {
                self.centre(k).angle_between(self.centre(down as usize)) * radius
                    / CEILING_SAMPLES as f32
            };
            let riffle = (spacing / settings.rapids_run_m.max(1e-3)).min(1.0);
            // A reach ends no higher than the reach it runs into starts
            // (`fill_ceilings`): no riffle across a junction.
            let rises: [f32; CEILING_SAMPLES] = std::array::from_fn(|i| {
                if joins && i == CEILING_SAMPLES - 1 {
                    0.0
                } else {
                    riffle
                }
            });
            let below_reach = below;
            let mut tops = [0.0f32; CEILING_SAMPLES];
            let mut falls = [false; CEILING_SAMPLES];
            for i in (0..CEILING_SAMPLES).rev() {
                let own = c[i].max(0) as f32;
                let cut = own - (below + rises[i]);
                let limit = if near {
                    settings.rapids_gorge_m as f32
                } else {
                    cut_below
                };
                let (top, cut) = if cut > 0.0 && cut <= limit {
                    (below + rises[i], cut)
                } else {
                    falls[i] = cut > 0.0;
                    (own, 0.0)
                };
                tops[i] = top;
                below = top;
                cut_below = cut;
            }
            // One fall (design 10.1): where a cliff steps twice in a reach,
            // the samples between its falls are eased on down from the lower
            // one, cut deeper, so the river falls once, from the upper.
            let upper = falls.iter().position(|&f| f);
            if near
                && let (Some(upper), Some(lower)) = (upper, falls.iter().rposition(|&f| f))
                && upper < lower
            {
                let mut b = if lower + 1 < CEILING_SAMPLES {
                    tops[lower + 1]
                } else {
                    below_reach
                };
                for i in (upper + 1..=lower).rev() {
                    b = (b + rises[i]).min(tops[i]);
                    tops[i] = b;
                }
            }
            let fall = upper.filter(|_| near);
            // And where it steps again in the reach below, which only this
            // river feeds: that reach's samples down to its fall and this
            // one's after its own are eased down from the lower fall too.
            if let (Some(f), Some(d)) = (fall, down_river(k))
                && feeders.get(&d) == Some(&1)
                && let Some(e) = eased.get_mut(&d)
                && let Some(u) = e.fall
            {
                let mut b = if u + 1 < CEILING_SAMPLES {
                    e.tops[u + 1]
                } else {
                    e.below
                };
                for i in (0..=u).rev() {
                    b = (b + e.rises[i]).min(e.tops[i]);
                    e.tops[i] = b;
                }
                e.fall = None;
                for i in (f + 1..CEILING_SAMPLES).rev() {
                    b = (b + rises[i]).min(tops[i]);
                    tops[i] = b;
                }
            }
            first.insert(k, (below, cut_below));
            eased.insert(
                k,
                Eased {
                    tops,
                    rises,
                    below: below_reach,
                    fall,
                },
            );
        }
        for (k, e) in eased {
            if let Some(c) = ceilings.get_mut(&(k as u32)) {
                for (s, top) in c.iter_mut().zip(e.tops) {
                    *s = top.floor() as i32;
                }
            }
        }
    }

    /// Half river cell `k`'s width `t` of the way down its reach, metres:
    /// its own, but under `estuary` a mouth's reach widens to twice it at
    /// the sea (`rivers-reach-the-sea` design 10.2).
    fn half_width_at(&self, settings: &RiverSettings, k: usize, t: f32) -> f32 {
        let node = self.nodes[k];
        let down = node.down;
        if settings.estuary && down != NONE && !self.nodes[down as usize].river {
            node.half_width * (1.0 + t.clamp(0.0, 1.0))
        } else {
            node.half_width
        }
    }

    /// How much of its wander a river's line keeps `t` of the way down river
    /// cell `k`'s reach: all of it, but under `to_sea` a mouth's reach eases
    /// to none at its end, so the channel ends on the sea cell's centre
    /// (`rivers-reach-the-sea` design 5.3).
    fn wander_share(&self, settings: &RiverSettings, k: usize, t: f32) -> f32 {
        let down = self.nodes[k].down;
        if settings.to_sea && down != NONE && !self.nodes[down as usize].river {
            1.0 - t.clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// The water's ceiling where `here` is (`river-downhill`), whole metres
    /// over sea level; `None` without one (not `downhill`, or a cell the
    /// table lacks).
    pub fn ceiling(&self, here: &RiverHere) -> Option<i32> {
        let c = self.ceilings.get(&here.node)?;
        let i = ((here.t * CEILING_SAMPLES as f32) as usize).min(CEILING_SAMPLES - 1);
        Some(c[i])
    }

    /// The highest river water at `d` in the reach `here` and within two
    /// cells up the river from it, whole metres over sea level: what a levee
    /// over ground under the sea has to hold (`rivers-reach-the-sea` design
    /// 5.4). Not over the sea's level where the river has come down to it;
    /// over it at a fall's foot. `None` without ceilings.
    fn water_near(
        &self,
        cfg: &TerrainConfig,
        settings: &RiverSettings,
        here: &RiverHere,
        d: Vec3,
    ) -> Option<i32> {
        let mut top = self.ceiling(here)?;
        if here.t >= 1.0 {
            // At and past a reach's end: its last water.
            return Some(top);
        }
        if here.along_m < 2.0 * CELL_M {
            // By the reach's start, whatever falls into it.
            top = top.max(self.levees.get(&here.node).copied().unwrap_or(top));
        }
        for n in 1..=2 {
            let at = (d.normalize_or(Vec3::Y) + here.upstream * (n as f32 * CELL_M / cfg.radius_m))
                .normalize();
            if let Some(c) = self
                .at_widened(cfg, settings, at, LEVEE_M + LEVEE_FOOT_M + CELL_M)
                .and_then(|up| self.ceiling(&up))
            {
                top = top.max(c);
            }
        }
        Some(top)
    }

    /// The near-river mask from the nodes.
    fn fill_near(&mut self) {
        let mut near = vec![false; self.nodes.len()];
        for (k, n) in near.iter_mut().enumerate() {
            let (i, j) = ((k % self.width) as i64, (k / self.width) as i64);
            *n = (-2..=2).any(|dj| {
                (-2..=2).any(|di| {
                    self.index(i + di, j + dj)
                        .is_some_and(|m| self.nodes[m].river)
                })
            });
        }
        self.near = near;
    }

    /// Whether a river cell is in the window round `d`'s lattice cell: false
    /// means [`Self::at_widened`] finds no river at `d` whatever the reach.
    pub fn may_reach(&self, d: Vec3) -> bool {
        let (ci, cj) = self.cell_of(d.normalize_or(Vec3::Y));
        self.index(ci, cj).is_none_or(|k| self.near[k])
    }

    /// The map's nodes as the cache file holds them.
    fn filed(&self) -> Vec<crate::river_cache::FiledNode> {
        self.nodes
            .iter()
            .map(|n| crate::river_cache::FiledNode {
                down: n.down,
                river: n.river,
                level: n.level,
                drop: n.drop,
                half_width: n.half_width,
            })
            .collect()
    }

    /// The map read back from the cache file.
    fn from_filed(
        settings: &RiverSettings,
        (width, height): (u32, u32),
        nodes: Vec<crate::river_cache::FiledNode>,
    ) -> Option<Self> {
        let (width, height) = (width as usize, height as usize);
        if width != (360.0 / settings.cell_deg).round() as usize
            || height != (180.0 / settings.cell_deg).round() as usize
            || nodes.len() != width * height
        {
            return None;
        }
        let mut map = Self {
            width,
            height,
            cell_deg: settings.cell_deg,
            nodes: nodes
                .into_iter()
                .map(|n| Node {
                    down: n.down,
                    river: n.river,
                    level: n.level,
                    drop: n.drop,
                    half_width: n.half_width,
                })
                .collect(),
            near: Vec::new(),
            ceilings: Default::default(),
            levees: Default::default(),
        };
        map.fill_near();
        Some(map)
    }

    /// The river at a direction, if `d` is within its banks' reach.
    pub fn at(&self, cfg: &TerrainConfig, settings: &RiverSettings, d: Vec3) -> Option<RiverHere> {
        self.at_widened(cfg, settings, d, 0.0)
    }

    /// [`Self::at`] with the banks' reach widened by `extra` metres: what a
    /// far cell, wider than the river, asks.
    pub fn at_widened(
        &self,
        cfg: &TerrainConfig,
        settings: &RiverSettings,
        d: Vec3,
        extra: f32,
    ) -> Option<RiverHere> {
        let d = d.normalize_or(Vec3::Y);
        let radius = cfg.radius_m;
        let (ci, cj) = self.cell_of(d);
        if self.index(ci, cj).is_some_and(|k| !self.near[k]) {
            return None;
        }
        let mut best: Option<RiverHere> = None;
        let mut best_q = f32::INFINITY;
        for dj in -2..=2 {
            for di in -2..=2 {
                let Some(k) = self.index(ci + di, cj + dj) else {
                    continue;
                };
                let node = self.nodes[k];
                if !node.river {
                    continue;
                }
                let a = self.centre(k);
                let b = if node.down == NONE {
                    a
                } else {
                    self.centre(node.down as usize)
                };
                // The tangent plane at `d`, in metres.
                let flat = |v: Vec3| (v - d * v.dot(d)) * radius;
                let (pa, pb) = (flat(a), flat(b));
                let seg = pb - pa;
                let len2 = seg.length_squared();
                let t = if len2 > 1e-6 {
                    (-pa.dot(seg) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let closest = pa + seg * t;
                // The line wanders along a smooth field read at its own point,
                // so the river curves rather than running ruler-straight.
                let side = if len2 > 1e-6 {
                    d.cross(seg / len2.sqrt())
                } else {
                    Vec3::ZERO
                };
                let on_line = (d + closest / radius).normalize_or(d);
                let wander =
                    (planet_gen::noise01(cfg.seed ^ MEANDER_SALT, on_line, cfg.scale_of(60.0), 2)
                        - 0.5)
                        * 2.0
                        * settings.meander_m
                        * self.wander_share(settings, k, t);
                let q = (-closest - side * wander).length();
                let half_width = self.half_width_at(settings, k, t);
                let reach = half_width + settings.bank_m + extra;
                if q < reach && q - half_width < best_q {
                    best_q = q - half_width;
                    best = Some(RiverHere {
                        half_width_m: half_width,
                        across_m: q,
                        along_m: t * len2.sqrt(),
                        level: node.level,
                        drop: node.drop,
                        upstream: if len2 > 1e-6 {
                            -seg / len2.sqrt()
                        } else {
                            Vec3::ZERO
                        },
                        node: k as u32,
                        t,
                    });
                }
            }
        }
        best
    }

    /// Every river cell's way to the sea, for a test: the levels down its
    /// path, which must never rise, and whether it reaches the sea.
    pub fn path_to_sea(&self, start: usize) -> (Vec<i32>, bool) {
        let mut levels = Vec::new();
        let mut k = start;
        for _ in 0..self.nodes.len() {
            let node = self.nodes[k];
            if !node.river {
                // A river's downstream is a river or the sea.
                return (levels, node.down == NONE);
            }
            levels.push(node.level);
            if node.down == NONE {
                return (levels, true);
            }
            k = node.down as usize;
        }
        (levels, false)
    }

    /// The river cells, for a test.
    pub fn rivers(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.nodes.len()).filter(|&k| self.nodes[k].river)
    }

    /// A lattice cell's centre and water level, for a capture's search.
    pub fn describe(&self, k: usize) -> (Vec3, i32, i32, bool) {
        let n = self.nodes[k];
        (self.centre(k), n.level, n.drop, n.down == NONE)
    }

    /// Half a river cell's width, metres.
    pub fn half_width(&self, k: usize) -> f32 {
        self.nodes[k].half_width
    }

    /// The cell a river cell drains into.
    pub fn down(&self, k: usize) -> Option<usize> {
        let d = self.nodes[k].down;
        (d != NONE).then_some(d as usize)
    }

    /// The whole river through the river cell nearest `d` within `within`
    /// cells of its lattice cell, from its source to the cell it meets the
    /// sea in (`river-cache` design 8, the river walk): up from that cell by
    /// the widest feeder (the one most water drains through) until no river
    /// feeds it, then down to the sea. Each step is a cell's centre, its
    /// river's half width, m, and its level. Empty with no river near.
    pub fn course(&self, d: Vec3, within: i64) -> Vec<CourseStep> {
        let d = d.normalize_or(Vec3::Y);
        let (ci, cj) = self.cell_of(d);
        let mut nearest: Option<(f32, usize)> = None;
        for dj in -within..=within {
            for di in -within..=within {
                let Some(k) = self.index(ci + di, cj + dj) else {
                    continue;
                };
                if !self.nodes[k].river {
                    continue;
                }
                let gap = self.centre(k).angle_between(d);
                if nearest.is_none_or(|(g, _)| gap < g) {
                    nearest = Some((gap, k));
                }
            }
        }
        let Some((_, start)) = nearest else {
            return Vec::new();
        };
        // Up: a feeder drains into its neighbour, so the eight cells round a
        // cell hold every one; the widest, ties to the lowest index.
        let mut source = start;
        for _ in 0..self.nodes.len() {
            let (i, j) = (source % self.width, source / self.width);
            let mut best: Option<usize> = None;
            for dj in -1i64..=1 {
                for di in -1i64..=1 {
                    let Some(k) = self.index(i as i64 + di, j as i64 + dj) else {
                        continue;
                    };
                    let n = self.nodes[k];
                    if k == source || !n.river || n.down != source as u32 {
                        continue;
                    }
                    if best.is_none_or(|b| n.half_width > self.nodes[b].half_width) {
                        best = Some(k);
                    }
                }
            }
            match best {
                Some(up) => source = up,
                None => break,
            }
        }
        let mut out = Vec::new();
        let mut k = source;
        for _ in 0..self.nodes.len() {
            let n = self.nodes[k];
            out.push(CourseStep {
                centre: self.centre(k),
                half_width_m: n.half_width,
                level: n.level,
                river: n.river,
            });
            if !n.river || n.down == NONE {
                break;
            }
            k = n.down as usize;
        }
        out
    }
}

/// One world's rivers: its config, its drainage map and its cache
/// (`river-cache` design 11). Leaked once per world, which lives as long as
/// the program.
struct World {
    cfg: TerrainConfig,
    settings: RiverSettings,
    digest: u64,
    map: OnceLock<RiverMap>,
    field: RiverField,
}

static WORLDS: Mutex<Vec<&'static World>> = Mutex::new(Vec::new());

fn world(cfg: &TerrainConfig, settings: &RiverSettings) -> &'static World {
    type Last = std::cell::Cell<Option<&'static World>>;
    thread_local! {
        // Every altitude asks: the last world without the lock.
        static LAST: Last = const { std::cell::Cell::new(None) };
    }
    if let Some(w) = LAST.with(|l| l.get())
        && w.cfg == *cfg
        && w.settings == *settings
    {
        return w;
    }
    let mut worlds = WORLDS.lock().expect("river worlds");
    let w = match worlds
        .iter()
        .find(|w| w.cfg == *cfg && w.settings == *settings)
    {
        Some(w) => *w,
        None => {
            let w: &'static World = Box::leak(Box::new(World {
                cfg: *cfg,
                settings: *settings,
                digest: river_cache::fnv(format!("{cfg:?} {settings:?}").as_bytes()),
                map: OnceLock::new(),
                field: RiverField::new(),
            }));
            worlds.push(w);
            w
        }
    };
    drop(worlds);
    LAST.with(|l| l.set(Some(w)));
    w
}

/// The drainage map of a world: read from its cache file when one matches,
/// built (and written) otherwise, the first time it is asked for.
pub fn map(cfg: &TerrainConfig, settings: &RiverSettings) -> &'static RiverMap {
    let w = world(cfg, settings);
    w.map.get_or_init(|| {
        let path = river_cache::dir().map(|dir| river_cache::path_for(&dir, cfg.seed, w.digest));
        if let Some(path) = &path
            && let Some((size, nodes)) = river_cache::read(path, w.digest, &w.field)
            && let Some(mut map) = RiverMap::from_filed(settings, size, nodes)
        {
            if settings.downhill {
                let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
                map.fill_ceilings(cfg, settings, threads);
            }
            return map;
        }
        let map = RiverMap::build(cfg, settings);
        if let Some(path) = &path {
            let size = (map.width as u32, map.height as u32);
            let _ = river_cache::write(path, w.digest, size, &map.filed(), &w.field);
        }
        map
    })
}

/// A world's river cache: the tier's settled water and the counts. `None`
/// without rivers or with the cache off.
pub fn field(cfg: &TerrainConfig) -> Option<&'static RiverField> {
    let settings = cfg.rivers.as_ref()?;
    river_cache::enabled().then(|| &world(cfg, settings).field)
}

/// Write every world's cache that has grown since it was last written or
/// read: the app calls it off the frame every half minute and on exit.
/// Returns the entries written.
pub fn save_caches() -> usize {
    save_caches_grown_by(0.0)
}

/// [`save_caches`], for the worlds whose memos have grown by `share` over
/// their file (`river_cache::grown_by`): the save while playing.
pub fn save_caches_grown_by(share: f64) -> usize {
    let Some(dir) = river_cache::dir() else {
        return 0;
    };
    let worlds: Vec<&'static World> = WORLDS.lock().map(|w| w.clone()).unwrap_or_default();
    let mut written = 0;
    for w in worlds {
        let Some(map) = w.map.get() else {
            continue;
        };
        if !river_cache::grown_by(&w.field, share) {
            continue;
        }
        let path = river_cache::path_for(&dir, w.cfg.seed, w.digest);
        let size = (map.width as u32, map.height as u32);
        if let Ok(n) = river_cache::write(&path, w.digest, size, &map.filed(), &w.field) {
            written += n;
        }
    }
    written
}

/// The river at a direction under a config with rivers.
pub fn at(cfg: &TerrainConfig, d: Vec3) -> Option<RiverHere> {
    let settings = cfg.rivers.as_ref()?;
    map(cfg, settings).at(cfg, settings, d)
}

/// Whether a river's banks reach within `extra_m` of `d`: the cheap read a
/// caller that tests an area with [`floods`] (the map's pixel, `map-rivers`)
/// makes first, since no water stands anywhere this says no.
pub fn near(cfg: &TerrainConfig, d: Vec3, extra_m: f32) -> bool {
    let Some(settings) = cfg.rivers.as_ref() else {
        return false;
    };
    map(cfg, settings)
        .at_widened(cfg, settings, d, extra_m.max(0.0))
        .is_some()
}

/// The river whose banks reach within `extra_m` of `d`, if any: what a
/// river's swamp asks (`swamps` decision 1), its reach's level and how far
/// off its line `d` is.
pub fn beside(cfg: &TerrainConfig, d: Vec3, extra_m: f32) -> Option<RiverHere> {
    let settings = cfg.rivers.as_ref()?;
    map(cfg, settings).at_widened(cfg, settings, d, extra_m.max(0.0))
}

/// Where a river's valley and a margin past its banks are sealed from
/// caves (`water-flow` E16): the altitude, metres over the radius, above
/// which no cave opens in a column here. Four metres under the sea's level,
/// under every reach's bed and plunge pool: a reach's own level is not
/// enough, because at a fall the reach below runs through the same ground
/// and a cave under its bed would drain it.
pub fn sealed_from(cfg: &TerrainConfig, d: Vec3) -> Option<f32> {
    let settings = cfg.rivers.as_ref()?;
    map(cfg, settings).at_widened(cfg, settings, d, SEAL_M)?;
    Some(cfg.sea_level_m - 4.0)
}

/// The water's top at a point of a river, whole metres over sea level: the
/// reach's level, or a metre under the ground the river cuts through where
/// that is lower, so a river never stands over its banks (no levee is ever
/// raised; a dip in the ground holds the river lower there).
fn top_here(
    cfg: &TerrainConfig,
    settings: &RiverSettings,
    here: &RiverHere,
    d: Vec3,
    base: f32,
) -> i32 {
    // The ground round the valley's rim as well as under the line, so the
    // water is held by its banks on every side and never spills onto the
    // land beside a river that runs a little high.
    let d = d.normalize_or(Vec3::Y);
    let east = Vec3::Y.cross(d).normalize_or(Vec3::X);
    let north = d.cross(east);
    let rim = (here.half_width_m + settings.bank_m) / cfg.radius_m;
    let low = (0..6)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            let n = (d + (east * a.cos() + north * a.sin()) * rim).normalize();
            planet_gen::surface_altitude_unrivered(cfg, n)
        })
        .fold(base, f32::min);
    // A layer under the lowest of it; the levee round the valley
    // (`water-flow` E16) holds what runs out over a low rim.
    here.level
        .min((low - cfg.sea_level_m).floor() as i32 - 1)
        .max(0)
}

/// The ground a river makes of `base` at `d`: its bed two layers under its
/// water in the channel. The banks are the ground as it was.
pub fn carve(cfg: &TerrainConfig, d: Vec3, base: f32) -> f32 {
    let Some(settings) = cfg.rivers.as_ref() else {
        return base;
    };
    if base < cfg.sea_level_m - 1.0 || !map(cfg, settings).may_reach(d) {
        return base;
    }
    if !river_cache::enabled() {
        return carve_near(cfg, settings, d, base);
    }
    let field = &world(cfg, settings).field;
    let key = [d.x.to_bits(), d.y.to_bits(), d.z.to_bits(), base.to_bits()];
    if let Some(v) = field.carve.get(&key) {
        field.hit();
        return v;
    }
    field.miss();
    let v = carve_near(cfg, settings, d, base);
    field.carve.put(key, v);
    v
}

/// [`carve`] where the map may have a river, worked out.
fn carve_near(cfg: &TerrainConfig, settings: &RiverSettings, d: Vec3, base: f32) -> f32 {
    let Some(here) = map(cfg, settings).at_widened(cfg, settings, d, LEVEE_M + LEVEE_FOOT_M) else {
        return base;
    };
    let carved = carve_valley(cfg, settings, &here, d, base);
    if settings.to_sea
        && base < cfg.sea_level_m
        && let Some(top) = map(cfg, settings).water_near(cfg, settings, &here, d)
    {
        // Over ground that is under the sea (`rivers-reach-the-sea` design
        // 5.4): no bank or levee where the river is at the sea's level, so
        // no bar across a mouth; and at a fall's foot, where the river is
        // still over the sea, one a layer over that water and no higher, or
        // it would run out over the shallows.
        if top <= 0 {
            return carved.min(base);
        }
        return carved.min(base.max(cfg.sea_level_m + (top + 1) as f32 + 0.01));
    }
    carved
}

/// [`carve_near`]'s valley and levee, in the reach `here`.
fn carve_valley(
    cfg: &TerrainConfig,
    settings: &RiverSettings,
    here: &RiverHere,
    d: Vec3,
    base: f32,
) -> f32 {
    if here.across_m >= here.half_width_m + settings.bank_m {
        // A levee round the valley, as high as any water in the valley near
        // it (its reach's level, and the reach above where it falls in),
        // and a layer over: a river that runs along a slope cannot spill out
        // over its low side.
        // Flat for its width, then down at one in one to the ground: never
        // a wall a coarse tier's seam cannot close.
        let past = here.across_m - here.half_width_m - settings.bank_m - LEVEE_M;
        return base.max(levee_m(cfg, settings, here) - past.max(0.0));
    }
    let top = top_of(cfg, settings, map(cfg, settings), here, d, base);
    let water = cfg.sea_level_m + top as f32;
    // Under a fall of three layers or more, a plunge pool: two layers deeper
    // for two cells downstream of the step (M25's river tab).
    let plunge = if top > 0 {
        let map = map(cfg, settings);
        (1..=2).any(|n| {
            let at = (d.normalize_or(Vec3::Y) + here.upstream * (n as f32 * CELL_M / cfg.radius_m))
                .normalize();
            top_at(cfg, settings, map, at).is_some_and(|up| up >= top + 3)
        })
    } else {
        false
    };
    let core: f32 = 1.5;
    let core = core.max(here.half_width_m - 1.5);
    let outer = here.half_width_m + settings.bank_m;
    let t = ((here.across_m - core) / (outer - core)).clamp(0.0, 1.0);
    // The pool's extra depth eases out up the bank, so its edge is a slope
    // and not a two-metre step.
    let bed = (water - if plunge { 4.0 - 2.0 * t } else { 2.0 } + 0.01).min(base);
    // A valley, not a slot: the bed is flat for a metre and a half either
    // side of the line, then rises evenly to the ground at the banks' outer
    // edge, so no step across the river is taller than the ground a coarse
    // tier's walls can reach (the seam report's slits).
    // The banks rise to the levee where it stands over the ground, so the
    // valley meets it without a step.
    let rim = base.max(levee_m(cfg, settings, here));
    (bed + (rim - bed) * t).min(rim)
}

/// The water's top at a point of a river, whole metres over sea level:
/// under `downhill` the river's ceiling there (`river-downhill`), so it never
/// rises downstream; otherwise each point's own bank clamp ([`top_here`]).
fn top_of(
    cfg: &TerrainConfig,
    settings: &RiverSettings,
    map: &RiverMap,
    here: &RiverHere,
    d: Vec3,
    base: f32,
) -> i32 {
    if settings.downhill
        && let Some(c) = map.ceiling(here)
    {
        return c.min(here.level).max(0);
    }
    top_here(cfg, settings, here, d, base)
}

/// The levee's top round a reach, metres over the radius: a layer over its
/// water and the fall into it.
fn levee_m(cfg: &TerrainConfig, settings: &RiverSettings, here: &RiverHere) -> f32 {
    // Under `to_sea`, over the reach's own water (`rivers-reach-the-sea`
    // design 5.4), which in a hollow is far under the lattice's level.
    if settings.to_sea
        && let Some(&top) = map(cfg, settings).levees.get(&here.node)
    {
        return cfg.sea_level_m + (top + 1) as f32 + 0.01;
    }
    cfg.sea_level_m + (here.level + here.drop + 1) as f32 + 0.01
}

/// The water a river puts in a column over its bed: `(altitude of the
/// layer's top, material)`, bottom up, sources to the water's top here.
pub fn water(cfg: &TerrainConfig, d: Vec3) -> Vec<(i32, Material)> {
    let Some(settings) = cfg.rivers.as_ref() else {
        return Vec::new();
    };
    let map = map(cfg, settings);
    let d = d.normalize_or(Vec3::Y);
    let Some(top) = top_at(cfg, settings, map, d) else {
        return Vec::new();
    };
    let sea = cfg.sea_level_m.round() as i32;
    // Sources from the ground the valley leaves here up to the reach's top:
    // still water on its own bed, never over open air. What flows between
    // reaches is the rule's, settled when a tier is built
    // (`planet::column::ColumnTier::settle_rivers`), so it is exactly what
    // the rule keeps.
    let floor = planet_gen::surface_altitude(cfg, d).floor() as i32 - sea;
    if floor >= top {
        return Vec::new();
    }
    let out: Vec<(i32, Material)> = (floor + 1..=top)
        .map(|t| (sea + t, Material::Water))
        .collect();
    out
}

/// Whether a river's water stands over the ground at `d` (`flora-v2`
/// 12.10): the same answer as [`water`] being non-empty, without building
/// the list. What the far records ask to draw a river's bed as a bed.
pub fn floods(cfg: &TerrainConfig, d: Vec3) -> bool {
    let Some(settings) = cfg.rivers.as_ref() else {
        return false;
    };
    let d = d.normalize_or(Vec3::Y);
    let Some(top) = top_at(cfg, settings, map(cfg, settings), d) else {
        return false;
    };
    let sea = cfg.sea_level_m.round() as i32;
    (planet_gen::surface_altitude(cfg, d).floor() as i32 - sea) < top
}

/// The water's top at a point of a river's channel, whole metres over sea
/// level, or `None` off the channel or at the sea.
fn top_at(cfg: &TerrainConfig, settings: &RiverSettings, map: &RiverMap, d: Vec3) -> Option<i32> {
    if !map.may_reach(d) {
        return None;
    }
    if !river_cache::enabled() {
        return top_near(cfg, settings, map, d);
    }
    let field = &world(cfg, settings).field;
    let key = [d.x.to_bits(), d.y.to_bits(), d.z.to_bits()];
    if let Some(v) = field.top.get(&key) {
        field.hit();
        return (v != i32::MIN).then_some(v);
    }
    field.miss();
    let v = top_near(cfg, settings, map, d);
    field.top.put(key, v.unwrap_or(i32::MIN));
    v
}

/// [`top_at`] where the map may have a river, worked out.
fn top_near(cfg: &TerrainConfig, settings: &RiverSettings, map: &RiverMap, d: Vec3) -> Option<i32> {
    // Anywhere the valley's ground is under the reach's water, banks too.
    let here = map.at(cfg, settings, d)?;
    if here.level <= 0 {
        return None;
    }
    let base = planet_gen::surface_altitude_unrivered(cfg, d);
    if base < cfg.sea_level_m - 1.0 {
        return None;
    }
    let level = top_of(cfg, settings, map, &here, d, base);
    (level > 0).then_some(level)
}

/// The river's water surface over a far cell, metres over the sea, for the
/// far tiers that have no columns (design 13: the far river is drawn as the
/// sea is, a sheet over the cell): a river within half the cell's width of
/// its centre, `None` otherwise or at the sea.
pub fn far_surface(cfg: &TerrainConfig, d: Vec3, cell_m: f32) -> Option<f32> {
    let settings = cfg.rivers.as_ref()?;
    let map = map(cfg, settings);
    if !map.may_reach(d) {
        return None;
    }
    if !river_cache::enabled() {
        return far_near(cfg, settings, map, d, cell_m);
    }
    let field = &world(cfg, settings).field;
    let key = [
        d.x.to_bits(),
        d.y.to_bits(),
        d.z.to_bits(),
        cell_m.to_bits(),
    ];
    if let Some(v) = field.far.get(&key) {
        field.hit();
        return (v != u32::MAX).then(|| f32::from_bits(v));
    }
    field.miss();
    let v = far_near(cfg, settings, map, d, cell_m);
    field.far.put(key, v.map_or(u32::MAX, f32::to_bits));
    v
}

/// [`far_surface`] where the map may have a river, worked out.
fn far_near(
    cfg: &TerrainConfig,
    settings: &RiverSettings,
    map: &RiverMap,
    d: Vec3,
    cell_m: f32,
) -> Option<f32> {
    let here = map.at_widened(cfg, settings, d, (cell_m * 0.5 - settings.bank_m).max(0.0))?;
    if here.level <= 0 || here.across_m > (cell_m * 0.5).max(here.half_width_m) {
        return None;
    }
    let base = planet_gen::surface_altitude_unrivered(cfg, d);
    let top = top_of(cfg, settings, map, &here, d, base);
    (top > 0).then_some(cfg.sea_level_m + top as f32)
}

/// The water's surface where a river floods the ground at `d`, metres over
/// the radius as [`far_surface`] gives it: the top the column there holds
/// ([`water`]'s), `None` where no river water stands. What a coarse level's
/// still sheet covers besides the river's line, so a far valley's flooded
/// ground has its sheet and never shows a dry bed (`river-cache` design 14).
pub fn flood_top(cfg: &TerrainConfig, d: Vec3) -> Option<f32> {
    let settings = cfg.rivers.as_ref()?;
    let d = d.normalize_or(Vec3::Y);
    let top = top_at(cfg, settings, map(cfg, settings), d)?;
    let sea = cfg.sea_level_m.round() as i32;
    ((planet_gen::surface_altitude(cfg, d).floor() as i32 - sea) < top)
        .then_some(cfg.sea_level_m + top as f32)
}

/// Whether a marsh pool may stand at `d` (version 8): the ground round it,
/// `rim_m` out each way, is not lower, so the pool is held.
pub fn rimmed(cfg: &TerrainConfig, d: Vec3, surface_m: f32) -> bool {
    let Some(settings) = cfg.rivers.as_ref() else {
        return true;
    };
    let d = d.normalize_or(Vec3::Y);
    let east = Vec3::Y.cross(d).normalize_or(Vec3::X);
    let north = d.cross(east);
    (0..6).all(|k| {
        let a = k as f32 * std::f32::consts::TAU / 6.0;
        let n =
            (d + (east * a.cos() + north * a.sin()) * (settings.rim_m / cfg.radius_m)).normalize();
        planet_gen::surface_altitude(cfg, n).floor() >= surface_m.floor()
    })
}

#[cfg(test)]
mod mouths;

#[cfg(test)]
mod tests {
    use super::*;

    fn v8() -> TerrainConfig {
        TerrainConfig::for_version(8).expect("version 8")
    }

    /// A river's course runs from a source no river feeds, down cells each
    /// draining into the next, to the sea; and it passes the cell it was
    /// asked about (`river-cache` design 8). The owner's river at 20.885
    /// -6.393 is 1.6 km long on version 16, where it ends in a pool that
    /// land shuts in; on version 17 it runs on to the open sea, 2.2 km
    /// (`rivers-reach-the-sea`).
    #[test]
    fn a_course_runs_from_its_source_to_the_sea() {
        for (version, metres_in) in [(16, 1_400.0..1_800.0), (17, 2_000.0..2_400.0)] {
            a_course_of(version, metres_in);
        }
    }

    fn a_course_of(version: u32, metres_in: std::ops::Range<f32>) {
        let cfg = TerrainConfig::for_version(version).unwrap();
        let settings = cfg.rivers.expect("rivers");
        let map = map(&cfg, &settings);
        let d = crate::geo::direction(crate::geo::LatLon {
            lat: 20.885f32.to_radians(),
            lon: (-6.393f32).to_radians(),
        });
        let course = map.course(d, 2);
        assert!(course.len() > 10, "{} steps", course.len());
        let last = course.last().unwrap();
        assert!(!last.river, "the course ends in the sea");
        assert!(course[..course.len() - 1].iter().all(|s| s.river));
        assert!(
            course.windows(2).all(|w| w[1].level <= w[0].level),
            "its water never rises"
        );
        let metres: f32 = course
            .windows(2)
            .map(|w| w[0].centre.angle_between(w[1].centre) * cfg.radius_m)
            .sum();
        assert!(metres_in.contains(&metres), "version {version}: {metres} m");
        let nearest = course
            .iter()
            .map(|s| s.centre.angle_between(d) * cfg.radius_m)
            .fold(f32::INFINITY, f32::min);
        assert!(nearest < 60.0, "passes the spot: {nearest} m");
    }

    /// The drainage map built on many threads is the one-thread map, node for
    /// node (`river-cache` design 2): a core count never changes a river.
    /// Version 11's rivers never run uphill (`river-downhill`): down every
    /// river's line from its spring to the sea, every 2 m, the water's top
    /// never rises. A river is a path of nodes, and no node is higher than
    /// any before it.
    #[test]
    fn version_11_rivers_never_rise_downstream() {
        let cfg = TerrainConfig::for_version(11).expect("version 11");
        let settings = cfg.rivers.expect("rivers");
        assert!(settings.downhill);
        let map = map(&cfg, &settings);
        let sea = cfg.sea_level_m.round() as i32;
        // The springs: river cells no river cell drains into, spread over
        // the body.
        let fed: std::collections::HashSet<usize> =
            map.rivers().filter_map(|k| map.down(k)).collect();
        let springs: Vec<usize> = map
            .rivers()
            .filter(|k| !fed.contains(k))
            .step_by(11)
            .take(40)
            .collect();
        assert!(springs.len() >= 20, "{} springs", springs.len());
        let (mut readings, mut rises, mut before_water) = (0, Vec::new(), 0);
        // Version 10, the same rivers, for how much water they keep.
        let v10 = TerrainConfig::for_version(10).unwrap();
        for &k in &springs {
            let course = map.course(map.describe(k).0, 0);
            let mut last: Option<i32> = None;
            for w in course.windows(2) {
                if !w[0].river {
                    break;
                }
                let metres = w[0].centre.angle_between(w[1].centre) * cfg.radius_m;
                let steps = (metres / 2.0).ceil().max(1.0) as usize;
                for i in 0..steps {
                    let d = w[0]
                        .centre
                        .lerp(w[1].centre, i as f32 / steps as f32)
                        .normalize();
                    if !water(&v10, d).is_empty() {
                        before_water += 1;
                    }
                    let Some(top) = water(&cfg, d).last().map(|w| w.0 - sea) else {
                        continue;
                    };
                    readings += 1;
                    if let Some(before) = last
                        && top > before
                    {
                        rises.push((k, before, top));
                    }
                    last = Some(top);
                }
            }
        }
        assert!(readings > 2_000, "{readings} readings");
        assert!(
            rises.is_empty(),
            "{} rises, the first {:?}",
            rises.len(),
            &rises[..rises.len().min(5)]
        );
        // A low bank upstream lowers what is below it; it does not dry the
        // river out: nearly all of version 10's water points keep water.
        assert!(
            readings * 10 >= before_water * 9,
            "{readings} points with water, version 10 had {before_water}"
        );
        eprintln!("{readings} points with water, version 10 had {before_water}");
    }

    /// Off the rivers' valleys version 11 is version 10: the ground the same,
    /// bit for bit, wherever no river is near.
    #[test]
    fn version_11_is_version_10_off_the_rivers() {
        let v10 = TerrainConfig::for_version(10).unwrap();
        let v11 = TerrainConfig::for_version(11).unwrap();
        let mut checked = 0;
        for i in 0..4_000 {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / 4_000.0;
            let r = (1.0 - y * y).sqrt();
            let a = i as f32 * 2.399_963;
            let d = Vec3::new(a.cos() * r, y, a.sin() * r);
            if near(&v11, d, 40.0) {
                continue;
            }
            checked += 1;
            assert_eq!(
                planet_gen::surface_altitude(&v10, d).to_bits(),
                planet_gen::surface_altitude(&v11, d).to_bits(),
                "at {d}"
            );
        }
        assert!(checked > 3_000, "{checked}");
    }

    #[test]
    fn the_map_built_on_every_core_is_the_one_thread_map() {
        let cfg = v8();
        let settings = cfg.rivers.expect("version 8 has rivers");
        let one = RiverMap::build_on(&cfg, &settings, 1);
        for threads in [3, 7] {
            assert!(
                RiverMap::build_on(&cfg, &settings, threads) == one,
                "the map on {threads} threads differs from one thread's"
            );
        }
        assert!(one.rivers().count() > 0);
    }

    /// Points round a few river cells and a few dry ones, in a fixed order.
    fn sample_points(map: &RiverMap) -> Vec<Vec3> {
        let mut out = Vec::new();
        let rivers: Vec<usize> = map.rivers().step_by(211).take(12).collect();
        for k in rivers {
            let (c, ..) = map.describe(k);
            let east = Vec3::Y.cross(c).normalize_or(Vec3::X);
            let north = c.cross(east);
            for i in -12..=12 {
                for j in -12..=12 {
                    let off = (east * i as f32 + north * j as f32) * (4.7 / 4_800.0);
                    out.push((c + off).normalize());
                }
            }
        }
        out
    }

    /// The near-river mask is exact: where it says no river is in reach,
    /// no river cell is in the window `at_widened` scans, so no reach finds
    /// one (`river-cache` design 11).
    #[test]
    fn the_near_mask_never_hides_a_river() {
        let cfg = v8();
        let settings = cfg.rivers.unwrap();
        let map = map(&cfg, &settings);
        let mut hidden = 0;
        for k in 0..map.nodes.len() {
            let (i, j) = ((k % map.width) as i64, (k / map.width) as i64);
            let any = (-2..=2).any(|dj| {
                (-2..=2).any(|di| {
                    map.index(i + di, j + dj)
                        .is_some_and(|m| map.nodes[m].river)
                })
            });
            if any != map.near[k] {
                hidden += 1;
            }
        }
        assert_eq!(hidden, 0);
        assert!(map.near.iter().any(|&n| !n) && map.near.iter().any(|&n| n));
    }

    /// The memos give what the calls give, bit for bit, on a miss and on a
    /// hit (`river-cache` design 11).
    #[test]
    fn the_cached_river_terms_are_the_worked_out_ones() {
        if !river_cache::enabled() {
            return;
        }
        let cfg = v8();
        let settings = cfg.rivers.unwrap();
        let map = map(&cfg, &settings);
        let mut checked = 0;
        for d in sample_points(map) {
            let base = planet_gen::surface_altitude_unrivered(&cfg, d);
            let direct = if base < cfg.sea_level_m - 1.0 || !map.may_reach(d) {
                base
            } else {
                carve_near(&cfg, &settings, d, base)
            };
            for _ in 0..2 {
                assert_eq!(carve(&cfg, d, base).to_bits(), direct.to_bits());
                let top = map
                    .may_reach(d)
                    .then(|| top_near(&cfg, &settings, map, d))
                    .flatten();
                assert_eq!(top_at(&cfg, &settings, map, d), top);
                for cell_m in [11.3, 45.3] {
                    let far = map
                        .may_reach(d)
                        .then(|| far_near(&cfg, &settings, map, d, cell_m))
                        .flatten();
                    assert_eq!(
                        far_surface(&cfg, d, cell_m).map(f32::to_bits),
                        far.map(f32::to_bits)
                    );
                }
            }
            checked += 1;
        }
        assert!(checked > 1000);
        assert!(!world(&cfg, &settings).field.carve.is_empty());
    }

    /// The cache file reads back what was written: the same map and every
    /// memo; and a file of another world, a cut-short one or a corrupt one
    /// is refused, leaving the field as it was.
    #[test]
    fn the_cache_file_reads_back_or_is_refused() {
        let cfg = v8();
        let settings = cfg.rivers.unwrap();
        let map = map(&cfg, &settings);
        let field = RiverField::new();
        field.carve.put([1, 2, 3, 4], 5.5);
        field.top.put([7, 8, 9], 12);
        field.far.put([1, 1, 1, 1], 0x4000_0000);
        // What no river changes is not written: a carve that left its base,
        // no water top, no far sheet.
        field.carve.put([5, 6, 7, 8], f32::from_bits(8));
        field.top.put([9, 9, 9], i32::MIN);
        field.far.put([2, 2, 2, 2], u32::MAX);
        field
            .settled
            .put(42, vec![(130u16, 1u8), (131, 9)].into_boxed_slice());
        // A swamp pool's answers, both kinds kept (`swamps`).
        field.pool.put([3, 3, 3, 3], true);
        field.pool.put([4, 4, 4, 4], false);
        let dir = std::env::temp_dir().join(format!("pbd-river-cache-{}", std::process::id()));
        let path = river_cache::path_for(&dir, cfg.seed, 99);
        let size = (map.width as u32, map.height as u32);
        let written = river_cache::write(&path, 99, size, &map.filed(), &field).unwrap();
        assert_eq!(written, 6);
        let back = RiverField::new();
        let (size, nodes) = river_cache::read(&path, 99, &back).expect("read back");
        let again = RiverMap::from_filed(&settings, size, nodes).expect("the map");
        assert!(again == *map, "the map read back differs");
        assert_eq!(back.counts(), [1, 1, 1, 1]);
        assert_eq!(back.pools(), 2);
        assert_eq!(back.pool.get(&[3, 3, 3, 3]), Some(true));
        assert_eq!(back.pool.get(&[4, 4, 4, 4]), Some(false));
        assert_eq!(back.carve.get(&[1, 2, 3, 4]), Some(5.5));
        assert_eq!(
            back.settled.get(&42).as_deref(),
            Some(&[(130u16, 1u8), (131, 9)][..])
        );
        // Another world's digest.
        assert!(river_cache::read(&path, 98, &RiverField::new()).is_none());
        // Cut short, and one byte flipped.
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        assert!(river_cache::read(&path, 99, &RiverField::new()).is_none());
        let mut flipped = bytes.clone();
        flipped[100] ^= 1;
        std::fs::write(&path, &flipped).unwrap();
        let untouched = RiverField::new();
        assert!(river_cache::read(&path, 99, &untouched).is_none());
        assert_eq!(untouched.counts(), [0, 0, 0, 0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every river cell drains to the sea, down a path whose water never
    /// rises (design 13); and there are rivers to drain.
    #[test]
    fn every_river_cell_drains_to_the_sea() {
        let cfg = v8();
        let map = map(&cfg, cfg.rivers.as_ref().unwrap());
        let rivers: Vec<usize> = map.rivers().collect();
        assert!(rivers.len() > 500, "{} river cells", rivers.len());
        for &k in &rivers {
            let (levels, sea) = map.path_to_sea(k);
            assert!(sea, "river cell {k} does not reach the sea");
            assert!(
                levels.windows(2).all(|w| w[1] <= w[0]),
                "river cell {k}'s water rises on its way: {levels:?}"
            );
        }
        let falls = rivers.iter().filter(|&&k| map.nodes[k].drop >= 2).count();
        eprintln!(
            "{} river cells, {} below a fall of two layers or more",
            rivers.len(),
            falls
        );
    }

    /// At the finest scale: the column's water sits on its own carved bed,
    /// all along a river.
    #[test]
    fn version_10_s_river_beds_are_drawn_as_beds() {
        // `flora-v2` 12.10: wherever a river's water stands over the ground,
        // the column has water over its top and that top is drawn as a bed:
        // never a grass or snow, so no tuft, flower, mushroom or tree. And
        // `floods`, which the far records ask, is the column's own answer.
        let cfg = TerrainConfig::for_version(10).unwrap();
        let settings = cfg.rivers.unwrap();
        let map = map(&cfg, &settings);
        let (mut beds, mut grassy) = (0, 0);
        for k in map.rivers().step_by(53).take(300) {
            let Some(down) = map.down(k) else {
                continue;
            };
            let (a, b) = (map.centre(k), map.centre(down));
            for step in 0..=12 {
                let p = a.lerp(b, step as f32 / 12.0).normalize();
                if crate::settlement::ground::top(&cfg, p).is_some() {
                    continue;
                }
                let column = crate::column::generate_solid(&cfg, p);
                let top = column.surface().expect("bedrock");
                let flooded = floods(&cfg, p);
                if planet_gen::surface_altitude(&cfg, p) >= cfg.sea_level_m {
                    assert_eq!(flooded, !water(&cfg, p).is_empty(), "floods is water()");
                }
                if !flooded {
                    continue;
                }
                assert!(
                    column.water_over(top),
                    "a flooded column has water on its top"
                );
                let drawn = column.drawn_material(top);
                assert!(
                    !matches!(
                        drawn,
                        Material::Grass
                            | Material::DryGrass
                            | Material::JungleGrass
                            | Material::Snow
                    ),
                    "a bed drawn as {drawn:?}"
                );
                if matches!(
                    column.material(top),
                    Material::Grass | Material::DryGrass | Material::JungleGrass | Material::Snow
                ) {
                    grassy += 1;
                }
                beds += 1;
            }
        }
        // The case the owner saw is the common one: a meadow's top under the
        // river, drawn as dirt.
        assert!(
            beds > 300 && grassy > beds / 4,
            "{beds} beds, {grassy} grassy"
        );
    }

    #[test]
    fn a_rivers_water_sits_on_its_own_bed() {
        let cfg = v8();
        let settings = cfg.rivers.unwrap();
        let map = map(&cfg, &settings);
        let mut checked = 0;
        for k in map.rivers().step_by(97).take(200) {
            let Some(down) = map.down(k) else {
                continue;
            };
            let (a, b) = (map.centre(k), map.centre(down));
            for step in 0..=20 {
                let p = a.lerp(b, step as f32 / 20.0).normalize();
                if let Some(here) = map.at(&cfg, &settings, p)
                    && here.across_m < here.half_width_m
                    && here.level > 0
                {
                    let bed = planet_gen::surface_altitude(&cfg, p).floor() as i32;
                    if bed < 0 {
                        // At the mouth the sea's floor is the bed.
                        continue;
                    }
                    let water = water(&cfg, p);
                    if water.is_empty() {
                        // Where version 7's channel is under the sea there.
                        continue;
                    }
                    assert_eq!(water[0].0, bed + 1, "the first water layer sits on the bed");
                    checked += 1;
                }
            }
        }
        assert!(checked > 200, "{checked}");
    }
}
