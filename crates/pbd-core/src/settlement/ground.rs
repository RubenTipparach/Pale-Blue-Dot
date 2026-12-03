//! The ground a town stands on (`cities-in-the-world` decision 3): a
//! terrace under its footprint, eased back to the natural ground across a
//! margin, and cleared of trees.
//!
//! It is GENERATED, never edited: every height the planet has comes from
//! [`crate::column::surface_m`], and that asks the ground installed here.
//! The ground is a pure function of the towns it was built from, installed
//! when a world's towns are known and keyed by the world's generator config,
//! so a ground never reaches a world it was not made for.

use super::chart::Patch;
use crate::planet_gen::TerrainConfig;
use crate::terrain::Material;
use glam::Vec3;
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

/// The most rings a margin eases over: a terrace this many layers off the
/// natural ground is met by a cliff past it.
pub const MAX_MARGIN_RINGS: u8 = 12;

/// One cell of a town's ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundAt {
    pub centre: Vec3,
    /// 0 in the footprint, `k` in the margin's `k`th ring, and
    /// [`Self::OUTSIDE`] for the ring past the margin, which is kept only so
    /// a direction there finds its own cell nearest and not a margin cell.
    pub ring: u8,
    /// The terrace, metres over the sea radius, on a layer.
    pub terrace: f32,
    /// The top a lane or a building's floor gives the footprint's cell.
    pub top: Option<Material>,
}

impl GroundAt {
    pub const OUTSIDE: u8 = u8::MAX;

    /// The height here, from the natural one.
    pub fn height(&self, natural: f32) -> f32 {
        match self.ring {
            0 => self.terrace,
            Self::OUTSIDE => natural,
            k => natural.clamp(self.terrace - f32::from(k), self.terrace + f32::from(k)),
        }
    }

    /// The ground no cave opens under (survey T14, "crust"): the terrace in
    /// the footprint, and none in the margin, which is eased natural ground
    /// and keeps its caves. [`crate::column::carve_worms`] keeps
    /// [`crate::column::CRUST_LAYERS`] under it whole.
    pub fn crust(&self) -> Option<f32> {
        (self.ring == 0).then_some(self.terrace)
    }
}

/// A lamp a town stands in its ground (`cities-in-the-world` task 5.2): a
/// lamp block at a cell's centre, in the layer from `altitude_m`, metres
/// over the radius. It is the template's, on the town's stored chart, so it
/// is derived and never saved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub direction: Vec3,
    pub altitude_m: f32,
    pub material: Material,
}

/// One town's ground.
#[derive(Clone, Debug)]
pub struct TownGround {
    anchor: Vec3,
    cos_reach: f32,
    east: Vec3,
    north: Vec3,
    radius_m: f32,
    bucket_m: f32,
    /// A keyed lookup, never iterated.
    buckets: HashMap<(i32, i32), Vec<u32>>,
    cells: Vec<GroundAt>,
    /// The exact keys of the footprint's and the margin's cells: where a
    /// player's edit leaves a site unsettled (slice 4a).
    keys: Vec<u32>,
    /// Its street lamps and lanterns (task 5.2).
    lamps: Vec<Lamp>,
    /// Whether a direction's cell is the nearest by chord (a town of layout
    /// 2 on, `record::CHORD_LAYOUT`) rather than by the largest dot product,
    /// which at the game's radius cannot tell neighbours apart (design,
    /// "Finding: a column can take its neighbour's ground"). A stored town
    /// of layout 1 keeps the dot, so its ground stays column for column.
    chord: bool,
}

impl TownGround {
    /// A town's ground from its footprint cells (patch index and the top
    /// they take), its terrace, and the natural height at a direction.
    /// The margin rings run out through the patch's neighbour tables until a
    /// whole ring already lies within its easing of the terrace, or
    /// [`MAX_MARGIN_RINGS`].
    pub fn new(
        patch: &Patch,
        radius_m: f32,
        footprint: &[(usize, Option<Material>)],
        terrace: f32,
        natural: impl Fn(Vec3) -> f32,
    ) -> Self {
        let cells: Vec<(usize, Option<Material>, f32)> = footprint
            .iter()
            .map(|&(i, top)| (i, top, terrace))
            .collect();
        Self::terraced(patch, radius_m, &cells, natural)
    }

    /// A town's ground whose footprint stands on several levels (slice 4b):
    /// each footprint cell with its own terrace, metres over the radius, and
    /// each margin cell eased toward the terrace of the cell it was reached
    /// from.
    pub fn terraced(
        patch: &Patch,
        radius_m: f32,
        footprint: &[(usize, Option<Material>, f32)],
        natural: impl Fn(Vec3) -> f32,
    ) -> Self {
        let mut cells = Vec::new();
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        for &(index, top, terrace) in footprint {
            if seen.insert(index) {
                cells.push((index, 0u8, top, terrace));
            }
        }
        let mut ring: Vec<(usize, f32)> = footprint.iter().map(|f| (f.0, f.2)).collect();
        let mut k = 0u8;
        loop {
            k += 1;
            let mut next = Vec::new();
            for &(i, terrace) in &ring {
                for &n in &patch.cells[i].neighbors {
                    if n < patch.cells.len() && seen.insert(n) {
                        next.push((n, terrace));
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            let settled = next.iter().all(|&(i, terrace)| {
                (natural(patch.cells[i].direction) - terrace).abs() <= f32::from(k)
            });
            let last = settled || k > MAX_MARGIN_RINGS;
            let tag = if last { GroundAt::OUTSIDE } else { k };
            for &(i, terrace) in &next {
                cells.push((i, tag, None, terrace));
            }
            if last {
                break;
            }
            ring = next;
        }
        let anchor = footprint
            .iter()
            .fold(Vec3::ZERO, |sum, f| sum + patch.cells[f.0].direction)
            .normalize_or(Vec3::Y);
        let (north, east) = crate::geo::north_east(anchor);
        let cos_reach = cells
            .iter()
            .map(|c| patch.cells[c.0].direction.dot(anchor))
            .fold(1.0f32, f32::min)
            - 1e-6;
        let bucket_m = 3.0;
        let keys = cells
            .iter()
            .filter(|c| c.1 != GroundAt::OUTSIDE)
            .map(|c| patch.keys[c.0])
            .collect();
        let mut ground = Self {
            anchor,
            cos_reach,
            east,
            north,
            radius_m,
            bucket_m,
            buckets: HashMap::new(),
            cells: cells
                .iter()
                .map(|&(i, ring, top, terrace)| GroundAt {
                    centre: patch.cells[i].direction,
                    ring,
                    terrace,
                    top,
                })
                .collect(),
            keys,
            lamps: Vec::new(),
            chord: false,
        };
        for (i, cell) in ground.cells.iter().enumerate() {
            let key = ground.bucket(cell.centre);
            ground.buckets.entry(key).or_default().push(i as u32);
        }
        ground
    }

    fn bucket(&self, d: Vec3) -> (i32, i32) {
        let x = d.dot(self.east) * self.radius_m / self.bucket_m;
        let y = d.dot(self.north) * self.radius_m / self.bucket_m;
        (x.floor() as i32, y.floor() as i32)
    }

    /// Every cell of its ground: the footprint, the margin and the ring
    /// past it.
    pub fn cells(&self) -> &[GroundAt] {
        &self.cells
    }

    /// The town's cell at a direction, or `None` off its ground.
    pub fn at(&self, direction: Vec3) -> Option<&GroundAt> {
        let d = direction.normalize_or_zero();
        if d.dot(self.anchor) < self.cos_reach {
            return None;
        }
        let (bx, by) = self.bucket(d);
        let mut best: Option<(f32, u32)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &i in self.buckets.get(&(bx + dx, by + dy)).into_iter().flatten() {
                    // The larger the nearer: the dot, or the chord negated.
                    let near = if self.chord {
                        -(self.cells[i as usize].centre - d).length_squared()
                    } else {
                        self.cells[i as usize].centre.dot(d)
                    };
                    if best.is_none_or(|(b, j)| near > b || (near == b && i < j)) {
                        best = Some((near, i));
                    }
                }
            }
        }
        let cell = &self.cells[best?.1 as usize];
        (cell.ring != GroundAt::OUTSIDE).then_some(cell)
    }

    /// The direction at the middle of the footprint.
    pub fn anchor(&self) -> Vec3 {
        self.anchor
    }

    /// This ground with its town's lamps (task 5.2).
    /// The ground of a town whose layout finds a direction's cell by
    /// chord, or by dot (layout 1).
    pub fn by_chord(mut self, chord: bool) -> Self {
        self.chord = chord;
        self
    }

    /// This ground with its footprint and its margin paved in `top`: a city
    /// world's towns (`intro-cutscene` design 23y), whose streets, yards and
    /// the ground between them are stone, so a city reads from orbit.
    /// Derived, as the ground is; the town's record does not change.
    pub fn paved(mut self, top: Material) -> Self {
        for cell in &mut self.cells {
            if cell.ring != GroundAt::OUTSIDE {
                cell.top = Some(top);
            }
        }
        self
    }

    pub fn with_lamps(mut self, lamps: Vec<Lamp>) -> Self {
        self.lamps = lamps;
        self
    }

    pub fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    /// The lamp in the column at a direction, a cell's centre, if the town
    /// stands one there.
    pub fn lamp(&self, direction: Vec3) -> Option<&Lamp> {
        if self.lamps.is_empty() {
            return None;
        }
        let d = direction.normalize_or_zero();
        if d.dot(self.anchor) < self.cos_reach {
            return None;
        }
        // Half a metre off a cell's centre is still that cell's column. By
        // the chord, not the dot product: on a planet of 4800 m the cosine
        // of half a metre is 1.0 in f32, and two equal directions' dot
        // product lands either side of it.
        let near = 0.5 / self.radius_m;
        self.lamps
            .iter()
            .find(|l| (l.direction - d).length_squared() < near * near)
    }

    /// Whether a player's edit lies in the footprint or the margin: a town
    /// laid there would bury it or leave it hanging (task 4.4).
    pub fn touches(&self, edits: &crate::edits::Edits) -> bool {
        !edits.is_empty() && self.keys.iter().any(|&k| !edits.for_cell(k).is_empty())
    }

    /// How many cells are the footprint, and how many the margin.
    pub fn counts(&self) -> (usize, usize) {
        let footprint = self.cells.iter().filter(|c| c.ring == 0).count();
        let margin = self
            .cells
            .iter()
            .filter(|c| c.ring != 0 && c.ring != GroundAt::OUTSIDE)
            .count();
        (footprint, margin)
    }

    /// A number that changes when the ground does: the map's raster cache
    /// is named by it.
    fn digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut mix = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for c in &self.cells {
            mix(u64::from(c.centre.x.to_bits()));
            mix(u64::from(c.centre.y.to_bits()));
            mix(u64::from(c.ring));
            mix(u64::from(c.terrace.to_bits()));
            mix(c.top.map_or(0, |m| m as u64 + 1));
        }
        // A layout-1 town's digest is as it was.
        if self.chord {
            mix(1);
        }
        h
    }
}

/// Squares a side on each face of the cube the sphere is gridded by, for
/// finding a direction's towns (slice 4a): a square is about 1 km across on
/// the game's planet, many times a town's ground.
const FACE_SQUARES: usize = 8;

/// The square of the cube's grid a direction falls in.
fn square(d: Vec3) -> usize {
    let a = d.abs();
    let (face, u, v, m) = if a.x >= a.y && a.x >= a.z {
        (usize::from(d.x < 0.0), d.y, d.z, a.x)
    } else if a.y >= a.z {
        (2 + usize::from(d.y < 0.0), d.x, d.z, a.y)
    } else {
        (4 + usize::from(d.z < 0.0), d.x, d.y, a.z)
    };
    let q = |t: f32| {
        let f = ((t / m.max(1e-9)) * 0.5 + 0.5) * FACE_SQUARES as f32;
        (f.floor().max(0.0) as usize).min(FACE_SQUARES - 1)
    };
    (face * FACE_SQUARES + q(u)) * FACE_SQUARES + q(v)
}

/// Every town's ground in one world.
#[derive(Clone, Debug)]
pub struct Ground {
    config: TerrainConfig,
    towns: Vec<TownGround>,
    /// The towns whose ground reaches into each square of the cube's grid,
    /// in town order: a height in no town looks at the few in its square,
    /// never at every town.
    squares: Vec<Vec<u16>>,
    digest: u64,
}

impl Ground {
    pub fn new(config: TerrainConfig, towns: Vec<TownGround>) -> Self {
        let digest = towns
            .iter()
            .fold(towns.len() as u64, |h, t| h.rotate_left(7) ^ t.digest());
        let mut squares = vec![Vec::new(); 6 * FACE_SQUARES * FACE_SQUARES];
        for (i, t) in towns.iter().enumerate() {
            // Points over the town's cap, a little past its edge, closer
            // together than the smallest square is wide (a square shrinks
            // toward a cube's corner, to about a third), find every square
            // the cap touches. The game's towns are a few points; a cap as
            // wide as the test sphere's is a few hundred.
            let reach = t.cos_reach.clamp(-1.0, 1.0).acos() * 1.1;
            let step = std::f32::consts::FRAC_PI_2 / FACE_SQUARES as f32 / 6.0;
            let rings = (reach / step).ceil().max(1.0) as usize;
            let mut touched = BTreeSet::from([square(t.anchor)]);
            for r in 1..=rings {
                let rho = reach * r as f32 / rings as f32;
                let around = ((std::f32::consts::TAU * rho.sin()) / step).ceil().max(8.0) as usize;
                for k in 0..around {
                    let a = k as f32 * std::f32::consts::TAU / around as f32;
                    let side = t.east * a.cos() + t.north * a.sin();
                    touched.insert(square(t.anchor * rho.cos() + side * rho.sin()));
                }
            }
            for sq in touched {
                squares[sq].push(i as u16);
            }
        }
        Self {
            config,
            towns,
            squares,
            digest,
        }
    }

    pub fn digest(&self) -> u64 {
        self.digest
    }

    pub fn towns(&self) -> &[TownGround] {
        &self.towns
    }

    /// The first town's cell at a direction.
    pub fn at(&self, direction: Vec3) -> Option<&GroundAt> {
        self.squares[square(direction)]
            .iter()
            .find_map(|&i| self.towns[usize::from(i)].at(direction))
    }

    /// The crust a town keeps over its caves at a direction (survey T14).
    pub fn crust(&self, direction: Vec3) -> Option<f32> {
        self.at(direction).and_then(GroundAt::crust)
    }

    /// The first town's lamp in the column at a direction (task 5.2).
    pub fn lamp(&self, direction: Vec3) -> Option<&Lamp> {
        self.squares[square(direction)]
            .iter()
            .find_map(|&i| self.towns[usize::from(i)].lamp(direction))
    }
}

static INSTALLED: RwLock<Option<Arc<Ground>>> = RwLock::new(None);
/// Taken for writing by every install the terrain reads (this ground, the
/// roads' marks and bare cells, their clearance); [`hold`] takes it for
/// reading.
static HOLD: RwLock<()> = RwLock::new(());

/// Taken by an install of state the terrain reads, so it waits for a
/// [`hold`].
pub(crate) fn installing() -> std::sync::RwLockWriteGuard<'static, ()> {
    HOLD.write().unwrap_or_else(|e| e.into_inner())
}

/// Keep everything installed that the terrain reads (the towns' ground, the
/// roads' marks, bare cells and clearance) as it is while the guard lives:
/// an install from another thread waits for it. For a check that builds
/// terrain twice and compares the two, which a test elsewhere in the process
/// installing between the builds would make differ. Never install on the
/// thread holding it.
pub fn hold() -> std::sync::RwLockReadGuard<'static, ()> {
    HOLD.read().unwrap_or_else(|e| e.into_inner())
}
/// Whether any ground is installed: the one load a direction with no towns
/// pays.
static ANY: AtomicBool = AtomicBool::new(false);

/// Install a world's ground, or none. The planet built before this call is
/// on the old ground: the caller rebuilds it.
pub fn install(ground: Option<Ground>) {
    let _held = installing();
    let any = ground.is_some();
    *INSTALLED.write().unwrap_or_else(|e| e.into_inner()) = ground.map(Arc::new);
    // After the write: a thread that sees the new generation takes the new
    // ground under the lock.
    GENERATION.fetch_add(1, Ordering::AcqRel);
    ANY.store(any, Ordering::Release);
}

/// Install a ground taken earlier by [`installed`], or none: the intro
/// cutscene puts the world's own back after visiting another (design 23t).
pub fn reinstall(ground: Option<Arc<Ground>>) {
    let _held = installing();
    let any = ground.is_some();
    *INSTALLED.write().unwrap_or_else(|e| e.into_inner()) = ground;
    GENERATION.fetch_add(1, Ordering::AcqRel);
    ANY.store(any, Ordering::Release);
}

/// Threads with a ground pinned ([`pin`]): none, and a read never looks.
static PINNED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    /// The ground this thread reads in place of the installed one, while a
    /// [`pin`] lives: a planet built for a world other than the live one
    /// (`intro-cutscene` design 27).
    static PIN: std::cell::RefCell<Option<Option<Arc<Ground>>>> =
        const { std::cell::RefCell::new(None) };
}

/// While it lives, this thread reads its pinned ground (or none) and not the
/// installed one.
pub struct GroundPin(Option<Option<Arc<Ground>>>);

/// Read `ground` on this thread in place of the installed ground until the
/// pin is dropped: a build for another world than the live one.
pub fn pin(ground: Option<Arc<Ground>>) -> GroundPin {
    PINNED.fetch_add(1, Ordering::AcqRel);
    GroundPin(PIN.with(|p| p.replace(Some(ground))))
}

impl Drop for GroundPin {
    fn drop(&mut self) {
        PIN.with(|p| *p.borrow_mut() = self.0.take());
        PINNED.fetch_sub(1, Ordering::AcqRel);
    }
}

/// This thread's pinned ground, to pin on the threads it starts.
pub fn pinned() -> Option<Option<Arc<Ground>>> {
    if PINNED.load(Ordering::Acquire) == 0 {
        return None;
    }
    PIN.with(|p| p.borrow().clone())
}

/// Run `f` on this thread's pinned ground, if one is pinned.
fn on_pin<T>(f: impl FnOnce(Option<&Arc<Ground>>) -> T) -> Option<T> {
    if PINNED.load(Ordering::Acquire) == 0 {
        return None;
    }
    PIN.with(|p| p.borrow().as_ref().map(|g| f(g.as_ref())))
}

/// The installed ground.
pub fn installed() -> Option<Arc<Ground>> {
    if let Some(g) = on_pin(|g| g.cloned()) {
        return g;
    }
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    INSTALLED.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Bumped by every [`install`]: a thread's copy of the ground is current
/// while its generation matches.
static GENERATION: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// This thread's copy of the installed ground and the generation it was
    /// taken at. A height took the read lock every call, and from sixteen
    /// build threads at once the lock's shared count made a height 17 times
    /// dearer than from one (`frame-budget` design 2d); the copy is taken
    /// once a generation.
    static LOCAL: std::cell::RefCell<(u64, Option<Arc<Ground>>)> =
        const { std::cell::RefCell::new((u64::MAX, None)) };
}

fn with<T>(config: &TerrainConfig, direction: Vec3, f: impl FnOnce(&GroundAt) -> T) -> Option<T> {
    let mut f = Some(f);
    if let Some(r) = on_pin(|g| {
        let g = g?;
        if g.config != *config {
            return None;
        }
        g.at(direction).map(f.take().expect("once"))
    }) {
        return r;
    }
    let f = f.take()?;
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    let generation = GENERATION.load(Ordering::Acquire);
    LOCAL.with(|local| {
        let mut local = local.borrow_mut();
        if local.0 != generation {
            *local = (
                generation,
                INSTALLED.read().unwrap_or_else(|e| e.into_inner()).clone(),
            );
        }
        let ground = local.1.as_ref()?;
        if ground.config != *config {
            return None;
        }
        ground.at(direction).map(f)
    })
}

/// The surface at a direction, from its natural height: what
/// [`crate::column::surface_m`] answers.
pub fn surface(config: &TerrainConfig, direction: Vec3, natural: f32) -> f32 {
    with(config, direction, |g| g.height(natural)).unwrap_or(natural)
}

/// The ground no cave opens under at a direction (survey T14): what
/// [`crate::column::generate_edited`] hands its carve.
pub fn crust(config: &TerrainConfig, direction: Vec3) -> Option<f32> {
    with(config, direction, GroundAt::crust).flatten()
}

/// The top a town gives the ground at a direction, where it gives one.
pub fn top(config: &TerrainConfig, direction: Vec3) -> Option<Material> {
    with(config, direction, |g| g.top).flatten()
}

/// The lamp a town stands in the column at a direction (task 5.2): what
/// [`crate::column::generate_solid`] puts in that column's first layer over
/// the ground, where the layer is air.
pub fn lamp(config: &TerrainConfig, direction: Vec3) -> Option<Lamp> {
    if let Some(r) = on_pin(|g| {
        let g = g?;
        (g.config == *config).then(|| g.lamp(direction).copied())?
    }) {
        return r;
    }
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    let guard = INSTALLED.read().unwrap_or_else(|e| e.into_inner());
    let ground = guard.as_ref()?;
    if ground.config != *config {
        return None;
    }
    ground.lamp(direction).copied()
}

/// Whether a direction is in a town's footprint, where no tree grows.
pub fn cleared(config: &TerrainConfig, direction: Vec3) -> bool {
    with(config, direction, |g| g.ring == 0).unwrap_or(false)
}
